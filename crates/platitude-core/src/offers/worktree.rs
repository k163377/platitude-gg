//! What a row does about a worktree: the rename of one on no branch, and how a
//! branch goes out in a new one.

/// What the spaced second click does on a worktree with no branch out, whose
/// name is its folder (デザイン規約 §グラフ行のダブルクリック「箱のプレースホルダ」).
/// A worktree with a branch out renames the branch, and asks nothing here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreeRename {
    /// The name box opens on the folder's name (`Worktree name`).
    Box,
    /// Nothing: git never moves the repository's own worktree, as it never
    /// removes it ([`crate::menu::Part::OtherWorktree`]).
    Never,
    /// No box; the notice bar says the folder cannot be renamed, and why
    /// (`RepoPage.refuseWorktreeRename`): a lock, which git keeps the folder
    /// for —
    Locked,
    /// — a folder that is gone, of which git has nothing to move —
    Gone,
    /// — or one that stands without its `.git`, which git no longer takes for
    /// the worktree it lists, and will not move.
    NotAWorktree,
}

impl WorktreeRename {
    /// The answer as a word, the shape `GitFacts.worktreeRename` answers with:
    /// `box`, `locked`, `gone`, `not-a-worktree`, or empty for nothing.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Box => "box",
            Self::Never => "",
            Self::Locked => "locked",
            Self::Gone => "gone",
            Self::NotAWorktree => "not-a-worktree",
        }
    }
}

/// The rule, over what git lists of the worktree
/// ([`crate::worktrees::WorktreeEntry`]): `main`, the repository's own;
/// `locked`; `prunable`, its `.git` gone, which git says of neither of the
/// two; and then `folder_gone`, the folder gone with it.
#[must_use]
pub fn worktree_rename(
    main: bool,
    locked: bool,
    prunable: bool,
    folder_gone: bool,
) -> WorktreeRename {
    if main {
        WorktreeRename::Never
    } else if locked {
        WorktreeRename::Locked
    } else if !prunable {
        WorktreeRename::Box
    } else if folder_gone {
        WorktreeRename::Gone
    } else {
        WorktreeRename::NotAWorktree
    }
}

/// How the row's branch goes out in the new worktree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreeCheckout {
    /// A local branch no worktree has out: checked out as it is.
    Branch,
    /// A remote branch with no local one of its name: a local one is made
    /// to follow it, as `switch` makes one.
    Track,
}

impl WorktreeCheckout {
    /// The word the menu's answer carries it in
    /// (`encode::MenuAnswer.worktree_add`).
    pub fn word(self) -> &'static str {
        match self {
            Self::Branch => "branch",
            Self::Track => "track",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A worktree on no branch: the box opens on its folder, but on the
    /// repository's own worktree nothing happens, and a lock, a gone folder or one
    /// left without its `.git` says why instead.
    #[test]
    fn a_folder_is_renamed_unless_git_would_keep_it() {
        let of = |main, locked, prunable, folder_gone| {
            worktree_rename(main, locked, prunable, folder_gone).word()
        };
        assert_eq!(of(false, false, false, false), "box");
        assert_eq!(of(true, false, false, false), "", "git never moves it");
        assert_eq!(of(false, true, false, false), "locked");
        assert_eq!(of(false, false, true, true), "gone");
        assert_eq!(of(false, false, true, false), "not-a-worktree");
    }
}
