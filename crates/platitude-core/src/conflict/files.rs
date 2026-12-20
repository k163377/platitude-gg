//! The conflicted files of a worktree, and how each one conflicts.

use crate::status::{StatusItem, WorktreeStatus};

/// How a conflicted file conflicts, derived from its two stage letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictKind {
    /// Both sides changed the content (`UU`).
    BothModified,
    /// Both sides added the path (`AA`).
    BothAdded,
    /// Deleted here, modified there (`DU`).
    DeletedByUs,
    /// Modified here, deleted there (`UD`).
    DeletedByThem,
    /// Added here only (`AU`).
    AddedByUs,
    /// Added there only (`UA`).
    AddedByThem,
    /// Both sides deleted it (`DD`).
    BothDeleted,
    /// Any other stage combination git may report.
    Other,
}

impl ConflictKind {
    pub(crate) fn from_stages(ours: char, theirs: char) -> Self {
        match (ours, theirs) {
            ('U', 'U') => ConflictKind::BothModified,
            ('A', 'A') => ConflictKind::BothAdded,
            ('D', 'U') => ConflictKind::DeletedByUs,
            ('U', 'D') => ConflictKind::DeletedByThem,
            ('A', 'U') => ConflictKind::AddedByUs,
            ('U', 'A') => ConflictKind::AddedByThem,
            ('D', 'D') => ConflictKind::BothDeleted,
            _ => ConflictKind::Other,
        }
    }

    /// True when a merge tool has content on both sides to work with
    /// (`UU` / `AA`); the rest are decided by picking a side.
    pub fn is_content_conflict(self) -> bool {
        matches!(self, ConflictKind::BothModified | ConflictKind::BothAdded)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictedFile {
    pub path: String,
    pub kind: ConflictKind,
}

/// Conflicted entries of a status snapshot, in git's order.
pub fn conflicted(status: &WorktreeStatus) -> Vec<ConflictedFile> {
    status
        .conflicted()
        .filter_map(|item| match item {
            StatusItem::Unmerged { ours, theirs, path } => Some(ConflictedFile {
                path: path.clone(),
                kind: ConflictKind::from_stages(*ours, *theirs),
            }),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_stage_letters() {
        assert_eq!(
            ConflictKind::from_stages('U', 'U'),
            ConflictKind::BothModified
        );
        assert_eq!(
            ConflictKind::from_stages('D', 'U'),
            ConflictKind::DeletedByUs
        );
        assert_eq!(ConflictKind::from_stages('X', 'Y'), ConflictKind::Other);
    }

    #[test]
    fn only_content_conflicts_are_worth_a_merge_tool() {
        assert!(ConflictKind::BothModified.is_content_conflict());
        assert!(!ConflictKind::BothDeleted.is_content_conflict());
        assert!(!ConflictKind::DeletedByThem.is_content_conflict());
    }

    #[test]
    fn extracts_conflicted_entries_only() {
        let status = WorktreeStatus {
            items: vec![
                StatusItem::Unmerged {
                    ours: 'U',
                    theirs: 'U',
                    path: "both.txt".into(),
                },
                StatusItem::Untracked {
                    path: "new.txt".into(),
                },
            ],
            ..Default::default()
        };
        let files = conflicted(&status);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "both.txt");
        assert_eq!(files[0].kind, ConflictKind::BothModified);
    }
}
