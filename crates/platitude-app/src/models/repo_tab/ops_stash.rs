//! The stash: uncommitted work put away in an entry, an entry brought back,
//! and one renamed. An entry's drop is a delete's (`ops_delete`).

use super::*;

impl RepoTab {
    /// Everything uncommitted, in one entry, untracked files always
    /// included: new files left behind alone are the most surprising thing a
    /// stash does. Only the button's tooltip says so (`BandStashButton`).
    ///
    /// `message` is the summary standing in the commit box, or empty for
    /// git's own `WIP on …`; the press asks nothing.
    ///
    /// The press writes down its id (`ops::Answers`): the reading that
    /// finds the tree empty comes long after the answer, when only the
    /// press can say whose doing it was.
    ///
    /// **Not while a stage or unstage press holds it back**
    /// ([`Self::staging_turns_away`]).
    pub(super) fn stash_push(&mut self, message: String) {
        if self.staging_turns_away("stash") {
            self.answers.asked(None, crate::ops::Asked::Stash);
            return;
        }
        let write = self.stash_write(message, Vec::new());
        let asked = self.ask_session(Gate::Door(Door::Stash), write);
        self.answers.asked(asked, crate::ops::Asked::Stash);
    }

    /// The same over the gathered files only — it can empty the tree too,
    /// since they may be all there were.
    pub(super) fn stash_chosen_paths(&mut self, message: String) {
        let paths = std::mem::take(&mut self.pending_paths);
        if paths.is_empty() {
            return;
        }
        let write = self.stash_write(message, paths);
        let asked = self.ask_session(Gate::Door(Door::Stash), write);
        self.answers.asked(asked, crate::ops::Asked::Stash);
    }

    /// The stash of `paths` — empty for everything — as the session is asked
    /// for it: untracked files along, and the stopped operation on screen with
    /// it, which it would put down ([`Self::stop_seen`]).
    pub(super) fn stash_write(&self, message: String, paths: Vec<String>) -> StashWrite {
        StashWrite::Push {
            message,
            options: platitude_core::stash::PushOptions {
                untracked: platitude_core::stash::Untracked::Added,
                keep_index: false,
                staged_only: false,
            },
            paths,
            stop: self.stop_seen(),
        }
    }

    /// Behind `popStash`, through the entry's door (`Door::StashEntry`):
    /// the pop waits for its own answer with the name it brings back
    /// (`ops::Asked::Pop`, `poppedLabel`).
    pub(super) fn stash_pop(&mut self, oid: String, label: String) -> bool {
        let asked = self.ask_on_object(entry_door(&oid), "stash pop", &oid, |oid| {
            StashWrite::Pop { oid }
        });
        self.answers.asked(asked, crate::ops::Asked::Pop { label });
        asked.is_some()
    }

    /// Behind `applyStash`, through the entry's door as the pop.
    pub(super) fn stash_apply(&mut self, oid: String) {
        self.ask_on_object(entry_door(&oid), "stash apply", &oid, |oid| {
            StashWrite::Apply { oid }
        });
    }

    /// Behind `renameStash`, from the name box `at`.
    pub(super) fn stash_rename(
        &mut self,
        oid: String,
        message: String,
        at: crate::ops::NameBox,
    ) -> bool {
        let asked = self.ask_on_object(Gate::Open, "stash rename", &oid, |oid| {
            StashWrite::Rename { oid, message }
        });
        self.renamed_from(at, asked, crate::ops::Carry::Nothing)
    }
}

/// The door of the entry standing on `oid`; open for one that names no
/// commit, which `ask_on_object` turns away itself.
fn entry_door(oid: &str) -> Gate<'static> {
    crate::encode::oid_arg(oid).map_or(Gate::Open, |entry| Gate::Door(Door::StashEntry { entry }))
}
