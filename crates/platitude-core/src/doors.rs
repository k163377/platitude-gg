//! The doors: the presses outside a menu — the toolbar's, the panes', a
//! double click, the exit card — and what each relies on
//! ([`Door::relies`]), matched against the writes out as a menu row is
//! (`footprint`).
//!
//! **HEAD is where the screen drew it** ([`Head`], built from the tree the
//! screen stands on alone — [`TreeStanding::head`]), never a name the caller
//! passes: a door asked with the branch it read somewhere else would rely
//! on that one. **Every door is one arm of the exhaustive match**, beside
//! the menus' rows (`menu::decide`): a door that presses what a row
//! presses relies on what that row does.

use crate::footprint::{Reliance, Scope};
use crate::offers::TreeStanding;
use crate::remote::TrackingRef;

/// HEAD as the screen drew it: the branch it stands on, empty detached and
/// before HEAD is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head<'a> {
    branch: &'a str,
}

impl TreeStanding {
    /// HEAD as this reading has it, for a door to rely on ([`Door::relies`]).
    #[must_use]
    pub fn head(&self) -> Head<'_> {
        Head {
            branch: &self.branch,
        }
    }

    /// HEAD as this reading has it, for another worktree of the repository
    /// to read this one's writes by (`Footprint::elsewhere`): not known
    /// before HEAD is read.
    #[must_use]
    pub fn there(&self) -> crate::footprint::HeadThere<'_> {
        use crate::footprint::HeadThere;
        if self.detached {
            HeadThere::Detached
        } else if self.branch.is_empty() {
            HeadThere::Unknown
        } else {
            HeadThere::On(&self.branch)
        }
    }
}

/// One door.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Door<'a> {
    /// The toolbar's push of HEAD's branch: where it lands, the remote
    /// branch's tracking ref (`None` where the screen knows no destination),
    /// and the remotes that say so.
    Push { lands: Option<&'a TrackingRef> },
    /// The publish question, raised from a branch's row: the branch it sends
    /// — HEAD's or not — and where it lands.
    Publish {
        branch: &'a str,
        lands: Option<&'a TrackingRef>,
    },
    /// The band's fetch. It reads nothing off the screen — which remotes,
    /// and what they hold, are git's to find as it runs — and queues behind
    /// whatever is out; a fetch of its own already running is the button's
    /// to turn presses away for (`BandFetchButton.busy`).
    Fetch,
    /// The toolbar's stash, and a file row's stash of the chosen files: the
    /// tree it takes. The list it adds to is not read: an entry another
    /// write takes off is acted on by its commit as that write runs
    /// (`stash` module doc).
    Stash,
    /// An entry brought back — the details pane's stash band and a stash
    /// row's `apply` / `pop`: the tree it writes into and the entry, not the
    /// list. A drop or a rename of another entry renumbers it; the write
    /// acts on it by its commit as it runs (`stash` module doc), as the row
    /// reads it (`menu::Row::ApplyStash`).
    StashEntry { entry: crate::Oid },
    /// The exit card's way out of a stopped operation (`--continue`,
    /// `--skip`, `--abort`): the tree and HEAD it writes.
    Tree,
    /// The working tree pane's Commit: the tree and HEAD it commits onto —
    /// and, amending, whether HEAD's commit is on a remote already, which
    /// its `already pushed` tag reads.
    Commit { amend: bool },
    /// The details pane's save: a commit's message rewritten, and whether
    /// the commit is on a remote already (its warning).
    Reword,
    /// A rebase plan's run.
    Plan,
    /// A double click or a toolbar card's press on a branch another worktree
    /// has out — a remote branch's through the local one of its name —, which
    /// stands the tab in that worktree
    /// (`offers::SwitchAction::OpenHolder`): it writes nothing here, so it
    /// waits only for what may change which worktree that is
    /// ([`Reliance::going_to_worktree`]) — of the writes left running in
    /// that worktree too, so not for a commit.
    OpenHolder,
    /// A switch by double click or a toolbar card to the local branch
    /// `name`.
    Switch { name: &'a str },
    /// The same to a remote branch (`None` for none named), landing on the
    /// local branch `local` of its name — where that one stands too; empty
    /// where the press names none. The page asks it as the press does, by
    /// both names (`RepoTab.switchRemoteWaits`). The press carries the
    /// commit and the landing the row showed (`branch::CheckoutTarget::Create`):
    /// a write to the remotes' configuration changes neither.
    SwitchRemote {
        lands: Option<&'a TrackingRef>,
        local: &'a str,
    },
    /// A new branch's name, asked as its question or box opens (the graph's
    /// question over a commit, the left panel's box, a worktree's question):
    /// the branch it makes is switched to, so it waits for what may move
    /// HEAD. The name is not typed yet.
    BranchName,
    /// A branch's delete by its card, with the upstream it is configured
    /// with as the branches' listing drew it (`BranchItem::upstream_read`).
    DeleteBranch {
        name: &'a str,
        upstream: crate::menu::UpstreamRead<'a>,
    },
    /// The recover band's restore: it brings back any kind of thing — so
    /// every write out holds it.
    Recover,
}

impl Door<'_> {
    /// What the door relies on, with HEAD where the screen drew it.
    #[must_use]
    pub fn relies(self, head: Head<'_>) -> Reliance {
        let none = Reliance::nothing();
        let lands_on = |lands: Option<&TrackingRef>| match lands {
            Some(lands) => Scope::Tracking(lands.clone()),
            None => Scope::AllTracking,
        };
        let head = head.branch;
        match self {
            // What it sends, and where it goes: HEAD's branch's upstream.
            Self::Push { lands } => none
                .head(head)
                .head_config(head)
                .on(Scope::Remotes)
                .on(lands_on(lands)),
            Self::Publish { branch, lands } => none
                .branch(branch, Some(head))
                .branch_config(branch, Some(head))
                .on(Scope::Remotes)
                .on(lands_on(lands)),
            Self::Fetch => none,
            Self::Stash => none.on(Scope::Tree),
            Self::StashEntry { entry } => none.on(Scope::Tree).on(Scope::StashEntry(entry)),
            Self::Tree => none.on(Scope::Tree).head(head),
            Self::Commit { amend: false } => none.on(Scope::Tree).head(head),
            Self::Commit { amend: true } => none.on(Scope::Tree).head(head).on(Scope::Published),
            Self::Reword => none.on(Scope::Tree).head(head).on(Scope::Published),
            // Whether anything else holds the tip it rewrites — a branch, one
            // another worktree has out, a remote-tracking ref, a tag, a stash
            // — is whether the run is held, as the menus' `Drop`.
            Self::Plan => none
                .on(Scope::Tree)
                .head(head)
                .on(Scope::Branches)
                .on(Scope::Worktrees)
                .on(Scope::AllTracking)
                .on(Scope::Tags)
                .on(Scope::Stash),
            Self::OpenHolder => Reliance::going_to_worktree(),
            Self::Switch { name } => none
                .on(Scope::Tree)
                .head(head)
                .on(Scope::Worktrees)
                .on(Scope::BranchTip(name.to_string())),
            Self::SwitchRemote { lands, local } => {
                let switch = none
                    .on(Scope::Tree)
                    .head(head)
                    .on(Scope::Worktrees)
                    .on(lands_on(lands));
                if local.is_empty() {
                    switch
                } else {
                    switch.on(Scope::BranchTip(local.to_string()))
                }
            }
            Self::BranchName => none.head(head),
            // `--delete` asks whether it is merged into its upstream too,
            // as the row does (`menu::decide`'s `delete_branch`).
            Self::DeleteBranch { name, upstream } => none
                .head(head)
                .on(Scope::Worktrees)
                .branch(name, None)
                .branch_config(name, None)
                .and(upstream.relies(Some(head))),
            Self::Recover => Reliance::everything(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::footprint::{Footprint, HeadThere};

    fn at(branch: &str) -> TreeStanding {
        TreeStanding {
            branch: branch.to_string(),
            ..TreeStanding::default()
        }
    }

    /// A door reads HEAD's branch off the tree the screen drew: a write
    /// naming that branch by its name holds it back, and one naming another
    /// branch does not.
    #[test]
    fn a_door_relies_on_the_branch_the_drawn_tree_stands_on() {
        let on_main = Footprint::of([Scope::BranchTip("main".into())]);
        assert!(on_main.meets(&Door::Tree.relies(at("main").head())));
        assert!(!on_main.meets(&Door::Tree.relies(at("side").head())));
        assert!(
            !on_main.meets(&Door::Tree.relies(at("").head())),
            "detached"
        );
    }

    /// The publish question names the branch it sends, HEAD's or not; the
    /// toolbar's push sends HEAD's.
    #[test]
    fn the_publish_question_relies_on_the_branch_it_sends() {
        let lands = TrackingRef::listed("origin/side");
        let on_side = Footprint::of([Scope::BranchTip("side".into())]);
        let publish = Door::Publish {
            branch: "side",
            lands: Some(&lands),
        };
        assert!(on_side.meets(&publish.relies(at("main").head())));
        let push = Door::Push {
            lands: Some(&lands),
        };
        assert!(!on_side.meets(&push.relies(at("main").head())));
    }

    /// One entry taken off the stash list holds what brings that entry
    /// back — never what brings another entry back, nor the toolbar's
    /// stash: their writes find their entry by its commit as they run.
    #[test]
    fn an_entry_taken_away_holds_its_own_door_alone() {
        let entry =
            |digit: char| crate::Oid::from_hex_str(&digit.to_string().repeat(40)).expect("an oid");
        let drop_one = Footprint::of([Scope::StashEntry(entry('1'))]);
        let tree = at("main");
        let head = tree.head();
        assert!(drop_one.meets(&Door::StashEntry { entry: entry('1') }.relies(head)));
        assert!(!drop_one.meets(&Door::StashEntry { entry: entry('2') }.relies(head)));
        assert!(!drop_one.meets(&Door::Stash.relies(head)));
    }

    /// The band's fetch waits for nothing out: it reads nothing off the
    /// screen, and queues behind a push or a remote branch's delete.
    #[test]
    fn the_fetch_waits_for_nothing() {
        let relies = Door::Fetch.relies(at("main").head());
        assert!(!Footprint::everything().meets(&relies));
    }

    /// The first push of HEAD's branch records its upstream and moves no
    /// branch: the doors that read where HEAD stands — a commit, a stage, a
    /// switch — stay open under it, and the push's own waits.
    #[test]
    fn a_first_push_holds_the_push_and_not_the_doors_reading_where_head_is() {
        let lands = TrackingRef::listed("origin/main");
        let first_push = Footprint::of([
            Scope::BranchConfig("main".into()),
            Scope::Tracking(lands.clone()),
            Scope::Published,
        ]);
        let head = at("main");
        for door in [
            Door::Tree,
            Door::Stash,
            Door::BranchName,
            Door::Switch { name: "side" },
        ] {
            assert!(!first_push.meets(&door.relies(head.head())), "{door:?}");
        }
        let push = Door::Push {
            lands: Some(&lands),
        };
        assert!(first_push.meets(&push.relies(head.head())));
    }

    /// A push of HEAD's branch, first or not, may put HEAD's commit on a
    /// remote: an amend waits for it — its `already pushed` tag would be
    /// read before the push landed — and a plain commit does not.
    #[test]
    fn an_amend_waits_for_a_push_and_a_commit_does_not() {
        let lands = TrackingRef::listed("origin/main");
        let head = at("main");
        for push in [
            Footprint::of([Scope::Tracking(lands.clone()), Scope::Published]),
            Footprint::of([
                Scope::BranchConfig("main".into()),
                Scope::Tracking(lands.clone()),
                Scope::Published,
            ]),
            Footprint::of([Scope::AllTracking, Scope::Published]),
        ] {
            assert!(
                push.meets(&Door::Commit { amend: true }.relies(head.head())),
                "{push:?}"
            );
            assert!(
                !push.meets(&Door::Commit { amend: false }.relies(head.head())),
                "{push:?}"
            );
        }
        let fetch = Footprint::of([Scope::AllTracking, Scope::Tags, Scope::all_far_tags()]);
        assert!(fetch.meets(&Door::Commit { amend: true }.relies(head.head())));
        let stage = Footprint::of([Scope::Tree]);
        for amend in [false, true] {
            assert!(stage.meets(&Door::Commit { amend }.relies(head.head())));
        }
    }

    /// A switch to a remote branch lands on the local branch of its name:
    /// a write moving that one holds it as one moving the remote branch's
    /// ref does, and one moving another branch does not. A write to the
    /// remotes' configuration does not: the press carries the commit and
    /// the landing the row showed.
    #[test]
    fn a_switch_to_a_remote_branch_relies_on_the_local_one_it_lands_on() {
        let lands = TrackingRef::listed("origin/topic");
        let head = at("main");
        let switch = Door::SwitchRemote {
            lands: Some(&lands),
            local: "topic",
        }
        .relies(head.head());
        assert!(Footprint::of([Scope::BranchTip("topic".into())]).meets(&switch));
        assert!(Footprint::of([Scope::Tracking(lands.clone())]).meets(&switch));
        assert!(!Footprint::of([Scope::BranchTip("other".into())]).meets(&switch));
        assert!(!Footprint::of([Scope::Remotes]).meets(&switch));
    }

    /// A branch another worktree has out is opened there, nothing written
    /// here: a stage, a commit, a switch and a fetch leave its door open,
    /// where they hold the doors of a move, and so does a commit running in
    /// that worktree; a write to the worktrees holds it — the menus' `Open`
    /// row relies on the same (`menu::decide`).
    #[test]
    fn a_holders_door_waits_for_the_worktrees_alone() {
        let head = at("main");
        let opens = Door::OpenHolder.relies(head.head());
        let move_here = Door::Switch { name: "topic" }.relies(head.head());
        let commit = Footprint::of([Scope::Tree, Scope::Head]);
        for out in [
            Footprint::of([Scope::Tree]),
            commit.clone().with(Scope::BranchOut),
            commit.elsewhere(HeadThere::On("side")),
            commit,
        ] {
            assert!(!out.meets(&opens), "{out:?}");
            assert!(out.meets(&move_here), "{out:?}");
        }
        assert!(!Footprint::of([Scope::AllTracking]).meets(&opens));
        assert!(Footprint::of([Scope::Worktrees]).meets(&opens));
    }

    /// The restore brings back any kind of thing: a write out of any kind
    /// holds it, and none leaves it open.
    #[test]
    fn the_restore_waits_for_every_write() {
        let head = at("main");
        let recover = Door::Recover.relies(head.head());
        for footprint in [
            Footprint::of([Scope::Tag("v1".into())]),
            Footprint::of([Scope::ToolConfig]),
            Footprint::of([Scope::Tracking(TrackingRef::listed("origin/x"))]),
        ] {
            assert!(footprint.meets(&recover), "{footprint:?}");
        }
        assert!(!Footprint::none().meets(&recover));
    }

    /// A branch's delete asks whether it is merged into its upstream, as
    /// its row does (`menu::decide`): the delete of that upstream's remote
    /// branch holds it, another's does not, and an upstream the listing has
    /// not read is held by any.
    #[test]
    fn a_branch_delete_waits_on_its_upstream_as_its_row_does() {
        use crate::menu::{UpstreamName, UpstreamRead};
        let tree = at("main");
        let far_delete = |short: &str| Footprint::of([Scope::Tracking(TrackingRef::listed(short))]);
        let door = |upstream| {
            Door::DeleteBranch {
                name: "topic",
                upstream,
            }
            .relies(tree.head())
        };
        let tracks = UpstreamRead::Named(UpstreamName::Remote("origin/topic"));
        assert!(far_delete("origin/topic").meets(&door(tracks)));
        assert!(!far_delete("origin/other").meets(&door(tracks)));
        assert!(!far_delete("origin/topic").meets(&door(UpstreamRead::Nothing)));
        assert!(far_delete("origin/other").meets(&door(UpstreamRead::Unnamed)));
        let here = UpstreamRead::Named(UpstreamName::Here("base"));
        assert!(Footprint::of([Scope::BranchTip("base".into())]).meets(&door(here)));
    }
}
