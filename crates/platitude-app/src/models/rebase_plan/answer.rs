//! The answer a confirmed button's last press takes from the plan, given
//! once the press's floor has passed (`HoldDriver.qml`): what runs is
//! fixed at the press, the plan takes no edit until it is given, and a plan
//! put away meanwhile takes the answer with it for good.

use platitude_core::sequencer::RebaseStep;
use platitude_core::session::HistoryWrite;

use super::RebasePlanModel;

/// One accepted answer, under the ticket its press was handed.
pub(super) struct Accepted {
    pub(super) ticket: i32,
    pub(super) answer: Answer,
}

/// What an accepted press gives.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Answer {
    /// The todo as it stood at the press, and the base and tip that pin it.
    Run {
        upstream: String,
        steps: Vec<RebaseStep>,
        expect: platitude_core::Oid,
        root: bool,
    },
    /// The draft put away.
    Discard,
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
            let (true, Some(expect)) = (self.dirty, self.expect_head) else {
                return 0;
            };
            Answer::Run {
                upstream: self.onto_oid.clone(),
                steps: self.todo_steps(),
                expect,
                root: self.root,
            }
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

    /// Hands the todo to the session as one queued write pinned to the tip
    /// it was composed against (`HistoryWrite::RebaseInteractive`). Answers
    /// whether the session took it; out from here for every door and menu
    /// of the tab (`hub::ask`).
    pub(super) fn queue_run(
        &self,
        upstream: String,
        steps: Vec<RebaseStep>,
        expect: platitude_core::Oid,
        root: bool,
    ) -> bool {
        let options = platitude_core::integrate::RebaseOptions {
            root,
            ..Default::default()
        };
        let write = HistoryWrite::RebaseInteractive {
            upstream,
            steps,
            options,
            expect_head: expect,
        };
        let gate = crate::hub::Gate::Door(platitude_core::doors::Door::Plan);
        crate::hub::ask_pressed(self.tab_id, gate, write, crate::ops::Asked::PlanRun).is_some()
    }
}
