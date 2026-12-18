//! GraphModel: the commit graph rows.

use std::sync::Arc;
use std::time::Instant;

use platitude_core::Oid;
use platitude_core::find::Query;
use platitude_core::session::{LogRow, RelaidRow, RowNode, Undrawn, Whose};
use qtbridge::{QListModel, QListModelBase, QModelItem, QObjectHolder, qobject};

use crate::encode::{Chips, Lanes, Listed, One, Optional};
use crate::hub::{Feed, GraphMsg};

use super::{impl_extend_notified, impl_notify_runs, push_run, qml_register};

mod find;
mod head;
mod item;
mod key;
mod marks;
mod provisional;
mod qobject;
mod relay;
mod stream;

use item::{
    CarriedRow, ChosenRow, ChosenRows, GraphRowItem, RemoteTip, SideColors, Tally, to_row_item,
};
pub(crate) use key::RowKey;
use marks::{Incoming, RowMark};

#[derive(Default)]
pub struct GraphModel {
    rows: Vec<GraphRowItem>,
    /// Per-row walk marks no delegate draws, in `rows` order (`marks.rs`).
    marks: Vec<RowMark>,
    /// The marks as the rows stood before this drain first rewrote them,
    /// `None` while it has not: what the page weighs a reread by
    /// (`rowNowOf`). Let go of as the next drain begins.
    prior: Option<Vec<RowMark>>,
    /// The parent ids the spans in `marks` point into, flattened.
    parent_oids: Vec<Oid>,
    /// Rows of other worktrees' uncommitted work, by row index — a
    /// handful, where the window is thousands.
    carried: std::collections::HashMap<usize, CarriedRow>,
    /// Bumped whenever `carried` is written. The delegate reads it beside
    /// its slot calls, which a rewritten map does not re-run — else a row
    /// spliced into a rebuilt graph keeps the answer for whatever stood at
    /// its index before.
    carried_revision: i32,
    /// The commits only a hidden branch reaches, which have no row: what the
    /// questions asked of the rows read ahead of them (`marks::asked_rows`).
    undrawn: Arc<Undrawn>,
    /// Moves as `undrawn` does. A menu standing follows it: a pass can read
    /// those commits anew and leave every row as it was.
    undrawn_revision: i32,
    /// The commits a shallow clone's history stops under, sorted, as the
    /// last walk to land read them (`SessionEvent::ShallowRead`): what a
    /// rewrite's menu row asks of a commit (`marks::shallow_of`). They
    /// move only with a fetch that deepens the clone, whose walk redraws
    /// the rows as well — no revision of their own.
    shallow: Arc<Vec<Oid>>,
    /// Every drawn commit by its id, in id order, for a binary search per
    /// ask (`marks::row_at`). Kept in step with `marks` at the same places.
    /// A row of uncommitted work names no object and is not in it.
    index: Vec<(Oid, u32)>,
    /// Rows a relaying took off the graph (`relay.rs`), by id: a refused
    /// delete lays them out again by id, and nothing else holds them. A
    /// handful: taken back by a walk that draws them again, let go of at a
    /// reset.
    set_aside: std::collections::HashMap<Oid, relay::SetAside>,
    /// Where HEAD stands, as the one record has it (`GraphMsg::Head`);
    /// `None` until reported. Read off the record, not the chips, which
    /// land a pass after the rows. A range question from HEAD takes the
    /// record's value from the asker (`rebaseRewritesPublished`), so the
    /// rows and the headline never answer for two HEADs in one frame.
    head_oid: Option<Oid>,
    /// The commit the stand-in is drawn for — HEAD where its row is
    /// drawn, else the last HEAD whose row was, until a pass lands
    /// (`head::settle_head`).
    pinned_oid: Option<Oid>,
    generation: u64,
    loading: bool,
    /// The keys of the chips to leave undrawn (`goneChips`). The rows go
    /// out by reference (`QListModel::get`), so the leaving-out happens
    /// where the chips are drawn.
    gone_chips: Vec<String>,
    row_total: i32,
    /// Commits the walk emitted — the truncation footer's number. Equals
    /// the window limit whenever `truncated`, where `row_total` drifts
    /// off it (the WIP row adds one, sifted stash parents subtract).
    walked_total: i32,
    max_lanes: i32,
    /// Whether this walk's first chunk has been timed — said in the log as
    /// `first_chunk_ms=`, which `cargo xtask perf` reads; a message laid out
    /// whole has no first chunk to time.
    first_chunk_timed: bool,
    /// How long the whole walk took — none until this walk has timed it. A
    /// pass laid out again in place keeps the walk's time (`relay`).
    total_ms: Option<u64>,
    truncated: bool,
    /// How many commits one press of the tail would add
    /// (`RepoSession::log_window_step`), read when a walk settles — the
    /// window it is a step of is the session's.
    window_step: i32,
    /// A press of the tail is out and the wider walk has not landed; the
    /// footer wears the wait (デザイン規約 §進行中・回数押しの定数).
    /// Cleared only by a settled walk (`settle_footer`), a restart
    /// (`start_walk`), a failed one (`fail_walk`) or the tab standing in
    /// another worktree (`restand`). A swap pass that panics leaves it up
    /// and the ring turning: `PassWatch` reports a swap pass to the tab
    /// (`Told::Operation`, its error row), not to this model. Not a lie,
    /// but clearing it needs a notice that reaches the graph.
    growing: bool,
    /// Completed stream passes (direct + replacements + reloads). QML
    /// watches this edge to re-resolve the selection by oid.
    finish_count: i32,
    /// Whether the rows this pass left hold this window's worktree row
    /// (`session::rows::wip_row`). Read against what the status says
    /// (`WorktreeModel.wipRowStands`): the opening walks before the first
    /// status, so the two disagreeing means the graph is one read behind.
    /// Settled with the footer, once the pass is whole.
    wip_row: bool,
    /// Model resets (streaming restarts only — in-place replacements do
    /// not reset). QML re-anchors the viewport only when this moves,
    /// because only a reset zeroes the scroll position.
    reset_count: i32,
    /// What the find bar is looking for, and how many rows answer it —
    /// held beside the rows so every pass that rebuilds them re-marks them.
    query: Option<Query>,
    match_count: i32,
    /// Whether a query is set, whatever it found — what dims the rows.
    searching: bool,
    /// Whether the query is hex too short to be read as an object name
    /// (`find::Query::short_of_an_oid`) — what the find bar's hint answers.
    short_of_an_oid: bool,
    /// Whether the newest row is one of the answers; the graph steps down
    /// from under the card for it (`GraphFind.findClears`). The worktree
    /// row never matches, so true also means a clean tree.
    first_matched: bool,
    /// Lanes running off the end of the window (`encode::tail_lanes`),
    /// drawn by the truncation footer.
    tail_geometry: Lanes,
    /// Whether the oldest loaded row is one of the answers: the footer's
    /// lanes carry on from that row's, so they start at its strength.
    tail_matched: bool,
    /// The loaded row the worktree stands on, and what its stand-in
    /// draws; -1 and empty outside the window (`head::settle_head`).
    head_row: i32,
    /// That row's commit — what the stand-in stands for, so what hangs off
    /// its chip goes when another commit takes the row (`GraphHeadPin`).
    head_row_oid: String,
    head_labels: Chips,
    head_subject: String,
    head_color: i32,
    head_lane: i32,
    head_avatar: i32,
    head_avatar_url: String,
    head_geometry: Lanes,
    /// Whether the search found that row — the stand-in dims with it, or
    /// the row would change its light as it scrolled off.
    head_matched: bool,
    /// The discard log's picked entry on the graph (`provisional.rs`): the
    /// rows it would bring back are its parts' tips and the commits only
    /// those tips reach, by id. Empty while nothing is picked.
    provisional: std::collections::HashSet<String>,
    /// The first part's tip: the row the entry lands on.
    provisional_tip: String,
    /// How each tip draws, by id: `uncommitted` for a copy of thrown-away
    /// work, `stash` for a dropped stash; a commit is not in it.
    provisional_looks: std::collections::HashMap<String, String>,
    provisional_on: bool,
    /// Where those rows stand: the first and the last, and the tip's own;
    /// -1 for none loaded.
    provisional_first: i32,
    provisional_last: i32,
    provisional_tip_row: i32,
    /// Bumped whenever the answers above may have moved under a row, for
    /// the reason `carried_revision` is.
    provisional_revision: i32,
    /// Whether the graph stands with the entry — the walk that took its
    /// tips landed, or none was needed (`GraphMsg::DiscardWalked`): a tip
    /// still undrawn then lies past the window, not past the walk.
    provisional_walked: bool,
    error: String,
    /// The walk stopped, so the rows drawn are not all of them. Apart from
    /// `error`: a walk that fell over has no git words, and the screen says
    /// it in its own (`BandStateCard`, rules-refs/app-ui.md「Rust に
    /// 文言を置かない」).
    failed: bool,
    /// Every row is drawn and out of date: the rebuild that would have
    /// replaced this graph did not land (`SessionEvent::LogStale`).
    /// `STALE GRAPH` stands for this and `failed` alike; the card's line
    /// says which.
    stale: bool,
    /// The walk that would bring this graph up to date has printed nothing
    /// for its silence budget and runs on (`SessionEvent::LogSilent`) —
    /// the third reason `STALE GRAPH` stands, and the one the card puts
    /// first: git is the reason.
    silent: bool,
    started_at: Option<Instant>,
    feed: Option<Arc<Feed<GraphMsg>>>,
    tab_id: i32,
}

impl QListModel for GraphModel {
    type Item = GraphRowItem;

    fn len(&self) -> usize {
        self.rows.len()
    }
    fn get(&self, index: usize) -> Option<&GraphRowItem> {
        self.rows.get(index)
    }
    fn set_unnotified(&mut self, index: usize, value: GraphRowItem) -> bool {
        match self.rows.get_mut(index) {
            Some(slot) => {
                *slot = value;
                true
            }
            None => false,
        }
    }
    fn reset_unnotified(&mut self) {
        self.rows.clear();
        self.clear_marks();
    }
}

impl_extend_notified!(GraphModel, rows, GraphRowItem);
impl_notify_runs!(GraphModel);

qml_register!(GraphModel, "GraphModel", singleton = false);
