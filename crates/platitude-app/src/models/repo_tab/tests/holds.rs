//! What the doors and the menus hold back on (`repo_tab::holds`): each write
//! out by its own footprint and the order it was asked in, a write whose
//! footprint the tab never heard and the tab standing down as everything.

use super::super::*;
use super::drain_inputs::{answered, standing_on, started};
use platitude_core::OperationKind as K;
use platitude_core::footprint::{Footprint, HeadThere, Scope};

fn tracking(short: &str) -> Scope {
    Scope::Tracking(platitude_core::remote::TrackingRef::listed(short))
}

/// Whether the door the page names by `word` waits on `tab`, naming `name`,
/// with HEAD on `head` as the worktree drew it. `switch-remote` is the
/// switch to the remote branch `name` the page asks by both names
/// (`RepoTab::switch_remote_waits_for`), with no local branch named here.
fn waits_at(tab: &RepoTab, word: &str, name: &str, head: &str) -> bool {
    let tree = standing_on(head);
    let lands = super::super::holds::lands_of(name);
    // The branch a delete names, listed and tracking nothing: the door reads
    // the branch, HEAD and the worktrees alone.
    let listed = platitude_core::session::RefsSnapshot {
        locals: vec![crate::models::nav::testkit::local(name, false)],
        ..Default::default()
    };
    let door = if word == "switch-remote" {
        Some(platitude_core::doors::Door::SwitchRemote {
            lands: lands.as_ref(),
            local: "",
        })
    } else {
        super::super::holds::door_of(word, name, lands.as_ref(), &listed)
    };
    tab.door_waits_on(door, tree.head())
}

/// A tab with these writes out, asked in this order.
fn out(writes: &[(u64, Footprint)]) -> RepoTab {
    let mut tab = RepoTab::default();
    for (id, footprint) in writes {
        tab.put_out(*id, Some(footprint.clone()));
    }
    tab
}

/// A remote branch's delete holds back the doors that read that remote
/// branch, and no other.
#[test]
fn a_remote_branch_delete_holds_back_the_doors_reading_it_alone() {
    let tab = out(&[(1, Footprint::of([tracking("origin/x")]))]);
    for (door, name, head, waits) in [
        ("push", "origin/x", "x", true),
        ("push", "origin/main", "main", false),
        ("fetch", "", "", false),
        ("stash", "", "", false),
        ("tree", "", "main", false),
        ("reword", "", "main", false),
        ("plan", "", "main", true),
        ("switch", "x", "main", false),
        ("switch-remote", "origin/x", "main", true),
        ("switch-remote", "origin/y", "main", false),
        ("branch-name", "", "main", false),
        ("delete-branch", "x", "main", false),
    ] {
        assert_eq!(waits_at(&tab, door, name, head), waits, "{door} {name}");
    }
}

/// A branch's push that tracks already names where it lands and that
/// commits may be on a remote now (`RemoteWrite::Push`'s footprint, off
/// the spec its press decided): the same branch's push and what weighs whether
/// a commit is published wait; another branch's push and the tree do not.
#[test]
fn a_push_holds_back_where_it_lands_and_the_published_warnings_alone() {
    let tab = out(&[(
        1,
        Footprint::of([tracking("origin/topic"), Scope::Published]),
    )]);
    for (door, name, head, waits) in [
        ("push", "origin/topic", "topic", true),
        ("push", "origin/main", "main", false),
        ("tree", "", "topic", false),
        ("stash", "", "", false),
        ("reword", "", "topic", true),
        ("switch", "main", "topic", false),
        ("switch-remote", "origin/main", "topic", false),
        ("delete-branch", "main", "topic", false),
    ] {
        assert_eq!(waits_at(&tab, door, name, head), waits, "{door} {name}");
    }
}

/// A write naming HEAD's branch's tip alone — a fast-forward of it —
/// holds back every door reading where HEAD stands when that branch is
/// HEAD's, and only then.
#[test]
fn a_write_moving_heads_branch_holds_back_every_door_that_reads_head() {
    let tab = out(&[(1, Footprint::of([Scope::BranchTip("main".into())]))]);
    for (door, name) in [
        ("push", "origin/main"),
        ("tree", ""),
        ("switch", "side"),
        ("switch-remote", "origin/side"),
        ("branch-name", ""),
        ("delete-branch", "side"),
    ] {
        assert!(waits_at(&tab, door, name, "main"), "{door}: HEAD on main");
        assert!(
            !waits_at(&tab, door, name, "side2"),
            "{door}: HEAD elsewhere"
        );
    }
    assert!(!waits_at(&tab, "fetch", "", "main"));
    assert!(!waits_at(&tab, "stash", "", "main"));
}

/// `git branch -u` — or the first push, which records the upstream — names
/// what HEAD's branch is set to alone: the push of it waits, and the doors
/// reading where HEAD stands — a commit, a stage, a switch — stay open.
#[test]
fn a_write_setting_heads_branch_up_holds_back_its_push_alone() {
    for footprint in [
        Footprint::of([Scope::BranchConfig("main".into())]),
        Footprint::of([
            Scope::BranchConfig("main".into()),
            tracking("origin/main"),
            Scope::Published,
        ]),
    ] {
        let tab = out(&[(1, footprint.clone())]);
        assert!(
            waits_at(&tab, "push", "origin/main", "main"),
            "{footprint:?}: the push of main"
        );
        for (door, name) in [
            ("tree", ""),
            ("stash", ""),
            ("switch", "side"),
            ("branch-name", ""),
        ] {
            assert!(!waits_at(&tab, door, name, "main"), "{footprint:?}: {door}");
        }
    }
}

/// A word no door spells waits on any write out — and on none while none
/// is.
#[test]
fn a_door_nobody_described_waits_on_any_write() {
    assert!(!waits_at(&RepoTab::default(), "no-such-door", "", ""));
    let tab = out(&[(1, Footprint::of([Scope::ToolConfig]))]);
    assert!(waits_at(&tab, "no-such-door", "", ""));
}

/// A menu holds back every write out; of them, the ones out as it opened
/// are read apart, by id.
#[test]
fn a_menu_holds_back_every_write_out_and_reads_those_it_opened_over_apart() {
    use crate::ops::Over;
    let tab = out(&[
        (1, Footprint::of([Scope::Tag("one".into())])),
        (2, Footprint::of([Scope::Tag("two".into())])),
    ]);
    assert_eq!(
        tab.held_footprint(Over::All).words(),
        ["tag:one", "tag:two"]
    );
    assert_eq!(tab.held_footprint(Over::Opened(&[1])).words(), ["tag:one"]);
    assert!(tab.held_footprint(Over::Opened(&[])).is_none());
}

/// A write seen starting before its footprint was heard is everything; the
/// footprint, once heard, narrows it.
#[test]
fn a_write_whose_footprint_was_not_heard_is_everything_until_it_is() {
    let mut tab = RepoTab::default();
    tab.put_out(1, None);
    assert!(tab.held_footprint(crate::ops::Over::All).is_everything());
    assert!(tab.moves_tree(1));
    tab.put_out(1, Some(Footprint::of([tracking("origin/x")])));
    assert!(!tab.held_footprint(crate::ops::Over::All).is_everything());
    assert!(!tab.moves_tree(1));
}

/// The tab standing down holds back everything, whatever is out.
#[test]
fn the_tab_standing_down_holds_back_everything() {
    let tab = RepoTab {
        standing: true,
        ..RepoTab::default()
    };
    assert!(
        tab.held_footprint(crate::ops::Over::Opened(&[]))
            .is_everything()
    );
    assert!(waits_at(&tab, "stash", "", ""));
}

/// Which writes may move the tree or HEAD: a stage and a commit do, a
/// remote branch's delete does not, one the tab never heard of may.
#[test]
fn the_writes_that_may_move_the_tree_are_told_apart() {
    let tab = out(&[
        (1, Footprint::of([Scope::Tree])),
        (2, Footprint::of([Scope::Tree, Scope::Head])),
        (3, Footprint::of([tracking("origin/x")])),
    ]);
    assert!(tab.moves_tree(1));
    assert!(tab.moves_tree(2));
    assert!(!tab.moves_tree(3));
    assert!(tab.moves_tree(9));
}

/// Each settle takes its own write out, and moves the revision the doors
/// and the menus read again on, as the tab reads it again to tell
/// (`read_holds`).
#[test]
fn a_settle_takes_its_own_write_out() {
    let mut tab = out(&[
        (1, Footprint::of([Scope::Tag("one".into())])),
        (2, Footprint::of([Scope::Tag("two".into())])),
    ]);
    tab.read_holds();
    let revision = tab.writes_out_revision;
    tab.out_settled(1);
    assert_eq!(tab.out_ids(), [2]);
    assert!(tab.read_holds(), "the list moved");
    assert_ne!(tab.writes_out_revision, revision);
    tab.out_settled(1);
    assert!(!tab.read_holds(), "nothing left the list");
}

/// A write that did not go on through `hub::ask` holds back only what its
/// footprint meets, from the start that says it (`TabMsg::WriteFootprint`),
/// as an asked one does.
#[test]
fn an_unasked_write_holds_back_only_what_its_footprint_meets() {
    let mut tab = RepoTab::default();
    tab.hear(vec![
        TabMsg::WriteFootprint {
            id: 5,
            footprint: Footprint::of([Scope::AllTracking, Scope::Tags, Scope::all_far_tags()]),
        },
        started(5, K::Fetch),
    ]);
    assert!(!waits_at(&tab, "stash", "", ""));
    assert!(!waits_at(&tab, "tree", "", "main"));
    assert!(
        !waits_at(&tab, "fetch", "", ""),
        "the band's fetch reads nothing"
    );
    assert!(waits_at(&tab, "push", "origin/main", "main"));
}

/// A write another model put on the tab's list (`hub::ask` — the plan's run,
/// a discard's restore) holds the doors back at once and sets the tab
/// settling, through the list the two share; the Commit button waits on it
/// as the tab drains the word of it (`TabMsg::OutsMoved`).
#[test]
fn a_write_another_model_asked_for_holds_back_at_once_and_the_commit_button_as_heard() {
    let mut tab = RepoTab::default();
    let shared = std::rc::Rc::clone(&tab.outs);
    shared
        .borrow_mut()
        .out(7, Some(Footprint::of([Scope::Tree, Scope::Head])));
    assert!(waits_at(&tab, "tree", "", "main"), "held back from the ask");
    assert!(tab.settling());
    assert!(!tab.commit_waits, "not heard of yet");
    tab.hear(vec![TabMsg::OutsMoved]);
    assert!(tab.commit_waits, "the Commit button waits on it");
}

/// A write that may have moved the tree counts as it settles, so a menu
/// standing under another still out takes the tree it left; one that does
/// not move it counts nothing.
#[test]
fn a_tree_write_settling_is_counted_and_another_is_not() {
    let mut tab = out(&[
        (1, Footprint::of([Scope::Tree, Scope::Head])),
        (2, Footprint::of([Scope::Tree])),
        (3, Footprint::of([tracking("origin/x")])),
    ]);
    tab.out_settled(3);
    assert_eq!(tab.tree_writes_settled, 0, "a remote branch's delete");
    tab.out_settled(1);
    assert_eq!(
        tab.tree_writes_settled, 1,
        "the commit, with the stage still out"
    );
    tab.out_settled(1);
    assert_eq!(tab.tree_writes_settled, 1, "settled once");
}

/// A menu raised under a write that may move the tree stands on the
/// worktree as the screen drew it when that began — not as the poll reads
/// it partway —, read anew as one settles with another still out, and let
/// go once none is (`hold_tree`).
#[test]
fn a_menu_under_a_tree_write_stands_on_the_tree_as_it_was_asked() {
    let tab_id = crate::hub::testkit::installed_tab();
    let drawn = |branch: &str| {
        crate::hub::tree_drawn(
            tab_id,
            platitude_core::offers::TreeStanding {
                branch: branch.into(),
                ..platitude_core::offers::TreeStanding::default()
            },
            platitude_core::remote::HeadPush::default(),
        );
    };
    let held = |tab: &RepoTab| {
        tab.tree_at_ask
            .as_ref()
            .map(|reading| reading.standing.branch.clone())
    };
    drawn("main");
    let mut tab = out(&[
        (1, Footprint::of([Scope::Tree, Scope::Head])),
        (2, Footprint::of([Scope::Tree])),
    ]);
    tab.tab_id = tab_id;
    assert!(tab.read_holds());
    assert_eq!(held(&tab).as_deref(), Some("main"));
    drawn("partway");
    assert!(
        !tab.read_holds(),
        "the screen moving under it moves nothing"
    );
    assert_eq!(held(&tab).as_deref(), Some("main"));
    tab.out_settled(1);
    assert!(tab.read_holds());
    assert_eq!(
        held(&tab).as_deref(),
        Some("partway"),
        "what the commit left, the stage still out"
    );
    tab.out_settled(2);
    assert!(tab.read_holds());
    assert_eq!(held(&tab), None, "the menus read the worktree again");
}

/// Stood in another worktree with a write still out that may move the tree:
/// the stand lasts until the new session has opened and the worktree drawn
/// where HEAD is — in either order, the drawing told by the hub as it comes
/// —, and the menus then stand on that worktree's drawing, not on the one
/// left (`RepoTab::end_stand`).
#[test]
fn a_stand_under_a_tree_write_ends_on_the_new_worktrees_drawing() {
    use platitude_core::remote::HeadPush;
    let held = |tab: &RepoTab| {
        tab.tree_at_ask
            .as_ref()
            .map(|reading| reading.standing.branch.clone())
    };
    let opened = || TabMsg::Opened {
        title: "repo".into(),
        path: "/side".into(),
        refs_as_files: true,
    };
    for drawn_first in [false, true] {
        let tab_id = crate::hub::testkit::installed_tab();
        crate::hub::tree_drawn(tab_id, standing_on("main"), HeadPush::default());
        let mut tab = out(&[(1, Footprint::of([Scope::Tree, Scope::Head]))]);
        tab.tab_id = tab_id;
        assert!(tab.read_holds());
        assert_eq!(held(&tab).as_deref(), Some("main"));
        crate::hub::tree_forgotten(tab_id, standing_on(""), HeadPush::default());
        tab.forget_the_worktree();
        tab.read_holds();
        let draw = || {
            crate::hub::tree_drawn(tab_id, standing_on("side"), HeadPush::default());
            crate::hub::testkit::tab_feed_drained(tab_id)
        };
        let told = if drawn_first {
            let told = draw();
            tab.hear(told);
            assert!(tab.standing, "drawn, its session not open yet");
            tab.hear(vec![opened()]);
            Vec::new()
        } else {
            tab.hear(vec![opened()]);
            assert!(tab.standing, "open, its HEAD not drawn yet");
            draw()
        };
        assert!(
            drawn_first || told.iter().any(|msg| matches!(msg, TabMsg::TreeDrawn)),
            "the hub tells the drawing"
        );
        tab.hear(told);
        assert!(!tab.standing, "open and drawn (drawn first: {drawn_first})");
        tab.read_holds();
        assert_eq!(
            held(&tab).as_deref(),
            Some("side"),
            "the menus stand on the worktree stood in (drawn first: {drawn_first})"
        );
    }
}

/// Under the held doors a settle reads nothing anew: a replay runs straight
/// on, and the rows are held anyway.
#[test]
fn a_settle_under_the_held_doors_keeps_the_tree_held() {
    let tab_id = crate::hub::testkit::installed_tab();
    let mut tab = out(&[(1, Footprint::of([Scope::Tree]))]);
    tab.tab_id = tab_id;
    tab.answers.asked(Some(9), crate::ops::Asked::PlanRun);
    assert!(tab.read_holds());
    let taken = tab.tree_at_ask_revision;
    tab.out_settled(1);
    tab.read_holds();
    assert_eq!(
        tab.tree_at_ask_revision, taken,
        "the plan's run is still out"
    );
    assert!(tab.tree_at_ask.is_some());
}

/// A refused write leaves the list where a landed one does: at its settle,
/// not at git's answer — what it left (nothing) has still to be read —, nor
/// at the settle as the feed says it: at the call the tab posts itself on
/// hearing that, made by hand here as in `drain_boundaries` (no test has
/// the QObject it is posted through).
#[test]
fn a_refused_write_leaves_the_list_at_its_settle() {
    let mut tab = RepoTab::default();
    tab.put_out(5, None);
    tab.put_out(5, Some(Footprint::of([tracking("origin/x")])));
    tab.hear(vec![
        started(5, K::Push),
        answered(5, K::Push, "! [rejected] x (stale info)"),
    ]);
    assert_eq!(tab.out_ids(), [5], "answered, not yet read again");
    tab.hear(vec![TabMsg::WriteSettled { id: 5 }]);
    assert_eq!(
        tab.out_ids(),
        [5],
        "read again, the models still to drain it"
    );
    tab.settle_drained(5);
    assert!(tab.out_ids().is_empty());
}

/// The tab left for another worktree of the repository while `main` is out
/// in the one it leaves, in the product's order: the page forgets that
/// worktree and the hub's stand begins, then the old session is let go of
/// (`TabsModel::stand_at`). Answers the hub's id of the tab.
fn leaving_for_side(tab: &mut RepoTab) -> i32 {
    use platitude_core::remote::HeadPush;
    let tab_id = crate::hub::testkit::installed_tab();
    tab.tab_id = tab_id;
    tab.forget_the_worktree();
    crate::hub::tree_forgotten(tab_id, standing_on(""), HeadPush::default());
    tab.outs.borrow_mut().close_all_elsewhere(
        HeadThere::On("main"),
        std::path::Path::new("here"),
        std::path::Path::new("there"),
    );
    tab_id
}

/// …and the worktree it left for, `side` out in it, open and drawn.
fn side_drawn(tab: &mut RepoTab, tab_id: i32) {
    tab.hear(vec![TabMsg::Opened {
        title: "repo".into(),
        path: "/side".into(),
        refs_as_files: true,
    }]);
    crate::hub::tree_drawn(
        tab_id,
        standing_on("side"),
        platitude_core::remote::HeadPush::default(),
    );
    let told = crate::hub::testkit::tab_feed_drained(tab_id);
    tab.hear(told);
    assert!(!tab.standing, "open and drawn");
}

/// The tab standing in another worktree keeps the old session's writes out
/// — they run on to git's answer — as that worktree sees them, the hub
/// having read them so (`Hub::let_go_of_session`): the old worktree's stage
/// holds nothing here, the remote branch's delete holds its push. Every
/// door waits until the new session says where it stands.
#[test]
fn standing_elsewhere_keeps_the_old_writes_as_seen_from_here() {
    let mut tab = out(&[
        (1, Footprint::of([Scope::Tree])),
        (2, Footprint::of([tracking("origin/x")])),
    ]);
    let tab_id = leaving_for_side(&mut tab);
    assert_eq!(tab.out_ids(), [1, 2]);
    assert!(waits_at(&tab, "stash", "", ""), "standing down");
    side_drawn(&mut tab, tab_id);
    assert!(
        !waits_at(&tab, "tree", "", "side"),
        "the old worktree's stage"
    );
    assert!(
        waits_at(&tab, "push", "origin/x", "x"),
        "the delete runs on"
    );
}

/// The way back to the worktree a write was left running in, by the branch
/// it has out: a commit there puts it on no other branch, so the press goes
/// (`Door::OpenHolder`), where a switch there may; a press that writes
/// waits for both.
#[test]
fn the_way_back_to_the_branch_a_commit_runs_on_is_open() {
    let commit = Footprint::of([Scope::Tree, Scope::Head]);
    let switch = commit.clone().with(Scope::BranchOut);
    for (left_running, held) in [(commit, false), (switch, true)] {
        let mut tab = out(&[(1, left_running.clone())]);
        let tab_id = leaving_for_side(&mut tab);
        assert!(waits_at(&tab, "open-holder", "", ""), "standing down");
        side_drawn(&mut tab, tab_id);
        assert_eq!(
            waits_at(&tab, "open-holder", "", "side"),
            held,
            "{left_running:?}"
        );
        assert!(waits_at(&tab, "switch", "x", "side"), "{left_running:?}");
    }
}

/// Every door core has is asked by the page one road: by the word the tab
/// spells it in (`door_of`, held equal to the QML's by
/// `structure::door_words`), or by a member of its own the tab's QObject
/// declares — a slot, or the Commit button's property. A door added to
/// core stops here until it is given one, each word opens the door it
/// says, and a member named here that the QObject does not declare goes
/// red.
#[test]
fn every_door_is_asked_by_one_road() {
    use platitude_core::doors::Door;
    #[derive(Debug, PartialEq)]
    enum Road {
        Word(&'static str),
        /// The member, as `qobject.rs` spells its declaration.
        Own(&'static str),
    }
    fn road(door: &Door<'_>) -> Road {
        match door {
            Door::Push { .. } => Road::Word("push"),
            Door::Publish { .. } => Road::Own("fn publish_waits("),
            Door::Fetch => Road::Word("fetch"),
            Door::Stash => Road::Word("stash"),
            Door::StashEntry { .. } => Road::Word("stash-entry"),
            Door::Tree => Road::Word("tree"),
            Door::Commit { .. } => Road::Own("\"commitWaits\","),
            Door::Reword => Road::Word("reword"),
            Door::Plan => Road::Word("plan"),
            Door::OpenHolder => Road::Word("open-holder"),
            Door::Switch { .. } => Road::Word("switch"),
            Door::SwitchRemote { .. } => Road::Own("fn switch_remote_waits("),
            Door::BranchName => Road::Word("branch-name"),
            Door::DeleteBranch { .. } => Road::Word("delete-branch"),
            Door::Recover => Road::Word("recover"),
        }
    }
    let declared = include_str!("../qobject.rs");
    let lands = platitude_core::remote::TrackingRef::listed("origin/main");
    for door in [
        Door::Publish {
            branch: "x",
            lands: Some(&lands),
        },
        Door::Commit { amend: false },
        Door::SwitchRemote {
            lands: Some(&lands),
            local: "x",
        },
    ] {
        match road(&door) {
            Road::Own(member) => assert!(declared.contains(member), "{door:?}: {member}"),
            Road::Word(word) => panic!("{door:?} is asked by the word {word}"),
        }
    }
    let listed = platitude_core::session::RefsSnapshot::default();
    let entry = "0123456789abcdef0123456789abcdef01234567";
    for word in [
        "push",
        "fetch",
        "stash",
        "stash-entry",
        "tree",
        "reword",
        "plan",
        "open-holder",
        "switch",
        "branch-name",
        "delete-branch",
        "recover",
    ] {
        let name = if word == "stash-entry" { entry } else { "x" };
        let door = super::super::holds::door_of(word, name, None, &listed).expect(word);
        assert_eq!(road(&door), Road::Word(word));
    }
    // An entry's door is named by the entry's commit: a name that is none
    // opens no door.
    assert!(super::super::holds::door_of("stash-entry", "x", None, &listed).is_none());
}

/// A menu stood on the tab (`standMenu`) stands under every write out
/// (`menuUnder`) and says what moved under it (`menuMoved`): one out as it
/// stood settling is a wait let go, one asked since a follow. Standing
/// down, it stands under everything.
#[test]
fn a_menu_stood_on_the_tab_says_what_moved_under_it() {
    use crate::ops::Moved;
    let first = Footprint::of([tracking("origin/x")]);
    let second = Footprint::of([Scope::Tag("v1".into())]);
    let mut tab = out(&[(1, first.clone())]);
    let stand = tab.menu_stood(0);
    assert_ne!(stand, 0, "a number of its own");
    tab.put_out(2, Some(second.clone()));
    assert_eq!(tab.menu_read(stand), first.clone().union(&second).words());
    assert_eq!(tab.menu_shift(stand), Moved::default(), "read as it stands");
    tab.out_settled(2);
    assert_eq!(
        tab.menu_shift(stand),
        Moved {
            open: false,
            all: true
        },
        "the one asked since settled"
    );
    assert_eq!(tab.menu_read(stand), first.words());
    tab.out_settled(1);
    assert_eq!(
        tab.menu_shift(stand),
        Moved {
            open: true,
            all: true
        },
        "the one out as it stood settled"
    );
    tab.standing = true;
    assert_eq!(tab.menu_read(stand), Footprint::everything().words());
}
