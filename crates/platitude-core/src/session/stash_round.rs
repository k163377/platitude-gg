//! The stash out and back that both carries (a move, a rewrite over a
//! dirty tree) go through; [`super::build`] puts the steps in order. One
//! place because the hard parts are shared: which entry is ours to touch,
//! and what a non-zero `pop` actually did.

use super::*;

/// Stashes the whole working tree out of a move's way, answering the entry
/// of ours it made — `None` where it made none: a clean tree (cleaned from a
/// terminal since the refusal) stashes nothing while exiting 0, and the
/// entry on top is then somebody else's.
///
/// The moves put the entry back by its commit ([`stash::pop`]), not as
/// `stash@{0}`: the move between can take long enough for another worktree
/// or program to stash on top of it.
pub(super) async fn stash_everything(
    executor: &GitExecutor,
    repo: &RepoInfo,
    cancel: &CancellationToken,
) -> Result<Option<Oid>, GitError> {
    let options = stash::PushOptions {
        include_untracked: true,
        keep_index: false,
        staged_only: false,
    };
    let before = stash::tip(executor, &repo.workdir, cancel).await?;
    stash::push(executor, &repo.workdir, "", options, &[], cancel).await?;
    let after = stash::tip(executor, &repo.workdir, cancel).await?;
    if after == before {
        return Ok(None);
    }
    Ok(after.and_then(|hex| Oid::from_hex_str(&hex).ok()))
}

/// Puts the carried work back once the move or the rewrite has landed,
/// keeping the staged/unstaged split for as long as git will take it.
/// `entry` is the one [`stash_everything`] made.
///
/// A non-zero exit is judged by the working tree ([`conflicts_now`]):
/// unmerged paths mean the restore landed and awaits settling — the
/// screen is the conflicted file rows, and git keeps the entry; otherwise
/// it did nothing, and the split is given up on (below) or git's message
/// goes through. The stash emptied the tree, so any unmerged path came
/// from the restore.
pub(super) async fn pop_back_split_first(
    executor: &GitExecutor,
    repo: &RepoInfo,
    entry: Oid,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let kept_index = stash::pop_with_index(executor, &repo.workdir, entry, cancel).await;
    if kept_index.is_ok() || conflicts_now(executor, repo, cancel).await? {
        return Ok(());
    }
    // git refuses `--index` outright when the staged half collides
    // ("conflicts in index. Try without --index.") and leaves everything in
    // place; its advice is the fallback, losing only the staged/unstaged
    // split.
    match stash::pop(executor, &repo.workdir, entry, cancel).await {
        Ok(()) => Ok(()),
        Err(error) => {
            if conflicts_now(executor, repo, cancel).await? {
                Ok(())
            } else {
                Err(error)
            }
        }
    }
}

/// Best-effort restore after a move or replay that failed outright (an
/// `Err`, including refusals the classifiers do not know), before the
/// caller surfaces git's error. If the pop of `entry` (the one
/// [`stash_everything`] made) fails too it is logged and the entry stays
/// in the stash list: the original error is the one worth showing.
pub(super) async fn pop_back_after_failure(
    executor: &GitExecutor,
    repo: &RepoInfo,
    entry: Oid,
    cancel: &CancellationToken,
) {
    if let Err(error) = stash::pop(executor, &repo.workdir, entry, cancel).await {
        tracing::warn!(
            %error,
            "the switch failed and the stashed work could not be popped back; \
             it remains in the stash list"
        );
    }
}

/// Whether the working tree has unmerged paths right now — what tells a
/// conflicting `stash pop` from a refusal, which exit alike up to 2.55 (1)
/// and apart from 2.56 (1 against 128).
pub(super) async fn conflicts_now(
    executor: &GitExecutor,
    repo: &RepoInfo,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    Ok(status::load(executor, &repo.workdir, cancel)
        .await?
        .has_conflicts())
}
