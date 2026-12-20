//! The answer a confirmed button's last press takes from the plan, given
//! once the press's floor has passed (`HoldDriver.qml`): what runs is
//! fixed at the press, the plan takes no edit until it is given, and a plan
//! put away meanwhile takes the answer with it for good.

use platitude_core::sequencer::RebaseStep;
use platitude_core::session::{HeadSeen, HistoryWrite};

use super::RebasePlanModel;

/// One accepted answer, under the ticket its press was handed.
pub(super) struct Accepted {
    pub(super) ticket: i32,
    pub(super) answer: Answer,
}

/// What an accepted press gives.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Answer {
    Run(Run),
    /// The draft put away.
    Discard,
}

/// A run of the plan, as it stood at the press.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Run {
    pub(super) upstream: String,
    pub(super) steps: Vec<RebaseStep>,
    /// The tip the steps were composed against.
    pub(super) expect: platitude_core::Oid,
    pub(super) root: bool,
    /// Where the tab's worktree drew HEAD (`hub::drawn_tree`): the branch the
    /// press rewrites.
    pub(super) head: HeadSeen,
}

impl RebasePlanModel {
    /// Takes the answer a press accepted and locks the plan behind it: no
    /// edit, no other answer and no other plan until it is given or the
    /// plan is put away. The ticket to give it with, or 0 where there is
    /// nothing to take — no plan, one being replaced, an answer already
    /// standing, or a run of a plan that asks nothing or has no tip to pin.
    pub(super) fn accept(&mut self, run: bool) -> i32 {
        if self.locked || !self.active || self.loading {
            return 0;
        }
        let answer = if run {
            let (true, Some(run)) = (self.dirty, self.run_as_it_stands()) else {
                return 0;
            };
            Answer::Run(run)
        } else {
            Answer::Discard
        };
        self.last_ticket += 1;
        self.accepted = Some(Accepted {
            ticket: self.last_ticket,
            answer,
        });
        self.locked = true;
        self.last_ticket
    }

    /// The answer accepted under `ticket`, handed out once and the lock with
    /// it; `None` for another press's ticket, or where the plan was put away
    /// since ([`Self::drop_accepted`]).
    pub(super) fn take_accepted(&mut self, ticket: i32) -> Option<Answer> {
        if !self
            .accepted
            .as_ref()
            .is_some_and(|accepted| accepted.ticket == ticket)
        {
            return None;
        }
        self.locked = false;
        self.accepted.take().map(|accepted| accepted.answer)
    }

    /// The plan is put away: an answer still waiting goes with it, and no
    /// ticket brings it back.
    pub(super) fn drop_accepted(&mut self) {
        self.accepted = None;
        self.locked = false;
    }

    /// The run a press of the button takes as the plan stands; `None` with no
    /// tip to pin it.
    pub(super) fn run_as_it_stands(&self) -> Option<Run> {
        Some(Run {
            upstream: self.onto_oid.clone(),
            steps: self.todo_steps(),
            expect: self.expect_head?,
            root: self.root,
            head: crate::hub::drawn_tree(self.tab_id).head_seen(),
        })
    }

    /// Hands the run to the session as one queued write
    /// (`HistoryWrite::RebaseInteractive`). Answers whether the session took
    /// it; out from here for every door and menu of the tab (`hub::ask`).
    pub(super) fn queue_run(&self, run: Run) -> bool {
        let options = platitude_core::integrate::RebaseOptions {
            root: run.root,
            ..Default::default()
        };
        let write = HistoryWrite::RebaseInteractive {
            upstream: run.upstream,
            steps: run.steps,
            options,
            expect_head: run.expect,
            head: run.head,
        };
        let gate = crate::hub::Gate::Door(platitude_core::doors::Door::Plan);
        crate::hub::ask_pressed(self.tab_id, gate, write, crate::ops::Asked::PlanRun).is_some()
    }
}
