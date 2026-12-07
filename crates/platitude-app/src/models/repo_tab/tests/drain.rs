//! What a write's answer out of the feed leaves the properties QML reads
//! saying (`drain::settle_write`): the answers no press says itself, each
//! with what it means, the notify's list of answers, and the answer handed
//! back to the press that sent it.

use super::super::*;
use super::drain_inputs::{OURS, SOMEBODY_ELSE, answered, no_answer, reported, settle, started};
use platitude_core::OperationKind as K;

// ---- the answers nobody named, and what each says --------------------

fn settled(kind: K, error: &str) -> RepoTab {
    let mut tab = RepoTab::default();
    settle(&mut tab, kind, error, None);
    tab
}

/// The answers this notify carried that no press here says itself, as the
/// page reads them (`leftoverAnswers()`), oldest first: which write each
/// answers and whether it landed.
fn leftovers(tab: &RepoTab) -> Vec<(String, bool)> {
    tab.leftover_answers()
        .iter()
        .map(|left| (left.answer.op.clone(), left.answer.landed))
        .collect()
}

/// One of those, as `leftovers` lists it.
fn told(kind: K, landed: bool) -> (String, bool) {
    (kind.label().to_string(), landed)
}

/// Whether one of them answers a fetch — told apart from other news by its
/// word (`RepoPage.tellFailure`).
fn is_fetch(left: &LeftoverAnswer) -> bool {
    left.answer.op == K::Fetch.label()
}

/// The last of them, whole.
fn leftover(tab: &RepoTab) -> LeftoverAnswer {
    tab.leftover_answers()
        .last()
        .cloned()
        .expect("an answer nobody here says itself")
}

/// Whether the answer this tab took last left a commit at the tip, as the
/// page reads it (`atTip`).
fn at_tip(tab: &RepoTab) -> bool {
    leftover(tab).answer.at_tip
}

#[test]
fn a_landed_stage_leaves_the_shown_diff_stale() {
    let answer = leftover(&settled(K::Stage, ""));
    assert!(answer.answer.landed);
    assert!(answer.stale_diff);
}

#[test]
fn a_refused_stage_is_the_drifted_rows_own_answer() {
    let answer = leftover(&settled(K::Stage, "error: patch does not apply"));
    assert!(!answer.answer.landed);
    assert!(answer.stale_diff, "the refusal's answer is the fresh file");
}

// No editor waits: the page that sent it is gone, or the queue took nothing.
#[test]
fn a_commit_nobody_waits_for_is_left_over() {
    let tab = settled(K::Commit, "nothing to commit, working tree clean");
    assert!(!leftover(&tab).answer.landed);
    assert!(!leftover(&tab).stale_diff, "a refusal asks for no re-read");
    assert_eq!(*tab.commit_answer(), None);

    let tab = settled(K::Commit, "");
    assert!(leftover(&tab).stale_diff);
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
// fetch is what is left over.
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
        leftovers(&tab),
        [told(K::Fetch, true)],
        "left over is the fetch, which landed"
    );
    assert!(is_fetch(&leftover(&tab)));
}

// The report rides on the answer, where the page reads it into the bar
// (`RepoPage.tellRefusals`); left over too, it would be acted on twice.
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
    assert!(
        tab.leftover_answers().is_empty(),
        "the report is the press's answer's, not left over"
    );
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
    assert!(tab.leftover_answers().is_empty(), "neither is left over");
}

// Sent by a page that has since gone. Both owners (toolbar and ref row)
// are empty, which is what makes this the leftover case.
#[test]
fn a_push_nobody_here_pressed_for_is_left_over() {
    let mut tab = RepoTab::default();
    tab.hear(vec![answered(SOMEBODY_ELSE, K::Push, "! [rejected]")]);
    assert!(tab.push_answers().is_empty());
    assert_eq!(leftovers(&tab), [told(K::Push, false)]);
    assert_eq!(leftover(&tab).answer.error, "! [rejected]");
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

// ---- what a leftover answer says: a fetch, a move of HEAD, a reword --

/// The refused half is the one the page reads: a failed fetch has already
/// raised its panel, which stays the fetch's to take down
/// (`CommandsOwner`); a refused push is other news in the same panel.
#[test]
fn a_fetch_answer_says_so_whichever_way_it_went() {
    assert!(is_fetch(&leftover(&settled(K::Fetch, ""))));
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
    assert!(is_fetch(&leftover(&tab)));
    assert!(!is_fetch(&leftover(&settled(K::Push, "! [rejected]"))));
}

#[test]
fn a_landed_checkout_or_reset_moved_head() {
    assert!(leftover(&settled(K::Checkout, "")).moved_head);
    assert!(leftover(&settled(K::Reset, "")).moved_head);
    assert!(!leftover(&settled(K::Checkout, "fatal: invalid reference")).moved_head);
}

#[test]
fn a_landed_reword_carries_the_saved_message() {
    assert!(leftover(&settled(K::Reword, "")).reworded);
    assert!(!leftover(&settled(K::Reword, "fatal: bad revision")).reworded);
}

/// Two answers nobody named in one notify are each the page's to act on:
/// a refusal ahead of a landing is not lost to it, nor what the landing
/// means to the refusal.
#[test]
fn every_answer_nobody_named_in_one_notify_is_told() {
    let mut tab = RepoTab::default();
    // A checkout, not a fetch: a failed fetch emits `fetch_first_failed`.
    tab.hear(vec![
        answered(SOMEBODY_ELSE, K::Checkout, "fatal: invalid reference"),
        answered(OURS, K::Reword, ""),
    ]);
    assert_eq!(
        leftovers(&tab),
        [told(K::Checkout, false), told(K::Reword, true)],
        "both, in the order they came"
    );
    let answers = tab.leftover_answers();
    assert!(!answers[0].moved_head, "the refused checkout moved nothing");
    assert!(answers[1].reworded);
    assert_eq!(tab.write_seq, 2);
}

// ---- the notify's list of answers ------------------------------------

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
        leftovers(&tab),
        [told(K::Rebase, true), told(K::Fetch, true)],
        "both answers, in the order they came"
    );
}

#[test]
fn the_runs_answer_keeps_the_stop_that_was_its_own() {
    let mut tab = RepoTab::default();
    tab.hear(a_run_and_the_fetch_behind_it());
    let answers = tab.leftover_answers();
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
        .leftover_answers()
        .iter()
        .filter(|left| left.answer.at_tip)
        .map(|left| left.answer.op.clone())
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
    let answers = tab.leftover_answers();
    assert_eq!(
        answers
            .iter()
            .map(|left| (left.answer.id, left.answer.head_seq, left.answer.at_tip))
            .collect::<Vec<_>>(),
        [(7, 41, true), (9, 43, false)]
    );
}

/// A branch's push and a ref row's push answer as the same op (`push`), so
/// only the press each id was handed to tells them apart: the branch's role
/// takes its own answer and nothing of the ref row's, whose refusal is told
/// once, in one notify.
#[test]
fn a_branchs_push_and_a_ref_rows_push_each_take_their_own_answer() {
    let mut tab = push_pressed();
    tab.answers
        .asked(Some(SOMEBODY_ELSE), crate::ops::Asked::RefPush);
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
    assert!(tab.leftover_answers().is_empty(), "both had a press here");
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
        leftovers(&tab),
        [told(K::Fetch, true)],
        "while the fetch is left over, being nobody's by name"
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
    // The row is the answer, so nothing is left over for the command log,
    // and nothing raised over it.
    assert!(tab.leftover_answers().is_empty());
    assert!(tab.refusals().is_empty());
}

// `-D`, a create, a rename and `Delete both` leave no menu standing.
#[test]
fn a_branch_answer_nobody_stayed_up_for_names_nothing() {
    let mut tab = RepoTab::default();
    tab.hear(vec![answered(OURS, K::Branch, "error: not fully merged")]);
    assert_eq!(tab.branch_delete_refused, "");
    assert_eq!(
        leftovers(&tab),
        [told(K::Branch, false)],
        "and it is left over like any other nobody named"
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
/// refusal names `feature` for its row, and is not left over for the
/// command log.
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
        tab.leftover_answers().is_empty(),
        "the first press's own answer"
    );
    tab.hear(vec![answered(SOMEBODY_ELSE, K::Branch, "")]);
    assert_eq!(tab.branch_delete_landed, "other");
    assert_eq!(tab.branch_delete_refused, "");
}

/// …and the two answering in one notify: each is its press's, the later
/// one's name standing, and the refused one's row its answer.
#[test]
fn two_plain_deletes_answering_in_one_notify_are_each_their_own() {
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
    assert!(tab.leftover_answers().is_empty());
    assert!(tab.refusals().is_empty());
}

// ---- the name boxes' renames -----------------------------------------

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

/// A refusal of this worktree's own write nobody here named is left over
/// for what it is, and told once.
#[test]
fn a_refusal_here_is_told_once() {
    let mut tab = RepoTab::default();
    tab.hear(vec![answered(SOMEBODY_ELSE, K::Push, "! [rejected]")]);
    assert_eq!(tab.refusals().len(), 1);
    assert_eq!(leftovers(&tab), [told(K::Push, false)]);
}

// ---- the refusals, told in the order they came -----------------------

/// Refusals of different roles in one notify — a stage nobody here named,
/// a branch's push, the editor's commit — are told in the order git gave
/// them, whichever role each is, so the bar keeps the one that came last;
/// a landing between them is none.
#[test]
fn refusals_of_different_roles_are_told_in_the_order_they_came() {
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
    let mut tab = RepoTab::default();
    tab.hear(vec![
        answered(SOMEBODY_ELSE, K::Stage, "fatal: index.lock exists"),
        TabMsg::LeftAnswered {
            id: 31,
            kind: K::Push,
            error: "lint: 1 problem found, nothing pushed".into(),
            report: None,
        },
    ]);
    assert_eq!(
        tab.refusals()
            .iter()
            .map(|refusal| refusal.op.clone())
            .collect::<Vec<_>>(),
        [K::Stage.label(), K::Push.label()]
    );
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
        leftovers(&tab),
        [told(K::Stash, true), told(K::Stash, false)],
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
        leftovers(&tab),
        [told(K::Fetch, true)],
        "and the fetch is left over — it is nobody's by name"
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
    assert_eq!(leftovers(&tab), [told(K::Fetch, true)]);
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
    // Reported once: left over is the stash alone.
    assert_eq!(leftovers(&tab), [told(K::Stash, true)]);
    assert!(
        leftover(&tab).stale_diff,
        "the landing beside it is still told for what it is"
    );
    assert!(leftover(&tab).answer.report.is_none());
}

// The leftover answers are this notify's, or a refusal already reported
// would be reported again on the next drain's answer.
#[test]
fn a_drain_whose_answer_had_an_owner_leaves_nothing_over() {
    let mut tab = editor_pressed();
    tab.hear(vec![answered(SOMEBODY_ELSE, K::Push, "! [rejected]")]);
    assert_eq!(leftovers(&tab), [told(K::Push, false)]);
    tab.hear(vec![answered(OURS, K::Commit, "")]);
    assert!(
        tab.leftover_answers().is_empty(),
        "the push's refusal was the last drain's news"
    );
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
    let answer = (*tab.stash_answer())
        .clone()
        .expect("the press's own answer");
    assert_eq!(answer.op, K::Stash.label());
    assert!(
        answer.landed,
        "and the file it left stale is read off that answer, \
         not off whatever the fetch behind it says"
    );
    assert_eq!(
        leftovers(&tab),
        [told(K::Fetch, true)],
        "while the fetch is left over, being nobody's by name"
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
    assert_eq!(
        *tab.stash_answer(),
        None,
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
        tab.stash_answer().as_ref().is_some_and(|a| !a.landed),
        "the press's own answer says git would not do it"
    );
    assert!(
        tab.leftover_answers().is_empty(),
        "so nothing is left over to say it twice"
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
    assert_eq!(*tab.stash_answer(), None);
    assert!(
        leftover(&tab).stale_diff,
        "and it is left over like any other nobody named"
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
        leftovers(&tab),
        [told(K::Push, false)],
        "the push's refusal is left over for the page to tell"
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

fn ref_push_pressed() -> RepoTab {
    let mut tab = RepoTab::default();
    tab.ref_push_asked(Some(OURS));
    tab
}

/// Every ref row push answers as `Push`; read by op name, a fetch landing
/// beside the refusal could pass for its answer. Both orders, because
/// either could be the one a reader by place gets wrong.
#[test]
fn a_ref_rows_push_keeps_its_refusal_when_a_fetch_answers_beside_it() {
    for fetch_first in [false, true] {
        let mut tab = ref_push_pressed();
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
            panic!("the press's refusal alone (fetch first: {fetch_first}): {refusals:?}")
        };
        assert_eq!(
            answer.report.as_ref().expect("a report").kind,
            "delete-rule"
        );
        // Left over is the fetch, which landed.
        assert_eq!(leftovers(&tab), [told(K::Fetch, true)]);
    }
}

/// A ref row's press takes one answer: the same id answering again, its
/// press over, is nobody's — left over for what it is, and told once.
#[test]
fn a_ref_rows_push_answered_again_is_nobodys() {
    let mut tab = ref_push_pressed();
    tab.hear(vec![answered(OURS, K::Push, "refused")]);
    assert!(tab.leftover_answers().is_empty(), "the press's own");

    tab.ref_push_asked(Some(SOMEBODY_ELSE));
    tab.hear(vec![answered(OURS, K::Push, "refused")]);
    assert_eq!(
        leftovers(&tab),
        [told(K::Push, false)],
        "the press that answered is over"
    );
    assert_eq!(tab.refusals().len(), 1);
}

/// Two remote deletes out at once, both answered in one notify: each is
/// its press's, the refusal of one told beside the landing of the other.
#[test]
fn every_ref_rows_answer_in_a_notify_is_its_press() {
    let mut tab = ref_push_pressed();
    tab.ref_push_asked(Some(SOMEBODY_ELSE));
    tab.hear(vec![
        answered(SOMEBODY_ELSE, K::Push, ""),
        answered(OURS, K::Push, "refused"),
    ]);
    assert!(
        tab.leftover_answers().is_empty(),
        "both presses' own answers"
    );
    assert_eq!(
        tab.refusals()
            .iter()
            .map(|refusal| refusal.error.as_str())
            .collect::<Vec<_>>(),
        ["refused"]
    );
}
