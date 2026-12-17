//! The command log: git invocations turned into session events, so they
//! travel the same path as everything else the UI shows.

use std::collections::HashSet;

use super::*;

/// What a session's command log holds: the commands the user asked for,
/// or those and the reads the session makes on its own.
///
/// Set at creation ([`RepoSession::open_recording`]): opening spawns its
/// reads as soon as the path is accepted, so flipping this afterwards
/// catches a scheduling-dependent share of them.
/// [`RepoSession::set_recording`] (the log panel's switch) is exact for
/// everything asked from then on, whose work is spawned after the store.
/// A test counting only what follows the opening flips it there, once the
/// opening is closed (`support::session::CaptureSink::opened_graph` /
/// `opening_settled`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Recording {
    /// The commands the user asked for, and nothing else. The default:
    /// poll ticks would bury the operations somebody actually performed.
    #[default]
    UserOnly,
    /// Those and the session's own reads, from the opening's first
    /// command on.
    WithBackground,
}

impl Recording {
    fn background(self) -> bool {
        self == Self::WithBackground
    }
}

pub(super) struct CommandFeed {
    sink: Arc<dyn SessionSink>,
    next_id: AtomicU64,
    record_background: std::sync::atomic::AtomicBool,
    /// Invocations worth a row only if git says no
    /// ([`Kept::UnaskedUnlessItFails`]), held from the ask until the end
    /// decides; every end removes its entry.
    held: Mutex<HashMap<u64, Held>>,
    /// The latest reads git said no to that no row was kept of, newest last
    /// ([`Self::keep_row`]). A few: the failure a read ends in is told right
    /// behind git's end, and most are the caller's to take as an answer.
    unrecorded: Mutex<VecDeque<Unrecorded>>,
    /// The reads the session makes on its own that are failing now, by the
    /// word they fail under: one told at the first failure of a run
    /// (`RepoSession::fail_unasked`).
    failing: Mutex<HashSet<&'static str>>,
}

/// How many of them are held: more than the reads one refresh has going.
const UNRECORDED_HELD: usize = 16;

/// A row an unrecorded read left in hand: its start and its end both.
struct Unrecorded {
    start: Held,
    end: CommandEnd,
    waited_ms: u64,
    elapsed_ms: u64,
    message: String,
}

/// What a held invocation needs to become a row after the fact: the line
/// cannot be rebuilt at the end, and the clock is the ask's.
struct Held {
    display: String,
    full: String,
    at_ms: i64,
    operation: Option<OperationId>,
}

impl CommandFeed {
    pub(super) fn new(sink: Arc<dyn SessionSink>, recording: Recording) -> Self {
        Self {
            sink,
            // Ids start above zero so a log that has never spawned
            // anything cannot be answered by a default.
            next_id: AtomicU64::new(1),
            record_background: std::sync::atomic::AtomicBool::new(recording.background()),
            held: Mutex::new(HashMap::new()),
            unrecorded: Mutex::new(VecDeque::new()),
            failing: Mutex::default(),
        }
    }

    /// Whether `op` failing now is the first of a run.
    pub(super) fn begins_failing(&self, op: &'static str) -> bool {
        relock(&self.failing).insert(op)
    }

    /// `op` answered: the next failure begins a run.
    pub(super) fn stops_failing(&self, op: &'static str) {
        relock(&self.failing).remove(op);
    }

    /// Keeps the row of the read `error` ended, for a failure the screen
    /// sends the reader here about. Nothing where the row is in the log
    /// already (background reads recorded), nor for a failure no run of git
    /// carries ([`GitError::command`]).
    pub(super) fn keep_row(&self, error: &GitError) {
        let Some(command) = error.command() else {
            return;
        };
        let row = {
            let mut unrecorded = relock(&self.unrecorded);
            let at = unrecorded
                .iter()
                .rposition(|row| row.start.display == command);
            at.and_then(|at| unrecorded.remove(at))
        };
        let Some(row) = row else {
            return;
        };
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.start_held(id, row.start);
        self.sink.event(SessionEvent::CommandFinished {
            id,
            end: row.end,
            waited_ms: row.waited_ms,
            elapsed_ms: row.elapsed_ms,
            message: row.message,
        });
    }

    /// The start of an unasked run whose row is kept after all.
    fn start_held(&self, id: u64, held: Held) {
        self.sink.event(SessionEvent::CommandStarted {
            id,
            display: held.display,
            full: held.full,
            at_ms: held.at_ms,
            asked: false,
            operation: held.operation,
        });
    }

    pub(super) fn set_recording(&self, recording: Recording) {
        self.record_background
            .store(recording.background(), Ordering::Relaxed);
    }

    fn background(&self) -> bool {
        self.record_background.load(Ordering::Relaxed)
    }

    fn now_ms() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or_default()
    }
}

impl crate::process::CommandObserver for CommandFeed {
    fn records(&self, kept: Kept) -> bool {
        kept != Kept::Unasked || self.background()
    }

    fn started(
        &self,
        display: &str,
        full: &str,
        kept: Kept,
        operation: Option<OperationId>,
    ) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        if kept == Kept::UnaskedUnlessItFails && !self.background() {
            relock(&self.held).insert(
                id,
                Held {
                    display: display.to_string(),
                    full: full.to_string(),
                    at_ms: Self::now_ms(),
                    operation,
                },
            );
            return id;
        }
        self.sink.event(SessionEvent::CommandStarted {
            id,
            display: display.to_string(),
            full: full.to_string(),
            at_ms: Self::now_ms(),
            asked: kept == Kept::Asked,
            operation,
        });
        id
    }

    fn finished(&self, id: u64, end: CommandEnd, waited_ms: u64, elapsed_ms: u64, message: &str) {
        let held = relock(&self.held).remove(&id);
        if let Some(held) = held {
            if !end.said_no() {
                return;
            }
            // Start first, so the log builds the row it would have built
            // at the ask.
            self.start_held(id, held);
        }
        self.sink.event(SessionEvent::CommandFinished {
            id,
            end,
            waited_ms,
            elapsed_ms,
            message: message.to_string(),
        });
    }

    fn said_no_unrecorded(&self, run: UnrecordedNo<'_>) {
        let took = i64::try_from(run.waited_ms.saturating_add(run.elapsed_ms)).unwrap_or_default();
        let mut unrecorded = relock(&self.unrecorded);
        while unrecorded.len() >= UNRECORDED_HELD {
            unrecorded.pop_front();
        }
        unrecorded.push_back(Unrecorded {
            start: Held {
                display: run.display.to_string(),
                full: run.full.to_string(),
                at_ms: Self::now_ms() - took,
                operation: None,
            },
            end: run.end,
            waited_ms: run.waited_ms,
            elapsed_ms: run.elapsed_ms,
            message: run.message.to_string(),
        });
    }
}
