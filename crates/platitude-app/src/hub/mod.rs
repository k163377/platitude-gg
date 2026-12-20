//! Main-thread hub: tab registry, per-tab event feeds and the session sink.
//!
//! Background tasks push into `Feed` queues and wake the owning QML object
//! with a queued `drain` (`Wake`), which pulls on the main thread.

use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use platitude_core::details::DiffTarget;
use platitude_core::opstate::OpState;
use platitude_core::parse::diff::FilePatch;
use platitude_core::preview::FilePreview;
use platitude_core::process::{CommandEnd, GitExecutor};
use platitude_core::session::{
    DrawnGraph, FirstPass, LogRow, OpenAt, RefLabel, RefsSnapshot, RelaidRow, RepoSession,
    RuleBook, SessionEvent, SessionSink, Undrawn,
};
use platitude_core::settings::{Settings, State, Store};
use platitude_core::stash::StashEntry;
use platitude_core::status::WorktreeStatus;
use platitude_core::{OperationId, OperationKind};
use qtbridge::QmlObject;

mod ask;
mod feed;
mod hiding;
mod life;
mod msg;
mod prefs;
mod refusals;
mod saves;
mod sink;
mod tabs;
#[cfg(test)]
pub(crate) mod testkit;
#[cfg(test)]
mod tests;

pub(crate) use ask::gate_held;
pub use ask::{Gate, ask, ask_pressed, outs_of, prune_closed};
pub use feed::{Feed, Feeds, Wake, attach_feed, attached};
pub use hiding::{hiding_of, toggle_hiding};
pub use msg::{
    CarriedStatusMsg, CloneMsg, CommandMsg, DetailsMsg, DiffMsg, FOLDER_GONE, GraphMsg, HeadMsg,
    NOT_A_WORKTREE, OpProgressMsg, OpenMsg, PlanMsg, RefsMsg, StashList, StateMsg, StatusMsg,
    TabMsg, WorktreeList, own_status_bytes,
};
pub use prefs::AvatarUrls;
pub use refusals::{Refusals, refusals_of, worktree_opened, worktree_refused};
pub use tabs::{
    LetGo, branch_push_spec, diff_asked, diff_drawn, diff_parts, drawn_branches, drawn_reading,
    drawn_stop, drawn_tree, from_session, head_push_spec, listing_applied, refs_drawn, stage_ahead,
    stand_in, stand_let_go, stand_opened, stands_down, status_drawn, status_picture, stop_drawn,
    tree_drawn, tree_forgotten, with_session, worktrees_drawn,
};

/// The commit message typed into a tab and not committed yet — kept past
/// `Hub::release_tab` for the next page, since no repository can be asked
/// for it again. `amending` travels with it: an amend message put
/// back into a plain commit editor would make a second commit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    pub subject: String,
    pub body: String,
    pub amending: bool,
}

/// A draft as a tab files it (`Hub::hold_draft`).
#[derive(Debug, Default)]
struct FiledDraft {
    words: Draft,
    /// The commit these words went out with, by its write, where the page
    /// had not heard its answer as they were filed — git may have given it
    /// (`TabMsg::outliving_its_session`): its landing takes them
    /// (`Hub::commit_landed`).
    commit: Option<u64>,
}

struct Tab {
    /// `None` until the tab is first in front, and again after it leaves
    /// the front (`Hub::release_tab`): only a tab being shown pays for a
    /// session and its git.
    session: Option<Arc<RepoSession>>,
    /// Sessions this tab has opened, counting from one. Tells their
    /// command-log rows apart: each session numbers its invocations from
    /// one, and the log outlives it (`CommandMsg`).
    runs: u64,
    /// The graph on screen and the deletes keeping commits off it, carried
    /// from a session let go of to the one taking its place
    /// (`platitude_core::session::DrawnGraph`); `None` at every other
    /// moment.
    drawn: Option<DrawnGraph>,
    /// The worktree the tab stands in: what a session opens, and the
    /// key of `drafts`.
    path: PathBuf,
    /// The repository's own worktree, where a tab whose worktree will not
    /// open is stood back (`Hub::home_worktree`). Equal to `path` when there
    /// is nowhere further back to go, and where git would not say whose the
    /// worktree is as the tab was opened (`Hub::rehome_tab`).
    home: PathBuf,
    /// The same by git's listing, as the sidebar last drew it
    /// (`Hub::listed_home`).
    listed_home: Option<String>,
    feeds: Arc<Feeds>,
    /// The session's door into `feeds`, kept so a release or close can
    /// shut it (`BridgeSink::retired`): a write the close lets run on
    /// answers late, into feeds that outlive the session.
    sink: Option<Arc<sink::BridgeSink>>,
    /// Held across a release (see [`Draft`]), one per worktree this
    /// tab has stood in: a message is about what one worktree has staged.
    /// `Hub::restand_tab` leaves the map as it is — the reader comes back.
    drafts: HashMap<String, FiledDraft>,
    /// The rows a delete has taken off the screen and the write they wait
    /// on (`ops::StandIn`). Held here, not on the page: a write still out
    /// outlives the page drawing it, and the session it was asked of.
    stand_in: crate::ops::StandIn,
    /// The file rows a stage or unstage moved ahead of git, and the statuses
    /// each of the four readers has drawn (`ops::StageAhead`). Held here so
    /// each reader can ask as it draws, in a drain of its own. Reset with the
    /// session.
    stage_ahead: crate::ops::StageAhead,
    /// The writes out of this tab, each by its footprint (`ops::Outs`):
    /// one list, which every model's press puts its write on in the call
    /// that has it accepted (`hub::ask`), shared with the tab's model
    /// (`RepoTab::attach_feed`), which settles them.
    outs: std::rc::Rc<RefCell<crate::ops::Outs>>,
    /// What the tab's worktree read as it last drew it (`WorktreeModel`,
    /// `tree_drawn`): the HEAD the doors rely on
    /// (`platitude_core::doors::Head`), read here rather than off the page,
    /// which could pass whatever it read, and the whole reading a menu
    /// raised under a write out stands on (`RepoTab::hold_tree`).
    drawn_tree: crate::encode::TreeReading,
    /// The stopped operation as the worktree last drew it, or that none
    /// stands (`tabs::stop_drawn`): what a press git would have act on
    /// whatever stands holds its write to, read here as HEAD is.
    drawn_stop: platitude_core::integrate::StopSeen,
    /// What `drawn_tree` was as the page forgot the worktree it is leaving
    /// (`tree_forgotten`): the HEAD the writes still out there are read
    /// against as the tab stands in another (`Hub::restand_tab`). The page
    /// forgets before the hub lets the session go, and draws nothing then,
    /// so the hub keeps it until either; none once a reading is drawn again.
    left_tree: Option<platitude_core::offers::TreeStanding>,
    /// The stand the tab's page is in — stood in another worktree that has
    /// not answered for where it is ([`tabs::Stand`]); none while it is in
    /// none.
    stand: Option<tabs::Stand>,
    /// The asked writes of the sessions the page stood away from
    /// ([`tabs::LeftWrites`]).
    left_writes: tabs::LeftWrites,
    /// The worktrees that would not open when the tab was sent to them
    /// (`hub::refusals`).
    refusals: Refusals,
    /// The push of the branch HEAD is on, as the worktree drew it beside
    /// `drawn_tree`: what the toolbar's push sends by (`head_push_spec`).
    drawn_head_push: platitude_core::remote::HeadPush,
    /// The branches as the sidebar last drew them (`refs_drawn`): what a
    /// row's push sends by (`branch_push_spec`) and a branch's delete door
    /// reads its upstream off (`drawn_branches`). Only while a page draws
    /// them: let go with the session as the tab leaves the front
    /// (`Hub::release_tab`), its memory being what the release is for.
    drawn_branches: Arc<platitude_core::session::RefsSnapshot>,
}

/// A session let go of mid-write, and its write loop, which runs on
/// (`Hub::park_writes_of`).
struct Parked {
    /// Kept for the quit's way out, which gives its writes up too
    /// (`Hub::abandon_writes`).
    session: Arc<RepoSession>,
    write: tokio::task::JoinHandle<()>,
}

/// Application-wide state living on the Qt main thread.
pub struct Hub {
    runtime: Option<tokio::runtime::Runtime>,
    /// The git in force: the one the run started on (`resolve_git`) until
    /// another is chosen (`Hub::put_git_in_force`). Cloned into each session
    /// as it opens and each command as it is asked, so a change reaches what
    /// comes after it.
    executor: GitExecutor,
    /// The git a bare `git` names in this run (`process::path_git`), walked
    /// once at install whether or not the settings name another: the run
    /// falls back to it, and an empty box in the settings is it.
    path_git: PathBuf,
    tabs: HashMap<i32, Tab>,
    next_tab_id: i32,
    /// Write loops of sessions released or closed mid-write, which run on
    /// (`RepoSession::close`) — how the quit gate and the shutdown still
    /// see them. Pruned where read (`Hub::writes_settled`).
    parked_writes: Vec<Parked>,
    /// What each repository opened in this run keeps off its graph, by its
    /// own worktree as the state names one (`hub::hiding`).
    rule_books: HashMap<String, RuleBook>,
    /// Configuration writes asked for outside any session, held until git
    /// answers and seen by the quit gate and the shutdown like
    /// `parked_writes` (`hub::saves`).
    saves: saves::Saves,
    store: Store,
    settings: Settings,
    /// What the window looks like now, and what is on disk. The flush
    /// compares the two rather than keeping a dirty flag: the UI reports
    /// the whole layout on a timer, mostly unchanged.
    state: State,
    saved_state: State,
    /// Empty unless another process holds the settings files this one
    /// would have used; then their directory (and `store` is an empty one).
    held_elsewhere: String,
}

thread_local! {
    static HUB: RefCell<Option<Hub>> = const { RefCell::new(None) };
}
