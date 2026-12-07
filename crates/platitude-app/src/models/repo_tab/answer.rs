//! One write's answer: what the tab keeps of it for the notify that carried
//! it (`RepoTab::write_answers`), and the records QML reads it as.
//!
//! **QML is handed the answer itself, asked for by role** — the editor's
//! commit (`commitAnswer()`), the branches' pushes (`pushAnswers()`), a
//! run's own write (`watchedAnswer()`) …: which answer is whose is decided
//! here, one function a role (`&WriteAnswer -> Option<record>`) reading the
//! press the answer was handed by id (`ops::Answers`), and nothing crosses
//! as a place in a list. A slot only collects what its role takes.
//! Every role's record carries the same answer fields, written once
//! ([`Answer::fields`]), with what only that role knows beside them, flat —
//! so whatever tells a refusal takes any role's answer.

use platitude_core::OperationKind;
use qtbridge::qtbridge_type_lib::QVariantMap;

use crate::encode::{Fields, Record, bridge_id, field, has_field, optional_record};
use crate::ops::{Answered, Asked, Carry, NameBox, TagPair};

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
    /// git's own words where it was refused, empty where it landed.
    pub(super) error: String,
    /// The first report of HEAD after the write
    /// (`TabMsg::WriteState::head_seq`).
    pub(super) head_seq: u64,
    /// Who refused it — the far side, a hook, this end. None where git's
    /// plain refusal is the command log's news (デザイン規約 §答えの要らない報せ).
    pub(super) report: Option<Reported>,
    /// The press here it answers, with what it asked (`ops::Answers`).
    pub(super) press: Option<Answered>,
    /// Answered by a session the tab has left (`TabMsg::LeftAnswered`).
    pub(super) left: bool,
}

impl WriteAnswer {
    /// What the press it answers asked, where one here waited on it.
    pub(super) fn asked(&self) -> Option<&Asked> {
        self.press.as_ref().map(|press| &press.asked)
    }

    /// A refusal of a write a session the tab has left ran that no press
    /// here says itself (`RepoPage.absorbLeftRefusals`).
    pub(super) fn left_refusal(&self) -> bool {
        self.left && !self.landed && !self.here()
    }

    /// One the page acts on for what it is (`leftoverAnswers()`): of this
    /// worktree's session, and no press here says it itself — a write
    /// pressed in another window, a press that went with an earlier page, a
    /// write whose owner only waits on it. The timer's and an opening's
    /// fetches are none: they answer apart (`auto_fetch_seq`).
    pub(super) fn leftover(&self) -> bool {
        !self.left && !self.here()
    }

    /// A move here git turned down (`OperationKind::Checkout`): nothing it
    /// sent is on its way to the screen (`moveRefused()`).
    pub(super) fn refused_move(&self) -> bool {
        !self.left && !self.landed && self.kind == OperationKind::Checkout
    }

    /// The name a pop brings back, where it landed (`poppedLabel()`).
    pub(super) fn popped(&self) -> Option<&str> {
        self.asked()?.popped(self.landed)
    }

    fn here(&self) -> bool {
        self.press.as_ref().is_some_and(Answered::here)
    }
}

/// One write's answer as QML reads it, whoever asks: `op` which write
/// (`OperationKind::label`), `id` the id it was taken under, as the command
/// log's rows of it carry it (`CommandsModel.noteReported`), `landed`,
/// `stopped` (git stopped part-way and
/// left the operation standing), `atTip` (it left a commit at the tip to go
/// to), `error` (git's own words, empty where it landed), `headSeq` (the
/// first report of HEAD after it, `WorktreeModel.headSeq`), `report` (who
/// refused it — left out where git's plain refusal is the log's news).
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
        }
    }

    /// The editor's commit's (`commitAnswer()`).
    pub(super) fn commit(answer: &WriteAnswer) -> Option<Self> {
        Self::where_asked(answer, |asked| matches!(asked, Asked::Commit))
    }

    /// The stash press's that took the worktree away (`stashAnswer()`).
    pub(super) fn stash(answer: &WriteAnswer) -> Option<Self> {
        Self::where_asked(answer, |asked| matches!(asked, Asked::Stash))
    }

    /// A ref row's push (`refPushAnswers()`).
    pub(super) fn ref_push(answer: &WriteAnswer) -> Option<Self> {
        Self::where_asked(answer, |asked| matches!(asked, Asked::RefPush))
    }

    /// A plain delete a menu stayed up for (`branchDeleteAnswers()`).
    pub(super) fn branch_delete(answer: &WriteAnswer) -> Option<Self> {
        Self::where_asked(answer, |asked| matches!(asked, Asked::BranchDelete { .. }))
    }

    /// A refusal of a write a session the tab has left ran that no press
    /// here says itself (`leftRefusals()`).
    pub(super) fn left_refusal(answer: &WriteAnswer) -> Option<Self> {
        answer.left_refusal().then(|| Self::of(answer))
    }

    fn where_asked(answer: &WriteAnswer, role: impl Fn(&Asked) -> bool) -> Option<Self> {
        answer.asked().is_some_and(role).then(|| Self::of(answer))
    }

    /// The answer's fields, for a role's record to add its own beside.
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

/// An answer the page acts on for what it is (`RepoTab.leftoverAnswers`):
/// the answer and what it means for the screen, named here where the kinds
/// are known — `staleDiff` (the shown diff is to be read again: a landed
/// stage / unstage / discard / commit / stash moved it, and a refused stage
/// / unstage / discard may have been refused because the rows on screen
/// drifted; removing untracked files alone answers as `discard` too, so it
/// reads the open diff once more and settles the same — a widening on
/// purpose), `movedHead` (a checkout or a reset landed: the worktree under
/// an open diff was rewritten), `reworded` (a reword landed: the saved
/// message is on its commit). A fetch is told apart by its `op`
/// (`RepoPage.tellFailure`).
///
/// Each its own record: one notify carries every answer the drain read,
/// and the page acts on each in turn — none is the one that stands for
/// the rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftoverAnswer {
    pub(super) answer: Answer,
    pub(super) stale_diff: bool,
    pub(super) moved_head: bool,
    pub(super) reworded: bool,
}

impl LeftoverAnswer {
    pub(super) fn of(answer: &WriteAnswer) -> Option<Self> {
        if !answer.leftover() {
            return None;
        }
        let (kind, landed) = (answer.kind, answer.landed);
        Some(Self {
            answer: Answer::of(answer),
            stale_diff: matches!(
                kind,
                OperationKind::Stage | OperationKind::Unstage | OperationKind::Discard
            ) || (landed
                && matches!(kind, OperationKind::Commit | OperationKind::Stash)),
            moved_head: landed && matches!(kind, OperationKind::Checkout | OperationKind::Reset),
            reworded: landed && kind == OperationKind::Reword,
        })
    }
}

impl Record for LeftoverAnswer {
    fn to_map(&self) -> QVariantMap {
        self.answer
            .fields()
            .put("staleDiff", &self.stale_diff)
            .put("movedHead", &self.moved_head)
            .put("reworded", &self.reworded)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            answer: Answer::read(map)?,
            stale_diff: field(map, "staleDiff")?,
            moved_head: field(map, "movedHead")?,
            reworded: field(map, "reworded")?,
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
/// answer and `path`, the folder it was to be made in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeAddAnswer {
    pub(super) answer: Answer,
    pub(super) path: String,
}

impl WorktreeAddAnswer {
    pub(super) fn of(answer: &WriteAnswer) -> Option<Self> {
        match answer.asked()? {
            Asked::WorktreeAdd { path } => Some(Self {
                answer: Answer::of(answer),
                path: path.clone(),
            }),
            _ => None,
        }
    }
}

impl Record for WorktreeAddAnswer {
    fn to_map(&self) -> QVariantMap {
        self.answer.fields().put("path", self.path.as_str()).done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            answer: Answer::read(map)?,
            path: field(map, "path")?,
        })
    }
}

/// A ref's or a stash entry's rename from a name box, answered
/// (`RepoTab.renameAnswers`): the answer; `graph`, it was asked from the
/// graph's chip (the left menu's row otherwise); `told`, that box still
/// waits on it — no later press was typed into it; and `carryBranch`
/// (`{ remote, to }`) or `carryTag` (`{ remote, from, to, oid }`), what a
/// landed rename asks about over there ([`Carry`]), left out where there is
/// nothing.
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
        }
        .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        let branch = optional_record::<BranchPair>(map, "carryBranch")?;
        let tag = optional_record::<TagPair>(map, "carryTag")?;
        let carry = match (branch, tag) {
            (None, None) => Carry::Nothing,
            (Some(BranchPair { remote, to }), None) => Carry::Branch { remote, to },
            (None, Some(pair)) => Carry::Tag(pair),
            (Some(_), Some(_)) => return None,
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

    fn refused() -> Answer {
        Answer {
            op: "push".into(),
            id: 12,
            landed: false,
            stopped: true,
            at_tip: false,
            error: "! [rejected]".into(),
            head_seq: 3,
            report: Some(Reported {
                kind: "outdated".into(),
                remote: "origin".into(),
                name: "main".into(),
                fact: String::new(),
            }),
        }
    }

    fn landed() -> Answer {
        Answer {
            op: "rename".into(),
            landed: true,
            stopped: false,
            at_tip: true,
            error: String::new(),
            report: None,
            ..refused()
        }
    }

    #[test]
    fn an_answer_round_trips_and_leaves_out_a_report_it_has_not() {
        for answer in [refused(), landed()] {
            assert_eq!(Answer::from_map(&answer.to_map()), Some(answer.clone()));
        }
        assert!(
            !has_field(&landed().to_map(), "report"),
            "left out, not empty"
        );
    }

    #[test]
    fn each_roles_answer_round_trips_with_what_only_it_knows() {
        let leftover = LeftoverAnswer {
            answer: refused(),
            stale_diff: true,
            moved_head: false,
            reworded: false,
        };
        assert_eq!(LeftoverAnswer::from_map(&leftover.to_map()), Some(leftover));
        let push = PushAnswer {
            answer: refused(),
            branch: "topic".into(),
        };
        assert_eq!(PushAnswer::from_map(&push.to_map()), Some(push.clone()));
        let added = WorktreeAddAnswer {
            answer: landed(),
            path: "C:/work/topic".into(),
        };
        assert_eq!(WorktreeAddAnswer::from_map(&added.to_map()), Some(added));
        for carry in [
            Carry::Nothing,
            Carry::Branch {
                remote: "origin".into(),
                to: "trunk".into(),
            },
            Carry::Tag(TagPair {
                remote: "origin".into(),
                from: "v1".into(),
                to: "v2".into(),
                oid: "abc".into(),
            }),
        ] {
            let renamed = RenameAnswer {
                answer: landed(),
                graph: true,
                told: false,
                carry,
            };
            assert_eq!(
                RenameAnswer::from_map(&renamed.to_map()),
                Some(renamed.clone())
            );
        }
        for follow in [None, Some("C:/work/renamed".to_string())] {
            let moved = WorktreeMoveAnswer {
                answer: refused(),
                graph: false,
                told: true,
                follow,
            };
            assert_eq!(
                WorktreeMoveAnswer::from_map(&moved.to_map()),
                Some(moved.clone())
            );
        }
        assert!(
            !has_field(&push.to_map(), "follow"),
            "a role's fields are its own"
        );
    }

    /// A role's record reads as the plain answer too: whatever tells a
    /// refusal takes it.
    #[test]
    fn a_roles_answer_is_an_answer() {
        let push = PushAnswer {
            answer: refused(),
            branch: "topic".into(),
        };
        assert_eq!(Answer::from_map(&push.to_map()), Some(refused()));
    }
}
