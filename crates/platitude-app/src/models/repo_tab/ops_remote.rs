//! Everything that reaches a remote, and the reads before one.

use super::*;

impl RepoTab {
    pub(super) fn look_up_remote_branch(&mut self, target: RemoteBranch, local: String) {
        self.remote_branch_asked = Optional::none();
        self.remote_branch_revision = self.remote_branch_revision.wrapping_add(1);
        self.remote_branch_state = String::new();
        self.remote_branch_tip = String::new();
        self.remote_branch_theirs = 0;
        self.changed();
        self.with_session(|s| s.check_remote_branch(target, local));
    }

    pub(super) fn look_up_branch_delete(&mut self, branch: String) {
        self.branch_delete_asked = String::new();
        self.branch_delete_merged = String::new();
        self.changed();
        self.with_session(|s| s.check_branch_delete(branch));
    }

    /// `branch` pushed from its row's menu, where its marks and upstream
    /// send it (`RepoSession::push_named`, resolved inside the write as the
    /// toolbar's is). Answered by id through the toolbar's own owner
    /// (`ops::PushOut`): what git said is about that branch's standing, so a
    /// refusal is remembered for the branch whichever door sent it
    /// (デザイン規約 §リモートへ送る).
    pub(super) fn named_push(&mut self, branch: String, force: String, expect: String) {
        let fallback = self.default_remote.clone();
        let named = branch.clone();
        let asked = self.ask_pinned("push", Self::push_force(&force, &expect), |s, force| {
            s.push_named(named, fallback, force)
        });
        self.push_out.asked(asked, branch);
    }

    /// The toolbar's push of the checked-out branch, `default_remote` where
    /// it tracks nothing yet, written down under the branch the button
    /// shows.
    pub(super) fn current_push(&mut self, branch: String, force: String, expect: String) {
        let fallback = self.default_remote.clone();
        let asked = self.ask_pinned("push", Self::push_force(&force, &expect), |s, force| {
            s.push_current(fallback, force)
        });
        self.push_out.asked(asked, branch);
    }

    /// The question's first push of `branch`, written down as
    /// [`Self::current_push`] writes its own. An empty `expect` sends it
    /// fast-forward only (`remote::publish_spec`).
    pub(super) fn branch_publish(&mut self, branch: String, target: RemoteBranch, expect: String) {
        let published = branch.clone();
        let asked = self.ask_pinned(
            "publish",
            crate::encode::pinned_oid(&expect),
            |s, expect| s.publish(published, target, expect),
        );
        self.push_out.asked(asked, branch);
    }

    /// One tag sent to one remote; an empty `expect` sends it plain
    /// (`remote::push_tag`).
    pub(super) fn tag_push(&mut self, target: RemoteTag, expect: String) {
        self.ask_pinned(
            "push tag",
            crate::encode::pinned_oid(&expect),
            |s, expect| s.push_tag(target, expect),
        );
    }

    /// Points `branch` at the remote branch and sends it there; the answer
    /// is reported on that remote branch's row.
    pub(super) fn point_and_push(&mut self, branch: String, target: RemoteBranch) {
        if branch.is_empty() || target.remote.is_empty() || target.branch.is_empty() {
            return;
        }
        let row = target.to_string();
        let asked = self.ask_session(|s| s.point_upstream_and_push(branch, target));
        self.ref_push_asked(&row, asked);
    }

    /// A tag replaced on a remote under a new name.
    pub(super) fn remote_tag_replace(&mut self, old: RemoteTag, to: String, expect: String) {
        // Keyed like every outgoing tag write (`ops_delete::remote_tag_delete`),
        // on the name that goes, so the page reports this press's answer.
        let row = old.to_string();
        let asked = self.ask_on_object("replace tag", &expect, |s, expect| {
            s.replace_remote_tag(old, to, expect)
        });
        self.ref_push_asked(&row, asked);
    }

    /// The same for a branch, keyed on the remote row that goes.
    pub(super) fn remote_branch_replace(&mut self, old: TrackedBranch, to: String, expect: String) {
        let row = old.short().to_string();
        let asked = self.ask_on_object("replace branch", &expect, |s, expect| {
            s.replace_remote_branch(old, to, expect)
        });
        self.ref_push_asked(&row, asked);
    }

    /// The commit asked about is written down first, so an answer for a
    /// selection already left can be dropped (`signature_wanted`).
    pub(super) fn look_up_signature(&mut self, oid_hex: String) {
        let Some(oid) = crate::encode::oid_arg(&oid_hex) else {
            tracing::warn!(oid_hex, "invalid oid in signature check");
            return;
        };
        self.signature_wanted = oid.to_hex();
        self.with_session(|s| s.check_signature(oid));
    }
}
