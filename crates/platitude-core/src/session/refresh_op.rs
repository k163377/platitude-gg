//! The status pass ([`RepoSession::publish_status`]) and what it reads
//! beside `git status`: the stopped operation — what a merge is bringing
//! in, why a rebase stopped, how far a stepped operation has got, and the
//! two sides it is between — and, for the push, the upstream's name as
//! the send names it and, where a mark sends the push away from the
//! upstream, the branch's counts against that destination.
//!
//! The stopped operation's reads are paid only while something is
//! stopped, the push counts only while the push goes elsewhere.

use super::joins::status_key;
use super::*;

/// What a standing operation adds to a status
/// ([`RepoSession::read_standing_op`]).
struct StandingOp {
    /// How far a standing rebase has got, and why it stopped — default
    /// where none stands.
    progress: Option<conflict::Progress>,
    stop: integrate::RebaseStop,
    /// What tells it from another of its kind
    /// ([`integrate::standing_commits`]).
    op_commits: String,
    sides: conflict::Sides,
    /// The message a stopped merge is about to record; empty unless one
    /// is standing.
    op_message: String,
    /// The sides the pending merge commit will have as parents. `None` is
    /// "could not tell"; only nothing merging is an answer of no sides.
    incoming: Option<Vec<Oid>>,
}

/// What a status read's record says it moved ([`RepoSession::record_status`]).
struct Recorded {
    /// The worktree row turned, or a standing merge changed what it brings
    /// in: the graph is rebuilt.
    flipped: bool,
    /// The line-ending marks are read again: the status moved, or they were
    /// marked stale.
    marks: bool,
}

impl RepoSession {
    /// What a status read leaves in the record beside HEAD — the worktree
    /// row, the sides a standing merge brings in, the status `key` and the
    /// amend in view — `None` where a write has ended behind the read
    /// (`Standing::current`), and nothing is recorded.
    ///
    /// Asked under the lock the statuses are told under: a commit answering
    /// after the read last looked tells what it left under the same lock,
    /// with the worktree row and the amend set from that
    /// (`RepoSession::tell_what_it_left`), and a read that looked before the
    /// commit is not to put the ones from before it back. Asked outside it,
    /// the read could pass the question and record after the commit had.
    fn record_status(
        self: &Arc<Self>,
        looked: u64,
        status: &WorktreeStatus,
        dirty: bool,
        incoming: Option<Vec<Oid>>,
        key: u64,
    ) -> Option<Recorded> {
        let _told = relock(&self.status_told);
        if !self.standing.current(looked) {
            return None;
        }
        // Both halves are recorded whatever the other says: a `||` would
        // skip the second and leave its baseline behind.
        let dirt_flipped = self.standing.set_wip_dirty(dirty);
        // A read that could not tell keeps the sides it had; taking them
        // away would rebuild the graph without its dotted edges for one
        // tick.
        let merge_moved = incoming.is_some_and(|sides| self.standing.set_merge_incoming(sides));
        // The pending diffs scale with the change, so they are read only
        // when status moved or were marked stale.
        let stale = self.eol_marks_stale.swap(false, Ordering::SeqCst);
        let moved = relock(&self.status_key).replace(key) != Some(key);
        self.authorship_status(status);
        Some(Recorded {
            flipped: dirt_flipped || merge_moved,
            marks: stale || moved,
        })
    }

    /// Publishes what operation is standing, how far it has got and which
    /// one it is, and nothing else.
    ///
    /// Only file reads — no process, no lock, no snapshot
    /// ([`opstate::detect_at`] / [`integrate::rebase_progress`] /
    /// [`integrate::standing_commits`]) — so it can be ticked fast enough to
    /// count a replay's steps out, which the `git status` poll cannot
    /// (`ci/baseline/poll-cost-windows-x64.md`).
    ///
    /// Open to every caller: a repository with nothing standing answers
    /// exactly that — and so does a reftable with a cherry-pick or a revert
    /// standing, which no file shows and which counts no steps.
    pub fn refresh_op_progress(self: &Arc<Self>) {
        let Some(git_dir) = self.git_dir() else {
            return;
        };
        let looked = Standing::stamp();
        let op_state = opstate::detect_at(&git_dir);
        self.sink.event(SessionEvent::OpProgress {
            op_state,
            progress: integrate::rebase_progress(&git_dir),
            op_commits: integrate::standing_commits(&op_state, &git_dir),
            looked,
        });
    }

    /// Read only while something is stopped; the count and the stop only
    /// for a rebase, the message and the parents only for a stopped merge,
    /// the one operation finished from the commit box. Names cost a
    /// `name-rev`; the rest are file reads under the worktree's own git
    /// directory (`RepoInfo::git_dir`).
    async fn read_standing_op(
        &self,
        paths: (&std::path::Path, &std::path::Path),
        status: &WorktreeStatus,
        op_state: &OpState,
        cancel: &CancellationToken,
    ) -> StandingOp {
        let (workdir, git_dir) = paths;
        let (progress, stop) = if op_state.rebasing {
            integrate::rebase_standing(git_dir)
        } else {
            Default::default()
        };
        let sides = match integrate::InProgress::from_state(op_state) {
            Some(op) => {
                conflict::sides(
                    &self.executor,
                    workdir,
                    git_dir,
                    op,
                    status.branch_head.as_deref(),
                    cancel,
                )
                .await
            }
            None => conflict::Sides::default(),
        };
        let op_message = if op_state.merging {
            integrate::stopped_message(git_dir)
        } else {
            String::new()
        };
        let incoming = if op_state.merging {
            opstate::merge_heads(git_dir)
        } else {
            Some(Vec::new())
        };
        StandingOp {
            progress,
            stop,
            op_commits: integrate::standing_commits(op_state, git_dir),
            sides,
            op_message,
            incoming,
        }
    }

    /// The branch's counts against where a mark sends its push, read only
    /// where those are the ones that speak ([`Self::push_counts_elsewhere`]):
    /// a process every tick, and nothing else reads them. A read that could
    /// not tell repeats the branch's last answer (`Standing::push_of`).
    async fn read_push_track(
        &self,
        workdir: &std::path::Path,
        branch: &str,
        status: &WorktreeStatus,
        push: &remote::StatusPush,
        cancel: &CancellationToken,
    ) -> Option<remote::PushTrack> {
        let told = if self.push_counts_elsewhere(status, push) {
            remote::push_track(&self.executor, workdir, branch, cancel).await
        } else {
            Ok(None)
        };
        told.unwrap_or_else(|_| {
            self.standing
                .push_of(branch)
                .and_then(|kept| kept.push.track)
        })
    }

    /// What a status carries about the push of its branch
    /// ([`remote::StatusPush`]): both marks, and the counts against where
    /// they send it read by [`Self::read_push_track`] — and the upstream's
    /// name in `status`, put as the send names it
    /// ([`remote::PushMarks::upstream_name`]) in place of git's shortening,
    /// before anything weighs it. Read every tick so a mark moved from a
    /// terminal shows on the next one; a detached HEAD has nothing to push.
    /// A marks read that fails repeats the branch's last reading whole —
    /// the upstream's name as that reading put it among it, never git's
    /// shortening, which a branch here named like a remote one bends —, so
    /// its counts stay beside the marks they were read under; with none, it
    /// carries nothing, which stands the push closed until a read succeeds
    /// (user decision — ask before changing: nothing goes out wrong, and the
    /// next tick's read opens it). A moved repository's mark also sends the
    /// refs out again ([`RepoSession::note_push_default`]), for the
    /// sidebar's badge and the other branches' rows.
    async fn read_status_push(
        self: &Arc<Self>,
        workdir: &std::path::Path,
        status: &mut WorktreeStatus,
        cancel: &CancellationToken,
    ) -> Option<remote::StatusPush> {
        let branch = status.branch_head.clone()?;
        let marks = match remote::push_marks(&self.executor, workdir, &branch, cancel).await {
            Ok(marks) => marks,
            Err(error) => {
                // A close cancels it, which says nothing about the repository.
                if !error.is_cancelled() {
                    tracing::warn!(%error, branch, "the keys a push of HEAD's branch is decided by");
                }
                return self.repeat_status_push(&branch, status);
            }
        };
        self.note_push_default(&marks.push_default);
        let named = status
            .upstream
            .is_some()
            .then(|| marks.upstream_name())
            .flatten();
        if let Some(named) = &named {
            status.upstream = Some(named.clone());
        }
        let mut push = marks.status_push();
        push.track = self
            .read_push_track(workdir, &branch, status, &push, cancel)
            .await;
        self.standing.set_push(
            &branch,
            super::standing::KeptPush {
                push: push.clone(),
                upstream: named,
            },
        );
        Some(push)
    }

    /// The branch's last push reading, where a marks read could not tell —
    /// the upstream's name as that reading put it in `status` with it.
    fn repeat_status_push(
        &self,
        branch: &str,
        status: &mut WorktreeStatus,
    ) -> Option<remote::StatusPush> {
        let kept = self.standing.push_of(branch)?;
        if status.upstream.is_some()
            && let Some(named) = kept.upstream
        {
            status.upstream = Some(named);
        }
        Some(kept.push)
    }

    /// [`remote::PushRoute::counts_elsewhere`] for this status, along the
    /// route the toolbar's answer reads ([`remote::StatusPush::route`]).
    /// Whether the upstream is a branch here is the configuration's to say,
    /// not the status's short name for it. The remotes are the kept ones,
    /// not read for this; before the first listing no remote owns the
    /// upstream, and the route falls back to the mark's exact prefix.
    fn push_counts_elsewhere(&self, status: &WorktreeStatus, push: &remote::StatusPush) -> bool {
        let upstream = status.upstream.as_deref().unwrap_or_default();
        let counted = status.upstream_counts.is_some();
        let owners = self
            .remotes
            .peek(|remotes| remote::Owners::of_remotes(&remotes.list))
            .unwrap_or_default();
        push.route(upstream, &owners).counts_elsewhere(counted)
    }

    /// Loads status + op state and publishes them. Answers whether the WIP
    /// row moved — the tree turned dirty or clean, or a standing merge
    /// changed what it brings in —, or the refs where it read those, or that
    /// nothing was published at all.
    ///
    /// The rebuild is the caller's: after a write it knows whether one is
    /// needed anyway, and rebuilding on both counts would do it twice.
    pub(super) async fn publish_status(self: &Arc<Self>) -> Reread {
        // Both paths from one reading of the record: the operation's
        // markers are the worktree's own, under its git directory.
        let Some(info) = self.repo_info() else {
            return Reread::Failed;
        };
        let (mut looked, mut status) = self.load_status(&info.workdir).await;
        // HEAD had a commit and this read finds none: git is midway of a
        // rename of its branch (`session::renames`), or HEAD is on a branch
        // with no commits since. The refs read waits a rename out and puts
        // HEAD on the record, so the status behind it is taken at its word.
        let mut refs = Reread::Same;
        if status.as_ref().is_ok_and(|s| s.branch_oid.is_none())
            && self.standing.head_tip().flatten().is_some()
        {
            refs = self.read_refs().await;
            (looked, status) = self.load_status(&info.workdir).await;
        }
        // The walk that refs read asks for is the caller's — but behind a
        // status that failed, whose answer tells no move: asked for here,
        // since no later refs read finds these refs moved.
        match self.publish_loaded(info, looked, status).await {
            Reread::Same if refs == Reread::Moved => Reread::Moved,
            Reread::Failed if refs == Reread::Moved => {
                self.refresh_log();
                Reread::Failed
            }
            reread => reread,
        }
    }

    /// `git status` and when it looked: stamped before git is spawned, as in
    /// the refs read (`Standing`).
    async fn load_status(
        &self,
        workdir: &std::path::Path,
    ) -> (u64, Result<WorktreeStatus, GitError>) {
        let looked = Standing::stamp();
        let status = status::load(&self.executor, workdir, &self.root_cancel).await;
        (looked, status)
    }

    /// [`Self::publish_status`] for the `status` read at `looked`.
    async fn publish_loaded(
        self: &Arc<Self>,
        info: RepoInfo,
        looked: u64,
        status: Result<WorktreeStatus, GitError>,
    ) -> Reread {
        let cancel = self.root_cancel.clone();
        let read = match status {
            Ok(status) => opstate::detect_in(&self.executor, &info, &cancel)
                .await
                .map(|op_state| (status, op_state)),
            Err(e) => Err(e),
        };
        let (workdir, git_dir) = (info.workdir, info.git_dir);
        match read {
            Ok((mut status, op_state)) => {
                self.read_well(FollowUp::Status.label());
                // Fenced by a write that ended after this looked: read
                // again.
                if !self.standing.current(looked) {
                    self.read_status_again();
                    return Reread::Same;
                }
                let StandingOp {
                    progress,
                    stop,
                    op_commits,
                    sides,
                    op_message,
                    incoming,
                } = self
                    .read_standing_op((&workdir, &git_dir), &status, &op_state, &cancel)
                    .await;
                // Named only where there is a conflict to open, or the
                // settings field asked (once per opening): on every poll
                // it would cost two spawns.
                let asked = self.merge_tool_wanted.swap(false, Ordering::SeqCst);
                let merge_tool = if asked || status.conflicted().next().is_some() {
                    match conflict::configured_tool(&self.executor, &workdir, &cancel).await {
                        Ok(read) => {
                            let read = read.unwrap_or_default();
                            self.standing.set_merge_tool(read.clone());
                            read
                        }
                        // Not an answer (a follow read, `session::asks`): the
                        // last name stands and the ask waits for the next tick.
                        Err(e) => {
                            if asked && !e.is_cancelled() {
                                self.merge_tool_wanted.store(true, Ordering::SeqCst);
                            }
                            self.standing.merge_tool()
                        }
                    }
                } else {
                    // Repeat the last answer, or a settings dialog left
                    // open would watch its value vanish on the next tick.
                    self.standing.merge_tool()
                };
                let push = self.read_status_push(&workdir, &mut status, &cancel).await;
                // Into the HEAD record before anything below is sent, so the
                // counts never arrive ahead of their branch; `head_seq`
                // names the report they belong beside. A read a write has
                // ended behind reports nothing (`Standing::offer_head`).
                self.observe_head(looked, &status.head());
                let head_seq = self.standing.head_seq();
                // The reader showing this status asks the same function, so
                // what the rows hold and what the window expects agree.
                let dirty = crate::graph::wip_row_stands(&status, &op_state);
                // The status key covers what the lines cannot say: a
                // working-tree change saved over in place keeps its line, so
                // the key also hashes each such file's length and
                // modification time (`status_key`); the index cannot change
                // without its line. Worked out ahead of the lock it is
                // recorded under: it asks the disk.
                let key = status_key(&workdir, &status);
                let Some(Recorded { flipped, marks }) =
                    self.record_status(looked, &status, dirty, incoming, key)
                else {
                    self.read_status_again();
                    return Reread::Same;
                };
                let (eol_marks, lfs) = tokio::join!(
                    async {
                        if marks {
                            self.settle_eol_marks(&workdir, &status, &cancel).await
                        } else {
                            self.eol_marks()
                        }
                    },
                    self.lfs_needs(&workdir, &status, marks, &cancel),
                );
                let told = self.tell_status(super::foretold::Told {
                    status: Arc::new(status),
                    head_seq,
                    looked,
                    op_state,
                    progress,
                    op_commits,
                    sides,
                    op_message,
                    merge_tool,
                    push,
                    eol_marks,
                    lfs_needed: lfs.needed,
                    not_copied: lfs.not_copied,
                    lfs_stuck: lfs.stuck,
                    stop,
                });
                // Fenced while the marks were read: read again, as above.
                if !told {
                    self.read_status_again();
                }
                // The record took this read's word above, told or not: a
                // worktree row it turned is walked for either way.
                if flipped { Reread::Moved } else { Reread::Same }
            }
            Err(e) => {
                self.fail_unasked(FollowUp::Status.label(), e);
                Reread::Failed
            }
        }
    }
}
