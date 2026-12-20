//! Whole files: staging, unstaging and the three ways of throwing a
//! file's changes away.
//!
//! Path arguments always come from git's own output and are passed after
//! `--`, each wrapped as `:(literal)` ([`crate::process::literal_pathspec`]),
//! so a file literally named `:(glob)x` cannot turn into a pathspec.

use std::collections::HashSet;
use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor, literal_pathspec, path_batches};
use crate::refs;
use crate::report::ReportKind;
use crate::status;

use super::refusal::locked_out;

/// Runs `cmd` over `paths`, nothing for none. The callers whose command
/// takes the index's lock name its report for a lock git met
/// ([`locked_out`]).
async fn run_over_paths(
    executor: &GitExecutor,
    cmd: GitCommand,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    if paths.is_empty() {
        return Ok(());
    }
    let cmd = cmd.args(paths.iter().map(|p| literal_pathspec(p)));
    executor.run(cmd, cancel).await.map(drop)
}

/// Whether HEAD names a commit yet. Before the first one, the commands
/// that would restore from HEAD have to empty the index instead.
async fn head_is_unborn(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    Ok(refs::head_tip(executor, workdir, cancel).await?.is_none())
}

/// `git add -- <paths>`: stages modifications, additions and deletions.
pub async fn stage_paths(
    executor: &GitExecutor,
    workdir: &Path,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new().cwd(workdir).args(["add", "--"]);
    run_over_paths(executor, cmd, paths, cancel)
        .await
        .map_err(locked_out(ReportKind::StageLocked))
}

/// Marks every file in conflict resolved — `git add` over the paths a
/// status read here lists, cut to the command line — and answers whether
/// there was any. `held` is what the caller holds it to, asked behind that
/// read, as the last thing before git: its refusal is the answer.
pub async fn stage_conflicted(
    executor: &GitExecutor,
    workdir: &Path,
    held: impl Future<Output = Result<(), GitError>>,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let paths: Vec<String> = status::load(executor, workdir, cancel)
        .await?
        .conflicted()
        .map(|item| item.path().to_string())
        .collect();
    held.await?;
    for (nth, batch) in path_batches(&paths).enumerate() {
        let cmd = GitCommand::new().cwd(workdir).args(["add", "--"]);
        let staged = run_over_paths(executor, cmd, batch, cancel).await;
        if nth == 0 {
            staged.map_err(locked_out(ReportKind::StageLocked))?;
        } else {
            // Past a run that went, "nothing was staged" is untrue and
            // git's words stand.
            staged?;
        }
    }
    Ok(!paths.is_empty())
}

/// `git add --all`: untracked files included — never the tracked-only
/// `--update`.
pub async fn stage_all(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new().cwd(workdir).args(["add", "--all"]);
    executor
        .run(cmd, cancel)
        .await
        .map(drop)
        .map_err(locked_out(ReportKind::StageLocked))
}

/// What unstages before the first commit, ahead of its pathspecs, for one
/// file and for all: `restore --staged` cannot run without a HEAD. The
/// entries leave the index, the disk is left alone (`--cached`).
/// `--force` because a file edited again after `add` has staged content
/// that is neither HEAD's nor the disk's, which `rm` refuses to drop
/// unforced (`staged content different from both the file and the HEAD`,
/// git 2.55) — the same staged bytes `restore --staged` drops where there
/// is a HEAD.
const UNBORN_UNSTAGE: [&str; 7] = [
    "rm",
    "--cached",
    "--force",
    "-r",
    "--ignore-unmatch",
    "--quiet",
    "--",
];

/// Empties the index back to HEAD, leaving the working tree alone. `held` is
/// what the caller holds it to, asked behind the read of HEAD, as the last thing
/// before git: its refusal is the answer.
pub async fn unstage_all(
    executor: &GitExecutor,
    workdir: &Path,
    held: impl Future<Output = Result<(), GitError>>,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = if head_is_unborn(executor, workdir, cancel).await? {
        // No HEAD to reset to; drop every entry instead. `--ignore-unmatch`:
        // `git rm` calls an empty index matching nothing fatal, but
        // "unstage nothing" has succeeded.
        GitCommand::new()
            .cwd(workdir)
            .args(UNBORN_UNSTAGE)
            .arg(":(literal).")
    } else {
        GitCommand::new().cwd(workdir).args(["reset", "--quiet"])
    };
    held.await?;
    executor
        .run(cmd, cancel)
        .await
        .map(drop)
        .map_err(locked_out(ReportKind::UnstageLocked))
}

/// Removes staged changes for `paths`, keeping the working tree as-is.
/// On an unborn branch (no HEAD to restore from) the entries are dropped
/// from the index instead.
pub async fn unstage_paths(
    executor: &GitExecutor,
    workdir: &Path,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    // Before HEAD is read, so an empty list costs no spawn.
    if paths.is_empty() {
        return Ok(());
    }
    let cmd = if head_is_unborn(executor, workdir, cancel).await? {
        // `--ignore-unmatch` as in unstage_all: a path that is not in the
        // index is already unstaged.
        GitCommand::new().cwd(workdir).args(UNBORN_UNSTAGE)
    } else {
        GitCommand::new()
            .cwd(workdir)
            .args(["restore", "--staged", "--"])
    };
    run_over_paths(executor, cmd, paths, cancel)
        .await
        .map_err(locked_out(ReportKind::UnstageLocked))
}

/// `git restore --worktree -- <paths>`: throws away unstaged modifications
/// of tracked files. Destructive — the caller confirms first.
pub async fn discard_working_tree(
    executor: &GitExecutor,
    workdir: &Path,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["restore", "--worktree", "--"]);
    run_over_paths(executor, cmd, paths, cancel)
        .await
        .map_err(locked_out(ReportKind::DiscardLocked))
}

/// `git restore --staged --worktree -- <paths>`: throws away both sides at
/// once, back to HEAD. A path HEAD does not have goes from disk too: a
/// file staged as new is deleted, and so is the new name of a rename —
/// whose old name must be passed alongside it, or its staged deletion is
/// left standing. Before the first commit, `git rm` does the same.
///
/// Destructive — the caller confirms first.
pub async fn discard_to_head(
    executor: &GitExecutor,
    workdir: &Path,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    // As in unstage_paths.
    if paths.is_empty() {
        return Ok(());
    }
    let cmd = if head_is_unborn(executor, workdir, cancel).await? {
        GitCommand::new()
            .cwd(workdir)
            .args(["rm", "-f", "-r", "--quiet", "--"])
    } else {
        GitCommand::new()
            .cwd(workdir)
            .args(["restore", "--staged", "--worktree", "--"])
    };
    run_over_paths(executor, cmd, paths, cancel)
        .await
        .map_err(locked_out(ReportKind::DiscardLocked))
}

/// `git clean -f -d -- <paths>`: deletes untracked files. `-d` so a
/// directory pathspec still takes the whole tree. An emptied parent
/// directory stays on disk, which status does not show (git tracks no
/// empty directory). Accepted, not cleaned up: it is the other side of
/// status listing an untracked directory file by file (`-uall`), which
/// lets one file in it be staged alone. Destructive — the caller confirms
/// first.
pub async fn remove_untracked(
    executor: &GitExecutor,
    workdir: &Path,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    // `clean` reads the index and never writes it, so it takes no lock.
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["clean", "-f", "-d", "--"]);
    run_over_paths(executor, cmd, paths, cancel).await
}

/// Which side of the worktree a chosen row was standing on. Carried
/// with the path, from the caller's choice: a file changed on both sides
/// has a row in each bucket, status cannot say afterwards which one was
/// chosen, and which was chosen decides whether what is staged survives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscardSide {
    /// An unstaged edit: the disk goes back to the index, what is staged
    /// stays.
    Unstaged,
    /// An untracked file: the file itself goes.
    Untracked,
    /// A staged change: both sides go, back to HEAD.
    Staged,
}

/// Discards a chosen set of rows: [`with_old_names`], then
/// [`discard_rows`].
///
/// Destructive — the caller confirms first.
pub async fn discard_chosen(
    executor: &GitExecutor,
    workdir: &Path,
    choices: &[(String, DiscardSide)],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let rows = with_old_names(executor, workdir, choices, cancel).await?;
    discard_rows(executor, workdir, &rows, cancel).await
}

/// The chosen rows, and each staged rename's old name as a staged row of
/// its own: a staged rename is undone by both of its names (see
/// [`discard_to_head`]). Which staged paths are renames is read from
/// status here, in the write: a list made in the UI predates the writes
/// queued ahead of this one (as in [`stage_conflicted`]).
pub async fn with_old_names(
    executor: &GitExecutor,
    workdir: &Path,
    choices: &[(String, DiscardSide)],
    cancel: &CancellationToken,
) -> Result<Vec<(String, DiscardSide)>, GitError> {
    let mut rows = choices.to_vec();
    let chosen: HashSet<&str> = choices
        .iter()
        .filter(|(_, side)| *side == DiscardSide::Staged)
        .map(|(path, _)| path.as_str())
        .collect();
    if chosen.is_empty() {
        return Ok(rows);
    }
    let current = status::load_tracked(executor, workdir, cancel).await?;
    rows.extend(current.staged().filter_map(|item| {
        let old = item.renamed_from()?;
        chosen
            .contains(item.path())
            .then(|| (old.to_string(), DiscardSide::Staged))
    }));
    Ok(rows)
}

/// Discards rows whose staged renames carry their old names already
/// ([`with_old_names`]): each side goes by its own command — at most three
/// for the lot (デザイン規約 §その他の操作) — and a side that fails stops
/// the run before the next side is touched.
///
/// Destructive — the caller confirms first.
pub async fn discard_rows(
    executor: &GitExecutor,
    workdir: &Path,
    rows: &[(String, DiscardSide)],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let mut unstaged = Vec::new();
    let mut untracked = Vec::new();
    let mut staged = Vec::new();
    for (path, side) in rows {
        match side {
            DiscardSide::Unstaged => unstaged.push(path.clone()),
            DiscardSide::Untracked => untracked.push(path.clone()),
            DiscardSide::Staged => staged.push(path.clone()),
        }
    }
    discard_working_tree(executor, workdir, &unstaged, cancel).await?;
    remove_untracked(executor, workdir, &untracked, cancel).await?;
    let last = discard_to_head(executor, workdir, &staged, cancel).await;
    // "Nothing was discarded" is the lock's report only while it is true:
    // past a side that went, git's own failure is the answer.
    match last {
        Err(GitError::Reported {
            command,
            code,
            stderr,
            ..
        }) if !unstaged.is_empty() || !untracked.is_empty() => Err(GitError::Failed {
            command,
            code,
            stderr,
        }),
        last => last,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refusing;

    /// Not even the read of HEAD: every command here reads a missing
    /// pathspec as the whole working tree, and `git clean -f -d --` on its own
    /// would delete every untracked file.
    #[tokio::test]
    async fn an_empty_selection_runs_nothing() {
        let (exec, asked) = refusing::git();
        let (nowhere, cancel) = (refusing::nowhere(), CancellationToken::new());
        let workdir = nowhere.as_path();
        let none: [String; 0] = [];

        stage_paths(&exec, workdir, &none, &cancel)
            .await
            .expect("stage");
        unstage_paths(&exec, workdir, &none, &cancel)
            .await
            .expect("unstage");
        discard_working_tree(&exec, workdir, &none, &cancel)
            .await
            .expect("discard working tree");
        discard_to_head(&exec, workdir, &none, &cancel)
            .await
            .expect("discard to head");
        remove_untracked(&exec, workdir, &none, &cancel)
            .await
            .expect("remove untracked");
        discard_chosen(&exec, workdir, &[], &cancel)
            .await
            .expect("discard chosen");
        assert_eq!(asked.count(), 0, "git was asked anyway");

        // The same observer hears a call that has something to do, so the
        // silence above is the guard.
        stage_paths(&exec, workdir, &["a.txt".to_string()], &cancel)
            .await
            .expect_err("there is no git here to stage with");
        assert_eq!(asked.count(), 1);
    }
}
