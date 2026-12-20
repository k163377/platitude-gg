//! What the doors and the menus hold back on: the writes out of this tab
//! (`ops::Outs` — one list, the hub's, which every model's press puts its
//! write on, `hub::ask`), each by its own footprint
//! (`platitude_core::footprint`) against what the door or the row relies
//! on — a door's is core's (`platitude_core::doors`), with HEAD where the
//! tab's worktree drew it (`hub::drawn_tree`). Everything while the tab
//! stands down — the safe side.

use platitude_core::OperationKind;
use platitude_core::doors::{Door, Head};

use crate::hub::Gate;
use platitude_core::footprint::Footprint;
use platitude_core::remote::TrackingRef;

use super::RepoTab;

/// The remote branch a door names, by the name its row lists (`None` for an
/// empty name: no destination known).
pub(super) fn lands_of(name: &str) -> Option<TrackingRef> {
    crate::encode::optional_text(name).map(TrackingRef::listed)
}

/// The door the page names by `word` (`RepoTab.doorWaits`), `name` the
/// branch it names, the remote branch whose tracking ref is `lands`
/// ([`lands_of`]), or the stash entry's commit (`stash-entry`);
/// `branches` the listing a branch's delete reads its upstream off
/// (`ops_delete::delete_door`). `None` for a word no door spells, and for
/// an entry's name that is no commit.
pub(super) fn door_of<'a>(
    word: &str,
    name: &'a str,
    lands: Option<&'a TrackingRef>,
    branches: &'a platitude_core::session::RefsSnapshot,
) -> Option<Door<'a>> {
    Some(match word {
        "push" => Door::Push { lands },
        "fetch" => Door::Fetch,
        "stash" => Door::Stash,
        "stash-entry" => Door::StashEntry {
            entry: crate::encode::oid_arg(name)?,
        },
        "tree" => Door::Tree,
        "reword" => Door::Reword,
        "plan" => Door::Plan,
        "open-holder" => Door::OpenHolder,
        "switch" => Door::Switch { name },
        "branch-name" => Door::BranchName,
        "delete-branch" => super::ops_delete::delete_door(branches, name),
        "recover" => Door::Recover,
        _ => return None,
    })
}

impl RepoTab {
    /// `id` is out, from its ask (`hub::ask`) — or its start, for a write
    /// nobody here asked for: with the footprint the session named for it
    /// where one was told (`footprint`), else everything until it is.
    pub(super) fn put_out(&mut self, id: u64, footprint: Option<Footprint>) {
        self.outs.borrow_mut().out(id, footprint);
    }

    /// `id` settled. One that may have moved the tree counts in
    /// `tree_writes_settled`.
    pub(super) fn out_settled(&mut self, id: u64) {
        if self.outs.borrow_mut().settled(id) {
            self.tree_writes_settled = self.tree_writes_settled.wrapping_add(1);
        }
    }

    /// Reads `settling`, `tree_writes_out` and `writes_out_revision` again
    /// off the writes out and `standing`. Answers whether any moved; the
    /// caller tells (`settling_changed`).
    pub(super) fn read_holds(&mut self) -> bool {
        let (any_tree, revision) = {
            let outs = self.outs.borrow();
            (outs.any_moves_tree(), outs.revision())
        };
        let tree = self.standing || any_tree;
        // The bridge's copy of the list's revision: it only has to move, so
        // it wraps — within zero and up, which QML's `writesOutRevision >= 0`
        // takes as a dependency that always holds.
        let revision = i32::try_from(revision & u64::from(i32::MAX.unsigned_abs())).unwrap_or(0);
        let settling = self.settling();
        let moved = tree != self.tree_writes_out
            || revision != self.writes_out_revision
            || settling != self.settling_told;
        self.settling_told = settling;
        self.tree_writes_out = tree;
        self.writes_out_revision = revision;
        let held = self.hold_tree();
        moved || held
    }

    /// The worktree a menu raised now stands its rows on (`treeAtAsk`):
    /// while a write out may move the tree or HEAD (`tree_writes_out`), or
    /// the doors are held — a replay running, a plan's run or a worktree's
    /// rename out —, the reading the worktree drew as that began
    /// (`hub::drawn_reading`). The poll reads straight through the writes
    /// that replay — a rebase's detached HEAD and `REBASING` partway, the
    /// `MERGE_HEAD` / `CHERRY_PICK_HEAD` a merge or a cherry-pick leaves
    /// while its commit is made — and rows standing on that are not the
    /// rows the menu has with nothing running (デザイン規約 §メニュー).
    ///
    /// A write that may move the tree settling with another still out has
    /// it read anew: what it left is in the reading by then (the settle
    /// falls behind the drains), so the menus stand on that — not on the
    /// tree as the first was asked, whose HEAD a commit has moved while the
    /// stage behind it runs. Not under the held doors: a replay runs
    /// straight on, and the rows are held anyway. A stand lets go of what it
    /// held (`end_stand`), and ends only once the worktree stood in has
    /// drawn: a write still out has the menus stand on that drawing, never
    /// on the worktree left. Answers whether it moved.
    fn hold_tree(&mut self) -> bool {
        let doors_held = self.doors_held();
        let settled = self.tree_settled_seen != self.tree_writes_settled;
        self.tree_settled_seen = self.tree_writes_settled;
        let held = if !(self.tree_writes_out || doors_held) {
            if self.tree_at_ask.is_none() {
                return false;
            }
            None
        } else if self.tree_at_ask.is_none() || (settled && !doors_held) {
            Some(crate::hub::drawn_reading(self.tab_id))
        } else {
            return false;
        };
        self.tree_at_ask = held;
        self.tree_at_ask_revision = self.tree_at_ask_revision.wrapping_add(1);
        true
    }

    /// What the page reads of its presses out (`RepoTab.pressesOut`): what
    /// it waits on among them (`ops::Waits`), and whether every door is
    /// held ([`Self::doors_held`]).
    pub(super) fn presses_now(&self) -> crate::ops::PressesOut {
        crate::ops::PressesOut {
            waits: self.answers.waits(),
            doors_held: self.doors_held(),
        }
    }

    /// Every door is held: a replay is running, or a plan's run is out from
    /// its press to its own answer (`replaying` rises only when the queue
    /// starts the write, and may rise and fall inside one notify), or a
    /// worktree's rename is out — the session of a tab standing in that
    /// worktree has stood down for it (`TreeWrite::MoveWorktree`), and
    /// nothing else may be written meanwhile. The one definition: the page
    /// says it on every door (`RepoPage.doorsHeldWhy`), and the menus stand
    /// on the tree as it was asked while it holds ([`Self::hold_tree`]).
    pub(super) fn doors_held(&self) -> bool {
        let waits = self.answers.waits();
        self.replaying || waits.plan_run || waits.worktree_move
    }

    /// The writes out moved under this tab (`TabMsg::OutsMoved`): one
    /// another model asked for went on at its ask (`hub::ask`) — the tab
    /// settles from there, and the Commit button waits on it from here, as
    /// on the tab's own from theirs (`ask_session`).
    ///
    /// A write of a session that went is not this page's to settle: woken
    /// for it at git's answer, the page has it taken off the list — or,
    /// with a session standing, read again for first (`ops::Outs::prune_closed`).
    pub(super) fn outs_heard(&mut self) {
        crate::hub::prune_closed(self.tab_id);
        self.read_writes_out(false);
    }

    /// What the writes out `over` may change together — everything while
    /// the tab stands down.
    pub(super) fn held_footprint(&self, over: crate::ops::Over<'_>) -> Footprint {
        if self.standing {
            return Footprint::everything();
        }
        let outs = self.outs.borrow();
        match over {
            crate::ops::Over::Opened(ids) => outs.of(ids),
            crate::ops::Over::All => outs.all(),
        }
    }

    /// Whether `door` waits — its gate holds it (`hub::Gate::Door`, the rule
    /// `hub::ask` turns the press away on), HEAD at `head`; every door
    /// while the tab stands down. `None` — a word no door spells, or an
    /// entry's name that is no commit — waits on any write out.
    pub(super) fn door_waits_on(&self, door: Option<Door<'_>>, head: Head<'_>) -> bool {
        let outs = self.outs.borrow();
        let out = if self.standing {
            Footprint::everything()
        } else {
            outs.all()
        };
        match door {
            Some(door) => {
                crate::hub::gate_held(Gate::Door(door), &out, &outs.unanswered(), false, head)
            }
            None => !out.is_none(),
        }
    }

    /// Whether the Commit button's gate holds it (`hub::Gate::Commit`),
    /// amending as the pane shows (`amend_watched`), a press holding the
    /// index's writes back as `index_unseen` says — the rule `hub::ask`
    /// turns its press away on.
    pub(super) fn commit_gate_holds(&self, index_unseen: bool) -> bool {
        let tree = crate::hub::drawn_tree(self.tab_id);
        let outs = self.outs.borrow();
        crate::hub::gate_held(
            Gate::Commit {
                amend: self.amend_watched,
            },
            &outs.all(),
            &outs.unanswered(),
            index_unseen,
            tree.head(),
        )
    }

    /// [`Self::door_waits_on`] for the door the page names by `word`
    /// ([`door_of`]), HEAD where the tab's worktree drew it.
    pub(super) fn door_waits_for(&self, word: &str, name: &str) -> bool {
        let lands = lands_of(name);
        let tree = crate::hub::drawn_tree(self.tab_id);
        let branches = crate::hub::drawn_branches(self.tab_id);
        self.door_waits_on(door_of(word, name, lands.as_ref(), &branches), tree.head())
    }

    /// The switch to the remote branch `start` lists as, landing on the
    /// local branch `local` (empty for none named): the door the press goes
    /// through (`Door::SwitchRemote`), HEAD where the tab's worktree drew it.
    pub(super) fn switch_remote_waits_for(&self, start: &str, local: &str) -> bool {
        let lands = lands_of(start);
        let tree = crate::hub::drawn_tree(self.tab_id);
        let door = Door::SwitchRemote {
            lands: lands.as_ref(),
            local,
        };
        self.door_waits_on(Some(door), tree.head())
    }

    /// The publish question's door: `branch` sent to the remote branch
    /// `target` lists as (`Door::Publish`).
    pub(super) fn publish_waits_for(&self, branch: &str, target: &str) -> bool {
        let lands = lands_of(target);
        let tree = crate::hub::drawn_tree(self.tab_id);
        let door = Door::Publish {
            branch,
            lands: lands.as_ref(),
        };
        self.door_waits_on(Some(door), tree.head())
    }

    /// Whether the write `id` may move the tree or HEAD — what the diff's
    /// marks wait on. One not on the list may.
    pub(super) fn moves_tree(&self, id: u64) -> bool {
        self.outs.borrow().moves_tree(id)
    }

    /// Whether a push-kind write on its way to the screen (`unshown`) is
    /// one the toolbar's push to `target` waits for, HEAD at `head` — what
    /// its ring turns on. One out of this tab's sight (no footprint) is
    /// waited for.
    pub(super) fn push_turns(&self, target: &str, head: Head<'_>) -> bool {
        let lands = lands_of(target);
        let push = Door::Push {
            lands: lands.as_ref(),
        }
        .relies(head);
        let outs = self.outs.borrow();
        self.unshown
            .iter()
            .filter(|(_, kind)| *kind == OperationKind::Push)
            .any(|(id, _)| outs.meets(*id, &push))
    }

    /// The writes out, by id.
    pub(super) fn out_ids(&self) -> Vec<u64> {
        self.outs.borrow().ids()
    }

    /// Behind `standMenu`: the menu numbered `stand` (0 the first time)
    /// stands over the writes out now and those asked after.
    pub(super) fn menu_stood(&mut self, stand: i32) -> i32 {
        let out = self.out_ids();
        let stand = self
            .menu_stands
            .stood(usize::try_from(stand).unwrap_or(0), out);
        i32::try_from(stand).unwrap_or(0)
    }

    /// Behind `menuUnder`.
    pub(super) fn menu_read(&mut self, stand: i32) -> Vec<String> {
        let mut stands = std::mem::take(&mut self.menu_stands);
        let words = stands.under(usize::try_from(stand).unwrap_or(0), |over| {
            self.held_footprint(over).words()
        });
        self.menu_stands = stands;
        words
    }

    /// Behind `menuMoved`.
    pub(super) fn menu_shift(&self, stand: i32) -> crate::ops::Moved {
        self.menu_stands
            .moved(usize::try_from(stand).unwrap_or(0), |over| {
                self.held_footprint(over).words()
            })
    }
}
