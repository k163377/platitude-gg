//! An entry put back: applied and kept, or popped — applied, then dropped.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use super::placed::{drop, find};
use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor};

/// `git stash pop`, of the entry `oid`: [`apply`], then the entry dropped
/// where it stands by then ([`super::place`], [`drop`]) — what git's own pop does
/// in one run (builtin/stash.c `pop_stash`: the apply, and the drop only
/// where that went through), with the entry named so no change made to the
/// list meanwhile moves it. An entry taken off the list elsewhere by then
/// leaves nothing to drop.
///
/// Fails as the apply does, the entry kept — a conflicted restore among
/// them, as git keeps it ([`apply`] on the exit code).
pub async fn pop(
    executor: &GitExecutor,
    workdir: &Path,
    oid: Oid,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    apply(executor, workdir, oid, cancel).await?;
    drop_if_listed(executor, workdir, oid, cancel).await
}

/// [`pop`] with `--index`: restores the entry *and* the split between what
/// was staged in it and what was not. On a conflict git gives up on the
/// index part ("Index was not unstashed") and leaves the markers; the entry
/// is kept, which is the way back.
pub async fn pop_with_index(
    executor: &GitExecutor,
    workdir: &Path,
    oid: Oid,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .answers_by_code(1)
        .args(["stash", "apply", "--index"])
        .arg(oid.to_hex());
    executor.run(cmd, cancel).await?;
    drop_if_listed(executor, workdir, oid, cancel).await
}

/// The drop that ends a [`pop`], and the session's pop of an entry applied
/// apart (`session::writes::StashWrite::Pop`): nothing to do where the
/// entry has left the list since.
pub async fn drop_if_listed(
    executor: &GitExecutor,
    workdir: &Path,
    oid: Oid,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    match find(executor, workdir, oid, cancel).await? {
        Some(placed) => drop(executor, workdir, &placed, cancel).await,
        None => Ok(()),
    }
}

/// `git stash apply <commit>`: restores the entry `oid` and keeps it. git
/// takes any commit shaped as a stash for an apply (builtin/stash.c
/// `apply_stash` asks no stash reference of it, unlike `pop_stash` and
/// `drop_stash`), so the entry is named by itself, wherever it stands.
/// What was staged in it lands unstaged — `--no-index` holds that against
/// `stash.index` (a key since 2.52; the option is the minimum's too).
///
/// An entry's untracked files are git's to write after the rest, even where
/// it turned the rest down — and the rest stays in where a file here turns
/// them down —, and a file it adds git turns the whole apply down over where
/// a file stands, or writes over an ignored one: the session's apply and pop
/// of an entry hand this the entry without its new files and write them
/// after it landed (`session::stash_landing`).
///
/// Answers by code: exit 1 covers both a conflicted restore and, up to
/// 2.55, a no-op (from 2.56 git turns down with 128 and keeps 1 for a
/// conflict), so the caller weighs any non-zero end against the index and
/// the tree, and the write it belongs to says whether it failed.
///
/// No caller reads the value, only zero or not, so where a write lands does
/// not move with the version (git `786fc39046`): `session::writes::StashWrite::Pop`
/// and apply, `stash_round::pop_back_split_first` and `carried_apply` weigh
/// a non-zero end against the index and the tree (`stash_round::landing_on`,
/// `pop_left`), `build`'s `stash::pop(…)?`
/// fails as it is, `stash_round::pop_back_after_failure` only logs it. Only
/// the command log's row moves: up to 2.55 a refusal is an answer's row
/// (`carried_apply` alone fails it on the refusal's words,
/// `except_when_it_says`), from 2.56 a failed one.
pub async fn apply(
    executor: &GitExecutor,
    workdir: &Path,
    oid: Oid,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .answers_by_code(1)
        .args(["stash", "apply", "--no-index"])
        .arg(oid.to_hex());
    executor.run(cmd, cancel).await.map(|_| ())
}
