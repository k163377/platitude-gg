//! What a tab keeps of the session it let go of mid-write, as it stands in
//! another worktree of the repository (`Hub::restand_tab`): the rows of a
//! delete git is still at.
use std::path::PathBuf;

use super::super::testkit::{installed_tab, open_installed_tab};
use super::super::*;
use crate::ops::{Row, StandIn};
use platitude_core::footprint::Footprint;

/// A remote branch's delete, under the id its write went out as.
const DELETE: u64 = 7;

/// A tab whose press took `origin/x` off the screen, its write out.
fn deleting() -> i32 {
    let tab = installed_tab();
    open_installed_tab(tab);
    let outs = outs_of(tab).expect("the tab");
    outs.borrow_mut().out(DELETE, Some(Footprint::everything()));
    stand_in(tab, |gone| {
        gone.asked(&[(Row::Remote, "origin/x")], Some(DELETE));
    });
    tab
}

/// The remote rows tab `tab` draws as gone once the remotes list has drawn a
/// reading of the session standing.
fn gone_once_listed(tab: i32) -> Vec<String> {
    listing_applied(tab, "remotes", 1);
    stand_in(tab, StandIn::look_again).remote
}

/// git still at the delete as the tab stands elsewhere, the next session's
/// listing has the branch: its row stays gone.
#[test]
fn a_delete_git_is_still_at_keeps_its_row_gone_where_the_tab_stands_next() {
    let tab = deleting();
    Hub::with(|hub| hub.restand_tab(tab, PathBuf::from("elsewhere")));
    assert_eq!(gone_once_listed(tab), ["origin/x"]);
    // And where git has answered it: until the read made for it is drawn.
    outs_of(tab)
        .expect("the tab")
        .borrow()
        .finished()
        .note(DELETE);
    prune_closed(tab);
    assert_eq!(gone_once_listed(tab), ["origin/x"]);
    assert!(
        stand_in(tab, |gone| gone.read_for(DELETE))
            .remote
            .is_empty()
    );
}

/// Off the front, with no session to read for it, the delete answered there
/// leaves the writes out: whatever the next session lists says what it left.
#[test]
fn a_delete_answered_off_the_front_is_the_next_sessions_lists_to_say() {
    let tab = deleting();
    Hub::with(|hub| hub.release_tab(tab));
    let outs = outs_of(tab).expect("the tab stays");
    assert_eq!(gone_once_listed(tab), ["origin/x"], "git is still at it");
    outs.borrow().finished().note(DELETE);
    prune_closed(tab);
    assert!(outs.borrow().ids().is_empty());
    assert_eq!(
        stand_in(tab, StandIn::look_again).remote,
        ["origin/x"],
        "nothing listed since"
    );
    Hub::with(|hub| hub.ensure_open(tab));
    assert!(gone_once_listed(tab).is_empty());
}
