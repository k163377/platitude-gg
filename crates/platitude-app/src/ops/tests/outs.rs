//! The writes out of a tab whose session went (`Outs::close_all`): each
//! stays out until git answers it, as the sink notes the answer whatever
//! became of the page (`Finished`) — and, with a session standing, until
//! the read it makes for it lands —, and none is a new page's to settle;
//! for a page standing in another worktree, each as that worktree sees it
//! (`Outs::close_all_elsewhere`).

use std::path::Path;

use platitude_core::footprint::{Footprint, HeadThere, Reliance, Scope};

use super::super::*;

const PUSH: u64 = 11;
const STAGE: u64 = 12;
const ANSWERED: u64 = 13;

fn with_three() -> Outs {
    let mut outs = Outs::default();
    outs.out(PUSH, Some(Footprint::of([Scope::Published])));
    outs.out(STAGE, Some(Footprint::of([Scope::Tree])));
    outs.out(ANSWERED, Some(Footprint::of([Scope::Tree])));
    outs.finished().note(ANSWERED);
    outs
}

/// A write git answered before its session went goes with it — its reads
/// stop with the close — and the others stay out, the page's no more.
#[test]
fn a_session_going_leaves_what_git_has_not_answered_out() {
    let mut outs = with_three();
    outs.close_all();
    assert_eq!(outs.ids(), [PUSH, STAGE]);
    assert!(
        outs.open_ids().is_empty(),
        "none is the next page's to settle"
    );
    assert!(
        outs.all().meets(
            &platitude_core::doors::Door::Reword
                .relies(platitude_core::offers::TreeStanding::default().head())
        )
    );
}

/// With no session standing to read what they left, each leaves as git
/// answers it, and only then; a write of the session standing waits for its
/// own settle whatever was answered.
#[test]
fn a_closed_write_leaves_at_its_answer_where_nothing_reads_for_it() {
    let mut outs = with_three();
    outs.close_all();
    let finished = outs.finished();
    let revision = outs.revision();
    assert!(outs.prune_closed(false).is_empty());
    assert_eq!(outs.revision(), revision, "nothing moved");
    finished.note(PUSH);
    assert!(outs.prune_closed(false).is_empty());
    assert_eq!(outs.ids(), [STAGE]);

    outs.out(21, Some(Footprint::of([Scope::Stash])));
    finished.note(21);
    finished.note(STAGE);
    assert!(outs.prune_closed(false).is_empty());
    assert_eq!(outs.ids(), [21], "the standing session's settles itself");
    assert_eq!(outs.open_ids(), [21]);
}

/// Where a session stands, an answered write of one that went stays out
/// while that session reads for it — asked for once — and leaves at the
/// read's word (`RepoSession::read_for`), still none of the page's own.
#[test]
fn a_closed_write_waits_for_the_read_the_session_standing_makes_for_it() {
    let mut outs = with_three();
    outs.close_all();
    let finished = outs.finished();
    finished.note(PUSH);
    assert_eq!(outs.prune_closed(true), [PUSH]);
    assert!(outs.prune_closed(true).is_empty(), "asked for once");
    assert_eq!(outs.ids(), [PUSH, STAGE]);
    assert!(outs.open_ids().is_empty());
    assert!(outs.all().meets(&Reliance::nothing().on(Scope::Published)));
    outs.settled(PUSH);
    assert_eq!(outs.ids(), [STAGE]);
    assert!(!outs.all().meets(&Reliance::nothing().on(Scope::Published)));
}

/// git's answer to a write of a session that went is the page's only at
/// the read the session standing makes for it: until then the screen shows
/// what was there before it — the rows a stage queued behind a push moved
/// still drawn as they were — and the Commit button, the diff's marks, wait
/// on it as on one git has not answered.
#[test]
fn an_answer_of_a_session_that_went_is_the_pages_at_the_read_for_it() {
    let mut outs = Outs::default();
    outs.out(PUSH, Some(Footprint::of([Scope::Published])));
    outs.out(STAGE, Some(Footprint::of([Scope::Tree])));
    outs.close_all();
    let finished = outs.finished();
    let tree = Reliance::tree_and_head();
    finished.note(STAGE);
    assert!(
        outs.unanswered().meets(&tree),
        "closed and not read for yet"
    );
    assert_eq!(outs.prune_closed(true), [STAGE]);
    assert!(outs.unanswered().meets(&tree), "read for, the read to land");
    assert_eq!(outs.unanswered_ids(), [PUSH, STAGE]);
    outs.settled(STAGE);
    assert!(!outs.unanswered().meets(&tree), "on the screen now");

    outs.out(21, Some(Footprint::of([Scope::Tree])));
    finished.note(21);
    assert!(
        !outs.unanswered().meets(&tree),
        "the standing session's is the page's at git's answer"
    );
}

/// The session reading for a write of one that went goes too, before the
/// read's word: the read goes with it, as the reads behind an answer do —
/// the write leaves the list, and the next session's opening reads what it
/// left. Kept out, nothing would ever take it off.
#[test]
fn a_session_that_goes_while_it_reads_for_a_closed_write_takes_the_read_with_it() {
    let mut outs = with_three();
    outs.close_all();
    let finished = outs.finished();
    finished.note(PUSH);
    assert_eq!(outs.prune_closed(true), [PUSH]);
    outs.close_all();
    assert_eq!(outs.ids(), [STAGE], "the read went with its session");
    assert!(outs.prune_closed(true).is_empty());
    assert!(outs.prune_closed(false).is_empty());
    assert_eq!(outs.ids(), [STAGE]);
}

/// Standing in another worktree, a write left out holds what it changes
/// there by the branch HEAD stood on — until a write ahead may move HEAD:
/// from that one on, every branch's tip.
#[test]
fn standing_elsewhere_reads_each_write_as_seen_from_there() {
    let mut outs = Outs::default();
    let commit = || Some(Footprint::of([Scope::Tree, Scope::Head]));
    outs.out(1, commit());
    outs.out(2, commit());
    outs.close_all_elsewhere(HeadThere::On("main"), here(), there());
    let on_side = Reliance::nothing().branch("side", None);
    let on_main = Reliance::nothing().branch("main", None);
    assert!(outs.meets(1, &on_main));
    assert!(!outs.meets(1, &on_side), "nothing ahead moves HEAD");
    assert!(outs.meets(2, &on_side), "the commit ahead may have");
    assert!(!outs.meets(1, &Reliance::nothing().on(Scope::Tree)));
    assert!(outs.open_ids().is_empty(), "none is the page's to settle");
}

/// Back in the worktree a write was asked in, the page holds for it whole
/// again: its files and HEAD are this worktree's once more. Read as from
/// elsewhere in a third worktree, as it was in the second.
#[test]
fn back_where_a_write_was_asked_it_holds_whole_again() {
    let mut outs = Outs::default();
    outs.out(1, Some(Footprint::of([Scope::Tree, Scope::Head])));
    let tree = || Reliance::nothing().on(Scope::Tree);
    outs.close_all_elsewhere(HeadThere::On("main"), here(), there());
    assert!(!outs.meets(1, &tree()));
    outs.close_all_elsewhere(HeadThere::On("side"), there(), here());
    assert!(outs.meets(1, &tree()), "its own worktree's files again");
    assert!(outs.meets(1, &Reliance::nothing().on(Scope::Head)));
    outs.close_all_elsewhere(HeadThere::On("main"), here(), Path::new("third"));
    assert!(!outs.meets(1, &tree()));
    assert!(outs.meets(1, &Reliance::nothing().branch("main", None)));
    assert!(
        !outs.meets(1, &Reliance::nothing().branch("side", None)),
        "read from where it was asked, not from the second worktree"
    );
}

/// …in whatever spelling the tab comes back to it under: git and the
/// platform spell one folder apart in separator and case on Windows and
/// macOS (`session::same_path_key`).
#[test]
fn back_where_a_write_was_asked_under_another_spelling_it_holds_whole_again() {
    let mut outs = Outs::default();
    outs.out(1, Some(Footprint::of([Scope::Tree, Scope::Head])));
    let tree = || Reliance::nothing().on(Scope::Tree);
    outs.close_all_elsewhere(HeadThere::On("main"), Path::new("C:\\Work\\Repo"), there());
    assert!(!outs.meets(1, &tree()));
    outs.close_all_elsewhere(HeadThere::On("side"), there(), Path::new("c:/work/repo"));
    assert!(outs.meets(1, &tree()), "its own worktree's files again");
}

/// What a worktree reads as stopped may be a replay's own, run half-way there,
/// or on its way out under an unstage of everything, from the write's ask to
/// its settle: where the tab stands in that worktree, and back in it, though
/// not from another one. A pull and a commit have no operation of their own.
#[test]
fn an_operation_runs_in_the_worktree_its_write_was_asked_in() {
    let unstage = Footprint::of([Scope::Tree, Scope::Operation]);
    let pull = Footprint::of([Scope::Tree, Scope::Head, Scope::Stash]);
    let commit = Footprint::of([Scope::Tree, Scope::Head]);
    for (write, runs) in [
        (Footprint::everything(), true),
        (unstage, true),
        (pull, false),
        (commit, false),
    ] {
        let mut outs = Outs::default();
        assert!(!outs.operation_runs());
        outs.out(1, Some(write.clone()));
        assert_eq!(outs.operation_runs(), runs, "{write:?}");
        outs.close_all_elsewhere(HeadThere::On("main"), here(), there());
        assert!(!outs.operation_runs(), "{write:?} in the worktree left");
        outs.close_all_elsewhere(HeadThere::On("side"), there(), here());
        assert_eq!(outs.operation_runs(), runs, "{write:?} come back to");
        outs.finished().note(1);
        assert_eq!(outs.operation_runs(), runs, "{write:?} not read yet");
        outs.settled(1);
        assert!(!outs.operation_runs(), "{write:?} settled");
    }
}

/// The worktree a write is asked in, and another.
fn here() -> &'static Path {
    Path::new("here")
}
fn there() -> &'static Path {
    Path::new("there")
}

/// A write git has answered that may have moved HEAD, its reading not
/// drawn yet, leaves where HEAD stood unknown from the first write out —
/// itself among them.
#[test]
fn an_answered_move_leaves_head_unknown_elsewhere() {
    let mut outs = Outs::default();
    outs.out(1, Some(Footprint::of([Scope::Tree, Scope::Head])));
    outs.out(2, Some(Footprint::of([Scope::Tree, Scope::Head])));
    outs.finished().note(1);
    outs.close_all_elsewhere(HeadThere::On("main"), here(), there());
    assert_eq!(outs.ids(), [1, 2]);
    let on_side = Reliance::nothing().branch("side", None);
    assert!(outs.meets(1, &on_side));
    assert!(outs.meets(2, &on_side));
}

/// Standing elsewhere, a write git had answered stays out as one answered
/// since does — its reads went with the session, and the page that stays
/// shows the lists from before it: the session standing next reads for it,
/// and it leaves at that read's word. That session going in turn under the
/// page, the next makes the read again.
#[test]
fn standing_elsewhere_keeps_an_answered_write_for_the_read_made_for_it() {
    let mut outs = Outs::default();
    let tag = || Reliance::nothing().on(Scope::Tag("v1".into()));
    outs.out(1, Some(Footprint::of([Scope::Tag("v1".into())])));
    outs.finished().note(1);
    outs.close_all_elsewhere(HeadThere::On("main"), here(), there());
    assert_eq!(outs.ids(), [1], "answered, and not on the page");
    assert!(outs.open_ids().is_empty(), "nor the page's to settle");
    assert!(outs.all().meets(&tag()));
    assert_eq!(outs.unanswered_ids(), [1]);
    assert_eq!(outs.prune_closed(true), [1], "read for by the next session");
    assert!(outs.prune_closed(true).is_empty(), "asked for once");

    outs.close_all_elsewhere(HeadThere::On("side"), there(), here());
    assert_eq!(outs.ids(), [1], "the read went with its session");
    assert_eq!(outs.prune_closed(true), [1], "and is made again");
    outs.settled(1);
    assert!(!outs.all().meets(&tag()));
}

/// The record keeps the last answers only, and as many as a tab can have
/// out between two drains.
#[test]
fn the_answers_noted_are_the_last_ones() {
    let finished = Finished::default();
    for id in 0..1000 {
        finished.note(id);
    }
    assert!(finished.has(999));
    assert!(finished.has(800));
    assert!(!finished.has(0));
}

/// A session going moves the list even where nothing leaves it: its writes
/// are the page's to settle no more, which a reader of the list's revision
/// hears (`RepoTab.settling`).
#[test]
fn a_session_going_moves_the_list_whatever_stays() {
    let mut outs = Outs::default();
    outs.out(PUSH, Some(Footprint::of([Scope::Published])));
    let revision = outs.revision();
    assert!(outs.any_open());
    outs.close_all();
    assert_eq!(outs.ids(), [PUSH], "still out");
    assert!(!outs.any_open());
    assert_ne!(outs.revision(), revision, "and the list moved");
}
