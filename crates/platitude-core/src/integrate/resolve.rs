//! What is standing part-way through, and the four ways out of it.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::Oid;
use crate::error::GitError;
use crate::opstate::{self, OpState};
use crate::process::{GitCommand, GitExecutor};
use crate::report::{self, StopPress};

/// How to leave an operation that stopped part-way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Continuation {
    /// Carry on with what is staged now.
    Continue,
    /// Undo everything and return to where the operation started.
    Abort,
    /// Drop the current commit and move to the next one.
    Skip,
    /// Stop stepping but keep the tree as it is — a merge too, losing only its marker.
    Quit,
}

impl Continuation {
    fn flag(self) -> &'static str {
        match self {
            Continuation::Continue => "--continue",
            Continuation::Abort => "--abort",
            Continuation::Skip => "--skip",
            Continuation::Quit => "--quit",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InProgress {
    Rebase,
    Merge,
    CherryPick,
    Revert,
}

impl InProgress {
    /// The verb git knows this operation by (`cherry-pick --abort`).
    pub fn command(self) -> &'static str {
        match self {
            InProgress::Rebase => "rebase",
            InProgress::Merge => "merge",
            InProgress::CherryPick => "cherry-pick",
            InProgress::Revert => "revert",
        }
    }

    /// The operation git knows by `command` ([`Self::command`]); any other
    /// word is none.
    pub fn named(command: &str) -> Option<Self> {
        [
            InProgress::Rebase,
            InProgress::Merge,
            InProgress::CherryPick,
            InProgress::Revert,
        ]
        .into_iter()
        .find(|op| op.command() == command)
    }

    fn supports(self, continuation: Continuation) -> bool {
        match self {
            // `git merge` steps through nothing, so no `--skip`. `--quit` it
            // does take (the marker goes, the tree stays):
            // `session::build::leave_operation` uses it, though the exit card
            // does not offer it.
            InProgress::Merge => !matches!(continuation, Continuation::Skip),
            _ => true,
        }
    }

    /// The operation an [`OpState`] describes, if any.
    ///
    /// Order matters: a rebase that stops on a conflicting pick also writes
    /// `CHERRY_PICK_HEAD`, and the rebase is what the user must continue.
    pub fn from_state(state: &OpState) -> Option<Self> {
        if state.rebasing {
            Some(InProgress::Rebase)
        } else if state.merging {
            Some(InProgress::Merge)
        } else if state.cherry_picking {
            Some(InProgress::CherryPick)
        } else if state.reverting {
            Some(InProgress::Revert)
        } else {
            None
        }
    }
}

/// The commits that tell the operation `state` says stands under `git_dir`
/// (the worktree's own, as for [`opstate::detect_at`]) from another of its
/// kind, as git wrote them down and as one value to compare whole; empty
/// where nothing stands or could be read.
///
/// Of a merge the commit it was begun on and the ones it brings in, of a
/// rebase the tip it replays and the commit it replays onto (either
/// backend's): git rewrites none of them for as long as the operation
/// stands, a rebase going on to its next step included, and begun anew from
/// the same ones it is the same operation to this. Of a cherry-pick or a
/// revert the one its stop is on ([`OpState::replaying`]), which moves as a
/// sequence of them goes on. A reftable keeps `ORIG_HEAD` in itself, not in
/// a file: a merge there is told by what it brings in alone.
#[must_use]
pub fn standing_commits(state: &OpState, git_dir: &Path) -> String {
    let files: &[&str] = match InProgress::from_state(state) {
        Some(InProgress::Merge) => &["ORIG_HEAD", opstate::MERGE_HEAD],
        Some(InProgress::Rebase) => &[
            "rebase-merge/orig-head",
            "rebase-merge/onto",
            "rebase-apply/orig-head",
            "rebase-apply/onto",
        ],
        Some(InProgress::CherryPick | InProgress::Revert) => {
            return state
                .replaying
                .as_ref()
                .map(Oid::to_hex)
                .unwrap_or_default();
        }
        None => &[],
    };
    files
        .iter()
        .map(|file| opstate::git_file(git_dir, file))
        .filter(|commits| !commits.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The stop the screen showed as a press was made that acts on whatever stands
/// — a way out of the operation, a move that puts it down first, a commit or
/// HEAD's message saved, the index emptied or the work stashed, which put it
/// down unsaid, a reset, a merge, a pick or a revert: which operation stood, if
/// any (the default says none), the commits it was told apart by and — where
/// steps are counted — the step it stood on. None of these presses names a stop
/// to git, so the write holds to this one ([`Self::holds`]): the kind of
/// operation, the commits it was told apart by and, of a rebase, the step. A
/// sequence of cherry-picks or reverts standing on another commit is not
/// refused: the one shown may have gone on to it, or ended and this one been
/// begun, and nothing says which. A bisect is no operation to this: git
/// commits and resets under one as it does without.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StopSeen {
    /// `None` where the screen named none.
    op: Option<InProgress>,
    /// The step shown ([`crate::conflict::Progress::current`]); 0 where none
    /// is counted.
    step: u32,
    /// The commits the operation was told apart by ([`standing_commits`]).
    commits: String,
}

impl StopSeen {
    /// The stop as the screen words it: the operation by the verb git knows
    /// it by ([`InProgress::command`]; any other word is none), on `step`,
    /// with the `commits` read beside it ([`standing_commits`]).
    #[must_use]
    pub fn of(command: &str, step: u32, commits: String) -> Self {
        Self {
            op: InProgress::named(command),
            step,
            commits,
        }
    }

    /// Refuses `press` — a move's to `landing`, empty for the rest — where
    /// what stands now (`state`, with its commits and the rebase's count under
    /// `git_dir`) is not the stop this saw: an operation of another kind, or
    /// one begun from other commits ([`report::stop_ended`]), or the rebase on
    /// another step ([`report::stop_moved`]). Nothing standing is no other
    /// stop to what puts one down, which has nothing left to; a commit and
    /// HEAD's message saved would take the index under the words meant for the
    /// operation, so to them it has ended. Seen with none standing, one that
    /// stands is refused too ([`report::while_standing`]): what puts it down
    /// was not asked to, a commit's message was not typed for it, and the rest
    /// are offered with none. Only a way out then has none to hold to: its card
    /// shows the one it leaves. Commits or a count that cannot be read, or were
    /// not shown, tell nothing apart.
    pub fn holds(
        &self,
        press: StopPress,
        landing: &str,
        state: &OpState,
        git_dir: &Path,
    ) -> Result<(), GitError> {
        let (seen, now) = match (self.op, InProgress::from_state(state)) {
            (Some(seen), Some(now)) => (seen, now),
            (Some(seen), None)
                if matches!(
                    press,
                    StopPress::Commit | StopPress::Amend | StopPress::Reword
                ) =>
            {
                return Err(report::stop_ended(press, landing, seen.command()));
            }
            (None, Some(now)) if press != StopPress::WayOut => {
                return Err(report::while_standing(press, landing, now.command()));
            }
            _ => return Ok(()),
        };
        // A cherry-pick's or a revert's commit is its stop's: in a sequence —
        // git keeps `sequencer/` through the last of its commits, and for one
        // commit alone makes none — the operation shown may still stand, gone
        // on to its next commit, and no report says that.
        let commits = match now {
            InProgress::CherryPick | InProgress::Revert if git_dir.join("sequencer").exists() => {
                String::new()
            }
            _ => standing_commits(state, git_dir),
        };
        let begun_anew = !self.commits.is_empty() && !commits.is_empty() && self.commits != commits;
        if seen != now || begun_anew {
            return Err(report::stop_ended(press, landing, seen.command()));
        }
        if now != InProgress::Rebase || self.step == 0 {
            return Ok(());
        }
        match super::rebase_progress(git_dir) {
            Some(progress) if progress.current != self.step => {
                Err(report::stop_moved(press, landing, seen.command()))
            }
            _ => Ok(()),
        }
    }
}

/// Continues, aborts or skips whatever is currently in progress.
///
/// Returns `Ok(false)` when nothing is in progress.
pub async fn resolve_current(
    executor: &GitExecutor,
    workdir: &Path,
    continuation: Continuation,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let state = opstate::detect(executor, workdir, cancel).await?;
    let Some(op) = InProgress::from_state(&state) else {
        return Ok(false);
    };
    resolve(executor, workdir, op, continuation, cancel).await?;
    Ok(true)
}

pub async fn resolve(
    executor: &GitExecutor,
    workdir: &Path,
    op: InProgress,
    continuation: Continuation,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    if !op.supports(continuation) {
        return Err(GitError::UnexpectedOutput {
            command: format!("git {} {}", op.command(), continuation.flag()),
            message: format!("{} does not support {}", op.command(), continuation.flag()),
        });
    }
    let mut cmd = GitCommand::new()
        .cwd(workdir)
        .args([op.command(), continuation.flag()]);
    // `--no-edit` for cherry-pick / revert only: `merge --continue` and
    // `rebase --continue` take no argument at all, that one included (they
    // rely on `GIT_EDITOR=true`).
    if continuation == Continuation::Continue
        && matches!(op, InProgress::CherryPick | InProgress::Revert)
    {
        cmd = cmd.arg("--no-edit");
    }
    executor.run(cmd, cancel).await.map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refusing;

    #[test]
    fn a_merge_steps_through_nothing_so_it_cannot_skip() {
        assert!(InProgress::Merge.supports(Continuation::Continue));
        assert!(InProgress::Merge.supports(Continuation::Abort));
        assert!(
            InProgress::Merge.supports(Continuation::Quit),
            "the marker goes and the tree stays: what leaving for another branch needs"
        );
        assert!(!InProgress::Merge.supports(Continuation::Skip));
        assert!(InProgress::CherryPick.supports(Continuation::Skip));
    }

    /// The executor runs nothing and the tree is not there, so a road that
    /// reached a spawn would fail to start instead of this refusal.
    #[tokio::test]
    async fn a_skip_asked_of_a_merge_is_refused_before_git_runs() {
        let (exec, asked) = refusing::git();
        resolve(
            &exec,
            &refusing::nowhere(),
            InProgress::Merge,
            Continuation::Skip,
            &CancellationToken::new(),
        )
        .await
        .expect_err("merge cannot skip");
        assert_eq!(asked.count(), 0, "nothing was asked of git");
    }

    #[test]
    fn rebase_wins_over_the_cherry_pick_head_it_leaves_behind() {
        let state = OpState {
            rebasing: true,
            cherry_picking: true,
            ..Default::default()
        };
        assert_eq!(InProgress::from_state(&state), Some(InProgress::Rebase));
        assert_eq!(InProgress::from_state(&OpState::default()), None);
    }
}
