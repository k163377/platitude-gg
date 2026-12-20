//! Detection of in-progress repository operations (rebase / merge /
//! cherry-pick / revert / bisect) by marker files.
//!
//! Every marker is the worktree's own (gitrepository-layout puts none
//! of them in the common directory), so all of them stand under the git
//! directory `repo::open` resolved, a linked worktree's its own (the common
//! directory holds objects, refs, packed-refs, config, hooks, info, logs,
//! worktrees and the like). A caller holding the opened repository asks
//! [`detect_in`]; one holding only a working tree — `integrate`'s commands,
//! or `discards::restore` on another worktree — asks [`detect`].
//!
//! **A reftable keeps `CHERRY_PICK_HEAD` and `REVERT_HEAD` in itself, as it
//! keeps every ref, and no file shows either**; `MERGE_HEAD`, `BISECT_LOG`
//! and the rebase's folders are files there too (measured on 2.55). Only git
//! reads a reftable, so the two above ask it there, one process more.
//! [`detect_at`] runs none, and sees neither operation in such a repository.
//!
//! With refs kept as files a status read reads a stopped operation with no
//! process at all: `detect_in`, `integrate::rebase_standing`,
//! `integrate::standing_commits`, `integrate::stopped_message`,
//! `merge_heads` and the rebase side of `conflict::sides` all read files
//! under `RepoInfo::git_dir`. Held by `session_integration::standing_reads`
//! (no process; separate stops in the main and a linked worktree; a
//! cherry-pick and a revert in either store).

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::Oid;
use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor};
use crate::repo::{RefStore, RepoInfo};

/// The commits a standing merge is bringing in ([`merge_heads`]).
pub(crate) const MERGE_HEAD: &str = "MERGE_HEAD";

/// The markers that are refs, each the commit its operation's stop is on.
pub(crate) const CHERRY_PICK_HEAD: &str = "CHERRY_PICK_HEAD";
pub(crate) const REVERT_HEAD: &str = "REVERT_HEAD";

/// Which multi-step operations are currently in progress.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OpState {
    pub rebasing: bool,
    pub merging: bool,
    pub cherry_picking: bool,
    pub reverting: bool,
    pub bisecting: bool,
    /// The commit the stop of a cherry-pick or a revert is on, as its marker
    /// holds it. `None` where neither marker stands, or it could not be read.
    pub replaying: Option<Oid>,
}

impl OpState {
    pub fn any(&self) -> bool {
        self.rebasing || self.merging || self.cherry_picking || self.reverting || self.bisecting
    }
}

/// Whether a cherry-pick / revert sequence still has commits left to
/// replay.
///
/// Not [`detect`]'s question: a revert that records nothing stops with
/// its remaining steps before any `REVERT_HEAD` exists
/// (`integrate_integration`).
pub async fn sequence_pending(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["rev-parse", "--git-path", "sequencer/todo"]);
    let out = executor.run(cmd, cancel).await?;
    Ok(workdir.join(out.stdout_utf8().trim_end()).exists())
}

/// The commits a standing merge is bringing in, one per `MERGE_HEAD` line
/// (an octopus has several).
///
/// `None` when the file offered nothing to read (gone, unreadable, no
/// parseable id) — not an empty list, which would say "the merge is over"
/// and make one failed read rebuild the graph twice. A caller that cannot
/// tell keeps what it had (`session::refresh_op`'s `merge_moved`;
/// `integrate_integration::merge`). What the sides are *called* is
/// [`crate::conflict::sides`].
#[must_use]
pub fn merge_heads(git_dir: &Path) -> Option<Vec<crate::oid::Oid>> {
    let heads: Vec<crate::oid::Oid> = git_file(git_dir, MERGE_HEAD)
        .lines()
        .filter_map(|line| crate::oid::Oid::from_hex_str(line.trim()).ok())
        .collect();
    (!heads.is_empty()).then_some(heads)
}

/// Reads a file of the worktree's own git directory, trimmed, empty
/// when it is not there. Only for the per-worktree state a stopped operation
/// keeps (the module doc): what lives in the common directory — config,
/// refs, hooks — is not under a linked worktree's `git_dir`.
pub(crate) fn git_file(git_dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(git_dir.join(rel))
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// What stands by the files under `git_dir` alone, with no process, for a
/// caller holding the git directory `repo::open` resolved
/// ([`crate::repo::RepoInfo`], linked worktrees included) — cheap enough for
/// `RepoSession::refresh_op_progress`, which counts a rebase out, to ask
/// several times a second. Blind to a reftable's cherry-pick and revert (the
/// module doc): what has to tell those asks [`detect_in`].
#[must_use]
pub fn detect_at(git_dir: &Path) -> OpState {
    let has = |marker: &str| git_dir.join(marker).exists();
    let on = |marker: &str| Oid::from_hex_str(&git_file(git_dir, marker)).ok();
    OpState {
        rebasing: has("rebase-merge") || has("rebase-apply"),
        merging: has(MERGE_HEAD),
        cherry_picking: has(CHERRY_PICK_HEAD),
        reverting: has(REVERT_HEAD),
        bisecting: has("BISECT_LOG"),
        replaying: on(CHERRY_PICK_HEAD).or_else(|| on(REVERT_HEAD)),
    }
}

/// Detects in-progress operations in the opened `repo`: [`detect_at`], and
/// what a reftable shows in no file asked of git.
pub async fn detect_in(
    executor: &GitExecutor,
    repo: &RepoInfo,
    cancel: &CancellationToken,
) -> Result<OpState, GitError> {
    let state = detect_at(&repo.git_dir);
    match repo.ref_store {
        RefStore::Files => Ok(state),
        RefStore::Reftable => with_the_tables(state, executor, &repo.workdir, cancel).await,
    }
}

/// Detects in-progress operations for the repository at `workdir`, whose git
/// directory and ref store it asks of git.
pub async fn detect(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<OpState, GitError> {
    // As `repo::open` asks for the store: a git without reftables writes the
    // option back.
    let cmd = GitCommand::new().cwd(workdir).args([
        "rev-parse",
        "--absolute-git-dir",
        "--show-ref-format",
    ]);
    let command = cmd.describe();
    let out = executor.run(cmd, cancel).await?;
    let text = out.stdout_utf8();
    let mut lines = text.lines().map(str::trim_end);
    let Some(git_dir) = lines.next() else {
        return Err(GitError::UnexpectedOutput {
            command,
            message: "it named no git directory".to_string(),
        });
    };
    let state = detect_at(Path::new(git_dir));
    // not git's words: `--show-ref-format`'s answer
    if lines.next() != Some("reftable") {
        return Ok(state);
    }
    with_the_tables(state, executor, workdir, cancel).await
}

/// `state` with the two markers only git reads out of a reftable: one
/// `cat-file`, which answers a line each, the commit's id first or the name
/// it was asked by.
async fn with_the_tables(
    state: OpState,
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<OpState, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["cat-file", "--batch-check"])
        .input(format!("{CHERRY_PICK_HEAD}\n{REVERT_HEAD}\n"));
    let out = executor.run(cmd, cancel).await?;
    let text = out.stdout_utf8();
    let mut on = text
        .lines()
        .map(|line| Oid::from_hex_str(line.split(' ').next().unwrap_or_default()).ok());
    let (picked, reverted) = (on.next().flatten(), on.next().flatten());
    Ok(OpState {
        cherry_picking: picked.is_some(),
        reverting: reverted.is_some(),
        replaying: picked.or(reverted),
        ..state
    })
}
