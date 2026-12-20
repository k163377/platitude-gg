//! What is read for the page alone once git has answered a write
//! ([`PageRead`]): what a notice, a question, the discard log's seat or a
//! tag's badge is told from, and what a rewrite's commits became, which the
//! page follows. The write's answer stands whatever such a read finds, and
//! one that fails fails nothing.
//!
//! **A write leaves word of these reads and makes none of them**
//! ([`RepoSession::owe_page`]): the queue makes them, in the order they were
//! left, on the token of the page the write was asked on
//! (`Abandoned::page`). **So nothing is read for a page that has been left**
//! (user decision — ask before changing), whichever write owed it: the
//! token is the one place that says so, for these and for the reads behind
//! the answer alike (`write::settle`). Left is
//!
//! * its tab closed, another tab brought in front of it, or the window
//!   closed: each closes the session;
//! * the writes given up on in the wait to leave
//!   (`RepoSession::abandon_asked_writes`), from that press on — the close
//!   only follows it, and a local write git is running answers in between;
//! * the tab stood in another worktree, or opened again in its own on
//!   another git, which closes the session too. The page stays there, but
//!   says nothing of what landed behind the session left: its seat is not
//!   lit either, and the discard log — one for the whole repository — lists
//!   what went when it is opened.
//!
//! A road off the tab that still waits for the writes has not left it: one
//! of them failing keeps the page. It waits for git's answer and not for
//! these reads, though (`write::git_answered`).
//!
//! **Made ahead of `WriteFinished`**: a listing that looked after the
//! number the answer carries (`reads_from`) has to be joined with the tags
//! as the remote has them now, or the row of a tag deleted over there would
//! come back for a round trip; and a notice stands as its write's answer
//! lands, its commands among the write's rows in the command log.
//!
//! Not here, being parts of the write: what goes on the discard record and
//! the reads it is made from (`discard_record`), what tells a landing from a
//! stop or a refusal, and the putting back. Those run on the write's own
//! token, to their end.

use super::writes::{MoveSeen, ref_now};
use super::*;
use crate::rewritten;

/// One thing a write leaves to be read for the page (module doc).
#[derive(Debug)]
pub(super) enum PageRead {
    /// Whether the commits a write moved off are left where only git's
    /// reflogs reach them — neither HEAD, a branch nor a remote-tracking
    /// branch holds one — which is what the discard log lists of a move
    /// (`discards`) and what lights its seat
    /// ([`SessionEvent::DiscardsChanged`]). One walk, stopped at the first
    /// such commit. **Not against the tags**: every tag is an object to read
    /// before the walk starts, seconds at tens of thousands of them on every
    /// write that moves HEAD, so a commit only a tag holds lights the seat
    /// for an entry the log does not list (as does one only the stash or
    /// another worktree's detached HEAD holds).
    ///
    /// Owed by amend, reset, the rebase family, `Move <branch> to <remote
    /// branch>`, leaving a detached HEAD and a continue that ends a rebase; a
    /// checkout off a branch does not count HEAD, which the branch still
    /// holds (`RepoSession::moving_off`).
    LeftBehind(Vec<Oid>),
    /// What a landed move of `local` wrote over beyond the tip `seen` names:
    /// commits written to the branch from outside after it was shown or read
    /// (`branch::written_over`). Said ([`SessionEvent::MoveRanOver`]), and
    /// the discard log told, which lists the move's line with them.
    WroteOver { local: String, seen: MoveSeen },
    /// Whether the `start` of a move that landed on `landed` stands
    /// elsewhere now — moved by a fetch since the answer, or while the move
    /// was on its way: asks whether to follow it
    /// (`SessionEvent::MoveNeedsAsk::follow`), over the commit the branch
    /// landed on.
    StartMovedOn {
        local: String,
        start: String,
        landed: Oid,
    },
    /// Where the ref of the row a merge was pressed on stands, the merge
    /// having come to rest as `landing`: told where the merge took the row's
    /// commit and the ref stands elsewhere ([`row_moved`]). Not where git
    /// read the name on another commit than the row's, in the stretch between
    /// the write's read of it and its own: that merge took the ref as it
    /// stands, and nothing points elsewhere.
    MergedRow {
        on: integrate::Pressed,
        landing: integrate::Landing,
    },
    /// The same of the row a rebase went onto, handed to git as its commit.
    RebasedRow { onto: integrate::Pressed },
    /// Whose the reading `reading` is, as the remotes read now, git having
    /// set the branch `local` made off it to track nothing
    /// ([`SessionEvent::NotTracking`]).
    NotTracked {
        local: String,
        reading: remote::TrackingRef,
    },
    /// What `remote` — every remote where `None` — carries under
    /// `refs/tags/` now ([`RepoSession::read_remote_tags`]). Owed by a push
    /// refused for a name standing elsewhere over there too.
    FarTags { remote: Option<String> },
    /// The commit a landed reword of `from` made, on the first-parent line
    /// of `on` (`commit::reworded`): what `from` became
    /// ([`SessionEvent::WriteRewrote`]), where the reword was an amend.
    /// Read after git, not off HEAD, so a commit landed on top since is not
    /// taken for it.
    Reworded { from: Oid, on: String },
    /// What a landed plan onto `onto` made of the commits it `laid` off the
    /// tip `tip` ([`SessionEvent::WriteRewrote`]).
    Replayed {
        onto: String,
        tip: Oid,
        laid: rewritten::Laid,
    },
    /// The same of a landed rebase onto the commit `onto`, whose todo git
    /// wrote.
    Rebased { onto: Oid, tip: Oid },
}

impl RepoSession {
    /// Leaves word of a read for the page behind the write running now.
    /// Called from inside the write's own task, as [`Self::owe_status`] is,
    /// once git has answered what the read is about.
    pub(super) fn owe_page(&self, read: PageRead) {
        relock(&self.page_owed).push(read);
    }

    /// Whether the page the write running now was asked on has been left.
    pub(super) fn page_left(&self) -> bool {
        relock(&self.abandoned).page.is_cancelled()
    }

    /// Makes the reads the write just answered left for its `page`: none is
    /// started once that has been left, and one under way dies with it.
    /// `exec` is the write's own handle, so their commands are its rows.
    pub(super) async fn read_for_the_page(
        &self,
        exec: &GitExecutor,
        repo: &RepoInfo,
        page: &CancellationToken,
    ) {
        let owed = std::mem::take(&mut *relock(&self.page_owed));
        for read in owed {
            if page.is_cancelled() {
                tracing::debug!(?read, "not read: the page has been left");
                continue;
            }
            let what = format!("{read:?}");
            match self.page_read(read, exec, repo, page).await {
                Ok(()) => {}
                Err(error) if error.is_cancelled() => {
                    tracing::debug!(what, "given up: the page has been left");
                }
                Err(error) => tracing::warn!(what, %error, "a read for the page failed"),
            }
        }
    }

    /// The commits the write running now is about to move off, for
    /// [`PageRead::LeftBehind`]: what each of `revs` names (`HEAD`, a branch
    /// moved from under another's HEAD) — none for a name that names no
    /// commit. Read ahead of git for the page alone, so a write whose page
    /// was left while it waited its turn reads none.
    pub(super) async fn moving_off(
        &self,
        exec: &GitExecutor,
        repo: &RepoInfo,
        revs: &[String],
    ) -> Result<Vec<Oid>, GitError> {
        let page = relock(&self.abandoned).page.clone();
        let mut found = Vec::new();
        for rev in revs {
            if page.is_cancelled() {
                return Ok(Vec::new());
            }
            match crate::discards::commit_of(exec, &repo.workdir, rev, &page).await {
                Ok(commit) => found.extend(commit),
                Err(error) if error.is_cancelled() => return Ok(Vec::new()),
                Err(error) => return Err(error),
            }
        }
        Ok(found)
    }

    async fn page_read(
        &self,
        read: PageRead,
        exec: &GitExecutor,
        repo: &RepoInfo,
        page: &CancellationToken,
    ) -> Result<(), GitError> {
        match read {
            PageRead::LeftBehind(before) => self.tell_if_left(exec, repo, &before, page).await,
            PageRead::WroteOver { local, seen } => {
                self.tell_what_it_wrote_over(exec, repo, local, seen, page)
                    .await
            }
            PageRead::StartMovedOn {
                local,
                start,
                landed,
            } => {
                self.ask_to_follow(exec, repo, local, start, landed, page)
                    .await
            }
            PageRead::MergedRow { on, landing } => {
                if let Some(moved) = row_moved(false, &on, exec, repo, page).await?
                    && merge_took(exec, repo, on.oid, landing, page).await
                {
                    self.sink.event(moved);
                }
                Ok(())
            }
            PageRead::RebasedRow { onto } => {
                if let Some(moved) = row_moved(true, &onto, exec, repo, page).await? {
                    self.sink.event(moved);
                }
                Ok(())
            }
            PageRead::NotTracked { local, reading } => {
                self.tell_not_tracked(repo, local, reading, page).await;
                Ok(())
            }
            // What could not be read keeps its last answer, and says so
            // itself (`read_remote_tags`).
            PageRead::FarTags { remote } => {
                let timeout = self.network_timeout();
                self.read_remote_tags(exec, &repo.workdir, remote.as_deref(), timeout, page)
                    .await;
                Ok(())
            }
            PageRead::Reworded { from, on } => {
                let found = crate::commit::reworded(exec, &repo.workdir, &from, &on, page).await?;
                if found.is_none() {
                    tracing::debug!(%on, "the reworded commit is not on the branch");
                }
                self.tell_rewrote(found.map(|to| (from, to)).into_iter().collect());
                Ok(())
            }
            PageRead::Replayed { onto, tip, laid } => {
                let workdir = &repo.workdir;
                let made = rewritten::by_todo(exec, workdir, &onto, &tip, &laid, page).await?;
                self.tell_rewrote(made);
                Ok(())
            }
            PageRead::Rebased { onto, tip } => {
                let onto = onto.to_hex();
                let made = rewritten::by_authorship(exec, &repo.workdir, &onto, &tip, page).await?;
                self.tell_rewrote(made);
                Ok(())
            }
        }
    }

    /// Says what the write under way made of the commits it laid again
    /// ([`SessionEvent::WriteRewrote`]), where it laid any.
    fn tell_rewrote(&self, became: Vec<(Oid, Oid)>) {
        if became.is_empty() {
            return;
        }
        match self.running_write() {
            Some(write) => self.sink.event(SessionEvent::WriteRewrote {
                id: write.id,
                became,
            }),
            None => tracing::warn!("a rewrite was told with no write being served"),
        }
    }

    async fn tell_if_left(
        &self,
        exec: &GitExecutor,
        repo: &RepoInfo,
        before: &[Oid],
        page: &CancellationToken,
    ) -> Result<(), GitError> {
        if before.is_empty() {
            return Ok(());
        }
        let cmd = GitCommand::new()
            .cwd(&repo.workdir)
            .args(["rev-list", "-1"])
            .args(before.iter().map(Oid::to_hex))
            .args(["--not", "HEAD", "--branches", "--remotes", "--"]);
        let out = exec.run(cmd, page).await?;
        if !out.stdout_utf8().trim().is_empty() {
            self.sink.event(SessionEvent::DiscardsChanged {
                restored: Vec::new(),
            });
        }
        Ok(())
    }

    async fn tell_what_it_wrote_over(
        &self,
        exec: &GitExecutor,
        repo: &RepoInfo,
        local: String,
        seen: MoveSeen,
        page: &CancellationToken,
    ) -> Result<(), GitError> {
        let MoveSeen { tip, onto } = seen;
        let count = branch::written_over(exec, &repo.workdir, &local, tip, onto, page).await?;
        if count > 0 {
            self.sink.event(SessionEvent::DiscardsChanged {
                restored: Vec::new(),
            });
            self.sink.event(SessionEvent::MoveRanOver { local, count });
        }
        Ok(())
    }

    async fn ask_to_follow(
        &self,
        exec: &GitExecutor,
        repo: &RepoInfo,
        local: String,
        start: String,
        landed: Oid,
        page: &CancellationToken,
    ) -> Result<(), GitError> {
        let own = format!("refs/heads/{local}");
        let (now, start_at) = commit::two_commits(exec, &repo.workdir, &own, &start, page).await?;
        if now != landed || start_at == landed {
            return Ok(());
        }
        let (from, to) = (landed.to_hex(), start_at.to_hex());
        let lost = commit::count_beyond(exec, &repo.workdir, &from, &to, page).await?;
        self.sink.event(SessionEvent::MoveNeedsAsk {
            local,
            start,
            lost,
            seen: MoveSeen {
                tip: landed,
                onto: start_at,
            },
            follow: true,
        });
        Ok(())
    }

    /// Remotes that cannot be read are the error surface's to say: the
    /// branch stands with no upstream, and nothing else would tell of it.
    async fn tell_not_tracked(
        &self,
        repo: &RepoInfo,
        local: String,
        reading: remote::TrackingRef,
        page: &CancellationToken,
    ) {
        let remotes = match self.remotes(&repo.workdir, page).await {
            Ok(remotes) => remotes,
            Err(error) => return self.fail("upstream", error),
        };
        let owners = remote::Owners::of_remotes(&remotes.list);
        let owning = owners.owning(reading.short());
        let fetchers = owners
            .fetchers(reading.short())
            .into_iter()
            .map(str::to_string)
            .collect();
        self.sink.event(SessionEvent::NotTracking {
            local,
            reading,
            owning,
            fetchers,
        });
    }
}

/// What a landed merge or rebase (`rebase`) of the row `pressed`, which
/// took the row's commit, tells where the row's branch or remote branch
/// points to another commit by then — moved since the press:
/// [`SessionEvent::RowRefMoved`]; `None` for nothing to tell. A row that
/// drew no ref has none to move. A ref not in this clone (a tag only a
/// remote carries, one deleted since) is not told: the row's commit went in,
/// titled by the ref (`writes::merge_target`), and nothing points elsewhere.
/// Nor is a tag standing elsewhere (user decision — ask before changing): a
/// tag once cut is next to never moved, and the graph draws a remote's
/// reading of one beside a tag here on another commit, so a tag here
/// elsewhere is no sign it moved. Read once it landed, as nothing holds the
/// ref still before it.
async fn row_moved(
    rebase: bool,
    pressed: &integrate::Pressed,
    exec: &GitExecutor,
    repo: &RepoInfo,
    page: &CancellationToken,
) -> Result<Option<SessionEvent>, GitError> {
    let Some(full) = pressed.name.as_deref() else {
        return Ok(None);
    };
    let Some(now) = ref_now(exec, repo, full, page).await? else {
        return Ok(None);
    };
    let elsewhere = now.at.is_some_and(|at| at != pressed.oid);
    Ok(
        (now.space != RefNamespace::Tag && elsewhere).then(|| SessionEvent::RowRefMoved {
            rebase,
            space: now.space,
            name: now.shown,
            row: pressed.oid,
        }),
    )
}

/// Whether the merge that landed as `landing` took `commit`: the stopped
/// merge's `MERGE_HEAD`, or HEAD itself (a fast-forward) or a parent the
/// merge commit brought in. A read that fails answers that it did.
async fn merge_took(
    exec: &GitExecutor,
    repo: &RepoInfo,
    commit: Oid,
    landing: integrate::Landing,
    page: &CancellationToken,
) -> bool {
    if landing == integrate::Landing::Stopped {
        return opstate::merge_heads(&repo.git_dir).is_none_or(|heads| heads.contains(&commit));
    }
    let cmd = GitCommand::new().cwd(&repo.workdir).args([
        "rev-list",
        "--no-walk",
        "--parents",
        "-1",
        "HEAD",
        "--",
    ]);
    let Ok(out) = exec.run(cmd, page).await else {
        return true;
    };
    let line = out.stdout_utf8();
    let mut ids = line.split_whitespace();
    let head = ids.next();
    head.into_iter()
        .chain(ids.skip(1))
        .any(|id| id == commit.to_hex())
}
