//! What is read for the page once a write has landed: what a notice, a
//! question or the discard log's seat is told from.

use super::writes::{MoveSeen, RefNow, ref_now};
use super::*;

impl RepoSession {
    /// Tells the discard log a write left `before` where only git's reflogs
    /// reach it now — neither HEAD, a branch nor a remote-tracking branch
    /// holds it — which is what the log lists of a move (`discards`) and what lights
    /// its seat. One walk, stopped at the first such commit. **Not against
    /// the tags**: every tag is an object to read before the walk starts,
    /// seconds at tens of thousands of them on every write that moves HEAD,
    /// so a commit only a tag holds lights the seat for an entry the log
    /// does not list (as does one only the stash or another worktree's
    /// detached HEAD holds). A failure here fails nothing: the write landed.
    ///
    /// Asked after amend, reset, the rebase family, pull, `Move <branch> to <remote branch>`,
    /// leaving a detached HEAD and a continue that ends a rebase; a checkout
    /// off a branch does not count HEAD, which the branch still holds.
    pub(super) async fn tell_if_left(
        &self,
        exec: &GitExecutor,
        repo: &RepoInfo,
        before: &[Oid],
        cancel: &CancellationToken,
    ) {
        if before.is_empty() {
            return;
        }
        let cmd = GitCommand::new()
            .cwd(&repo.workdir)
            .args(["rev-list", "-1"])
            .args(before.iter().map(Oid::to_hex))
            .args(["--not", "HEAD", "--branches", "--remotes", "--"]);
        match exec.run(cmd, cancel).await {
            Ok(out) if !out.stdout_utf8().trim().is_empty() => {
                self.sink.event(SessionEvent::DiscardsChanged {
                    restored: Vec::new(),
                });
            }
            Ok(_) => {}
            Err(error) => tracing::warn!(%error, "whether a write left commits behind"),
        }
    }
}

/// What a landed move wrote over beyond the tip `seen` names: commits written
/// to the branch from outside after it was shown or read
/// (`branch::written_over`). Said, and the discard log told, which lists the
/// move's line with them (`SessionEvent::MoveRanOver`). A failure fails
/// nothing: the move landed.
pub(super) async fn tell_what_it_wrote_over(
    session: &RepoSession,
    exec: &GitExecutor,
    repo: &RepoInfo,
    local: &str,
    seen: MoveSeen,
    cancel: &CancellationToken,
) {
    match branch::written_over(exec, &repo.workdir, local, seen.tip, seen.onto, cancel).await {
        Ok(0) => {}
        Ok(count) => {
            session.sink.event(SessionEvent::DiscardsChanged {
                restored: Vec::new(),
            });
            session.sink.event(SessionEvent::MoveRanOver {
                local: local.to_string(),
                count,
            });
        }
        Err(error) => tracing::warn!(%error, "what a move of the current branch wrote over"),
    }
}

/// A landed move whose start stands elsewhere now — moved by a fetch since
/// the answer, or while the move was on its way — asks whether to follow it
/// (`SessionEvent::MoveNeedsAsk::follow`), over the commit the branch landed
/// on. A failure fails nothing: the move landed.
pub(super) async fn ask_to_follow(
    session: &RepoSession,
    exec: &GitExecutor,
    repo: &RepoInfo,
    local: &str,
    start: &str,
    landed: Oid,
    cancel: &CancellationToken,
) {
    let own = format!("refs/heads/{local}");
    let read = async {
        let (now, start_at) = commit::two_commits(exec, &repo.workdir, &own, start, cancel).await?;
        if now != landed || start_at == landed {
            return Ok(None);
        }
        let lost = commit::count_beyond(
            exec,
            &repo.workdir,
            &landed.to_hex(),
            &start_at.to_hex(),
            cancel,
        )
        .await?;
        Ok::<_, GitError>(Some((start_at, lost)))
    };
    match read.await {
        Ok(Some((start_at, lost))) => session.sink.event(SessionEvent::MoveNeedsAsk {
            local: local.to_string(),
            start: start.to_string(),
            lost,
            seen: MoveSeen {
                tip: landed,
                onto: start_at,
            },
            follow: true,
        }),
        Ok(None) => {}
        Err(error) => tracing::warn!(%error, "where the start of a landed move stands"),
    }
}

/// What a landed merge or rebase (`rebase`) of the row `pressed`, which
/// took the row's commit, tells where the row's branch or remote branch
/// points to another commit by then — moved since the press:
/// [`SessionEvent::RowRefMoved`]; `None` for nothing to tell. A ref not in this clone (a tag only a
/// remote carries, one deleted since) is not told: the row's commit went in,
/// titled by the ref (`merge_target`), and nothing points elsewhere. Nor is
/// a tag standing elsewhere (user decision — ask before changing): a tag
/// once cut is next to never moved, and the graph draws a remote's reading
/// of one beside a tag here on another commit, so a tag here elsewhere is
/// no sign it moved. `now` is the ref read after the landing
/// ([`ref_after`]), as nothing holds it still before it.
pub(super) fn row_moved(
    rebase: bool,
    pressed: &integrate::Pressed,
    now: RefNow,
) -> Option<SessionEvent> {
    let elsewhere = now.at.is_some_and(|at| at != pressed.oid);
    (now.space != refs::RefNamespace::Tag && elsewhere).then(|| SessionEvent::RowRefMoved {
        rebase,
        space: now.space,
        name: now.shown,
        row: pressed.oid,
    })
}

/// The row `pressed`'s ref read once its write landed ([`ref_now`]);
/// `None` for a row that drew none, or a read that failed — which tells
/// nothing: the write landed.
pub(super) async fn ref_after(
    exec: &GitExecutor,
    repo: &RepoInfo,
    pressed: &integrate::Pressed,
    cancel: &CancellationToken,
) -> Option<RefNow> {
    let full = pressed.name.as_deref()?;
    ref_now(exec, repo, full, cancel)
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "where the pressed row's ref stands after its write");
            None
        })
}

/// Whether the merge that landed as `landing` took `commit`: the stopped
/// merge's `MERGE_HEAD`, or HEAD itself (a fast-forward) or a parent the
/// merge commit brought in. A read that fails answers that it did.
pub(super) async fn merge_took(
    exec: &GitExecutor,
    repo: &RepoInfo,
    commit: Oid,
    landing: integrate::Landing,
    cancel: &CancellationToken,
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
    let Ok(out) = exec.run(cmd, cancel).await else {
        return true;
    };
    let line = out.stdout_utf8();
    let mut ids = line.split_whitespace();
    let head = ids.next();
    head.into_iter()
        .chain(ids.skip(1))
        .any(|id| id == commit.to_hex())
}
