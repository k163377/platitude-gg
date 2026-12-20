//! Opening a repository: the constructor and the background opening
//! sequence it starts.

use super::*;
use crate::repo;

/// What the opening's first graph pass does about whatever is already
/// drawn. Fixed at creation: the opening spawns that pass itself, so
/// flipping it later would race it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FirstPass {
    /// Nothing is on screen: stream in chunks, drawing the first rows as
    /// they arrive.
    #[default]
    Streamed,
    /// The consumer already shows this repository's graph, read from
    /// another worktree that shares its refs and objects
    /// (`Hub::restand_tab`): build off-screen and swap in whole, so the
    /// reader keeps their place.
    Swapped,
}

/// Where an opening is to stand.
#[derive(Debug, Clone)]
pub struct OpenAt {
    /// The folder.
    pub path: PathBuf,
    /// The repository's own worktree, as git listed it, where the consumer
    /// knows `path` for another worktree of that repository: the opening holds
    /// to it ([`GitError::NotAWorktree`]). `None` opens whatever stands at
    /// `path`.
    pub home: Option<PathBuf>,
}

/// The record of the graph a consumer is showing — the row prints, the
/// chips they wear and the pass number — moved from the session that drew
/// it to the one taking its place over the same consumer
/// ([`RepoSession::take_drawn_graph`], then `open_standing_in`). It
/// outlives the session because it is the consumer's state. Moved, since
/// the close throws it away: take it before `close()`. Without it the next
/// session calls every picture new and redraws. The rows are not in it:
/// the walk still runs. The new session's `log_gen` is seeded from its
/// number, never the other way (`Shared::generation`).
#[derive(Default)]
pub struct DrawnGraph {
    graph: Shared,
    /// The deletes keeping commits off it (`RepoSession::leaving_handed_on`).
    leaving: Vec<Leaving>,
}

/// What an opening is settled with, all decided before the first git
/// command is spawned.
struct Opening {
    recording: Recording,
    first_pass: FirstPass,
    drawn: Option<DrawnGraph>,
    rules: RuleBook,
}

impl RepoSession {
    /// Creates the session and starts opening `at` in the background.
    /// The command log keeps only what the user asks for
    /// ([`RepoSession::open_recording`] keeps the opening's own reads too).
    /// `pass_hooks` lets the outside into the graph passes ([`PassHooks`]);
    /// `None` for a session nobody drives. `rules` is the repository's book,
    /// one for all its sessions ([`RuleBook`]).
    pub fn open(
        executor: GitExecutor,
        runtime: tokio::runtime::Handle,
        at: OpenAt,
        sink: Arc<dyn SessionSink>,
        pass_hooks: Option<Arc<dyn PassHooks>>,
        rules: RuleBook,
    ) -> Arc<Self> {
        Self::open_recording(
            executor,
            runtime,
            at,
            sink,
            pass_hooks,
            rules,
            Recording::UserOnly,
        )
    }

    /// [`RepoSession::open`] for a consumer already showing this
    /// repository's graph from another worktree
    /// ([`FirstPass::Swapped`]); `drawn` comes from the session being
    /// closed ([`DrawnGraph`]).
    pub fn open_standing_in(
        executor: GitExecutor,
        runtime: tokio::runtime::Handle,
        at: OpenAt,
        sink: Arc<dyn SessionSink>,
        pass_hooks: Option<Arc<dyn PassHooks>>,
        rules: RuleBook,
        drawn: Option<DrawnGraph>,
    ) -> Arc<Self> {
        Self::open_as(
            executor,
            runtime,
            at,
            sink,
            pass_hooks,
            Opening {
                recording: Recording::UserOnly,
                first_pass: FirstPass::Swapped,
                drawn,
                rules,
            },
        )
    }

    /// Takes the record of the graph on screen out of this session, for
    /// the one taking its place ([`DrawnGraph`]), once `stop` — what keeps
    /// this session's messages from the consumer — has run under the lock
    /// every message numbering the graph is sent under (`run_direct_pass`,
    /// `run_swap_pass`, `relay_screen`). A message then either went before
    /// the stop, and is the consumer's to read, or never goes: the record
    /// is the last word the consumer was told, not one a message dropped at
    /// the stop had moved on. `stop` runs holding that lock, so it takes no
    /// lock of this session's and asks it nothing — a flag it flips is the
    /// whole of it. Call before `RepoSession::close`, which throws it away.
    ///
    /// The deletes still out go with it: their commits are off that graph,
    /// and git is at them past this session. The next one hears how each
    /// ends from the consumer ([`RepoSession::left_refused`],
    /// [`RepoSession::read_for`]).
    pub fn take_drawn_graph(&self, stop: impl FnOnce()) -> DrawnGraph {
        let mut shared = self.lock_shared();
        stop();
        DrawnGraph {
            graph: std::mem::take(&mut *shared),
            leaving: self.leaving_handed_on(),
        }
    }

    /// [`RepoSession::open`], with what the command log keeps fixed before
    /// the first git command is spawned (see [`Recording`]).
    pub fn open_recording(
        executor: GitExecutor,
        runtime: tokio::runtime::Handle,
        at: OpenAt,
        sink: Arc<dyn SessionSink>,
        pass_hooks: Option<Arc<dyn PassHooks>>,
        rules: RuleBook,
        recording: Recording,
    ) -> Arc<Self> {
        Self::open_as(
            executor,
            runtime,
            at,
            sink,
            pass_hooks,
            Opening {
                recording,
                first_pass: FirstPass::Streamed,
                drawn: None,
                rules,
            },
        )
    }

    /// The constructor the doors above share ([`Opening`]).
    fn open_as(
        executor: GitExecutor,
        runtime: tokio::runtime::Handle,
        at: OpenAt,
        sink: Arc<dyn SessionSink>,
        pass_hooks: Option<Arc<dyn PassHooks>>,
        opening: Opening,
    ) -> Arc<Self> {
        // The pass number comes with a kept graph: a counter starting over
        // would have this session's first pass refused as already seen
        // (`GraphModel::take_chunk`).
        let DrawnGraph { graph, leaving } = opening.drawn.unwrap_or_default();
        let passes = graph.generation;
        let (write_tx, write_rx) = tokio::sync::mpsc::unbounded_channel();
        let commands = Arc::new(CommandFeed::new(Arc::clone(&sink), opening.recording));
        let observer: Arc<dyn crate::process::CommandObserver> = Arc::clone(&commands) as _;
        // Every handle below counts into it (`RepoSession::stand_down`).
        let live = Arc::new(crate::process::Live::default());
        let executor = executor.counted(Arc::clone(&live));
        let watched = |kept: Kept| executor.observed(Arc::clone(&observer), kept);
        let session = Arc::new(Self {
            executor: watched(Kept::Unasked),
            exec_background: watched(Kept::Unasked).background(),
            exec_user: watched(Kept::Asked),
            // Nobody asked for these fetches, so they wait behind the
            // ones somebody did (`process::Priority::Background`).
            exec_unasked_fetch: watched(Kept::UnaskedUnlessItFails).background(),
            commands,
            live,
            runtime: runtime.clone(),
            sink,
            root_cancel: CancellationToken::new(),
            info: Mutex::new(None),
            shared: Arc::new(Mutex::new(graph)),
            log_options: Mutex::new(LogOptions::default()),
            rules: opening.rules.opened_on(),
            log_gen: AtomicU64::new(passes),
            diff_epoch: DiffEpoch::default(),
            rereads: Rereads::default(),
            last_diff: Mutex::new(None),
            lex_cache: Mutex::new(None),
            log_run: Arc::default(),
            latest: super::latest::LatestReads::default(),
            plan: super::ops_integrate::PlanReads::default(),
            write_running: Mutex::new(None),
            graph_passes: Arc::default(),
            pass_hooks,
            first_pass: opening.first_pass,
            graph_stale: std::sync::atomic::AtomicBool::new(false),
            graph_silent: std::sync::atomic::AtomicBool::new(false),
            standing: Standing::default(),
            merge_tool_wanted: std::sync::atomic::AtomicBool::new(false),
            shown_discard: Mutex::default(),
            authorship: Mutex::default(),
            carried_pane: super::carried::Pane::default(),
            folders: super::folders::Folders::default(),
            eol_baselines: Mutex::new(HashMap::new()),
            eol_normalises: Derived::default(),
            remotes: Derived::default(),
            eol_marks: Mutex::new(Arc::new(Vec::new())),
            eol_marks_stale: std::sync::atomic::AtomicBool::new(true),
            lfs_held: Mutex::default(),
            lfs_unsettled: std::sync::atomic::AtomicBool::new(false),
            lfs_runs: Derived::default(),
            status_key: Mutex::new(None),
            status_told: Mutex::default(),
            refs_key: Mutex::new(None),
            join_key: Mutex::new(None),
            last_snapshot: Mutex::new(None),
            asked_writes: std::sync::atomic::AtomicUsize::new(0),
            asked_writes_failed: std::sync::atomic::AtomicU64::new(0),
            abandoned: Mutex::default(),
            write_join: Mutex::new(None),
            poll_gate: Coalesce::default(),
            unseen: Mutex::new(Vec::new()),
            carried_pass: Coalesce::default(),
            other_worktrees: super::carried::OtherWorktrees::default(),
            pacing: super::pacer::Pacing::default(),
            refs_read: ReadFlight::default(),
            status_read: ReadFlight::default(),
            stash_read: ReadFlight::default(),
            stash_listings: Mutex::new(StashListings::default()),
            worktrees_read: ReadFlight::default(),
            author_read: ReadFlight::default(),
            write_tx,
            write_order: Mutex::new(None),
            accepting: Mutex::new(()),
            unread: super::write::Unread::default(),
            status_owed: std::sync::atomic::AtomicBool::new(false),
            page_owed: Mutex::default(),
            leaving: Mutex::new(leaving),
            walk_landed: std::sync::atomic::AtomicU64::new(0),
            released: std::sync::atomic::AtomicBool::new(false),
            network_timeout: Mutex::new(remote::DEFAULT_NETWORK_TIMEOUT),
            config_stamp: Mutex::new(None),
            remote_tags_heard: Mutex::default(),
            remote_tag_gen: AtomicU64::new(0),
            worktree_holders: Mutex::new(Arc::new(super::joins::WorktreeHolders::default())),
            worktrees_listed: Mutex::new(Arc::new(Vec::new())),
            worktree_heads: Mutex::new(Arc::new(std::collections::HashMap::new())),
            worktree_gen: AtomicU64::new(0),
            remote_tags_slot: super::auto_fetch::RemoteTagSlot::default(),
            head_reach: super::head_reach::HeadReach::default(),
            merge_tools_slot: Arc::new(tokio::sync::Semaphore::new(1)),
            auto_fetch: Mutex::new(None),
            auto_fetch_interval: Mutex::new(None),
            auto_fetch_slot: Arc::new(tokio::sync::Semaphore::new(1)),
            open_fetch: Mutex::new(OpenFetchState::Unasked),
            opened: tokio::sync::watch::channel(false).0,
        });
        // Kept for the shutdown to join (`RepoSession::take_write_join`).
        let write_loop = runtime.spawn(Arc::clone(&session).write_loop(write_rx));
        *relock(&session.write_join) = Some(write_loop);

        runtime.spawn(settle(Arc::clone(&session), at));
        session
    }
}

/// The opening itself, ending on every road — the cancelled one included —
/// with the word that the opening is over. That word is a completion
/// boundary: before it, `workdir()` answering `None` means *not yet*;
/// after it, *never* (`RepoSession::workdir_when_open`). Behind it goes the
/// read asked for while there was nothing to read.
async fn settle(s: Arc<RepoSession>, at: OpenAt) {
    let cancel = s.root_cancel.clone();
    let opened = match &at.home {
        Some(home) => repo::open_worktree_of(&s.executor, home, &at.path, &cancel).await,
        None => repo::open(&s.executor, &at.path, &cancel).await,
    };
    match opened {
        Ok(info) => {
            let workdir = info.workdir.clone();
            s.set_info(info.clone());
            // Before the event that lets a write be asked for: a write
            // accepted before the order is installed would take no place
            // in it (`session::write_order`).
            s.join_write_order(&info);
            // Before the event too: the page told it is open may pace its
            // reads at once, and the opening's read must count as the first.
            s.paced_from_the_opening();
            s.sink.event(SessionEvent::Opened { info });
            // First, so the UI can ask for a missing identity before the
            // first commit fails on it.
            s.refresh_author();
            // The one place the two openings differ ([`FirstPass`]).
            match s.first_pass {
                FirstPass::Streamed => s.restart_log(),
                FirstPass::Swapped => s.refresh_log(),
            }
            s.refresh_opening();
            // The fetch decision is spawned beside the reads, not awaited
            // before them: the reads first, the fetch beside them (user
            // decision — ask before changing). The decision reads the
            // remote list, so awaited here it would put a process or two
            // ahead of the graph's own reads (`RepoSession::fetch_on_open`).
            let opening = Arc::clone(&s);
            s.runtime.spawn(async move {
                let fetching = opening.take_open_fetch(&workdir).await;
                // A fetch reads the remotes' tags on its way out, so only
                // an opening without one asks. Asked here, not by
                // `set_auto_fetch` (whose interval grants the permission):
                // that runs before there is a workdir.
                if !fetching {
                    opening.catch_up_remote_tags();
                }
            });
        }
        Err(error) => {
            if !error.is_cancelled() {
                s.sink.event(SessionEvent::OpenFailed {
                    path: at.path,
                    error,
                });
            }
        }
    }
    publish_opened(&s.opened);
    s.take_the_read_owed();
}

/// Says the opening is over — to whoever asks, now or later.
///
/// Not `send`: a `watch` sender with no receivers refuses the send and
/// keeps the old value, and this channel has a receiver only while a read
/// is inside [`RepoSession::workdir_when_open`] — so a later read would
/// wait for a word already said.
fn publish_opened(opened: &tokio::sync::watch::Sender<bool>) {
    opened.send_replace(true);
}

#[cfg(test)]
mod tests {
    /// Pins `send_replace`: with nothing subscribed, `send` keeps the old
    /// value, and every road out of an opening can get here with no reader.
    #[test]
    fn a_completion_nobody_waited_for_is_still_kept() {
        let opened = tokio::sync::watch::channel(false).0;
        super::publish_opened(&opened);
        assert!(
            *opened.subscribe().borrow(),
            "the opening settled, and a reader that came afterwards was told it had not"
        );
    }
}
