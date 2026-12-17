use std::ops::RangeInclusive;
use std::sync::Arc;
use std::time::Instant;

use platitude_core::details::DiffTarget;
use platitude_core::eol;
use platitude_core::parse::diff::{DiffLineLocation, FilePatch};
use platitude_core::preview::{FilePreview, ImageFormat, Picture, PreviewSide};
use qtbridge::qtbridge_type_lib::QVariantMap;
use qtbridge::{QListModel, QListModelBase, QModelItem, QObjectHolder, qobject};

use crate::encode::{
    Candidates, DiffRow, Ended, Fields, LineMarks, Marks, One, Optional, Record, Runs, SplitRow,
    TextEnd, diff_key, field, flatten_opened, human_size, is_combined, is_new_file,
    is_unmerged_only, mode_change, pair_rows, source_byte, source_char, spelled_place,
    spelled_ranges, whole_only_why, widest_lines,
};
use crate::hub::{DiffMsg, Feed};

use super::text_position::{LayoutPosition, Selection, SelectionEnds, SourcePosition};
use super::{
    edit_between, impl_edit_notified, impl_extend_notified, impl_notify_runs, push_run,
    qml_register,
};

mod ahead;
mod drain;
mod find;
mod opened;
mod qobject;
mod rows;
mod selection;
#[cfg(test)]
mod tests;

use ahead::takes_all;
use rows::{bucket_target, wanted};

/// One row of the pane. As one column, a row is one line of the diff and
/// the `pair_*` roles are empty; side by side (`split`), the old side's
/// line is in the plain roles and the new side's in `pair_*`, either
/// possibly nothing (`encode::pair_rows`). `new_no` is the right side's
/// number in both readings.
///
/// Fifteen roles, all taken (`QModelItem` holds no more) — a new fact
/// about a line goes into `marks`, not a role.
#[derive(QModelItem, Default, Clone)]
pub struct DiffLineItem {
    /// `hunk` / `ctx` / `add` / `del` / `meta` / `commit` / `mode` — and `""`
    /// on a split row whose old side has nothing.
    kind: String,
    old_no: i32,
    new_no: i32,
    /// The line as `Text.StyledText` markup, coloured or not
    /// (`encode::DiffRow`) — one format for every row, so a row is measured
    /// in the format it is drawn in.
    text: String,
    /// The runs of what changed inside this row (`encode::DiffRow`).
    emph: Runs,
    /// The small facts about the line — a fence, a missing final newline,
    /// the side of a conflict — and on a split row the right side's as
    /// well (`encode::Marks`).
    marks: One<Marks>,
    /// Where this row sits in the diff, so staging it needs no lookup: the
    /// hunk counted through every patch, as a press addresses it
    /// (`encode::DiffRow::hunk`), and the line in it.
    hunk: i32,
    line: i32,
    /// Which of the read's patches the row is of (-1 for none). The copy
    /// and the find bar reach the row's line through all three, read as
    /// one place (`location`).
    patch: i32,
    /// What the reader's selection covers on this row ([`Washed`]). None
    /// on every row the plain `Copy` does not take — what is washed is
    /// what is copied (デザイン規約 §diff の中身をコピーする).
    sel: Optional<Washed>,
    /// The `pair_*` roles: the new side of a split row
    /// (`encode::pair_rows`). `pair_kind` is `ctx` / `add`, or `""` where the
    /// right has nothing (a removed line nothing replaced, a row that is
    /// not a line). Empty throughout as one column.
    pair_kind: String,
    pair_text: String,
    pair_emph: Runs,
    /// The right side's line of the hunk, -1 for none — a paired row is
    /// two lines of the hunk, and the right mark stages this one.
    pair_line: i32,
    /// The right side's wash. A selection is of one column, so at most one
    /// of `sel` / `pair_sel` is set.
    pair_sel: Optional<Washed>,
}

/// The column of a row that is the new side of a split row; every other
/// number is the row's own line (`selection`'s columns). Read by the row's
/// place, the selection and the find bar's marks.
const RIGHT: i32 = 1;

impl DiffLineItem {
    /// The line this row draws in column `side` (`selection`'s columns),
    /// as its place in the parsed diff — none for a row that is no line of
    /// the file (a hunk's header, a commit's band, the binary note) and for
    /// a side with nothing on it. The one reading of the signed roles QML
    /// is handed, -1 for none.
    ///
    /// A place in the patches is neither this row's number on screen nor
    /// the find bar's id for the line (`find::LineIds`): each is a count of
    /// its own, and none stands in for another. Its hunk counts within the
    /// patch, so the row's — counted through `patches`, the ones the rows
    /// were laid out of (`DiffModel::laid_patches`) — counts again from the
    /// patch's first.
    fn location(&self, side: i32, patches: &[FilePatch]) -> Option<DiffLineLocation> {
        let line = if side == RIGHT {
            self.pair_line
        } else {
            self.line
        };
        let patch = usize::try_from(self.patch).ok()?;
        let above: usize = patches.get(..patch)?.iter().map(|p| p.hunks.len()).sum();
        Some(DiffLineLocation {
            patch,
            hunk: usize::try_from(self.hunk).ok()?.checked_sub(above)?,
            line: usize::try_from(line).ok()?,
        })
    }
}

impl platitude_core::mem::Footprint for DiffLineItem {
    fn heap_bytes(&self) -> usize {
        self.kind.heap_bytes()
            + self.text.heap_bytes()
            + self.emph.heap_bytes()
            + self.marks.heap_bytes()
            + self.sel.heap_bytes()
            + self.pair_kind.heap_bytes()
            + self.pair_text.heap_bytes()
            + self.pair_emph.heap_bytes()
            + self.pair_sel.heap_bytes()
    }
}

/// What the reader's selection covers on one side of a row: the line
/// end to end (`whole`, and `runs` says nothing), or the runs of places
/// a drag cut through (the shape `emph` has, laid by the same ruler).
/// `whole` exists so a select-all over thousands of rows counts no row's
/// places.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Washed {
    pub whole: bool,
    pub runs: Runs,
}

impl Washed {
    pub fn whole() -> Self {
        Self {
            whole: true,
            runs: Runs::default(),
        }
    }

    pub fn runs(runs: Runs) -> Self {
        Self { whole: false, runs }
    }
}

impl Record for Washed {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("whole", &self.whole)
            .put("runs", &self.runs)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            whole: field(map, "whole")?,
            runs: field(map, "runs")?,
        })
    }
}

/// The lines a link to the selection points at (`DiffModel.selectionLines`):
/// the first and last line numbers of the new file (`newer`) or of the old
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LineSpan {
    pub newer: bool,
    pub first: i32,
    pub last: i32,
}

impl LineSpan {
    /// `lines` of the new file (`newer`) or the old one, spelled as the
    /// record's two ends.
    fn new(newer: bool, lines: RangeInclusive<u32>) -> Self {
        let (first, last) = lines.into_inner();
        // The numbers were read off a row's `i32`.
        let no = |no: u32| i32::try_from(no).unwrap_or(i32::MAX);
        Self {
            newer,
            first: no(first),
            last: no(last),
        }
    }
}

impl Record for LineSpan {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("newer", &self.newer)
            .put("first", &self.first)
            .put("last", &self.last)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            newer: field(map, "newer")?,
            first: field(map, "first")?,
            last: field(map, "last")?,
        })
    }
}

impl platitude_core::mem::Footprint for Washed {
    fn heap_bytes(&self) -> usize {
        self.runs.heap_bytes()
    }
}

#[derive(Default)]
pub struct DiffModel {
    lines: Vec<DiffLineItem>,
    /// The largest line number the rows carry on either side; the gutter
    /// is sized to it.
    widest_no: i32,
    /// Lines the pane measures for a first answer to how far sideways the
    /// code may go (`encode::widest_lines`) — lines, not a width: no column
    /// arithmetic survives the font fallback (`DiffReach`).
    /// Empty = nowhere to go.
    widest_lines: Candidates,
    /// Which layout of the rows is on screen: bumped by every
    /// `lay_out_rows`, not by an in-place change (colours, marks) — same
    /// lines, same widths. `DiffReach` drops widths filed against an older
    /// one.
    rows_gen: i32,
    /// How many commits this reading stacked, a band each (デザイン規約
    /// §複数のコミットを選ぶ); 0 for a diff of one thing.
    commit_bands: i32,
    /// Whether the rows are laid out side by side (`encode::pair_rows`).
    split: bool,
    title: String,
    /// How many lines the rows on screen add and remove, `+x` and `-y`,
    /// whole and cut to thousands (`encode::Tally::words`): what the band
    /// says after the path (`DiffPaneHeader`). Counted off what the rows lay
    /// out — the parts drawn ahead over the read while they stand — and laid
    /// with them, so it never counts what the pane does not show.
    tally_plus: String,
    tally_minus: String,
    tally_plus_cut: String,
    tally_minus_cut: String,
    is_binary: bool,
    /// The file has no old side (`encode::is_new_file`).
    is_new_file: bool,
    /// `"gitlink"`, `"lfs"` or `"type"` where `git apply` cannot take a part
    /// of the file, `""` where it can (`encode::whole_only_why`).
    whole_why: String,
    /// The mode the file changes from and to (`encode::mode_change`); both
    /// empty where it keeps its mode.
    mode_from: String,
    mode_to: String,
    /// git's combined diff of a conflicted path — none of it can be
    /// staged in pieces.
    is_combined: bool,
    /// git named the path unmerged and printed nothing else (one side is
    /// gone): no rows, and that is the answer.
    unmerged: bool,
    /// The path is a repository of its own in the working tree: never any
    /// rows; the pane says what a stage of it would record
    /// (`platitude_core::details::embedded`).
    embedded: bool,
    /// The commit that stage would point at, 8 characters. Empty where the
    /// repository has no commit yet (the case `git add` refuses).
    embedded_sha8: String,
    loading: bool,
    /// The rows on screen are the other side's read, relabelled as this
    /// side's at a press that moved the file here (`relabel_to`): the marks
    /// wait until this side's own read lands, as their places are in the
    /// other side's diff.
    relabelled: bool,
    /// The last read of this file failed (`DiffMsg::Unread`): the pane says
    /// so instead of `No changes to show`. Down again at the next ask.
    unread: bool,
    /// The run of git that failure ended in, as the command log spells it:
    /// the row the pane's line sends the reader to (`CommandsModel.sendTo`).
    /// Stays as it was once `unread` is down.
    unread_command: String,
    /// Whether the settled colours have been laid over the rows on screen.
    /// Every read with rows gets them, plain where nothing is known of the
    /// language or the colouring failed. Nothing is drawn from it — it is
    /// what a headless run waits on (`DiffPane.diffSettled`).
    coloured: bool,
    /// The find bar's typed lines and how they are read, what they hit in
    /// the rows, the hit the bar stands on (1-based, 0 for none) and its
    /// row, how many there are, whether a query stands at all, and why one
    /// could not be read (`find`).
    find_text: String,
    find_options: platitude_core::textfind::Options,
    find_hits: Vec<platitude_core::textfind::Hit>,
    find_at: i32,
    find_row: i32,
    find_count: i32,
    find_searching: bool,
    find_error: String,
    /// "" (text diff only) / "image" / "binary".
    preview_kind: String,
    /// URLs for the image sides ("" = no renderable image there): the
    /// working-tree file's `file:` URL stamped with the read, or the
    /// `image://` a blob is held under (`preview_images`) —
    /// `rows::apply_preview`.
    preview_old_url: String,
    preview_new_url: String,
    /// The ids the shown preview's blobs are held under, let go when the
    /// next read is shown or the pane closes.
    preview_held: Vec<String>,
    /// Whether the previewed image is a vector one
    /// (`ImageFormat::is_vector`); the cell picks its upscale smoothing by it.
    preview_vector: bool,
    /// Human-readable sizes ("" = the side does not exist).
    preview_old_size: String,
    preview_new_size: String,
    /// Fingerprint of the shown diff's source bytes, as hex (QML numbers
    /// cannot hold a u64). Empty while loading — a selection made against
    /// no diff has nothing valid to address.
    fingerprint: String,
    /// The line-ending notice taken apart for `Words.lineEndings`: which of
    /// the four (`""` = nothing to say), the two endings in the sentence's
    /// order, how many lines, and how far the sample reached.
    ending_kind: String,
    ending_from: String,
    ending_to: String,
    ending_lines: i32,
    ending_scope: String,
    ending_ext: String,
    current_key: String,
    /// Which worktree the open diff was read from, empty for this
    /// window's own tree — whose file it is, which the key does not say
    /// (`begin_request_in`). It aims a re-read, and the pane refuses every
    /// write while it is set.
    current_at: String,
    /// The patches on screen, kept so the colours (`DiffMsg::Coloured`) and
    /// a re-lay rebuild the rows without a read — rebuilding every row is
    /// orders cheaper than colouring (ci/baseline/code-costs-windows-x64.md
    /// §着色).
    shown: Option<Arc<Vec<FilePatch>>>,
    /// What changed inside each shown row (`intraline`), kept beside
    /// `shown` for the same rebuilds.
    shown_marks: Arc<platitude_core::intraline::IntraMarks>,
    /// The colours laid over the rows on screen, kept for a re-lay
    /// (`relay_rows`); plain until they arrive.
    shown_colors: platitude_core::highlight::DiffColors,
    /// Whether a picture stands in for the diff on screen — the other half
    /// of what `flatten_opened` is told.
    shown_has_preview: bool,
    /// The fingerprint `shown` was read with, kept past the next ask (which
    /// empties `fingerprint`): the parts pressed on it are looked up by it.
    shown_print: Option<u64>,
    /// The parts pressed on `shown` the rows on screen were laid out with
    /// (`ahead`, `ops::StageAhead::diff_parts`) — the hunk staged, unstaged or
    /// discarded taken out at the press, ahead of git.
    shown_parts: Vec<crate::ops::DiffPart>,
    /// `shown` laid out with `shown_parts` in it — what the rows are, and
    /// what a row's place is a place in (`laid_patches`); `None` with no
    /// part standing.
    laid: Option<Arc<platitude_core::parts::After>>,
    /// The side the open file's gaps open onto (`DiffMsg::Source`), held
    /// while it says what the read on screen says (`opened`).
    source: Option<Arc<platitude_core::reveal::Source>>,
    /// The diff `source` came with: what its opened lines' colours are asked
    /// under.
    source_target: Option<DiffTarget>,
    /// The lines opened in the gaps, as lines of `source` — kept over a
    /// re-read of the same file, let go with it.
    revealed: platitude_core::reveal::Revealed,
    /// The colours read for opened lines by their numbers in `source`, and
    /// the lines asked for — an answer that says nothing is an answer.
    opened_colours: std::collections::HashMap<u32, platitude_core::highlight::LineColors>,
    opened_asked: std::collections::HashSet<u32>,
    /// A read something can be opened in is on screen and its side has not
    /// come (`DiffMsg::Source` answers every such read), and how many asks
    /// for opened lines' colours are out — what `gapsSettled` waits on.
    source_pending: bool,
    opened_pending: i32,
    /// The opened lines as the rows on screen lay them, and the patches a
    /// row's place is a place in with them (`display_patches`); `None` where
    /// nothing can be opened.
    opened: Option<Arc<opened::Layout>>,
    /// How many reads of this window's tree the pane has asked for — each
    /// numbered, so the answer to one is told from an earlier one landing
    /// late (`ops::StageAhead::diff_asked`).
    asks: u64,
    /// The ask `shown` answers; 0 for a read nobody numbered (a tick's
    /// re-read, another worktree's file).
    shown_asked: u64,
    /// Answers to asks below this are not drawn: a wait stands over them
    /// (`wait_for`), and a read asked before it shows the side as it was.
    /// 0 once a read is drawn again.
    drawn_from: u64,
    /// The selection, none while nothing is selected
    /// (`selection::DiffSelection`).
    selection: Option<selection::DiffSelection>,
    /// What the selection holds — the menu's class: a row stands for each
    /// side it takes something from (デザイン規約 §メニュー「右クリックの
    /// メニューの行は、対象の分類で決まる」); settled with the selection,
    /// read once as the menu opens.
    sel_has_new: bool,
    sel_removed: i32,
    /// When the file on screen was asked for, for the read / apply marks
    /// (ci/baseline/perf-windows-x64.md §操作 1 点の内訳).
    requested_at: Option<Instant>,
    feed: Option<Arc<Feed<crate::hub::DiffMsg>>>,
    tab_id: i32,
}

impl QListModel for DiffModel {
    type Item = DiffLineItem;

    fn len(&self) -> usize {
        self.lines.len()
    }
    fn get(&self, index: usize) -> Option<&DiffLineItem> {
        self.lines.get(index)
    }
    fn reset_unnotified(&mut self) {
        self.lines.clear();
    }
}

impl_extend_notified!(DiffModel, lines, DiffLineItem);
impl_edit_notified!(DiffModel, lines, DiffLineItem);
impl_notify_runs!(DiffModel);
