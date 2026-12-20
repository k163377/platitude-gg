//! The lines a diff leaves out between its hunks, opened from the pane
//! (`platitude_core::reveal`, デザイン規約 §diff の省略を開く): what is open,
//! how the rows lay it, and the colours read for it. A press on a gap's
//! opener (`DiffGapOpener`) opens it; the rows come in where they stand,
//! with no read and no part moved — a row's place for a stage stays the
//! diff's own, and the opened lines are addressed past its hunks
//! (`display_patches`).

use std::collections::HashMap;

use platitude_core::highlight::LineColors;
use platitude_core::reveal::{self, Plan, Source, Way};

use crate::encode::Opened;

use super::*;

/// What the rows are laid round while the side the gaps open onto is still
/// to come (`Opened::awaiting`).
static AWAITED: Plan = Plan::NONE;

/// The opened lines as the rows lay them.
pub(super) struct Layout {
    pub plan: Plan,
    /// The laid-out diff with the opened hunks past its own: what a row's
    /// place is a place in for the copy and the find bar. `None` while
    /// nothing is opened — the laid-out diff is that, and a copy of it would
    /// be held for every diff a gap could open in.
    pub patches: Option<Vec<FilePatch>>,
    /// How many hunks the laid-out diff has of its own — the number the
    /// opened hunks start from.
    pub first_hunk: usize,
}

impl DiffModel {
    /// The patches a row's place is a place in: the laid-out diff, with the
    /// opened hunks past its own where any are open.
    pub(super) fn display_patches(&self) -> Option<&[FilePatch]> {
        match self
            .opened
            .as_deref()
            .and_then(|layout| layout.patches.as_deref())
        {
            Some(patches) => Some(patches),
            None => self.laid_patches(),
        }
    }

    /// Lays the opened lines out over the rows about to be laid out.
    pub(super) fn plan_opened(&mut self) {
        self.opened = self.layout_opened().map(Arc::new);
    }

    fn layout_opened(&self) -> Option<Layout> {
        let source = self.source.as_deref()?;
        let read = self.shown.as_deref()?;
        let laid = self.laid_patches()?;
        let [patch] = laid else {
            return None;
        };
        let plan = reveal::plan(patch, self.laid.as_deref(), read, source, &self.revealed);
        if plan.gaps.is_empty() {
            return None;
        }
        let first_hunk = patch.hunks.len();
        let patches = (!plan.hunks.is_empty()).then(|| {
            let mut patches = laid.to_vec();
            patches[0].hunks.extend(plan.hunks.iter().cloned());
            patches
        });
        Some(Layout {
            plan,
            patches,
            first_hunk,
        })
    }

    /// The rows' reading of the opened lines, coloured from `colours` — or,
    /// with nothing opened while the read's side is still to come, of the
    /// places its openers will stand in.
    pub(super) fn opening<'a>(
        &'a self,
        colours: &'a HashMap<u32, LineColors>,
    ) -> Option<Opened<'a>> {
        match self.opened.as_deref() {
            Some(layout) => Some(Opened {
                plan: &layout.plan,
                first_hunk: layout.first_hunk,
                colours,
                awaiting: false,
            }),
            None if self.source_pending => Some(Opened {
                plan: &AWAITED,
                first_hunk: 0,
                colours,
                awaiting: true,
            }),
            None => None,
        }
    }

    /// How many lines the gap over hunk `hunk` (after the last hunk for a
    /// negative one) still hides, none where no gap stands there.
    pub(super) fn hidden_over(&self, hunk: i32) -> Option<i32> {
        let plan = &self.opened.as_deref()?.plan;
        let gap = match usize::try_from(hunk) {
            Ok(hunk) => plan.over(hunk),
            Err(_) => plan.tail(),
        };
        gap.map(|gap| i32::try_from(gap.hidden()).unwrap_or(i32::MAX))
    }

    /// Opens the gap over hunk `hunk` — the one after the last for a negative
    /// one — `way` (`down` / `up`), laying the lines in where they stand.
    /// Says whether any came in.
    pub(super) fn open_gap_at(&mut self, hunk: i32, way: &str) -> bool {
        let Some(way) = Way::of_word(way) else {
            crate::encode::unread_word("a way to open a gap", way);
            return false;
        };
        let Some(layout) = self.opened.clone() else {
            return false;
        };
        let gap = match usize::try_from(hunk) {
            Ok(hunk) => layout.plan.over(hunk),
            Err(_) => layout.plan.tail(),
        };
        let Some(before) = self.keys_on_screen() else {
            return false;
        };
        if !gap.is_some_and(|gap| gap.open(way, &mut self.revealed)) {
            return false;
        }
        self.lay_out_coloured(&before);
        true
    }

    /// Lays the rows out again over `before` (`lay_out_kept`), in the colours
    /// held: the read is the same, only what is open of it moved.
    fn lay_out_coloured(&mut self, before: &[u64]) {
        // Taken out: `lay_out` borrows all of `self`.
        let colors = std::mem::take(&mut self.shown_colors);
        self.lay_out(&colors, Some(before));
        self.shown_colors = colors;
    }

    /// A read is on screen: the side held goes where the read no longer
    /// agrees with it (`check_source`), and the read's own side is to come
    /// where something can be opened in it (`DiffMsg::Source` answers every
    /// such read).
    pub(super) fn read_came(&mut self, read: &[FilePatch]) {
        self.check_source(read);
        self.source_pending = reveal::opens(read);
    }

    /// Whether the openers and the opened lines on screen are all there is to
    /// come of them: the read's side has come and every ask for opened lines'
    /// colours has been answered (`DiffPane.diffSettled`).
    pub(super) fn gaps_settled(&self) -> bool {
        !self.source_pending && self.opened_pending == 0
    }

    /// What the feed hands the gaps: the read's side, and the colours of
    /// opened lines.
    pub(super) fn gap_came(&mut self, msg: DiffMsg) {
        match msg {
            DiffMsg::Source { target, source } => self.source_came(target, source),
            DiffMsg::OpenedColoured { source, lines, .. } => self.opened_coloured(&source, lines),
            _ => {}
        }
    }

    /// The read's side has come (`None` where it could not be read or says
    /// otherwise): it is taken where it says what the read on screen says, and
    /// the gaps' openers come in where they stand, as the rows of a re-read
    /// do. One with the text of the side held changes nothing — the rows are
    /// laid with it already, and its colours stand. One not taken, with
    /// nothing open, lays the rows again too: the footers that held the
    /// places of its openers go (`Opened::awaiting`).
    fn source_came(&mut self, target: DiffTarget, source: Option<Arc<Source>>) {
        let taken = source.is_some_and(|source| self.take_source(target, source));
        self.source_settled(taken);
    }

    /// The read on screen awaits no side any more, the one that came `taken`
    /// or none: the rows are laid again where it was, or where nothing is open
    /// and the places held for the openers go.
    fn source_settled(&mut self, taken: bool) {
        // The rows as laid while the side was awaited.
        let before = self.keys_on_screen();
        self.source_pending = false;
        if (taken || self.opened.is_none())
            && let Some(before) = before
        {
            self.lay_out_coloured(&before);
        }
    }

    /// A read that passed the one on screen came to nothing (`went_unread`):
    /// the side of the one on screen, dropped for it (`SessionEvent::DiffSource`
    /// answers only the read that is current), never comes, and the rows left
    /// stop waiting on it as on a side that could not be read.
    pub(super) fn source_given_up(&mut self) {
        if self.source_pending {
            self.source_settled(false);
        }
    }

    /// Takes `source` as the side of the read on screen where it agrees with
    /// it; says whether its text is new — the rows are to be laid again.
    pub(super) fn take_source(&mut self, target: DiffTarget, source: Arc<Source>) -> bool {
        let Some(read) = self.shown.as_deref() else {
            return false;
        };
        if !source.agrees(read) {
            return false;
        }
        self.source_target = Some(target);
        if self
            .source
            .as_ref()
            .is_some_and(|held| held.text() == source.text())
        {
            return false;
        }
        self.source = Some(source);
        self.opened_colours.clear();
        self.opened_asked.clear();
        true
    }

    /// Lets the side held go where a read no longer agrees with it: the gaps
    /// hide until the read's own side comes.
    pub(super) fn check_source(&mut self, read: &[FilePatch]) {
        if self.source.as_ref().is_some_and(|held| !held.agrees(read)) {
            self.drop_source();
        }
    }

    /// Nothing of the side held, nor of what was opened of another file.
    pub(super) fn forget_opened(&mut self) {
        self.drop_source();
        self.revealed = Default::default();
        self.opened = None;
        self.source_pending = false;
    }

    /// Lets the side go, and the asks out for its lines' colours with it: their
    /// answers are dropped as they come, and nothing waits on them.
    fn drop_source(&mut self) {
        self.source = None;
        self.source_target = None;
        self.opened_colours.clear();
        self.opened_asked.clear();
        self.opened_pending = 0;
    }

    /// Takes colours read for opened lines of `source` — one answer to one ask
    /// — and paints them where they are for the side held; those of one let go
    /// are dropped, and settle nothing: the asks counted are the side held's
    /// alone (`drop_source`).
    fn opened_coloured(&mut self, source: &Arc<Source>, lines: Vec<(u32, LineColors)>) {
        if !self
            .source
            .as_ref()
            .is_some_and(|held| Arc::ptr_eq(held, source))
        {
            return;
        }
        self.opened_pending = (self.opened_pending - 1).max(0);
        self.opened_colours.extend(lines);
        let colors = std::mem::take(&mut self.shown_colors);
        self.repaint_rows(&colors);
        self.shown_colors = colors;
    }

    /// Asks the colours of the opened lines on screen not asked yet.
    pub(super) fn ask_opened_colours(&mut self) {
        let (Some(layout), Some(source), Some(target)) = (
            self.opened.clone(),
            self.source.clone(),
            self.source_target.clone(),
        ) else {
            return;
        };
        let plan = &layout.plan;
        let lines: Vec<u32> = plan
            .hunks
            .iter()
            .enumerate()
            .flat_map(|(hunk, lines)| (0..lines.lines.len()).map(move |line| (hunk, line)))
            .filter_map(|(hunk, line)| plan.source_no(hunk, line))
            .filter(|no| !self.opened_asked.contains(no))
            .collect();
        if lines.is_empty() {
            return;
        }
        self.opened_asked.extend(lines.iter().copied());
        let asked =
            crate::hub::from_session(self.tab_id, |s| s.colour_opened(target, source, lines));
        if asked.is_some() {
            self.opened_pending += 1;
        }
    }
}
