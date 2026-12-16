//! `git cherry-pick` and `git revert`, and the commits they walk past.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use super::{InProgress, Landing, opstate};
use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor, GitOutput};
use crate::relied_messages;

/// `git cherry-pick <revs>`.
///
/// `--allow-empty` lets a commit that was empty when made land as it
/// stands; without it git stops on it in the same words as on one that
/// became empty, and only the latter is walked past. A conflict is
/// [`Landing::Stopped`].
pub async fn cherry_pick(
    executor: &GitExecutor,
    workdir: &Path,
    revs: &[String],
    cancel: &CancellationToken,
) -> Result<Landing, GitError> {
    if revs.is_empty() {
        return Ok(Landing::Done);
    }
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["cherry-pick", "--no-edit", "--allow-empty", "--"])
        .args(revs.iter().map(String::as_str))
        .answers_by_code(1);
    skip_past_empty_commits(
        executor,
        workdir,
        InProgress::CherryPick,
        cmd,
        revs.len(),
        cancel,
    )
    .await
}

/// `git revert <revs>`.
///
/// No `--allow-empty` (git rejects it for revert): the one empty case is a
/// revert already in the branch, walked past like a cherry-pick's.
pub async fn revert(
    executor: &GitExecutor,
    workdir: &Path,
    revs: &[String],
    cancel: &CancellationToken,
) -> Result<Landing, GitError> {
    if revs.is_empty() {
        return Ok(Landing::Done);
    }
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["revert", "--no-edit", "--"])
        .args(revs.iter().map(String::as_str))
        .answers_by_code(1);
    skip_past_empty_commits(
        executor,
        workdir,
        InProgress::Revert,
        cmd,
        revs.len(),
        cancel,
    )
    .await
}

/// Runs a cherry-pick / revert to the end, taking git up on its own
/// `--skip` for every commit that leaves nothing to record.
///
/// A commit the branch already has stops both commands (exit 1, sequence
/// standing, a message naming `--skip`) though it asks nothing of the
/// person, so it is answered here (デザイン規約 §履歴を合流させる).
/// `--empty=drop` would do it but is past the minimum git version
/// (see [`crate::version::MINIMUM_GIT`] and version.rs's unsupported forms).
///
/// The number of commits bounds the loop: each `--skip` moves the
/// sequence on by one.
async fn skip_past_empty_commits(
    executor: &GitExecutor,
    workdir: &Path,
    op: InProgress,
    first: GitCommand,
    revs: usize,
    cancel: &CancellationToken,
) -> Result<Landing, GitError> {
    let mut command = first.describe();
    let mut out = executor.run_unchecked(first, cancel).await?;
    for _ in 0..revs {
        if !left_nothing_to_record(op, &out) {
            break;
        }
        // Nothing standing = nothing to skip; `--skip` would exit 128 ("no
        // revert in progress") as a red log row.
        if !still_stepping(executor, workdir, op, cancel).await? {
            return Ok(Landing::Done);
        }
        let skip = GitCommand::new()
            .cwd(workdir)
            .args([op.command(), "--skip"])
            .answers_by_code(1);
        command = skip.describe();
        out = executor.run_unchecked(skip, cancel).await?;
    }
    landed(executor, workdir, op, command, &out, cancel).await
}

/// Where the sequence came to rest: done, stopped on a conflict, or failed
/// (the empty stops are answered by the loop before this and land `Done`).
///
/// A conflict is exit 1 with the operation's own marker (`CHERRY_PICK_HEAD`
/// / `REVERT_HEAD`, and the sequencer for several revisions — measured on
/// 2.55); only that is a stop. A dirty tree, a name git cannot read and an
/// index with unmerged paths left are all exit 128 with no marker. The
/// code is read as well as the marker: a cherry-pick or revert asked for
/// while one is already standing exits 128 with its own marker there, and
/// the marker alone would swallow git's "another one is running". A read
/// that fails answers "no", so git's reason reaches the screen instead of
/// a `rev-parse` error. Held by `integrate_integration::pick_revert`.
async fn landed(
    executor: &GitExecutor,
    workdir: &Path,
    op: InProgress,
    command: String,
    out: &GitOutput,
    cancel: &CancellationToken,
) -> Result<Landing, GitError> {
    if out.code == 0 {
        return Ok(Landing::Done);
    }
    let error = GitError::Failed {
        command,
        code: out.code,
        stderr: out.failure_message(),
    };
    if out.code != 1 {
        return Err(error);
    }
    // The operation standing has to be this one: a rebase stopped on a
    // conflicting pick owns `CHERRY_PICK_HEAD` too, and a cherry-pick git
    // refuses over a stopped merge finds the merge's marker.
    let standing = opstate::detect(executor, workdir, cancel)
        .await
        .ok()
        .and_then(|state| InProgress::from_state(&state));
    if standing == Some(op) {
        Ok(Landing::Stopped)
    } else {
        Err(error)
    }
}

/// Whether git still holds this operation open by either thing a `--skip`
/// needs: its marker, or a sequence with steps left.
///
/// An empty single revert has neither (git refuses before writing
/// `REVERT_HEAD`), several reverts leave only the sequence, and a
/// cherry-pick leaves its marker either way. Another operation standing is
/// not this one: a rebase stopped on a conflicting pick owns both the
/// sequence and `CHERRY_PICK_HEAD`.
async fn still_stepping(
    executor: &GitExecutor,
    workdir: &Path,
    op: InProgress,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let state = opstate::detect(executor, workdir, cancel).await?;
    match InProgress::from_state(&state) {
        Some(current) => Ok(current == op),
        None => opstate::sequence_pending(executor, workdir, cancel).await,
    }
}

/// Whether git stopped because the replayed commit records nothing (the
/// branch has it already).
///
/// Reads human-facing output under the exception `rebase::work_is_in_the_way`
/// takes (`LC_ALL=C` wording). Anything unrecognised is `false` and travels
/// on as a failure: a reworded message costs only the walk past. A conflict
/// taken for this one would cost the commit, skipped with its conflict
/// unseen, and both end with 1 — so the words count only at the start of a
/// line, where neither a subject (`error: could not apply <id>... <subject>`)
/// nor a file's name (set in by a tab) ever stands, and only on the stream
/// git writes them to.
fn left_nothing_to_record(op: InProgress, out: &GitOutput) -> bool {
    if out.code != 1 {
        return false;
    }
    match op {
        // cherry-pick weighs `--allow-empty` before writing, so it stops in
        // words of its own.
        InProgress::CherryPick => {
            relied_messages::PICK_NOW_EMPTY.opens_a_line_of(&out.stderr_utf8())
        }
        // revert never reaches that message: `git commit` refuses the commit,
        // and says so on stdout under the status it prints there. Read there
        // and not off `failure_message`: an earlier commit's hook may have
        // written to stderr.
        InProgress::Revert => relied_messages::REVERT_EMPTY.opens_a_line_of(&out.stdout_utf8()),
        InProgress::Merge | InProgress::Rebase => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// git's end with 1, with `stdout` and `stderr` as it wrote them.
    fn ended(stdout: &str, stderr: &str) -> GitOutput {
        GitOutput {
            code: 1,
            stdout: stdout.into(),
            stderr: stderr.into(),
            ..GitOutput::default()
        }
    }

    const PICK_EMPTY: &str = "The previous cherry-pick is now empty, possibly due to \
         conflict resolution.\nIf you wish to commit it anyway, use:\n\n    \
         git commit --allow-empty\n\nOtherwise, please use 'git cherry-pick --skip'\n";

    /// Word for word as git writes them, with its advice and without
    /// (`advice.statusHints=false`); `integrate_integration` runs them for
    /// real.
    #[test]
    fn the_stops_that_mean_the_branch_has_it_already() {
        let status = "On branch main\nnothing to commit, working tree clean\n";
        assert!(left_nothing_to_record(
            InProgress::CherryPick,
            &ended(status, PICK_EMPTY)
        ));
        for said in [
            "nothing to commit, working tree clean",
            "nothing to commit (use -u to show untracked files)",
            "nothing to commit",
            "nothing added to commit but untracked files present (use \"git add\" to track)",
            "nothing added to commit but untracked files present",
            "no changes added to commit (use \"git add\" and/or \"git commit -a\")",
            "no changes added to commit",
        ] {
            let stdout = format!("On branch main\nUntracked files:\n\tnew.txt\n\n{said}\n");
            assert!(
                left_nothing_to_record(InProgress::Revert, &ended(&stdout, "")),
                "{said}"
            );
            assert!(
                left_nothing_to_record(InProgress::Revert, &ended(&stdout, "a hook's words\n")),
                "an earlier commit's hook takes nothing from it: {said}"
            );
        }
    }

    /// The bare commit refusal is a revert's alone — a cherry-pick reaching
    /// it was stopped by something unknown, which travels on.
    #[test]
    fn a_command_does_not_walk_past_another_ones_stop() {
        let status = "On branch main\nnothing to commit, working tree clean\n";
        for (op, out) in [
            (InProgress::Revert, ended("", PICK_EMPTY)),
            (InProgress::CherryPick, ended(status, "")),
            (InProgress::CherryPick, ended("", "")),
            (InProgress::Revert, ended("", "")),
        ] {
            assert!(!left_nothing_to_record(op, &out), "{op:?}: {out:?}");
        }
    }

    /// A conflict is a stop with work left in it, and a name git does not
    /// know is a plain failure: both belong on screen, whatever words the
    /// commit's subject or a file's name is made of, and with any code but
    /// the empty stop's.
    #[test]
    fn a_stop_with_something_to_say_is_not_an_empty_one() {
        for (op, out) in [
            (
                InProgress::CherryPick,
                ended(
                    "CONFLICT (content): Merge conflict in f.txt\n",
                    "error: could not apply 36726c1... The previous cherry-pick is now empty\n\
                     hint: After resolving the conflicts, mark them with\n",
                ),
            ),
            (
                InProgress::CherryPick,
                ended(
                    "",
                    "error: The following untracked working tree files would be overwritten by \
                     merge:\n\tThe previous cherry-pick is now empty\n",
                ),
            ),
            (
                InProgress::Revert,
                ended(
                    "[main 36726c1] nothing to commit\n\
                     CONFLICT (content): Merge conflict in no changes added to commit\n",
                    "error: could not revert 36726c1... nothing to commit, working tree clean\n",
                ),
            ),
            (
                InProgress::CherryPick,
                GitOutput {
                    code: 128,
                    ..ended("", "fatal: bad revision 'nope'\n")
                },
            ),
            (
                InProgress::CherryPick,
                GitOutput {
                    code: 128,
                    ..ended("", PICK_EMPTY)
                },
            ),
        ] {
            assert!(!left_nothing_to_record(op, &out), "{op:?}: {out:?}");
        }
    }
}
