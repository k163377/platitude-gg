//! The stash: uncommitted work put away in an entry.

use super::*;

impl RepoTab {
    /// Everything uncommitted, in one entry, untracked files always
    /// included: new files left behind alone are the most surprising thing a
    /// stash does. Only the button's tooltip says so (`BandStashButton`).
    ///
    /// `message` is the summary standing in the commit box, or empty for
    /// git's own `WIP on …`; the press asks nothing.
    ///
    /// The press writes down its id (`ops::TreeOut`): the reading that
    /// finds the tree empty comes long after the answer, when only the
    /// press can say whose doing it was.
    ///
    /// **Not while a stage or unstage press holds it back**
    /// ([`Self::staging_turns_away`]).
    pub(super) fn stash_push(&mut self, message: String) {
        if self.staging_turns_away("stash") {
            self.stash_out.asked(None);
            return;
        }
        let options = platitude_core::stash::PushOptions {
            include_untracked: true,
            keep_index: false,
            staged_only: false,
        };
        let asked = self.ask_session(|s| s.stash_push(message, options, Vec::new()));
        self.stash_out.asked(asked);
    }

    /// The same over the gathered files only — it can empty the tree too,
    /// since they may be all there were.
    pub(super) fn stash_chosen_paths(&mut self, message: String) {
        let paths = std::mem::take(&mut self.pending_paths);
        if paths.is_empty() {
            return;
        }
        let options = platitude_core::stash::PushOptions {
            include_untracked: true,
            keep_index: false,
            staged_only: false,
        };
        let asked = self.ask_session(|s| s.stash_push(message, options, paths));
        self.stash_out.asked(asked);
    }
}
