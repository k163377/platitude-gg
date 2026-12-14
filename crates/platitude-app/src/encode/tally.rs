//! How many lines a reading adds and removes, and how the pane says it:
//! `+x -y` — all a hunk's heading says (the lines round a hunk open where
//! they stand, `platitude_core::reveal`, user decision), and what the DIFF
//! band says after the path (`DiffPaneHeader`). Counted and spelled here,
//! drawn by one part (`LineTally`), which is handed the words.

use platitude_core::parse::diff::{DiffHunk, DiffLineKind, FilePatch};

/// The lines added and removed.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    pub added: u64,
    pub removed: u64,
}

impl Tally {
    pub fn of_hunk(hunk: &DiffHunk) -> Self {
        hunk.lines
            .iter()
            .fold(Self::default(), |tally, line| match line.kind {
                DiffLineKind::Addition => Self {
                    added: tally.added + 1,
                    ..tally
                },
                DiffLineKind::Deletion => Self {
                    removed: tally.removed + 1,
                    ..tally
                },
                DiffLineKind::Context | DiffLineKind::NoNewline => tally,
            })
    }

    /// Every hunk of every patch the reading holds, stacked commits'
    /// included.
    pub fn of_patches(patches: &[FilePatch]) -> Self {
        patches
            .iter()
            .flat_map(|patch| &patch.hunks)
            .map(Self::of_hunk)
            .fold(Self::default(), |sum, hunk| Self {
                added: sum.added + hunk.added,
                removed: sum.removed + hunk.removed,
            })
    }

    /// `+x` and `-y`, each count whole or with `cut` cut to its thousands
    /// or millions (`short_count`) — what the band says where the whole
    /// would cut the path; both empty where no line changes, which a reader
    /// leaves unsaid.
    pub fn words(self, cut: bool) -> (String, String) {
        if self == Self::default() {
            return (String::new(), String::new());
        }
        let count = |n: u64| if cut { short_count(n) } else { n.to_string() };
        (
            format!("+{}", count(self.added)),
            format!("-{}", count(self.removed)),
        )
    }
}

/// `1.2k` / `12k` / `3.4M`: one decimal below ten of the unit, cut down
/// rather than rounded — rounded, `999_950` would say `1000.0k`, and a
/// count says no more lines than there are.
fn short_count(n: u64) -> String {
    let (unit, mark) = match n {
        0..1_000 => return n.to_string(),
        1_000..1_000_000 => (1_000, "k"),
        _ => (1_000_000, "M"),
    };
    let whole = n / unit;
    let tenth = n % unit * 10 / unit;
    if whole >= 10 || tenth == 0 {
        format!("{whole}{mark}")
    } else {
        format!("{whole}.{tenth}{mark}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_under_a_thousand_stays_whole() {
        assert_eq!(short_count(0), "0");
        assert_eq!(short_count(999), "999");
    }

    #[test]
    fn a_count_of_thousands_keeps_one_decimal_below_ten_cut_down() {
        assert_eq!(short_count(1_000), "1k");
        assert_eq!(short_count(1_049), "1k");
        assert_eq!(short_count(1_250), "1.2k");
        assert_eq!(short_count(9_999), "9.9k");
        assert_eq!(short_count(10_000), "10k");
        assert_eq!(short_count(999_999), "999k");
    }

    #[test]
    fn a_count_of_millions_says_m() {
        assert_eq!(short_count(1_000_000), "1M");
        assert_eq!(short_count(3_456_789), "3.4M");
        assert_eq!(short_count(12_000_000), "12M");
    }

    #[test]
    fn a_reading_says_both_counts_whole_or_cut() {
        let tally = Tally {
            added: 12_345,
            removed: 0,
        };
        assert_eq!(tally.words(false), ("+12345".to_string(), "-0".to_string()));
        assert_eq!(tally.words(true), ("+12k".to_string(), "-0".to_string()));
    }

    #[test]
    fn a_reading_that_changes_no_line_says_nothing() {
        assert_eq!(
            Tally::default().words(false),
            (String::new(), String::new())
        );
    }
}
