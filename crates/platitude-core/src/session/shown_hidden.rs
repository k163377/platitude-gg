//! One hidden thing on the graph all the same (`crate::hiding`): a click on
//! the row of a ref, a worktree or a stash the rules hide puts it there as
//! if they did not, it alone — its chips ([`Showing`]), and the walk
//! starting from it too, so the commits only it reaches get rows. It stays
//! while the history is on what it brought ([`RepoSession::reading_at`]).
//! It is held with the rules, which say what else it goes by
//! (`hidden::Rules`): a rename takes it along, and a press on an eye over it
//! and a listing without it let go of it. It goes with the session too: the
//! next one opens on no click.
//!
//! Put on or taken off, the screen follows without a walk where the rows
//! stand as they are — a tag on a commit the graph has a row for changes
//! chips only — as for the discard log's picked entry (`session::shown`).

use std::collections::HashSet;

use super::leaving::{Going, doomed};
use super::*;

impl RepoSession {
    /// Puts the hidden thing `key` names on the graph, or takes the one
    /// there off (`None`); the screen follows off the caller's thread
    /// (`RepoSession::draw_shown`). A key the rules do not hide is on it
    /// already, and stands for `None`.
    pub fn show_hidden(self: &Arc<Self>, key: Option<&str>) {
        {
            let now = &mut self.rules.lock().now;
            let key = key.filter(|key| now.hiding.hides(key));
            if now.shown.as_deref() == key {
                return;
            }
            now.shown = key.map(crate::Name::from);
        }
        self.draw_shown_soon();
    }

    /// The history landed on `oid` (`None`: on no commit). What a click
    /// showed stays where `oid` wears its chip or is a commit only it brings
    /// onto the graph — taken off there, the row would go from under the
    /// click — and goes anywhere else. Judged off the caller's thread (a
    /// pass over the window), against the one shown now: one shown since is
    /// not this landing's to take off, nor, once this session is closed, the
    /// next one's.
    pub fn reading_at(self: &Arc<Self>, oid: Option<Oid>) {
        let Some(key) = self.showing().shown else {
            return;
        };
        let held = self.graph_passes.enter();
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            let _held = held;
            if oid.is_some_and(|oid| s.brought_by(&key).contains(&oid)) {
                return;
            }
            let mut rules = s.rules.lock();
            let mine = s.keeps_what_it_reads();
            let gone = rules.now.shown.take_if(|shown| mine && *shown == key);
            drop(rules);
            if gone.is_some() {
                drop(s.draw_shown());
            }
        });
    }

    /// The commits `key` puts on the graph: the one it stands on, whether or
    /// not the walk that gives it a row has landed — a click's own landing
    /// comes ahead of it —, those wearing its chip — a remote's reading of a
    /// tag too, which the walk does not start from —, the one a worktree's
    /// row stands on, and those nothing else holds that only it reaches.
    fn brought_by(&self, key: &str) -> HashSet<Oid> {
        let holders = self.holders();
        let tree = key.strip_prefix(crate::hiding::WORKTREES);
        let going = Going {
            refs: std::iter::once(key).collect(),
            worktrees: tree.into_iter().collect(),
            stashes: crate::hiding::stash_of(key).into_iter().collect(),
        };
        let stands = tree.and_then(|path| relock(&self.worktree_heads).get(path).copied());
        let shared = self.lock_shared();
        let tips = holders.tips_of(&shared.label_map, key);
        let mut brings = doomed(&shared.walked, &tips, |oid, stash| {
            holders.hold(oid, stash, &shared.label_map, &going)
        });
        brings.extend(tips);
        brings.extend(shared.label_map.worn_on(key));
        brings.extend(stands);
        brings
    }

    /// The commits the ref a click showed stands on, as the chips last read
    /// put it — more starts for the walk, as its namespace's option would
    /// make them; none while none is shown, and none for a stash or a
    /// worktree, which the walk names with the others (`WalkInputs::starts`).
    /// Read before the walk takes the graph's lock.
    pub(super) fn shown_hidden_tips(&self, key: Option<&str>) -> Vec<Oid> {
        match key {
            Some(key) => self.lock_shared().label_map.tips_of(key),
            None => Vec::new(),
        }
    }
}
