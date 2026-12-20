//! Snapshot refreshes: refs, status, stashes and worktrees. The stopped
//! operation read beside the status is [`super::refresh_op`], the author
//! identity reads are [`super::author`], and the head-reachability record
//! and walk [`super::head_reach`].

use super::joins::{RefJoins, build_label_map, build_snapshot, join_key, refs_keys};
use super::relay::Redraw;
use super::renames;
use super::*;

impl RepoSession {
    pub fn refresh_refs(self: &Arc<Self>) {
        self.read_refs_from(self.refs_read.stamp());
    }

    /// The refs pass for a caller whose place in the flight is already
    /// taken (`ReadFlight::stamp`) — the way the fenced read asks again
    /// from inside its own pass. The place is taken there, in the pass being
    /// thrown away: taken in the spawned task, it would come after a later
    /// read's pass and send a third listing out.
    pub(super) fn read_refs_from(self: &Arc<Self>, stamp: Stamp) {
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            // The rebuild is asked for inside the pass, so a caller closing
            // the reads (`wait_for_snapshot_reads`) has closed the ask too;
            // asked after, it would land on top of the caller's own rebuild
            // and cancel it.
            s.refs_read
                .run_from(stamp, || async {
                    let reread = s.publish_refs().await;
                    if reread == Reread::Moved {
                        s.refresh_log();
                    }
                    reread
                })
                .await;
        });
    }

    /// The refs read again for a pass a write fenced off
    /// (`Standing::current`), asked from inside that pass — unless the reads
    /// the queue has still to make behind the write take the refs anyway
    /// (`RepoSession::unread`): an index-only write reads none behind
    /// itself. Stamped inside the pass, so a reader already waiting on the
    /// gate answers it.
    fn read_refs_again(self: &Arc<Self>) {
        if !self.unread.refs.load(Ordering::SeqCst) {
            self.read_refs_from(self.refs_read.stamp());
        }
    }

    /// [`Self::read_refs_again`] for the status pass: a write reads the
    /// tree behind itself only where it has to (a fetch that brought
    /// nothing would leave a fenced status to the next tick).
    pub(super) fn read_status_again(self: &Arc<Self>) {
        if !self.unread.tree.load(Ordering::SeqCst) {
            self.read_status_from(self.status_read.stamp());
        }
    }

    /// [`RepoSession::publish_refs`] behind the refs readers' single
    /// flight ([`ReadFlight`]) — the way in for all of them, the tick and
    /// a write's own settling included.
    pub(super) async fn read_refs(self: &Arc<Self>) -> Reread {
        self.refs_read.run(|| self.publish_refs()).await
    }

    /// [`Self::read_refs`] for a caller whose place in the flight was
    /// taken when it was asked ([`ReadFlight::stamp`]).
    pub(super) async fn read_refs_at(self: &Arc<Self>, stamp: Stamp) -> Reread {
        self.refs_read.run_from(stamp, || self.publish_refs()).await
    }

    /// Reads refs and HEAD, publishes the snapshot and the label diff, and
    /// reports whether the ref layout moved since the last read — or that
    /// nothing was published at all.
    ///
    /// The session's first read has none before it, and the opening walks
    /// beside it: that one reports whether the walk set off from another
    /// commit than it has HEAD on (`Standing::walked_from_elsewhere`) — from
    /// none, midway of a rename of HEAD's branch, or from ahead of a commit.
    /// Nothing later would: the reads after it look for a move since this
    /// one. Which of the two looked first does not show; where that was the
    /// listing, the next one finds the move and has it walked once more.
    /// Another ref that moved meanwhile is not found.
    ///
    /// A moved ref means commits the graph has never seen, which only a
    /// walk brings. The rebuild is the caller's, so one that reads status
    /// in the same pass rebuilds once for both
    /// ([`RepoSession::refresh_poll`]).
    async fn publish_refs(self: &Arc<Self>) -> Reread {
        let Some(workdir) = self.workdir() else {
            return Reread::Failed;
        };
        let cancel = self.root_cancel.clone();
        let listing = self.list_refs(&workdir, &cancel).await;
        // Asked before the read below settles it: whether that read is a
        // repeat decides what a ref move means further down.
        let remotes_repeated = self.remotes.peek(|_| ()).is_some();
        // No remotes, or a failed read of them, is no reason to lose the
        // refs.
        let remotes = self.remotes(&workdir, &cancel).await;
        let remotes_read = remotes.is_ok();
        let remotes = remotes.unwrap_or_default();
        match listing {
            Ok(Listing {
                looked,
                refs,
                head,
                renamed,
            }) => {
                self.read_well(FollowUp::Refs.label());
                let keys = refs_keys(&refs, &head);
                // The joins have a key of their own (`join_key`): an
                // unmoved repository does not build them, since sorting
                // every ref into a snapshot only to compare it equal is
                // work on every quiet tick
                // (ci/baseline/refs-join-windows-x64.md). The held
                // snapshot still goes out, for a consumer that attached
                // since; the sidebar reads it by pointer (`share_snapshot`).
                let inputs = join_key(
                    keys.listing,
                    self.remote_tag_gen.load(Ordering::SeqCst),
                    self.worktree_gen.load(Ordering::SeqCst),
                    &remotes,
                );
                // Whether the held snapshot still answers, decided once, ahead
                // of what a rebuilt one waits for: past the fence below
                // nothing may wait, or a write ending meanwhile would see a
                // reading from before it published. One pass at a time
                // (`refs_read`), so nothing moves the key in between.
                let unmoved = if *relock(&self.join_key) == Some(inputs) {
                    self.published_snapshot()
                } else {
                    None
                };
                // What the menus' `push` rows count with.
                let push_tracks = if unmoved.is_none() {
                    self.read_push_tracks(&workdir, &refs, &remotes, &cancel)
                        .await
                } else {
                    None
                };
                // Fenced by a write that ended after this looked
                // (`Standing::current`): read again.
                if !self.standing.current(looked) {
                    self.read_refs_again();
                    return Reread::Same;
                }
                // Before the joins: the walk asks git for HEAD only while
                // nothing has told it. Too late for the two walks `open`
                // starts; it saves every rebuild after.
                self.record_head_from_refs(looked, &refs, &head);
                let remote_tags = {
                    let heard = relock(&self.remote_tags_heard);
                    let whole = remotes_read && heard.whole(&remotes.list);
                    self.refs_listed(looked, &refs, &renamed, (&heard.index, whole));
                    Arc::clone(&heard.index)
                };
                let key = keys.walk;
                let previous = relock(&self.refs_key).replace(key);
                // Not where the push counts could not be read: the snapshot
                // repeats the last ones, and the next read builds it again
                // and asks once more (a follow read, `session::asks`).
                *relock(&self.join_key) =
                    (unmoved.is_some() || push_tracks.is_some()).then_some(inputs);
                // Whether a tip is held by nothing else depends on where the
                // refs point: re-asked when they move, on the first read, and
                // after an answer that failed. It reads the hold recorded
                // above, not the snapshot below.
                if previous != Some(key) || self.head_reach_owed() {
                    self.settle_head_reach();
                }
                if let Some(held) = unmoved {
                    self.sink.event(SessionEvent::RefsLoaded {
                        snapshot: held,
                        looked,
                    });
                    // The refs are part of `inputs`: nothing moved.
                    return Reread::Same;
                }
                let held = self.worktree_holders();
                let joins = RefJoins::new(&refs, &held);
                let mut snapshot = build_snapshot(&refs, &head, &remote_tags, &joins);
                self.finish_snapshot(&mut snapshot, remotes, push_tracks, renamed);
                let label_map = build_label_map(&refs, &head, &remote_tags, &joins);
                self.sink.event(SessionEvent::RefsLoaded {
                    snapshot: self.share_snapshot(snapshot),
                    looked,
                });
                // Last, after the snapshot: the chip diff is read and
                // sent under the graph lock (see `apply_refs`), and
                // nothing else may run inside it.
                self.apply_refs(label_map);
                let refs_moved = previous.is_some_and(|previous| previous != key);
                if previous != Some(key) {
                    // A HEAD move swaps the checked-out files, and with them
                    // the line-ending neighbours.
                    self.forget_eol_derived();
                }
                // A ref move may have come with a config edit, so the next
                // read asks again — unless this pass read the list itself
                // and already holds something newer than the move. Decided
                // from the pass, not the caller: one pass answers every
                // reader in the flight ([`ReadFlight`]).
                if refs_moved && remotes_repeated {
                    self.remotes.forget();
                }
                let unwalked = previous.is_none() && self.standing.walked_from_elsewhere(head.oid);
                if refs_moved || unwalked {
                    Reread::Moved
                } else {
                    Reread::Same
                }
            }
            Err(e) => {
                self.fail_unasked(FollowUp::Refs.label(), e);
                Reread::Failed
            }
        }
    }

    /// The refs listing this pass goes by, with the HEAD beside it: the
    /// first one, or where that one is from inside a rename — it lost a
    /// branch nothing accounts for, or HEAD is not at the new name yet — the
    /// one taken behind it (`session::renames`).
    async fn list_refs(
        &self,
        workdir: &Path,
        cancel: &CancellationToken,
    ) -> Result<Listing, GitError> {
        let held = self.published_snapshot();
        let before = held.as_ref().map_or(&[][..], |held| &held.locals);
        let mut renamed = Vec::new();
        let mut left = renames::LISTINGS;
        // Git was at no rename ahead of this listing: what it lacks too is
        // gone.
        let mut settled = false;
        loop {
            // Stamped before git is spawned: the stamp orders when the
            // repository was looked at (`Standing`).
            let looked = Standing::stamp();
            let refs = refs::load(&self.executor, workdir, cancel).await?;
            left -= 1;
            let told = match renames::lost(before, &refs) {
                Some(lost) => {
                    self.read_renames(workdir, &lost, &mut renamed, cancel)
                        .await;
                    lost.told(&renamed, &relock(&self.unread.branches_gone))
                }
                None => true,
            };
            if !told && !settled && left > 0 {
                settled = !self
                    .config_path()
                    .is_some_and(|config| config.parent().is_some_and(renames::underway));
                continue;
            }
            let head = match refs::head_in(&refs) {
                Some(head) => head,
                // Only detached and unborn have no marked ref in the listing
                // and pay for asking again (`refs::head_in`).
                None => {
                    let head = refs::head_state(&self.executor, workdir, cancel).await?;
                    if left > 0 && renames::names_head(&renamed, &head) {
                        continue;
                    }
                    head
                }
            };
            return Ok(Listing {
                looked,
                refs,
                head,
                renamed,
            });
        }
    }

    /// Adds to `renamed` the names `lost` gives for branches renamed: each
    /// one gained on a commit a lost one stood on asks its own reflog
    /// ([`branch::renamed_from`]), one already in `renamed` no more. A read
    /// that fails tells no rename.
    async fn read_renames(
        &self,
        workdir: &Path,
        lost: &renames::Lost<'_>,
        renamed: &mut Vec<(crate::Name, crate::Name)>,
        cancel: &CancellationToken,
    ) {
        for (new, olds) in lost.candidates() {
            if renamed.iter().any(|(_, told)| told == new) {
                continue;
            }
            if let Ok(Some(old)) = branch::renamed_from(&self.executor, workdir, new, cancel).await
                && olds.contains(&old.as_str())
            {
                renamed.push((crate::Name::from(old), crate::Name::from(new)));
            }
        }
    }

    /// Said by a running write that took the local branch `name` away: the
    /// listing behind it lacks that one for a reason, and is not taken again
    /// over it (`renames::Lost::told`,
    /// `session_integration::delete_reads`).
    pub(super) fn took_branch(&self, name: &str) {
        relock(&self.unread.branches_gone).push(name.into());
    }

    /// What the listing alone does not give a rebuilt snapshot: the
    /// remotes' names, URLs and marks, the push counts and the renames —
    /// the ones `renamed` this read found, folded into the held ones
    /// (`session::renames`).
    fn finish_snapshot(
        &self,
        snapshot: &mut RefsSnapshot,
        remotes: remote::Remotes,
        push_tracks: Option<Vec<(String, remote::PushTrack)>>,
        renamed: Vec<(crate::Name, crate::Name)>,
    ) {
        snapshot.owners = remote::Owners::of_remotes(&remotes.list);
        (snapshot.remote_names, snapshot.remote_urls) = remotes
            .list
            .into_iter()
            .map(|r| (r.name, r.fetch_url))
            .unzip();
        snapshot.marks = remotes.marks;
        let held = self.published_snapshot();
        // A read that could not tell repeats the last answer, as the status
        // tick's does (`Standing::push_of`): a diverged row falling to
        // the plain push would lose its overwrite.
        snapshot.push_tracks = push_tracks.unwrap_or_else(|| {
            held.as_ref()
                .map(|held| held.push_tracks.clone())
                .unwrap_or_default()
        });
        let held_renames = held.map(|held| held.renamed.clone()).unwrap_or_default();
        snapshot.renamed = renames::folded(&held_renames, renamed, snapshot);
    }

    /// The counts of the branches a mark sends away from their upstream's
    /// remote, against where it sends them ([`remote::push_tracks`]) — what
    /// a menu's `push` row on such a branch weighs
    /// ([`RefsSnapshot::branch_push`]). Asked where the snapshot looks to be
    /// rebuilt — a pass the fence then turns back has read it for nothing —
    /// and only where some branch goes elsewhere: one process for a
    /// repository with marks, none (and no walk over the refs) for one
    /// without. `None` where the read could not tell.
    async fn read_push_tracks(
        &self,
        workdir: &Path,
        refs: &[RefEntry],
        remotes: &remote::Remotes,
        cancel: &CancellationToken,
    ) -> Option<Vec<(String, remote::PushTrack)>> {
        if !remotes.marks.marks_any_push() {
            return Some(Vec::new());
        }
        let index = refs::RemoteBranches::index(refs);
        // A branch with an upstream to count against, read as a row reads
        // it (`Upstream::of_listing`): with none, the push asks where it
        // goes and nothing is counted — so a lost name is not asked for.
        // One whose keys track this repository (`.`) goes to a remote by a
        // mark alone. Not the one HEAD is on, which the status tick counts.
        // A listed upstream is there to count against, and one here is
        // taken to be: a gone one costs this read a branch it did not
        // need, and is weighed as gone where the row is read
        // (`RefsSnapshot::branch_push`).
        let owners = remote::Owners::of_remotes(&remotes.list);
        let elsewhere: std::collections::HashSet<&str> = refs
            .iter()
            .filter(|entry| entry.kind == RefNamespace::LocalBranch && !entry.is_head)
            .filter(|local| {
                let listed = index.spoken_for(local);
                let here = local.tracks_here();
                remote::PushRoute::new(
                    remote::Upstream::of_listing(
                        listed.map_or("", |up| up.short.as_str()),
                        here,
                        "",
                    ),
                    remotes.marks.marked(local.short.as_str()),
                    &owners,
                )
                .counts_elsewhere(listed.is_some() || here)
            })
            .map(|local| local.short.as_str())
            .collect();
        if elsewhere.is_empty() {
            return Some(Vec::new());
        }
        match remote::push_tracks(&self.executor, workdir, cancel).await {
            Ok(mut tracks) => {
                tracks.retain(|(branch, _)| elsewhere.contains(branch.as_str()));
                Some(tracks)
            }
            Err(error) => {
                // A close cancels it, which says nothing about the repository.
                if !error.is_cancelled() {
                    tracing::warn!(%error, "the counts against where marks send pushes");
                }
                None
            }
        }
    }

    pub fn refresh_status(self: &Arc<Self>) {
        self.read_status_from(self.status_read.stamp());
    }

    /// [`RepoSession::read_refs_from`] for the status pass.
    pub(super) fn read_status_from(self: &Arc<Self>, stamp: Stamp) {
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            // The rebuild is asked for inside the pass, as in
            // [`RepoSession::read_refs_from`].
            s.status_read
                .run_from(stamp, || async {
                    let reread = s.publish_status().await;
                    if reread == Reread::Moved {
                        s.refresh_log();
                    }
                    reread
                })
                .await;
        });
    }

    /// [`RepoSession::publish_status`] behind the status readers' single
    /// flight ([`ReadFlight`]) — the way in for all of them.
    /// `publish_status` lives in [`super::refresh_op`] and so cannot be
    /// private the way [`RepoSession::publish_refs`] is; nothing else may
    /// call it
    /// (`session_integration::the_ways_in_to_a_status_read_never_run_two_at_once`).
    pub(super) async fn read_status(self: &Arc<Self>) -> Reread {
        self.status_read.run(|| self.publish_status()).await
    }

    /// [`Self::read_status`] for a place taken when the caller was asked.
    pub(super) async fn read_status_at(self: &Arc<Self>, stamp: Stamp) -> Reread {
        self.status_read
            .run_from(stamp, || self.publish_status())
            .await
    }

    /// Reads the stash list behind its own flight ([`ReadFlight`]) and
    /// publishes it, answering with what it published ([`StashRead`]) —
    /// no list where the read failed (the failure is on the error surface).
    ///
    /// The one reader of the list: the listing and the walk, which draws
    /// each stash as a row, both ask here, so one pass answers whichever of
    /// them asked before it began, and a walk handed the listing's answer
    /// reads nothing while that answer still stands
    /// ([`Self::stashes_standing`]). The opening lists none of its own: its
    /// first pass's read is the listing (`refresh_opening`). A listing that
    /// moved (`StashRead::moved`) is a reason to walk, behind a focus and a
    /// write alike — `refs::load` does not read `refs/stash`, so a stash
    /// pushed or dropped outside moves no ref, HEAD or tree
    /// (`session_integration::refresh_reads`:
    /// `a_stash_dropped_outside_is_walked_off_when_the_window_comes_back`,
    /// `coming_back_to_nothing_new_walks_nothing`).
    pub(super) async fn read_stashes(self: &Arc<Self>) -> StashRead {
        let Some(workdir) = self.workdir() else {
            return StashRead::default();
        };
        self.stash_read
            .run(|| async {
                // Stamped before git is spawned, as in the refs pass
                // (`Standing::stamp`).
                let looked = Standing::stamp();
                let cancel = self.root_cancel.clone();
                match stash::load(&self.executor, &workdir, &cancel).await {
                    Ok(stashes) => {
                        self.read_well(FollowUp::Stashes.label());
                        self.stashes_listed(looked, &stashes);
                        let list = Arc::new(stashes);
                        let (listing, moved) = relock(&self.stash_listings).record(&list);
                        self.sink.event(SessionEvent::StashesLoaded {
                            stashes: list.as_ref().clone(),
                            looked,
                        });
                        StashRead {
                            list: Some(list),
                            looked,
                            listing,
                            moved,
                        }
                    }
                    Err(e) => {
                        self.fail_unasked(FollowUp::Stashes.label(), e);
                        StashRead {
                            looked,
                            ..StashRead::default()
                        }
                    }
                }
            })
            .await
    }

    /// The list `read` published, while it still speaks for the
    /// repository: no write has ended since it looked, and no listing has
    /// published since. Held past either, it would hand a walk a stash that
    /// is gone — the walk names each stash's commit on its command line, so
    /// a dropped one is drawn back while its object lasts — and that walk,
    /// asked last, would replace the one that drew the drop
    /// (`a_focus_does_not_walk_a_stash_list_a_newer_one_replaced`).
    pub(super) fn stashes_standing(&self, read: StashRead) -> Option<Arc<Vec<StashEntry>>> {
        let list = read.list?;
        let newest = relock(&self.stash_listings).newest();
        (read.listing == newest && self.standing.current(read.looked)).then_some(list)
    }

    /// The worktree listing behind its own flight, published, and the
    /// joins it asks for — not the walk, which the caller folds into the
    /// one it makes for everything it read ([`Listed`]). Every caller the
    /// pass answers gets the same news ([`WorktreeRead`]) and waits for the
    /// same joins.
    pub(super) async fn read_worktrees(self: &Arc<Self>) -> Listed {
        let Some(repo) = self.repo_info() else {
            return Listed {
                failed: vec![FollowUp::Worktrees],
                ..Listed::default()
            };
        };
        let read = self
            .worktrees_read
            .run(|| async {
                // Stamped before git is spawned, as the stashes are.
                let looked = Standing::stamp();
                let cancel = self.root_cancel.clone();
                match crate::worktrees::load_in(&self.executor, &repo, &cancel).await {
                    Ok(listed) => {
                        self.read_well(FollowUp::Worktrees.label());
                        self.trees_listed(looked, &listed);
                        let worktrees = super::removals::left_out(listed.clone(), self);
                        let redraw = self.note_worktree_heads(&worktrees, &repo.workdir);
                        // The holds only from a listing no write has ended
                        // behind (`Standing::current`): one that looked before
                        // a worktree's removal answered would note it back,
                        // and the refs read that follows would draw its marks
                        // again. A write that moves the holds reads a listing
                        // behind itself (`AfterWrite::Worktrees`).
                        let news = if self.standing.current(looked) {
                            *relock(&self.worktrees_listed) = Arc::new(listed);
                            self.note_worktree_holders(&worktrees, &repo.workdir)
                        } else {
                            super::joins::WorktreeNews::default()
                        };
                        self.sink
                            .event(SessionEvent::WorktreesLoaded { worktrees, looked });
                        WorktreeRead {
                            published: true,
                            news,
                            redraw,
                        }
                    }
                    Err(e) => {
                        self.fail_unasked(FollowUp::Worktrees.label(), e);
                        WorktreeRead::default()
                    }
                }
            })
            .await;
        let mut listed = Listed {
            walk: read.news.walk || read.redraw == Redraw::Walk,
            lay: read.redraw == Redraw::Lay,
            ..Listed::default()
        };
        if !read.published {
            listed.failed.push(FollowUp::Worktrees);
        }
        if read.news.joins {
            match self.read_refs().await {
                Reread::Moved => listed.walk = true,
                Reread::Same => {}
                Reread::Failed => listed.failed.push(FollowUp::Refs),
            }
        }
        listed
    }

    /// The stash and worktree listings together, for a caller that walks
    /// once behind both.
    pub(super) async fn read_listings(self: &Arc<Self>) -> (StashRead, Listed) {
        let (stashes, mut listed) = tokio::join!(self.read_stashes(), self.read_worktrees());
        if stashes.list.is_none() {
            listed.failed.push(FollowUp::Stashes);
        }
        (stashes, listed)
    }
}

/// What a refs pass goes by ([`RepoSession::list_refs`]).
struct Listing {
    /// When the listing looked ([`Standing::stamp`]).
    looked: u64,
    refs: Vec<RefEntry>,
    head: HeadState,
    /// The local branches renamed since the held snapshot, by old and new
    /// short name.
    renamed: Vec<(crate::Name, crate::Name)>,
}

/// What a listing read behind a write, a refresh or this tree's paced
/// read left to its caller:
/// whether the history has to be walked for it, and the reads that did not
/// land.
#[derive(Debug, Default)]
pub(super) struct Listed {
    pub(super) walk: bool,
    /// The other worktrees' rows moved with no history to walk — a worktree
    /// gone from the listing, or one it says stands elsewhere: the graph on
    /// screen is laid again ([`RepoSession::relay_screen`]) where nothing
    /// else asks for a walk, which lays them too.
    pub(super) lay: bool,
    pub(super) failed: Vec<FollowUp>,
}
