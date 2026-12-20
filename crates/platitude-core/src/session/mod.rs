//! RepoSession: one open repository = one session (実装計画 §2).
//!
//! Owns all git activity for a repository on a tokio runtime; results go
//! to the UI through a [`SessionSink`].
//!
//! Reads run concurrently; writes go through one queue, since order is
//! part of the contract (実装計画 §2). What a write invalidated is read
//! again behind it — behind a failed one too, since a command that stops
//! halfway (a conflicted merge) has still changed the repository.
//!
//! One repository can have more than one session at a time — a tab closed
//! mid-write outlives its page, and the tab reopened over it is a second
//! session on the same index. The queue is the session's; the *order* it
//! serves in belongs to the worktree (`session::write_order`).

// This `use` block is the shared prelude of the sibling files: each child
// reads it through `use super::*`, so an import this file does not use
// itself still cannot be dropped.
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tokio_util::sync::CancellationToken;

use crate::branch::{self, CheckoutTarget};
use crate::commit::{self, CommitOptions};
use crate::conflict;
use crate::details::{self, CommitDetails, DiffTarget};
use crate::error::GitError;
use crate::footprint::{Footprint, Scope};
use crate::graph::{GraphBuilder, GraphRow, Segment};
use crate::identity;
use crate::integrate;
use crate::model::CommitMeta;
use crate::oid::Oid;
use crate::opstate::{self, OpState};
use crate::parse::diff::FilePatch;
use crate::parse::log::{LOG_FORMAT_ARG, LogParser};
use crate::patch::HunkSelect;
use crate::preview::{self, FilePreview};
use crate::process::{CommandEnd, GitCommand, GitExecutor, Kept, UnrecordedNo};
use crate::publish;
use crate::reachable;
use crate::rebase_plan;
use crate::refs::{self, HeadState, RefEntry, RefNamespace};
use crate::remote;
use crate::repo::RepoInfo;
use crate::report;
use crate::sequencer;
use crate::stage;
use crate::stash::{self, StashEntry};
use crate::status::{self, WorktreeStatus};
use crate::tag;

mod apply_forecast;
mod asks;
mod author;
mod auto_fetch;
mod build;
mod carried;
mod carried_apply;
mod chips;
mod details_read;
mod diff_reads;
mod discard_record;
mod eol;
mod event;
mod feed;
mod folders;
mod foretold;
mod graph_refresh;
mod head_reach;
mod heap;
mod hidden;
mod joins;
mod latest;
mod leaving;
mod lfs;
mod log;
mod model;
mod name_rules;
mod open;
mod ops_integrate;
mod ops_refs;
mod ops_remote;
mod ops_remote_tags;
mod ops_tree;
mod pace;
mod pacer;
mod page_reads;
mod pass_watch;
mod print;
mod published;
mod query;
mod read_flight;
mod refresh;
mod refresh_op;
mod relay;
mod remote_tags;
mod removals;
mod renames;
mod repo_session;
mod rows;
mod shallow;
mod shown;
mod shown_discard;
mod shown_hidden;
mod snapshot;
mod standing;
mod stash_landing;
mod stash_round;
mod state;
#[cfg(test)]
mod tests;
mod undrawn;
mod walk;
mod write;
mod write_order;
mod writes;

use asks::{Coalesce, Lap, Takeover, Turn};
pub use auto_fetch::OpenFetch;
pub use carried::{
    Carried, CarriedOutcome, CarriedPass, WORKTREES_INTERVAL_DEFAULT_SECS,
    WORKTREES_INTERVAL_MAX_SECS, WORKTREES_INTERVAL_MIN_SECS, worktrees_interval_secs,
};
pub use details_read::{DetailsOutcome, DetailsTask, SelectionRead};
use diff_reads::{DiffEpoch, Rereads};
pub use event::SessionEvent;
use feed::CommandFeed;
pub use feed::Recording;
use graph_refresh::GraphPasses;
pub use graph_refresh::{
    RefreshOutcome, RefreshTask, RemoteTagRefreshOutcome, RemoteTagRefreshTask,
};
pub use hidden::RuleBook;
use hidden::Showing;
pub use joins::same_path_key;
use latest::Latest;
use leaving::Leaving;
use model::Beside;
pub use model::{CommitNode, LabelKind, LogOptions, LogRow, RefLabel, RelaidRow, RowNode, Whose};
pub(crate) use model::{HeadMarks, LabelIndex};
pub use open::{DrawnGraph, FirstPass, OpenAt};
pub use pace::{
    OWN_CEILING, OWN_FLOOR, OWN_REST, PACE_MAX_SECS, PACE_MIN_SECS, PaceBounds, PaceSecs,
    WORKTREE_CEILING, WORKTREE_FLOOR, WorktreesPace,
};
use pass_watch::PassWatch;
pub use pass_watch::{PassHooks, PassStep};
use print::RowPrint;
use published::{PublishMarks, RemoteTips};
pub use query::DiffReadOutcome;
use read_flight::{ReadFlight, Stamp};
use relay::Walked;
pub use remote_tags::RemoteTagIndex;
pub use repo_session::{CloseError, RepoSession};
use shown::ShownNow;
pub use shown_discard::ShownDiscard;
pub use snapshot::{
    BranchItem, BranchUpstreamFacts, NameClash, RefsSnapshot, TagDrift, TagItem, TagMenuFacts,
};
use standing::{HeadHold, HeadOffer, HeadPublished, Standing};
pub use state::AutoFetchTicker;
use state::{
    Abandoned, AutoFetch, ConfigStamp, Derived, EndingContext, Footer, OpenFetchState, Operation,
    Reread, Shared, StashListings, StashRead, WorktreeRead, WriteRequest,
};
pub use undrawn::Undrawn;
/// The integration tests' mock of [`walk_silence`] (mry builds it into
/// debug builds only); the function is public so they can lock it.
#[cfg(debug_assertions)]
pub use walk::mock_walk_silence;
pub use walk::walk_silence;
use walk::{Building, WalkInputs};
/// The integration tests' mock of [`unread_ceiling`], as
/// [`mock_walk_silence`] is.
#[cfg(debug_assertions)]
pub use write::mock_unread_ceiling;
pub use write::unread_ceiling;
use write_order::WriteOrder;
pub use writes::{
    Accepted, ElsewhereWrite, FarTagWrite, HeadSeen, HistoryWrite, MoveSeen, NameWrite,
    RemoteWrite, Removed, StashWrite, TreeWrite, Write,
};

use crate::operation::{Lane, OperationId, OperationKind};

/// First chunk is small so the first paint happens as early as possible.
const FIRST_CHUNK_ROWS: usize = 512;
const CHUNK_ROWS: usize = 4096;

/// Longest auto-fetch interval, in minutes — past an hour the automatic
/// fetch has no point left. Applied through [`auto_fetch_minutes`].
pub const AUTO_FETCH_MAX_MINUTES: u32 = 60;

pub const AUTO_FETCH_DEFAULT_MINUTES: u32 = 1;

/// The interval that will actually run for a number a person asked for:
/// zero is off, and past the ceiling the ceiling is meant. The one place
/// it is applied — the settings screen and a hand-edited `settings.toml`
/// both come through here. Clamped, not refused as unusable: falling back
/// to the one-minute default would answer a `120` with a fetch 120 times
/// as often as asked.
#[must_use]
pub fn auto_fetch_minutes(minutes: u32) -> u32 {
    minutes.min(AUTO_FETCH_MAX_MINUTES)
}

/// Default cap on the graph window; bounds memory and stream time on 100k+
/// commit repositories.
///
/// Kept at this size although what a graph took for the rows it has shown
/// is not given back (it tops out at the rows seen, not the distance
/// scrolled): a reader who wants less lowers it in the settings, under
/// `COMMIT GRAPH`.
pub const DEFAULT_LOG_LIMIT: u32 = 2000;

/// Fewest commits a graph can be told to open with. The step a press adds
/// is a quarter of it ([`log_window_step`]), so any lower buys a graph
/// that has to be pressed before it says anything.
pub const MIN_LOG_LIMIT: u32 = 500;

/// The window that will actually open for a number a person asked for:
/// below the floor, the floor is meant. The one place the floor is
/// applied, as [`auto_fetch_minutes`] is for its ceiling.
///
/// No ceiling: the walk is nearly flat in the count (mostly fixed frontier
/// setup; ci/baseline/code-costs-windows-x64.md §git のプロセス代), so a
/// number typed on purpose is affordable. Budgets are measured at the
/// default: a larger window is a number the person typed. No window at all
/// is `None` and does not come through here.
#[must_use]
pub const fn log_limit(limit: u32) -> u32 {
    if limit < MIN_LOG_LIMIT {
        MIN_LOG_LIMIT
    } else {
        limit
    }
}

/// What one press of the graph's tail adds, for a window that opened at
/// `initial` commits: a quarter of it, so the step follows the setting
/// (`settings::Defaults::initial_commits`). A grown window keeps this
/// step: it is worked out from the opening size only.
#[must_use]
pub const fn log_window_step(initial: u32) -> u32 {
    if initial < 4 { 1 } else { initial / 4 }
}

/// One of the reads a write's settling waits for. The walk not landing is
/// what [`SessionEvent::WriteSettled`] names; the others keep the write
/// unsettled until a read lands ([`FollowUp::holds_the_write`]). The label is
/// the one the failure itself went out under ([`SessionEvent::OpFailed`]),
/// so the two name the same read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowUp {
    /// The working tree and the standing operation.
    Status,
    /// The refs listing, the snapshot and the chips.
    Refs,
    /// The graph rebuild, asked for by the write or by a read it made.
    Graph,
    Stashes,
    Worktrees,
    /// The author identity and signing configuration
    /// (`RepoSession::refresh_author`).
    Author,
}

impl FollowUp {
    /// Whether a write stays unsettled while this read behind it has not
    /// landed: the tree, the refs and the two listings, which the menus and
    /// the doors are decided from (`graph_refresh::Unseen`). The walk has a
    /// word of its own (`LogStale`, `RefreshOutcome::Silent`), and the
    /// identity decides nothing a write leaves.
    #[must_use]
    pub fn holds_the_write(self) -> bool {
        match self {
            Self::Status | Self::Refs | Self::Stashes | Self::Worktrees => true,
            Self::Graph | Self::Author => false,
        }
    }

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Refs => "refs",
            Self::Graph => "log",
            Self::Stashes => "stash",
            Self::Worktrees => "worktrees",
            Self::Author => "identity",
        }
    }
}

/// What a write invalidates once it succeeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterWrite {
    /// The index and the working tree, and nothing else: staging,
    /// unstaging, discarding, cleaning — so refs, stashes and worktrees
    /// are not read again (the refs listing grows with every ref the
    /// repository has). What it gives up: the write does not double as a
    /// poll for ref moves made outside this window.
    Tree,
    /// Refs and nothing else (a fetch): reads the refs first, and the
    /// status and the history only where they moved — the one status field
    /// such a write can move, `# branch.ab`, follows the upstream's
    /// remote-tracking ref (`joins::refs_keys`), and the walk reads nothing
    /// else a fetch writes. Saves a `git status -uall`, a read of the whole
    /// working tree, and a walk of the history on almost every auto-fetch tick
    /// (ci/baseline/code-costs-windows-x64.md §git のプロセス代). Nothing
    /// derived is dropped and no listing is read: a fetch reaches no config,
    /// attributes, stash or worktree.
    ///
    /// Only for a write that touches refs alone: the status event also
    /// carries the push marks and the merge tool, `git config` reads the
    /// refs key does not see.
    Refs,
    /// A worktree taken off the disk: the worktrees' listing, and what it
    /// asks for — the joins, and a walk where a worktree on no branch went
    /// (its commits are rows only the walk names) — with the refs read
    /// first and the tree only where they moved, as for [`Self::Refs`].
    Worktrees,
    /// Configuration a ref listing and a status carry (an upstream, a
    /// remote, the origin marks): those two read again, the history walked
    /// only where one of them moved, and no listing read. A remote removed
    /// takes its remote-tracking refs with it, which the refs read finds
    /// moved; the other config writes move no ref.
    Config,
    /// A name taken away — a branch or a tag, here or on a remote: the refs
    /// and the graph. Nothing else such a write reaches is read again: not
    /// the tree, the stashes or the worktrees (git refuses to delete a
    /// branch any worktree has out), nor what the config decides (a delete
    /// edits `branch.<name>.*` alone — [`RepoSession::own_config_rewrite`]).
    ///
    /// `status` where the name was what HEAD is measured against
    /// ([`RepoSession::measures_head`], asked as the write runs —
    /// [`RepoSession::owe_status`]): the status's `# branch.ab` and the
    /// push counts read that ref (`session_integration::delete_reads`).
    Name { status: bool },
    /// Working tree / index / stash only.
    Snapshots,
    /// History or refs moved, so the graph has to be rebuilt too.
    Graph,
}

impl AfterWrite {
    /// A name taken away that turned out, as it ran, to be what HEAD is
    /// measured against ([`RepoSession::owe_status`]); any other reads as
    /// it was.
    pub(super) fn with_status(self) -> Self {
        match self {
            Self::Name { .. } => Self::Name { status: true },
            other => other,
        }
    }
}

/// Receives session events; implementations must be non-blocking.
pub trait SessionSink: Send + Sync + 'static {
    fn event(&self, event: SessionEvent);
}

/// Takes a lock, poisoned or not. Every lock in the session guards plain
/// data that stays usable after a holder panicked, so the guard is
/// recovered.
pub(crate) fn relock<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match lock.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// One pending file whose change has something to say about line endings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EolMark {
    pub path: String,
    /// The whole statement, so the row says the same sentence the diff
    /// pane would.
    pub notice: crate::eol::Notice,
    /// The index side is the one with something to say — whether
    /// committing now takes the problem with it. Marked only on the
    /// working-tree side, it warns about the next `git add`.
    pub staged: bool,
}
