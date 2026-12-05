//! Everything that reaches a remote, and the reads before one.

use super::*;

impl RepoTab {
    /// Behind `checkRemoteBranch`: `local` pushed as `remote_branch` on
    /// `remote`.
    pub(super) fn look_up_remote_branch(
        &mut self,
        local: String,
        remote: String,
        remote_branch: String,
    ) {
        let target = RemoteBranch {
            remote,
            branch: remote_branch,
        };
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

    /// `branch` pushed from its row's menu, where its mark and what it
    /// tracks send it as the listing the sidebar drew read them
    /// (`hub::branch_push_spec`). Answered by id through the toolbar's own
    /// owner (`ops::Answers`): what git said is about that branch's
    /// standing, so a refusal is remembered for the branch whichever door
    /// sent it (デザイン規約 §リモートへ送る).
    pub(super) fn named_push(&mut self, branch: String, force: String, expect: String) {
        if branch.is_empty() {
            return;
        }
        let (tab, fallback) = (self.tab_id, self.default_remote.clone());
        self.push_pressed(&branch, &force, &expect, false, |force| {
            crate::hub::branch_push_spec(tab, &branch, &fallback, force)
        });
    }

    /// The toolbar's push of the branch HEAD is on as the worktree drew it,
    /// `default_remote` where it tracks nothing yet: sent where the keys the
    /// button draws from send it (`hub::head_push_spec`), through the push's
    /// door. Nothing is asked while HEAD is on no branch.
    pub(super) fn current_push(&mut self, force: String, expect: String) {
        let tree = crate::hub::drawn_tree(self.tab_id);
        if !tree.on_branch() {
            tracing::warn!("a push with HEAD on no branch");
            return;
        }
        let (tab, fallback) = (self.tab_id, self.default_remote.clone());
        self.push_pressed(&tree.branch, &force, &expect, true, |force| {
            crate::hub::head_push_spec(tab, &fallback, force)
        });
    }

    /// Asks `branch`'s push as `spec_of` decides it under the force pressed
    /// — through the push's door where `door` says so, landing where it
    /// sends —, written down under the branch so the answer comes back to it
    /// (`ops::Answers`). A press with nothing to send — the push goes
    /// nowhere, nothing of it is known yet, or the row asks where it goes —
    /// is turned away as a door turns one down: its button stands
    /// unpressable or asks instead then (`HeadPush::spec`,
    /// `RefsSnapshot::branch_push_spec`), so a press that comes is a turn
    /// behind the screen. The door and the write's footprint name where the
    /// push lands as the press decided it (`PushSpec::lands`): the name the
    /// button's label reads (`PushFacts.target`), under any fetch refspec —
    /// but for the arrangement the label and the send part on
    /// (`PushMarks::upstream_name`: a renaming refspec, the mark on the
    /// tracked remote). There the button reads its door off the label's
    /// name and stands open while the push is out; a second press is
    /// turned away here, said nowhere, and one push goes (user decision —
    /// ask before changing).
    fn push_pressed(
        &mut self,
        branch: &str,
        force: &str,
        expect: &str,
        door: bool,
        spec_of: impl FnOnce(PushForce) -> Option<PushSpec>,
    ) {
        let asked = match Self::push_force(force, expect) {
            Err(_) => self.pin_turned_away("push"),
            Ok(force) => match spec_of(force) {
                None => {
                    tracing::warn!(branch, "turned away: nothing to send by this reading");
                    self.write_watch.asked(None);
                    None
                }
                Some(spec) => {
                    let lands = spec.lands.clone();
                    let gate = if door {
                        Gate::Door(Door::Push {
                            lands: Some(&lands),
                        })
                    } else {
                        Gate::Open
                    };
                    self.ask_session(gate, RemoteWrite::Push { spec })
                }
            },
        };
        self.answers.asked(
            asked,
            crate::ops::Asked::Push {
                branch: branch.to_string(),
            },
        );
    }

    /// Behind `fetch`: `git fetch --prune` through the fetch's door; an
    /// empty remote fetches all of them.
    pub(super) fn fetch_remote(&mut self, remote: String) {
        let remote = crate::encode::optional_text(remote);
        self.ask_session(Gate::Door(Door::Fetch), RemoteWrite::Fetch { remote });
    }

    /// The question's first push of `branch`, written down as
    /// [`Self::current_push`] writes its own. An empty `expect` sends it
    /// fast-forward only (`remote::publish_spec`).
    pub(super) fn branch_publish(
        &mut self,
        branch: String,
        remote: String,
        remote_branch: String,
        expect: String,
    ) {
        let target = RemoteBranch {
            remote,
            branch: remote_branch,
        };
        let published = branch.clone();
        let lands = target.tracking_ref();
        let gate = Gate::Door(Door::Publish {
            branch: &branch,
            lands: Some(&lands),
        });
        let asked = self.ask_pinned(
            gate,
            "publish",
            crate::encode::pinned_oid(&expect),
            |expect| RemoteWrite::Publish {
                branch: published,
                target,
                expect,
            },
        );
        self.answers
            .asked(asked, crate::ops::Asked::Push { branch });
    }

    /// One tag sent to one remote; an empty `expect` sends it plain
    /// (`remote::push_tag`). A tag row's, and a tag rename's carry over
    /// there (`RenameCarryFlow`, [`crate::hub::Gate::Open`]): no door
    /// either way.
    pub(super) fn tag_push(&mut self, target: RemoteTag, expect: String) {
        self.ask_pinned(
            Gate::Open,
            "push tag",
            crate::encode::pinned_oid(&expect),
            |expect| FarTagWrite::Push { target, expect },
        );
    }

    /// Points `branch` at a branch of its own name on the remote the row
    /// `old_upstream` is on, and sends it there; the answer is this press's
    /// own (`ref_push_asked`).
    pub(super) fn point_and_push(&mut self, branch: String, old_upstream: &str) {
        let Some(old) = self.tracked(old_upstream) else {
            return;
        };
        let target = old.beside(&branch);
        if branch.is_empty() || target.remote.is_empty() || target.branch.is_empty() {
            return;
        }
        let asked = self.ask_session(
            Gate::Open,
            RemoteWrite::PointUpstreamAndPush { branch, target },
        );
        self.ref_push_asked(asked);
    }

    /// A tag replaced on a remote under a new name.
    pub(super) fn remote_tag_replace(&mut self, old: RemoteTag, to: String, expect: String) {
        let asked = self.ask_on_object(Gate::Open, "replace tag", &expect, |expect| {
            FarTagWrite::Replace { old, to, expect }
        });
        self.ref_push_asked(asked);
    }

    /// The same for a branch.
    pub(super) fn remote_branch_replace(&mut self, old: TrackedBranch, to: String, expect: String) {
        let asked = self.ask_on_object(Gate::Open, "replace branch", &expect, |expect| {
            RemoteWrite::ReplaceRemoteBranch { old, to, expect }
        });
        self.ref_push_asked(asked);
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
