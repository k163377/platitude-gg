//! `git clone`.

use std::path::Path;
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor};

/// `git clone <url> <into>`, where `into` is the folder the worktree
/// becomes.
///
/// The destination is always named, or the caller would have to parse
/// git's human-facing `Cloning into '…'`, and only machine-readable output
/// is parsed (core.md §git サブプロセス規約).
///
/// The parent is the working directory, so git's refusals name the
/// destination as the dialog spells it. git makes missing leading folders
/// and refuses a non-empty destination; that comes back untouched in
/// [`GitError::Failed`] — a destination taken or a URL that does not
/// answer alike, and those words are the dialog's.
///
/// The one write with no session: it goes through no `RepoSession` queue,
/// and its one caller is the app's `Hub::clone_repo`.
pub async fn clone(
    executor: &GitExecutor,
    url: &str,
    into: &Path,
    timeout: Duration,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new()
        .args(["clone", "--"])
        .arg(url)
        .arg(into)
        .timeout(timeout)
        .paced_elsewhere();
    // Only an existing parent: a missing working directory fails the run
    // before git can say anything.
    let cmd = match into.parent() {
        Some(parent) if crate::repo::folder_stands(parent).await => cmd.cwd(parent),
        _ => cmd,
    };
    executor.run(cmd, cancel).await.map(|_| ())
}

/// What to call the folder a clone of `url` would go into — the name the
/// dialog offers before anybody types one.
///
/// Only a prefill, not a second `guess_dir_name`: [`clone`] always names
/// its destination. The answer is the last segment, cut where the platform
/// ends a folder (off Windows a backslash is a letter of the name), with one
/// `.git` taken off. `""` where nothing reads as a name, which leaves the
/// box empty and the accept button refusing.
pub fn folder_name_for(url: &str) -> String {
    // A trailing separator names the same repository.
    let trimmed = url.trim().trim_end_matches(std::path::is_separator);
    // `:` ends the host of the scp-like form (`git@host:repo.git`), where
    // no slash separates host from path at all.
    let last = trimmed
        .rsplit(|c| std::path::is_separator(c) || c == ':')
        .next()
        .unwrap_or(trimmed)
        .trim();
    // One suffix only: a repository really called `repo.git.git`
    // is served from `repo.git.git.git`.
    last.trim_suffix(".git").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The token is spent, so no git runs: what is left is the question
    /// about the parent.
    #[test]
    fn the_parent_is_asked_after_off_the_runtime_s_workers() {
        let dir = crate::temp::dir();
        let into = dir.path().join("repo");
        let executor = GitExecutor::new(crate::process::path_git());
        let cancel = CancellationToken::new();
        cancel.cancel();
        let cloning = clone(
            &executor,
            "file:///nowhere",
            &into,
            Duration::from_mins(1),
            &cancel,
        );
        let answer = crate::wait::answered_off_the_workers("the clone", cloning);
        assert!(
            matches!(answer, Err(GitError::Cancelled { .. })),
            "{answer:?}"
        );
    }

    #[test]
    fn the_name_offered_is_the_last_segment_without_its_git_suffix() {
        for (url, name) in [
            ("https://github.com/you/repo.git", "repo"),
            ("https://github.com/you/repo", "repo"),
            ("https://github.com/you/repo.git/", "repo"),
            ("git@github.com:you/repo.git", "repo"),
            ("git@github.com:repo.git", "repo"),
            ("ssh://git@host:2222/srv/repo.git", "repo"),
            ("file:///C:/dev/repo", "repo"),
            #[cfg(windows)]
            (r"C:\dev\repo.git", "repo"),
            #[cfg(not(windows))]
            (r"/srv/we\ird.git", r"we\ird"),
            ("/srv/git/repo.git", "repo"),
            ("  https://host/you/repo.git  ", "repo"),
            ("https://host/you/repo.git.git", "repo.git"),
        ] {
            assert_eq!(folder_name_for(url), name, "{url}");
        }
    }

    /// The empty box is what refuses accept; a guessed name would be one
    /// somebody has to notice and delete.
    #[test]
    fn a_url_with_no_name_in_it_offers_none() {
        for url in ["", "   ", ".git", "/", "  /  "] {
            assert_eq!(folder_name_for(url), "", "{url}");
        }
    }
}
