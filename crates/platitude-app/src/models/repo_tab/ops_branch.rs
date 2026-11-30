//! The local branches: the remote branch each is measured against.

use super::*;

impl RepoTab {
    /// Behind `setUpstream` and `pointUpstream`; a name left empty asks
    /// nothing.
    pub(super) fn upstream_set(&mut self, branch: String, target: RemoteBranch) {
        if branch.is_empty() || target.remote.is_empty() || target.branch.is_empty() {
            return;
        }
        self.ask_session(|s| s.set_upstream(branch, target));
    }

    /// Behind `unsetUpstream`; an empty name asks nothing.
    pub(super) fn upstream_unset(&mut self, branch: String) {
        if branch.is_empty() {
            return;
        }
        self.ask_session(|s| s.unset_upstream(branch));
    }
}
