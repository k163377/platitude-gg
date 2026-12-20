//! The one write a run is waiting for, kept by the id its own ask was
//! given (rules-refs/app-ui.md「自動化の write barrier」).
//!
//! No event says which write is *yours*; only the id `RepoSession::submit`
//! hands back does, so the ask keeps it here inside that call
//! (`RepoTab::ask_session`) — or, for a press another model made
//! (`hub::ask_pressed`: a plan's run, a restore), at the drain that first
//! hears it (`TabMsg::Pressed`), ahead of every answer in that batch — and
//! every question afterwards is equality against it. Ids are not a
//! sequence (`OperationId`): `>=` would let another write's answer stand in
//! for this one.
//!
//! The tab keeps it because the harness presses through the product's
//! input path, which answers nothing; the tab lives on one thread, so the
//! arm, the ask and the read are one uninterrupted stretch. Another model's
//! press reaches the watch a drain later, so an ask of the tab's own in
//! between would be kept instead: a run presses one write per arm.
//!
//! [`WatchedWrite`] is the id, how far along it is and, once git answered,
//! the answer itself — kept until the next arm, so a run reads its own
//! answer whenever its sampler looks, not only on the notify that carried
//! it. [`WriteWatch`] adds what the run said about it, and waiting is read
//! from that stage, whatever sampler does the waiting. A breach ends the
//! run (`WriteContract.broke`) — one that could start over would
//! photograph a page its broken write never reached. Standing elsewhere
//! starts the whole watch over, the answer and a breach with it: what they
//! were about went with that session (`RepoTab::restand`).

use super::Answer;

/// What the watch is doing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) enum WatchedWrite {
    /// Nobody is watching: the ordinary application, and a run before its
    /// first arm.
    #[default]
    Asleep,
    /// The next write asked here — at the tab's door, or at another model's
    /// (`TabMsg::Pressed`) — is the one to keep. `turned_down`: the tab's
    /// door took nothing — the session is closed, or the tab turned the
    /// write away before it — unlike a press not yet in, which the watch
    /// cannot see. Another model's door that takes nothing tells the tab
    /// nothing: the watch stays armed.
    Armed { turned_down: bool },
    /// That ask was taken under this id, and these are the two boundaries
    /// behind it (`session::write` の三境界): git's answer, once it came, and
    /// whether everything it invalidated has been read again.
    Held {
        id: u64,
        answer: Option<Box<Answer>>,
        settled: bool,
    },
}

impl WatchedWrite {
    /// The next ask is the one to keep. Always allowed: only the run knows
    /// whether the write it gives up was one it was waiting for
    /// (`AutoActDriver.beginWrite`).
    pub(super) fn arm(&mut self) {
        *self = Self::Armed { turned_down: false };
    }

    /// A write was asked: at the tab's door, with what the queue gave back
    /// (`None` for nothing), or at another model's, heard on the feed.
    pub(super) fn asked(&mut self, id: Option<u64>) {
        // Nothing armed: keep what is held — the serial queue serves a
        // second ask after it.
        if !matches!(self, Self::Armed { .. }) {
            return;
        }
        *self = match id {
            Some(id) => Self::Held {
                id,
                answer: None,
                settled: false,
            },
            None => Self::Armed { turned_down: true },
        };
    }

    /// git answered the write under `id`: what it said is made (`said`)
    /// only where that is the write held, which an application nobody runs
    /// never has.
    pub(super) fn answered(&mut self, id: u64, said: impl FnOnce() -> Answer) {
        if let Self::Held {
            id: mine, answer, ..
        } = self
            && *mine == id
        {
            *answer = Some(Box::new(said()));
        }
    }

    /// Everything that write invalidated has been read again, and the
    /// models have drained it (`RepoTab::settle_drained`).
    pub(super) fn settled(&mut self, id: u64) {
        if let Self::Held {
            id: mine, settled, ..
        } = self
            && *mine == id
        {
            *settled = true;
        }
    }

    /// Whether the write being watched is through both boundaries.
    pub(super) fn through(&self) -> bool {
        matches!(
            self,
            Self::Held {
                answer: Some(_),
                settled: true,
                ..
            }
        )
    }

    /// git's answer to the write being watched, once it came.
    pub(super) fn answer(&self) -> Option<&Answer> {
        match self {
            Self::Held { answer, .. } => answer.as_deref(),
            _ => None,
        }
    }

    /// The id being watched, 0 while there is none — no write is ever
    /// taken under 0 (`OperationId`).
    pub(super) fn id(&self) -> u64 {
        match self {
            Self::Held { id, .. } => *id,
            _ => 0,
        }
    }

    /// Where the watch stands (`RepoTab.writeWatchStage`); each word names
    /// a different reason a barrier has not opened.
    pub(super) fn stage(&self) -> &'static str {
        match self {
            Self::Asleep => "asleep",
            Self::Armed { turned_down: false } => "armed",
            Self::Armed { turned_down: true } => "turned-down",
            Self::Held { answer: None, .. } => "held",
            Self::Held { settled: false, .. } => "answered",
            Self::Held { .. } => "settled",
        }
    }
}

/// What the run has said about the write the watch is carrying.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Stage {
    /// The run has announced nothing: the dispatch armed for whatever the
    /// verb writes on its way through.
    #[default]
    Dispatched,
    /// Armed, and the run's input has not gone in yet (a row still
    /// sought, a hold running, a question standing).
    Input,
    /// The input went in: the run is waiting.
    Pressed,
    /// The contract broke: nothing arms, nothing completes, until standing
    /// elsewhere starts the watch over.
    Broken,
}

/// A verb broke the contract. Words, which go into a failure line
/// with the verb's name beside them.
pub(super) type Breach = String;

/// The one write a run is waiting for, and what the run has said about it.
#[derive(Debug, Clone, Default)]
pub(super) struct WriteWatch {
    held: WatchedWrite,
    stage: Stage,
    /// What the run called the press it is waiting on, for the breach's
    /// words and the line a ceiling leaves.
    wanted: String,
}

impl WriteWatch {
    /// The next write asked here is the one to wait for. Answers with
    /// the breach where arming is one (the run is then broken); `None`
    /// when the run may go on. The breach is arming over a write the run
    /// is waiting out — over nothing, a write through, or one never
    /// pressed for is ordinary.
    pub(super) fn arm(&mut self, what: &str) -> Option<Breach> {
        if self.stage == Stage::Broken {
            return Some(self.wanted.clone());
        }
        if self.stage == Stage::Pressed && !self.held.through() {
            let breach = format!(
                "the write pressed for ({}) was still out: {} id {} — and {what} was armed over it",
                self.wanted,
                self.held.stage(),
                self.held.id()
            );
            self.stage = Stage::Broken;
            self.wanted = breach.clone();
            return Some(breach);
        }
        self.held.arm();
        self.stage = Stage::Input;
        what.clone_into(&mut self.wanted);
        None
    }

    /// The run's input has gone in (a press returned, a hold ran out, a
    /// question was answered); from here the run is waiting.
    pub(super) fn input_went(&mut self) {
        if self.stage == Stage::Input {
            self.stage = Stage::Pressed;
        }
    }

    /// The run moves on from the write it pressed for without waiting it
    /// out — a composite's door (`publish-new-go` adds the remote, then
    /// pushes), telling it apart from forgetting to wait. The id stays, so
    /// the diagnosis still names the write.
    pub(super) fn let_go(&mut self) {
        if self.stage == Stage::Pressed {
            self.stage = Stage::Dispatched;
        }
    }

    /// The contract broke on the run's side — an input path that answered
    /// neither true nor false, or a press that went in and the tab's door
    /// took nothing of (`WriteContract.went` / `taken`) — and the run ends.
    pub(super) fn broke(&mut self, breach: &str) {
        if self.stage != Stage::Broken {
            self.stage = Stage::Broken;
            breach.clone_into(&mut self.wanted);
        }
    }

    /// Where the run stands, for the line a ceiling leaves — `broken` past a
    /// breach.
    pub(super) fn run_stage(&self) -> &'static str {
        match self.stage {
            Stage::Dispatched => "dispatched",
            Stage::Input => "input",
            Stage::Pressed => "pressed",
            Stage::Broken => "broken",
        }
    }

    /// What the run called the press it is waiting on — or, once broken,
    /// the words the breach was said in.
    pub(super) fn wanted(&self) -> &str {
        &self.wanted
    }

    // --- the id side, passed through to the watch ----------------------

    pub(super) fn asked(&mut self, id: Option<u64>) {
        self.held.asked(id);
    }
    pub(super) fn answered(&mut self, id: u64, said: impl FnOnce() -> Answer) {
        self.held.answered(id, said);
    }
    pub(super) fn answer(&self) -> Option<&Answer> {
        self.held.answer()
    }
    pub(super) fn settled(&mut self, id: u64) {
        self.held.settled(id);
    }
    /// Whether the write waited for is through both boundaries and the
    /// contract holds.
    pub(super) fn through(&self) -> bool {
        self.stage != Stage::Broken && self.held.through()
    }
    pub(super) fn id(&self) -> u64 {
        self.held.id()
    }
    pub(super) fn stage(&self) -> &'static str {
        self.held.stage()
    }
}

/// An answer for a test to hand the watch; what it says is the next
/// tests' business.
#[cfg(test)]
fn said() -> Answer {
    Answer {
        op: "commit".to_string(),
        id: 1,
        landed: true,
        stopped: false,
        at_tip: false,
        error: String::new(),
        head_seq: 1,
        report: None,
        unreached: String::new(),
        own_words: String::new(),
    }
}

#[cfg(test)]
mod watched_write_tests {
    use super::{Answer, WatchedWrite, said};

    /// The answer of a write the watch does not hold: never made — a
    /// drain builds one only for the run's own (`WatchedWrite::answered`).
    fn not_this_ones() -> Answer {
        unreachable!("an answer made for a write the watch does not hold")
    }

    /// The run's own id is the lower one, so a barrier reading `>=` would
    /// open on the other.
    const MINE: u64 = 7;
    const THEIRS: u64 = 8;

    #[test]
    fn a_watch_nobody_armed_keeps_nothing() {
        let mut watch = WatchedWrite::default();
        assert_eq!(watch.stage(), "asleep");
        watch.asked(Some(MINE));
        assert_eq!(watch.stage(), "asleep", "the ordinary application");
        assert!(!watch.through());
    }

    #[test]
    fn the_ask_that_follows_the_arm_is_the_one_kept() {
        let mut watch = WatchedWrite::default();
        watch.arm();
        assert_eq!(watch.stage(), "armed");
        assert_eq!(watch.id(), 0, "nothing has been accepted yet");

        watch.asked(Some(MINE));
        assert_eq!(watch.stage(), "held");
        assert_eq!(watch.id(), MINE);
        assert!(!watch.through());
    }

    #[test]
    fn another_writes_answer_does_not_pass_for_this_one() {
        let mut watch = WatchedWrite::default();
        watch.arm();
        watch.asked(Some(MINE));

        watch.answered(THEIRS, not_this_ones);
        watch.settled(THEIRS);
        assert_eq!(watch.stage(), "held", "neither boundary is this write's");
        assert!(!watch.through());

        watch.answered(MINE, said);
        assert_eq!(watch.stage(), "answered");
        assert!(!watch.through(), "the reads behind it are still out");

        watch.settled(MINE);
        assert_eq!(watch.stage(), "settled");
        assert!(watch.through());
    }

    /// The same with the run's own id the higher one: neither direction
    /// of the comparison is the test on its own.
    #[test]
    fn nor_does_an_earlier_numbered_ones() {
        let mut watch = WatchedWrite::default();
        watch.arm();
        watch.asked(Some(THEIRS));

        watch.answered(MINE, not_this_ones);
        watch.settled(MINE);
        assert!(!watch.through());
        assert_eq!(watch.answer(), None, "nor its answer");

        watch.answered(THEIRS, said);
        watch.settled(THEIRS);
        assert!(watch.through());
    }

    /// A press that goes in ticks after the arm (a hold, a dialog) waits
    /// in `armed`, which tells "not landed" from "the queue took nothing".
    #[test]
    fn an_ask_that_takes_its_time_is_still_the_one_kept() {
        let mut watch = WatchedWrite::default();
        watch.arm();
        assert_eq!(watch.stage(), "armed");
        // A write nobody here pressed answers during the hold; nothing is
        // held, so nothing moves.
        watch.answered(THEIRS, not_this_ones);
        watch.settled(THEIRS);
        assert_eq!(watch.stage(), "armed");

        watch.asked(Some(MINE));
        watch.answered(MINE, said);
        watch.settled(MINE);
        assert!(watch.through());
    }

    /// Its own word, because a run reading "armed" is still waiting for
    /// its press to land and one reading this is not.
    #[test]
    fn an_ask_the_queue_turned_down_says_so() {
        let mut watch = WatchedWrite::default();
        watch.arm();
        watch.asked(None);
        assert_eq!(watch.stage(), "turned-down", "an answer, not a wait");
        assert!(!watch.through());
    }

    /// Every run arms twice (at the dispatch and at the press), often over
    /// a write nobody pressed for; whether giving it up is a mistake is the
    /// run's question. Refusing here fails verbs whose own menu read is
    /// still out when they press.
    #[test]
    fn arming_again_takes_the_watch_off_whatever_it_held() {
        let mut watch = WatchedWrite::default();
        watch.arm();
        watch.arm();
        assert_eq!(watch.stage(), "armed");

        // …over a write still out, and over one that is through.
        let mut watch = WatchedWrite::default();
        watch.arm();
        watch.asked(Some(THEIRS));
        watch.arm();
        assert_eq!(watch.stage(), "armed");
        assert_eq!(watch.id(), 0, "and it is holding nothing again");

        watch.asked(Some(MINE));
        watch.answered(MINE, said);
        watch.settled(MINE);
        watch.arm();
        assert_eq!(watch.stage(), "armed");
    }

    /// The answer is the run's to read whenever it looks: another write's
    /// answer neither takes its place nor stands in before it, and it
    /// stays past the settle until the run arms again.
    #[test]
    fn the_answer_kept_is_this_writes_until_the_next_arm() {
        let refused = Answer {
            landed: false,
            error: "rejected".to_string(),
            ..said()
        };
        let mut watch = WatchedWrite::default();
        watch.arm();
        watch.asked(Some(MINE));
        watch.answered(THEIRS, not_this_ones);
        assert_eq!(
            watch.answer(),
            None,
            "another write's answer is not this one"
        );

        watch.answered(MINE, || refused.clone());
        watch.answered(THEIRS, not_this_ones);
        watch.settled(MINE);
        assert_eq!(watch.answer(), Some(&refused));

        watch.arm();
        assert_eq!(watch.answer(), None, "a new arm waits for a new answer");
    }

    #[test]
    fn an_ask_nothing_is_armed_for_goes_by() {
        let mut watch = WatchedWrite::default();
        watch.arm();
        watch.asked(Some(MINE));
        watch.asked(Some(THEIRS));
        assert_eq!(watch.id(), MINE, "the watch keeps its own");

        watch.answered(MINE, said);
        watch.settled(MINE);
        watch.asked(Some(THEIRS));
        assert_eq!(watch.id(), MINE, "and goes on holding it once through");
        assert!(watch.through());
    }
}

#[cfg(test)]
mod contract_tests {
    use super::*;

    const MINE: u64 = 7;
    const THEIRS: u64 = 8;

    /// A run that armed, pressed, and is waiting on its write.
    fn waiting() -> WriteWatch {
        let mut watch = WriteWatch::default();
        assert_eq!(watch.arm("press"), None);
        watch.asked(Some(MINE));
        watch.input_went();
        assert_eq!(watch.run_stage(), "pressed");
        watch
    }

    /// Waiting is read from ids and stages, not from the shared barrier's
    /// timer — `line-back` waits from a sampler of its own.
    #[test]
    fn arming_over_the_write_this_run_is_waiting_out_is_the_breach() {
        let mut watch = waiting();
        let breach = watch.arm("second").expect("the first was still out");
        assert!(breach.contains("press"), "it names the press: {breach}");
        assert!(breach.contains("id 7"), "and the write: {breach}");
        assert!(breach.contains("second"), "and what was armed: {breach}");
        assert_eq!(watch.run_stage(), "broken");
    }

    #[test]
    fn a_write_answered_but_not_settled_is_still_out() {
        let mut watch = waiting();
        watch.answered(MINE, said);
        assert!(watch.arm("second").is_some());
        assert_eq!(watch.run_stage(), "broken");
    }

    /// How `line-back` stages three writes.
    #[test]
    fn arming_after_the_write_is_through_is_ordinary() {
        let mut watch = waiting();
        watch.answered(MINE, said);
        watch.settled(MINE);
        assert!(watch.through());
        assert_eq!(watch.arm("second"), None);
        assert_eq!(watch.run_stage(), "input");
    }

    #[test]
    fn arming_over_a_write_this_run_never_pressed_for_is_ordinary() {
        let mut watch = WriteWatch::default();
        watch.arm("open the menu");
        watch.asked(Some(THEIRS));
        assert_eq!(watch.run_stage(), "input", "nothing was announced");

        assert_eq!(watch.arm("press"), None);
        assert_ne!(watch.run_stage(), "broken");
    }

    #[test]
    fn a_run_that_says_it_is_moving_on_may_arm_again() {
        let mut watch = waiting();
        watch.let_go();
        assert_eq!(watch.run_stage(), "dispatched");
        assert_eq!(
            watch.id(),
            MINE,
            "the write is still out there, and the diagnosis still names it"
        );

        assert_eq!(watch.arm("second"), None);
        assert_ne!(watch.run_stage(), "broken");
    }

    #[test]
    fn a_broken_run_cannot_be_armed_again() {
        let mut watch = waiting();
        let first = watch.arm("second").expect("the breach");

        let again = watch.arm("third").expect("still refused");
        assert_eq!(again, first, "and the words are the first ones, not new");
        assert_eq!(watch.run_stage(), "broken", "and it did not go back");
    }

    #[test]
    fn a_broken_run_cannot_be_talked_out_of_it() {
        let mut watch = waiting();
        let id = watch.id();
        watch.arm("second");

        watch.let_go();
        watch.input_went();
        watch.answered(id, said);
        watch.settled(id);
        assert_eq!(watch.run_stage(), "broken");
        assert!(
            !watch.through(),
            "and the barrier it was waiting on never opens"
        );
    }

    /// A breach only the run saw: an input path that answered neither true
    /// nor false.
    #[test]
    fn a_breach_the_run_saw_ends_it_too() {
        let mut watch = waiting();
        watch.broke("the input path answered undefined");
        assert_eq!(watch.run_stage(), "broken");
        assert!(watch.wanted().contains("answered undefined"));
        assert!(watch.arm("second").is_some(), "and nothing arms past it");
    }
}
