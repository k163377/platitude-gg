use std::collections::VecDeque;
use std::sync::Arc;

use qtbridge::{QListModel, QListModelBase, QModelItem, QObjectHolder, qobject};

use platitude_core::session::Recording;

use qtbridge::qtbridge_type_lib::QVariantMap;

use crate::encode::{
    Fields, Optional, Record, Runs, bridge_id, field, plain_byte, plain_char, plain_ranges,
};
use crate::hub::{CommandMsg, Feed};

use super::text_position::{LayoutPosition, Selection, SourcePosition};
use super::{impl_notify_runs, push_run, qml_register};

mod selection;
#[cfg(test)]
mod tests;

use selection::clock_of;

// ---------------------------------------------------------------------------
// CommandsModel: the git invocations this tab made, newest last. In memory
// only (P3-確認事項「コマンドログに保存が無い」).
// ---------------------------------------------------------------------------

/// Rows kept per tab. The oldest fall off the end.
const KEEP: usize = 500;

/// Writes whose records the log remembers having taken in. The tab asks
/// after the few it saw settle last (`RepoTab::settled_writes`), so this
/// only has to reach further back than they do.
const KEEP_RECEIPTS: usize = 64;

#[derive(QModelItem, Default, Clone)]
pub struct CommandItem {
    /// When this went out, `HH:mm:ss` in the reader's zone
    /// (`selection::clock_of`) — made here so the copied clock is the one
    /// on screen.
    clock: String,
    /// Everything after the program name (`push origin main`); the row
    /// draws `git` itself.
    args: String,
    /// The same command with everything that is always applied spelled
    /// out, as it would be typed to do the same thing: what the row's hover
    /// says (`CommandRowDelegate`). The panel's own copy takes the drawn
    /// line (`selection::Line`).
    full: String,
    /// "running" | "ok" | "failed"
    status: String,
    /// The right-hand word for a command that did not go through
    /// ("exit 1", "timed out"); empty when it did.
    result: String,
    /// How long it took, in the unit it reads best in.
    duration: String,
    /// git's own parting words. Only failures show it.
    output: String,
    /// This row's share of the reader's selection (`selection::spell`);
    /// none on a row it does not reach.
    sel: Optional<CommandWash>,
}

/// One row's share of the reader's selection, as the delegate reads it:
/// each column's runs (`encode::plain_ranges`, empty where the column holds
/// none of it), and whether the line is taken end to end — which brings
/// git's own words with it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CommandWash {
    pub clock: Runs,
    pub command: Runs,
    pub outcome: Runs,
    pub whole: bool,
}

impl Record for CommandWash {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("clock", &self.clock)
            .put("command", &self.command)
            .put("outcome", &self.outcome)
            .put("whole", &self.whole)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            clock: field(map, "clock")?,
            command: field(map, "command")?,
            outcome: field(map, "outcome")?,
            whole: field(map, "whole")?,
        })
    }
}

impl platitude_core::mem::Footprint for CommandWash {
    fn heap_bytes(&self) -> usize {
        self.clock.heap_bytes() + self.command.heap_bytes() + self.outcome.heap_bytes()
    }
}

/// A row's invocation: the id its end arrives under, whether the reader
/// asked for it (an unasked fetch's row raises nothing —
/// デザイン規約 §git が言ったことを読む場所), and the write it ran under (0
/// for none). `run` is part of the key because the log outlives a session
/// (`CommandMsg`).
struct Invocation {
    run: u64,
    id: u64,
    asked: bool,
    operation: u64,
    /// Stopped from this end: git refused nothing in it.
    stopped: bool,
}

#[derive(Default)]
pub struct CommandsModel {
    rows: Vec<CommandItem>,
    /// One per row, beside the rows because QML has no use for them.
    ids: Vec<Invocation>,
    running: bool,
    /// Whether the last command the reader asked for failed, and nobody
    /// else on screen has told it (`note_reported`), or a read failed since
    /// the log was last cleared (`read_failed`).
    failed: bool,
    /// A read failed (`note_read_failed`).
    read_failed: bool,
    /// The write whose row set `failed`.
    failed_operation: u64,
    /// The writes a report has told the failure of, in the id the screen
    /// reads (`bridge_id`), newest last (`note_reported`). Bounded as the
    /// receipts are: a report reaches back only as far as the answers in
    /// hand.
    reported: VecDeque<i32>,
    background_reads: bool,
    /// Minutes to add to local time to reach UTC
    /// (`Date.getTimezoneOffset()`); stamps the rows that arrive from here on.
    zone_minutes: i32,
    /// The selection, none while nothing is selected. Its ends are kept
    /// as pressed: on a row whose command is still running, the outcome
    /// column names a byte past the line (the tab before it is not there
    /// yet), which `SelectionEnds::bytes_on` cuts where a row is read.
    selection: Option<Selection>,
    feed: Option<Arc<Feed<CommandMsg>>>,
    held: crate::harness::HeldRecords,
    tab_id: i32,
    /// The row a link sent the reader to (`send_to`), none before one and
    /// where it named no row here. Moves with the row, and goes with it.
    sent: Option<usize>,
    /// The writes whose every command this log has taken in, oldest first
    /// (`CommandMsg::Settled`): what a write's records being in reads off,
    /// however many rows it left — none included.
    receipts: VecDeque<u64>,
}

impl QListModel for CommandsModel {
    type Item = CommandItem;

    fn len(&self) -> usize {
        self.rows.len()
    }
    fn get(&self, index: usize) -> Option<&CommandItem> {
        self.rows.get(index)
    }
    fn set_unnotified(&mut self, index: usize, value: CommandItem) -> bool {
        match self.rows.get_mut(index) {
            Some(slot) => {
                *slot = value;
                true
            }
            None => false,
        }
    }
    fn remove_unnotified(&mut self, index: usize) -> CommandItem {
        self.ids.remove(index);
        self.rows.remove(index)
    }
    fn push_unnotified(&mut self, value: CommandItem) {
        self.rows.push(value);
    }
    fn reset_unnotified(&mut self) {
        self.rows.clear();
        self.ids.clear();
    }
}

impl_notify_runs!(CommandsModel);

/// Milliseconds in the unit they read best in.
fn humanize(ms: i64) -> String {
    if ms < 1000 {
        format!("{ms} ms")
    } else {
        format!("{}.{:02} s", ms / 1000, (ms % 1000) / 10)
    }
}

/// What follows the program's name in a command as core spells it
/// (`CommandItem::args`).
fn args_of(display: &str) -> &str {
    display.split_once(' ').map_or(display, |(_, rest)| rest)
}

/// What a row shows for time: the run, and beside it any time before the
/// spawn (what that goes on: `SessionEvent::CommandFinished`) — kept apart
/// because git answers for the run alone.
fn spent(elapsed_ms: i64, waited_ms: i64) -> String {
    if waited_ms > 0 {
        format!("{} (queued {})", humanize(elapsed_ms), humanize(waited_ms))
    } else {
        humanize(elapsed_ms)
    }
}

#[qobject(Base = QListModel, ConvertToCamelCase, NoQmlElement)]
impl CommandsModel {
    qproperty!("running", Member = running, Notify = changed);
    qproperty!("failed", Member = failed, Notify = changed);
    // The row the reader was last sent to, -1 for none (`send_to`).
    qproperty!("sentRow", Read = sent_row, Notify = changed);
    fn sent_row(&self) -> i32 {
        self.sent
            .and_then(|row| i32::try_from(row).ok())
            .unwrap_or(-1)
    }
    qproperty!(
        "backgroundReads",
        Member = background_reads,
        Notify = changed
    );

    #[qsignal]
    fn changed(&mut self);

    /// A command the user asked for failed; a background read failing
    /// stays quiet (デザイン規約 §git が言ったことを読む場所).
    ///
    /// Do not raise the panel on this: whether the operation failed is its
    /// own answer's to say, on the tab's feed, which drains in no fixed
    /// order with this one (`RepoPage`). Read for bringing the newest row
    /// into view (`CommandsPane`).
    #[qsignal]
    fn failure(&mut self);

    /// A failed row came in of a write a report has already told
    /// (`note_reported`): the place the report's seat points at is here now
    /// (`RepoPage.blinkCommands`).
    #[qsignal]
    fn reported_failed(&mut self);

    #[qslot]
    fn attach(&mut self, tab_id: i32) {
        self.held = crate::harness::HeldRecords::from_knobs();
        self.tab_id = tab_id;
        let consumer = crate::hub::Wake::drain(self, Self::drain);
        self.feed = crate::hub::attach_feed(tab_id, |f| &f.commands, consumer);
    }

    /// Empties the log. Only the record goes; nothing about the
    /// repository changes.
    #[qslot]
    fn clear(&mut self) {
        self.reset();
        self.running = false;
        self.failed = false;
        self.read_failed = false;
        self.sent = None;
        // Left standing, the selection would name rows that arrive later.
        self.forget_selection();
        self.changed();
    }

    /// A read failed and the page told it (`RepoPage.tellReadFailure`): its
    /// row is no write's and raises no mark of its own (`mark_outcome`), and
    /// the notice sends the reader here without naming what git said. A read
    /// that goes on failing is told once (`RepoSession::fail_unasked`), so a
    /// write that goes through leaves the mark: it says nothing of the read.
    #[qslot]
    fn note_read_failed(&mut self) {
        self.read_failed = true;
        self.failed = true;
        self.changed();
    }

    /// A report on screen told the failure of the write `operation`
    /// (an answer's `id`; デザイン規約 §git が言ったことを読む場所「報
    /// せの種類に当たる断りでは開かない」): its failed rows raise no mark —
    /// one already here goes quiet, one still to come arrives quiet, as the
    /// report and the rows come down separate feeds in no fixed order. Only
    /// the mark: the row keeps git's words and its red edge as the record.
    /// Matched by the write, never counted, so a write with no failed row —
    /// turned down here with nothing refused by git, or its rows gone with a
    /// session the tab left — quiets nobody else's failure. Answers whether
    /// a failed row of it is in the log now.
    #[qslot]
    fn note_reported(&mut self, operation: i32) -> bool {
        self.reported.push_back(operation);
        if self.reported.len() > KEEP_RECEIPTS {
            self.reported.pop_front();
        }
        if self.failed && bridge_id(self.failed_operation) == operation {
            self.failed = self.read_failed;
            self.changed();
        }
        self.rows.iter().zip(&self.ids).any(|(row, invocation)| {
            invocation.asked
                && bridge_id(invocation.operation) == operation
                && row.status == "failed"
        })
    }

    /// A link to the log was pressed (`RepoPage.raiseCommands`): finds the
    /// failed row it is about, so the panel comes up on that one rather
    /// than on the newest — with several failures unread, another's. `place`
    /// is the link's own spelling (`Words.commandsAt`): `write/<id>` for a
    /// write's, `run/<command>` for a read's, which no write carries; the
    /// newest that fits, the one a repeat left. Empty, or a row cleared or
    /// fallen off the end: none, and the link names the panel alone.
    #[qslot]
    fn send_to(&mut self, place: String) {
        self.sent = self.failed_at(&place);
        self.changed();
    }

    /// How many rows the log holds, for the automation
    /// (`_PGG_AUTO_ACT=commands-copy`): `ListView.count` lags the model in
    /// the frame a press lands in.
    #[qslot]
    fn rows_held(&self) -> i32 {
        i32::try_from(self.rows.len()).unwrap_or(i32::MAX)
    }

    /// The machine's UTC offset (`selection::clock_of`), sent when the tab
    /// attaches and whenever the panel comes up, so a change of offset
    /// reaches the rows that arrive afterwards. The model stamps the clock
    /// itself (the `clock` role); only the zone comes from the screen, as
    /// `std::time` knows UTC alone.
    #[qslot]
    fn set_zone_minutes(&mut self, minutes: i32) {
        self.zone_minutes = minutes;
    }

    /// The text of one of a row's three columns, for the pane to lay out
    /// (`LineRuler`).
    #[qslot]
    fn column_text(&self, row: i32, column: i32) -> String {
        self.column(row, selection::Column::of(column))
    }

    // A negative row, byte or place names nothing (`text_position`): it
    // answers 0, and moves nothing.

    /// Which byte of a row's line a press landed on, given the column and
    /// the place in it the pane measured; pixels stop at the pane.
    #[qslot]
    fn hit_at(&self, row: i32, column: i32, place: i32) -> i32 {
        let column = selection::Column::of(column);
        LayoutPosition::new(row, place).map_or(0, |position| self.hit(column, position))
    }

    /// A press landed: the selection starts here and holds nothing yet.
    #[qslot]
    fn begin_select(&mut self, row: i32, at: i32) {
        let Some(position) = SourcePosition::new(row, at) else {
            return;
        };
        if self.start_select(position) {
            self.changed();
        }
    }

    /// The hand has moved to here.
    #[qslot]
    fn extend_select(&mut self, row: i32, at: i32) {
        let Some(position) = SourcePosition::new(row, at) else {
            return;
        };
        if self.drag_select(position) {
            self.changed();
        }
    }

    /// A double-click: the word under the pointer becomes the selection
    /// (`take_word`). `place` is the place in `column` of the character
    /// the pointer is over (`LineRuler.unitAt`), not a boundary.
    #[qslot]
    fn select_word(&mut self, row: i32, column: i32, place: i32) {
        let Some(position) = LayoutPosition::new(row, place) else {
            return;
        };
        if self.take_word(selection::Column::of(column), position) {
            self.changed();
        }
    }

    #[qslot]
    fn clear_select(&mut self) {
        if self.drop_selection() {
            self.changed();
        }
    }

    /// What Ctrl+C puts on the clipboard: the lines the selection covers,
    /// cut at its two ends, with git's own words under the ones taken
    /// whole.
    #[qslot]
    fn selection_text(&self) -> String {
        self.copied()
    }

    /// Also record the reads the session makes on its own. Applies to
    /// commands spawned from here on — what has already run is gone.
    #[qslot]
    fn set_background_reads(&mut self, on: bool) {
        self.background_reads = on;
        let recording = if on {
            Recording::WithBackground
        } else {
            Recording::UserOnly
        };
        crate::hub::with_session(self.tab_id, |s| s.set_recording(recording));
        self.changed();
    }

    /// Automation: lowers the harness's hold on the log's records
    /// (`_PGG_FAULT_HOLD_RECORDS`) and takes in what it held, answering how
    /// many messages that was, or nothing where no hold stood.
    #[qslot]
    fn let_records_through(&mut self) -> Optional<i32> {
        let held = self.held.release();
        if held.is_some() {
            self.drain();
        }
        Optional::new(held)
    }

    /// Whether every command the write with this id ran is in the log —
    /// the log's own receipt for it, not a row found: a write runs any
    /// number of commands, none included (`CommandMsg::Settled`).
    #[qslot]
    fn recorded(&self, operation: i32) -> bool {
        u64::try_from(operation).is_ok_and(|operation| self.receipts.contains(&operation))
    }

    /// How many of the log's rows the write with this id ran.
    #[qslot]
    fn rows_of(&self, operation: i32) -> i32 {
        let Ok(operation) = u64::try_from(operation) else {
            return 0;
        };
        let rows = self
            .ids
            .iter()
            .filter(|got| got.operation == operation)
            .count();
        i32::try_from(rows).unwrap_or(i32::MAX)
    }
}
qml_register!(CommandsModel, "CommandsModel", singleton = false);

impl CommandsModel {
    fn drain(&mut self) {
        let Some(feed) = self.feed.clone() else {
            return;
        };
        let messages = self.held.through(feed.drain());
        if self.take_in(messages) {
            self.changed();
        }
        if crate::harness::memprobe::enabled() {
            crate::harness::memprobe::note("command-rows", self.tab_id, &self.rows);
        }
    }

    /// The mark after the row at `index` ended, `ok` or not. An unasked
    /// command leaves its row only: a failed one is the page's to tell
    /// (`note_read_failed`), a fetch nobody pressed the button's. A failed
    /// row of a write a report has told raises no mark, and says it came
    /// (`note_reported`).
    fn mark_outcome(&mut self, index: usize, ok: bool) {
        let Some(invocation) = self.ids.get(index) else {
            return;
        };
        if !invocation.asked {
            return;
        }
        let operation = invocation.operation;
        let told = self.reported.contains(&bridge_id(operation));
        self.failed = self.read_failed || !ok && !told;
        if ok {
            return;
        }
        self.failed_operation = operation;
        self.failure();
        if told {
            self.reported_failed();
        }
    }

    /// The newest failed row `place` names (`send_to`), but for one stopped
    /// from this end.
    fn failed_at(&self, place: &str) -> Option<usize> {
        let (kind, what) = place.split_once('/')?;
        let failed = |fits: &dyn Fn(&CommandItem, &Invocation) -> bool| {
            self.rows
                .iter()
                .zip(&self.ids)
                .rposition(|(row, invocation)| {
                    row.status == "failed" && !invocation.stopped && fits(row, invocation)
                })
        };
        match kind {
            // 0 is no write's: the rows of reads carry it.
            "write" => {
                let write: i32 = what.parse().ok().filter(|id| *id != 0)?;
                failed(&|_, invocation| bridge_id(invocation.operation) == write)
            }
            "run" => {
                let args = args_of(what);
                failed(&|row, _| row.args == args)
            }
            _ => None,
        }
    }

    /// Applies what the feed brought, in its order; answers whether a row
    /// or the log's state moved.
    fn take_in(&mut self, messages: Vec<CommandMsg>) -> bool {
        let mut touched = false;
        for msg in messages {
            match msg {
                CommandMsg::Started {
                    run,
                    id,
                    display,
                    full,
                    at_ms,
                    asked,
                    operation,
                } => {
                    let mut gone = 0;
                    while self.rows.len() >= KEEP {
                        self.remove(0);
                        gone += 1;
                    }
                    if gone > 0 {
                        self.shift_selection(gone);
                        self.sent = self.sent.and_then(|row| row.checked_sub(gone));
                    }
                    self.ids.push(Invocation {
                        run,
                        id,
                        asked,
                        operation,
                        stopped: false,
                    });
                    let args = args_of(&display).to_string();
                    self.push(CommandItem {
                        clock: clock_of(at_ms, self.zone_minutes),
                        args,
                        full,
                        status: "running".to_string(),
                        ..Default::default()
                    });
                    self.running = true;
                    touched = true;
                }
                CommandMsg::Finished {
                    run,
                    id,
                    code,
                    note,
                    answered,
                    stopped,
                    waited_ms,
                    elapsed_ms,
                    message,
                } => {
                    // From the end: it is nearly always the last row.
                    let Some(index) = self
                        .ids
                        .iter()
                        .rposition(|got| got.id == id && got.run == run)
                    else {
                        continue;
                    };
                    let Some(row) = self.rows.get(index).cloned() else {
                        continue;
                    };
                    // A command asked to answer by its exit code has not
                    // failed by answering.
                    let ok = answered || code == Some(0);
                    if let Some(invocation) = self.ids.get_mut(index) {
                        invocation.stopped = stopped;
                    }
                    self.set(
                        index,
                        CommandItem {
                            status: if ok { "ok" } else { "failed" }.to_string(),
                            result: match (ok, code) {
                                (true, _) => String::new(),
                                (false, Some(code)) => format!("exit {code}"),
                                (false, None) => note,
                            },
                            duration: spent(elapsed_ms, waited_ms),
                            output: message,
                            ..row
                        },
                    );
                    // The line grew its outcome, so re-spell the wash; the
                    // `set` above carried the old one.
                    if self.respell_row(index) {
                        self.notify_runs(std::iter::once(index..=index));
                    }
                    // "Still running" is about the whole list: a fetch
                    // can outlive the write that started it.
                    self.running = self.rows.iter().any(|r| r.status == "running");
                    touched = true;
                    if !stopped {
                        self.mark_outcome(index, ok);
                    }
                }
                CommandMsg::Settled { operation } => {
                    self.receipts.push_back(operation);
                    if self.receipts.len() > KEEP_RECEIPTS {
                        self.receipts.pop_front();
                    }
                }
            }
        }
        touched
    }
}

impl platitude_core::mem::Footprint for CommandItem {
    fn heap_bytes(&self) -> usize {
        self.clock.heap_bytes()
            + self.args.heap_bytes()
            + self.full.heap_bytes()
            + self.status.heap_bytes()
            + self.result.heap_bytes()
            + self.duration.heap_bytes()
            + self.output.heap_bytes()
            + self.sel.heap_bytes()
    }
}
