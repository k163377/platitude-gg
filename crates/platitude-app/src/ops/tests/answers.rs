//! Which answer is one press's own, at each of its moments — the press,
//! the answer, a press the queue took nothing for — and what each kind's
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

/// The editor's commit, pressed with a summary alone.
fn commit() -> Asked {
    Asked::Commit {
        subject: "fix: the parser".into(),
        body: String::new(),
        amending: false,
    }
}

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

/// What a press asked, as its answer hands it back — `None` where the
/// answer was no press's here.
fn asked_by(answered: Option<Answered>) -> Option<Asked> {
    answered.map(|answered| answered.asked)
}

// ---- one press, one answer ------------------------------------------------

#[test]
fn the_answer_to_the_press_is_the_presss_own() {
    let mut out = pressed(worktree());
    let answered = out.answered(OURS, landed());
    assert_eq!(asked_by(answered), Some(worktree()));
}

// The fetch running behind the press answers in the middle of it.
#[test]
fn an_answer_to_somebody_elses_write_is_not_taken() {
    let mut out = pressed(worktree());
    assert_eq!(out.answered(SOMEBODY_ELSE, landed()), None);
    assert!(out.waits_on(OURS), "the press still waits");
    assert_eq!(asked_by(out.answered(OURS, landed())), Some(worktree()));
}

// A page built over a tab whose write was already out: the press was
// another page's.
#[test]
fn an_answer_nobody_here_pressed_for_is_not_taken() {
    let mut out = Answers::default();
    assert_eq!(out.answered(OURS, landed()), None);
}

// The session is closed (`None`), and zero is never an accepted id.
#[test]
fn a_press_the_queue_took_nothing_for_waits_for_nothing() {
    let mut out = Answers::default();
    out.asked(None, worktree());
    assert_eq!(out.answered(OURS, landed()), None);
    out.asked(Some(0), worktree());
    assert_eq!(out.answered(0, landed()), None);
    out.asked(None, push("other"));
    assert!(!out.waits_on(0));
}

// A number the queue hands out again reaches a press that is already over.
#[test]
fn one_press_is_answered_once() {
    let mut out = pressed(worktree());
    assert!(out.answered(OURS, landed()).is_some());
    assert_eq!(out.answered(OURS, landed()), None);
}

// What the screen holds is what the second press sent.
#[test]
fn the_press_that_came_last_is_the_one_waited_for() {
    let mut out = pressed(worktree());
    out.asked(Some(SOMEBODY_ELSE), worktree());
    assert_eq!(out.answered(OURS, landed()), None);
    assert!(out.answered(SOMEBODY_ELSE, landed()).is_some());
}

fn moved(standing: bool) -> Asked {
    Asked::WorktreeMove {
        from: "C:/work/old".into(),
        to: "C:/work/new".into(),
        standing,
        at: NameBox::Sidebar,
    }
}

/// Each press is handed its own answer, of its own kind.
#[test]
fn each_press_is_handed_its_own_kinds_answer() {
    let mut out = pressed(moved(true));
    out.asked(Some(SOMEBODY_ELSE), delete("feature"));
    assert_eq!(
        asked_by(out.answered(SOMEBODY_ELSE, refused())),
        Some(delete("feature"))
    );
    assert_eq!(asked_by(out.answered(OURS, landed())), Some(moved(true)));
}

/// The worktree being left takes every press and what it left with it —
/// but a branch's push, whose answer is the branch's mark wherever the
/// page stands.
#[test]
fn standing_elsewhere_lets_every_press_but_a_branchs_push_go() {
    let mut out = pressed(Asked::Stash);
    out.asked(Some(SOMEBODY_ELSE), delete("feature"));
    assert!(out.answered(OURS, landed()).is_some());
    out.asked(Some(9), push("topic"));
    out.asked(Some(10), Asked::PlanRun);
    assert!(out.answered(SOMEBODY_ELSE, refused()).is_some());
    out.stand_elsewhere();
    assert!(!out.landing(Kind::Stash));
    assert_eq!(out.delete_refused(), "");
    assert!(!out.waits_on(10), "a plan's run went");
    assert!(out.waits_on(9));
    assert_eq!(
        asked_by(out.answered(9, refused())),
        Some(push("topic")),
        "the push is answered here"
    );
}

// ---- pushes -----------------------------------------------------------------

/// Another branch pushed while the first was still out: each answer is its
/// own press's, named with its own branch, whichever comes first.
#[test]
fn two_pushes_out_at_once_are_each_answered_with_their_own_branch() {
    let mut out = pressed(push("topic"));
    out.asked(Some(SOMEBODY_ELSE), push("other"));
    assert_eq!(
        asked_by(out.answered(SOMEBODY_ELSE, landed())),
        Some(push("other"))
    );
    assert_eq!(
        asked_by(out.answered(OURS, landed())),
        Some(push("topic")),
        "the first press is still waited for"
    );
}

// ---- the tree presses' landings ---------------------------------------------

fn stashed() -> Answers {
    let mut out = pressed(Asked::Stash);
    assert!(out.answered(OURS, landed()).is_some());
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
    assert!(out.answered(OURS, landed()).is_some());
    assert!(
        out.taken(Kind::Stash, FENCE, EMPTIED).is_some(),
        "and the answer settles on the tree already read"
    );
}

#[test]
fn somebody_elses_answer_in_between_leaves_the_landing_standing() {
    let mut out = stashed();
    assert_eq!(out.answered(SOMEBODY_ELSE, landed()), None);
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
    assert_eq!(
        asked_by(out.answered(OURS, refused())),
        Some(Asked::Stash),
        "and the page still has to say it"
    );
    assert!(out.taken(Kind::Stash, FENCE, EMPTIED).is_none());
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
    assert!(out.answered(SOMEBODY_ELSE, later).is_some());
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
    assert_eq!(out.answered(OURS, landed()), None, "answered once");
    assert_eq!(out.taken(Kind::Stash, AFTERWARDS, EMPTIED), Some(FENCE));
}

// A commit pressed again while the first is out, turned away at its gate:
// the first one's answer is still its own, and empties the editor.
#[test]
fn a_press_the_queue_took_nothing_for_leaves_the_one_out_waiting() {
    for asked in [commit(), Asked::Stash] {
        let mut out = pressed(asked.clone());
        out.asked(None, asked.clone());
        assert_eq!(
            asked_by(out.answered(OURS, landed())),
            Some(asked.clone()),
            "{asked:?}"
        );
    }
}

/// The commit out is named by the words it went out with, until its answer.
#[test]
fn a_commit_is_known_by_its_words_until_its_answer() {
    let mut out = pressed(commit());
    assert_eq!(out.commit_of("fix: the parser", "", false), Some(OURS));
    for (subject, body, amending) in [
        ("fix: the lexer", "", false),
        ("fix: the parser", "Why.", false),
        ("fix: the parser", "", true),
    ] {
        assert_eq!(out.commit_of(subject, body, amending), None);
    }
    out.answered(OURS, landed());
    assert_eq!(out.commit_of("fix: the parser", "", false), None);
}

/// The commit's landing and the stash's are each their own press's.
#[test]
fn the_commit_and_the_stash_land_apart() {
    let mut out = stashed();
    out.asked(Some(SOMEBODY_ELSE), commit());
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
    assert_eq!(
        asked_by(out.answered(OURS, landed())),
        Some(delete("feature"))
    );
    assert_eq!(out.delete_landed(), "feature");
    assert_eq!(out.delete_refused(), "");
}

#[test]
fn a_delete_git_refused_names_the_branch_for_the_row_to_turn_on() {
    let mut out = pressed(delete("feature"));
    assert!(out.answered(OURS, refused()).is_some());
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
    assert!(
        out.answered(OURS, reported).is_some(),
        "and the page still has to say it"
    );
    assert_eq!(out.delete_refused(), "");
    assert_eq!(out.delete_landed(), "");
}

// The fetch behind the press answers in the same drain under its own id;
// matched by turn, the menu would go on a branch git never touched.
#[test]
fn somebody_elses_answer_leaves_the_menu_where_it_is() {
    let mut out = pressed(delete("feature"));
    assert_eq!(out.answered(SOMEBODY_ELSE, landed()), None);
    assert_eq!(out.delete_landed(), "");
    assert!(out.answered(OURS, landed()).is_some());
    assert_eq!(out.delete_landed(), "feature");
}

// The card reads the word as an edge, and may not have been drawn yet.
#[test]
fn the_delete_answer_stands_past_its_answer() {
    let mut out = pressed(delete("feature"));
    assert!(out.answered(OURS, refused()).is_some());
    out.asked(Some(SOMEBODY_ELSE), push("topic"));
    assert_eq!(
        out.delete_refused(),
        "feature",
        "the card has still to read it"
    );
}

// A re-made branch of the same name reads its own answer as a change. A
// delete the queue took nothing for asked nothing: the last word stands.
#[test]
fn the_next_delete_takes_the_last_answer_down_with_it() {
    let mut out = pressed(delete("feature"));
    assert!(out.answered(OURS, landed()).is_some());
    out.asked(Some(SOMEBODY_ELSE), delete("feature"));
    assert_eq!(out.delete_landed(), "");
    assert_eq!(out.delete_refused(), "");
    let mut out = pressed(delete("feature"));
    assert!(out.answered(OURS, landed()).is_some());
    out.asked(None, delete("other"));
    assert_eq!(out.delete_landed(), "feature");
    assert_eq!(out.answered(OURS, landed()), None, "answered once");
}

/// Two deletes out at once: each answer is its own press's, whichever comes
/// first.
#[test]
fn two_deletes_out_each_answer_their_own_press() {
    let mut out = pressed(delete("feature"));
    out.asked(Some(SOMEBODY_ELSE), delete("other"));
    assert_eq!(
        asked_by(out.answered(SOMEBODY_ELSE, landed())),
        Some(delete("other"))
    );
    assert_eq!(out.delete_landed(), "other");
    assert_eq!(
        asked_by(out.answered(OURS, refused())),
        Some(delete("feature"))
    );
    assert_eq!(out.delete_refused(), "feature");
    assert_eq!(out.delete_landed(), "");
    assert_eq!(out.answered(OURS, landed()), None, "answered once");
}

// ---- the name boxes ---------------------------------------------------------

fn renamed_from(at: NameBox, carry: Carry) -> Asked {
    Asked::Rename { at, carry }
}

fn branch_carry() -> Carry {
    Carry::Branch {
        remote: "origin/topic".into(),
        to: "trunk".into(),
    }
}

/// Whether the box a press came from is told its answer.
fn told(answered: Option<Answered>) -> Option<bool> {
    answered.map(|answered| answered.told)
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
    let graph = out.answered(SOMEBODY_ELSE, landed());
    assert_eq!(
        graph
            .as_ref()
            .and_then(|answered| answered.asked.name_box()),
        Some(NameBox::Graph),
        "the graph's box, not the menu's"
    );
    assert_eq!(told(graph), Some(true));
    let sidebar = out.answered(OURS, landed());
    assert_eq!(
        sidebar.as_ref().map(|answered| answered.asked.carry(true)),
        Some(&branch_carry())
    );
    assert_eq!(told(sidebar), Some(true));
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
    let first = out.answered(OURS, landed());
    assert_eq!(
        first.as_ref().map(|answered| answered.asked.carry(true)),
        Some(&branch_carry()),
        "carried"
    );
    assert_eq!(told(first), Some(false), "the box not told");
    assert_eq!(
        told(out.answered(SOMEBODY_ELSE, refused())),
        Some(true),
        "the box holds the second's name"
    );
}

/// The box's second press went nowhere: the box holds that name itself, so
/// the first one's answer is not the box's any more.
#[test]
fn a_box_whose_last_press_went_nowhere_is_told_no_earlier_answer() {
    let mut out = pressed(renamed_from(NameBox::Graph, Carry::Nothing));
    out.asked(None, renamed_from(NameBox::Graph, Carry::Nothing));
    assert_eq!(told(out.answered(OURS, landed())), Some(false));
}

#[test]
fn a_refused_rename_asks_nothing_over_there() {
    let asked = renamed_from(NameBox::Sidebar, branch_carry());
    assert_eq!(asked.carry(false), &Carry::Nothing);
    assert_eq!(asked.carry(true), &branch_carry());
    assert_eq!(moved(true).carry(true), &Carry::Nothing, "no rename's");
}

#[test]
fn a_worktree_renamed_from_under_the_tab_is_followed_either_way_and_from_elsewhere_not() {
    for (standing, landed, follow) in [
        (true, true, Some("C:/work/new")),
        (true, false, Some("C:/work/old")),
        (false, true, None),
    ] {
        assert_eq!(
            moved(standing).follow(landed),
            follow,
            "standing={standing}"
        );
    }
}

// ---- the waits --------------------------------------------------------------

/// A plan's run holds the doors until its own answer — the fetch answering
/// in between lets nothing go.
#[test]
fn a_plan_run_waits_for_its_own_answer() {
    let mut out = pressed(Asked::PlanRun);
    assert!(out.waits().plan_run);
    assert_eq!(out.answered(SOMEBODY_ELSE, landed()), None);
    assert!(out.waits().plan_run, "somebody else's answer");
    let ours = out.answered(OURS, refused());
    assert_eq!(asked_by(ours), Some(Asked::PlanRun));
    assert!(!out.waits().plan_run, "refused, the doors open");
}

#[test]
fn every_part_of_a_diffs_burst_is_waited_for() {
    let mut out = pressed(Asked::Diff);
    out.asked(Some(SOMEBODY_ELSE), Asked::Diff);
    out.answered(OURS, landed());
    assert!(out.waits().diff, "one part is still out");
    out.answered(SOMEBODY_ELSE, landed());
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
fn a_pop_gives_its_name_back_on_its_landing_alone() {
    let pop = Asked::Pop {
        label: "half-done parser".into(),
    };
    assert_eq!(pop.popped(true), Some("half-done parser"));
    assert_eq!(pop.popped(false), None, "refused, the entry keeps it");
    assert_eq!(Asked::Stash.popped(true), None, "no pop's");
}

// A second pop pressed while the first is out, turned away at the stash's
// door: the first one's answer is still its own, with its name.
#[test]
fn a_pop_turned_away_leaves_the_one_out_its_name() {
    let first = Asked::Pop {
        label: "half-done parser".into(),
    };
    let mut out = pressed(first.clone());
    out.asked(
        None,
        Asked::Pop {
            label: "another".into(),
        },
    );
    assert_eq!(asked_by(out.answered(OURS, landed())), Some(first));
}
