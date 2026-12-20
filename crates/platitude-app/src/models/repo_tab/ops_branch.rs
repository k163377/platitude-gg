//! The local branches: one made, one moved onto as a switch lands on it,
//! and the remote branch each is measured against. A rename and a delete
//! are the slots' own and `ops_delete`'s.

use super::*;

impl RepoTab {
    /// Behind `checkoutMovingBranch`.
    pub(super) fn branch_moved_onto(
        &mut self,
        local: String,
        start: String,
        leaving: bool,
        agreed: Option<platitude_core::session::MoveSeen>,
    ) -> bool {
        let lands = super::holds::lands_of(&start);
        let write = self.branch_move_write(local.clone(), start, leaving, agreed);
        let gate = Gate::Door(Door::SwitchRemote {
            lands: lands.as_ref(),
            local: &local,
        });
        self.ask_session(gate, write).is_some()
    }

    /// The move of `local` onto `start` as the session is asked for it:
    /// `leaving` a stopped operation, it puts down the one the question
    /// showed ([`Self::stop_seen`]).
    pub(super) fn branch_move_write(
        &self,
        local: String,
        start: String,
        leaving: bool,
        agreed: Option<platitude_core::session::MoveSeen>,
    ) -> TreeWrite {
        TreeWrite::CheckoutMovingBranch {
            local,
            start,
            leaving: leaving.then(|| self.stop_seen()),
            agreed,
        }
    }

    /// Behind `createBranch`: whether the queue took it.
    pub(super) fn branch_create(
        &mut self,
        name: String,
        start_point: String,
        switch_to: bool,
    ) -> bool {
        let start = crate::encode::optional_text(start_point);
        // Made and switched to, it is the name box's door (`Door::BranchName`);
        // made beside, the form's.
        let gate = if switch_to {
            Gate::Door(Door::BranchName)
        } else {
            Gate::Open
        };
        self.ask_session(
            gate,
            NameWrite::CreateBranch {
                name,
                start_point: start,
                switch_to,
            },
        )
        .is_some()
    }

    /// Behind `setUpstream`.
    pub(super) fn upstream_named(&mut self, branch: String, remote: String, remote_branch: String) {
        let target = RemoteBranch {
            remote,
            branch: remote_branch,
        };
        self.upstream_set(branch, target);
    }

    /// Behind `pointUpstream`.
    pub(super) fn upstream_beside(&mut self, branch: String, old_upstream: String) {
        if let Some(old) = self.tracked(&old_upstream) {
            let target = old.beside(&branch);
            self.upstream_set(branch, target);
        }
    }

    /// Behind `setUpstream` and `pointUpstream` — the answers of the
    /// upstream question (`UpstreamFlow`) and of a rename's carry over there
    /// (`RenameCarryFlow`); a name left empty asks nothing.
    pub(super) fn upstream_set(&mut self, branch: String, target: RemoteBranch) {
        if branch.is_empty() || target.remote.is_empty() || target.branch.is_empty() {
            return;
        }
        self.ask_session(Gate::Open, NameWrite::SetUpstream { branch, target });
    }

    /// Behind `unsetUpstream`; an empty name asks nothing. A branch row's
    /// (`menu::Row::UnsetUpstream`), and the upstream question's `measure
    /// against nothing` answer, which stands on what it was raised on
    /// ([`crate::hub::Gate::Open`]): no door either way.
    pub(super) fn upstream_unset(&mut self, branch: String) {
        if branch.is_empty() {
            return;
        }
        self.ask_session(Gate::Open, NameWrite::UnsetUpstream { branch });
    }
}
