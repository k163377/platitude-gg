//! What the panes point at: where a part of a diff stands, and the key a
//! diff is read under.

use platitude_core::details::DiffTarget;
use platitude_core::patch::HunkSelect;

/// Where a part of a diff stands: one hunk, and one line of it or
/// (`None`) the whole of it — the indices [`HunkSelect`] addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartAt {
    pub hunk: usize,
    pub line: Option<usize>,
}

impl PartAt {
    /// The pane's signed pair, the one place it is read: a negative hunk is
    /// a row outside any hunk (the binary-file note), which names nothing;
    /// a negative line takes the whole hunk.
    pub fn of(hunk: i32, line: i32) -> Option<Self> {
        Some(Self {
            hunk: usize::try_from(hunk).ok()?,
            line: usize::try_from(line).ok(),
        })
    }

    /// The pair back as the pane holds it.
    pub fn signed(self) -> (i32, i32) {
        let signed = |at: usize| i32::try_from(at).unwrap_or(i32::MAX);
        (signed(self.hunk), self.line.map_or(-1, signed))
    }

    pub fn select(self) -> HunkSelect {
        match self.line {
            Some(line) => HunkSelect::lines(self.hunk, [line]),
            None => HunkSelect::whole(self.hunk),
        }
    }
}

pub fn diff_key(target: &DiffTarget) -> String {
    match target {
        DiffTarget::Commit { oid, path, .. } => format!("commit:{}:{path}", oid.to_hex()),
        // Both ends, so the key changes when either does — the pane
        // re-reads a file whose comparison moved under it.
        DiffTarget::Range { from, to, path, .. } => {
            format!("range:{}:{}:{path}", from.to_hex(), to.to_hex())
        }
        // Every commit in it, for the same reason.
        DiffTarget::Choice { oids, path, .. } => {
            let held: Vec<String> = oids.iter().map(platitude_core::Oid::to_hex).collect();
            format!("choice:{}:{path}", held.join(","))
        }
        DiffTarget::Staged { path, .. } => format!("staged:{path}"),
        DiffTarget::Unstaged { path } => format!("unstaged:{path}"),
        DiffTarget::Untracked { path } => format!("untracked:{path}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_negative_line_selects_the_whole_hunk() {
        let whole = PartAt::of(3, -1).unwrap();
        assert_eq!(whole.select(), HunkSelect::whole(3));
        assert_eq!(whole.signed(), (3, -1));
        let line = PartAt::of(3, 4).unwrap();
        assert_eq!(line.select(), HunkSelect::lines(3, [4]));
        assert_eq!(line.signed(), (3, 4));
    }

    #[test]
    fn a_row_with_no_hunk_selects_nothing() {
        // Rows outside any hunk (the binary-file note) carry -1.
        assert_eq!(PartAt::of(-1, -1), None);
        assert_eq!(PartAt::of(-1, 2), None);
    }
}
