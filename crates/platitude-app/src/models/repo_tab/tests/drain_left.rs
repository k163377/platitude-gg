//! What a write of a session the tab left still does to the page as git
//! answers it (`TabMsg::LeftAnswered`, `RepoTab::read_for_heard`), and as the
//! session standing has read for it: the rows of a delete, the words of a
//! commit.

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

/// The words in the commit boxes, as the page files them (`holdDraft`).
fn typed() -> crate::hub::Draft {
    crate::hub::Draft {
        subject: "fix: the parser".into(),
        body: "Why.".into(),
        amending: false,
    }
}

/// `tab` leaving the worktree it stands in, for another or the same one, with
/// `words` in the boxes: filed before anything goes (`RepoPage.leaveWorktree`).
fn leave_with(tab: &mut RepoTab, words: &crate::hub::Draft, worktree: &str) {
    tab.keep_draft(words.subject.clone(), words.body.clone(), words.amending);
    stand_elsewhere(tab, worktree);
}

/// A tab whose page sent [`typed`] as a commit git is still at.
fn committing() -> RepoTab {
    let mut tab = attached();
    let words = typed();
    tab.put_out(OURS, None);
    tab.answers.asked(
        Some(OURS),
        crate::ops::Asked::Commit {
            subject: words.subject,
            body: words.body,
            amending: words.amending,
        },
    );
    tab
}

/// …and as the tab stands elsewhere, its words filed as the worktree's draft.
fn committing_elsewhere() -> RepoTab {
    let mut tab = committing();
    leave_with(&mut tab, &typed(), "elsewhere");
    tab
}

/// Landed there, the words are the commit's: back in the worktree, the boxes
/// are empty.
#[test]
fn a_commit_landed_in_the_worktree_left_leaves_no_draft() {
    let mut tab = committing_elsewhere();
    tab.hear(vec![left_answer(K::Commit, "")]);
    stand_elsewhere(&mut tab, "repo");
    assert_eq!(tab.held_draft(), crate::hub::Draft::default());
}

/// Refused there, the words are still to be committed.
#[test]
fn a_commit_refused_in_the_worktree_left_keeps_its_draft() {
    let mut tab = committing_elsewhere();
    tab.hear(vec![left_answer(K::Commit, "hook: no")]);
    stand_elsewhere(&mut tab, "repo");
    assert_eq!(tab.held_draft(), typed());
}

/// Typed over between the press and the leaving, the words are the next
/// commit's: the landing of the one sent takes none of them.
#[test]
fn words_typed_after_the_press_outlive_the_commits_landing() {
    let next = crate::hub::Draft {
        subject: "fix: the lexer".into(),
        ..typed()
    };
    let mut tab = committing();
    leave_with(&mut tab, &next, "elsewhere");
    tab.hear(vec![left_answer(K::Commit, "")]);
    stand_elsewhere(&mut tab, "repo");
    assert_eq!(tab.held_draft(), next);
}

/// Landed with the tab standing in its worktree again, the words are in the
/// boxes: the page is handed them to empty by, in that notify alone.
#[test]
fn a_commit_landed_where_the_tab_stands_again_hands_its_words_to_the_page() {
    let mut tab = committing_elsewhere();
    stand_elsewhere(&mut tab, "repo");
    assert_eq!(tab.held_draft(), typed(), "put back: git is still at it");
    let seq = tab.write_seq;
    tab.hear(vec![left_answer(K::Commit, "")]);
    assert_eq!(tab.spent_draft, Some(typed()));
    assert_ne!(tab.write_seq, seq, "the page reads it on the rise");
    assert!(
        tab.answer_meanings().is_empty() && tab.refusals().is_empty(),
        "and acts on nothing else of it"
    );
    assert_eq!(tab.held_draft(), crate::hub::Draft::default());
    tab.hear(vec![]);
    assert_eq!(tab.spent_draft, None);
}

/// Left again before git answered: the words put back and not touched are the
/// commit's still, and go at its landing; typed over, they are the next
/// commit's.
#[test]
fn words_put_back_and_left_again_are_the_commits_until_typed_over() {
    let retyped = crate::hub::Draft {
        subject: "fix: the lexer".into(),
        ..typed()
    };
    for (words, kept) in [
        (typed(), crate::hub::Draft::default()),
        (retyped.clone(), retyped),
    ] {
        let mut tab = committing_elsewhere();
        stand_elsewhere(&mut tab, "repo");
        leave_with(&mut tab, &words, "elsewhere");
        tab.hear(vec![left_answer(K::Commit, "")]);
        assert_eq!(tab.spent_draft, None, "the boxes are another worktree's");
        stand_elsewhere(&mut tab, "repo");
        assert_eq!(tab.held_draft(), kept);
    }
}
