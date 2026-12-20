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

/// The stop the screen showed as a press was made that git would have act on
/// whatever stands ([`StopPress`]): which operation stood, if any (the default
/// says none), the commits it was told apart by and — where steps are counted —
/// the step it stood on. None of these presses names a stop to git, so the
/// write holds to this one ([`Self::holds`]): the kind of operation, the
/// commits it was told apart by and, of a rebase, the step. A sequence of
/// cherry-picks or reverts standing on another commit is not refused: the one
/// shown may have gone on to it, or ended and this one been begun, and nothing
/// says which. A bisect is no operation to this: git commits and resets under
/// one as it does without.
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
    /// stop to what puts one down, which has nothing left to, nor to a stage,
    /// with no conflicts of another's to take in; a commit and HEAD's message
    /// saved would take the index under the words meant for the operation, so to
    /// them it has ended. Seen with none standing, one that stands is refused
    /// too ([`report::while_standing`]): what puts it down was not asked to, a
    /// commit's message was not typed for it, its conflicts were not on screen
    /// to be staged, and the rest are offered with none. Only a way out then
    /// has none to hold to: its card shows the one it leaves. Commits or a
    /// count that cannot be read, or were not shown, tell nothing apart.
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
    use crate::report::ReportKind;
    use crate::{refusing, temp};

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

    const OPERATIONS: [InProgress; 4] = [
        InProgress::Rebase,
        InProgress::Merge,
        InProgress::CherryPick,
        InProgress::Revert,
    ];

    const PRESSES: [StopPress; 16] = [
        StopPress::WayOut,
        StopPress::Leave,
        StopPress::Commit,
        StopPress::Amend,
        StopPress::Reword,
        StopPress::Stage,
        StopPress::Unstage,
        StopPress::Stash,
        StopPress::Reset,
        StopPress::Merge,
        StopPress::CherryPick,
        StopPress::Revert,
        StopPress::Rebase,
        StopPress::Squash,
        StopPress::Drop,
        StopPress::Pull,
    ];

    const COMMITS: [char; 2] = ['a', 'b'];

    fn put(git_dir: &Path, rel: &str, text: impl std::fmt::Display) {
        let at = git_dir.join(rel);
        std::fs::create_dir_all(at.parent().expect("under the directory")).expect("its folder");
        std::fs::write(at, format!("{text}\n")).expect("the file git keeps there");
    }

    /// A git directory with `op` stopped in it. Of `commits`, each said by
    /// the digit it is made of, the first is the one a merge was begun on and
    /// the tip a rebase replays; the second is what is brought in, replayed
    /// onto, picked or reverted. A rebase (git's merge backend) stands on the
    /// first of two steps.
    fn stopped(op: InProgress, commits: [char; 2]) -> tempfile::TempDir {
        let dir = temp::dir();
        let [first, second] = commits.map(|digit| digit.to_string().repeat(40));
        match op {
            InProgress::Merge => {
                put(dir.path(), "ORIG_HEAD", first);
                put(dir.path(), opstate::MERGE_HEAD, second);
            }
            InProgress::Rebase => {
                put(dir.path(), "rebase-merge/orig-head", first);
                put(dir.path(), "rebase-merge/onto", second);
                put(dir.path(), "rebase-merge/msgnum", 1);
                put(dir.path(), "rebase-merge/end", 2);
            }
            InProgress::CherryPick => put(dir.path(), opstate::CHERRY_PICK_HEAD, second),
            InProgress::Revert => put(dir.path(), opstate::REVERT_HEAD, second),
        }
        dir
    }

    /// What a status read of `git_dir` has the screen show.
    fn shown(git_dir: &Path) -> StopSeen {
        let state = opstate::detect_at(git_dir);
        StopSeen::of(
            InProgress::from_state(&state).map_or("", InProgress::command),
            super::super::rebase_progress(git_dir).map_or(0, |progress| progress.current),
            standing_commits(&state, git_dir),
        )
    }

    /// What `press`, made on `seen`, is refused with over `git_dir` as it
    /// is: the kind, and the operation named. `None` where it goes on.
    fn refusal(
        seen: &StopSeen,
        press: StopPress,
        git_dir: &Path,
    ) -> Option<(ReportKind, InProgress)> {
        let state = opstate::detect_at(git_dir);
        let refused = seen.holds(press, "topic", &state, git_dir).err()?;
        let report = refused.report().expect("a report of its own");
        assert_eq!(report.name, "topic", "where a move was to land");
        let named = InProgress::named(&report.fact).expect("an operation git knows");
        Some((report.kind, named))
    }

    #[test]
    fn a_press_goes_on_over_the_stop_it_was_made_on() {
        for op in OPERATIONS {
            let dir = stopped(op, COMMITS);
            let seen = shown(dir.path());
            for press in PRESSES {
                assert_eq!(refusal(&seen, press, dir.path()), None, "{op:?}, {press:?}");
            }
        }
    }

    /// A way out alone is never pressed with none on screen: its card shows
    /// the one it leaves.
    #[test]
    fn a_press_made_with_none_standing_is_refused_over_any() {
        for op in OPERATIONS {
            let dir = stopped(op, COMMITS);
            for press in PRESSES {
                let met =
                    (press != StopPress::WayOut).then_some((ReportKind::WhileStanding(press), op));
                let refused = refusal(&StopSeen::default(), press, dir.path());
                assert_eq!(refused, met, "{op:?}, {press:?}");
            }
        }
    }

    #[test]
    fn a_stop_that_is_gone_is_missed_only_by_what_was_worded_for_it() {
        use StopPress::{Amend, Commit, Reword};
        let nothing = temp::dir();
        for op in OPERATIONS {
            let seen = shown(stopped(op, COMMITS).path());
            for press in PRESSES {
                let ended = matches!(press, Commit | Amend | Reword)
                    .then_some((ReportKind::StopEnded(press), op));
                let refused = refusal(&seen, press, nothing.path());
                assert_eq!(refused, ended, "{op:?}, {press:?}");
            }
        }
    }

    /// Over the same commits, so that the kind is all that tells the two
    /// apart — a sequence's as well, whose commit says nothing.
    #[test]
    fn an_operation_of_another_kind_is_not_the_one_pressed_on() {
        for op in OPERATIONS {
            let seen = shown(stopped(op, COMMITS).path());
            for next in OPERATIONS.into_iter().filter(|next| *next != op) {
                let dir = stopped(next, COMMITS);
                for sequence in [false, true] {
                    if sequence {
                        put(dir.path(), "sequencer/todo", "");
                    }
                    for press in PRESSES {
                        assert_eq!(
                            refusal(&seen, press, dir.path()),
                            Some((ReportKind::StopEnded(press), op)),
                            "{op:?}, then {next:?} (a sequence: {sequence}), {press:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn one_begun_from_other_commits_is_not_the_one_pressed_on() {
        for op in OPERATIONS {
            let seen = shown(stopped(op, COMMITS).path());
            let one_commit = matches!(op, InProgress::CherryPick | InProgress::Revert);
            let others: &[[char; 2]] = if one_commit {
                &[['a', 'c']]
            } else {
                &[['a', 'c'], ['c', 'b']]
            };
            for commits in others {
                let dir = stopped(op, *commits);
                for press in PRESSES {
                    assert_eq!(
                        refusal(&seen, press, dir.path()),
                        Some((ReportKind::StopEnded(press), op)),
                        "{op:?} on {commits:?}, {press:?}"
                    );
                }
            }
        }
    }

    /// The operation shown may have gone on to the commit it stands on by then
    /// ([`StopSeen`]).
    #[test]
    fn a_sequence_on_another_commit_is_not_told_to_have_ended() {
        for op in [InProgress::CherryPick, InProgress::Revert] {
            let seen = shown(stopped(op, COMMITS).path());
            let dir = stopped(op, ['a', 'c']);
            put(dir.path(), "sequencer/todo", "");
            for press in PRESSES {
                assert_eq!(refusal(&seen, press, dir.path()), None, "{op:?}, {press:?}");
            }
        }
    }

    /// Of a rebase begun anew from other commits the step says nothing: it is
    /// the one shown that has ended.
    #[test]
    fn a_rebase_on_another_step_is_told_to_have_moved_on() {
        let seen = shown(stopped(InProgress::Rebase, COMMITS).path());
        let gone_on = stopped(InProgress::Rebase, COMMITS);
        let anew = stopped(InProgress::Rebase, ['c', 'b']);
        for dir in [&gone_on, &anew] {
            put(dir.path(), "rebase-merge/msgnum", 2);
        }
        for press in PRESSES {
            assert_eq!(
                refusal(&seen, press, gone_on.path()),
                Some((ReportKind::StopMoved(press), InProgress::Rebase)),
                "{press:?}"
            );
            assert_eq!(
                refusal(&seen, press, anew.path()),
                Some((ReportKind::StopEnded(press), InProgress::Rebase)),
                "{press:?}"
            );
        }
    }

    /// Shown without them, or standing with files that cannot be read: one of
    /// the same kind is taken for the one shown.
    #[test]
    fn commits_and_steps_that_were_not_read_tell_nothing_apart() {
        for op in OPERATIONS {
            let unread = StopSeen::of(op.command(), 0, String::new());
            let dir = stopped(op, ['a', 'c']);
            for press in PRESSES {
                assert_eq!(
                    refusal(&unread, press, dir.path()),
                    None,
                    "{op:?}, {press:?}"
                );
            }
        }
        let seen = shown(stopped(InProgress::Rebase, COMMITS).path());
        let bare = temp::dir();
        std::fs::create_dir(bare.path().join("rebase-merge")).expect("the rebase's folder");
        for press in PRESSES {
            assert_eq!(refusal(&seen, press, bare.path()), None, "{press:?}");
        }
    }

    #[test]
    fn a_bisect_is_no_operation_to_any_press() {
        let dir = temp::dir();
        put(dir.path(), "BISECT_LOG", "git bisect start");
        assert_eq!(shown(dir.path()), StopSeen::default());
        for press in PRESSES {
            let refused = refusal(&StopSeen::default(), press, dir.path());
            assert_eq!(refused, None, "{press:?}");
        }
    }
}
