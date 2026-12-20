//! The deletes, and the rows they take off the screen before git has
//! answered for them (デザイン規約 §消す操作は先に画面から消す).
//!
//! Every press asks the session, and the ask takes off the screen the rows
//! of the names the session accepted the write as taking away
//! (`session::Removed`), under the id it got back — so every row that
//! moves has an answer coming, and a press cannot name rows its write does
//! not take. A leased delete with no object to lease to is turned away
//! before the session, gets no id and moves no row
//! (`RepoTab::ask_on_object`). What the waiting means is `ops::StandIn`'s
//! (tested in `ops::tests::stand_in`); this file is the wiring.
//!
//! The write slots themselves are the signal (`deleteBranch`,
//! `deleteRemoteBranch`, `deleteBranchEverywhere`, `deleteTag`,
//! `deleteTagEverywhere`, `deleteRemoteTag`, `dropStash`,
//! `removeWorktree`): there is no second call for a press to spell out.
//! Only what the arguments cannot say is handed in — `rowGoes`, the lease
//! `expect`, and `at`, the commit the row showed a name here on, which its
//! delete holds to (`NameWrite::DeleteBranch`).

use super::*;

use crate::ops::{Row, StandIn};

/// The door of `name`'s delete, its upstream read off the branches as the
/// sidebar drew them (`branches`): one the listing does not have is read as
/// any upstream, the safe side.
pub(super) fn delete_door<'a>(
    branches: &'a platitude_core::session::RefsSnapshot,
    name: &'a str,
) -> Door<'a> {
    let upstream = branches.local_named(name).map_or(
        platitude_core::menu::UpstreamRead::Unnamed,
        platitude_core::session::BranchItem::upstream_read,
    );
    Door::DeleteBranch { name, upstream }
}

impl RepoTab {
    /// `git branch --delete` (`-D` under `force`). Only the plain form is
    /// kept for its answer (`ops::Answers`). The `-D` a refusal turns the
    /// row into goes through the same door, which that refusal holds no
    /// longer: git refuses `-d` before it deletes anything
    /// (`Outs::turned_down_untouched`).
    pub(super) fn branch_delete(&mut self, name: String, force: bool, at: &str) -> bool {
        let branches = crate::hub::drawn_branches(self.tab_id);
        let gate = Gate::Door(delete_door(&branches, &name));
        let named = name.clone();
        let asked = self.ask_on_object(gate, "delete branch", at, |at| NameWrite::DeleteBranch {
            name: named,
            force,
            at,
        });
        if !force && self.arm_branch_delete(&name, asked) {
            // QML is told the last answer is gone, so a delete of a
            // re-made branch of the same name reads its own answer as
            // a change.
            self.changed();
        }
        asked.is_some()
    }

    /// Writes the plain delete down against its write's id and takes the
    /// last answer down. Says whether the picture QML draws from moved;
    /// apart from the notify so a test can hold it against `settle_write`.
    pub(super) fn arm_branch_delete(&mut self, name: &str, accepted: Option<u64>) -> bool {
        self.answers.asked(
            accepted,
            crate::ops::Asked::BranchDelete {
                name: name.to_string(),
            },
        );
        self.read_branch_delete_out()
    }

    /// Copies the card's picture out of its owner, as [`Self::stand_in`]
    /// does for `gone`. Says whether any of it moved. Where the answer
    /// stands is the owner's own (`ops::Answers`).
    pub(super) fn read_branch_delete_out(&mut self) -> bool {
        let landed = self.answers.delete_landed().to_string();
        let refused = self.answers.delete_refused().to_string();
        if landed == self.branch_delete_landed && refused == self.branch_delete_refused {
            return false;
        }
        self.branch_delete_landed = landed;
        self.branch_delete_refused = refused;
        true
    }

    /// `git push <remote> --delete <branch>`: only the remote row leaves,
    /// keyed by its own name. `expect` is the commit the row showed, which
    /// the delete is leased to (`remote::delete_remote_branch`).
    pub(super) fn remote_branch_delete(&mut self, target: TrackedBranch, expect: String) {
        self.ask_on_object(Gate::Open, "delete remote branch", &expect, |expect| {
            RemoteWrite::DeleteRemoteBranch { target, expect }
        });
    }

    /// Both halves as one queued write, so it is one thing to put back.
    pub(super) fn branch_delete_everywhere(
        &mut self,
        branch: String,
        target: TrackedBranch,
        force: bool,
        (expect, at): (&str, &str),
    ) {
        const WHAT: &str = "delete branch everywhere";
        let Some(at) = crate::encode::oid_arg(at) else {
            self.pin_turned_away(WHAT);
            return;
        };
        // The branch's delete as its card's, which the row's line relies on
        // no less than (`Door::DeleteBranch`).
        let name = branch.clone();
        let branches = crate::hub::drawn_branches(self.tab_id);
        let gate = Gate::Door(delete_door(&branches, &name));
        self.ask_on_object(gate, WHAT, expect, |expect| {
            RemoteWrite::DeleteBranchEverywhere {
                branch,
                target,
                force,
                expect,
                at,
            }
        });
    }

    /// `git tag --delete`: only the name goes.
    pub(super) fn tag_delete(&mut self, name: String, at: &str) {
        self.ask_on_object(Gate::Open, "delete tag", at, |at| NameWrite::DeleteTag {
            name,
            at,
        });
    }

    /// `git push <remote> --delete refs/tags/<tag>` — fully qualified: a
    /// bare name a branch shares over there is refused and neither is
    /// deleted (`remote::delete_remote_tag`).
    ///
    /// `row_goes`: the sidebar's row leaves only where the remote alone
    /// had the name; one held here too keeps its row and loses the badge
    /// (`RefTagMenu`). The row knows which, so it travels with the press,
    /// as does `expect`, the commit it showed the tag on — the lease.
    pub(super) fn remote_tag_delete(&mut self, target: RemoteTag, row_goes: bool, expect: String) {
        const WHAT: &str = "delete remote tag";
        match crate::encode::oid_arg(&expect) {
            Some(expect) => {
                let shown = Shown {
                    far_tag_row: row_goes,
                    ..Shown::default()
                };
                self.ask_showing(Gate::Open, FarTagWrite::Delete { target, expect }, shown);
            }
            None => {
                self.pin_turned_away(WHAT);
            }
        }
    }

    /// The remote's copy and then `git tag --delete`, as one queued
    /// write: a lease the remote refuses stops it with nothing touched
    /// (`FarTagWrite::DeleteEverywhere`).
    pub(super) fn tag_delete_everywhere(&mut self, target: RemoteTag, (expect, at): (&str, &str)) {
        const WHAT: &str = "delete tag everywhere";
        let Some(at) = crate::encode::oid_arg(at) else {
            self.pin_turned_away(WHAT);
            return;
        };
        self.ask_on_object(Gate::Open, WHAT, expect, |expect| {
            FarTagWrite::DeleteEverywhere { target, expect, at }
        });
    }

    /// `git stash drop` (destructive). No chip goes: a stash is a row of
    /// its own, leaving with the walk.
    pub(super) fn stash_drop(&mut self, oid: String) {
        self.ask_on_object(Gate::Open, "stash drop", &oid, |oid| StashWrite::Drop {
            oid,
        });
    }

    /// `git worktree remove`. The WORKTREES row goes, keyed by the path
    /// the row carries, and with it what the worktree marks: the chip with
    /// its folder's name where it is on no branch, the branch's mark as
    /// another worktree's where it has one out — the branch keeps its row.
    pub(super) fn worktree_remove(&mut self, path: String, name: String, branch: String) {
        let shown = Shown {
            worktree: (&name, &branch),
            ..Shown::default()
        };
        let write = TreeWrite::RemoveWorktree {
            path,
            name: name.clone(),
        };
        self.ask_showing(Gate::Open, write, shown);
    }

    /// git's answer to any write. Refused, the rows come back before the
    /// drain's notify, so the row is on screen when the reader is told
    /// (`RepoPage.absorbWriteResult`); landed, they stay away until a
    /// reading proves them gone. Another write's answer moves nothing
    /// (`ops::StandIn`).
    pub(super) fn delete_answered(&mut self, id: u64, failed: bool, reads_from: u64) {
        // No notify: this runs inside the drain, and one raised mid-batch
        // would show a half-drained tab (`drain`).
        self.stand_in(|gone| gone.answered(id, failed, reads_from));
    }

    /// The session standing read again for the write `id` of a session
    /// that went, and the lists have drawn what it read: a delete it was
    /// lets its rows go (`ops::StandIn::read_for`). Answers whether a row
    /// moved.
    pub(super) fn delete_read_for(&mut self, id: u64) -> bool {
        self.stand_in(|gone| gone.read_for(id))
    }

    /// A list has drawn a reading, so each row is asked again whether its
    /// list has caught up. Which list is not passed: every row answers off
    /// its own, so naming one could only name it wrongly
    /// (`ops::StandIn::look_again`).
    pub(super) fn note_listing_drawn(&mut self) {
        if self.stand_in(StandIn::look_again) {
            self.changed();
        }
    }

    /// Takes the picture of whatever this tab is already standing in for,
    /// without moving anything (`attach_feed`): the stand-in is the hub's
    /// and outlives the page, so a page built over a delete still out has
    /// to be told.
    pub(super) fn read_stand_in(&mut self) {
        self.stand_in(|_| {});
    }

    /// Takes a press's rows off the screen under its write's id, and
    /// notifies so they leave at the press ([`Self::ask_session`]).
    pub(super) fn took_away(&mut self, rows: &[(Row, String)], accepted: u64) {
        let rows: Vec<(Row, &str)> = rows
            .iter()
            .map(|(row, name)| (*row, name.as_str()))
            .collect();
        if self.stand_in(|gone| gone.asked(&rows, Some(accepted))) {
            self.changed();
        }
    }

    /// Moves this tab's stand-in on and copies its picture into `gone`,
    /// saying whether it moved. The copy keeps bindings out of the hub's
    /// borrow (rules/app-ui.md §Qt Bridges・QML の不変条件).
    fn stand_in(&mut self, f: impl FnOnce(&mut StandIn)) -> bool {
        let rows = crate::hub::stand_in(self.tab_id, f);
        if rows == self.gone {
            return false;
        }
        self.gone = rows;
        self.gone_seq = self.gone_seq.wrapping_add(1);
        true
    }
}
