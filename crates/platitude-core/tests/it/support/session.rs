//! What the `RepoSession` tests open, and what they watch it with.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::support::wait::bounded;
use crate::support::{Patience, TestRepo};
use platitude_core::hiding::Hiding;
use platitude_core::session::{
    Carried, FollowUp, LogRow, OpenAt, PassHooks, PassStep, RelaidRow, RepoSession, RowNode,
    RuleBook, SessionEvent, SessionSink, Whose,
};
use platitude_core::{CommandEnd, GitError, Oid, OperationId, OperationKind};

/// Picks the event a [`CaptureSink`] hook fires on.
type When = Box<dyn Fn(&SessionEvent) -> bool + Send>;
/// What runs inside that event's delivery.
type Then = Box<dyn FnOnce() + Send>;

/// What a graph pass reports when it lands, whichever of the two shapes
/// it landed in.
#[derive(Debug, Clone, Copy)]
pub struct Pass {
    pub generation: u64,
    /// Rows the pass put on screen (`LogFinished`'s `total`).
    pub total: u32,
    pub walked: u32,
    pub truncated: bool,
}

/// Reads a landed pass out of the one event that ends it: a stream's
/// `LogFinished` or a rebuild's `LogReplaced`. Which shape carries a given
/// ask is a scheduling accident, so a wait must accept both
/// (`RepoSession::restart_log`).
pub fn pass_of(event: &SessionEvent) -> Option<Pass> {
    match event {
        SessionEvent::LogFinished {
            generation,
            total,
            walked,
            truncated,
            ..
        } => Some(Pass {
            generation: *generation,
            total: *total,
            walked: *walked,
            truncated: *truncated,
        }),
        SessionEvent::LogReplaced {
            generation,
            rows,
            walked,
            truncated,
            ..
        } => Some(Pass {
            generation: *generation,
            total: rows.len() as u32,
            walked: *walked,
            truncated: *truncated,
        }),
        _ => None,
    }
}

/// A picture of the graph the event puts on screen, as [`Pass`] reports one:
/// a pass landing ([`pass_of`]), or the graph laid again off the walk's
/// record (`LogRelaid` — what another worktree's reading landing or going,
/// or a delete out, lays; this tree's own row comes by the walk its status
/// asks for), its rows all it puts on screen.
pub fn picture_pass_of(event: &SessionEvent) -> Option<Pass> {
    match event {
        SessionEvent::LogRelaid {
            generation,
            rows,
            walked,
            truncated,
            ..
        } => Some(Pass {
            generation: *generation,
            total: rows.len() as u32,
            walked: *walked,
            truncated: *truncated,
        }),
        _ => pass_of(event),
    }
}

/// The generation of a picture of the graph the event puts on screen
/// ([`picture_pass_of`]).
pub fn picture_of(event: &SessionEvent) -> Option<u64> {
    picture_pass_of(event).map(|pass| pass.generation)
}

/// The other worktrees' rows a picture of the graph sends, with its
/// generation: every row of a walk (`LogReplaced`; a stream's `LogChunk` is a
/// part of one), or the synthetic rows of a graph laid again (`LogRelaid`,
/// whose commit rows come by id) — a reading landing or going is laid so.
pub fn other_worktree_rows(event: &SessionEvent) -> Option<(u64, Vec<&Carried>)> {
    match event {
        SessionEvent::LogChunk { generation, rows }
        | SessionEvent::LogReplaced {
            generation, rows, ..
        } => Some((
            *generation,
            rows.iter().filter_map(other_worktree).collect(),
        )),
        SessionEvent::LogRelaid {
            generation, rows, ..
        } => Some((
            *generation,
            rows.iter()
                .filter_map(|row| match row {
                    RelaidRow::Made(row) => other_worktree(row),
                    RelaidRow::Moved { .. } => None,
                })
                .collect(),
        )),
        _ => None,
    }
}

fn other_worktree(row: &LogRow) -> Option<&Carried> {
    match &row.node {
        RowNode::Worktree(Whose::Other(carried)) => Some(carried),
        _ => None,
    }
}

pub struct CaptureSink {
    pub events: Mutex<Vec<SessionEvent>>,
    hook: Mutex<Option<(When, Then)>>,
    changed: tokio::sync::watch::Sender<u64>,
    /// The repository the session's gits run in, where the sink knows it: a
    /// git whose end says it could not write a file there names who had the
    /// file open ([`super::holders::of_refusal`]), said as the end comes in
    /// — every end, since git says it could not unlink and goes on.
    repo: Option<std::path::PathBuf>,
    /// Those lines, as said.
    refused: Mutex<Vec<String>>,
}

impl CaptureSink {
    /// The holders of refused writes named so far (`repo`).
    pub fn refusals(&self) -> Vec<String> {
        self.refused.lock().unwrap().clone()
    }

    pub fn new() -> Arc<Self> {
        Self::made(None)
    }

    /// A sink for a session over `repo`.
    pub fn over(repo: &std::path::Path) -> Arc<Self> {
        Self::made(Some(repo.to_path_buf()))
    }

    fn made(repo: Option<std::path::PathBuf>) -> Arc<Self> {
        let (changed, _) = tokio::sync::watch::channel(0);
        Arc::new(Self {
            events: Mutex::new(Vec::new()),
            hook: Mutex::new(None),
            changed,
            repo,
            refused: Mutex::new(Vec::new()),
        })
    }

    /// Runs `run` once, from inside the sink call that delivers the first
    /// event `when` accepts — the only place a test can stand in the
    /// middle of a read: a hook that parks holds the reader there while
    /// the test drives the rest.
    ///
    /// The hook runs under `block_in_place`. A bare park stops the test for
    /// good on Linux: the child's exit (pidfd), its pipes and the
    /// `Patience` timer all sit in the epoll of the worker the hook blocks,
    /// and nothing outside wakes it — 0% CPU until the gate's ceiling.
    /// Windows does not show it. `block_in_place` refuses a current_thread
    /// runtime, hence the worker count asserted below.
    /// The sink records before it runs the hook, so a wait over recorded
    /// events sees the event that parked.
    #[track_caller]
    pub fn hook_once(
        &self,
        when: impl Fn(&SessionEvent) -> bool + Send + 'static,
        run: impl FnOnce() + Send + 'static,
    ) {
        // Asserted where the hook is armed, so the failure has a name.
        assert_a_second_worker();
        *self.hook.lock().unwrap() = Some((Box::new(when), Box::new(run)));
    }

    /// [`Self::hook_once`] that parks the delivery of the first event `when`
    /// accepts — `what` names it — and answers the release: a `send` on it
    /// lets the parked reader carry on.
    #[track_caller]
    pub fn park_once(
        &self,
        what: &'static str,
        when: impl Fn(&SessionEvent) -> bool + Send + 'static,
    ) -> std::sync::mpsc::Sender<()> {
        let (release, held) = std::sync::mpsc::channel::<()>();
        self.hook_once(when, move || {
            held.recv()
                .unwrap_or_else(|_| panic!("the test releases {what}"));
        });
        release
    }

    /// Another git's lock on the index — the `index.lock` file a git takes
    /// with `O_EXCL` as it begins to write the index — held over each of
    /// `spans` in turn: taken as the `nth` command (from 1) whose log line
    /// begins with `command` is asked for, before it spawns — a git run on
    /// a scratch index begins with its `-c` options, and is not one —, and
    /// given back as
    /// that command ends, as a git finishing right after it would. `git_dir`
    /// is the repository's.
    pub fn lock_index_over(
        self: &Arc<Self>,
        git_dir: std::path::PathBuf,
        spans: &[(&'static str, usize)],
    ) {
        let mut spans = spans.to_vec();
        spans.reverse();
        lock_next_span(Arc::clone(self), git_dir.join("index.lock"), spans);
    }

    /// Runs `start` as the first command a write asks for whose log line
    /// begins with one of `lines` is asked for — before it spawns — and
    /// `end` as that command ends: another git at work beside the write, its
    /// steps held to the write's own.
    pub fn around_write_command(
        self: &Arc<Self>,
        lines: &'static [&'static str],
        start: impl FnOnce() + Send + 'static,
        end: impl FnOnce() + Send + 'static,
    ) {
        around(
            self,
            move |display, write| write && lines.iter().any(|line| display.starts_with(line)),
            start,
            end,
        );
    }

    /// The commands started from event `from` on, as the log shows them.
    pub fn commands_since(&self, from: usize) -> Vec<String> {
        self.events.lock().unwrap()[from..]
            .iter()
            .filter_map(|e| match e {
                SessionEvent::CommandStarted { display, .. } => Some(display.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn count(&self, pred: impl Fn(&SessionEvent) -> bool) -> usize {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| pred(e))
            .count()
    }

    /// Waits for a pass ending with `total` rows and returns the newest
    /// such, so its footer and generation belong to the same pass. A
    /// baseline also needs the operation that owns it awaited.
    pub async fn settled_pass(&self, total: u32) -> Pass {
        self.wait_for(&format!("a {total}-row graph pass"), |evs| {
            evs.iter()
                .filter_map(pass_of)
                .filter(|pass| pass.total == total)
                .max_by_key(|pass| pass.generation)
        })
        .await
    }

    /// Establishes the opening graph baseline by causal waits, in this
    /// order: the opening snapshots (`Opened` only accepted the path), their
    /// readers out of the single flight (`wait_for_snapshot_reads` — the
    /// snapshot events go out from inside the readers, which may ask for a
    /// graph refresh after), the opening's pass over the other worktrees
    /// (`wait_for_carried_pass` — a reading that lands moved asks for a walk
    /// and lays the graph out again), the graph passes already out
    /// (`wait_for_graph_passes` — a toggled rule's draw asks its walk from a
    /// task of its own, `draw_shown_soon`, and one asked after the tracked
    /// refresh takes its place and answers it `Cancelled`), a tracked graph
    /// refresh, the passes it
    /// displaced stopped (`wait_for_graph_passes` — an ask only cancels the
    /// previous pass, and a cancel is no proof it stopped), then the
    /// picture with every row on screen ([`Self::settled_picture`]).
    ///
    /// The tracked refresh alone does not close the baseline: the opening's
    /// tag-bearing pass comes after the chips have landed, so the refresh
    /// only cancels it, and a walk that slipped out would count as one the
    /// badge caused. Two guards together close it: a pass taken before it
    /// starts does not walk (`run_swap_pass`), and one already started is
    /// awaited by `wait_for_graph_passes` (`GraphPasses` registers before
    /// the spawn). A test that counts walks goes through here.
    pub async fn opened_graph(&self, session: &Arc<RepoSession>, total: u32) -> Pass {
        self.opening_settled(session).await;
        // The opening's pass over the other worktrees before the graph's: a
        // reading of it that lands moved asks for a walk, and lays the graph
        // out again, which the graph's boundary below then closes too.
        crate::support::wait::bounded(
            "the opening's pass over the worktrees",
            session.wait_for_carried_pass(),
        )
        .await;
        crate::support::wait::bounded(
            "the graph passes already out",
            session.wait_for_graph_passes(),
        )
        .await;
        let outcome = crate::support::wait::bounded(
            "the tracked opening graph refresh",
            session.refresh_log_tracked().outcome(),
        )
        .await;
        assert!(
            matches!(
                outcome,
                platitude_core::session::RefreshOutcome::Changed
                    | platitude_core::session::RefreshOutcome::Unchanged
            ),
            "the opening graph was available: {outcome:?}"
        );
        crate::support::wait::bounded(
            "the graph passes the baseline displaced",
            session.wait_for_graph_passes(),
        )
        .await;
        self.settled_picture(total).await
    }

    /// Waits for a picture of the graph with `total` rows on screen and
    /// returns the newest such ([`picture_pass_of`]). Another worktree's row
    /// comes with its own read: one that lands after the walk is laid onto
    /// its picture (`LogRelaid`), so the walk's own pass may never hold every
    /// row.
    pub async fn settled_picture(&self, total: u32) -> Pass {
        self.wait_for(&format!("a {total}-row picture of the graph"), |evs| {
            evs.iter()
                .filter_map(picture_pass_of)
                .filter(|pass| pass.total == total)
                .max_by_key(|pass| pass.generation)
        })
        .await
    }

    /// Waits until both opening snapshots have landed *and* their readers
    /// have left the single flight — the events are sent from inside the
    /// readers, which then ask for a rebuild, so the events alone are not
    /// the boundary.
    pub async fn opening_settled(&self, session: &Arc<RepoSession>) {
        self.opening_snapshots().await;
        crate::support::wait::bounded(
            "the opening snapshot reads",
            session.wait_for_snapshot_reads(),
        )
        .await;
    }

    /// Waits until the refs and status snapshots `open` starts have landed
    /// (`Opened` only means the path was accepted).
    pub async fn opening_snapshots(&self) {
        self.wait_for("the opening snapshots", |events| {
            let refs = events
                .iter()
                .any(|event| matches!(event, SessionEvent::RefsLoaded { .. }));
            let status = events
                .iter()
                .any(|event| matches!(event, SessionEvent::StatusLoaded { .. }));
            (refs && status).then_some(())
        })
        .await;
    }

    /// Waits for the first graph pass after generation `after` to land, in
    /// either shape ([`pass_of`]). A pass that finds rows and footer
    /// unchanged says nothing (`run_swap_pass`), so the first one after is
    /// the reaction to the test's last ask, even when `after` is older than
    /// the newest pass.
    ///
    /// The caller must ask for something the graph on screen differs from,
    /// in rows or footer: an unchanged ask overtaken by a rebuild announces
    /// nothing.
    pub async fn pass_after(&self, what: &str, after: u64) -> Pass {
        self.wait_for(what, |evs| {
            evs.iter()
                .filter_map(pass_of)
                .find(|p| p.generation > after)
        })
        .await
    }

    /// [`Self::pass_after`] for any picture ([`picture_of`]): the graph laid
    /// again counts — what another worktree's reading moving puts on screen.
    pub async fn picture_after(&self, what: &str, after: u64) -> u64 {
        self.wait_for(what, |evs| {
            evs.iter().filter_map(picture_of).find(|at| *at > after)
        })
        .await
    }

    /// The newest picture's generation so far ([`picture_of`]).
    pub fn newest_picture(&self) -> Option<u64> {
        self.events
            .lock()
            .unwrap()
            .iter()
            .filter_map(picture_of)
            .max()
    }

    /// Waits for `pred` over the event list; each delivery wakes it, and
    /// the budget is only a failure backstop. `pred` runs inside the events
    /// lock: a panic there poisons it, so judge what it found outside.
    pub async fn wait_for<T>(&self, what: &str, pred: impl Fn(&[SessionEvent]) -> Option<T>) -> T {
        let mut patience = Patience::new();
        let mut changed = self.changed.subscribe();
        loop {
            {
                let events = self.events.lock().unwrap();
                if let Some(v) = pred(&events) {
                    return v;
                }
                patience.note(events.len());
            }
            patience.check(what, &self.events);
            if tokio::time::timeout(patience.remaining(), changed.changed())
                .await
                .is_err()
            {
                patience.check(what, &self.events);
            }
        }
    }

    /// [`Self::wait_for`] across one long silent step the test means to
    /// take (a `periodic` test's read of this machine): the silence budget
    /// would call it a hang, so only the overall one stands ([`bounded`]).
    pub async fn wait_through_silence<T>(
        &self,
        what: &str,
        pred: impl Fn(&[SessionEvent]) -> Option<T>,
    ) -> T {
        let mut changed = self.changed.subscribe();
        bounded(what, async {
            loop {
                if let Some(v) = pred(&self.events.lock().unwrap()) {
                    return v;
                }
                changed
                    .changed()
                    .await
                    .expect("the sink outlives every wait on it");
            }
        })
        .await
    }
}

impl SessionSink for CaptureSink {
    #[expect(
        clippy::print_stderr,
        reason = "a refused write's holder, said into the test's captured output for the run it fails"
    )]
    fn event(&self, event: SessionEvent) {
        // First, before anything waits on this end: the holder is named
        // only while it still holds.
        if let (Some(repo), SessionEvent::CommandFinished { message, .. }) = (&self.repo, &event)
            && let Some(held) = super::holders::of_refusal(repo, message)
        {
            eprintln!("{held}");
            self.refused.lock().unwrap().push(held);
        }
        let run = {
            let mut slot = self.hook.lock().unwrap();
            let fires = slot.as_ref().is_some_and(|(when, _)| when(&event));
            fires.then(|| slot.take().map(|(_, run)| run)).flatten()
        };
        self.events.lock().unwrap().push(event);
        self.changed
            .send_modify(|generation| *generation = generation.wrapping_add(1));
        // Outside both locks, or a parked hook blocks the events it waits
        // on; under `block_in_place` (`hook_once`).
        if let Some(run) = run {
            tokio::task::block_in_place(run);
        }
    }
}

/// [`CaptureSink::lock_index_over`] from the span on top of `spans` (the
/// last), the rest armed as each lock is given back.
fn lock_next_span(
    sink: Arc<CaptureSink>,
    lock: std::path::PathBuf,
    mut spans: Vec<(&'static str, usize)>,
) {
    let Some((command, nth)) = spans.pop() else {
        return;
    };
    let seen = std::sync::atomic::AtomicUsize::new(0);
    let next = Arc::clone(&sink);
    let taken = lock.clone();
    around(
        &sink,
        move |display, _| {
            display.starts_with(command) && seen.fetch_add(1, Ordering::SeqCst) + 1 == nth
        },
        move || {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&taken)
                .unwrap_or_else(|e| panic!("the other git takes {}: {e}", taken.display()));
        },
        move || {
            std::fs::remove_file(&lock).expect("the other git gives the lock back");
            lock_next_span(next, lock, spans);
        },
    );
}

/// Runs `start` as the first command `picks` takes (its log line, and
/// whether a write asked for it) is asked for — before it spawns — and
/// `end` as that command ends: another program's steps, held to the
/// session's own.
fn around(
    sink: &Arc<CaptureSink>,
    picks: impl Fn(&str, bool) -> bool + Send + 'static,
    start: impl FnOnce() + Send + 'static,
    end: impl FnOnce() + Send + 'static,
) {
    let started = Arc::new(Mutex::new(None));
    let marked = Arc::clone(&started);
    let armed = Arc::clone(sink);
    sink.hook_once(
        move |event| match event {
            SessionEvent::CommandStarted {
                id,
                display,
                operation,
                ..
            } if picks(display, operation.is_some()) => {
                *marked.lock().unwrap() = Some(*id);
                true
            }
            _ => false,
        },
        move || {
            start();
            let id = started.lock().unwrap().expect("the command it is held to");
            armed.hook_once(
                move |event| matches!(event, SessionEvent::CommandFinished { id: ended, .. } if *ended == id),
                end,
            );
        },
    );
}

/// main: root ─ main work ─ merge ← side work; tag v1 on the merge, one stash.
pub fn scenario() -> (TestRepo, String) {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "root");
    repo.git(&["checkout", "-b", "side"]);
    repo.commit_file("g.txt", "s\n", "side work");
    repo.git(&["checkout", "main"]);
    repo.commit_file("f.txt", "1\n", "main work");
    repo.git(&["merge", "--no-ff", "-m", "merge side", "side"]);
    repo.git(&["tag", "v1"]);
    repo.write_file("f.txt", "wip\n");
    repo.git(&["stash", "push", "-m", "wip stash"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    (repo, head)
}

/// A session a test opened, waited out before the test ends
/// ([`Self::close_and_wait`]). A git of it still running stands in the
/// repository's folder, and Windows lets no folder go while a git stands in
/// it: the `TestRepo` would be left under `target/tmp`, emptied around the
/// git still running there. Dropped unwaited it fails the test, so a test
/// that forgets is red whether or not one of its gits happened to be
/// running. The rest is the session's own (`Deref`).
///
/// A push or fetch the test asked for is awaited to its answer before the
/// close all the same: the close lets it run out (`Lane::Remote`), and
/// `close_and_wait` waits it out with the queue, but an unasked fetch's
/// cancel stops only git itself, leaving the `git-upload-pack` it started
/// standing in the clone and the origin.
pub struct TestSession {
    session: Arc<RepoSession>,
    waited: AtomicBool,
}

impl TestSession {
    /// Takes over a session the caller opened.
    pub fn new(session: Arc<RepoSession>) -> Self {
        Self {
            session,
            waited: AtomicBool::new(false),
        }
    }

    /// [`RepoSession::close_and_wait`], and the mark that the test made it.
    pub async fn close_and_wait(&self) {
        bounded("the session's end", self.session.close_and_wait())
            .await
            .expect("the session's runs ended, every end told");
        self.waited.store(true, Ordering::SeqCst);
    }
}

impl std::ops::Deref for TestSession {
    type Target = Arc<RepoSession>;

    fn deref(&self) -> &Arc<RepoSession> {
        &self.session
    }
}

impl Drop for TestSession {
    fn drop(&mut self) {
        // A test already failing is not failed twice.
        if !std::thread::panicking() {
            assert!(
                *self.waited.get_mut(),
                "a session the test opened was not waited out: end it with \
                 `close_and_wait().await` (support::session::TestSession)"
            );
        }
    }
}

pub async fn opened(repo: &TestRepo) -> (Arc<CaptureSink>, TestSession) {
    opened_with(repo, crate::support::exec::isolated()).await
}

/// [`opened`] without the wait — for a test whose first assertion is about
/// an event before, or instead of, `Opened`.
pub fn open_unawaited(repo: &TestRepo) -> (Arc<CaptureSink>, TestSession) {
    open_by(&repo.path, &RuleBook::default())
}

/// [`open_unawaited`] on a worktree of a repository with a book of rules, as
/// a tab opens one: every session on it is handed the one book.
pub fn open_by(path: &std::path::Path, rules: &RuleBook) -> (Arc<CaptureSink>, TestSession) {
    start(path, crate::support::exec::isolated(), None, rules.clone())
}

/// [`open_by`] a book that hides `hidden`, the book in hand.
pub fn open_hiding(repo: &TestRepo, hidden: &[&str]) -> (Arc<CaptureSink>, TestSession, RuleBook) {
    let hiding = Hiding::from_keys(hidden.iter().copied());
    let rules = RuleBook::new(Arc::new(hiding));
    let (sink, session) = open_by(&repo.path, &rules);
    (sink, session, rules)
}

/// [`open_unawaited`], with the doors into its graph passes in hand — for
/// the tests that end a pass from inside it.
pub fn open_with_doors(repo: &TestRepo) -> (Arc<CaptureSink>, TestSession, Arc<PassDoors>) {
    open_with_doors_by(repo, &RuleBook::default())
}

/// [`open_with_doors`] on a repository with a book of rules.
pub fn open_with_doors_by(
    repo: &TestRepo,
    rules: &RuleBook,
) -> (Arc<CaptureSink>, TestSession, Arc<PassDoors>) {
    let doors = Arc::new(PassDoors::default());
    let hooks: Arc<dyn PassHooks> = Arc::clone(&doors) as _;
    let exec = crate::support::exec::isolated();
    let (sink, session) = start(&repo.path, exec, Some(hooks), rules.clone());
    (sink, session, doors)
}

/// [`opened`] on an executor of the caller's own — for a session that has
/// to see the repository's private `--global` file
/// (`exec::isolated_global`), or one watched by an observer.
pub async fn opened_with(
    repo: &TestRepo,
    exec: platitude_core::process::GitExecutor,
) -> (Arc<CaptureSink>, TestSession) {
    let (sink, session) = start(&repo.path, exec, None, RuleBook::default());
    sink.wait_for("Opened", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::Opened { .. }))
            .then_some(())
    })
    .await;
    (sink, session)
}

/// [`opened`] on another worktree of a repository — a linked
/// worktree at `path` — as a tab opened there is.
pub async fn opened_at(path: &std::path::Path) -> (Arc<CaptureSink>, TestSession) {
    let exec = crate::support::exec::isolated();
    let (sink, session) = start(path, exec, None, RuleBook::default());
    sink.wait_for("Opened", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::Opened { .. }))
            .then_some(())
    })
    .await;
    (sink, session)
}

/// One status tick asked for and waited out, failing the test unless it
/// landed (`RefreshOutcome::landed`): a tick the session turned away —
/// busy, or a write in front of it — read nothing, and what a test reads
/// after it would prove nothing.
pub async fn poll_landed(session: &Arc<RepoSession>) {
    let outcome = bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;
    assert!(outcome.landed(), "the poll ran: {outcome:?}");
}

/// An opening of whatever stands at `path`, whichever repository that is
/// (`OpenAt::home`).
pub fn whatever_at(path: &std::path::Path) -> OpenAt {
    OpenAt {
        path: path.to_path_buf(),
        home: None,
    }
}

/// `None` doors is how the application opens.
fn start(
    path: &std::path::Path,
    exec: platitude_core::process::GitExecutor,
    doors: Option<Arc<dyn PassHooks>>,
    rules: RuleBook,
) -> (Arc<CaptureSink>, TestSession) {
    let sink = CaptureSink::over(path);
    let session = RepoSession::open(
        exec,
        tokio::runtime::Handle::current(),
        whatever_at(path),
        sink.clone(),
        doors,
        rules,
    );
    (sink, TestSession::new(session))
}

/// The session a tab stands on next, in the worktree at `path`, over the
/// graph `session` drew — which is closed (the app's `Hub::restand_tab`).
pub fn stand_in(
    session: &RepoSession,
    path: &std::path::Path,
    doors: Option<Arc<dyn PassHooks>>,
) -> (Arc<CaptureSink>, TestSession) {
    let drawn = session.take_drawn_graph(|| {});
    session.close();
    let sink = CaptureSink::over(path);
    let next = RepoSession::open_standing_in(
        crate::support::exec::isolated(),
        tokio::runtime::Handle::current(),
        whatever_at(path),
        sink.clone(),
        doors,
        RuleBook::default(),
        Some(drawn),
    );
    (sink, TestSession::new(next))
}

/// The runtime has a worker left for the rest once the test parks one.
#[track_caller]
fn assert_a_second_worker() {
    let workers = tokio::runtime::Handle::current().metrics().num_workers();
    assert!(
        workers >= 2,
        "this parks a worker and needs at least 2, got {workers}: declare \
         #[tokio::test(flavor = \"multi_thread\", worker_threads = 2)]"
    );
}

/// The test's hold on a graph pass that parks ([`a_parked_pass`]).
pub struct ParkedPass {
    reached: tokio::sync::oneshot::Receiver<()>,
    release: std::sync::mpsc::Sender<()>,
}

impl ParkedPass {
    /// Ends once the pass stands parked; `which` names it where none comes.
    pub async fn reached(&mut self, which: &str) {
        bounded(which, &mut self.reached)
            .await
            .unwrap_or_else(|_| panic!("{which}: what parks it is gone, and no pass ran it"));
    }

    /// Lets the pass go on.
    pub fn release(self) {
        self.release.send(()).expect("the pass is waiting");
    }
}

/// What parks the graph pass that runs it
/// ([`PassDoors::run_inside_next_pass`]) until the test releases it, and the
/// test's hold on that pass. It stands on the pass's own task and takes its
/// worker, hence `worker_threads = 2`.
#[track_caller]
pub fn a_parked_pass() -> (impl FnOnce() + Send + 'static, ParkedPass) {
    assert_a_second_worker();
    let (arrived, reached) = tokio::sync::oneshot::channel();
    let (release, held) = std::sync::mpsc::channel::<()>();
    let park = move || {
        arrived
            .send(())
            .expect("the test is waiting to hear the pass parked");
        held.recv().expect("the test lets the pass go");
    };
    (park, ParkedPass { reached, release })
}

/// The two doors into a graph pass ([`PassHooks`]) that tests drive one
/// through; [`open_with_doors`] hands them over.
#[derive(Default)]
pub struct PassDoors {
    /// What the next pass to reach a given step runs there.
    step: Mutex<Option<(PassStep, Then)>>,
    /// The step every pass fails at from now on.
    fault: Mutex<Option<PassStep>>,
}

impl PassDoors {
    /// Runs `run` once, on the task of the next graph pass to reach `at`
    /// (`PassHooks::before`) — how a test ends a pass. Taken by that pass,
    /// so exactly one falls over.
    pub fn run_inside_next_pass(&self, at: PassStep, run: impl FnOnce() + Send + 'static) {
        *self.step.lock().unwrap() = Some((at, Box::new(run)));
    }

    /// Every graph pass that reaches `at` from here on fails there instead
    /// of walking — the app harness's screen door (`PassHooks::fault`),
    /// proved from this side too.
    pub fn fail_every_pass(&self, at: PassStep) {
        *self.fault.lock().unwrap() = Some(at);
    }

    /// Passes walk again from here on.
    pub fn stop_failing(&self) {
        *self.fault.lock().unwrap() = None;
    }
}

impl PassHooks for PassDoors {
    /// Taken out under the lock and run outside it, as the trait requires.
    fn before(&self, at: PassStep) {
        let run = {
            let mut left = self.step.lock().unwrap();
            match left.take() {
                Some((step, run)) if step == at => Some(run),
                other => {
                    *left = other;
                    None
                }
            }
        };
        if let Some(run) = run {
            run();
        }
    }

    fn fault(&self, at: PassStep) -> Option<GitError> {
        let standing = *self.fault.lock().unwrap();
        (standing == Some(at)).then(|| GitError::UnexpectedOutput {
            command: "git log".to_string(),
            message: "the graph walk was made to fail".to_string(),
        })
    }
}

/// Whether a graph event puts the commit `oid` (hex) on screen — laid out
/// again, swapped in, or streamed.
pub fn drawn_in(event: &SessionEvent, oid: &str) -> bool {
    match event {
        SessionEvent::LogRelaid { rows, .. } => rows.iter().any(|row| match row {
            RelaidRow::Moved { oid: at, .. } => at.to_hex() == oid,
            RelaidRow::Made(row) => row.oid().is_some_and(|at| at.to_hex() == oid),
        }),
        SessionEvent::LogReplaced { rows, .. } | SessionEvent::LogChunk { rows, .. } => rows
            .iter()
            .any(|row| row.oid().is_some_and(|at| at.to_hex() == oid)),
        _ => false,
    }
}

/// Waits until every read the opening started is over; answers where the
/// events of what follows start.
pub async fn quiet(sink: &CaptureSink, session: &Arc<RepoSession>) -> usize {
    sink.opening_settled(session).await;
    bounded(
        "the opening's other worktrees",
        session.wait_for_carried_pass(),
    )
    .await;
    bounded("the opening's reads", session.wait_for_snapshot_reads()).await;
    bounded("the opening's graph", session.wait_for_graph_passes()).await;
    sink.events.lock().unwrap().len()
}

/// Picks the end of the last command `which` took by its start, of the
/// events it is shown one after another: for a hook that stands where a
/// command ends ([`CaptureSink::hook_once`]), and to find that end among the
/// events recorded.
pub fn end_of(
    which: impl Fn(&SessionEvent) -> bool + Send + 'static,
) -> impl Fn(&SessionEvent) -> bool + Send + 'static {
    let begun = Mutex::new(None);
    move |event| match event {
        SessionEvent::CommandStarted { id, .. } if which(event) => {
            *begun.lock().unwrap() = Some(*id);
            false
        }
        SessionEvent::CommandFinished { id, .. } => *begun.lock().unwrap() == Some(*id),
        _ => false,
    }
}

/// The git of a status read, this tree's or another worktree's.
pub fn is_status_spawn(event: &SessionEvent) -> bool {
    matches!(event, SessionEvent::CommandStarted { display, .. } if display.starts_with("git status"))
}

/// The graph's walk, told from the other `git log`s by its order.
pub fn is_walk_spawn(event: &SessionEvent) -> bool {
    matches!(event, SessionEvent::CommandStarted { display, .. } if display.starts_with("git log -z --date-order"))
}

/// The refs listing, told from the walk's narrower one by what it lists.
pub fn is_refs_spawn(event: &SessionEvent) -> bool {
    matches!(
        event,
        SessionEvent::CommandStarted { display, .. }
            if display.contains("for-each-ref") && display.ends_with("refs/heads refs/remotes refs/tags")
    )
}

/// A logged command's words after `git` and after the configuration pins a
/// builder put first (`-c key=value`), so a test reads the subcommand
/// (`rebase --interactive …`) rather than a pin.
pub fn command_words(display: &str) -> &str {
    let mut words = display.trim_prefix("git ");
    while let Some(after) = words.strip_prefix("-c ") {
        words = after.split_once(' ').map_or("", |(_, rest)| rest);
    }
    words
}

/// How each row of the log that begins with `row` ended, and what stands under
/// it, in the order they ended.
pub fn rows_ended(sink: &CaptureSink, row: &str) -> Vec<(CommandEnd, String)> {
    let events = sink.events.lock().unwrap();
    let begins = |of: u64| {
        events.iter().any(|event| {
            matches!(event, SessionEvent::CommandStarted { id, display, .. }
                if *id == of && display.starts_with(row))
        })
    };
    events
        .iter()
        .filter_map(|event| match event {
            SessionEvent::CommandFinished {
                id, end, message, ..
            } if begins(*id) => Some((*end, message.clone())),
            _ => None,
        })
        .collect()
}

/// Whether the session said this write came to rest on a stop
/// ([`SessionEvent::WriteStopped`]).
///
/// Read after [`write_result`]: the stop is published before the answer.
pub fn write_stopped(sink: &CaptureSink, kind: OperationKind) -> bool {
    sink.events
        .lock()
        .unwrap()
        .iter()
        .any(|e| matches!(e, SessionEvent::WriteStopped { kind: got, .. } if *got == kind))
}

/// Whether the session said the write accepted under `id` landed and failed
/// on something behind that ([`SessionEvent::WriteFailedBehind`]).
///
/// Read after [`write_answer`]: it is published before that.
pub fn failed_behind(sink: &CaptureSink, id: OperationId) -> bool {
    sink.count(|e| matches!(e, SessionEvent::WriteFailedBehind { id: got, .. } if *got == id)) > 0
}

/// What the `nth` write to tell of it, from 0, made of the commits it laid
/// again, each old id beside its new one ([`SessionEvent::WriteRewrote`]);
/// empty where fewer have told.
///
/// Read after the write's answer: it is published before that.
pub fn rewrote(sink: &CaptureSink, nth: usize) -> Vec<(Oid, Oid)> {
    sink.events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| match event {
            SessionEvent::WriteRewrote { became, .. } => Some(became.clone()),
            _ => None,
        })
        .nth(nth)
        .unwrap_or_default()
}

/// Waits for the first write of `kind` to finish and returns git's error,
/// if any — for a test that made one write of it; writes that look alike
/// wait by id ([`write_answer`]).
pub async fn write_result(sink: &CaptureSink, kind: OperationKind) -> Option<String> {
    sink.wait_for(kind.label(), |evs| {
        evs.iter().find_map(|e| match e {
            SessionEvent::WriteFinished {
                kind: got, error, ..
            } if *got == kind => Some(error.clone()),
            _ => None,
        })
    })
    .await
}

/// Waits for the write accepted under `id` to finish and returns git's
/// error, if any.
pub async fn write_answer(sink: &CaptureSink, id: OperationId) -> Option<String> {
    sink.wait_for("the write's own answer", |evs| {
        evs.iter().find_map(|e| match e {
            SessionEvent::WriteFinished { id: got, error, .. } if *got == id => Some(error.clone()),
            _ => None,
        })
    })
    .await
}

/// Waits for the reads the write accepted under `id` invalidated to have
/// been made — its last boundary ([`SessionEvent::WriteSettled`]) — and
/// returns the ones that did not land, empty where every read did.
pub async fn write_settled(sink: &CaptureSink, id: OperationId) -> Vec<FollowUp> {
    sink.wait_for("the write settled", |evs| {
        evs.iter().find_map(|e| match e {
            SessionEvent::WriteSettled {
                id: got, failed, ..
            } if *got == id => Some(failed.clone()),
            _ => None,
        })
    })
    .await
}

/// Puts the todo-editor helper where the session looks for it — beside the
/// running executable, here the test binary's directory.
///
/// Once per process and published by `rename`: copying straight onto the
/// path puts one test's write fd under another's exec (`ETXTBSY` on Linux,
/// where git's `sh` answers `Text file busy` and the replay reads as a
/// failed rebase). Never seen on Windows — only `cargo xtask linux` shows
/// it; `session_integration`'s replay tests going red by turns point here.
/// The `Once` is there to make the others wait (no exec overlaps the copy),
/// and the per-process staging name depends on it: without it a half-copied
/// file is published. A fork that inherits the write fd is beyond both; the
/// exec side retries instead (`support::busy`).
pub fn install_todo_editor() {
    static INSTALLED: std::sync::Once = std::sync::Once::new();
    // Every caller waits for the one copy; the rename covers other
    // processes sharing this `target/`.
    INSTALLED.call_once(|| {
        let built = std::path::PathBuf::from(env!("CARGO_BIN_EXE_pgg-todo-editor"));
        let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|binary| binary.parent().map(std::path::Path::to_path_buf))
        else {
            return;
        };
        // A refused install fails here, by name, not as an unrelated
        // failure later (`publish_helper`).
        publish_helper(&built, &dir).expect("publish the todo editor beside the test binary");
    });
}

/// Copies `built` into `dir` under the name the application looks for,
/// through a staging name of its own so the live path is never opened for
/// writing. Returns where it put it.
pub fn publish_helper(
    built: &std::path::Path,
    dir: &std::path::Path,
) -> std::io::Result<std::path::PathBuf> {
    let name = format!(
        "{}{}",
        platitude_core::sequencer::HELPER_NAME,
        std::env::consts::EXE_SUFFIX
    );
    let beside = dir.join(&name);
    if beside == built {
        return Ok(beside);
    }
    // One staging name per process: `INSTALLED` runs one copy at a time.
    let staged = dir.join(format!("{name}.{}.staged", std::process::id()));
    let published = std::fs::copy(built, &staged).and_then(|_| std::fs::rename(&staged, &beside));
    if let Err(error) = published {
        // Windows locks a running executable (still readable), so the
        // rename can lose to a helper another run left behind. Only one
        // holding this build's bytes will do: any other would run an old
        // helper under today's asserts. The refusal names its
        // condition: the raw rename error reads as an unrelated permission
        // problem.
        let _ = std::fs::remove_file(&staged);
        let refused = match (std::fs::read(built), std::fs::read(&beside)) {
            (Ok(want), Ok(have)) if have == want => None,
            (Ok(_), Ok(_)) => Some("holds different bytes than this build"),
            _ => Some("could not be read for comparison"),
        };
        if let Some(why) = refused {
            return Err(std::io::Error::other(format!(
                "the helper already at {} {why}, and replacing it failed: {error}",
                beside.display()
            )));
        }
    }
    Ok(beside)
}

/// Every event a log stream can emit — what "the graph stayed silent"
/// counts.
pub fn is_stream_event(e: &SessionEvent) -> bool {
    matches!(
        e,
        SessionEvent::LogStarted { .. }
            | SessionEvent::LogChunk { .. }
            | SessionEvent::LogFinished { .. }
            | SessionEvent::LogReplaced { .. }
            | SessionEvent::LogFailed { .. }
    )
}
