//! One write's answer: what the tab keeps of it for the notify that carried
//! it (`RepoTab::write_answers`), and the records QML reads it as.
//!
//! **A notify's answers go to the page three ways, each on its own**: every
//! refusal it tells, in the order they came (`refusals()`); every answer
//! of this worktree's writes, for what its kind of write means
//! (`answerMeanings()`); and a press's own answer with what only that press
//! knew — the editor's commit (`commitAnswer()`), the branches' pushes
//! (`pushAnswers()`), a run's own write (`watchedAnswer()`) … Which answer
//! goes where is decided here, one function a way
//! (`&WriteAnswer -> Option<record>`), a press's reading the press the
//! answer was handed by id (`ops::Answers`); nothing crosses as a place in
//! a list, and a slot only collects what its function takes. Every record
//! carries the same answer fields, written once ([`Answer::fields`]), with
//! what only its way knows beside them, flat.

use platitude_core::{Oid, OperationKind};
use qtbridge::qtbridge_type_lib::QVariantMap;

use crate::encode::{Fields, Record, bridge_id, field, has_field, optional_record};
use crate::hub::TabMsg;
use crate::ops::{Answered, Asked, Carry, NameBox, Renamed, TagPair};

use super::Reported;

/// One write's answer as it arrived, named on this side of the bridge as
/// `settle_write` names it, and the press here whose own answer it is.
#[derive(Debug, Clone)]
pub(super) struct WriteAnswer {
    /// The id the queue took the write under — what the command log's rows
    /// of it carry (`CommandsModel.noteReported`).
    pub(super) id: u64,
    /// Which write — the type itself; the word QML reads is made at the
    /// record (`op`).
    pub(super) kind: OperationKind,
    pub(super) landed: bool,
    /// git stopped part-way and left the operation standing.
    pub(super) stopped: bool,
    /// It left a commit at the tip to go to.
    pub(super) at_tip: bool,
    /// It landed, and `error` is what failed behind the landing
    /// (`TabMsg::WriteFailedBehind`): `landed` is false.
    pub(super) failed_behind: bool,
    /// What it made of the commits it laid again, old beside new
    /// (`TabMsg::WriteRewrote`).
    pub(super) rewrote: Vec<(Oid, Oid)>,
    /// git's own words where it was refused, empty where it landed.
    pub(super) error: String,
    /// What this application says of it where the command log has no row
    /// with the words (`TabMsg::WriteState`).
    pub(super) own_words: String,
    /// The first report of HEAD after the write
    /// (`TabMsg::WriteState::head_seq`).
    pub(super) head_seq: u64,
    /// Who refused it — the far side, a hook, this end. None where no kind
    /// of report names the failure (デザイン規約 §答えの要らない報せ).
    pub(super) report: Option<Reported>,
    /// Refused, git kept what it made all the same: a worktree whose
    /// `post-checkout` failed (`ReportKind::WorktreeHookFailed`).
    pub(super) kept: bool,
    /// The press here it answers, with what it asked (`ops::Answers`).
    pub(super) press: Option<Answered>,
    /// Answered by a session the tab has left (`TabMsg::LeftAnswered`).
    pub(super) left: bool,
}

impl WriteAnswer {
    /// Whether what it asked for stands, whatever failed behind it.
    fn went_in(&self) -> bool {
        self.landed || self.failed_behind
    }

    /// What the press it answers asked, where one here waited on it.
    pub(super) fn asked(&self) -> Option<&Asked> {
        self.press.as_ref().map(|press| &press.asked)
    }

    /// What the write made of the commit `reading`, for the page to go on
    /// reading it as (`RepoTab.rewrittenBy`) — told however the rest of the
    /// write went (`SessionEvent::WriteRewrote`). But a reword that answers
    /// a failure moves nobody: its boxes stay open on the commit, the words
    /// in them to save again (`DetailsPane.settleSaving`).
    pub(super) fn made_of(&self, reading: Oid) -> Option<Oid> {
        if self.kind == OperationKind::Reword && !self.landed {
            return None;
        }
        let found = self.rewrote.iter().find(|(old, _)| *old == reading);
        found.map(|(_, new)| *new)
    }

    /// A refusal the page tells (`refusals()`), whichever press it answers
    /// or none: every write git turned down, but a plain delete's that only
    /// git said no to — the menu turns its row into the held `-D`, and **the
    /// row is the answer** (git measures against the upstream, so a refusal
    /// need not mean commits would be lost). Its far side keeping the
    /// branch, which the row cannot answer, comes with a report and is told.
    pub(super) fn told_refusal(&self) -> bool {
        !self.landed
            && (self.report.is_some() || !matches!(self.asked(), Some(Asked::BranchDelete { .. })))
    }

    /// The name a pop brings back, where its changes went in
    /// (`poppedLabel()`): where it landed, and where git turned its new files
    /// down part way once the rest was in (`stash-half`) — the work is in
    /// the tree either way.
    pub(super) fn popped(&self) -> Option<&str> {
        let in_tree = self.landed
            || self
                .report
                .as_ref()
                .is_some_and(|report| report.kind == "stash-half");
        self.asked()?.popped(in_tree)
    }
}

/// One write's answer as QML reads it, whoever asks: `op` which write
/// (`OperationKind::label`), `id` the id it was taken under, as the command
/// log's rows of it carry it (`CommandsModel.noteReported`), `landed`,
/// `stopped` (git stopped part-way and
/// left the operation standing), `atTip` (it left a commit at the tip to go
/// to), `error` (git's own words, empty where it landed), `headSeq` (the
/// first report of HEAD after it, `WorktreeModel.headSeq`), `report` (who
/// refused it — left out where no kind of report names the failure), and
/// for those what the notice says under the write's name (`tellFailure`):
/// `unreached` (what kept the remote out of reach, `ReportWords.writeFailedWhy`),
/// `ownWords` (this application's own words, no row of the log having any),
/// each empty where it has nothing to say.
///
/// `landed`, not `failed`: a field misspelled reads `undefined`, which
/// reads as a refusal in every landing a run makes — not as a landing in a
/// refusal it seldom makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub(super) op: String,
    pub(super) id: i32,
    pub(super) landed: bool,
    pub(super) stopped: bool,
    pub(super) at_tip: bool,
    pub(super) error: String,
    pub(super) head_seq: i32,
    pub(super) report: Option<Reported>,
    pub(super) unreached: String,
    pub(super) own_words: String,
}

impl Answer {
    pub(super) fn of(answer: &WriteAnswer) -> Self {
        Self {
            op: answer.kind.label().to_string(),
            id: bridge_id(answer.id),
            landed: answer.landed,
            stopped: answer.stopped,
            at_tip: answer.at_tip,
            error: answer.error.clone(),
            head_seq: bridge_id(answer.head_seq),
            report: answer.report.clone(),
            unreached: TabMsg::unreached_word(&answer.error),
            own_words: answer.own_words.clone(),
        }
    }

    /// A refusal the page tells, whoever's it is (`refusals()`).
    pub(super) fn refusal(answer: &WriteAnswer) -> Option<Self> {
        answer.told_refusal().then(|| Self::of(answer))
    }

    /// The answer's fields, for a record of one way — a press's, the
    /// meaning — to add its own beside.
    fn fields(&self) -> Fields {
        Fields::new()
            .put("op", self.op.as_str())
            .put("id", &self.id)
            .put("landed", &self.landed)
            .put("stopped", &self.stopped)
            .put("atTip", &self.at_tip)
            .put("error", self.error.as_str())
            .put("headSeq", &self.head_seq)
            .put_record("report", self.report.as_ref())
            .put("unreached", self.unreached.as_str())
            .put("ownWords", self.own_words.as_str())
    }

    fn read(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            op: field(map, "op")?,
            id: field(map, "id")?,
            landed: field(map, "landed")?,
            stopped: field(map, "stopped")?,
            at_tip: field(map, "atTip")?,
            error: field(map, "error")?,
            head_seq: field(map, "headSeq")?,
            report: optional_record(map, "report")?,
            unreached: field(map, "unreached")?,
            own_words: field(map, "ownWords")?,
        })
    }
}

impl Record for Answer {
    fn to_map(&self) -> QVariantMap {
        self.fields().done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Self::read(map)
    }
}

/// An answer of this worktree's writes, whoever pressed it, with what its
/// kind of write means for the screen (`RepoTab.answerMeanings`), named
/// here where the kinds are known — `staleDiff` (the shown diff is to be
/// read again: a landed stage / unstage / discard / commit / stash moved
/// it, and a refused stage / unstage / discard may have been refused
/// because the rows on screen drifted; removing untracked files alone
/// answers as `discard` too, so it reads the open diff once more and
/// settles the same — a widening on purpose), `movedHead` (a checkout or a
/// reset landed, whatever failed behind it: the worktree under an open diff
/// was rewritten),
/// `reworded` (a reword landed: the saved message is on its commit),
/// `moveRefused` (git turned a move down: nothing it sent is on its way to
/// the screen, `RepoPage.moveLanding`), `rewordRefused` (git turned a
/// reword down: the boxes its words are still in take keys again,
/// `DetailsPane.keysHeld`). A fetch nobody asked for is none: it answers
/// apart (`auto_fetch_seq`); a worktree the tab left means nothing for
/// this screen.
///
/// Each its own record: one notify carries every answer the drain read,
/// and the page acts on each in turn — none is the one that stands for
/// the rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerMeaning {
    pub(super) answer: Answer,
    pub(super) stale_diff: bool,
    pub(super) moved_head: bool,
    pub(super) reworded: bool,
    pub(super) move_refused: bool,
    pub(super) reword_refused: bool,
}

impl AnswerMeaning {
    pub(super) fn of(answer: &WriteAnswer) -> Option<Self> {
        if answer.left {
            return None;
        }
        let (kind, landed, went_in) = (answer.kind, answer.landed, answer.went_in());
        Some(Self {
            answer: Answer::of(answer),
            stale_diff: matches!(
                kind,
                OperationKind::Stage | OperationKind::Unstage | OperationKind::Discard
            ) || (landed
                && matches!(kind, OperationKind::Commit | OperationKind::Stash)),
            moved_head: went_in && matches!(kind, OperationKind::Checkout | OperationKind::Reset),
            reworded: landed && kind == OperationKind::Reword,
            move_refused: !went_in && kind == OperationKind::Checkout,
            reword_refused: !landed && kind == OperationKind::Reword,
        })
    }
}

impl Record for AnswerMeaning {
    fn to_map(&self) -> QVariantMap {
        self.answer
            .fields()
            .put("staleDiff", &self.stale_diff)
            .put("movedHead", &self.moved_head)
            .put("reworded", &self.reworded)
            .put("moveRefused", &self.move_refused)
            .put("rewordRefused", &self.reword_refused)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            answer: Answer::read(map)?,
            stale_diff: field(map, "staleDiff")?,
            moved_head: field(map, "movedHead")?,
            reworded: field(map, "reworded")?,
            move_refused: field(map, "moveRefused")?,
            reword_refused: field(map, "rewordRefused")?,
        })
    }
}

/// The editor's commit answered (`RepoTab.commitAnswer`): the answer, and
/// the words it went out with, `subject` and `body` — what its landing
/// takes out of the boxes, and not the ones typed since
/// (`RepoPage.spendWords`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitAnswer {
    pub(super) answer: Answer,
    pub(super) subject: String,
    pub(super) body: String,
}

impl CommitAnswer {
    pub(super) fn of(answer: &WriteAnswer) -> Option<Self> {
        match answer.asked()? {
            Asked::Commit { subject, body, .. } => Some(Self {
                answer: Answer::of(answer),
                subject: subject.clone(),
                body: body.clone(),
            }),
            _ => None,
        }
    }
}

impl Record for CommitAnswer {
    fn to_map(&self) -> QVariantMap {
        self.answer
            .fields()
            .put("subject", self.subject.as_str())
            .put("body", self.body.as_str())
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            answer: Answer::read(map)?,
            subject: field(map, "subject")?,
            body: field(map, "body")?,
        })
    }
}

/// A branch's push answered (`RepoTab.pushAnswers`): the answer and
/// `branch`, the branch it sent — a refusal is remembered per branch
/// (`PublishFlow.pushFails`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushAnswer {
    pub(super) answer: Answer,
    pub(super) branch: String,
}

impl PushAnswer {
    pub(super) fn of(answer: &WriteAnswer) -> Option<Self> {
        match answer.asked()? {
            Asked::Push { branch } => Some(Self {
                answer: Answer::of(answer),
                branch: branch.clone(),
            }),
            _ => None,
        }
    }
}

impl Record for PushAnswer {
    fn to_map(&self) -> QVariantMap {
        self.answer
            .fields()
            .put("branch", self.branch.as_str())
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            answer: Answer::read(map)?,
            branch: field(map, "branch")?,
        })
    }
}

/// A worktree a menu asked for, answered (`RepoTab.worktreeAnswer`): the
/// answer, `path`, the folder it was to be made in, and `opens`, the tab
/// goes and stands in it — made, or kept by git though refused
/// (`WriteAnswer::kept`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeAddAnswer {
    pub(super) answer: Answer,
    pub(super) path: String,
    pub(super) opens: bool,
}

impl WorktreeAddAnswer {
    pub(super) fn of(answer: &WriteAnswer) -> Option<Self> {
        match answer.asked()? {
            Asked::WorktreeAdd { path } => Some(Self {
                answer: Answer::of(answer),
                path: path.clone(),
                opens: answer.landed || answer.kept,
            }),
            _ => None,
        }
    }
}

impl Record for WorktreeAddAnswer {
    fn to_map(&self) -> QVariantMap {
        self.answer
            .fields()
            .put("path", self.path.as_str())
            .put("opens", &self.opens)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            answer: Answer::read(map)?,
            path: field(map, "path")?,
            opens: field(map, "opens")?,
        })
    }
}

/// A ref's or a stash entry's rename from a name box, answered
/// (`RepoTab.renameAnswers`): the answer; `graph`, it was asked from the
/// graph's chip (the left menu's row otherwise); `told`, that box still
/// waits on it — no later press was typed into it; and `carryBranch`
/// (`{ remote, to }`), `carryTag` (`{ remote, from, to, oid }`) or
/// `carryUnread` (`{ tag, from, to }`), what a landed rename asks about over
/// there ([`Carry`]), left out where there is nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameAnswer {
    pub(super) answer: Answer,
    pub(super) graph: bool,
    pub(super) told: bool,
    pub(super) carry: Carry,
}

impl RenameAnswer {
    pub(super) fn of(answer: &WriteAnswer) -> Option<Self> {
        let press = answer.press.as_ref()?;
        match &press.asked {
            Asked::Rename { at, .. } => Some(Self {
                answer: Answer::of(answer),
                graph: *at == NameBox::Graph,
                told: press.told,
                carry: press.asked.carry(answer.landed).clone(),
            }),
            _ => None,
        }
    }
}

impl Record for RenameAnswer {
    fn to_map(&self) -> QVariantMap {
        let fields = self
            .answer
            .fields()
            .put("graph", &self.graph)
            .put("told", &self.told);
        match &self.carry {
            Carry::Nothing => fields,
            Carry::Branch { remote, to } => fields.put_record(
                "carryBranch",
                Some(&BranchPair {
                    remote: remote.clone(),
                    to: to.clone(),
                }),
            ),
            Carry::Tag(pair) => fields.put_record("carryTag", Some(pair)),
            Carry::Unread(renamed) => fields.put_record("carryUnread", Some(renamed)),
        }
        .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        let branch = optional_record::<BranchPair>(map, "carryBranch")?;
        let tag = optional_record::<TagPair>(map, "carryTag")?;
        let unread = optional_record::<Renamed>(map, "carryUnread")?;
        let carry = match (branch, tag, unread) {
            (None, None, None) => Carry::Nothing,
            (Some(BranchPair { remote, to }), None, None) => Carry::Branch { remote, to },
            (None, Some(pair), None) => Carry::Tag(pair),
            (None, None, Some(renamed)) => Carry::Unread(renamed),
            _ => return None,
        };
        Some(Self {
            answer: Answer::read(map)?,
            graph: field(map, "graph")?,
            told: field(map, "told")?,
            carry,
        })
    }
}

/// A renamed local branch's remote branch, `remote` / `to`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BranchPair {
    remote: String,
    to: String,
}

impl Record for BranchPair {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("remote", self.remote.as_str())
            .put("to", self.to.as_str())
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            remote: field(map, "remote")?,
            to: field(map, "to")?,
        })
    }
}

/// A worktree's folder renamed from a name box, answered
/// (`RepoTab.worktreeMoveAnswers`): the answer, `graph` and `told` as for a
/// rename, and `follow`, the folder this tab stands in next — the new one,
/// or the old one refused — where it stood in that worktree, left out
/// where it did not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeMoveAnswer {
    pub(super) answer: Answer,
    pub(super) graph: bool,
    pub(super) told: bool,
    pub(super) follow: Option<String>,
}

impl WorktreeMoveAnswer {
    pub(super) fn of(answer: &WriteAnswer) -> Option<Self> {
        let press = answer.press.as_ref()?;
        match &press.asked {
            Asked::WorktreeMove { at, .. } => Some(Self {
                answer: Answer::of(answer),
                graph: *at == NameBox::Graph,
                told: press.told,
                follow: press.asked.follow(answer.landed).map(str::to_string),
            }),
            _ => None,
        }
    }
}

impl Record for WorktreeMoveAnswer {
    fn to_map(&self) -> QVariantMap {
        let fields = self
            .answer
            .fields()
            .put("graph", &self.graph)
            .put("told", &self.told);
        match &self.follow {
            Some(follow) => fields.put("follow", follow.as_str()),
            None => fields,
        }
        .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        let follow = if has_field(map, "follow") {
            Some(field(map, "follow")?)
        } else {
            None
        };
        Some(Self {
            answer: Answer::read(map)?,
            graph: field(map, "graph")?,
            told: field(map, "told")?,
            follow,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many samples each record is tried with.
    const SAMPLES: u32 = 4;

    /// Field `field` of sample `sample`, for a record's true-or-false
    /// fields: bit `sample` of `field + 1`. No two fields read the same in
    /// every sample, and none reads the same in all of them, so a field
    /// read off another's name — or off none — fails one of them.
    fn flag(sample: u32, field: u32) -> bool {
        (field + 1) >> sample & 1 == 1
    }

    /// An answer whose own flags are fields 0–2 of `sample`, a refusal
    /// with a report where it did not land.
    fn answer(sample: u32) -> Answer {
        let landed = flag(sample, 0);
        Answer {
            op: "push".into(),
            id: 12,
            landed,
            stopped: flag(sample, 1),
            at_tip: flag(sample, 2),
            error: if landed {
                String::new()
            } else {
                "! [rejected]".into()
            },
            head_seq: 3,
            unreached: "credentials-missing".into(),
            own_words: "the folder is gone".into(),
            report: (!landed).then(|| Reported {
                kind: "outdated".into(),
                remote: "origin".into(),
                name: "main".into(),
                fact: String::new(),
                files: Vec::new(),
            }),
        }
    }

    fn round_trips<T: Record + PartialEq + std::fmt::Debug>(record: &T) {
        assert_eq!(T::from_map(&record.to_map()).as_ref(), Some(record));
    }

    /// The first sample that landed, or that did not.
    fn landed(landed: bool) -> Answer {
        (0..SAMPLES)
            .map(answer)
            .find(|answer| answer.landed == landed)
            .expect("a sample each way")
    }

    #[test]
    fn an_answer_round_trips_and_leaves_out_a_report_it_has_not() {
        for sample in 0..SAMPLES {
            round_trips(&answer(sample));
        }
        assert!(has_field(&landed(false).to_map(), "report"));
        assert!(
            !has_field(&landed(true).to_map(), "report"),
            "left out, not empty"
        );
    }

    #[test]
    fn each_record_round_trips_with_what_only_its_way_knows() {
        for sample in 0..SAMPLES {
            round_trips(&AnswerMeaning {
                answer: answer(sample),
                stale_diff: flag(sample, 3),
                moved_head: flag(sample, 4),
                reworded: flag(sample, 5),
                move_refused: flag(sample, 6),
                reword_refused: flag(sample, 7),
            });
            round_trips(&CommitAnswer {
                answer: answer(sample),
                subject: "feat: the press".into(),
                body: "why".into(),
            });
            round_trips(&PushAnswer {
                answer: answer(sample),
                branch: "topic".into(),
            });
            round_trips(&WorktreeAddAnswer {
                answer: answer(sample),
                path: "C:/work/topic".into(),
                opens: flag(sample, 3),
            });
            for carry in [
                Carry::Nothing,
                Carry::Branch {
                    remote: "origin".into(),
                    to: "trunk".into(),
                },
                Carry::Unread(Renamed {
                    tag: flag(sample, 5),
                    from: "main".into(),
                    to: "trunk".into(),
                }),
                Carry::Tag(TagPair {
                    remote: "origin".into(),
                    from: "v1".into(),
                    to: "v2".into(),
                    oid: "abc".into(),
                }),
            ] {
                round_trips(&RenameAnswer {
                    answer: answer(sample),
                    graph: flag(sample, 3),
                    told: flag(sample, 4),
                    carry,
                });
            }
            for follow in [None, Some("C:/work/renamed".to_string())] {
                round_trips(&WorktreeMoveAnswer {
                    answer: answer(sample),
                    graph: flag(sample, 3),
                    told: flag(sample, 4),
                    follow,
                });
            }
        }
        let push = PushAnswer {
            answer: answer(0),
            branch: "topic".into(),
        };
        assert!(
            !has_field(&push.to_map(), "follow"),
            "a record's own fields are its own"
        );
    }

    /// A press's record reads as the plain answer too: whatever tells a
    /// refusal takes it.
    #[test]
    fn a_press_records_answer_is_an_answer() {
        let push = PushAnswer {
            answer: landed(false),
            branch: "topic".into(),
        };
        assert_eq!(Answer::from_map(&push.to_map()), Some(landed(false)));
    }
}
