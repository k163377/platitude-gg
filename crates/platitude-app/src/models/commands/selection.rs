//! The reader's own selection of the log's text: where it runs, what each
//! row draws of it, and what it hands the clipboard — through a drag (a
//! double-click takes a word) and Ctrl+C alone, as in a terminal
//! (`CommandsPane.qml`).
//!
//! A row is one line: its columns joined by tabs
//! (`12:03:17\tgit switch -- 3.2\t29 ms`), so a paste keeps the columns.
//! Tabs part the columns, spaces part the words (after `git`, between
//! `exit 128` and the time), so a paste into something that reads tabs
//! comes out as the three columns the reader read. The clock is made by
//! the model, so the clock on screen and the one copied cannot differ.
//! The panel draws each column at a place of its own, so a byte is found
//! per column: the pane lays the column ([`CommandsModel::column`]) on the
//! row's ruler (`LineRuler`) and brings back a place, and
//! `encode::markup::plain_byte` / `plain_ranges` turn places into bytes and
//! back. Nothing here measures a font, and no pixel is ever handed in.
//! The hit test and the wash ask the column's own layout, so they cannot
//! disagree; the wash is one rectangle per column run, so a
//! bidirectional column collapses into one (a known limit of the form).
//! Pinned by `tests/qml/tst_commandshit.qml`, whose expectations come by
//! another path (`TextInput` and the drawn `Label` agreeing with the
//! ruler); offscreen it judges only that agreement — real advances need
//! `qmltestrunner` without `-platform offscreen`.
//!
//! - One tab stands for the whole gap between two columns, so a wash that
//!   covers it covers the gap.
//! - git's own words come only with a line taken whole: the block under a
//!   failure cannot be pointed into (デザイン規約 §diff の中身をコピーする).

use std::ops::RangeInclusive;

use platitude_core::word;

use super::*;

/// `HH:mm:ss` — the clock column's only shape, so the first tab is at
/// this byte on every row.
const CLOCK_LEN: usize = 8;

/// The columns a press can land in: the three a row draws, the two gaps
/// between them — one tab each, so their only places are its two ends —
/// and below the line, where the words under a failure are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Column {
    Clock,
    GapCmd,
    Cmd,
    GapOut,
    Out,
    Below,
}

impl Column {
    /// The column as the pane numbers it (`CommandsTextSelect.atClock` …);
    /// any other number is below the line (the pane's `atBelow`).
    pub(super) fn of(id: i32) -> Self {
        match id {
            0 => Self::Clock,
            1 => Self::GapCmd,
            2 => Self::Cmd,
            3 => Self::GapOut,
            4 => Self::Out,
            _ => Self::Below,
        }
    }
}

/// One row's line, as the three columns it is drawn as.
pub(super) struct Line {
    pub(super) clock: String,
    pub(super) cmd: String,
    pub(super) out: String,
}

impl Line {
    fn of(item: &CommandItem) -> Self {
        Self {
            clock: item.clock.clone(),
            cmd: format!("git {}", item.args),
            // Result and duration are one column, space-joined
            // (`exit 128 12 ms`); either can be missing.
            out: match (item.result.as_str(), item.duration.as_str()) {
                ("", duration) => duration.to_string(),
                (result, "") => result.to_string(),
                (result, duration) => format!("{result} {duration}"),
            },
        }
    }

    fn at_cmd(&self) -> usize {
        self.clock.len() + 1
    }
    fn cmd_end(&self) -> usize {
        self.at_cmd() + self.cmd.len()
    }
    fn at_out(&self) -> usize {
        self.cmd_end() + 1
    }
    pub(super) fn len(&self) -> usize {
        if self.out.is_empty() {
            self.cmd_end()
        } else {
            self.at_out() + self.out.len()
        }
    }

    /// The whole of it, which is what a copy takes and what the byte
    /// offsets above index into.
    pub(super) fn text(&self) -> String {
        let mut out = String::with_capacity(self.len());
        out.push_str(&self.clock);
        out.push('\t');
        out.push_str(&self.cmd);
        if !self.out.is_empty() {
            out.push('\t');
            out.push_str(&self.out);
        }
        out
    }

    fn columns(&self) -> [(usize, &str); 3] {
        [
            (0, self.clock.as_str()),
            (self.at_cmd(), self.cmd.as_str()),
            (self.at_out(), self.out.as_str()),
        ]
    }
}

/// The clock a row is stamped with, in the reader's own time of day. The
/// offset comes from the display side (`Date.getTimezoneOffset()`):
/// `std::time` knows only UTC, and a zone crate is a dependency this does
/// not need.
pub(super) fn clock_of(at_ms: i64, zone_minutes: i32) -> String {
    let local = at_ms - i64::from(zone_minutes) * 60_000;
    let day = local.div_euclid(1000).rem_euclid(86_400);
    format!("{:02}:{:02}:{:02}", day / 3600, (day % 3600) / 60, day % 60)
}

impl CommandsModel {
    pub(super) fn line_at(&self, row: usize) -> Option<Line> {
        self.rows.get(row).map(Line::of)
    }

    /// The text of one of the three columns a row draws, for the pane's
    /// ruler (`CommandsTextSelect` / `CommandRowDelegate`). A gap has
    /// nothing to lay out, so it answers empty.
    pub(super) fn column(&self, row: i32, column: Column) -> String {
        let Some(line) = usize::try_from(row).ok().and_then(|row| self.line_at(row)) else {
            return String::new();
        };
        match column {
            Column::Clock => line.clock,
            Column::Cmd => line.cmd,
            Column::Out => line.out,
            Column::GapCmd | Column::GapOut | Column::Below => String::new(),
        }
    }

    /// Which byte of a row's line a press landed on, given the column and
    /// the place in that column's string. A gap's two places are the two
    /// sides of its tab.
    pub(super) fn hit(&self, column: Column, position: LayoutPosition) -> i32 {
        let Some(line) = self.line_at(position.row) else {
            return 0;
        };
        let place = position.utf16;
        let byte = match column {
            Column::Clock => plain_byte(&line.clock, place),
            Column::GapCmd if place == 0 => CLOCK_LEN,
            Column::GapCmd => line.at_cmd(),
            Column::Cmd => line.at_cmd() + plain_byte(&line.cmd, place),
            Column::GapOut if place == 0 => line.cmd_end(),
            Column::GapOut => line.at_out(),
            Column::Out => line.at_out() + plain_byte(&line.out, place),
            // The words under a failure are taken whole or not at all, so a
            // press there is the line's end.
            Column::Below => line.len(),
        };
        i32::try_from(byte).unwrap_or(0)
    }

    // ---- where the selection runs ------------------------------------

    /// The rows the selection touches, so that only they are re-spelled.
    fn span(&self) -> Option<RangeInclusive<usize>> {
        let (first, last) = self.selection?.ends().ordered().into_inner();
        Some(first.row..=last.row)
    }

    pub(super) fn start_select(&mut self, position: SourcePosition) -> bool {
        let was = self.span();
        self.selection = Some(Selection::pressed(position));
        self.respell(was)
    }

    /// A double-click: the word the character under the pointer stands in
    /// (`platitude_core::word`, read across the whole line, so a word ends
    /// at a column's tab) becomes the selection, and the drag behind it
    /// grows word by word (`Selection::dragged_to`). `position`
    /// names a character of column `column`. Nothing is taken on a gap —
    /// the wash runs from one column's characters to another's, so a tab
    /// alone would be taken with no ground on it — below the line, where
    /// git's words come only with the line, or past the column's end. There
    /// the empty selection the second press laid stays (`start_select`), so
    /// a drag behind it goes place by place, as from a plain press.
    pub(super) fn take_word(&mut self, column: Column, position: LayoutPosition) -> bool {
        let run = self.line_at(position.row).and_then(|line| {
            let (base, text) = match column {
                Column::Clock => (0, &line.clock),
                Column::Cmd => (line.at_cmd(), &line.cmd),
                Column::Out => (line.at_out(), &line.out),
                Column::GapCmd | Column::GapOut | Column::Below => return None,
            };
            word::run_at(&line.text(), base + plain_char(text, position.utf16)?)
        });
        let Some(run) = run else {
            self.selection = self.selection.map(Selection::wordless);
            return false;
        };
        let was = self.span();
        self.selection = Some(Selection::word(position.row, run));
        self.respell(was)
    }

    pub(super) fn drag_select(&mut self, position: SourcePosition) -> bool {
        let Some(held) = self.selection else {
            return false;
        };
        let next = held.dragged_to(position, || {
            word::run_across(&self.line_at(position.row)?.text(), position.byte)
        });
        if next.ends() == held.ends() {
            return false;
        }
        let was = self.span();
        self.selection = Some(next);
        self.respell(was)
    }

    pub(super) fn drop_selection(&mut self) -> bool {
        if self.selection.is_none() {
            return false;
        }
        let was = self.span();
        self.forget_selection();
        self.respell(was)
    }

    pub(super) fn forget_selection(&mut self) {
        self.selection = None;
    }

    /// Moves the ends (row numbers) up past the `gone` oldest rows that fell
    /// off; a selection with an end over the edge is dropped, and its
    /// double-clicked word with it, even where the word's own row stays (a
    /// drag behind it carried the far end up over the edge).
    pub(super) fn shift_selection(&mut self, gone: usize) {
        self.selection = self.selection.and_then(|held| held.shifted_up(gone));
    }

    // ---- what each row draws of it -----------------------------------

    /// Re-spells the rows the selection covers now or covered before, and
    /// answers whether any changed.
    fn respell(&mut self, was: Option<RangeInclusive<usize>>) -> bool {
        let now = self.span();
        let (first, last) = match (was, now) {
            (None, None) => return false,
            (Some(span), None) | (None, Some(span)) => span.into_inner(),
            (Some(a), Some(b)) => (*a.start().min(b.start()), *a.end().max(b.end())),
        };
        let mut runs = Vec::new();
        for row in first..=last.min(self.rows.len().saturating_sub(1)) {
            if self.respell_row(row) {
                push_run(&mut runs, row);
            }
        }
        let touched = !runs.is_empty();
        self.notify_runs(runs);
        touched
    }

    /// Writes one row's share of the selection into its `sel` role, and
    /// answers whether that changed anything — the caller tells the view.
    pub(super) fn respell_row(&mut self, row: usize) -> bool {
        let spelled = self.spell(row);
        let Some(item) = self.rows.get_mut(row) else {
            return false;
        };
        if *item.sel == *spelled {
            return false;
        }
        item.sel = spelled;
        true
    }

    /// One row's share, as the delegate reads it (`CommandWash`).
    fn spell(&self, row: usize) -> Optional<CommandWash> {
        let Some(ends) = self.selection.map(Selection::ends) else {
            return Optional::none();
        };
        // A re-spell walks rows the selection has left: they are answered
        // before their line is built (`line_at` allocates).
        let (first, last) = ends.ordered().into_inner();
        if row < first.row || row > last.row {
            return Optional::none();
        }
        let Some(line) = self.line_at(row) else {
            return Optional::none();
        };
        let Some(bytes) = ends
            .bytes_on(row, line.len())
            .filter(|bytes| !bytes.is_empty())
        else {
            return Optional::none();
        };
        let mut columns: Vec<Runs> = Vec::with_capacity(3);
        for (base, text) in line.columns() {
            let start = bytes.start.max(base);
            let end = bytes.end.min(base + text.len());
            columns.push(if start < end {
                let in_column = start - base..end - base;
                plain_ranges(text, &[in_column])
            } else {
                Runs::default()
            });
        }
        let mut columns = columns.into_iter();
        Optional::some(CommandWash {
            clock: columns.next().unwrap_or_default(),
            command: columns.next().unwrap_or_default(),
            outcome: columns.next().unwrap_or_default(),
            whole: bytes == (0..line.len()),
        })
    }

    // ---- what it hands the clipboard ---------------------------------

    /// The selected text, cut at its two ends. A failed line taken whole
    /// brings git's words under it, each indented by a tab so it pastes
    /// under the command column; no part of them comes alone, since the
    /// block wraps on screen and nothing there can point into it. Only
    /// what the rows draw is copied: no `exit 0`, no stderr of a command
    /// that went through, and a row still running has no third column.
    pub(super) fn copied(&self) -> String {
        let Some(ends) = self.selection.map(Selection::ends) else {
            return String::new();
        };
        let (first, last) = ends.ordered().into_inner();
        let mut out = String::new();
        for row in first.row..=last.row {
            let (Some(line), Some(item)) = (self.line_at(row), self.rows.get(row)) else {
                continue;
            };
            let text = line.text();
            let Some(bytes) = ends.bytes_on(row, text.len()) else {
                continue;
            };
            if bytes.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(text.get(bytes.clone()).unwrap_or_default());
            if bytes != (0..text.len()) || item.status != "failed" {
                continue;
            }
            for said in item.output.lines() {
                out.push('\n');
                out.push('\t');
                out.push_str(said);
            }
        }
        out
    }
}
