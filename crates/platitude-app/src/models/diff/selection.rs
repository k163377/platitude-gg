//! The reader's own selection of the diff's text: where it runs, what
//! each row draws of it, and what it hands the clipboard
//! (デザイン規約 §diff の中身をコピーする). It lives here because only
//! `shown` holds the file's own bytes: which bytes were picked is the
//! question only the side holding the original lines can answer. The hand
//! is `DiffTextSelect`, the menu `DiffRowMenu`.
//!
//! **Column**: `0` is the rows' own lines (the only one as one column, the
//! old side when split), `1` the new side of a split row; a drag is of one
//! column, the file the press picked (`DiffTextSelect`). Its wash goes on
//! `sel` / `pair_sel`.
//!
//! **Place**: a position in the line as the row spells it, asked of the
//! row's own layout (`LineRuler`) and turned into a byte and back here
//! (`encode::markup::source_byte` / `spelled_ranges`) — no font measuring,
//! no column counting.
//!
//! **The copy comes from the file's bytes**: a coloured row's `text` has
//! its tabs spelled out as `&nbsp;` (`encode::markup`), so a copy off the
//! screen would paste spaces.

use std::ops::{Range, RangeInclusive};

use platitude_core::word;

use super::*;

/// One row's share of the selection before it is spelled out — so the rows
/// a drag sweeps on every move compare without building strings.
#[derive(Clone, PartialEq, Eq)]
enum Wash {
    /// Not in the selection, or in it but not a line the plain copy takes.
    None,
    /// In it from end to end.
    Whole,
    /// In it over these bytes of the row's source line — empty for an end
    /// row the selection only touches the edge of.
    Part(Range<usize>),
}

/// The selection as it stands: the column it is of, and what the hand
/// holds there (`Selection` — the two ends, and a double-click's word).
/// One value, replaced whole, so a column never stands without ends. The
/// model holds one or none — none is nothing selected, and ends on one
/// position are a selection holding nothing (`SelectionEnds`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DiffSelection {
    side: i32,
    held: Selection,
}

impl DiffModel {
    /// The source line (the file's own bytes) column `side` of row `row`
    /// draws.
    pub(super) fn source_line(&self, side: i32, row: usize) -> Option<&str> {
        let patches = self.display_patches()?;
        let location = self.lines.get(row)?.location(side, patches)?;
        Some(&location.line_in(patches)?.text)
    }

    /// The kind of the line one side of a row holds — `""` for nothing
    /// there.
    fn kind_of(&self, side: i32, row: usize) -> &str {
        let Some(item) = self.lines.get(row) else {
            return "";
        };
        if side == RIGHT {
            &item.pair_kind
        } else {
            &item.kind
        }
    }

    /// Whether the plain `Copy` takes this side of this row: the lines of
    /// that column's file — ctx + add as one column or on the new side,
    /// ctx + del on the old side. Headings and git's `\ No newline` note
    /// are not the file.
    fn takes(&self, side: i32, row: usize) -> bool {
        let kind = self.kind_of(side, row);
        let own = if self.split && side != RIGHT {
            "del"
        } else {
            "add"
        };
        kind == "ctx" || kind == own
    }

    pub(super) fn byte_at(&self, side: i32, position: LayoutPosition) -> i32 {
        let byte = self
            .source_line(side, position.row)
            .map_or(0, |text| source_byte(text, position.utf16));
        i32::try_from(byte).unwrap_or(0)
    }

    /// The rows the selection covers, clamped to the rows that exist.
    fn span(&self) -> Option<RangeInclusive<usize>> {
        let (first, last) = self.selection?.held.ends().ordered().into_inner();
        let end = self.lines.len().checked_sub(1)?;
        (first.row <= end).then(|| first.row..=last.row.min(end))
    }

    pub(super) fn holds(&self, side: i32, position: SourcePosition) -> bool {
        self.selection
            .is_some_and(|of| of.side == side && of.held.ends().ordered().contains(&position))
    }

    /// The column the selection is of; the rows' own with none standing.
    fn selected_side(&self) -> i32 {
        self.selection.map_or(0, |of| of.side)
    }

    /// The end a drag carried (`focus` — a right-click's whole row ends at
    /// the line's end), in the places its row spells: where a text box's
    /// caret would stand, which the menu key opens under
    /// (デザイン規約 §メニュー のキーボード).
    pub(super) fn moving_end(&self) -> Ended {
        let Some(DiffSelection { side, held }) = self.selection else {
            return Ended::none();
        };
        let focus = held.ends().focus;
        let place = self
            .source_line(side, focus.row)
            .map_or(0, |text| spelled_place(text, focus.byte));
        Ended::some(TextEnd {
            side,
            row: i32::try_from(focus.row).unwrap_or(i32::MAX),
            place: i32::try_from(place).unwrap_or(i32::MAX),
        })
    }

    pub(super) fn start_select(&mut self, side: i32, position: SourcePosition) -> bool {
        self.select(Some(DiffSelection {
            side,
            held: Selection::pressed(position),
        }))
    }

    /// A double-click: the word the character under the pointer stands in
    /// (`platitude_core::word`) becomes the selection, and the drag behind
    /// it grows word by word (`Selection::dragged_to`). `position`
    /// names the character, not a boundary (`source_char`). Past the
    /// line's end there is no character, and nothing is taken: the blank
    /// there takes nothing, as a drag out there takes nothing. The empty
    /// selection the second press laid stays (`start_select`) and holds no
    /// word, so a drag behind it goes place by place, as from a plain press.
    /// A word taken is of column `side`, as a press is.
    pub(super) fn take_word(&mut self, side: i32, position: LayoutPosition) -> bool {
        let run = self
            .source_line(side, position.row)
            .and_then(|text| word::run_at(text, source_char(text, position.utf16)?));
        let Some(run) = run else {
            let wordless = self.selection.map(|of| DiffSelection {
                held: of.held.wordless(),
                ..of
            });
            return self.select(wordless);
        };
        self.select(Some(DiffSelection {
            side,
            held: Selection::word(position.row, run),
        }))
    }

    /// The far end follows the pointer; the pressed end and its column
    /// stay — `side` is read only where no selection stands to extend.
    pub(super) fn drag_select(&mut self, side: i32, position: SourcePosition) -> bool {
        let Some(of) = self.selection else {
            return self.start_select(side, position);
        };
        let held = of.held.dragged_to(position, || {
            word::run_across(self.source_line(of.side, position.row)?, position.byte)
        });
        self.select(Some(DiffSelection { held, ..of }))
    }

    pub(super) fn select_whole_row(&mut self, side: i32, row: usize) -> bool {
        let end = self.source_line(side, row).map_or(0, str::len);
        self.select(Some(DiffSelection {
            side,
            held: Selection::over(SelectionEnds {
                anchor: SourcePosition { row, byte: 0 },
                focus: SourcePosition { row, byte: end },
            }),
        }))
    }

    /// Nothing is selected any more (a plain click, or a press on nothing).
    pub(super) fn drop_selection(&mut self) -> bool {
        self.select(None)
    }

    /// The same while the rows themselves go: no wash is written back.
    pub(super) fn forget_selection(&mut self) {
        self.selection = None;
        self.sel_has_new = false;
        self.sel_removed = 0;
    }

    /// Puts `next` in the selection's place, or lets the selection go
    /// (`None`), and brings the rows and the counts along. Returns whether
    /// what is drawn moved — the column or an end; the slots fire `changed`
    /// only then, so a drag that stays on one character costs no signal,
    /// and neither does a word taken or let go under ends that stay.
    fn select(&mut self, next: Option<DiffSelection>) -> bool {
        let drawn = |of: Option<DiffSelection>| of.map(|of| (of.side, of.held.ends()));
        let before = self.span();
        let was = self.selection;
        self.selection = next;
        let after = self.span();
        if before == after && drawn(was) == drawn(next) {
            return false;
        }
        let side_of = |of: Option<DiffSelection>| of.map_or(0, |of| of.side);
        self.lay_wash(before, after, side_of(was) != side_of(next));
        self.settle_counts();
        true
    }

    /// Rewrites the wash where it can have changed and notifies exactly
    /// those rows. With both spans standing only the moving edges are
    /// revisited — a row inside both is whole in each — unless the column
    /// changed (`whole`), when every row of either span moves side.
    fn lay_wash(
        &mut self,
        before: Option<RangeInclusive<usize>>,
        after: Option<RangeInclusive<usize>>,
        whole: bool,
    ) {
        let mut ranges = match (before, after) {
            (None, None) => return,
            (None, Some(span)) | (Some(span), None) => vec![span],
            (Some(a), Some(b)) if whole => vec![a, b],
            (Some(a), Some(b)) => {
                let (a_first, a_last) = a.into_inner();
                let (b_first, b_last) = b.into_inner();
                vec![
                    a_first.min(b_first)..=a_first.max(b_first),
                    a_last.min(b_last)..=a_last.max(b_last),
                ]
            }
        };
        // Walked by first row: what one range wrote is skipped in the next.
        ranges.sort_unstable_by_key(|range| *range.start());
        let mut runs = Vec::new();
        // The ranges overlap where the edges met or crossed; each row is
        // written once.
        let mut done: Option<usize> = None;
        for (first, last) in ranges.into_iter().map(RangeInclusive::into_inner) {
            let first = done.map_or(first, |last_done| first.max(last_done + 1));
            for row in first..=last {
                if row >= self.lines.len() {
                    break;
                }
                if self.settle_row(row) {
                    push_run(&mut runs, row);
                }
                done = Some(row);
            }
        }
        self.notify_runs(runs);
    }

    /// Writes one row's two washes; says whether either changed.
    fn settle_row(&mut self, row: usize) -> bool {
        let own = self.spelled(0, row);
        let pair = self.spelled(RIGHT, row);
        let Some(item) = self.lines.get_mut(row) else {
            return false;
        };
        if *item.sel == *own && *item.pair_sel == *pair {
            return false;
        }
        item.sel = own;
        item.pair_sel = pair;
        true
    }

    /// One side's wash, the shape the row draws it in.
    fn spelled(&self, side: i32, row: usize) -> Optional<Washed> {
        match self.wash_of(side, row) {
            Wash::None => Optional::none(),
            Wash::Whole => Optional::some(Washed::whole()),
            Wash::Part(bytes) => Optional::new(
                self.source_line(side, row)
                    .map(|text| Washed::runs(spelled_ranges(text, &[bytes]))),
            ),
        }
    }

    /// What this side of this row gives the plain `Copy` — and wears.
    fn wash_of(&self, side: i32, row: usize) -> Wash {
        let Some(of) = self.selection else {
            return Wash::None;
        };
        if side != of.side || !self.takes(side, row) {
            return Wash::None;
        }
        let ends = of.held.ends();
        let Some(text) = self.source_line(side, row) else {
            return Wash::None;
        };
        let Some(bytes) = ends.bytes_on(row, text.len()) else {
            return Wash::None;
        };
        if bytes.is_empty() {
            // An end row the selection only touches the edge of gives the
            // copy an empty line, and has nothing to wash.
            return if ends.anchor.row == ends.focus.row {
                Wash::None
            } else {
                Wash::Part(bytes)
            };
        }
        if bytes == (0..text.len()) {
            Wash::Whole
        } else {
            Wash::Part(bytes)
        }
    }

    /// Whether `Copy removed lines` has anything to offer: not in a split
    /// diff's old column, where the plain `Copy` already takes them.
    fn removed_offered(&self) -> bool {
        !(self.split && self.selected_side() != RIGHT)
    }

    /// Recounts what the selection holds, so the menu can be assembled
    /// from properties alone.
    fn settle_counts(&mut self) {
        let mut takes = 0usize;
        let mut inked = false;
        let mut removed = 0usize;
        if let Some(rows) = self.span() {
            for row in rows {
                match self.wash_of(self.selected_side(), row) {
                    Wash::None => {}
                    Wash::Whole => {
                        takes += 1;
                        inked = true;
                    }
                    Wash::Part(bytes) => {
                        takes += 1;
                        inked |= !bytes.is_empty();
                    }
                }
                // Removed lines are always in column 0, even on a row
                // whose right side is washed.
                if self.removed_offered() && self.kind_of(0, row) == "del" {
                    removed += 1;
                }
            }
        }
        // One empty line would copy ""; two copy a newline, which can be
        // meant.
        self.sel_has_new = inked || takes > 1;
        self.sel_removed = i32::try_from(removed).unwrap_or(i32::MAX);
    }

    pub(super) fn copied_new(&self) -> String {
        let mut out = String::new();
        let mut first_line = true;
        if let Some(rows) = self.span() {
            for row in rows {
                let Some(text) = self.source_line(self.selected_side(), row) else {
                    continue;
                };
                let bytes = match self.wash_of(self.selected_side(), row) {
                    Wash::None => continue,
                    Wash::Whole => 0..text.len(),
                    Wash::Part(bytes) => bytes,
                };
                if !first_line {
                    out.push('\n');
                }
                first_line = false;
                out.push_str(text.get(bytes).unwrap_or_default());
            }
        }
        out
    }

    /// Which file's lines the selection is of and the first and last of
    /// them, for a reference or a link to those lines; `None` where it
    /// holds no line, and where its lines are of several commits' patches
    /// (`LineSpan::between`). The lines the plain `Copy` takes where it
    /// takes any — the new file's, or the old one's in a split diff's left
    /// column — else the removed lines it reaches over, which are the old
    /// file's. An end row the selection only touches the edge of holds no
    /// line of it.
    pub(super) fn line_span(&self) -> Option<LineSpan> {
        let rows = self.span()?;
        let old_column = self.split && self.selected_side() != RIGHT;
        let mut taken = None;
        let mut removed = None;
        for row in rows {
            let Some(item) = self.lines.get(row) else {
                continue;
            };
            if self.wash_of(self.selected_side(), row) != Wash::None && !self.edge_only(row) {
                let no = if old_column { item.old_no } else { item.new_no };
                take_in(&mut taken, item.patch, no);
            }
            if self.kind_of(0, row) == "del" {
                take_in(&mut removed, item.patch, item.old_no);
            }
        }
        match (taken, removed) {
            (Some(ends), _) => LineSpan::between(!old_column, ends),
            (None, Some(ends)) => LineSpan::between(false, ends),
            (None, None) => None,
        }
    }

    /// Whether the selection only touches the edge of this end row — ends
    /// at the head of its last row, or starts at the end of a first row
    /// with text: the copy takes the line break there, and none of the line.
    fn edge_only(&self, row: usize) -> bool {
        let Some(DiffSelection { side, held }) = self.selection else {
            return false;
        };
        let (first, last) = held.ends().ordered().into_inner();
        let len = self.source_line(side, row).map_or(0, str::len);
        (row == last.row && last.byte == 0) || (row == first.row && len > 0 && first.byte >= len)
    }

    /// The removed lines the selection reaches over, whole — they carry no
    /// wash to say which part was meant (デザイン規約 §diff の中身をコピーする).
    /// Nothing where the plain `Copy` already takes them
    /// (`removed_offered`).
    pub(super) fn copied_removed(&self) -> String {
        let mut out = String::new();
        let mut first_line = true;
        if !self.removed_offered() {
            return out;
        }
        if let Some(rows) = self.span() {
            for row in rows {
                if self.kind_of(0, row) != "del" {
                    continue;
                }
                let Some(text) = self.source_line(0, row) else {
                    continue;
                };
                if !first_line {
                    out.push('\n');
                }
                first_line = false;
                out.push_str(text);
            }
        }
        out
    }
}

/// A line of the file, by its number on one side of one patch of the read.
#[derive(Clone, Copy)]
struct PatchLine {
    /// Which patch numbers it (`DiffLineItem::patch`).
    patch: i32,
    no: i32,
}

impl LineSpan {
    /// From the `first` line to the `last`, of the new file (`newer`) or the
    /// old one — `None` across two patches: each of several chosen commits'
    /// patches numbers the file as that commit has it, so two of them name no
    /// range of either.
    fn between(newer: bool, (first, last): (PatchLine, PatchLine)) -> Option<Self> {
        (first.patch == last.patch).then_some(Self {
            newer,
            first: first.no,
            last: last.no,
        })
    }
}

/// Moves the last of `ends` on to line `no` of `patch` — a row's number for
/// one side, read down the rows and so in the file's order within a patch,
/// numbered from 1; `-1` where that side has no line, which takes in
/// nothing.
fn take_in(ends: &mut Option<(PatchLine, PatchLine)>, patch: i32, no: i32) {
    if no <= 0 {
        return;
    }
    let line = PatchLine { patch, no };
    let first = ends.map_or(line, |(first, _)| first);
    *ends = Some((first, line));
}
