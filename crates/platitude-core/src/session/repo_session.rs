//! The session handle itself: what one open repository holds, and what
//! it cancels on the way out (the opening sequence is [`super::open`]).
//!
//! Named `repo_session`, not `repo`: a child module `session::repo` would
//! clash with `crate::repo`.

use super::*;

/// Whom a read is for, which says how its failure is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reader {
    /// Somebody asked for it: each failure is told ([`RepoSession::fail`]).
    Asked,
    /// The session keeps it up behind what the page shows: a failure that
    /// goes on is told once ([`RepoSession::fail_unasked`]).
    Nobody,
}

pub struct RepoSession {
    /// Reads and refreshes: recorded in the command log only while
    /// background recording is on.
    pub(super) executor: GitExecutor,
    /// The reads nobody is waiting on — the other worktrees' status, the
    /// walk behind a chip, the remote tags — served last and kept out of
    /// the click's reserve (`process::Priority::Background`); off the log
    /// like `executor`. The poll's reads stay on `executor`: the front
    /// page is what somebody is looking at.
    pub(super) exec_background: GitExecutor,
    /// The queue's handle: everything run through it is something the
    /// user asked for, and is always recorded.
    pub(super) exec_user: GitExecutor,
    /// The fetches nobody asked for (the interval's, the opening's and the
    /// one behind a refused push). Off the log unless git says no, so the
    /// panel a failure raises holds the command that raised it
    /// (デザイン規約 §git が言ったことを読む場所).
    pub(super) exec_unasked_fetch: GitExecutor,
    pub(super) commands: Arc<CommandFeed>,
    /// The git runs the four handles above have going, counted from the
    /// spawn to the run's end (`process::family`) — what [`Self::stand_down`]
    /// and [`Self::close_and_wait`] wait out.
    pub(super) live: Arc<crate::process::Live>,
    pub(super) runtime: tokio::runtime::Handle,
    pub(super) sink: Arc<dyn SessionSink>,
    /// Cancelled when the session closes; the reads and the fetches nobody
    /// asked for derive from it. A write asked for does not: a local one runs
    /// on a token nothing cancels ([`Lane::Local`]), a network one on the
    /// give-up's ([`Lane::Remote`], `Abandoned::token`).
    pub(super) root_cancel: CancellationToken,
    pub(super) info: Mutex<Option<RepoInfo>>,
    pub(super) shared: Arc<Mutex<Shared>>,
    pub(super) log_options: Mutex<LogOptions>,
    /// What the graph leaves out ([`crate::hiding`]; `session::hidden`).
    pub(super) rules: RuleBook,
    /// Numbers installs, for ordering only; ownership is `log_run`'s
    /// (`RepoSession::take_pass`).
    pub(super) log_gen: AtomicU64,
    /// The pass that owns the graph — the one decider of who owns it, in
    /// call order — and where the next pass starts from.
    pub(super) log_run: Arc<Takeover>,
    /// The latest reads, one gate each.
    pub(super) latest: super::latest::LatestReads,
    /// The interactive-rebase plan's reads: its rows and what the refs say
    /// about its range (`ask_rebase_plan`, `check_plan_refs`).
    pub(super) plan: super::ops_integrate::PlanReads,
    /// The write the queue is serving, from before git runs it until the
    /// reads behind its burst have published — the next write of the burst
    /// taking its place with no gap; `None` between bursts (`session::write`).
    /// Read by the poll, which stays out mid-operation unless the write replays
    /// ([`OperationKind::replays_history`]), and by a task under the queue
    /// that has to say which write it is (`note_landing`).
    pub(super) write_running: Mutex<Option<Operation>>,
    /// The graph passes that could still walk, whether or not the stream
    /// is still theirs (see [`GraphPasses`]).
    pub(super) graph_passes: Arc<GraphPasses>,
    /// What the outside was let into the graph passes with when this
    /// session was opened ([`PassHooks`]) — `None` in the application as
    /// shipped.
    pub(super) pass_hooks: Option<Arc<dyn PassHooks>>,
    /// What this session's opening does about a graph already on screen
    /// ([`FirstPass`]) — read once, by the opening itself.
    pub(super) first_pass: FirstPass,
    /// Whether the graph on screen has been left behind the repository: a
    /// rebuild that would have replaced it did not land.
    ///
    /// Held because the consumer is told only on the turn
    /// ([`SessionEvent::LogStale`]), so a quiet pass can say "current
    /// again" without every quiet pass saying something.
    pub(super) graph_stale: std::sync::atomic::AtomicBool,
    /// Whether the graph's walk has gone silent and no pass has answered
    /// since ([`SessionEvent::LogSilent`]) — held for the same reason.
    pub(super) graph_silent: std::sync::atomic::AtomicBool,
    /// The current diff read's generation, checked before a read hands
    /// anything over. Claiming it cancels the previous read's git.
    ///
    /// A passed read hands over nothing, its rows included: the
    /// fingerprint riding with them is what the next partial stage is
    /// refused against (`stage::refusal::verify_fingerprint`), so an older
    /// read landing last leaves the pane unable to stage (`publish_diff`).
    pub(super) diff_epoch: DiffEpoch,
    /// The re-reads of the pane's diff that are out, by file: a tick or a
    /// focus asking while one is out shares the one after it
    /// ([`RepoSession::refresh_diff`]).
    pub(super) rereads: Rereads,
    /// The diff last published and the fingerprint of the bytes it was
    /// read from — what [`RepoSession::refresh_diff`] compares against, so
    /// a poll tick over an untouched file sends nothing.
    ///
    /// One slot, because one pane asks; a read for another target reads as
    /// "not the one held" and publishes. The worktree is part of the
    /// key: the same path in another worktree is another file
    /// (`RepoSession::load_carried_diff`).
    ///
    /// Written where the event goes out: a fingerprint the pane never
    /// received would leave it stale for as long as the file stayed so.
    pub(super) last_diff: Mutex<Option<(PathBuf, DiffTarget, u64)>>,
    /// Lexer states down the file the last diff's colours were read against
    /// (`highlight::LexCache`), so the re-read after a partial stage starts
    /// near its hunks. Self-invalidating by the source text's hash.
    pub(super) lex_cache: Mutex<Option<crate::highlight::LexCache>>,
    /// Where the repository stands, as the reads left it — HEAD and what
    /// derives from it, the dirty tree, the merge's sides, the merge tool
    /// and the push counts; the one record of each. Its stamps keep a read
    /// that looked before a write from overwriting the write's own read
    /// (`session::standing`).
    pub(super) standing: Standing,
    /// Set by [`RepoSession::ask_merge_tool`] to have the next status read
    /// name the merge tool even with nothing conflicted. Cleared by that
    /// read, so the common case does not pay the spawns on every poll.
    pub(super) merge_tool_wanted: std::sync::atomic::AtomicBool,
    /// The discard log's picked entry, put on the graph beyond what the refs
    /// draw (`session::shown_discard`); `None` while nothing is picked.
    pub(super) shown_discard: Mutex<Option<Arc<ShownDiscard>>>,
    /// What the reads of who a commit is by keep between them
    /// (`session::author`).
    pub(super) authorship: Mutex<super::author::Authorship>,
    /// Which other worktree the read-only pane stands on, and which reading of
    /// it the pane holds (`carried::Pane`).
    pub(super) carried_pane: super::carried::Pane,
    /// The folders the pane's reads stand in, kept apart from a move and a
    /// removal of one (`session::folders`).
    pub(super) folders: super::folders::Folders,
    /// Line-ending baselines already sampled, keyed by (directory,
    /// extension) — what a house style is scoped to.
    ///
    /// `None` is a cached "unknown": it cost the same reads as knowing.
    /// Emptied by a write that reaches the tree or the history and when refs
    /// move, since either can bring a new `.gitattributes` or new neighbours
    /// (a fetch, a config write, a delete or a worktree taken away cannot).
    pub(super) eol_baselines: Mutex<HashMap<(String, String), Option<crate::eol::Baseline>>>,
    /// Whether git normalises line endings here (`core.autocrlf`).
    pub(super) eol_normalises: Derived<bool>,
    /// What remotes are configured, and which of them a push goes to —
    /// cached, since only a write moves them. One cell because one file
    /// holds both and one stat of it drops both.
    pub(super) remotes: Derived<remote::Remotes>,
    /// How the config file looked when what is read out of it was last
    /// read (see [`RepoSession::forget_what_the_config_decides`]). `None`
    /// until the first look.
    pub(super) config_stamp: Mutex<Option<ConfigStamp>>,
    /// Pending paths whose change has something to say about line endings,
    /// repeated by every status read until something asks for them again.
    pub(super) eol_marks: Mutex<Arc<Vec<EolMark>>>,
    /// Set when the marks are worth re-reading whatever status says: a
    /// write landed, HEAD moved, a read behind them failed, or the tab has
    /// only just opened.
    pub(super) eol_marks_stale: std::sync::atomic::AtomicBool,
    /// What Git LFS asks of the pending files where git cannot run it,
    /// repeated by every status read until it is read again
    /// (`RepoSession::lfs_needs`).
    pub(super) lfs_held: Mutex<super::lfs::LfsNeeds>,
    /// Set when that reading could not be had, so the next tick reads again.
    pub(super) lfs_unsettled: std::sync::atomic::AtomicBool,
    /// Whether git runs Git LFS here — kept once it does, dropped when it
    /// does not, so only a yes saves the next asking.
    pub(super) lfs_runs: Derived<bool>,
    /// Fingerprint of the last status read, so a tick that finds the same
    /// files in the same states reads no diffs at all.
    pub(super) status_key: Mutex<Option<u64>>,
    /// The status told last, and the lock every status is told under — a
    /// read's, and the one a commit leaves, worked out at git's answer
    /// (`session::foretold`).
    pub(super) status_told: Mutex<super::foretold::StatusTold>,
    /// Fingerprint of the last refs read (see `joins::refs_keys`), so a
    /// refresh can tell an external commit / fetch / switch from a quiet
    /// re-read.
    /// `None` until the first read: opening already streams the graph, and
    /// that read holds HEAD alone against it (`RepoSession::publish_refs`).
    pub(super) refs_key: Mutex<Option<u64>>,
    /// The same for everything the joins read, which is more than the
    /// listing: `refs_key` moving means the history is walked again, this
    /// moving means only that the snapshot and the chips are rebuilt.
    pub(super) join_key: Mutex<Option<u64>>,
    /// The snapshot last published. A read that finds nothing moved hands
    /// this one out again, so the sidebar can tell "the same" by pointer
    /// instead of rebuilding every section on the Qt thread.
    pub(super) last_snapshot: Mutex<Option<Arc<RefsSnapshot>>>,
    /// Writes somebody asked for, handed to the queue, whose git has not
    /// answered yet — the ones a close lets run out ([`Lane::Local`],
    /// [`Lane::Remote`]; an unasked fetch dies with the close); the reads
    /// behind them are not counted (`write::git_answered`). What the
    /// application's quit gate reads: zero on every open session is the
    /// moment the window may go.
    pub(super) asked_writes: std::sync::atomic::AtomicUsize,
    /// How many asked writes git answered with a failure — a refusal, an
    /// error, a timeout; not one given up on ([`RepoSession::abandon_asked_writes`]).
    pub(super) asked_writes_failed: std::sync::atomic::AtomicU64,
    /// The asked writes given up on ([`RepoSession::abandon_asked_writes`]).
    pub(super) abandoned: Mutex<Abandoned>,
    /// The write loop's own task. Handed to the application on the way
    /// out ([`RepoSession::take_write_join`]): dropping the runtime drops
    /// the loop mid-write, and `kill_on_drop` then ends git itself — so a
    /// shutdown joins this first.
    pub(super) write_join: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// One poll at a time: a clock tick that arrives while the previous
    /// one is still reading is dropped (a chance ask —
    /// [`Coalesce::try_turn`]); a write's news is owed
    /// ([`RepoSession::read_again`]), because a refused tick comes round
    /// again and that news does not.
    ///
    /// The one serialisation of a session's polls, on purpose: a slow
    /// repository stretches its own interval. Not a thread per tab — the
    /// polls are already tasks on the multi-thread runtime.
    pub(super) poll_gate: Coalesce,
    /// The writes git has answered whose result is not on screen yet, in the
    /// order they came ([`super::graph_refresh::Unseen`]): the next poll to
    /// start takes them, and says each once its reads have landed.
    pub(super) unseen: Mutex<Vec<super::graph_refresh::Unseen>>,
    /// One read of the other worktrees at a time — one worktree's, or a
    /// pass over all of them. A pass asked for while one runs is owed to
    /// it; a paced read is a chance ask, its pace planning it again.
    pub(super) carried_pass: Coalesce,
    /// Whether the other worktrees are read at all (`set_worktrees_pace` — the
    /// settings' "off", which holds for the page's pace and an opening
    /// alike), which there are, what their reads left and the read in
    /// flight, under one lock (`carried::OtherWorktrees`).
    pub(super) other_worktrees: super::carried::OtherWorktrees,
    /// When this tree and the other worktrees are read while the page is on
    /// screen (`session::pacer`).
    pub(super) pacing: super::pacer::Pacing,
    /// One pass in flight per snapshot, for the reads asked for from more
    /// than one place at once ([`ReadFlight`]).
    ///
    /// Every way in passes it: a refresh, the poll and a write's settling
    /// all go through `read_refs` / `read_status`. Not `poll_gate` or
    /// `write_running`, which guard other things: the poll passes a
    /// replaying write on purpose, and a manual refresh and
    /// `ask_merge_tool` meet neither.
    pub(super) refs_read: ReadFlight<Reread>,
    pub(super) status_read: ReadFlight<Reread>,
    pub(super) stash_read: ReadFlight<StashRead>,
    /// The stash listings so far, for whether one moved and whether a
    /// list handed on is still the newest (`RepoSession::stashes_standing`).
    pub(super) stash_listings: Mutex<StashListings>,
    pub(super) worktrees_read: ReadFlight<WorktreeRead>,
    /// The author configuration's reads, answering with the reads that
    /// did not land (`RepoSession::refresh_author`).
    pub(super) author_read: ReadFlight<Vec<FollowUp>>,
    /// Submission end of the write queue (`session::write`).
    pub(super) write_tx: tokio::sync::mpsc::UnboundedSender<WriteRequest>,
    /// The order this worktree's local writes run in, shared with
    /// every other session on the same tree (`session::write_order`).
    /// `None` until the repository is open.
    pub(super) write_order: Mutex<Option<Arc<WriteOrder>>>,
    /// Held while a write takes its place in that order and goes into the
    /// queue above, so the two can never disagree about which write came
    /// first (`RepoSession::submit`'s acceptance says what disagreeing would
    /// cost).
    /// Nothing else about a write is under it.
    pub(super) accepting: Mutex<()>,
    /// What the queue has still to read behind the writes git has answered
    /// (`session::write`).
    pub(super) unread: super::write::Unread,
    /// The write running now owes the status a read behind it
    /// ([`RepoSession::owe_status`]); taken down as its answer is read.
    pub(super) status_owed: std::sync::atomic::AtomicBool,
    /// The reads the write running now leaves for its page
    /// ([`RepoSession::owe_page`]); taken as git has answered it.
    pub(super) page_owed: Mutex<Vec<super::page_reads::PageRead>>,
    /// The deletes out now, whose commits the graph stands in for
    /// (`session::leaving`): this session's own, and those the session it
    /// took the place of handed on with the graph (`DrawnGraph`). Taken
    /// after the graph's lock where both are held.
    pub(super) leaving: Mutex<Vec<Leaving>>,
    /// The newest ask whose walk landed ([`RepoSession::leaving_walked`]),
    /// zero before the first. Written under `leaving`'s lock, and read there
    /// where a delete is judged by it.
    pub(super) walk_landed: std::sync::atomic::AtomicU64,
    /// Set by the close, before it gives anything back
    /// ([`RepoSession::keeps_what_it_reads`]). Reads already in flight
    /// answer after it, and what they answer with is dropped.
    pub(super) released: std::sync::atomic::AtomicBool,
    /// Time budget for fetch / push. Persisted as the settings key
    /// `network_timeout_secs`; only the settings dialog's input field is
    /// missing (実装計画 §7).
    pub(super) network_timeout: Mutex<std::time::Duration>,
    /// What the remotes last advertised under `refs/tags/`, merged into
    /// the shape the joins read, and which of them have said. Empty until a
    /// fetch has been through: asking costs the network, so it rides the one
    /// command the user already meant to spend it on.
    pub(super) remote_tags_heard: Mutex<super::remote_tags::HeardTags>,
    /// Bumped whenever those became different readings, so the join key can
    /// cover them without walking the entries.
    pub(super) remote_tag_gen: AtomicU64,
    /// The branches other worktrees have checked out, as the last
    /// worktree read left them. Read by the ref joins so the sidebar rows
    /// and the graph chips get one answer between them; shared as the tag
    /// index is.
    pub(super) worktree_holders: Mutex<Arc<super::joins::WorktreeHolders>>,
    /// The worktree listing as git last gave it, before the removals under
    /// way were left out: what the holders are noted from again when a
    /// removal is asked for (`TreeWrite::RemoveWorktree`).
    pub(super) worktrees_listed: Mutex<Arc<Vec<crate::worktrees::WorktreeEntry>>>,
    /// Where each other worktree's HEAD stood when the listing last
    /// named it, by the key its path is compared on (`joins::same_path_key`).
    ///
    /// The listing runs on the page's tick and learns that a worktree has
    /// committed long before that worktree's own `status` reading does
    /// (`session::carried`); a row drawn from the older reading would
    /// stand on a commit the worktree has left (`relay::Standing`). So this
    /// tree's poll reads the listing beside refs and status and walks once,
    /// after all three (`poll_reads`): a walk ahead of the listing draws
    /// from the old one and misses that a reading is behind. Nets:
    /// `session_integration/paced.rs` and `carried_moved.rs` (no pass after
    /// a move draws the worktree on the commit it left).
    ///
    /// Kept apart from [`Self::worktree_holders`], which decides whether
    /// the refs are read and the graph walked again: folded in there, every
    /// commit in a neighbouring worktree would spend a full refs listing to say
    /// nothing (`joins::note_worktree_holders`).
    pub(super) worktree_heads: Mutex<Arc<std::collections::HashMap<String, Oid>>>,
    /// Bumped when the worktree holders became a different set: taking or
    /// giving back a worktree moves no ref, so nothing else in the join
    /// key would notice.
    pub(super) worktree_gen: AtomicU64,
    /// One permit for the background remote-tags read, so a second
    /// permission-granting call cannot stack another on top of it — and
    /// the word that it was let go, for the asks that call stacked
    /// nothing for (`auto_fetch::RemoteTagSlot`).
    pub(super) remote_tags_slot: super::auto_fetch::RemoteTagSlot,
    /// The one reachability walk at a time, and the setting it reads.
    pub(super) head_reach: super::head_reach::HeadReach,
    /// One merge-tool candidate read at a time: opening settings twice in
    /// a row starts one slow `mergetool --tool-help`
    /// (ci/baseline/code-costs-windows-x64.md). A once ask that shares the
    /// read under way (`session::asks`): the second ask is answered by the
    /// first's event, which is what puts the screen's combo down.
    pub(super) merge_tools_slot: Arc<tokio::sync::Semaphore>,
    /// The running auto-fetch timer, if any.
    pub(super) auto_fetch: Mutex<Option<AutoFetch>>,
    /// The interval the timer was last *asked* for, kept while it is
    /// suspended so there is something to put back.
    pub(super) auto_fetch_interval: Mutex<Option<std::time::Duration>>,
    /// One permit: an auto fetch that is still queued or running holds it,
    /// so a tick that arrives meanwhile is skipped. A permit moved into a
    /// dropped request is released with it.
    pub(super) auto_fetch_slot: Arc<tokio::sync::Semaphore>,
    /// Where the opening's own fetch stands (see [`OpenFetchState`]).
    pub(super) open_fetch: Mutex<OpenFetchState>,
    /// The opening's completion boundary: true once the open has settled,
    /// with a working tree or without one — what tells `workdir()`'s
    /// *not yet* from *never* ([`RepoSession::workdir_when_open`],
    /// [`RepoSession::still_opening`]).
    pub(super) opened: tokio::sync::watch::Sender<bool>,
}

/// What kept [`RepoSession::close_and_wait`] from answering that the
/// session's runs have ended cleanly: the write loop's own end, runs let go
/// with their end not told, or both.
#[derive(Debug, thiserror::Error)]
#[error("the session did not end cleanly (write loop: {write_loop:?}; {untold:?})")]
pub struct CloseError {
    pub write_loop: Option<tokio::task::JoinError>,
    pub untold: Option<crate::process::UntoldEnds>,
}

impl RepoSession {
    /// Workdir of the opened repository (None until `Opened`).
    pub fn workdir(&self) -> Option<PathBuf> {
        self.lock_info().as_ref().map(|i| i.workdir.clone())
    }

    /// The working tree, waiting out an opening that has not settled;
    /// `None` only once it settled with none (it failed, or the session is
    /// going away) — an answer the caller can publish.
    ///
    /// For the reads a screen marks itself loading for: asked inside the
    /// opening, a read that gave up on [`Self::workdir`]'s `None` would
    /// leave the indicator turning with nothing to put it down.
    /// Best-effort reads keep using `workdir` and give up; a poll or a
    /// later click asks again (`auto_fetch`, `head_reach`).
    pub(super) async fn workdir_when_open(&self) -> Option<PathBuf> {
        // Subscribed before the look, so an opening that settles between
        // the two is a change this still sees.
        let mut settled = self.opened.subscribe();
        loop {
            if let Some(workdir) = self.workdir() {
                return Some(workdir);
            }
            if *settled.borrow_and_update() {
                return None;
            }
            if settled.changed().await.is_err() {
                return None;
            }
        }
    }

    /// Whether [`Self::workdir`]'s `None` is a *not yet*. The working tree
    /// is looked at first: an opening that settles between the two looks is
    /// over, whichever way it went.
    pub(super) fn still_opening(&self) -> bool {
        self.workdir().is_none() && !*self.opened.borrow()
    }

    /// Config file of the opened repository (None until `Opened`) — an
    /// accessor of its own because every poll tick reads it.
    pub(super) fn config_path(&self) -> Option<PathBuf> {
        self.lock_info().as_ref().map(|i| i.config_path.clone())
    }

    /// Git directory of the opened repository (None until `Opened`) — its
    /// own accessor too: the replay counter reads it several times a
    /// second ([`Self::refresh_op_progress`]).
    pub(super) fn git_dir(&self) -> Option<PathBuf> {
        self.lock_info().as_ref().map(|i| i.git_dir.clone())
    }

    /// The opened repository's common directory (None until `Opened`).
    pub(super) fn common_dir(&self) -> Option<PathBuf> {
        let info = self.lock_info();
        info.as_ref()?.common_dir().map(Path::to_path_buf)
    }

    /// Resolved repository paths (None until `Opened`).
    pub fn repo_info(&self) -> Option<RepoInfo> {
        self.lock_info().clone()
    }

    /// Time budget for fetch / push.
    pub fn network_timeout(&self) -> std::time::Duration {
        *relock(&self.network_timeout)
    }

    /// Raises or lowers the fetch / push time budget. Zero is ignored — a
    /// network command must always have a backstop.
    pub fn set_network_timeout(&self, timeout: std::time::Duration) {
        if timeout.is_zero() {
            return;
        }
        *relock(&self.network_timeout) = timeout;
    }

    /// Moves what the command log keeps — whether the reads this session
    /// makes on its own (polling, refreshes, details) are in it too.
    ///
    /// Applies to commands spawned from here on: where a session
    /// *starts* is [`RepoSession::open_recording`]'s to say (see
    /// [`Recording`]).
    pub fn set_recording(&self, recording: Recording) {
        self.commands.set_recording(recording);
    }

    /// Cancels everything this session is doing — except the writes
    /// already asked for, running and queued alike, local or over the
    /// network, which run to completion on tokens of their own
    /// ([`Lane::Local`], [`Lane::Remote`]; a network one still ends at its
    /// time budget, and a give-up still reaches them,
    /// [`RepoSession::abandon_asked_writes`]). Intake stops, and the unasked
    /// fetches and the reads in the tail die on this cancel. Idempotent.
    ///
    /// Those writes keep their places in the worktree's order
    /// (`session::write_order`): a session opened over this one queues
    /// behind them, and giving them back would let it overtake. What is
    /// given up is the reading half — off the list of pages the tree
    /// reports to, and what it had drawn let go.
    pub fn close(&self) {
        self.root_cancel.cancel();
        if let Some(order) = self.write_order() {
            order.leave(self);
        }
        // Nothing is read here from now on. A poll holding some of them
        // says them itself as its reads die on this cancel
        // (`graph_refresh`'s `poll_reads`).
        let unseen = std::mem::take(&mut *relock(&self.unseen));
        self.say_at_close(unseen);
        self.forget_the_screens_copy();
    }

    /// [`Self::close`], answered once the runs this session manages have
    /// ended: the asked writes the close lets run on have landed, every git
    /// the session started is reaped, and on Windows a run the close
    /// stopped is gone with what its git had started (`process::family`).
    /// A process outside those runs is not its to wait for. A write loop
    /// already handed out ([`Self::take_write_join`]) is the taker's to wait
    /// out.
    ///
    /// # Errors
    ///
    /// The write loop's own end, when it did not end cleanly, and the runs
    /// let go with their end not told ([`crate::process::UntoldEnds`]) —
    /// both, where both. Either way the wait is over: nothing is left
    /// running to wait for.
    pub async fn close_and_wait(&self) -> Result<(), CloseError> {
        self.close();
        // The loop first: between two of its writes none is running, and a
        // wait for none would answer there.
        let looped = match self.take_write_join() {
            Some(write) => write.await,
            None => Ok(()),
        };
        // Past the cancel nothing spawns (`process::Live`): none running now
        // is none for good.
        let idle = self.live.idle().await;
        match (looped.err(), idle.err()) {
            (None, None) => Ok(()),
            (write_loop, untold) => Err(CloseError { write_loop, untold }),
        }
    }

    /// Stops every read this session makes and waits until none of its
    /// git processes is left running, and on Windows none of what a stopped
    /// one had started (`process::family`): a run of this session standing
    /// in its worktree is what Windows refuses a folder's rename for. Git the
    /// app runs outside a session (a dialog's reads and saves, the discard
    /// log's reads) is not counted here: one standing in this worktree as its
    /// folder is renamed has Windows turn the rename down, which the report
    /// says (`was not renamed`). The write asking goes on, on a token of its
    /// own, and nothing is read behind it; what the session drew is kept for
    /// the tab to stand on in a new one ([`Self::take_drawn_graph`]). Close
    /// it after, as any other. An error names runs let go with their end not
    /// told: one may stand there still.
    pub(super) async fn stand_down(&self) -> Result<(), crate::process::UntoldEnds> {
        // The token first: a command not yet spawned ends at its slot, or
        // just before its spawn (`process::Live`).
        self.root_cancel.cancel();
        self.live.idle().await
    }

    /// This worktree's write order, once the repository is open.
    pub(super) fn write_order(&self) -> Option<Arc<WriteOrder>> {
        relock(&self.write_order).clone()
    }

    /// Puts this session on its worktree's order, and on the list of
    /// pages told when a write lands in that tree.
    ///
    /// Before the `Opened` event on purpose: that event is what lets the
    /// consumer ask for a write, and a write accepted with no order
    /// installed would take no place in the tree's queue.
    pub(super) fn join_write_order(self: &Arc<Self>, info: &RepoInfo) {
        let order = write_order::of(&info.git_dir);
        order.join(self);
        *relock(&self.write_order) = Some(order);
    }

    /// Whether what this session's reads answer with is still kept.
    ///
    /// Read inside the lock of whatever is about to be stored, and false
    /// from before the close gives anything back, so a read already in
    /// flight either lands ahead of the release — and is cleared by it —
    /// or finds the door shut. Without that the pass walking when the tab
    /// went would write its chips back into the `Shared` just emptied.
    /// Loads need no door: a released session's copy is empty, which is
    /// the true answer.
    pub(super) fn keeps_what_it_reads(&self) -> bool {
        !self.released.load(Ordering::SeqCst)
    }

    /// Where a read's answer about the graph is kept — `None` once this
    /// session has let go of it ([`Self::keeps_what_it_reads`]).
    pub(super) fn store_shared(&self) -> Option<std::sync::MutexGuard<'_, Shared>> {
        let shared = self.lock_shared();
        self.keeps_what_it_reads().then_some(shared)
    }

    /// Lets go of what this session read for a page that is gone: a local
    /// write let run on keeps a closed session alive
    /// (`Hub::park_writes_of`), and these are the largest things in the
    /// process. Nothing reads them after: a closed session makes no reads
    /// behind its writes. Replaced, every one of them: `clear()` keeps a
    /// collection's buckets, which is most of what a full one costs.
    fn forget_the_screens_copy(&self) {
        // Before anything is given back, so no store can read an open
        // door and land after the release ([`Self::keeps_what_it_reads`]).
        self.released.store(true, Ordering::SeqCst);
        *self.lock_shared() = Shared::default();
        *relock(&self.last_snapshot) = None;
        *relock(&self.lex_cache) = None;
        *relock(&self.remote_tags_heard) = super::remote_tags::HeardTags::default();
        *relock(&self.eol_baselines) = HashMap::new();
    }

    /// How many writes somebody asked for are queued or have git still
    /// running — the ones [`RepoSession::close`] lets run out (an unasked
    /// fetch dies with the session). Zero is the moment no git writing here
    /// would outlast a shutdown; the reads behind an answered write stop
    /// with the close.
    pub fn asked_writes_pending(&self) -> usize {
        self.asked_writes.load(Ordering::SeqCst)
    }

    /// How many asked writes git has answered with a failure — a refusal,
    /// an error, a timeout — since the session opened. Read across a wait,
    /// not alone: a rise means one of the writes waited for failed, and the
    /// application's leave and quit gates stay for the page to say so.
    pub fn asked_writes_failed(&self) -> u64 {
        self.asked_writes_failed.load(Ordering::SeqCst)
    }

    /// Gives up on every asked write accepted so far, where the person
    /// chose to go without waiting for them (user decision — ask before
    /// changing): one still queued answers as cancelled without running,
    /// and a network one git is running is cancelled. A local one git is
    /// running runs to its end: stopped part way it would leave the
    /// repository half-written (a lock left behind, a rebase half done) — and
    /// nothing is read behind it: the page is as good as left
    /// (`session::page_reads`), and the poll tells one that stays after all.
    /// Writes accepted afterwards run as asked, and are read behind.
    pub fn abandon_asked_writes(&self) {
        let mut abandoned = relock(&self.abandoned);
        abandoned.generation += 1;
        abandoned.page.cancel();
        abandoned.token.cancel();
        abandoned.token = CancellationToken::new();
    }

    /// The write loop's task, for a caller that has to outwait it: the
    /// application's shutdown joins it after [`RepoSession::close`] so a
    /// local write in flight is not dropped with the runtime, and
    /// [`RepoSession::close_and_wait`] takes it the same way. `None` after
    /// the first take.
    pub fn take_write_join(&self) -> Option<tokio::task::JoinHandle<()>> {
        relock(&self.write_join).take()
    }

    // --- internals ------------------------------------------------------

    /// Runs one on-demand read in the background and answers with the
    /// event it produced, or puts `op` on the error surface.
    ///
    /// Reads that answer otherwise than exactly one event or failure — a
    /// missing HEAD that is a state, a refusal that *is* the answer, a
    /// read that claims an epoch before it starts — stay out: folding them
    /// in would change what they report.
    pub(super) fn spawn_read<F, Fut>(self: &Arc<Self>, op: &'static str, read: F)
    where
        F: FnOnce(Arc<Self>, PathBuf, CancellationToken) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = Result<SessionEvent, GitError>> + Send,
    {
        let cancel = self.root_cancel.clone();
        self.spawn_read_under(op, cancel, Reader::Asked, read);
    }

    /// [`Self::spawn_read`] for a read that answers one question at a
    /// time: `latest` cancels the ask still out, so the read this starts
    /// is the only one of its kind running ([`Latest`]). Each of them
    /// follows something the page shows, unasked, so a failure that goes on
    /// is told once ([`Self::fail_unasked`]). A cancelled read
    /// reports nothing — the ask that displaced it is the one being
    /// waited on.
    pub(super) fn spawn_read_latest<F, Fut>(
        self: &Arc<Self>,
        op: &'static str,
        latest: &Latest,
        read: F,
    ) where
        F: FnOnce(Arc<Self>, PathBuf, CancellationToken) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = Result<SessionEvent, GitError>> + Send,
    {
        let cancel = latest.begin(&self.root_cancel);
        self.spawn_read_under(op, cancel, Reader::Nobody, read);
    }

    fn spawn_read_under<F, Fut>(
        self: &Arc<Self>,
        op: &'static str,
        cancel: CancellationToken,
        reader: Reader,
        read: F,
    ) where
        F: FnOnce(Arc<Self>, PathBuf, CancellationToken) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = Result<SessionEvent, GitError>> + Send,
    {
        let Some(workdir) = self.workdir() else {
            return;
        };
        let s = Arc::clone(self);
        // Taken before git is spawned, as a write's end is ordered against it
        // (`Standing::fence`).
        let at = Standing::stamp();
        self.runtime.spawn(async move {
            match read(Arc::clone(&s), workdir, cancel.clone()).await {
                // A newer ask took over after git answered: its answer is
                // the one that stands.
                Ok(_) if cancel.is_cancelled() => {}
                Ok(event) => {
                    if reader == Reader::Nobody {
                        s.read_well(op);
                    }
                    s.sink.event(event);
                }
                Err(e) if reader == Reader::Nobody && s.written_under(at) => {
                    tracing::debug!(op, error = %e, "a read under a write failed, not told");
                }
                Err(e) if reader == Reader::Nobody => s.fail_unasked(op, e),
                Err(e) => s.fail(op, e),
            }
        });
    }

    /// Whether a write in this worktree was out at some moment of a read
    /// stamped `at`: one running now, or one that ended since. What such a
    /// read saw is that write's moment — `git branch -m` of the branch HEAD
    /// is on leaves HEAD on no ref while it runs, and a read of HEAD's
    /// author or of an amend fails there — so a read the session made on its
    /// own does not tell that failure: each of them is asked again, by the
    /// status behind the write or the next thing that asks it
    /// (`session::author`'s reads forget a failed ask).
    fn written_under(&self, at: u64) -> bool {
        self.tree_write().is_some() || !self.standing.current(at)
    }

    /// Something asked for did not come, or a step behind a write did not
    /// go in: told each time it happens, its row kept in the command log,
    /// which the screen sends the reader to.
    pub(super) fn fail(&self, op: &'static str, error: GitError) {
        self.tell_failure(op, error, false);
    }

    /// The same for a read the session makes on its own, over and over:
    /// told, and its row kept, at the first failure of a run — a
    /// repository git cannot read would otherwise say so at every poll. The
    /// run ends as a read of the same kind answers ([`Self::read_well`]).
    pub(super) fn fail_unasked(&self, op: &'static str, error: GitError) {
        if error.is_cancelled() {
            return;
        }
        let again = !self.commands.begins_failing(op);
        self.tell_failure(op, error, again);
    }

    /// A read the session makes on its own answered ([`Self::fail_unasked`]).
    pub(super) fn read_well(&self, op: &'static str) {
        self.commands.stops_failing(op);
    }

    fn tell_failure(&self, op: &'static str, error: GitError, again: bool) {
        if error.is_cancelled() {
            return;
        }
        tracing::warn!(op, error = %error, again, "session operation failed");
        if !again {
            self.commands.keep_row(&error);
        }
        self.sink.event(SessionEvent::OpFailed { op, error, again });
    }

    pub(super) fn set_info(&self, info: RepoInfo) {
        *self.lock_info() = Some(info);
    }

    pub(super) fn lock_info(&self) -> std::sync::MutexGuard<'_, Option<RepoInfo>> {
        relock(&self.info)
    }

    pub(super) fn lock_shared(&self) -> std::sync::MutexGuard<'_, Shared> {
        relock(&self.shared)
    }
}

impl Drop for RepoSession {
    fn drop(&mut self) {
        self.root_cancel.cancel();
    }
}
