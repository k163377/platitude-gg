//! Error types for git execution and repository access.

use std::path::PathBuf;
use std::time::Duration;

use crate::report::WriteReport;

/// What [`GitError::GitNotFound`] says.
const GIT_NOT_FOUND: &str = "git executable not found on PATH";

/// Errors produced while locating, spawning or running the git CLI.
///
/// The `#[error]` sentences reach the screen verbatim and nothing on the
/// way renders markup: punctuate them as sentences, with no backticks
/// (the code chip is a menu row's form — デザイン規約 §git 用語のコード表記).
#[derive(Debug, thiserror::Error)]
pub enum GitError {
    /// The git executable is not where it was looked for.
    #[error("{GIT_NOT_FOUND}")]
    GitNotFound {
        #[source]
        source: std::io::Error,
    },

    /// Spawning the subprocess failed for a reason other than a missing binary.
    #[error("failed to spawn {command}: {source}")]
    Spawn {
        command: String,
        #[source]
        source: std::io::Error,
    },

    /// I/O failure while talking to a running subprocess.
    #[error("i/o error while running {command}: {source}")]
    Io {
        command: String,
        #[source]
        source: std::io::Error,
    },

    /// The command ran but exited with a non-zero status. `stderr` is passed
    /// through untouched: the app presents git's own message to the user.
    #[error("{command} exited with code {code}: {stderr}")]
    Failed {
        command: String,
        code: i32,
        stderr: String,
    },

    /// A write that did not happen and has something to say for itself —
    /// refused by the far side, a hook here, or git itself — with nothing
    /// half done, so the screen reports it (デザイン規約 §答えの要らない報せ).
    ///
    /// Logged the same as [`GitError::Failed`]; `report` is what the screen
    /// is made of, and its [`crate::report::ReportKind`] says which refusal
    /// this is.
    ///
    /// Boxed: every `Result<_, GitError>` carries the widest variant
    /// (`result_large_err`).
    #[error("{command} exited with code {code}: {stderr}")]
    Reported {
        command: String,
        code: i32,
        stderr: String,
        report: Box<WriteReport>,
    },

    /// The command exceeded its time budget and was killed.
    #[error("{command} timed out after {timeout:?}")]
    TimedOut { command: String, timeout: Duration },

    /// The command was cancelled (repository switch, app shutdown, ...).
    #[error("{command} was cancelled")]
    Cancelled { command: String },

    /// No folder stands at the path an opening was handed, so git was not
    /// asked (`repo::open`). Apart from [`GitError::NotARepository`] for a
    /// worktree git still lists: its folder gone is said as that.
    #[error("no folder at {}", path.display())]
    NoSuchFolder { path: PathBuf },

    /// The given folder is not inside a git repository.
    ///
    /// `bare`: it is a repository, but one with no working tree to show. The
    /// screen words that differently and cannot tell it from git's text.
    #[error("not a git repository: {}", path.display())]
    NotARepository {
        path: PathBuf,
        stderr: String,
        bare: bool,
    },

    /// The folder holds a `.git` git will not take: a `gitdir:` file whose
    /// repository is gone or damaged, a `.git` folder whose HEAD a crash
    /// emptied. Told apart in `repo::open`: git calls most of these "not a
    /// git repository", as it does an empty folder, and the folder is a
    /// repository's all the same. Spelled as [`GitError::Failed`], which an
    /// opening ends in over a fault of a repository git does take (one in
    /// its configuration).
    #[error("{command} exited with code {code}: {stderr}")]
    BrokenRepository {
        command: String,
        code: i32,
        stderr: String,
    },

    /// A repository git will not open for the account running it: the
    /// folder is owned by someone else and `safe.directory` does not name
    /// it (setup.c `detected dubious ownership`, 2.37.1 to 2.55 and the
    /// maintenance releases 2.30.5 to 2.36.2; 2.37.0 says `unsafe
    /// repository` — a network drive, a clone another account made, a WSL
    /// mount). Told apart in `repo::open`. `stderr` is git's whole answer,
    /// which ends in the `git config --global --add safe.directory` line
    /// that allows it; the screen puts a heading of its own over it (kind
    /// `untrusted`; user decision — ask before changing). Held by
    /// `exec::open_names_a_folder_git_will_not_trust_as_untrusted`, made
    /// with `GIT_TEST_ASSUME_DIFFERENT_OWNER=1`.
    #[error("git does not trust the owner of {}: {stderr}", path.display())]
    UntrustedOwner { path: PathBuf, stderr: String },

    /// The folder was to open as a worktree of a repository it is no worktree
    /// of any more: a repository of its own stands in it, or its `.git` is gone
    /// and git answered for the repository around it
    /// (`session::OpenAt::home`). git opened it without a word, so there are
    /// none of its to carry.
    #[error("{} is not a worktree of its repository any more", path.display())]
    NotAWorktree { path: PathBuf },

    /// A repository git could not open a configuration file of — its own,
    /// or the account's — after the read was asked once more
    /// (`process::config_unread`): not the moment another git was replacing it, but
    /// a file that stays unreadable (its permissions, a program holding it
    /// open). `stderr` is git's whole answer, which names the file; the
    /// screen puts a heading of its own over it (user decision — ask before
    /// changing).
    #[error("git could not read the configuration of {}: {stderr}", path.display())]
    ConfigUnreadable { path: PathBuf, stderr: String },

    /// The command succeeded but printed something we cannot interpret.
    #[error("unexpected output from {command}: {message}")]
    UnexpectedOutput { command: String, message: String },

    /// A message written here: a value the application refused to hand
    /// over, or a write git raised nothing against that did not take
    /// effect all the same. Shown as is.
    ///
    /// Most guard what the screen already stops before the press: core
    /// cannot take the app's gate as a contract, so they stay. A refusal
    /// before git that the screen can reach and must state is `Withheld`.
    #[error("{message}")]
    Rejected { message: String },

    /// A write this end worked out could not stand, and stopped before
    /// git — carrying the [`WriteReport`] the screen states it from.
    ///
    /// [`GitError::Reported`] one step earlier. Nothing of the write itself
    /// ran, so it names no command and no exit code: showing one would name a
    /// command the reader never ran (デザイン規約 §git が言ったことを読む場所).
    /// What was run ahead of it — the copy for the discard record — has rows
    /// of its own in the log, where a refusal over one
    /// ([`crate::report::ReportKind::CopyRefused`]) sends the reader.
    ///
    /// Every refusal this end decides before git and the screen must state
    /// (a plan's refusals, a tip that moved, a rewrite over a standing
    /// operation, a folder in the way, a partial stage gone stale —
    /// `report` and `stage::refusal` build them).
    #[error("{message}")]
    Withheld {
        message: String,
        report: Box<WriteReport>,
    },
}

impl GitError {
    /// True when the error is a cooperative cancellation.
    pub fn is_cancelled(&self) -> bool {
        matches!(self, GitError::Cancelled { .. })
    }

    /// The run of git this failure is the end of, as the command log spells
    /// it; `None` where git ran to its end and the failure is what this side
    /// made of it ([`Self::own_words`]), or nothing ran.
    #[must_use]
    pub fn command(&self) -> Option<&str> {
        match self {
            GitError::Spawn { command, .. }
            | GitError::Io { command, .. }
            | GitError::Failed { command, .. }
            | GitError::Reported { command, .. }
            | GitError::BrokenRepository { command, .. }
            | GitError::TimedOut { command, .. }
            | GitError::Cancelled { command } => Some(command),
            GitError::GitNotFound { .. }
            | GitError::NoSuchFolder { .. }
            | GitError::NotARepository { .. }
            | GitError::NotAWorktree { .. }
            | GitError::UntrustedOwner { .. }
            | GitError::ConfigUnreadable { .. }
            | GitError::UnexpectedOutput { .. }
            | GitError::Rejected { .. }
            | GitError::Withheld { .. } => None,
        }
    }

    /// What this application says of a failure no run of git says: the
    /// screen shows it as it is, since the command log has no row with the
    /// words (デザイン規約 §答えの要らない報せ).
    ///
    /// `None` where the screen writes the words itself: a write's report
    /// and a refusal this end decides before git ([`Self::report`]), and
    /// what an opening is turned down for, which has a screen of its own
    /// (`repo::open`).
    #[must_use]
    pub fn own_words(&self) -> Option<&str> {
        match self {
            GitError::GitNotFound { .. } => Some(GIT_NOT_FOUND),
            GitError::UnexpectedOutput { message, .. } | GitError::Rejected { message } => {
                Some(message)
            }
            GitError::Spawn { .. }
            | GitError::Io { .. }
            | GitError::Failed { .. }
            | GitError::Reported { .. }
            | GitError::BrokenRepository { .. }
            | GitError::TimedOut { .. }
            | GitError::Cancelled { .. }
            | GitError::NoSuchFolder { .. }
            | GitError::NotARepository { .. }
            | GitError::NotAWorktree { .. }
            | GitError::UntrustedOwner { .. }
            | GitError::ConfigUnreadable { .. }
            | GitError::Withheld { .. } => None,
        }
    }

    /// What this failure has to say for itself, where it is one of the
    /// ones that does.
    pub fn report(&self) -> Option<&WriteReport> {
        match self {
            GitError::Reported { report, .. } | GitError::Withheld { report, .. } => Some(report),
            _ => None,
        }
    }

    /// Whether git would not send because what this end holds about the
    /// remote is older than the remote itself — the one report with a
    /// move behind it (`RemoteWrite::Push` fetches on it).
    pub fn is_outdated(&self) -> bool {
        self.report()
            .is_some_and(|report| report.kind.is_outdated())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A failure's words are in the command log's row of the run that ended
    /// in it, or are this application's own: the screen sends the reader to
    /// the log for the one and says the other as it is, so neither may claim
    /// both.
    #[test]
    fn a_failure_is_said_by_its_run_or_by_this_application() {
        let command = || "git status".to_string();
        let ran = GitError::Failed {
            command: command(),
            code: 128,
            stderr: "fatal: bad config line 1".to_string(),
        };
        assert_eq!((ran.command(), ran.own_words()), (Some("git status"), None));
        // git itself gone from under a window that stood on it: no run, so
        // no row to send anybody to.
        let gone = GitError::GitNotFound {
            source: std::io::ErrorKind::NotFound.into(),
        };
        assert_eq!(
            (gone.command(), gone.own_words()),
            (None, Some(GIT_NOT_FOUND))
        );
        for ours in [
            GitError::Rejected {
                message: "the folder is gone".to_string(),
            },
            GitError::UnexpectedOutput {
                command: command(),
                message: "the folder is gone".to_string(),
            },
        ] {
            assert_eq!(
                (ours.command(), ours.own_words()),
                (None, Some("the folder is gone"))
            );
        }
    }
}
