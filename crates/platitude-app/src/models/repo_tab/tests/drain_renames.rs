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
        remote: "origin".into(),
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
