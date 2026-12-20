//! What operation stands as the turn of a write comes that git would have act
//! on it, checked against the one its press was made on ([`stop_stands`],
//! [`none_stands`]).

use super::*;
use crate::integrate::StopSeen;
use crate::report::StopPress;

/// Refuses the write — `press`, made on the stop `seen` — before git runs
/// anything where another stands ([`StopSeen::holds`]). What stands is read
/// off the git directory, so this is asked last of all, behind where HEAD
/// stands; a command that reads for itself first asks it behind that (the
/// `held` of `commit::commit`, `stash::push`, `stage::unstage_all`).
pub(super) async fn stop_stands(
    exec: &GitExecutor,
    repo: &RepoInfo,
    seen: &StopSeen,
    press: StopPress,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let standing = opstate::detect_in(exec, repo, cancel).await?;
    seen.holds(press, "", &standing, &repo.git_dir)
}

/// [`stop_stands`] for a press offered with no operation standing
/// (`menu::Why::StoppedOperation`): one that stands by its turn refuses it,
/// whatever the press saw.
///
/// git's own refusal is not one to leave it to (measured on 2.55). It merges
/// and pulls over a settled revert, dropping its marker or its message;
/// replays over a merge, a pick or a revert settled to nothing, ending it or
/// leaving it standing on commits of another line; and lays a merge, a pick or
/// a revert into a rebase stopped with nothing staged. What it does turn down,
/// a rewrite over staged work of a merge's among it, it words as a dirty tree.
pub(super) async fn none_stands(
    exec: &GitExecutor,
    repo: &RepoInfo,
    press: StopPress,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    stop_stands(exec, repo, &StopSeen::default(), press, cancel).await
}
