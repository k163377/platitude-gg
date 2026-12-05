//! Which answer is one press's own, at each of its moments — the press,
//! the answer, the notify that carried neither — and what each kind's
//! answer leaves standing: a tree press's landing, whose doing an empty
//! worktree is, the status that can speak for it coming in either order;
//! a plain delete's last word, for the card to read.

use super::super::*;

/// This press's id and somebody else's — a pop pressed from the details
/// band, a remote branch's replace answering as a push, or the fetch running
/// behind the press.
const OURS: u64 = 7;
const SOMEBODY_ELSE: u64 = 8;

/// Reports of HEAD either side of the write's end: a status read before it
/// (whose counts are the tree as it was), the fence its answer named, and
/// one from after.
const IN_FLIGHT: u64 = 40;
const FENCE: u64 = 41;
const AFTERWARDS: u64 = 42;

/// What the counts look like to [`Answers::taken`].
const EMPTIED: bool = true;
const STILL_DIRTY: bool = false;

fn landed() -> Outcome {
    Outcome {
        failed: false,
        reported: false,
        head_seq: FENCE,
    }
}

fn refused() -> Outcome {
    Outcome {
        failed: true,
        ..landed()
    }
}

fn pressed(asked: Asked) -> Answers {
    let mut out = Answers::default();
    out.asked(Some(OURS), asked);
    out
}

fn worktree() -> Asked {
    Asked::WorktreeAdd {
        path: "C:/work/topic".into(),
    }
}

fn push(branch: &str) -> Asked {
    Asked::Push {
        branch: branch.into(),
    }
}

fn delete(name: &str) -> Asked {
    Asked::BranchDelete { name: name.into() }
}

fn answers(out: &Answers, kind: Kind) -> Vec<usize> {
    out.answers(kind).collect()
}

// ---- one press, one answer ------------------------------------------------

#[test]
fn the_answer_to_the_press_is_the_presss_own() {
    let mut out = pressed(worktree());
    assert!(out.answered(OURS, 0, landed()));
    assert_eq!(out.answer(Kind::WorktreeAdd), Some(0));
    assert_eq!(out.worktree_path(), "C:/work/topic");
}

// The fetch running behind the press answers in the middle of it.
#[test]
fn an_answer_to_somebody_elses_write_is_not_taken() {
    let mut out = pressed(worktree());
    assert!(!out.answered(SOMEBODY_ELSE, 0, landed()));
    assert_eq!(out.answer(Kind::WorktreeAdd), None);
    assert_eq!(out.worktree_path(), "");
}

#[test]
fn the_press_is_found_wherever_its_answer_stands() {
    let mut out = pressed(worktree());
    assert!(!out.answered(SOMEBODY_ELSE, 0, landed()));
    assert!(out.answered(OURS, 1, landed()));
    assert_eq!(out.answer(Kind::WorktreeAdd), Some(1));
}

// A page built over a tab whose write was already out: the press was
// another page's.
#[test]
fn an_answer_nobody_here_pressed_for_is_not_taken() {
    let mut out = Answers::default();
    assert!(!out.answered(OURS, 0, landed()));
    assert_eq!(out.answer(Kind::WorktreeAdd), None);
}

// The session is closed (`None`), and zero is never an accepted id.
#[test]
fn a_press_the_queue_took_nothing_for_waits_for_nothing() {
    let mut out = Answers::default();
    out.asked(None, worktree());
    assert!(!out.answered(OURS, 0, landed()));
    out.asked(Some(0), worktree());
    assert!(!out.answered(0, 0, landed()));
    out.asked(None, push("other"));
    assert!(answers(&out, Kind::Push).is_empty());
}

// Otherwise a second notify would act on the one answer again, over boxes
// somebody has since typed into.
#[test]
fn the_answer_goes_with_the_notify_that_carried_it() {
    let mut out = pressed(worktree());
    assert!(out.answered(OURS, 0, landed()));
    out.new_notify();
    assert_eq!(out.answer(Kind::WorktreeAdd), None);
    assert_eq!(out.worktree_path(), "");
}

// A number the queue hands out again reaches a press that is already over.
#[test]
fn one_press_is_answered_once() {
    let mut out = pressed(worktree());
    assert!(out.answered(OURS, 0, landed()));
    out.new_notify();
    assert!(!out.answered(OURS, 0, landed()));
    assert_eq!(out.answer(Kind::WorktreeAdd), None);
}

// What the screen holds is what the second press sent.
#[test]
fn the_press_that_came_last_is_the_one_waited_for() {
    let mut out = pressed(worktree());
    out.asked(Some(SOMEBODY_ELSE), worktree());
    assert!(!out.answered(OURS, 0, landed()));
    assert!(out.answered(SOMEBODY_ELSE, 1, landed()));
}

fn moved(standing: bool) -> Asked {
    Asked::WorktreeMove {
        from: "C:/work/old".into(),
        to: "C:/work/new".into(),
        standing,
        at: NameBox::Sidebar,
    }
}

/// Each kind is asked for its own answers alone, and the worktree's move
/// says where the tab stands next.
#[test]
fn each_kind_reads_its_own_answers() {
    let mut out = pressed(moved(true));
    out.asked(Some(SOMEBODY_ELSE), Asked::RefPush);
    assert!(out.answered(SOMEBODY_ELSE, 0, refused()));
    assert!(out.answered(OURS, 1, landed()));
    assert_eq!(answers(&out, Kind::RefPush), [0]);
    assert_eq!(out.answer(Kind::WorktreeMove), Some(1));
    let follows: Vec<_> = out.renamed().map(|renamed| renamed.follow).collect();
    assert_eq!(follows, [Some("C:/work/new")]);
    assert_eq!(out.answer(Kind::WorktreeAdd), None);
    assert_eq!(
        out.push_branch_at(0),
        None,
        "a ref row's push names no branch"
    );
}

/// The worktree being left takes every press and what it left with it —
/// but a branch's push, whose answer is the branch's mark wherever the
/// page stands.
#[test]
fn standing_elsewhere_lets_every_press_but_a_branchs_push_go() {
    let mut out = pressed(Asked::Stash);
    out.asked(Some(SOMEBODY_ELSE), delete("feature"));
    assert!(out.answered(OURS, 0, landed()));
    out.asked(Some(9), push("topic"));
    out.asked(Some(10), Asked::RefPush);
    assert!(out.answered(SOMEBODY_ELSE, 1, refused()));
    out.stand_elsewhere();
    assert!(!out.landing(Kind::Stash));
    assert_eq!(out.delete_refused(), "");
    assert_eq!(out.answer(Kind::Stash), None);
    assert!(!out.waits_on(10), "a ref row's push went");
    assert!(out.waits_on(9));
    assert!(out.answered(9, 2, refused()), "the push is answered here");
    assert_eq!(out.push_branch_at(2), Some("topic"));
}

// ---- pushes -----------------------------------------------------------------

#[test]
fn the_answer_to_a_push_is_the_presss_own_and_names_its_branch() {
    let mut out = pressed(push("topic"));
    assert!(out.answered(OURS, 0, landed()));
    assert_eq!(answers(&out, Kind::Push), [0]);
    assert_eq!(out.push_branch_at(0), Some("topic"));
}

#[test]
fn an_answer_to_somebody_elses_push_is_not_taken() {
    let mut out = pressed(push("topic"));
    assert!(!out.answered(SOMEBODY_ELSE, 0, landed()));
    assert!(answers(&out, Kind::Push).is_empty());
    assert_eq!(out.push_branch_at(0), None);
}

/// Another branch pushed while the first was still out: each answer is its
/// own press's, named with its own branch, whichever comes first.
#[test]
fn two_pushes_out_at_once_are_each_answered_with_their_own_branch() {
    let mut out = pressed(push("topic"));
    out.asked(Some(SOMEBODY_ELSE), push("other"));
    assert!(out.answered(SOMEBODY_ELSE, 0, landed()));
    assert!(
        out.answered(OURS, 1, landed()),
        "the first press is still waited for"
    );
    assert_eq!(answers(&out, Kind::Push), [0, 1]);
    assert_eq!(out.push_branch_at(0), Some("other"));
    assert_eq!(out.push_branch_at(1), Some("topic"));
}

#[test]
fn the_answers_place_is_put_down_with_the_notify() {
    let mut out = pressed(push("topic"));
    assert!(out.answered(OURS, 2, landed()));
    out.new_notify();
    assert!(answers(&out, Kind::Push).is_empty());
    assert_eq!(out.push_branch_at(2), None);
}

// ---- the tree presses' landings ---------------------------------------------

fn stashed() -> Answers {
    let mut out = pressed(Asked::Stash);
    assert!(out.answered(OURS, 0, landed()));
    out
}

#[test]
fn the_tree_that_empties_after_our_own_press_is_ours_with_the_writes_fence() {
    let mut out = stashed();
    assert_eq!(out.taken(Kind::Stash, FENCE, EMPTIED), Some(FENCE));
}

// Dropped when read, the emptying is gone: the next status has no change to
// report, and the press never lands.
#[test]
fn a_tree_read_empty_before_the_answer_is_still_ours() {
    let mut out = pressed(Asked::Stash);
    assert!(
        out.taken(Kind::Stash, FENCE, EMPTIED).is_none(),
        "nothing to settle on until git answers"
    );
    assert!(out.answered(OURS, 0, landed()));
    assert!(
        out.taken(Kind::Stash, FENCE, EMPTIED).is_some(),
        "and the answer settles on the tree already read"
    );
}

#[test]
fn somebody_elses_answer_in_between_leaves_the_landing_standing() {
    let mut out = stashed();
    assert!(!out.answered(SOMEBODY_ELSE, 1, landed()));
    assert!(
        out.landing(Kind::Stash),
        "the fetch answered for itself and nothing else"
    );
    assert!(out.taken(Kind::Stash, FENCE, EMPTIED).is_some());
}

#[test]
fn a_status_from_before_the_write_settles_nothing() {
    let mut out = stashed();
    assert!(out.taken(Kind::Stash, IN_FLIGHT, STILL_DIRTY).is_none());
    assert!(
        out.landing(Kind::Stash),
        "the status that can answer is still coming"
    );
    assert!(out.taken(Kind::Stash, FENCE, EMPTIED).is_some());
}

#[test]
fn a_press_git_refused_took_no_tree_away() {
    let mut out = pressed(Asked::Stash);
    assert!(out.answered(OURS, 0, refused()));
    assert!(out.taken(Kind::Stash, FENCE, EMPTIED).is_none());
    assert_eq!(
        out.answer(Kind::Stash),
        Some(0),
        "and the page still has to say it"
    );
}

// A stash of some paths (`stash push -- paths`) can leave the tree dirty.
#[test]
fn a_tree_the_press_did_not_empty_settles_it_all_the_same() {
    let mut out = stashed();
    assert!(out.taken(Kind::Stash, FENCE, STILL_DIRTY).is_none());
    assert!(!out.landing(Kind::Stash));
    assert!(out.taken(Kind::Stash, AFTERWARDS, EMPTIED).is_none());
}

// The next tree to empty — somebody committing in a terminal — is theirs.
#[test]
fn one_press_empties_one_tree() {
    let mut out = stashed();
    assert!(out.taken(Kind::Stash, FENCE, EMPTIED).is_some());
    assert!(out.taken(Kind::Stash, AFTERWARDS, EMPTIED).is_none());
}

#[test]
fn the_press_that_came_last_is_the_one_the_tree_answers_for() {
    let mut out = stashed();
    out.asked(Some(SOMEBODY_ELSE), Asked::Stash);
    assert!(
        !out.landing(Kind::Stash),
        "the standing landing went with the new press"
    );
    let later = Outcome {
        head_seq: AFTERWARDS,
        ..landed()
    };
    assert!(out.answered(SOMEBODY_ELSE, 1, later));
    assert!(
        out.taken(Kind::Stash, FENCE, EMPTIED).is_none(),
        "that press named a later report"
    );
    assert!(out.taken(Kind::Stash, AFTERWARDS, EMPTIED).is_some());
}

// The earlier press's landing still speaks for the tree it left.
#[test]
fn a_press_the_queue_took_nothing_for_leaves_the_last_landing() {
    let mut out = stashed();
    out.asked(None, Asked::Stash);
    assert!(!out.answered(OURS, 0, landed()), "answered once");
    assert_eq!(out.taken(Kind::Stash, AFTERWARDS, EMPTIED), Some(FENCE));
}

// A commit pressed again while the first is out, turned away at its gate:
// the first one's answer is still its own, and empties the editor.
#[test]
fn a_press_the_queue_took_nothing_for_leaves_the_one_out_waiting() {
    for asked in [Asked::Commit, Asked::Stash] {
        let mut out = pressed(asked.clone());
        out.asked(None, asked.clone());
        assert!(out.answered(OURS, 0, landed()), "{asked:?}");
        assert_eq!(out.answer(asked.kind()), Some(0), "{asked:?}");
    }
}

#[test]
fn the_answers_place_goes_with_its_notify_and_the_wait_does_not() {
    let mut out = stashed();
    assert_eq!(out.answer(Kind::Stash), Some(0));
    out.new_notify();
    assert_eq!(out.answer(Kind::Stash), None);
    assert!(
        out.landing(Kind::Stash),
        "the tree it took away is still to be read"
    );
    assert!(out.taken(Kind::Stash, FENCE, EMPTIED).is_some());
}

/// The commit's landing and the stash's are each their own press's.
#[test]
fn the_commit_and_the_stash_land_apart() {
    let mut out = stashed();
    out.asked(Some(SOMEBODY_ELSE), Asked::Commit);
    assert!(
        out.landing(Kind::Stash),
        "a commit asked takes the stash's landing nowhere"
    );
    assert!(out.taken(Kind::Commit, FENCE, EMPTIED).is_none());
    assert!(out.taken(Kind::Stash, FENCE, EMPTIED).is_some());
}

// ---- the plain delete's last word -------------------------------------------

#[test]
fn a_delete_git_took_names_the_branch_for_the_menu_to_go_on() {
    let mut out = pressed(delete("feature"));
    assert!(out.answered(OURS, 0, landed()));
    assert_eq!(out.delete_landed(), "feature");
    assert_eq!(out.delete_refused(), "");
    assert_eq!(answers(&out, Kind::BranchDelete), [0]);
}

#[test]
fn a_delete_git_refused_names_the_branch_for_the_row_to_turn_on() {
    let mut out = pressed(delete("feature"));
    assert!(out.answered(OURS, 0, refused()));
    assert_eq!(out.delete_refused(), "feature");
    assert_eq!(out.delete_landed(), "");
}

#[test]
fn a_refusal_with_something_to_report_turns_no_row() {
    let mut out = pressed(delete("feature"));
    let reported = Outcome {
        reported: true,
        ..refused()
    };
    assert!(out.answered(OURS, 0, reported));
    assert_eq!(out.delete_refused(), "");
    assert_eq!(out.delete_landed(), "");
    assert_eq!(
        answers(&out, Kind::BranchDelete),
        [0],
        "and the page still has to say it"
    );
}

// The fetch behind the press answers in the same drain under its own id;
// matched by turn, the menu would go on a branch git never touched.
#[test]
fn somebody_elses_answer_leaves_the_menu_where_it_is() {
    let mut out = pressed(delete("feature"));
    assert!(!out.answered(SOMEBODY_ELSE, 0, landed()));
    assert_eq!(out.delete_landed(), "");
    assert!(answers(&out, Kind::BranchDelete).is_empty());
    assert!(out.answered(OURS, 1, landed()));
    assert_eq!(out.delete_landed(), "feature");
    assert_eq!(answers(&out, Kind::BranchDelete), [1]);
}

#[test]
fn the_delete_answer_stands_but_its_place_in_the_notify_does_not() {
    let mut out = pressed(delete("feature"));
    assert!(out.answered(OURS, 0, refused()));
    out.new_notify();
    assert_eq!(
        out.delete_refused(),
        "feature",
        "the card has still to read it"
    );
    assert!(
        answers(&out, Kind::BranchDelete).is_empty(),
        "but this notify carried none of it"
    );
}

// A re-made branch of the same name reads its own answer as a change. A
// delete the queue took nothing for asked nothing: the last word stands.
#[test]
fn the_next_delete_takes_the_last_answer_down_with_it() {
    let mut out = pressed(delete("feature"));
    assert!(out.answered(OURS, 0, landed()));
    out.asked(Some(SOMEBODY_ELSE), delete("feature"));
    assert_eq!(out.delete_landed(), "");
    assert_eq!(out.delete_refused(), "");
    let mut out = pressed(delete("feature"));
    assert!(out.answered(OURS, 0, landed()));
    out.asked(None, delete("other"));
    assert_eq!(out.delete_landed(), "feature");
    assert!(!out.answered(OURS, 0, landed()), "answered once");
}

/// Two deletes out at once: each answer is its own press's, whichever comes
/// first, and both places are told in the notify that carried them.
#[test]
fn two_deletes_out_each_answer_their_own_press() {
    let mut out = pressed(delete("feature"));
    out.asked(Some(SOMEBODY_ELSE), delete("other"));
    assert!(out.answered(SOMEBODY_ELSE, 0, landed()));
    assert_eq!(out.delete_landed(), "other");
    assert!(out.answered(OURS, 1, refused()));
    assert_eq!(out.delete_refused(), "feature");
    assert_eq!(out.delete_landed(), "");
    assert_eq!(answers(&out, Kind::BranchDelete), [0, 1]);
    assert!(!out.answered(OURS, 2, landed()), "answered once");
}

// ---- the name boxes ---------------------------------------------------------

fn renamed_from(at: NameBox, carry: Carry) -> Asked {
    Asked::Rename { at, carry }
}

fn branch_carry() -> Carry {
    Carry::Branch {
        remote: "origin".into(),
        to: "trunk".into(),
    }
}

/// The left menu's box and the graph's chip, each with a rename out: each
/// answer is told to the box that sent it, whichever comes first.
#[test]
fn each_name_box_is_told_its_own_answer() {
    let mut out = pressed(renamed_from(NameBox::Sidebar, branch_carry()));
    out.asked(
        Some(SOMEBODY_ELSE),
        renamed_from(NameBox::Graph, Carry::Nothing),
    );
    assert!(
        !out.answered(SOMEBODY_ELSE, 0, landed()),
        "the group says what a rename did"
    );
    let told: Vec<_> = out
        .renamed()
        .map(|renamed| (renamed.from, renamed.told))
        .collect();
    assert_eq!(
        told,
        [(NameBox::Graph, true)],
        "the graph's box, not the menu's"
    );
    out.new_notify();
    assert!(!out.answered(OURS, 0, landed()));
    let told: Vec<_> = out
        .renamed()
        .map(|renamed| (renamed.from, renamed.told, renamed.carry.clone()))
        .collect();
    assert_eq!(told, [(NameBox::Sidebar, true, branch_carry())]);
}

/// One box typed into twice — a rename queued behind a push, then another
/// row's: the box waits on the second. The first still answers and still
/// asks what it carries over there; the box is told only the second's.
#[test]
fn a_box_typed_into_again_waits_on_the_last_press() {
    let mut out = pressed(renamed_from(NameBox::Sidebar, branch_carry()));
    out.asked(
        Some(SOMEBODY_ELSE),
        renamed_from(NameBox::Sidebar, Carry::Nothing),
    );
    assert!(!out.answered(OURS, 0, landed()));
    let first: Vec<_> = out
        .renamed()
        .map(|renamed| (renamed.told, renamed.carry.clone()))
        .collect();
    assert_eq!(
        first,
        [(false, branch_carry())],
        "carried, the box not told"
    );
    out.new_notify();
    assert!(!out.answered(SOMEBODY_ELSE, 0, refused()));
    let second: Vec<_> = out.renamed().map(|renamed| renamed.told).collect();
    assert_eq!(second, [true], "the box holds the second's name");
}

/// The box's second press went nowhere: the box holds that name itself, so
/// the first one's answer is not the box's any more.
#[test]
fn a_box_whose_last_press_went_nowhere_is_told_no_earlier_answer() {
    let mut out = pressed(renamed_from(NameBox::Graph, Carry::Nothing));
    out.asked(None, renamed_from(NameBox::Graph, Carry::Nothing));
    assert!(!out.answered(OURS, 0, landed()));
    let told: Vec<_> = out.renamed().map(|renamed| renamed.told).collect();
    assert_eq!(told, [false]);
}

#[test]
fn a_refused_rename_asks_nothing_over_there() {
    let mut out = pressed(renamed_from(NameBox::Sidebar, branch_carry()));
    out.answered(OURS, 0, refused());
    let renamed: Vec<_> = out.renamed().collect();
    assert_eq!(renamed.len(), 1);
    assert!(renamed[0].failed && !renamed[0].worktree);
    assert_eq!(renamed[0].carry, &Carry::Nothing);
}

#[test]
fn a_worktree_renamed_from_under_the_tab_is_followed_either_way_and_from_elsewhere_not() {
    for (standing, outcome, follow) in [
        (true, landed(), Some("C:/work/new")),
        (true, refused(), Some("C:/work/old")),
        (false, landed(), None),
    ] {
        let mut out = pressed(moved(standing));
        assert!(out.answered(OURS, 0, outcome), "the page says it itself");
        let renamed: Vec<_> = out.renamed().collect();
        assert_eq!(renamed.len(), 1);
        assert!(renamed[0].worktree);
        assert_eq!(renamed[0].follow, follow, "standing={standing}");
    }
}

// ---- the waits --------------------------------------------------------------

/// A plan's run holds the doors until its own answer — the fetch answering
/// in between lets nothing go — and the answer goes to the group.
#[test]
fn a_plan_run_waits_for_its_own_answer() {
    let mut out = pressed(Asked::PlanRun);
    assert!(out.waits().plan_run);
    assert!(!out.answered(SOMEBODY_ELSE, 0, landed()));
    assert!(out.waits().plan_run, "somebody else's answer");
    assert!(
        !out.answered(OURS, 1, refused()),
        "the group says the refusal, as for any replay"
    );
    assert!(!out.waits().plan_run, "refused, the doors open");
    assert_eq!(out.answer(Kind::PlanRun), Some(1));
}

#[test]
fn every_part_of_a_diffs_burst_is_waited_for() {
    let mut out = pressed(Asked::Diff);
    out.asked(Some(SOMEBODY_ELSE), Asked::Diff);
    out.answered(OURS, 0, landed());
    assert!(out.waits().diff, "one part is still out");
    out.answered(SOMEBODY_ELSE, 1, landed());
    assert_eq!(out.waits(), Waits::default());
}

#[test]
fn each_wait_is_its_own_kinds() {
    let mut out = pressed(Asked::Recover);
    out.asked(Some(SOMEBODY_ELSE), moved(false));
    assert_eq!(
        out.waits(),
        Waits {
            recover: true,
            worktree_move: true,
            ..Waits::default()
        }
    );
    out.stand_elsewhere();
    assert_eq!(
        out.waits(),
        Waits::default(),
        "the worktree left takes them"
    );
}

#[test]
fn a_pop_gives_its_name_back_on_its_own_landing() {
    let label = || Asked::Pop {
        label: "half-done parser".into(),
    };
    let mut out = pressed(label());
    out.asked(Some(SOMEBODY_ELSE), Asked::Stash);
    out.answered(SOMEBODY_ELSE, 0, landed());
    assert_eq!(out.popped(), "", "the stash beside it is not the pop");
    out.answered(OURS, 1, landed());
    assert_eq!(out.popped(), "half-done parser");
    out.new_notify();
    assert_eq!(out.popped(), "", "told once");
    let mut out = pressed(label());
    out.answered(OURS, 0, refused());
    assert_eq!(out.popped(), "", "refused, the entry keeps it");
}

// A second pop pressed while the first is out, turned away at the stash's
// door: the first one's landing still gives its name back.
#[test]
fn a_pop_turned_away_leaves_the_one_out_its_name() {
    let mut out = pressed(Asked::Pop {
        label: "half-done parser".into(),
    });
    out.asked(
        None,
        Asked::Pop {
            label: "another".into(),
        },
    );
    out.answered(OURS, 0, landed());
    assert_eq!(out.popped(), "half-done parser");
}
