//! What a name box's own answer leaves the properties QML reads saying: the
//! rename a box sent and the worktree's folder it moved — which box is
//! told, what a landing carries over there, where the tab stands next.

use super::super::*;
use super::drain_inputs::{OURS, SOMEBODY_ELSE, answered};
use platitude_core::OperationKind as K;

/// The rename a box sent, as the page reads it: which box, whether it is
/// told, whether it landed, and what it carries over there.
fn renames(tab: &RepoTab) -> Vec<(bool, bool, bool, crate::ops::Carry)> {
    tab.rename_answers()
        .iter()
        .map(|renamed| {
            (
                renamed.graph,
                renamed.told,
                renamed.answer.landed,
                renamed.carry.clone(),
            )
        })
        .collect()
}

fn carried_over_there() -> crate::ops::Carry {
    crate::ops::Carry::Branch {
        remote: "origin/topic".into(),
        to: "trunk".into(),
    }
}

/// Each box is told its own answer, whatever answered beside it, and a
/// landing carries what it was asked with over there.
#[test]
fn each_name_box_is_told_its_own_rename() {
    use crate::ops::{Asked, Carry, NameBox};
    let mut tab = RepoTab::default();
    tab.answers.asked(
        Some(OURS),
        Asked::Rename {
            at: NameBox::Sidebar,
            carry: carried_over_there(),
        },
    );
    tab.answers.asked(
        Some(SOMEBODY_ELSE),
        Asked::Rename {
            at: NameBox::Graph,
            carry: Carry::Nothing,
        },
    );
    tab.hear(vec![
        answered(
            SOMEBODY_ELSE,
            K::Branch,
            "fatal: a branch named 'x' already exists",
        ),
        answered(OURS, K::Branch, ""),
    ]);
    assert_eq!(
        renames(&tab),
        [
            (true, true, false, Carry::Nothing),
            (false, true, true, carried_over_there()),
        ]
    );
}

/// A refusal renamed nothing, so it asks nothing over there; and a box that
/// sent another rename since is not told the earlier one's answer.
#[test]
fn a_refused_rename_carries_nothing_and_a_box_hears_only_its_latest() {
    use crate::ops::{Asked, Carry, NameBox};
    let mut tab = RepoTab::default();
    let sidebar = || Asked::Rename {
        at: NameBox::Sidebar,
        carry: carried_over_there(),
    };
    tab.answers.asked(Some(OURS), sidebar());
    tab.hear(vec![answered(
        OURS,
        K::Branch,
        "fatal: not a valid branch name",
    )]);
    assert_eq!(renames(&tab), [(false, true, false, Carry::Nothing)]);
    assert_eq!(tab.refusals().len(), 1, "and told, as any refusal");

    tab.answers.asked(Some(OURS), sidebar());
    tab.answers.asked(Some(SOMEBODY_ELSE), sidebar());
    tab.hear(vec![answered(OURS, K::Branch, "")]);
    assert_eq!(
        renames(&tab),
        [(false, false, true, carried_over_there())],
        "the box holds the later press now"
    );
}

/// What the rename `press` sends carries as it lands, pressed with a write
/// naming `scope` out ahead of it (`None` for none); and its id, the tab it
/// was pressed in.
fn renamed_behind(
    scope: Option<platitude_core::footprint::Scope>,
    press: impl FnOnce(&mut RepoTab) -> bool,
) -> (RepoTab, u64, crate::ops::Carry) {
    use platitude_core::footprint::Footprint;
    let tab_id = crate::hub::testkit::installed_tab();
    crate::hub::testkit::open_installed_tab(tab_id);
    let mut tab = RepoTab {
        tab_id,
        state: "open".into(),
        outs: crate::hub::outs_of(tab_id).expect("the installed tab"),
        ..RepoTab::default()
    };
    if let Some(scope) = scope {
        // By an id no session gives.
        tab.outs
            .borrow_mut()
            .out(u64::MAX - 1, Some(Footprint::of([scope])));
    }
    assert!(press(&mut tab));
    let id = *tab.out_ids().last().expect("the rename is out");
    tab.hear(vec![answered(id, K::Branch, "")]);
    let carries = renames(&tab);
    let [(_, true, true, carry)] = &*carries else {
        panic!("one rename, landed and told: {carries:?}");
    };
    let carry = carry.clone();
    (tab, id, carry)
}

/// The press of `topic`'s rename to `t2`, measured against `remote` by the
/// listing, empty for nothing.
fn branch_press(remote: &str) -> impl FnOnce(&mut RepoTab) -> bool {
    |tab| {
        tab.branch_rename(
            "topic".into(),
            "t2".into(),
            crate::ops::NameBox::Sidebar,
            remote.into(),
        )
    }
}

/// The listing a branch is renamed under speaks for what it is measured
/// against only where no write ahead of the rename may change that: behind
/// the branch's first push, or the delete of the remote branch it reads,
/// the question waits for the listing the rename leaves — behind anything
/// else it is asked with what the press read.
#[test]
fn a_rename_behind_a_write_that_may_change_its_upstream_leaves_it_unread() {
    use crate::ops::{Carry, Renamed};
    use platitude_core::footprint::Scope;
    use platitude_core::remote::TrackingRef;
    let carry = |scope, remote| renamed_behind(scope, branch_press(remote)).2;
    let unread = || {
        Carry::Unread(Renamed {
            tag: false,
            from: "topic".into(),
            to: "t2".into(),
        })
    };
    let asked = || Carry::Branch {
        remote: "origin/topic".into(),
        to: "t2".into(),
    };
    let config = |name: &str| Some(Scope::BranchConfig(name.into()));
    let tracking = |name| Some(Scope::Tracking(TrackingRef::listed(name)));
    assert_eq!(carry(config("topic"), ""), unread(), "its first push");
    assert_eq!(carry(config("topic"), "origin/topic"), unread());
    assert_eq!(carry(tracking("origin/topic"), "origin/topic"), unread());
    assert_eq!(carry(None, ""), Carry::Nothing);
    assert_eq!(carry(None, "origin/topic"), asked());
    assert_eq!(carry(config("side"), ""), Carry::Nothing);
    assert_eq!(carry(tracking("origin/side"), "origin/topic"), asked());
    assert_eq!(carry(Some(Scope::Tree), "origin/topic"), asked());
}

/// The same for a tag: behind its own push, or a fetch, which may bring it
/// onto a remote, what it has over there is left to the listing the rename
/// leaves.
#[test]
fn a_tags_rename_behind_a_write_over_there_leaves_it_unread() {
    use crate::ops::{Carry, NameBox, Renamed, TagPair};
    use platitude_core::footprint::Scope;
    let pair = || TagPair {
        remote: "origin".into(),
        from: "v1".into(),
        to: "v2".into(),
        oid: "abc".into(),
    };
    let carry = |scope, tag: Option<TagPair>| {
        renamed_behind(scope, |tab| {
            tab.tag_rename("v1".into(), "v2".into(), NameBox::Sidebar, tag)
        })
        .2
    };
    let unread = || {
        Carry::Unread(Renamed {
            tag: true,
            from: "v1".into(),
            to: "v2".into(),
        })
    };
    let pushed = |tag| Some(Scope::far_tag("origin", tag));
    assert_eq!(carry(pushed("v1"), None), unread(), "its push");
    assert_eq!(carry(Some(Scope::all_far_tags()), Some(pair())), unread());
    assert_eq!(carry(None, None), Carry::Nothing);
    assert_eq!(carry(None, Some(pair())), Carry::Tag(pair()));
    assert_eq!(carry(pushed("v0"), None), Carry::Nothing);
    assert_eq!(carry(Some(Scope::Tree), Some(pair())), Carry::Tag(pair()));
}

/// A rename is out past its answer, until the reads behind it are in the
/// models: what the page reads an unread upstream by.
#[test]
fn a_rename_is_out_until_its_reads_are_in() {
    let (mut tab, id, _) = renamed_behind(None, branch_press(""));
    let asked = crate::encode::bridge_id(id);
    assert!(tab.write_out(asked), "answered, its listing to come");
    tab.settle_drained(id);
    assert!(!tab.write_out(asked));
}

/// A worktree's folder renamed where the tab stands in it: the tab follows
/// the new folder where it landed, and stays in the old one refused.
#[test]
fn a_worktree_renamed_from_under_the_tab_says_where_it_stands_next() {
    use crate::ops::{Asked, NameBox};
    let moved = |standing| Asked::WorktreeMove {
        from: "C:/work/old".into(),
        to: "C:/work/new".into(),
        standing,
        at: NameBox::Sidebar,
    };
    let follows = |error: &str, standing| {
        let mut tab = RepoTab::default();
        tab.answers.asked(Some(OURS), moved(standing));
        tab.hear(vec![answered(OURS, K::Worktree, error)]);
        tab.worktree_move_answers()
            .iter()
            .map(|answer| answer.follow.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(follows("", true), [Some("C:/work/new".to_string())]);
    assert_eq!(
        follows("fatal: 'C:/work/new' already exists", true),
        [Some("C:/work/old".to_string())]
    );
    assert_eq!(
        follows("", false),
        [None],
        "a worktree the tab does not stand in"
    );
}

/// A worktree's folder renamed and a name renamed, in one notify: each box
/// is told its own kind's answer — and one typed into again since is not
/// told the earlier, nor is a box that is not the graph's said to be it.
#[test]
fn a_worktrees_rename_and_a_names_each_take_their_own_answer() {
    use crate::ops::{Asked, Carry, NameBox};
    let mut tab = RepoTab::default();
    tab.answers.asked(
        Some(OURS),
        Asked::WorktreeMove {
            from: "C:/work/old".into(),
            to: "C:/work/new".into(),
            standing: false,
            at: NameBox::Sidebar,
        },
    );
    tab.answers.asked(
        Some(SOMEBODY_ELSE),
        Asked::Rename {
            at: NameBox::Sidebar,
            carry: Carry::Nothing,
        },
    );
    tab.hear(vec![
        answered(OURS, K::Worktree, ""),
        answered(SOMEBODY_ELSE, K::Branch, ""),
    ]);
    let moves = tab.worktree_move_answers();
    let [moved] = &*moves else {
        panic!("the folder's rename alone: {moves:?}");
    };
    assert_eq!(moved.answer.op, K::Worktree.label());
    assert!(!moved.graph, "the left menu's box");
    assert!(!moved.told, "that box holds the later press now");
    assert_eq!(renames(&tab), [(false, true, true, Carry::Nothing)]);
}
