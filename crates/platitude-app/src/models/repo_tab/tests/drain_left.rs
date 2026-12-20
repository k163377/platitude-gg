//! What a write of a session the tab left still does to the page as git
//! answers it (`TabMsg::LeftAnswered`, `RepoTab::read_for_heard`), and as the
//! session standing has read for it: the rows of a delete.

use super::super::*;
use super::drain_inputs::OURS;
use crate::ops::Row;
use platitude_core::OperationKind as K;

/// A tab attached to the installed hub's, its session open.
fn attached() -> RepoTab {
    let tab_id = crate::hub::testkit::installed_tab();
    crate::hub::testkit::open_installed_tab(tab_id);
    RepoTab {
        tab_id,
        outs: crate::hub::outs_of(tab_id).expect("the installed tab"),
        ..RepoTab::default()
    }
}

/// `tab` stood in another worktree, in the product's order: the page forgets
/// the worktree it leaves before the hub lets its session go.
fn stand_elsewhere(tab: &mut RepoTab, worktree: &str) {
    tab.forget_the_worktree();
    Hub::with(|hub| hub.restand_tab(tab.tab_id, worktree.into()));
}

/// git's answer to the write under test, its session left: `error` empty
/// where it landed.
fn left_answer(kind: K, error: &str) -> TabMsg {
    TabMsg::LeftAnswered {
        id: OURS,
        kind,
        error: error.into(),
        own_words: String::new(),
        report: None,
    }
}

/// `origin/x` taken off the screen for a delete git is still at as the tab
/// stands elsewhere, where the remotes list has drawn it again.
fn deleting_elsewhere() -> RepoTab {
    let mut tab = attached();
    tab.put_out(OURS, None);
    crate::hub::stand_in(tab.tab_id, |gone| {
        gone.asked(&[(Row::Remote, "origin/x")], Some(OURS));
    });
    stand_elsewhere(&mut tab, "elsewhere");
    crate::hub::listing_applied(tab.tab_id, "remotes", 1);
    crate::hub::stand_in(tab.tab_id, crate::ops::StandIn::look_again);
    tab.read_stand_in();
    assert_eq!(tab.gone.remote, ["origin/x"]);
    tab
}

/// Refused where the tab no longer stands, the delete's row comes back with
/// the refusal the page tells.
#[test]
fn a_delete_refused_in_the_worktree_left_puts_its_row_back() {
    let mut tab = deleting_elsewhere();
    let seq = tab.gone_seq;
    tab.hear(vec![left_answer(K::Push, "unreachable")]);
    assert!(tab.gone.remote.is_empty());
    assert_ne!(tab.gone_seq, seq, "the lists draw again");
    assert_eq!(tab.refusals().len(), 1);
}

/// Landed there, the row stays gone until the read made for the delete has
/// been drawn, and the delete leaves the writes out with it.
#[test]
fn a_delete_landed_in_the_worktree_left_keeps_its_row_gone_until_it_is_read_for() {
    let mut tab = deleting_elsewhere();
    tab.hear(vec![left_answer(K::Push, "")]);
    assert_eq!(tab.gone.remote, ["origin/x"], "nothing has read it yet");
    let seq = tab.gone_seq;
    assert!(tab.read_for_drained(OURS), "told");
    assert!(tab.gone.remote.is_empty());
    assert_ne!(tab.gone_seq, seq);
    assert!(tab.outs.borrow().ids().is_empty());
}
