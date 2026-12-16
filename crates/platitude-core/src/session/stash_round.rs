//! The stash out and back that both carries (a move, a rewrite over a
//! dirty tree) go through; [`super::build`] puts the steps in order. One
//! place because the hard parts are shared: which entry is ours to touch,
//! and what a non-zero `pop` actually did — which a stash entry's apply
//! (`stash_landing`) and another worktree's (`carried_apply`) read the
//! same way ([`landing_on`]).

use super::*;
use crate::status::StatusItem;
use std::collections::HashSet;

/// Stashes the whole working tree out of a move's way, answering the entry
/// of ours it made — `None` where it made none: a clean tree (cleaned from
/// a terminal since the refusal, or stashed by another git just before)
/// stashes nothing while exiting 0.
///
/// **Ours is the entry the push itself made, told by a mark of its own**
/// (`stash::push_marked`): the list is shared with every worktree and
/// program, and another can put an entry on it before the push or after it
/// — one holding the same work on the same commit, where another git
/// stashed it first. Neither where an entry stands in the list nor what it
/// holds says who made it; the committer the push makes its commits under,
/// one this push alone uses, does. A carry left standing shows that mark as
/// its committer (user decision — ask before changing).
///
/// The moves put the entry back by its commit ([`stash::pop`]), not as
/// `stash@{0}`: the move between can take long enough for another worktree
/// or program to stash on top of it.
pub(super) async fn stash_everything(
    executor: &GitExecutor,
    repo: &RepoInfo,
    cancel: &CancellationToken,
) -> Result<Option<Oid>, GitError> {
    let mark = push_mark();
    stash::push_marked(executor, &repo.workdir, &mark, cancel).await?;
    let ours = stash::marked(executor, &repo.workdir, &mark, cancel).await?;
    Ok(ours.first().copied())
}

/// A mark no other push uses ([`stash_everything`]): this process, the
/// time, and a count.
fn push_mark() -> String {
    static PUSHES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let count = PUSHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    format!("carry-{}-{nanos}-{count}", std::process::id())
}

/// Puts the carried work back once the move or the rewrite has landed,
/// keeping the staged/unstaged split for as long as git will take it.
/// `entry` is the one [`stash_everything`] made.
///
/// A non-zero exit is judged by the working tree, which the stash emptied
/// ([`pop_left`]): a restore that landed on conflicts awaits settling — the
/// screen is the conflicted file rows, or none where a recorded resolution
/// settled them, and git keeps the entry; no tracked file changed means
/// git turned the split down before writing anything, and the split is
/// given up on (below); a restore git began and did not finish — its untracked files
/// turned down by a file the move brought where one goes, after the rest
/// went back — stays as git left it, the move done and what did not come
/// back still in the entry (デザイン規約 §未コミット変更がある状態での移動),
/// with git's words. A second apply then would meet the files the first put
/// back.
pub(super) async fn pop_back_split_first(
    executor: &GitExecutor,
    repo: &RepoInfo,
    entry: Oid,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let kept_index = stash::pop_with_index(executor, &repo.workdir, entry, cancel).await;
    let Err(refused) = kept_index else {
        return Ok(());
    };
    match pop_left(executor, repo, entry, cancel).await? {
        PopLeft::Landed => return Ok(()),
        PopLeft::Part => return Err(refused),
        PopLeft::Nothing => {}
    }
    // git refuses `--index` outright when the staged half collides
    // ("conflicts in index. Try without --index.") and leaves everything in
    // place; its advice is the fallback, losing only the staged/unstaged
    // split.
    match stash::pop(executor, &repo.workdir, entry, cancel).await {
        Ok(()) => Ok(()),
        Err(error) => match pop_left(executor, repo, entry, cancel).await? {
            PopLeft::Landed => Ok(()),
            PopLeft::Nothing | PopLeft::Part => Err(error),
        },
    }
}

/// What a pop of `entry` that answered non-zero left in the tree the stash
/// emptied ([`pop_left`]).
enum PopLeft {
    /// Nothing written: git turned it down.
    Nothing,
    /// Landed on conflicts, git keeping the entry.
    Landed,
    /// Begun and not finished: an untracked file of the entry turned down.
    Part,
}

/// [`PopLeft`] of a pop of `entry`, read off the tree the stash emptied.
/// Unmerged paths are a landing. No tracked file changed and none of the
/// entry's untracked files standing untracked as it holds them is nothing
/// written: another program can make a file of its own as the move runs,
/// and the move can bring a tracked one where the entry's goes. Else every
/// untracked file of the entry standing as it holds them is a landing — a
/// conflict `rerere.autoupdate` settled leaves nothing unmerged, puts the
/// untracked files back after it and still answers 1 (measured on 2.55) —,
/// where one turned down is a restore git did not finish.
async fn pop_left(
    executor: &GitExecutor,
    repo: &RepoInfo,
    entry: Oid,
    cancel: &CancellationToken,
) -> Result<PopLeft, GitError> {
    let left = status::load(executor, &repo.workdir, cancel).await?;
    if left.has_conflicts() {
        return Ok(PopLeft::Landed);
    }
    let untracked: HashSet<&str> = left
        .items
        .iter()
        .filter_map(|item| match item {
            StatusItem::Untracked { path } => Some(path.as_str()),
            _ => None,
        })
        .collect();
    let back =
        super::stash_landing::untracked_back(executor, repo, entry, &untracked, cancel).await?;
    let tracked = left
        .items
        .iter()
        .any(|item| matches!(item, StatusItem::Tracked { .. }));
    Ok(if !tracked && !back.any {
        PopLeft::Nothing
    } else if back.all {
        PopLeft::Landed
    } else {
        PopLeft::Part
    })
}

/// The tree the index holds: what `git stash apply` merges an entry onto,
/// written as the apply writes it first (`write_index_as_tree`). Only of a
/// settled index: `write-tree` turns unmerged paths down.
pub(super) async fn index_tree(
    executor: &GitExecutor,
    repo: &RepoInfo,
    cancel: &CancellationToken,
) -> Result<Oid, GitError> {
    let cmd = GitCommand::new().cwd(&repo.workdir).arg("write-tree");
    let out = executor.run(cmd, cancel).await?;
    Oid::from_hex_str(out.stdout_utf8().trim()).map_err(|_| GitError::UnexpectedOutput {
        command: "git write-tree".to_string(),
        message: "no object id came back".to_string(),
    })
}

/// The paths standing unmerged after an apply that answered non-zero from
/// the settled index `before` ([`index_tree`]), where it landed — the index
/// moved under it: unmerged paths, or a resolution `rerere.autoupdate`
/// staged, which leaves none and still answers 1. `None` for a refusal,
/// which writes nothing. A read that fails is no answer either way, and
/// comes back as that failure: never a refusal. From an index that was not
/// settled there is nothing to read — git turns an apply down outright on
/// unmerged paths, and the ones standing afterwards are the old ones.
///
/// Another git that takes the index's lock under the apply and holds it
/// still fails this `write-tree` as well (up to 2.56), and that failure is
/// the answer: the result goes unconfirmed, with no retry and no reading
/// made for it (user decision — ask before changing). git's words for the
/// lock are no evidence that nothing landed: an apply takes the index's
/// lock at several of its steps, the last after the files were written, and
/// is refused at each in the same words.
pub(super) async fn landing_on(
    executor: &GitExecutor,
    repo: &RepoInfo,
    before: Oid,
    cancel: &CancellationToken,
) -> Result<Option<Vec<String>>, GitError> {
    let now = status::load_tracked(executor, &repo.workdir, cancel).await?;
    let conflicted: Vec<String> = now
        .items
        .iter()
        .filter(|item| matches!(item, StatusItem::Unmerged { .. }))
        .map(|item| item.path().to_string())
        .collect();
    if conflicted.is_empty() && index_tree(executor, repo, cancel).await? == before {
        return Ok(None);
    }
    Ok(Some(conflicted))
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
