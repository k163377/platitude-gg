//! Parsed patches flattened into the rows the diff pane draws.

use platitude_core::Oid;
use platitude_core::highlight::DiffColors;
use platitude_core::intraline::IntraMarks;
use platitude_core::parse::diff::{DiffHunk, DiffLineKind, DiffLineLocation, FilePatch};
use platitude_core::reveal::{self, Gap, Way};

use qtbridge::qtbridge_type_lib::QVariantMap;

use super::markup::{Runs, spelled_ranges, styled};
use super::wire::{Fields, Record, field, optional_record};

/// One flattened row of the diff pane.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiffRow {
    /// `hunk` / `ctx` / `add` / `del` / `meta` / `commit` / `mode` (a
    /// commit's mode change, under its band) / `gap` (a footer under a
    /// hunk's lines or an empty heading over lines opened up, `gap_rows`) —
    /// and `""` for the empty side of a split row.
    pub kind: &'static str,
    /// -1 when the side has no line number.
    pub old_no: i32,
    pub new_no: i32,
    /// What the row draws: the line as `markup::styled` marks it up,
    /// coloured or not — but a `mode` row carries the two modes, a colon
    /// apart, for the pane to word. Only the markup is kept: a copy reads
    /// the source (`models::diff::selection`), and holding both doubles
    /// what a long diff costs.
    pub text: String,
    /// What changed inside this row (`platitude_core::intraline`), as runs
    /// of places in the line as spelled ([`spelled_ranges`]); the pane
    /// lays the stronger wash there (`DiffLineCell`).
    pub emph: Runs,
    /// One of git's conflict fences (`<<<<<<<` / `|||||||` / `=======` /
    /// `>>>>>>>`); the pane drops its voice for these
    /// (`DiffLineCell.fence`).
    pub fence: bool,
    /// The line ends its side without a newline — git's
    /// `\ No newline at end of file`, folded onto this row (the pane draws
    /// it as a mark at the line's end, `DiffLineCell`). git prints one note
    /// per side, so the row it lands on says which side; in a combined
    /// diff git prints none.
    pub no_newline: bool,
    /// The hunk, counted through every patch of the read, and the line
    /// within it (-1 on the hunk header) — the indices
    /// [`platitude_core::patch::HunkSelect`] addresses. The pane takes the
    /// hunk for the hunk's name (the pointer's hunk, a press's), so no two
    /// hunks of a diff share one: git prints a file's change of type (file
    /// ↔ symlink) as two patches with a hunk each.
    pub hunk: i32,
    pub line: i32,
    /// Which of the read's patches the row is of (-1 where it names
    /// nothing). A `platitude_core::parse::diff::DiffLineLocation` counts
    /// the hunk within the patch (`DiffLineItem::location`).
    pub patch: i32,
    /// One marker column per side of a combined diff (`" +"`, `"++"`,
    /// `"- "`), empty on every ordinary row. Which side a line came from
    /// is here only: git paints both sides the same green.
    pub markers: String,
    /// On a row at a gap — a hunk's heading, the footer under a hunk's
    /// lines, an empty heading over lines opened up (`gap_rows`) — the way a
    /// press on its opener opens the lines hidden there (`down` or `up`, one
    /// a row), and the hunk the gap stands over (-1 after the last). Empty
    /// where the row opens nothing, and `over` is then read by nothing.
    pub opens: &'static str,
    pub over: i32,
    /// Whether a hairline closes this band along its bottom edge: a footer
    /// with a heading under it (a hunk's, an empty one) — two bands on one
    /// ground read as one (`rule_last`, user decision — ask before
    /// changing).
    pub ruled: bool,
    /// On a hunk's heading, `+x` and `-y`: how many lines the hunk adds and
    /// removes (`Tally::words`), all the heading says (`LineTally`); empty
    /// on every other row.
    pub plus: String,
    pub minus: String,
}

/// One line's marks as the row reads them. `side` is `ours` / `theirs` /
/// `""` by the parser's own rule (`side_of_markers`), so the rows and the
/// tally cannot read the marker columns two ways.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LineMarks {
    pub fence: bool,
    pub no_newline: bool,
    pub side: String,
    /// The find bar's hits on this line, and among them the one the bar
    /// stands on, laid the way the row draws them (`DiffFindBar`).
    /// Written after the rows by `DiffModel::lay_found`; empty at birth.
    /// Here, not roles of their own: `DiffLineItem` has all 15 of its roles.
    pub found: crate::encode::markup::Runs,
    pub found_now: crate::encode::markup::Runs,
    /// The row's gap opener (`DiffRow::opens` / `over`), the hairline
    /// under its band (`DiffRow::ruled`), and a heading's counts
    /// (`DiffRow::plus` / `minus`).
    pub opens: String,
    pub over: i32,
    pub ruled: bool,
    pub plus: String,
    pub minus: String,
}

impl LineMarks {
    pub fn of(row: &DiffRow) -> Self {
        Self {
            fence: row.fence,
            no_newline: row.no_newline,
            side: platitude_core::parse::diff::side_of_markers(&row.markers).to_string(),
            found: Default::default(),
            found_now: Default::default(),
            opens: row.opens.to_string(),
            over: row.over,
            ruled: row.ruled,
            plus: row.plus.clone(),
            minus: row.minus.clone(),
        }
    }

    fn heap_bytes(&self) -> usize {
        use platitude_core::mem::Footprint;
        self.side.heap_bytes()
            + self.found.heap_bytes()
            + self.found_now.heap_bytes()
            + self.opens.heap_bytes()
            + self.plus.heap_bytes()
            + self.minus.heap_bytes()
    }
}

impl Record for LineMarks {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("fence", &self.fence)
            .put("noNewline", &self.no_newline)
            .put("side", &self.side)
            .put("found", &self.found)
            .put("foundNow", &self.found_now)
            .put("opens", &self.opens)
            .put("over", &self.over)
            .put("ruled", &self.ruled)
            .put("plus", &self.plus)
            .put("minus", &self.minus)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            fence: field(map, "fence")?,
            no_newline: field(map, "noNewline")?,
            side: field(map, "side")?,
            found: field(map, "found")?,
            found_now: field(map, "foundNow")?,
            opens: field(map, "opens")?,
            over: field(map, "over")?,
            ruled: field(map, "ruled")?,
            plus: field(map, "plus")?,
            minus: field(map, "minus")?,
        })
    }
}

/// The marks of one row of the diff: its own line's, and — on a split
/// row that has a line on the right — that line's as well (`SplitRow`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Marks {
    pub own: LineMarks,
    pub pair: Option<LineMarks>,
}

impl Record for Marks {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("own", &self.own.to_map())
            .put_record("pair", self.pair.as_ref())
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        // A right side that is absent is a row with one line.
        Some(Self {
            own: LineMarks::from_map(&field(map, "own")?)?,
            pair: optional_record(map, "pair")?,
        })
    }
}

impl platitude_core::mem::Footprint for Marks {
    fn heap_bytes(&self) -> usize {
        self.own.heap_bytes() + self.pair.as_ref().map_or(0, LineMarks::heap_bytes)
    }
}

/// Whether the patch has a new side and no old one (untracked, or newly
/// added to the index); the pane drops piecemeal staging for it
/// (デザイン規約 §diff の中のステージ). Its one hunk, all added, is the
/// whole file: `Stage hunk` would say the header's `Stage file` a step
/// quieter and each line's `+` repeat it line by line, so only the
/// header's word stays (`Unstage file` on the staged side), and the rows
/// stay plain under the pointer — a ground lit where nothing can be aimed
/// offers what is not there.
///
/// The new side has to be named: a headerless patch parses with both
/// sides empty ([`platitude_core::parse::diff::parse_patch`]), and
/// unknown is not new. An untracked file and a staged new one give git
/// output identical to the byte, and only `--- /dev/null` tells. A deletion
/// is not matched and keeps its tools: all its lines are `−`, but they are
/// on the old side, and staging part of one means something.
pub fn is_new_file(patches: &[FilePatch]) -> bool {
    !patches.is_empty()
        && patches.iter().all(|p| {
            // Never a conflicted path: `AA` has no old side by
            // construction, and an unmerged entry has no patch at all.
            !p.is_combined && !p.unmerged && p.old_path.is_none() && p.new_path.is_some()
        })
}

/// Whether the patch is one `git apply` cannot take a part of without
/// breaking what it stores, and which: `"gitlink"` (a `Subproject commit`
/// line), `"lfs"` (a file through Git LFS — the pointer git keeps) or
/// `"type"` (a change of type, file ↔ symlink, [`is_type_change`]); `""`
/// where parts can be taken. The pane takes the whole file only — the
/// header's `Stage file` / `Unstage file` and the file's whole discard —
/// while the hunk and line tools stand greyed, their tip saying why
/// (`DiffPane.partsRefusedWhy`, デザイン規約 §diff の中のステージ; user
/// decision — ask before changing): a tool other files have, missing or
/// dead with no reason, reads as a bug. Which is decided by mode `160000`
/// and by git's `filter=lfs` attribute, also where Git LFS does not run:
/// the attribute says what the file is.
///
/// What a part would do: git takes a part of a pointer's diff and stores a
/// broken pointer, and a discard leaves a fragment of one or an empty file
/// in the working tree; a part of a gitlink's is `corrupt patch for
/// submodule` (128). Core's `stage` does not refuse them: the screen is
/// the gate. Headless `diff-file` (`diff_pieces offered= whole= why=`): the
/// hunk heading's words stand without a hand while parts are offered, so a
/// picture shows them, but a line's `+` stands only under the hand, and the
/// tip only under a hand on either.
pub fn whole_only_why(patches: &[FilePatch]) -> &'static str {
    if patches.iter().any(|p| p.gitlink) {
        "gitlink"
    } else if patches.iter().any(|p| p.lfs) {
        "lfs"
    } else if is_type_change(patches) {
        "type"
    } else {
        ""
    }
}

/// Whether the diff is one path's change of type: git prints it as the path
/// deleted and made again, a patch each, with no part of either a step of
/// the change. A part of one patch alone of the unstaged diff (git 2.55)
/// either is refused — the made side's stage, `already exists in index`, as
/// `git add -p` is when only its addition is taken; the deleted side's
/// discard, `already exists in working directory` — or leaves the path half
/// changed: the deleted side's stage takes the path out of the index and
/// leaves the file untracked, the made side's discard deletes the file
/// (core's `stage_integration::type_change`). The pane can tell that before
/// any press, so its tools take none.
fn is_type_change(patches: &[FilePatch]) -> bool {
    let [one, other] = patches else {
        return false;
    };
    let gone = |p: &FilePatch| p.old_path.is_some() && p.new_path.is_none();
    let made = |p: &FilePatch| p.old_path.is_none() && p.new_path.is_some();
    (gone(one) && made(other)) || (made(one) && gone(other))
}

/// The mode the file changes from and to, where its patch says — for the
/// line over the rows (no part of the patch carries it,
/// `platitude_core::patch`). `None` on a reading of several commits'
/// patches: each says its own under its band (`flatten_opened`).
pub fn mode_change(patches: &[FilePatch]) -> Option<&(String, String)> {
    if patches.iter().any(|p| !p.from_commit.is_empty()) {
        return None;
    }
    patches.iter().find_map(|p| p.mode_change.as_ref())
}

/// Whether the diff compares its file against more than one side (a
/// conflicted path). Nothing in it is staged or discarded piecemeal
/// (`platitude_core::patch::is_combined` is the floor), and its rows
/// carry [`DiffRow::markers`].
pub fn is_combined(patches: &[FilePatch]) -> bool {
    patches.iter().any(|p| p.is_combined)
}

/// Whether git named the path unmerged and printed no patch
/// (`DU` / `UD` / `AU` / `UA`: one side does not exist). The pane says
/// what the two sides did instead.
pub fn is_unmerged_only(patches: &[FilePatch]) -> bool {
    !patches.is_empty() && patches.iter().all(|p| p.unmerged)
}

/// A row that is no line of the file: no numbers, no hunk, spanning the
/// row either way it is read — a commit's band, its mode change, the
/// binary note. `patch` is the patch it belongs to, -1 for none.
fn spanning(kind: &'static str, text: &str, patch: i32) -> DiffRow {
    DiffRow {
        kind,
        old_no: -1,
        new_no: -1,
        text: styled(text, &[]),
        emph: Runs::default(),
        fence: false,
        no_newline: false,
        hunk: -1,
        line: -1,
        patch,
        markers: String::new(),
        opens: "",
        ruled: false,
        over: -1,
        plus: String::new(),
        minus: String::new(),
    }
}

/// The lines opened in the gaps of a one-patch diff as the rows lay them
/// (`platitude_core::reveal::plan`): the plan, where its hunks are numbered
/// from in the patches the rows address (past the diff's own), and the
/// colours read for them, by their numbers in the source — a line not read
/// yet goes out plain. `awaiting`: the side the gaps open onto is still to
/// come, and the plan knows no gap yet — a footer holds the place of each
/// one between two hunks (`flatten_from`).
pub struct Opened<'a> {
    pub plan: &'a platitude_core::reveal::Plan,
    pub first_hunk: usize,
    pub colours: &'a std::collections::HashMap<u32, platitude_core::highlight::LineColors>,
    pub awaiting: bool,
}

impl Opened<'_> {
    /// The rows of opened hunk `at` of the plan: context, under the patch's
    /// first place, each addressed past the diff's own hunks.
    fn rows(&self, at: usize, rows: &mut Vec<DiffRow>) {
        let Some(hunk) = self.plan.hunks.get(at) else {
            return;
        };
        let hunk_no = i32::try_from(self.first_hunk + at).unwrap_or(-1);
        for (line_index, line) in hunk.lines.iter().enumerate() {
            let read = self
                .plan
                .source_no(at, line_index)
                .and_then(|no| self.colours.get(&no));
            let spans = read.map_or(&[][..], |read| read.spans.as_slice());
            rows.push(DiffRow {
                kind: "ctx",
                old_no: line.old_no.map_or(-1, |n| n as i32),
                new_no: line.new_no.map_or(-1, |n| n as i32),
                text: styled(&line.text, spans),
                fence: read.is_some_and(|read| read.fence),
                hunk: hunk_no,
                line: i32::try_from(line_index).unwrap_or(-1),
                patch: 0,
                ..DiffRow::default()
            });
        }
    }
}

/// A way as the row spells it (`DiffRow::opens`).
fn way_word(way: Way) -> &'static str {
    match way {
        Way::Down => "down",
        Way::Up => "up",
    }
}

/// The opener the heading of the hunk under `gap` holds: up, while nothing
/// is open over it — once anything is, the heading opens no more, and the
/// empty heading over the lines opened holds it (`gap_rows`).
fn heading_way(gap: &Gap) -> Option<Way> {
    (gap.bottom.is_none() && gap.ways.contains(&Way::Up)).then_some(Way::Up)
}

/// A stacked patch's band: its commit as the chosen list beside it names
/// one — the short id at eight digits, then the summary.
fn commit_band(from_commit: &str) -> String {
    let (id, summary) = from_commit.split_once(' ').unwrap_or((from_commit, ""));
    match Oid::from_hex_str(id) {
        Ok(oid) => format!("{} {summary}", oid.short_hex(8)),
        Err(_) => from_commit.to_string(),
    }
}

/// Flattens parsed patches into rows (hunk headers inline), with no part
/// pressed on them and nothing opened in their gaps — the tests' reading of
/// a read alone.
#[cfg(test)]
pub fn flatten_patches(
    patches: &[FilePatch],
    binary_note: bool,
    colors: &DiffColors,
    marks: Option<&IntraMarks>,
) -> Vec<DiffRow> {
    flatten_opened(patches, None, binary_note, colors, marks, None)
}

/// Flattens parsed patches into rows (hunk headers inline): the read, or —
/// where parts are pressed on it (`after`, `platitude_core::parts::after`)
/// — the diff laid out with them, whose rows are its own (their places are
/// where a press on them lands) while each line's colours and in-line marks
/// are the line's in the read it came from. A line a part turned into
/// context has no in-line mark: there is nothing beside it to differ from.
/// The lines opened in the gaps are laid among the hunks (`opened`).
/// `binary_note` adds the "(binary file)" row — off where a preview covers
/// the file. `marks` is `None` on the colour repaint, which keeps every
/// row's `emph`.
pub fn flatten_opened(
    patches: &[FilePatch],
    after: Option<&platitude_core::parts::After>,
    binary_note: bool,
    colors: &DiffColors,
    marks: Option<&IntraMarks>,
    opened: Option<&Opened>,
) -> Vec<DiffRow> {
    match after {
        Some(after) => flatten_from(
            &after.patches,
            binary_note,
            colors,
            marks,
            &|at| after.origin(at),
            opened,
        ),
        None => flatten_from(
            patches,
            binary_note,
            colors,
            marks,
            &|at| Some(platitude_core::parts::Origin { at, turned: false }),
            opened,
        ),
    }
}

/// The rows of a diff laid out with parts pressed on it, nothing opened in
/// its gaps — the tests' reading of `flatten_opened` with `after`.
#[cfg(test)]
pub fn flatten_after(
    after: &platitude_core::parts::After,
    binary_note: bool,
    colors: &DiffColors,
    marks: Option<&IntraMarks>,
) -> Vec<DiffRow> {
    flatten_opened(&[], Some(after), binary_note, colors, marks, None)
}

/// The flattening, with each line's colours and marks read where `origin`
/// says the line came from, and the lines opened in the gaps of a one-patch
/// diff laid outside the hunks they were opened from (`gap_rows`): a hunk's
/// heading stays on its lines whatever is open.
///
/// While the side the gaps open onto is still to come (`Opened::awaiting`),
/// a footer with no opener yet holds the place of each one between two
/// hunks that the read says will open down (`reveal::opens_down_between`):
/// the side is read after the rows, so its coming moves no line under the
/// reader (`DiffModel::lay_out_kept`). After the last hunk only the side says
/// whether anything is left out, and that footer comes with it, under every
/// row. Where the side does not come after all, the held places go
/// (`DiffModel::source_came`).
fn flatten_from(
    patches: &[FilePatch],
    binary_note: bool,
    colors: &DiffColors,
    marks: Option<&IntraMarks>,
    origin: &dyn Fn(DiffLineLocation) -> Option<platitude_core::parts::Origin>,
    opened: Option<&Opened>,
) -> Vec<DiffRow> {
    let opened = opened.filter(|_| patches.len() == 1);
    let mut rows = Vec::new();
    // The hunks of the patches above, which this patch's count on from
    // (`DiffRow::hunk`) — every patch's, rows or none, as core counts them.
    let mut hunks_above = 0;
    for (patch_index, patch) in patches.iter().enumerate() {
        let first_hunk = hunks_above;
        hunks_above += patch.hunks.len();
        // Each of several commits' patches of one file names its commit
        // (デザイン規約 §複数のコミットを選ぶ), above everything — the
        // binary note included.
        if !patch.from_commit.is_empty() {
            let at = i32::try_from(patch_index).unwrap_or(-1);
            rows.push(spanning("commit", &commit_band(&patch.from_commit), at));
            // That commit's mode change, under its band: the two modes as
            // git prints them, a colon apart (markup keeps it as it is, as
            // it would not a space), worded by the pane (`Words.modeLineOf`).
            // In the text, not a role of their own: `DiffLineItem` has all
            // 15 of its roles.
            if let Some((from, to)) = &patch.mode_change {
                rows.push(spanning("mode", &format!("{from}:{to}"), at));
            }
        }
        if patch.unmerged {
            // No rows: the pane builds the unmerged sentence from the
            // stage letters (`Words.conflict`).
            continue;
        }
        if patch.is_binary {
            if binary_note {
                rows.push(spanning("meta", "(binary file)", -1));
            }
            continue;
        }
        for (hunk_index, hunk) in patch.hunks.iter().enumerate() {
            let hunk_no = i32::try_from(first_hunk + hunk_index).unwrap_or(-1);
            let patch_no = i32::try_from(patch_index).unwrap_or(-1);
            let above = hunk_index.checked_sub(1).and_then(|at| patch.hunks.get(at));
            heading_rows(
                opened,
                above,
                (hunk_index, hunk),
                (hunk_no, patch_no),
                &mut rows,
            );
            for (line_index, line) in hunk.lines.iter().enumerate() {
                // The note rides the row above (`DiffRow::no_newline`);
                // after a hunk header there is none, and none is invented.
                if line.kind == DiffLineKind::NoNewline {
                    if let Some(row) = rows.last_mut()
                        && row.kind != "hunk"
                    {
                        row.no_newline = true;
                    }
                    continue;
                }
                let kind = match line.kind {
                    DiffLineKind::Context => "ctx",
                    DiffLineKind::Addition => "add",
                    DiffLineKind::Deletion => "del",
                    // Folded above; a note never reaches here.
                    DiffLineKind::NoNewline => continue,
                };
                let location = DiffLineLocation {
                    patch: patch_index,
                    hunk: hunk_index,
                    line: line_index,
                };
                let from = origin(location);
                let at = from.map_or(location, |from| from.at);
                let read = colors.line(at);
                let markup = styled(&line.text, &read.spans);

                rows.push(DiffRow {
                    kind,
                    old_no: line.old_no.map_or(-1, |n| n as i32),
                    new_no: line.new_no.map_or(-1, |n| n as i32),
                    text: markup,

                    emph: match marks {
                        Some(marks) if !from.is_some_and(|from| from.turned) => {
                            spelled_ranges(&line.text, marks.line(at))
                        }
                        _ => Runs::default(),
                    },
                    fence: read.fence,
                    no_newline: false,
                    hunk: hunk_no,
                    line: i32::try_from(line_index).unwrap_or(-1),
                    patch: patch_no,
                    markers: line.markers.clone(),
                    ..DiffRow::default()
                });
            }
        }
        if let Some((opened, gap)) = opened.and_then(|o| o.plan.tail().map(|gap| (o, gap))) {
            let patch_no = i32::try_from(patch_index).unwrap_or(-1);
            gap_rows(opened, gap, -1, patch_no, &mut rows);
        }
    }
    rows
}

/// What stands over hunk `hunk` (its index in the patch, and the hunk), under
/// hunk `above` — the rows its gap lays (`gap_rows`), or the footer that
/// holds the place of one while the side is awaited — and its heading,
/// opening up while nothing is open over it (`heading_way`). `nos`: the
/// hunk's and the patch's numbers as the rows carry them.
fn heading_rows(
    opened: Option<&Opened>,
    above: Option<&DiffHunk>,
    (at, hunk): (usize, &DiffHunk),
    (hunk_no, patch_no): (i32, i32),
    rows: &mut Vec<DiffRow>,
) {
    let gap = opened.and_then(|o| o.plan.over(at).map(|gap| (o, gap)));
    match gap {
        Some((opened, gap)) => gap_rows(opened, gap, hunk_no, patch_no, rows),
        None if opened.is_some_and(|o| o.awaiting)
            && above.is_some_and(|above| reveal::opens_down_between(above, hunk)) =>
        {
            rows.push(gap_row(None, hunk_no, patch_no));
        }
        None => {}
    }
    let way = gap.and_then(|(_, gap)| heading_way(gap));
    rule_last(rows);
    // The heading says how many lines the hunk adds and removes, and no
    // more: git's ranges and its function context are lines of the file,
    // which open where they stand (user decision — ask before changing).
    let (plus, minus) = super::Tally::of_hunk(hunk).words(false);
    rows.push(DiffRow {
        kind: "hunk",
        old_no: -1,
        new_no: -1,
        plus,
        minus,
        hunk: hunk_no,
        line: -1,
        patch: patch_no,
        opens: way.map_or("", way_word),
        over: hunk_no,
        ..DiffRow::default()
    });
}

/// The rows of `gap`, over the heading of hunk `over` (-1: after the last
/// hunk), each hunk opening outward from its own two ends (user decision —
/// ask before changing): the lines opened down from the hunk over the gap,
/// then its footer under them while more can open down — the footer goes
/// on down with what it opens, and none stands once nothing is left; then
/// an empty heading while more can open up, and the lines opened up into
/// the hunk under the gap, whose own heading follows (`flatten_from`) and
/// opens up while nothing is open over it (`heading_way`). So what a press
/// brings in never comes between a hunk's heading and its lines, and a gap
/// open whole is its lines alone between the two hunks.
fn gap_rows(opened: &Opened, gap: &Gap, over: i32, patch: i32, rows: &mut Vec<DiffRow>) {
    if let Some(at) = gap.top {
        opened.rows(at, rows);
    }
    if gap.ways.contains(&Way::Down) {
        rows.push(gap_row(Some(Way::Down), over, patch));
    }
    if let Some(at) = gap.bottom {
        if gap.ways.contains(&Way::Up) {
            rule_last(rows);
            rows.push(gap_row(Some(Way::Up), over, patch));
        }
        opened.rows(at, rows);
    }
}

/// A heading (a hunk's, an empty one) is about to go under the last row:
/// where that row is a footer, a hairline closes it (`DiffRow::ruled`), so
/// the end of one hunk does not read as one band with the start of the
/// next.
fn rule_last(rows: &mut [DiffRow]) {
    if let Some(last) = rows.last_mut().filter(|row| row.kind == "gap") {
        last.ruled = true;
    }
}

/// A band of a gap's own — a hunk's footer, an empty heading — holding its
/// `way` opener, or none while the side is awaited. Not part of a hunk: it
/// names none, so no hand on it aims one.
fn gap_row(way: Option<Way>, over: i32, patch: i32) -> DiffRow {
    DiffRow {
        kind: "gap",
        old_no: -1,
        new_no: -1,
        text: styled("", &[]),
        hunk: -1,
        line: -1,
        patch,
        opens: way.map_or("", way_word),
        over,
        ..DiffRow::default()
    }
}

/// One row of a diff read side by side (the app's `DiffRowDelegate`).
///
/// A run of removals followed by a run of additions pairs k-th with k-th —
/// the pairing the in-line emphasis was worked out by
/// (`platitude_core::intraline::hunk_marks`), so the two cannot disagree;
/// the longer run's tail stands alone, and a context line stands on both
/// sides. Rows that are not lines (hunk headings, a gap's own bands, a
/// commit's band, the binary note) keep the left, have no right, and are
/// drawn full width.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SplitRow {
    /// The old side, or `kind == ""` for nothing there.
    pub left: DiffRow,
    /// The new side, or `None` for nothing there — and for every row that
    /// is not a line of the file.
    pub right: Option<DiffRow>,
}

/// Lays the flattened rows out side by side. A row's two sides share
/// `hunk` and `patch` (the pairing never crosses a heading); each keeps
/// its own `line`, which a press on its mark stages.
pub fn pair_rows(rows: Vec<DiffRow>) -> Vec<SplitRow> {
    let mut out = Vec::with_capacity(rows.len());
    let mut rows = rows.into_iter().peekable();
    while let Some(row) = rows.next() {
        match row.kind {
            "ctx" => out.push(SplitRow {
                right: Some(row.clone()),
                left: row,
            }),
            "del" => {
                let mut dels = vec![row];
                while let Some(next) = rows.next_if(|r| r.kind == "del") {
                    dels.push(next);
                }
                let mut adds = Vec::new();
                while let Some(next) = rows.next_if(|r| r.kind == "add") {
                    adds.push(next);
                }
                let mut adds = adds.into_iter();
                for del in dels {
                    out.push(SplitRow {
                        left: del,
                        right: adds.next(),
                    });
                }
                out.extend(adds.map(right_only));
            }
            "add" => out.push(right_only(row)),
            _ => out.push(SplitRow {
                left: row,
                right: None,
            }),
        }
    }
    out
}

/// An added line with nothing across from it. The empty seat keeps the
/// address — a press lands on rows, and a row's hunk is one number.
fn right_only(add: DiffRow) -> SplitRow {
    SplitRow {
        left: DiffRow {
            hunk: add.hunk,
            patch: add.patch,
            old_no: -1,
            new_no: -1,
            line: -1,
            ..DiffRow::default()
        },
        right: Some(add),
    }
}
