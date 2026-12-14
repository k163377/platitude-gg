//! The lines a diff leaves out between its hunks, opened on request — a
//! press over a gap shows the file's own lines there (デザイン規約 §diff の
//! 省略を開く).
//!
//! git prints three lines of context round each change
//! (`details::DIFF_SHAPE_ARGS` pins them: a part needs them to apply), so
//! everything else of the file is a gap: above the first hunk, between two,
//! after the last. The lines in a gap are the same on both sides, so one
//! side's text says them all: the [`Source`] is the side the colours are
//! read against (`preview::source_text`), checked against every line the
//! diff shows of it ([`Source::agrees`]) — a file saved between the two
//! reads opens nothing.
//!
//! Opened lines are kept as lines of that text ([`Revealed`]), not as a
//! count per gap: a re-read of the same file moves its hunks (a stage, an
//! edit) and the lines stay open where they are. A hunk opens outward from
//! its own two ends — up from its heading, down from its footer — so each
//! gap shows what is open of it from its two ends: the run opened down from
//! the hunk above it, and the run opened up from the hunk below — and hides
//! the rest ([`plan`]). Which of the two a line stands in is the way it was
//! opened, kept with it: what a press brings in stays outside the hunk it
//! was made from, so no opened line comes between a hunk's heading and its
//! lines.
//!
//! Nothing here is a part: the opened lines are laid out as context-only
//! hunks numbered past the diff's own ([`Plan::hunks`]), so no place a
//! press stages by moves.

use std::ops::RangeInclusive;
use std::sync::Arc;

use crate::parse::diff::{DiffHunk, DiffLine, DiffLineKind, DiffLineLocation, FilePatch};
use crate::parts::After;

/// How many lines one press opens where a gap holds more (GitHub's step).
pub const STEP: u32 = 20;

/// One side of the file a diff is of, as lines — split as the diff's own
/// lines are (`str::lines`: a `\r\n` ends a line without its `\r`).
#[derive(Debug, Clone)]
pub struct Source {
    text: Arc<str>,
    /// Each line's bytes in `text`, line 1 first.
    lines: Vec<(usize, usize)>,
}

impl Source {
    pub fn new(text: Arc<str>) -> Self {
        let base = text.as_ptr() as usize;
        let lines = text
            .lines()
            .map(|line| {
                let start = line.as_ptr() as usize - base;
                (start, start + line.len())
            })
            .collect();
        Self { text, lines }
    }

    /// The text the lines are of, whole — what the colours of an opened line
    /// are read against.
    pub fn text(&self) -> &Arc<str> {
        &self.text
    }

    /// How many lines the file holds.
    pub fn len(&self) -> u32 {
        u32::try_from(self.lines.len()).unwrap_or(u32::MAX)
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Line `no`, counted from 1.
    pub fn line(&self, no: u32) -> Option<&str> {
        let (start, end) = *self.lines.get(usize::try_from(no.checked_sub(1)?).ok()?)?;
        self.text.get(start..end)
    }

    /// Whether this is the new side of `read` as it was read ([`opens`]), every
    /// line the diff shows of the new side said here at its number. A save
    /// between the two reads, or a file git reads through a filter, opens
    /// nothing.
    pub fn agrees(&self, read: &[FilePatch]) -> bool {
        let [patch] = read else {
            return false;
        };
        if !opens(read) {
            return false;
        }
        patch.hunks.iter().flat_map(|hunk| &hunk.lines).all(|line| {
            match (line.kind.on_side(true), line.new_no) {
                (true, Some(no)) => self.line(no) == Some(line.text.as_str()),
                (true, None) => false,
                (false, _) => true,
            }
        })
    }
}

/// Whether a diff can have a gap opened at all, its lines unread: one patch
/// of a text file both sides of which exist, with hunks. A stack of commits'
/// patches — one alone too, where one of the commits chosen touched the file:
/// it has no one side to open onto —, a conflict, an added or a deleted file
/// (one hunk, the whole file) and a gitlink open nothing.
pub fn opens(read: &[FilePatch]) -> bool {
    let [patch] = read else {
        return false;
    };
    patch.from_commit.is_empty()
        && !(patch.is_binary
            || patch.is_combined
            || patch.unmerged
            || patch.gitlink
            || patch.old_path.is_none()
            || patch.new_path.is_none()
            || patch.hunks.is_empty())
}

/// The lines opened, as lines of the [`Source`], by where they stand in their
/// gap: on from what stands above it (`above`, opened down), or leading into
/// what stands below it (`below`, opened up).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Revealed {
    above: Runs,
    below: Runs,
}

impl Revealed {
    pub fn is_empty(&self) -> bool {
        self.above.runs.is_empty() && self.below.runs.is_empty()
    }
}

/// Lines as runs in order, apart.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Runs {
    runs: Vec<(u32, u32)>,
}

impl Runs {
    /// Takes `lines` in too.
    fn add(&mut self, lines: RangeInclusive<u32>) {
        let (mut first, mut last) = lines.into_inner();
        if first > last {
            return;
        }
        let mut kept = Vec::with_capacity(self.runs.len() + 1);
        for &(a, b) in &self.runs {
            // Apart from the new run and not touching it: kept as it is.
            if b.saturating_add(1) < first || last.saturating_add(1) < a {
                kept.push((a, b));
            } else {
                first = first.min(a);
                last = last.max(b);
            }
        }
        kept.push((first, last));
        kept.sort_unstable();
        self.runs = kept;
    }

    /// How many lines from `first` on, up to `last`, are open without a break.
    fn head_open(&self, first: u32, last: u32) -> u32 {
        self.runs
            .iter()
            .find(|&&(a, b)| a <= first && first <= b)
            .map_or(0, |&(_, b)| b.min(last) - first + 1)
    }

    /// How many lines back from `last`, down to `first`, are open without a
    /// break.
    fn tail_open(&self, first: u32, last: u32) -> u32 {
        self.runs
            .iter()
            .find(|&&(a, b)| a <= last && last <= b)
            .map_or(0, |&(a, _)| last - a.max(first) + 1)
    }
}

/// Which way a press opens a gap: on from what stands above it (down, from
/// the hunk over the gap), or back from what stands below it (up, from the
/// hunk under it). A gap that fits in one [`STEP`] opens whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Down,
    Up,
}

impl Way {
    /// The word the pane names a way by (`down` / `up`).
    pub fn of_word(word: &str) -> Option<Self> {
        match word {
            "down" => Some(Self::Down),
            "up" => Some(Self::Up),
            _ => None,
        }
    }
}

/// What can be opened of one gap, and where its opened lines stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gap {
    /// The hunk the gap stands above, as the laid-out diff counts them;
    /// `None` for the gap after the last hunk.
    pub over: Option<usize>,
    /// The opened lines that go on from what stands above the gap, and those
    /// that lead into what stands below it: indices into [`Plan::hunks`].
    pub top: Option<usize>,
    pub bottom: Option<usize>,
    /// The lines still hidden, as lines of the [`Source`]; `first > last`
    /// where none are.
    hidden: (u32, u32),
    /// The ways a press may open it, where anything is hidden: down and up
    /// between two hunks — up alone where what is hidden there fits in one
    /// [`STEP`] (`opens_down_between`) — up alone above the first, down
    /// alone after the last.
    pub ways: Vec<Way>,
}

impl Gap {
    /// How many lines are still hidden.
    pub fn hidden(&self) -> u32 {
        let (first, last) = self.hidden;
        if first > last { 0 } else { last - first + 1 }
    }

    /// Opens the gap `way` in `revealed`, a [`STEP`] at most; says whether
    /// anything opened. Down goes on from what stands above, up leads into
    /// the hunk below.
    pub fn open(&self, way: Way, revealed: &mut Revealed) -> bool {
        if !self.ways.contains(&way) {
            return false;
        }
        let (first, last) = self.hidden;
        match way {
            Way::Down => revealed
                .above
                .add(first..=last.min(first.saturating_add(STEP - 1))),
            Way::Up => revealed
                .below
                .add(first.max(last.saturating_sub(STEP - 1))..=last),
        }
        true
    }
}

/// How the opened lines of one laid-out patch stand among its hunks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// Every gap there is, in the order they stand: the one over each hunk
    /// first to last (where there is one), then the one after the last.
    pub gaps: Vec<Gap>,
    /// The opened lines, a context-only hunk per run, numbered as the
    /// laid-out diff counts its lines.
    pub hunks: Vec<DiffHunk>,
    /// Where each of [`Self::hunks`] starts in the [`Source`].
    from: Vec<u32>,
}

impl Plan {
    /// No gap known: what the rows are laid round before the side the gaps
    /// open onto has come.
    pub const NONE: Self = Self {
        gaps: Vec::new(),
        hunks: Vec::new(),
        from: Vec::new(),
    };

    /// The gap over hunk `hunk`, if one stands there.
    pub fn over(&self, hunk: usize) -> Option<&Gap> {
        self.gaps.iter().find(|gap| gap.over == Some(hunk))
    }

    /// The gap after the last hunk, if one stands there.
    pub fn tail(&self) -> Option<&Gap> {
        self.gaps.iter().find(|gap| gap.over.is_none())
    }

    /// The line of the [`Source`] that line `line` of opened hunk `hunk`
    /// shows.
    pub fn source_no(&self, hunk: usize, line: usize) -> Option<u32> {
        let from = *self.from.get(hunk)?;
        from.checked_add(u32::try_from(line).ok()?)
    }
}

/// Where a hunk's lines stand, by one side's numbering: its first line and
/// one past its last (equal for a side with no lines, git's `+n,0` naming
/// the line before).
fn span(start: u32, count: u32) -> (i64, i64) {
    let first = if count == 0 {
        i64::from(start) + 1
    } else {
        i64::from(start)
    };
    (first, first + i64::from(count))
}

/// How far the [`Source`]'s numbering stands from the laid-out diff's at the
/// head of hunk `hunk` and at its foot: none with no part laid over the read,
/// and otherwise read off the first and the last of the hunk's lines that are
/// on the new side in both — a part pressed inside the hunk moves its foot and
/// not its head. `None` where no line is.
fn shifts_at(
    laid: &FilePatch,
    after: Option<&After>,
    read: &[FilePatch],
    hunk: usize,
) -> Option<(i64, i64)> {
    let Some(after) = after else {
        return Some((0, 0));
    };
    let lines = &laid.hunks.get(hunk)?.lines;
    let mut shifts = lines.iter().enumerate().filter_map(|(line, here)| {
        let laid_no = here.new_no?;
        let origin = after.origin(DiffLineLocation {
            patch: 0,
            hunk,
            line,
        })?;
        let read_no = origin.at.line_in(read)?.new_no?;
        Some(i64::from(read_no) - i64::from(laid_no))
    });
    let head = shifts.next()?;
    Some((head, shifts.next_back().unwrap_or(head)))
}

/// Lays the opened lines of `revealed` among the hunks of `laid` — the read
/// with any parts pressed on it laid over it (`after`, whose origins say how
/// far each hunk moved), or the read itself — and says what each gap can
/// open. `source` must agree with `read` ([`Source::agrees`]); a gap whose
/// two ends a pressed part moved apart (a discard above it, ahead of its
/// read) opens nothing until the read behind it lands.
pub fn plan(
    laid: &FilePatch,
    after: Option<&After>,
    read: &[FilePatch],
    source: &Source,
    revealed: &Revealed,
) -> Plan {
    let mut plan = Plan::default();
    let count = laid.hunks.len();
    if count == 0 {
        return plan;
    }
    let shifts: Vec<Option<(i64, i64)>> = (0..count)
        .map(|hunk| shifts_at(laid, after, read, hunk))
        .collect();
    let mut above_end: (i64, i64) = (1, 1);
    let mut above_shift = Some(0);
    for (index, hunk) in laid.hunks.iter().enumerate() {
        let (new_first, new_end) = span(hunk.new_start, hunk.new_count);
        let (old_first, old_end) = span(hunk.old_start, hunk.old_count);
        let head_shift = shifts[index].map(|(head, _)| head);
        let ways = if index == 0 { Ends::Above } else { Ends::Both };
        let shift = above_shift.filter(|s| Some(*s) == head_shift);
        let room = Room {
            new: above_end.0..new_first,
            old_offset: new_first - old_first,
        };
        if let Some(gap) = lay_gap(&mut plan, source, revealed, room, shift, Some(index), ways) {
            plan.gaps.push(gap);
        }
        above_end = (new_end, old_end);
        above_shift = shifts[index].map(|(_, foot)| foot);
    }
    if let Some(shift) = above_shift {
        let room = Room {
            new: above_end.0..i64::from(source.len()) - shift + 1,
            old_offset: above_end.0 - above_end.1,
        };
        if let Some(gap) = lay_gap(
            &mut plan,
            source,
            revealed,
            room,
            Some(shift),
            None,
            Ends::Below,
        ) {
            plan.gaps.push(gap);
        }
    }
    plan
}

/// Whether the gap between hunks `above` and `below` of a read opens down —
/// from the footer of `above` — as the read alone says it, before the side
/// the gaps open onto has come: what the two leave between them, by their
/// new numbering, does not fit in one [`STEP`]. One that fits opens from the
/// heading of `below` alone: a press there takes it all, and a second opener
/// over it would take the same lines (user decision — ask before changing).
pub fn opens_down_between(above: &DiffHunk, below: &DiffHunk) -> bool {
    let (_, end) = span(above.new_start, above.new_count);
    let (first, _) = span(below.new_start, below.new_count);
    first - end > i64::from(STEP)
}

/// Which ends of a gap stand against something a press can go on from.
#[derive(Clone, Copy)]
enum Ends {
    /// The file's head above it: it opens up from the hunk below.
    Above,
    Both,
    /// The file's end below it: it opens down from the hunk above.
    Below,
}

/// A gap's lines by the laid-out diff's new numbering, and how far its old
/// numbering stands behind.
struct Room {
    new: std::ops::Range<i64>,
    old_offset: i64,
}

fn lay_gap(
    plan: &mut Plan,
    source: &Source,
    revealed: &Revealed,
    room: Room,
    shift: Option<i64>,
    over: Option<usize>,
    ends: Ends,
) -> Option<Gap> {
    if room.new.is_empty() {
        return None;
    }
    // Ends a part moved apart: nothing is known of what stands between.
    let Some(shift) = shift else {
        return Some(Gap {
            over,
            top: None,
            bottom: None,
            hidden: (1, 0),
            ways: Vec::new(),
        });
    };
    let in_source = |no: i64| u32::try_from(no + shift).ok();
    let first = in_source(room.new.start)?;
    let last = in_source(room.new.end - 1)?;
    if last > source.len() || first == 0 {
        return None;
    }
    let head = revealed.above.head_open(first, last);
    let tail = revealed
        .below
        .tail_open(first, last)
        .min(last - first + 1 - head);
    let mut block = |from: u32, lines: u32| -> Option<usize> {
        if lines == 0 {
            return None;
        }
        let hunk = context_hunk(source, from, lines, |no| {
            let new = i64::from(no) - shift;
            (new - room.old_offset, new)
        })?;
        plan.hunks.push(hunk);
        plan.from.push(from);
        Some(plan.hunks.len() - 1)
    };
    let top = block(first, head);
    let bottom = block(last + 1 - tail, tail);
    let hidden = (first + head, last - tail);
    let gap = Gap {
        over,
        top,
        bottom,
        hidden,
        ways: Vec::new(),
    };
    let ways = match (gap.hidden(), ends) {
        (0, _) => Vec::new(),
        (_, Ends::Above) => vec![Way::Up],
        (n, Ends::Both) if n <= STEP => vec![Way::Up],
        (_, Ends::Both) => vec![Way::Down, Way::Up],
        (_, Ends::Below) => vec![Way::Down],
    };
    Some(Gap { ways, ..gap })
}

/// Source lines `from..from + lines` as one context-only hunk, each numbered
/// by `numbers` (old, new).
fn context_hunk(
    source: &Source,
    from: u32,
    lines: u32,
    numbers: impl Fn(u32) -> (i64, i64),
) -> Option<DiffHunk> {
    let mut out = Vec::with_capacity(usize::try_from(lines).unwrap_or(0));
    for no in from..from.checked_add(lines)? {
        let (old, new) = numbers(no);
        out.push(DiffLine {
            kind: DiffLineKind::Context,
            old_no: Some(u32::try_from(old).ok()?),
            new_no: Some(u32::try_from(new).ok()?),
            text: source.line(no)?.to_string(),
            markers: String::new(),
        });
    }
    let first = out.first()?;
    Some(DiffHunk {
        old_start: first.old_no?,
        old_count: lines,
        new_start: first.new_no?,
        new_count: lines,
        extra_old: Vec::new(),
        heading: String::new(),
        lines: out,
    })
}

/// The colours of source lines `lines` (in any order), read as the diff's own
/// lines are (`highlight::colors`) — as context of `path`, against the whole
/// source. CPU-bound: callers on an async runtime hand it to a blocking
/// thread.
pub fn colours(
    path: &str,
    source: &Source,
    lines: &[u32],
) -> Vec<(u32, crate::highlight::LineColors)> {
    let mut wanted = lines.to_vec();
    wanted.sort_unstable();
    wanted.dedup();
    let mut hunks = Vec::new();
    let mut from = Vec::new();
    let mut at = 0;
    while at < wanted.len() {
        let first = wanted[at];
        let mut end = at + 1;
        while end < wanted.len() && wanted[end] == wanted[end - 1] + 1 {
            end += 1;
        }
        let count = u32::try_from(end - at).unwrap_or(0);
        if let Some(hunk) = context_hunk(source, first, count, |no| (i64::from(no), i64::from(no)))
        {
            hunks.push(hunk);
            from.push(first);
        }
        at = end;
    }
    let patch = FilePatch {
        old_path: Some(path.to_string()),
        new_path: Some(path.to_string()),
        hunks,
        ..FilePatch::default()
    };
    let colors = crate::highlight::colors(std::slice::from_ref(&patch), Some(source.text()));
    let mut out = Vec::with_capacity(wanted.len());
    for (hunk, (lines, first)) in patch
        .hunks
        .iter()
        .map(|h| h.lines.len())
        .zip(&from)
        .enumerate()
    {
        for line in 0..lines {
            let at = DiffLineLocation {
                patch: 0,
                hunk,
                line,
            };
            let no = first + u32::try_from(line).unwrap_or(0);
            out.push((no, colors.line(at).clone()));
        }
    }
    out
}

#[cfg(test)]
mod tests;
