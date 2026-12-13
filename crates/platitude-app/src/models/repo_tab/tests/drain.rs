//! What a write's answer out of the feed leaves the properties QML reads
//! saying (`drain::settle_write`): every answer acted on for its kind, the
//! refusals told in the order they came, and the answer handed back to the
//! press that sent it (a name box's: `drain_renames`).

use super::super::*;
use super::drain_inputs::{OURS, SOMEBODY_ELSE, answered, no_answer, reported, settle, started};
use platitude_core::OperationKind as K;

// ---- each answer, with what its kind means --------------------------

fn settled(kind: K, error: &str) -> RepoTab {
    let mut tab = RepoTab::default();
    settle(&mut tab, kind, error, None);
    tab
}

/// This notify's answers of this worktree's writes, as the page acts on
/// them for their kind (`answerMeanings()`), oldest first: which write each
/// answers and whether it landed.
fn meanings(tab: &RepoTab) -> Vec<(String, bool)> {
    tab.answer_meanings()
        .iter()
        .map(|meaning| (meaning.answer.op.clone(), meaning.answer.landed))
        .collect()
}

/// One of those, as `meanings` lists it.
fn answered_as(kind: K, landed: bool) -> (String, bool) {
    (kind.label().to_string(), landed)
}

/// The last of them, whole.
fn last_meaning(tab: &RepoTab) -> AnswerMeaning {
    tab.answer_meanings()
        .last()
        .cloned()
        .expect("an answer of this worktree's")
}

/// Whether the answer this tab took last left a commit at the tip, as the
/// page reads it (`atTip`).
fn at_tip(tab: &RepoTab) -> bool {
    last_meaning(tab).answer.at_tip
}

#[test]
fn a_landed_stage_leaves_the_shown_diff_stale() {
    for kind in [K::Stage, K::Unstage, K::Discard] {
        let answer = last_meaning(&settled(kind, ""));
        assert!(answer.answer.landed);
        assert!(answer.stale_diff, "{kind:?}");
    }
}

#[test]
fn a_refused_stage_is_the_drifted_rows_own_answer() {
    for kind in [K::Stage, K::Unstage, K::Discard] {
        let answer = last_meaning(&settled(kind, "error: patch does not apply"));
        assert!(!answer.answer.landed);
        assert!(
            answer.stale_diff,
            "{kind:?}: the refusal's answer is the fresh file"
        );
    }
}

// No editor waits: the page that sent it is gone, or the queue took nothing.
#[test]
fn a_commit_nobody_waits_for_still_means_what_a_commit_means() {
    let tab = settled(K::Commit, "nothing to commit, working tree clean");
    assert!(!last_meaning(&tab).answer.landed);
    assert!(
        !last_meaning(&tab).stale_diff,
        "a refusal asks for no re-read"
    );
    assert_eq!(*tab.commit_answer(), None);

    let tab = settled(K::Commit, "");
    assert!(last_meaning(&tab).stale_diff);
    assert!(!at_tip(&tab), "the landing is the editor's, not a tip jump");
}

#[test]
fn a_merge_that_landed_answers_at_the_tip() {
    assert!(at_tip(&settled(K::Merge, "")));
    assert!(at_tip(&settled(K::CherryPick, "")));
    // A pull lands the same way: the reader is put on what it brought in.
    assert!(at_tip(&settled(K::Pull, "")));
    assert!(!at_tip(&settled(K::Merge, "fatal: refusing to merge")));
}

#[test]
fn a_merge_that_stopped_does_not_claim_the_tip() {
    // The stop arrives before the answer that ends the write
    // (`TabMsg::WriteStopped`), so the flag is already standing.
    let mut tab = RepoTab {
        last_write_stopped: true,
        ..RepoTab::default()
    };
    settle(&mut tab, K::Merge, "", None);
    assert!(!at_tip(&tab), "nothing landed at the tip to go to");
}

// HEAD had left the branch pressed on by the pull's turn, and the branch was
// brought up to date by its name: said between the pull's start and its
// answer (`TabMsg::WriteAside`), as a stop is, and for that pull alone.
#[test]
fn a_pull_that_landed_aside_does_not_claim_the_tip() {
    let mut tab = RepoTab::default();
    tab.hear(vec![
        started(OURS, K::Pull),
        TabMsg::WriteAside,
        answered(OURS, K::Pull, ""),
    ]);
    assert!(!at_tip(&tab), "what moved is not the branch the tree is on");

    tab.hear(vec![started(OURS, K::Pull), answered(OURS, K::Pull, "")]);
    assert!(at_tip(&tab), "the next pull lands in the worktree");
}

// ---- the toolbar's push ----------------------------------------------

fn push_pressed() -> RepoTab {
    let mut tab = RepoTab::default();
    tab.answers.asked(
        Some(OURS),
        crate::ops::Asked::Push {
            branch: "topic".into(),
        },
    );
    tab
}

/// The branches' pushes this notify answered as the page reads them: each
/// one's branch, and whether it landed.
fn pushes(tab: &RepoTab) -> Vec<(String, bool)> {
    tab.push_answers()
        .iter()
        .map(|push| (push.branch.clone(), push.answer.landed))
        .collect()
}

// A refused push and the fetch that landed behind it, in one drain: the
// press takes the push's, and each is acted on for its kind.
#[test]
fn a_push_answer_is_handed_to_the_press_that_sent_it_with_its_branch_and_words() {
    let mut tab = push_pressed();
    tab.hear(vec![
        answered(OURS, K::Push, "! [rejected] topic -> topic (fetch first)"),
        answered(SOMEBODY_ELSE, K::Fetch, ""),
    ]);
    assert_eq!(
        pushes(&tab),
        [("topic".to_string(), false)],
        "the press's own answer, by id"
    );
    assert_eq!(
        tab.push_answers()[0].answer.error,
        "! [rejected] topic -> topic (fetch first)",
        "the words are the answer's own"
    );
    assert_eq!(
        meanings(&tab),
        [answered_as(K::Push, false), answered_as(K::Fetch, true)],
        "each acted on for its kind, as they came"
    );
}

// The report rides on the answer, where the page reads it into the bar
// (`RepoPage.tellRefusals`) — once, though the press is handed it too.
#[test]
fn a_push_refused_with_a_report_hands_the_report_to_the_press() {
    let mut tab = push_pressed();
    tab.hear(vec![reported(
        OURS,
        K::Push,
        "! [rejected] topic -> topic (fetch first)",
        Some(platitude_core::WriteReport::on_remote(
            ReportKind::Outdated,
            "origin",
            "topic",
        )),
    )]);
    let pushes = tab.push_answers();
    assert_eq!(pushes.len(), 1);
    let answer = &pushes[0].answer;
    assert!(!answer.landed);
    assert_eq!(answer.report.as_ref().expect("a report").kind, "outdated");
    assert_eq!(answer.report.as_ref().expect("a report").remote, "origin");
    assert_eq!(answer.report.as_ref().expect("a report").name, "topic");
    assert_eq!(answer.report.as_ref().expect("a report").fact, "");
    assert_eq!(tab.refusals().len(), 1, "the report is told once");
}

// Another branch pushed before the first came back: both are out at
// once, and each answer is handed over with its own branch.
#[test]
fn two_pushes_out_at_once_are_each_answered_with_their_own_branch() {
    let mut tab = push_pressed();
    tab.answers.asked(
        Some(SOMEBODY_ELSE),
        crate::ops::Asked::Push {
            branch: "other".into(),
        },
    );
    tab.hear(vec![
        answered(OURS, K::Push, ""),
        answered(SOMEBODY_ELSE, K::Push, "! [rejected]"),
    ]);
    assert_eq!(
        pushes(&tab),
        [("topic".to_string(), true), ("other".to_string(), false)],
        "both presses' own answers"
    );
    assert_eq!(tab.refusals().len(), 1, "the refused one is told once");
}

// Sent by a page that has since gone: no press here is handed it, and it
// is acted on for its kind all the same.
#[test]
fn a_push_nobody_here_pressed_for_is_still_its_kinds() {
    let mut tab = RepoTab::default();
    tab.hear(vec![answered(SOMEBODY_ELSE, K::Push, "! [rejected]")]);
    assert!(tab.push_answers().is_empty());
    assert_eq!(meanings(&tab), [answered_as(K::Push, false)]);
    assert_eq!(last_meaning(&tab).answer.error, "! [rejected]");
}

// The next drain hands nothing over, so the page cannot act on the same
// refusal twice.
#[test]
fn the_push_answer_is_this_notifys_own() {
    let mut tab = push_pressed();
    tab.hear(vec![answered(OURS, K::Push, "! [rejected]")]);
    assert_eq!(tab.push_answers().len(), 1);
    tab.hear(vec![no_answer()]);
    assert!(tab.push_answers().is_empty());
}

// ---- what an answer's kind says: a fetch, a move of HEAD, a reword ----

/// A refused fetch is told among the refusals under its own word — the one
/// the page tells it apart from other news by (`RepoPage.tellFailure`): its
/// panel is already up and stays the fetch's to take down
/// (`CommandsOwner`), where a refused push is other news.
#[test]
fn a_refused_fetch_is_told_under_its_own_word() {
    // Panel already raised, so no `fetch_first_failed` is emitted — a
    // signal needs the proxy no unit test has.
    let mut tab = RepoTab {
        fetch_log_raised: true,
        ..RepoTab::default()
    };
    settle(
        &mut tab,
        K::Fetch,
        "fatal: Could not read from remote",
        None,
    );
    let told = |tab: &RepoTab| -> Vec<String> {
        tab.refusals()
            .iter()
            .map(|refusal| refusal.op.clone())
            .collect()
    };
    // The literal the page compares, not the label: the seam between the two is what is held.
    assert_eq!(told(&tab), ["fetch"]);
    assert_eq!(told(&settled(K::Push, "! [rejected]")), [K::Push.label()]);
}

#[test]
fn a_landed_checkout_or_reset_moved_head() {
    assert!(last_meaning(&settled(K::Checkout, "")).moved_head);
    assert!(last_meaning(&settled(K::Reset, "")).moved_head);
    assert!(!last_meaning(&settled(K::Checkout, "fatal: invalid reference")).moved_head);
}

#[test]
fn a_landed_reword_carries_the_saved_message() {
    assert!(last_meaning(&settled(K::Reword, "")).reworded);
    assert!(!last_meaning(&settled(K::Reword, "fatal: bad revision")).reworded);
}

/// The answers of one notify are each the page's to act on for its kind: a
/// refusal ahead of a landing is not lost to it, nor what one means given to
/// another — the open diff stale, HEAD moved, a message saved, whole.
#[test]
fn every_answer_in_one_notify_is_acted_on_for_its_own_kind() {
    const STAGED: u64 = 9;
    let mut tab = RepoTab::default();
    // A checkout, not a fetch: a failed fetch emits `fetch_first_failed`.
    tab.hear(vec![
        answered(SOMEBODY_ELSE, K::Checkout, "fatal: invalid reference"),
        answered(OURS, K::Reword, ""),
        answered(STAGED, K::Stage, ""),
    ]);
    assert_eq!(
        tab.answer_meanings()
            .iter()
            .map(|it| (
                it.answer.op.clone(),
                it.stale_diff,
                it.moved_head,
                it.reworded,
                it.move_refused
            ))
            .collect::<Vec<_>>(),
        [
            (K::Checkout.label().to_string(), false, false, false, true),
            (K::Reword.label().to_string(), false, false, true, false),
            (K::Stage.label().to_string(), true, false, false, false),
        ],
        "each, in the order they came"
    );
    assert_eq!(tab.write_seq, 3);
}

/// The open file read again after a report of HEAD (`noteDiffRead`, the
/// answer's `headSeq`) is fenced there: a status from before is still news,
/// the one at it is not — and nothing is armed where the tab has read that
/// status already.
#[test]
fn the_file_read_again_is_fenced_at_the_report_it_is_read_after() {
    let mut tab = RepoTab::default();
    tab.tree_was_read(3, false);
    tab.read_diff_after(5);
    tab.tree_was_read(4, false);
    assert!(!tab.diff_reread_taken(), "a status from before it is news");
    tab.tree_was_read(5, false);
    assert!(tab.diff_reread_taken(), "the one at its report is not");

    tab.tree_was_read(6, false);
    tab.read_diff_after(6);
    tab.tree_was_read(7, false);
    assert!(!tab.diff_reread_taken(), "read already: nothing was armed");
}

/// An automatic fetch answers on its own count, never among the write
/// answers (`write_seq`) — refused too: its failure is the timer's.
#[test]
fn an_automatic_fetch_is_no_write_answer() {
    for error in ["", "fatal: Could not read from remote"] {
        let mut tab = RepoTab {
            fetch_log_raised: true,
            ..RepoTab::default()
        };
        tab.hear(vec![TabMsg::AutoFetch {
            id: 3,
            kind: K::Fetch,
            running: false,
            error: error.into(),
        }]);
        assert_eq!(tab.write_seq, 0, "{error}");
        assert_eq!(tab.auto_fetch_seq, 1);
        assert!(tab.answer_meanings().is_empty());
        assert!(tab.refusals().is_empty());
    }
}

// ---- every answer of a notify, each its own ---------------------------

/// A run's answer and the fetch the freeze left running, in one drain
/// (`drain` takes the queue whole and notifies once).
fn a_run_and_the_fetch_behind_it() -> Vec<TabMsg> {
    vec![
        TabMsg::WriteStopped,
        answered(1, K::Rebase, ""),
        started(1, K::Fetch),
        answered(1, K::Fetch, ""),
    ]
}

// The run's stop is taken down by the fetch *starting*; each answer keeps
// its own.
#[test]
fn every_answer_in_one_drain_is_published_not_just_the_last() {
    let mut tab = RepoTab::default();
    tab.hear(a_run_and_the_fetch_behind_it());
    assert!(
        !tab.last_write_stopped,
        "the fetch starting took the stop back down"
    );
    assert_eq!(
        meanings(&tab),
        [answered_as(K::Rebase, true), answered_as(K::Fetch, true)],
        "both answers, in the order they came"
    );
}

#[test]
fn the_runs_answer_keeps_the_stop_that_was_its_own() {
    let mut tab = RepoTab::default();
    tab.hear(a_run_and_the_fetch_behind_it());
    let answers = tab.answer_meanings();
    let run = &answers[0].answer;
    assert!(run.stopped, "git stopped part-way through this one");
    assert!(run.landed);
    assert!(!run.at_tip, "a stop leaves no commit at the tip to go to");
    assert!(!answers[1].answer.stopped, "the stop was not the fetch's");
}

#[test]
fn a_landing_at_the_tip_is_found_in_the_list_a_fetch_answered_over() {
    let mut tab = RepoTab::default();
    tab.hear(vec![answered(1, K::Merge, ""), answered(1, K::Fetch, "")]);
    assert!(!at_tip(&tab), "the answer that came last is the fetch's");
    let landed: Vec<String> = tab
        .answer_meanings()
        .iter()
        .filter(|meaning| meaning.answer.at_tip)
        .map(|meaning| meaning.answer.op.clone())
        .collect();
    assert_eq!(landed, [K::Merge.label()]);
}

/// What the page reads off an answer is the answer's own: the id the log's
/// rows of it carry and the first report of HEAD after it, each from its
/// own write, whatever answered beside it.
#[test]
fn an_answer_carries_its_own_id_and_report_of_head() {
    let answer = |id, kind, head_seq| TabMsg::WriteState {
        id,
        kind,
        running: false,
        error: String::new(),
        report: None,
        head_seq,
        reads_from: 0,
    };
    let mut tab = RepoTab::default();
    tab.hear(vec![answer(7, K::Merge, 41), answer(9, K::Fetch, 43)]);
    let answers = tab.answer_meanings();
    assert_eq!(
        answers
            .iter()
            .map(|meaning| (
                meaning.answer.id,
                meaning.answer.head_seq,
                meaning.answer.at_tip
            ))
            .collect::<Vec<_>>(),
        [(7, 41, true), (9, 43, false)]
    );
}

/// A branch's push and a ref row's push answer as the same op (`push`), so
/// only the press the id was handed to tells them apart: the branch's push
/// takes its own answer and nothing of the ref row's, whose refusal is told
/// once, in one notify.
#[test]
fn a_branchs_push_takes_its_own_answer_not_a_ref_rows_beside_it() {
    let mut tab = push_pressed();
    tab.hear(vec![
        answered(SOMEBODY_ELSE, K::Push, "! [remote rejected]"),
        answered(OURS, K::Push, ""),
    ]);
    assert_eq!(pushes(&tab), [("topic".to_string(), true)]);
    let refusals = tab.refusals();
    let [refusal] = &*refusals else {
        panic!("the ref row's refusal alone: {refusals:?}");
    };
    assert_eq!(refusal.error, "! [remote rejected]");
    assert_eq!(
        meanings(&tab),
        [answered_as(K::Push, false), answered_as(K::Push, true)],
        "and both are acted on for their kind"
    );
}

#[test]
fn a_drain_with_no_write_answer_publishes_none() {
    let mut tab = RepoTab::default();
    tab.hear(a_run_and_the_fetch_behind_it());
    assert_eq!(tab.write_answers.len(), 2);
    tab.hear(vec![no_answer()]);
    assert!(tab.write_answers.is_empty());
}

// ---- the plain branch delete a menu stays up for ---------------------

/// A plain `branch --delete` out, its menu standing for the answer
/// (`ops_delete::branch_delete`).
fn menu_standing() -> RepoTab {
    let mut tab = RepoTab::default();
    tab.arm_branch_delete("feature", Some(OURS));
    tab
}

/// The `-D` a refusal turned the row into, with the menu still standing on
/// the refused delete's reads: that refusal holds nothing — git refuses
/// `-d` before it deletes anything (`Outs::turned_down_untouched`) —, any
/// other write out on the branch holds the door, as it holds the row.
#[test]
fn a_refused_plain_delete_holds_nothing_back() {
    use platitude_core::footprint::{Footprint, Scope};
    let on_feature = || {
        Some(Footprint::of([
            Scope::BranchTip("feature".into()),
            Scope::BranchConfig("feature".into()),
        ]))
    };
    let mut tab = menu_standing();
    tab.outs.borrow_mut().out(OURS, on_feature());
    assert!(
        tab.door_waits_for("delete-branch", "feature"),
        "not refused yet"
    );
    tab.hear(vec![answered(
        OURS,
        K::Branch,
        "error: the branch 'feature' is not fully merged",
    )]);
    assert_eq!(tab.branch_delete_refused, "feature");
    assert_eq!(tab.out_ids(), [OURS], "out until its reads land");
    assert!(!tab.door_waits_for("delete-branch", "feature"));
    tab.outs.borrow_mut().out(SOMEBODY_ELSE, on_feature());
    assert!(
        tab.door_waits_for("delete-branch", "feature"),
        "a write of somebody else's on the branch still holds it"
    );
}

/// A plain delete git refuses with a report — the far side's half, after
/// the branch here went — changed something, and holds on.
#[test]
fn a_reported_refusal_of_a_delete_holds_on() {
    use platitude_core::footprint::{Footprint, Scope};
    let mut tab = menu_standing();
    tab.outs.borrow_mut().out(
        OURS,
        Some(Footprint::of([Scope::BranchTip("feature".into())])),
    );
    tab.hear(vec![reported(
        OURS,
        K::Branch,
        "the remote kept it",
        Some(platitude_core::WriteReport::local(
            platitude_core::ReportKind::HeadLeft,
        )),
    )]);
    assert!(tab.door_waits_for("delete-branch", "feature"));
}

// The card reads the answer by its own name (`RefBranchMenu`): taken, the
// menu goes; turned down, the delete row turns into `-D`. The fetch behind
// the press answers in the same drain and looks exactly like an answer to
// this one.
#[test]
fn a_plain_delete_git_took_names_the_branch_over_the_fetch_behind_it() {
    let mut tab = menu_standing();
    tab.hear(vec![
        answered(OURS, K::Branch, ""),
        answered(SOMEBODY_ELSE, K::Fetch, ""),
    ]);
    assert_eq!(tab.branch_delete_landed, "feature");
    assert_eq!(tab.branch_delete_refused, "");
    assert_eq!(
        meanings(&tab),
        [answered_as(K::Branch, true), answered_as(K::Fetch, true)],
        "each acted on for its kind, as they came"
    );
}

#[test]
fn a_plain_delete_git_refused_names_the_branch_for_the_row_to_turn_on() {
    let mut tab = menu_standing();
    tab.hear(vec![answered(
        OURS,
        K::Branch,
        "error: the branch 'feature' is not fully merged",
    )]);
    assert_eq!(tab.branch_delete_refused, "feature");
    assert_eq!(tab.branch_delete_landed, "");
    // The row is the answer: nothing is raised over it.
    assert!(tab.refusals().is_empty());
}

// `-D`, a create, a rename and `Delete both` leave no menu standing — and,
// with no row to answer for them, their refusal is told.
#[test]
fn a_branch_answer_nobody_stayed_up_for_names_nothing() {
    let mut tab = RepoTab::default();
    tab.hear(vec![answered(OURS, K::Branch, "error: not fully merged")]);
    assert_eq!(tab.branch_delete_refused, "");
    assert_eq!(
        tab.refusals()
            .iter()
            .map(|refusal| refusal.op.clone())
            .collect::<Vec<_>>(),
        [K::Branch.label()]
    );
    assert_eq!(
        meanings(&tab),
        [answered_as(K::Branch, false)],
        "and acted on for its kind like any other"
    );
}

// The name stands: the card reads it as an edge and may not be drawn yet.
#[test]
fn the_delete_answer_stands_past_the_notify_that_carried_it() {
    let mut tab = menu_standing();
    tab.hear(vec![answered(OURS, K::Branch, "")]);
    tab.hear(vec![answered(SOMEBODY_ELSE, K::Fetch, "")]);
    assert_eq!(tab.branch_delete_landed, "feature", "the answer stands");
    tab.arm_branch_delete("other", Some(SOMEBODY_ELSE));
    assert_eq!(tab.branch_delete_landed, "");
}

// A reported refusal is the notice bar's to say, among the notify's
// refusals (`refusals()`): the row does not turn.
#[test]
fn a_refusal_with_a_report_turns_no_row() {
    let mut tab = menu_standing();
    tab.hear(vec![reported(
        OURS,
        K::Branch,
        "remote: refused",
        Some(platitude_core::WriteReport::on_remote(
            ReportKind::RemoteDelete(platitude_core::RemoteWhy::Other),
            "origin",
            "feature",
        )),
    )]);
    assert_eq!(tab.branch_delete_refused, "");
    assert_eq!(tab.branch_delete_landed, "");
    let refusals = tab.refusals();
    let [refusal] = &*refusals else {
        panic!("the far side's refusal, told: {refusals:?}");
    };
    assert_eq!(
        refusal.report.as_ref().expect("a report").kind,
        "delete-refused"
    );
}

/// Two plain deletes out — one of `feature`, then one of `other` while the
/// first waits its turn — each answer is its own press's: the first one's
/// refusal names `feature` for its row, which is its answer, and is not
/// told among the refusals.
#[test]
fn two_plain_deletes_out_each_answer_their_own_press() {
    let mut tab = menu_standing();
    tab.arm_branch_delete("other", Some(SOMEBODY_ELSE));
    tab.hear(vec![answered(
        OURS,
        K::Branch,
        "error: the branch 'feature' is not fully merged",
    )]);
    assert_eq!(tab.branch_delete_refused, "feature");
    assert!(
        tab.refusals().is_empty(),
        "the first press's row is its answer"
    );
    tab.hear(vec![answered(SOMEBODY_ELSE, K::Branch, "")]);
    assert_eq!(tab.branch_delete_landed, "other");
    assert_eq!(tab.branch_delete_refused, "");
}

/// …and the two answering in one notify: each is its press's, and the
/// later one's word is the one that stands — its landing takes the refused
/// one's name off, so that refusal is neither on a row nor told. Two plain
/// deletes out at once is rare, and this is what it does.
#[test]
fn two_plain_deletes_in_one_notify_leave_the_later_ones_word() {
    let mut tab = menu_standing();
    tab.arm_branch_delete("other", Some(SOMEBODY_ELSE));
    tab.hear(vec![
        answered(
            OURS,
            K::Branch,
            "error: the branch 'feature' is not fully merged",
        ),
        answered(SOMEBODY_ELSE, K::Branch, ""),
    ]);
    assert_eq!(tab.branch_delete_landed, "other");
    assert_eq!(tab.branch_delete_refused, "");
    assert!(tab.refusals().is_empty());
}

// ---- the refusals, told in the order they came -----------------------

/// A refusal of this worktree's own write nobody here named is told once,
/// and acted on for its kind.
#[test]
fn a_refusal_here_is_told_once() {
    let mut tab = RepoTab::default();
    tab.hear(vec![answered(SOMEBODY_ELSE, K::Push, "! [rejected]")]);
    assert_eq!(tab.refusals().len(), 1);
    assert_eq!(meanings(&tab), [answered_as(K::Push, false)]);
}

/// Refusals of different presses in one notify — a stage nobody here
/// named, a branch's push, the editor's commit — are told in the order git
/// gave them, whichever press each answers, so the bar keeps the one that
/// came last; a landing between them is none.
#[test]
fn refusals_of_different_presses_are_told_in_the_order_they_came() {
    // The editor's commit, and a fetch nobody waits on.
    const SOMEONE: u64 = 9;
    const NOBODY: u64 = 10;
    let stage = || answered(SOMEBODY_ELSE, K::Stage, "fatal: index.lock exists");
    let push = || answered(OURS, K::Push, "! [rejected] topic -> topic (fetch first)");
    let commit = || answered(SOMEONE, K::Commit, "hook: no");
    let landed = || answered(NOBODY, K::Fetch, "");
    for (order, kinds) in [
        (
            vec![stage(), push(), landed(), commit()],
            [K::Stage, K::Push, K::Commit],
        ),
        (
            vec![commit(), landed(), push(), stage()],
            [K::Commit, K::Push, K::Stage],
        ),
    ] {
        let mut tab = push_pressed();
        tab.answers.asked(Some(SOMEONE), crate::ops::Asked::Commit);
        tab.hear(order);
        assert_eq!(
            tab.refusals()
                .iter()
                .map(|refusal| refusal.op.clone())
                .collect::<Vec<_>>(),
            kinds.map(|kind| kind.label().to_string()),
        );
    }
}

/// A worktree's the tab left is told in its turn among this worktree's.
#[test]
fn a_left_worktrees_refusal_is_told_in_its_turn() {
    let stage = || answered(SOMEBODY_ELSE, K::Stage, "fatal: index.lock exists");
    let left = || TabMsg::LeftAnswered {
        id: 31,
        kind: K::Push,
        error: "lint: 1 problem found, nothing pushed".into(),
        report: None,
    };
    for (order, kinds) in [
        (vec![stage(), left()], [K::Stage, K::Push]),
        (vec![left(), stage()], [K::Push, K::Stage]),
    ] {
        let mut tab = RepoTab::default();
        tab.hear(order);
        assert_eq!(
            tab.refusals()
                .iter()
                .map(|refusal| refusal.op.clone())
                .collect::<Vec<_>>(),
            kinds.map(|kind| kind.label().to_string())
        );
    }
}

// ---- each press its own answer, and no other's ------------------------

/// The editor's commit, a menu's new worktree and a branch's push
/// answering in one notify: each is handed its own, whatever came beside it.
#[test]
fn each_press_takes_its_own_answer_and_no_others() {
    const MADE: u64 = 9;
    let mut tab = push_pressed();
    tab.answers
        .asked(Some(SOMEBODY_ELSE), crate::ops::Asked::Commit);
    tab.answers.asked(
        Some(MADE),
        crate::ops::Asked::WorktreeAdd {
            path: "C:/work/topic".into(),
        },
    );
    tab.hear(vec![
        answered(MADE, K::Worktree, ""),
        answered(SOMEBODY_ELSE, K::Commit, "hook: no"),
        answered(OURS, K::Push, ""),
    ]);
    let read = |answer: Option<Answer>| answer.map(|answer| (answer.op, answer.landed));
    assert_eq!(
        read(for_the_editor(&tab)),
        Some((K::Commit.label().to_string(), false))
    );
    let made = (*tab.worktree_answer()).clone().expect("the menu's own");
    assert_eq!(
        (
            made.answer.op.as_str(),
            made.answer.landed,
            made.path.as_str()
        ),
        (K::Worktree.label(), true, "C:/work/topic")
    );
    assert_eq!(pushes(&tab), [("topic".to_string(), true)]);
}

// ---- the pop, found by the id its press was given --------------------

fn stash_answered(id: u64, error: &str) -> TabMsg {
    answered(id, K::Stash, error)
}

/// A pop pressed with the name of the entry it brings back.
fn pop_pressed(id: u64) -> RepoTab {
    let mut tab = RepoTab::default();
    tab.answers.asked(
        Some(id),
        crate::ops::Asked::Pop {
            label: "half-done parser".into(),
        },
    );
    tab
}

// An apply that landed and a pop git refused look alike by the op name;
// only the id tells them apart.
#[test]
fn a_pop_is_answered_by_its_own_id_whatever_came_in_between() {
    let mut tab = pop_pressed(8);
    tab.hear(vec![
        stash_answered(7, ""),
        stash_answered(
            8,
            "error: Your local changes to the following files would be overwritten by merge",
        ),
    ]);
    assert_eq!(
        tab.popped_label(),
        "",
        "the pop's own answer says it was refused, the apply's landing not"
    );
    assert_eq!(
        meanings(&tab),
        [answered_as(K::Stash, true), answered_as(K::Stash, false)],
        "both are the page's to act on, the refusal included"
    );
    let mut tab = pop_pressed(8);
    tab.hear(vec![stash_answered(8, ""), stash_answered(7, "refused")]);
    assert_eq!(tab.popped_label(), "half-done parser", "wherever it stands");
}

#[test]
fn a_pop_answered_in_an_earlier_notify_is_not_told_again() {
    let mut tab = pop_pressed(7);
    tab.hear(vec![stash_answered(7, "")]);
    assert_eq!(tab.popped_label(), "half-done parser");
    tab.hear(vec![no_answer()]);
    assert_eq!(
        tab.popped_label(),
        "",
        "the answer this notify did not carry is not told in it"
    );
}

/// A pop git's `checkout-index` turned down part way once the rest was in
/// (`stash-half`) answers as refused, but its changes are in the tree: the
/// name comes back. Another refusal wrote nothing, and brings none back.
#[test]
fn a_pop_whose_new_files_went_in_part_way_brings_its_name_back() {
    use platitude_core::report::ReportKind;
    let mut tab = pop_pressed(9);
    let half = platitude_core::WriteReport::local(ReportKind::StashHalfApplied);
    tab.hear(vec![reported(
        9,
        K::Stash,
        "git checkout-index exited with code 128",
        Some(half),
    )]);
    assert_eq!(tab.popped_label(), "half-done parser");

    let mut tab = pop_pressed(9);
    let over = platitude_core::WriteReport::local(ReportKind::StashWorkInTheWay);
    tab.hear(vec![reported(
        9,
        K::Stash,
        "the stash was not applied",
        Some(over),
    )]);
    assert_eq!(tab.popped_label(), "", "nothing went in");
}

// ---- the editor's commit, found by the id its press was given --------

/// The editor sent a commit and waits for it — its answer, and the reading
/// that finds the tree gone (`state::commit_from_fields`).
fn editor_pressed() -> RepoTab {
    let mut tab = RepoTab::default();
    tab.answers.asked(Some(OURS), crate::ops::Asked::Commit);
    tab
}

/// What this notify carried for that editor, if anything.
fn for_the_editor(tab: &RepoTab) -> Option<Answer> {
    (*tab.commit_answer()).clone()
}

// Read off whatever answered last, the fetch's answer would be the one the
// page saw, and the editor would sit full of a message that is already a
// commit.
#[test]
fn the_editors_commit_answers_over_the_fetch_behind_it() {
    let mut tab = editor_pressed();
    tab.hear(vec![
        answered(OURS, K::Commit, ""),
        answered(SOMEBODY_ELSE, K::Fetch, ""),
    ]);
    let answer = for_the_editor(&tab).expect("the editor's own answer");
    assert_eq!(answer.op, K::Commit.label());
    assert!(answer.landed, "git wrote the commit");
    assert_eq!(
        meanings(&tab),
        [answered_as(K::Commit, true), answered_as(K::Fetch, true)],
        "each acted on for its kind, as they came"
    );
}

#[test]
fn the_order_the_two_came_back_in_is_not_read_into() {
    let mut tab = editor_pressed();
    tab.hear(vec![
        answered(SOMEBODY_ELSE, K::Fetch, ""),
        answered(OURS, K::Commit, ""),
    ]);
    let answer = for_the_editor(&tab).expect("the editor's own answer");
    assert_eq!(answer.op, K::Commit.label());
    assert!(answer.landed);
    assert_eq!(
        meanings(&tab),
        [answered_as(K::Fetch, true), answered_as(K::Commit, true)]
    );
}

// A second telling would empty boxes somebody has since typed into.
#[test]
fn the_editor_is_told_once() {
    let mut tab = editor_pressed();
    tab.hear(vec![answered(OURS, K::Commit, "")]);
    assert!(for_the_editor(&tab).is_some());
    tab.hear(vec![answered(SOMEBODY_ELSE, K::Fetch, "")]);
    assert_eq!(*tab.commit_answer(), None, "this drain carried none of it");
    tab.hear(vec![no_answer()]);
    assert_eq!(*tab.commit_answer(), None);
}

// A hook refused the commit while a stash behind it landed: read off
// whichever answer came last, the page would find the landing and the words
// would never show.
#[test]
fn a_refused_commit_keeps_its_words_past_the_landing_beside_it() {
    let mut tab = editor_pressed();
    tab.hear(vec![
        reported(
            OURS,
            K::Commit,
            "`git commit` exited with code 1",
            Some(platitude_core::WriteReport::local(ReportKind::CommitHook)),
        ),
        answered(SOMEBODY_ELSE, K::Stash, ""),
    ]);
    let answer = for_the_editor(&tab).expect("the editor's own answer");
    assert!(!answer.landed, "a rejected commit keeps the editor's text");
    assert_eq!(
        answer.report.as_ref().expect("a report").kind,
        "commit-hook"
    );
    // Reported once, and each acted on for its kind.
    assert_eq!(tab.refusals().len(), 1);
    assert_eq!(
        meanings(&tab),
        [answered_as(K::Commit, false), answered_as(K::Stash, true)]
    );
    assert!(
        last_meaning(&tab).stale_diff,
        "the landing beside it is still told for what it is"
    );
    assert!(last_meaning(&tab).answer.report.is_none());
}

// A notify's answers are its own, or a refusal already told would be told
// again on the next drain's answer.
#[test]
fn a_drain_carries_only_its_own_answers() {
    let mut tab = editor_pressed();
    tab.hear(vec![answered(SOMEBODY_ELSE, K::Push, "! [rejected]")]);
    assert_eq!(meanings(&tab), [answered_as(K::Push, false)]);
    tab.hear(vec![answered(OURS, K::Commit, "")]);
    assert_eq!(
        meanings(&tab),
        [answered_as(K::Commit, true)],
        "the push's refusal was the last drain's news"
    );
    assert!(tab.refusals().is_empty());
    assert!(for_the_editor(&tab).is_some());
}

// ---- the stash that emptied the tree ---------------------------------

/// The report of HEAD a write's answer names as the first whose counts
/// can speak for what it left, and the tree those counts describe.
const FENCE: u64 = 41;
/// A report from before the write, whose counts are the tree as it was.
const IN_FLIGHT: u64 = 40;
const EMPTIED: bool = true;
const STILL_DIRTY: bool = false;

/// One answer as the bridge carries it, naming that report.
fn fenced(id: u64, kind: K, error: &str) -> TabMsg {
    TabMsg::WriteState {
        id,
        kind,
        running: false,
        error: error.into(),
        report: None,
        head_seq: FENCE,
        reads_from: 0,
    }
}

/// The band's stash press, waiting for the reading that finds the tree
/// gone (`ops_remote::stash_push`).
fn tree_stashed() -> RepoTab {
    let mut tab = RepoTab::default();
    tab.answers.asked(Some(OURS), crate::ops::Asked::Stash);
    tab
}

// Read off the fetch's answer, the tree emptying is nobody's doing and the
// viewport never follows the entry just made.
#[test]
fn the_stash_that_emptied_the_tree_is_ours_over_the_fetch_behind_it() {
    let mut tab = tree_stashed();
    tab.hear(vec![
        fenced(OURS, K::Stash, ""),
        answered(SOMEBODY_ELSE, K::Fetch, ""),
    ]);
    assert!(tab.answers.landing(crate::ops::Kind::Stash));
    assert_eq!(
        meanings(&tab),
        [answered_as(K::Stash, true), answered_as(K::Fetch, true)],
        "each acted on for its kind, as they came"
    );
}

// The status that finds the tree empty is a feed of its own and arrives
// long after.
#[test]
fn the_landing_stands_until_the_tree_is_read() {
    let mut tab = tree_stashed();
    tab.hear(vec![fenced(OURS, K::Stash, "")]);
    tab.hear(vec![answered(SOMEBODY_ELSE, K::Fetch, "")]);
    tab.hear(vec![no_answer()]);
    assert!(
        tab.answers.landing(crate::ops::Kind::Stash),
        "nothing in between answered for it"
    );
    assert!(
        tab.answer_meanings().is_empty(),
        "while where it answered went with its own notify"
    );
    tab.tree_was_read(FENCE, EMPTIED);
    assert!(tab.stash_landing_taken().is_some());
    assert!(
        tab.stash_landing_taken().is_none(),
        "one press empties one tree, and the reading settles it"
    );
}

#[test]
fn a_refused_stash_claims_no_tree_and_keeps_its_words() {
    let mut tab = tree_stashed();
    tab.hear(vec![fenced(
        OURS,
        K::Stash,
        "error: Your local changes would be overwritten",
    )]);
    tab.tree_was_read(FENCE, EMPTIED);
    assert!(tab.stash_landing_taken().is_none());
    assert!(
        !last_meaning(&tab).stale_diff,
        "and leaves the open diff as it was"
    );
    let refusals = tab.refusals();
    let [refusal] = &*refusals else {
        panic!("told once: {refusals:?}");
    };
    assert_eq!(
        refusal.error, "error: Your local changes would be overwritten",
        "in git's own words"
    );
}

// Every stash operation answers as `Stash`: a pop from the details band
// looks identical.
#[test]
fn somebody_elses_stash_answer_claims_no_tree() {
    let mut tab = RepoTab::default();
    tab.hear(vec![fenced(SOMEBODY_ELSE, K::Stash, "")]);
    tab.tree_was_read(FENCE, EMPTIED);
    assert!(tab.stash_landing_taken().is_none());
    assert!(
        last_meaning(&tab).stale_diff,
        "and acted on for its kind like any other"
    );
}

// The other order: status and answer are drained apart. Dropped there, the
// emptying is lost — the next status has no change to report.
#[test]
fn a_tree_read_empty_before_the_answer_still_lands_the_press() {
    let mut tab = tree_stashed();
    tab.tree_was_read(FENCE, EMPTIED);
    assert!(
        tab.stash_landing_taken().is_none(),
        "nothing to settle on yet"
    );
    tab.hear(vec![fenced(OURS, K::Stash, "")]);
    assert!(
        tab.stash_landing_taken().is_some(),
        "the answer settles on the tree already read"
    );
}

// …with somebody else's refusal in the same drain. The tree was read
// before it, so this notify is the last chance to pay the exit, whatever
// the page does with the refusal beside it.
#[test]
fn a_landing_owed_in_the_drain_that_refuses_somebody_elses_write() {
    let mut tab = tree_stashed();
    tab.tree_was_read(FENCE, EMPTIED);
    // A push, not a fetch (`fetch_first_failed`); any refusal would do.
    tab.hear(vec![
        fenced(OURS, K::Stash, ""),
        answered(SOMEBODY_ELSE, K::Push, "! [rejected]"),
    ]);
    assert_eq!(
        meanings(&tab),
        [answered_as(K::Stash, true), answered_as(K::Push, false)],
        "each acted on for its kind, as they came"
    );
    assert!(
        tab.stash_landing_taken().is_some(),
        "while the press's own exit is owed in this very notify"
    );
    assert!(
        tab.stash_landing_taken().is_none(),
        "and owed once — nothing is left for a later status to pay again"
    );
}

// ---- the commit that emptied the tree --------------------------------

// The landing that follows reads HEAD at or after the fence, never the
// report in hand — an amend of nothing leaves the counts as they were, and
// the HEAD in hand is the one it replaced.
#[test]
fn the_commit_that_emptied_the_tree_lands_on_its_fence_whichever_half_comes_first() {
    let mut tab = editor_pressed();
    tab.hear(vec![fenced(OURS, K::Commit, "")]);
    tab.tree_was_read(IN_FLIGHT, EMPTIED);
    assert!(
        tab.commit_landing_taken().is_none(),
        "a status from before the write is the tree as it was"
    );
    tab.tree_was_read(FENCE, EMPTIED);
    assert_eq!(tab.commit_landing_taken(), Some(FENCE));
    assert!(tab.commit_landing_taken().is_none(), "paid once");

    let mut tab = editor_pressed();
    tab.tree_was_read(FENCE, EMPTIED);
    assert!(
        tab.commit_landing_taken().is_none(),
        "nothing to settle on yet"
    );
    tab.hear(vec![fenced(OURS, K::Commit, "")]);
    assert_eq!(tab.commit_landing_taken(), Some(FENCE));
}

// The editor still hears the refusal.
#[test]
fn a_commit_that_left_files_or_was_refused_claims_no_tree() {
    let mut tab = editor_pressed();
    tab.hear(vec![fenced(OURS, K::Commit, "")]);
    tab.tree_was_read(FENCE, STILL_DIRTY);
    assert!(tab.commit_landing_taken().is_none());
    let mut tab = editor_pressed();
    tab.hear(vec![fenced(OURS, K::Commit, "nothing to commit")]);
    tab.tree_was_read(FENCE, EMPTIED);
    assert!(tab.commit_landing_taken().is_none());
    assert!(tab.commit_answer().as_ref().is_some_and(|a| !a.landed));
}

// ---- the pushes a ref row sends --------------------------------------

/// A ref row's push — a remote delete, a replace — answers as `push`, with
/// no press of its own: read by op name, a fetch landing beside the refusal
/// could pass for its answer. Both orders, because either could be the one
/// a reader by place gets wrong.
#[test]
fn a_ref_rows_refusal_is_told_whatever_answers_beside_it() {
    for fetch_first in [false, true] {
        let mut tab = RepoTab::default();
        let refusal = reported(
            OURS,
            K::Push,
            "remote: Cannot delete a protected branch",
            Some(platitude_core::WriteReport::on_remote(
                ReportKind::RemoteDelete(platitude_core::RemoteWhy::Rule),
                "origin",
                "topic",
            )),
        );
        let fetch = answered(SOMEBODY_ELSE, K::Fetch, "");
        tab.hear(if fetch_first {
            vec![fetch, refusal]
        } else {
            vec![refusal, fetch]
        });

        let refusals = tab.refusals();
        let [answer] = &*refusals else {
            panic!("the refusal alone (fetch first: {fetch_first}): {refusals:?}")
        };
        assert_eq!(
            answer.report.as_ref().expect("a report").kind,
            "delete-rule"
        );
        let both = [answered_as(K::Push, false), answered_as(K::Fetch, true)];
        let (first, second) = if fetch_first {
            (both[1].clone(), both[0].clone())
        } else {
            (both[0].clone(), both[1].clone())
        };
        assert_eq!(
            meanings(&tab),
            [first, second],
            "each for its kind, as they came"
        );
    }
}
