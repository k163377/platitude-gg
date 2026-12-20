//! Where HEAD stood as a press acting on it was made ([`HeadSeen`]), and the
//! check a write that carries it makes before git touches anything
//! ([`head_stands`]).

use super::stop::none_stands;
use super::*;
use crate::report::StopPress;

/// Where HEAD stood as the press that acts on it was made: the screen's
/// reading (`offers::TreeStanding::head_seen`), the branch it was on — or,
/// detached, the commit — and the commit that branch was at.
///
/// A write that acts on whatever HEAD is on — merges into it, replays it,
/// takes commits onto it, commits on it, resets it — carries it and checks
/// it as it runs
/// ([`head_stands`]): a switch queued in front of it, a menu row pressed in
/// the turn before it stood again, or HEAD moved from outside the window
/// never has the press act on another branch than the one it was made on.
/// It is refused with nothing touched (`ReportKind::HeadLeft` /
/// `ReportKind::HeadMoved`). A pull is not: git has a command that names
/// the branch where HEAD has left it, so the pull follows its branch
/// ([`branch_found`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadSeen {
    /// `None` detached.
    branch: Option<String>,
    /// `None` on a branch with no commit yet.
    tip: Option<Oid>,
}

/// What a write that holds to HEAD was asked to do: the word its refusal
/// carries for the screen's heading (`report::ReportKind::HeadLeft`,
/// `NeedsLfs`, `CopyRefused`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::session) enum Asked {
    Merge,
    Pull,
    Rebase,
    CherryPick,
    Revert,
    Squash,
    Drop,
    Reword,
    Reset,
    Commit,
    Amend,
}

impl Asked {
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Pull => "pull",
            Self::Rebase => "rebase",
            Self::CherryPick => "cherry-pick",
            Self::Revert => "revert",
            Self::Squash => "squash",
            Self::Drop => "drop",
            Self::Reword => "reword",
            Self::Reset => "reset",
            Self::Commit => "commit",
            Self::Amend => "amend",
        }
    }

    /// The same press, as a refusal over a stopped operation names it.
    pub(super) fn press(self) -> StopPress {
        match self {
            Self::Merge => StopPress::Merge,
            Self::Pull => StopPress::Pull,
            Self::Rebase => StopPress::Rebase,
            Self::CherryPick => StopPress::CherryPick,
            Self::Revert => StopPress::Revert,
            Self::Squash => StopPress::Squash,
            Self::Drop => StopPress::Drop,
            Self::Reword => StopPress::Reword,
            Self::Reset => StopPress::Reset,
            Self::Commit => StopPress::Commit,
            Self::Amend => StopPress::Amend,
        }
    }
}

/// How much of [`HeadSeen`] a write holds to as it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Holds {
    /// The branch HEAD is on — detached, the commit: what lands on it may
    /// have moved it, and the press still means that branch. Detached there
    /// is no name that stayed, so another commit is another place.
    Branch,
    /// The branch and the commit it is at: the press weighed what it takes
    /// off the branch from there (a reset, an amend).
    Tip,
}

impl HeadSeen {
    /// HEAD on `branch` — empty for detached — at `tip`.
    #[must_use]
    pub fn on(branch: &str, tip: Option<Oid>) -> Self {
        Self {
            branch: (!branch.is_empty()).then(|| branch.to_string()),
            tip,
        }
    }

    /// The branch the press was made on; `None` detached.
    pub(super) fn branch(&self) -> Option<&str> {
        self.branch.as_deref()
    }

    /// Whether HEAD as it is (`now`) is still where this was seen, as far
    /// as `holds` goes.
    pub(super) fn stands(&self, now: &crate::refs::HeadState, holds: Holds) -> bool {
        let branch = self.branch == now.branch;
        match (holds, &self.branch) {
            (Holds::Branch, Some(_)) => branch,
            (Holds::Branch, None) | (Holds::Tip, _) => branch && self.tip == now.oid,
        }
    }

    /// Why HEAD as it is (`now`) no longer stands where this was seen: it
    /// went to another branch — onto one or off one among it —, or it
    /// stayed on its branch, or detached, and moved. Named by the branch
    /// the press was made on and by what it asked.
    fn refusal(&self, now: &crate::refs::HeadState, asked: Asked) -> GitError {
        let on = self.branch.as_deref().unwrap_or_default();
        if self.branch == now.branch {
            crate::report::head_moved(on, asked.word())
        } else {
            crate::report::head_left(on, asked.word())
        }
    }
}

/// Refuses the write — one asked to do `asked` — before git runs anything
/// where HEAD has left what `seen` holds it to (`holds`). Asked behind
/// whatever the write reads for itself, a copy of the work above all: HEAD can
/// move while that runs. Answers where it read HEAD.
pub(super) async fn head_stands(
    exec: &GitExecutor,
    repo: &RepoInfo,
    seen: &HeadSeen,
    holds: Holds,
    asked: Asked,
    cancel: &CancellationToken,
) -> Result<crate::refs::HeadState, GitError> {
    let now = crate::refs::head_state(exec, &repo.workdir, cancel).await?;
    if seen.stands(&now, holds) {
        return Ok(now);
    }
    Err(seen.refusal(&now, asked))
}

/// What a merge, a pick, a revert or a rewrite was pressed on: the branch
/// `seen` saw, with no operation standing (`menu::Why::StoppedOperation`).
/// Asked as the last read before git ([`Self::stands`]) — each time, where the
/// command is run again behind a stash (`build::Carried`). A pull asks the
/// same two as often, and follows its branch where HEAD has left it
/// (`remotes::pull_pressed`).
#[derive(Clone, Copy)]
pub(in crate::session) struct AsPressed<'a> {
    pub(in crate::session) seen: &'a HeadSeen,
    pub(in crate::session) asked: Asked,
}

impl AsPressed<'_> {
    /// [`head_stands`] on the branch, then [`none_stands`]. Answers where it
    /// read HEAD.
    pub(in crate::session) async fn stands(
        &self,
        exec: &GitExecutor,
        repo: &RepoInfo,
        cancel: &CancellationToken,
    ) -> Result<crate::refs::HeadState, GitError> {
        let asked = self.asked;
        let now = head_stands(exec, repo, self.seen, Holds::Branch, asked, cancel).await?;
        none_stands(exec, repo, asked.press(), cancel).await?;
        Ok(now)
    }
}

/// Where a write that names its branch to git either way finds the branch
/// its press was made on, as it runs ([`branch_found`]).
pub(super) enum Found<'a> {
    /// HEAD is on it: the write runs in this worktree.
    Here,
    /// HEAD has left it: the write reaches the branch by its name.
    Aside(&'a str),
}

/// Where the branch `seen` was on is as the write runs. Pressed on
/// no branch, there is none to name, and HEAD off the commit it was on is
/// refused as [`head_stands`] refuses it.
pub(super) async fn branch_found<'a>(
    exec: &GitExecutor,
    repo: &RepoInfo,
    seen: &'a HeadSeen,
    asked: Asked,
    cancel: &CancellationToken,
) -> Result<Found<'a>, GitError> {
    let now = crate::refs::head_state(exec, &repo.workdir, cancel).await?;
    if seen.stands(&now, Holds::Branch) {
        return Ok(Found::Here);
    }
    match seen.branch() {
        Some(branch) => Ok(Found::Aside(branch)),
        None => Err(seen.refusal(&now, asked)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refs::HeadState;

    fn oid(byte: u8) -> Oid {
        Oid::from_hex(format!("{byte:02x}").repeat(20).as_bytes()).expect("hex")
    }

    /// A press on a branch holds to the branch, whatever landed on it, or
    /// to the branch and its commit; a detached press holds to the commit.
    #[test]
    fn a_press_holds_to_the_branch_or_to_its_commit() {
        let seen = HeadSeen::on("main", Some(oid(1)));
        let main_at = |byte| HeadState::of(Some("main".to_string()), Some(oid(byte)));
        assert!(seen.stands(&main_at(1), Holds::Branch));
        assert!(seen.stands(&main_at(2), Holds::Branch), "a commit landed");
        assert!(seen.stands(&main_at(1), Holds::Tip));
        assert!(!seen.stands(&main_at(2), Holds::Tip));
        let side = HeadState::of(Some("side".to_string()), Some(oid(1)));
        assert!(!seen.stands(&side, Holds::Branch), "another branch");
        let detached = HeadState::of(None, Some(oid(1)));
        assert!(!seen.stands(&detached, Holds::Branch));

        let loose = HeadSeen::on("", Some(oid(1)));
        assert!(loose.stands(&detached, Holds::Branch));
        assert!(!loose.stands(&HeadState::of(None, Some(oid(2))), Holds::Branch));
        assert!(!loose.stands(&main_at(1), Holds::Branch));
    }

    /// HEAD gone to another branch, onto one or off one, has left where the
    /// press saw it; on the branch it was on, or still detached, at another
    /// commit, it has moved.
    #[test]
    fn a_refusal_says_whether_head_left_or_moved() {
        use crate::report::ReportKind;
        let kind = |seen: &HeadSeen, now: &HeadState| {
            seen.refusal(now, Asked::Merge)
                .report()
                .map(|report| report.kind)
        };
        let main = HeadSeen::on("main", Some(oid(1)));
        let loose = HeadSeen::on("", Some(oid(1)));
        assert_eq!(
            kind(
                &main,
                &HeadState::of(Some("main".to_string()), Some(oid(2)))
            ),
            Some(ReportKind::HeadMoved)
        );
        assert_eq!(
            kind(
                &main,
                &HeadState::of(Some("side".to_string()), Some(oid(1)))
            ),
            Some(ReportKind::HeadLeft)
        );
        assert_eq!(
            kind(&main, &HeadState::of(None, Some(oid(1)))),
            Some(ReportKind::HeadLeft)
        );
        assert_eq!(
            kind(
                &loose,
                &HeadState::of(Some("main".to_string()), Some(oid(1)))
            ),
            Some(ReportKind::HeadLeft),
            "onto a branch"
        );
        assert_eq!(
            kind(&loose, &HeadState::of(None, Some(oid(2)))),
            Some(ReportKind::HeadMoved),
            "detached to another commit"
        );
    }

    /// The refusal carries what the screen's heading and line are written
    /// from: the branch the press was made on — none off any — and what it
    /// asked.
    #[test]
    fn a_refusal_names_the_branch_pressed_on_and_what_was_asked() {
        let says = |seen: &HeadSeen, asked: Asked| {
            let refusal = seen.refusal(&HeadState::of(None, Some(oid(2))), asked);
            refusal
                .report()
                .map(|report| (report.name.clone(), report.fact.clone()))
        };
        let main = HeadSeen::on("main", Some(oid(1)));
        let loose = HeadSeen::on("", Some(oid(1)));
        assert_eq!(
            says(&main, Asked::CherryPick),
            Some(("main".to_string(), "cherry-pick".to_string()))
        );
        assert_eq!(
            says(&loose, Asked::Amend),
            Some((String::new(), "amend".to_string()))
        );
    }
}
