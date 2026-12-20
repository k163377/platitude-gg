//! What a ref's menu row names, and where it leads.

/// The kind of ref a menu row stands on, in the words the chip records
/// carry (`branch` / `remote` / `tag` / `stash`), and `worktree` for a
/// worktree on no branch (its WORKTREES row, or its chip on the graph,
/// named by its folder).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefKind {
    Branch,
    Remote,
    Tag,
    Stash,
    /// Another worktree, named by its path. What the row leads to is
    /// that worktree ([`Leads::Itself`]) while it is not the one the tab
    /// stands in.
    Worktree,
}

impl RefKind {
    /// The kind a menu names itself by; `None` for anything else — the
    /// HEAD marker, or a row still loading.
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "branch" => Some(Self::Branch),
            "remote" => Some(Self::Remote),
            "tag" => Some(Self::Tag),
            "stash" => Some(Self::Stash),
            "worktree" => Some(Self::Worktree),
            _ => None,
        }
    }

    /// The row names a branch — a local one or a remote one — and a local
    /// branch it lands on (`SwitchTarget::from_words`).
    pub fn names_branch(self) -> bool {
        matches!(self, Self::Branch | Self::Remote)
    }
}

/// Where a row leads besides the tree the tab stands in: the other
/// worktree a press on it opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Leads {
    /// Nowhere else: no other worktree has the row's branch out, the tab
    /// stands in the row's worktree, or the row names neither.
    #[default]
    Nowhere,
    /// Another worktree has the row's branch out — a remote row's through
    /// the local branch of its name. git refuses switching to it and
    /// deleting it there (`is already used by worktree at`).
    Holder,
    /// The row is a worktree on no branch, and not the one the tab stands
    /// in.
    Itself,
}

impl Leads {
    /// The word the worktrees' record carries it in (`NavSectionModel`'s
    /// `leadOf`); empty for [`Self::Nowhere`].
    pub fn word(self) -> &'static str {
        match self {
            Self::Nowhere => "",
            Self::Holder => "holder",
            Self::Itself => "itself",
        }
    }

    /// The lead [`Self::word`] wrote; `None` for any other word.
    pub fn from_word(word: &str) -> Option<Self> {
        [Self::Nowhere, Self::Holder, Self::Itself]
            .into_iter()
            .find(|leads| leads.word() == word)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_branch_is_named_by_a_local_or_a_remote_row_alone() {
        for (word, branch) in [
            ("branch", true),
            ("remote", true),
            ("tag", false),
            ("stash", false),
            ("worktree", false),
        ] {
            assert_eq!(
                RefKind::from_word(word).map(RefKind::names_branch),
                Some(branch),
                "{word}"
            );
        }
    }

    #[test]
    fn a_kind_word_nothing_answers_to_is_no_kind() {
        assert_eq!(RefKind::from_word("HEAD"), None);
        assert_eq!(RefKind::from_word(""), None);
        assert_eq!(RefKind::from_word("branch"), Some(RefKind::Branch));
        assert_eq!(
            RefKind::from_word("worktree"),
            Some(RefKind::Worktree),
            "the chip's word"
        );
    }

    #[test]
    fn every_lead_reads_back_as_its_word() {
        for leads in [Leads::Nowhere, Leads::Holder, Leads::Itself] {
            assert_eq!(Leads::from_word(leads.word()), Some(leads));
        }
        assert_eq!(Leads::from_word("elsewhere"), None);
    }
}
