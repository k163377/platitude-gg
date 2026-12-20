//! What operation stands as the turn of a write comes that git would have act
//! on it, checked against the one its press was made on ([`stop_stands`],
//! [`none_stands`]).

use super::*;
use crate::integrate::StopSeen;
use crate::report::StopPress;

/// Refuses the write — `press`, made on the stop `seen` — before git runs
/// anything where another stands ([`StopSeen::holds`]). What stands is read
/// off the git directory, so this is asked last of all.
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
pub(super) async fn none_stands(
    exec: &GitExecutor,
    repo: &RepoInfo,
    press: StopPress,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    stop_stands(exec, repo, &StopSeen::default(), press, cancel).await
}
