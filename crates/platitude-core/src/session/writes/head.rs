//! Where HEAD stood as a press acting on it was made ([`HeadSeen`]), and the
//! check a write that carries it makes before git touches anything
//! ([`head_stands`]).

use super::*;

/// Where HEAD stood as the press that acts on it was made: the screen's
/// reading (`offers::TreeStanding::head_seen`), the branch it was on — or,
/// detached, the commit — and the commit that branch was at.
///
/// A write that acts on whatever HEAD is on — merges into it, replays it,
/// takes commits onto it, resets it — carries it and checks it as it runs
/// ([`head_stands`]): a switch queued in front of it, a menu row pressed in
/// the turn before it stood again, or HEAD moved from outside the window
/// never has the press act on another branch than the one it was made on.
/// It is refused with nothing touched (`ReportKind::HeadLeft` /
/// `ReportKind::HeadMoved`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadSeen {
    /// `None` detached.
    branch: Option<String>,
    /// `None` on a branch with no commit yet.
    tip: Option<Oid>,
}

/// How much of [`HeadSeen`] a write holds to as it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Holds {
    /// The branch HEAD is on — detached, the commit: what lands on it may
    /// have moved it, and the press still means that branch.
    Branch,
    /// The branch and the commit it is at: the press weighed what it takes
    /// off the branch from there (a reset).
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
    /// stayed on its branch, or detached, and moved.
    fn refusal(&self, now: &crate::refs::HeadState) -> GitError {
        if self.branch == now.branch {
            crate::report::head_moved()
        } else {
            crate::report::head_left()
        }
    }
}

/// Refuses the write before git runs anything where HEAD has left what
/// `seen` holds it to (`holds`).
pub(super) async fn head_stands(
    exec: &GitExecutor,
    repo: &RepoInfo,
    seen: &HeadSeen,
    holds: Holds,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let now = crate::refs::head_state(exec, &repo.workdir, cancel).await?;
    if seen.stands(&now, holds) {
        return Ok(());
    }
    Err(seen.refusal(&now))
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
        let kind =
            |seen: &HeadSeen, now: &HeadState| seen.refusal(now).report().map(|report| report.kind);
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
}
