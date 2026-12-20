//! What a press chose of a patch, and the side it is applied on.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchSide {
    /// Applied as-is, onto the patch's old side (staging).
    Forward,
    /// Applied with `git apply -R`, onto the patch's new side (unstaging).
    Reverse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HunkSelect {
    /// Hunk index within the whole patch, counted in output order (the
    /// same order [`crate::parse::diff::parse_patch`] yields).
    pub hunk: usize,
    /// Indices of the changed lines to include, addressing the hunk's line
    /// list as the parser produces it. `None` selects the entire hunk.
    pub lines: Option<Vec<usize>>,
}

impl HunkSelect {
    pub fn whole(hunk: usize) -> Self {
        Self { hunk, lines: None }
    }

    pub fn lines(hunk: usize, lines: impl IntoIterator<Item = usize>) -> Self {
        Self {
            hunk,
            lines: Some(lines.into_iter().collect()),
        }
    }

    pub(super) fn includes(&self, line: usize) -> bool {
        match &self.lines {
            None => true,
            Some(set) => set.contains(&line),
        }
    }
}
