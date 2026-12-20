//! What the worktree lets a stash do, decided in one place.

/// What the worktree lets a stash do. Every refusal is git's own, shown
/// before the press (the toolbar's words: `BandStashButton`; a file row's
/// reason: [`crate::menu::lines`] on [`crate::menu::On::Files`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StashStanding {
    /// No commit yet ("You do not have the initial commit yet"): git
    /// refuses however dirty the tree is.
    Unborn,
    /// A file is unmerged ("needs merge"). git then turns every push down
    /// whole, one naming only paths in no conflict included (`error: could
    /// not write index` / `<path>: needs merge`, exit 1, nothing set aside —
    /// measured on 2.51), so a conflict anywhere in the tree is the answer
    /// for a stash of chosen paths too. Told by unmerged paths, not by an
    /// operation standing: settled, a stash goes through mid-operation.
    Conflicts,
    /// Nothing uncommitted to set aside.
    Clean,
    /// The push puts a pending file needing Git LFS where git cannot run
    /// it, its filter required, through the filter (`lfs::Press::Stash`).
    /// One it cleans — untracked included — turns it down whole (`clean
    /// filter 'lfs' failed` / `Cannot save the current worktree state`,
    /// exit 1, nothing set aside); one it puts HEAD's content back over
    /// fails after the entry is made, the file left deleted (`smudge filter
    /// lfs failed`) — both measured on 2.55.
    LfsStuck,
    /// Anything staged, unstaged or untracked; git takes all three.
    Ready,
}

impl StashStanding {
    /// The word the UI branches on (the toolbar's stash button).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unborn => "unborn",
            Self::Conflicts => "conflicts",
            Self::Clean => "clean",
            Self::LfsStuck => "lfs-stuck",
            Self::Ready => "ready",
        }
    }

    /// The standing [`Self::as_str`] words; `None` for any other word — the
    /// empty one a tree not read yet carries.
    pub fn from_word(word: &str) -> Option<Self> {
        [
            Self::Unborn,
            Self::Conflicts,
            Self::Clean,
            Self::LfsStuck,
            Self::Ready,
        ]
        .into_iter()
        .find(|standing| standing.as_str() == word)
    }
}

/// The standing, off a status already in hand (no git runs).
/// `head_missing`: no commit yet (`WorktreeStatus::branch_oid` is `None`);
/// `lfs_stuck`: the push meets a pending file needing Git LFS where git
/// cannot run it ([`StashStanding::LfsStuck`]).
/// The one place a stash's availability is decided: the band's
/// `BandStashButton.mode` reads it, and the menu type greys a file row's
/// `stash` off it (`menu::stash_why`, which the button's tip says too).
pub fn standing(
    head_missing: bool,
    counts: &crate::status::Counts,
    lfs_stuck: bool,
) -> StashStanding {
    if head_missing {
        return StashStanding::Unborn;
    }
    if counts.conflicted > 0 {
        return StashStanding::Conflicts;
    }
    if counts.staged + counts.unstaged + counts.untracked == 0 {
        return StashStanding::Clean;
    }
    if lfs_stuck {
        return StashStanding::LfsStuck;
    }
    StashStanding::Ready
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standing_names_the_one_refusal_that_applies() {
        use crate::status::Counts;
        let counts = |staged, unstaged, untracked, conflicted| Counts {
            staged,
            unstaged,
            untracked,
            conflicted,
            partially_staged: 0,
        };
        // Unborn outranks everything: git refuses however dirty the tree is.
        assert_eq!(
            standing(true, &counts(1, 2, 3, 0), false).as_str(),
            "unborn"
        );
        assert_eq!(
            standing(false, &counts(1, 0, 0, 2), true).as_str(),
            "conflicts"
        );
        assert_eq!(
            standing(false, &counts(0, 0, 0, 0), false).as_str(),
            "clean"
        );
        assert_eq!(
            standing(false, &counts(0, 0, 1, 0), false).as_str(),
            "ready"
        );
        assert_eq!(
            standing(false, &counts(2, 1, 0, 0), false).as_str(),
            "ready"
        );
        // A file git cannot clean turns the whole push down.
        assert_eq!(
            standing(false, &counts(0, 1, 1, 0), true).as_str(),
            "lfs-stuck"
        );
    }

    /// The word a standing goes out in reads back as it; any other — the empty
    /// one of a tree not read yet — as none.
    #[test]
    fn a_standing_reads_back_from_its_word() {
        for standing in [
            StashStanding::Unborn,
            StashStanding::Conflicts,
            StashStanding::Clean,
            StashStanding::Ready,
        ] {
            assert_eq!(StashStanding::from_word(standing.as_str()), Some(standing));
        }
        assert_eq!(StashStanding::from_word(""), None);
        assert_eq!(StashStanding::from_word("Ready"), None);
    }
}
