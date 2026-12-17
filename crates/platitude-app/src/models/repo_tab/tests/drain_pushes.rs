//! What the toolbar's push answers leave the properties QML reads saying
//! (`drain::settle_write`): each push handed back to the press that sent
//! it with its branch and words, and acted on for its kind all the same.

use super::super::*;
use super::drain::{answered_as, last_meaning, meanings};
use super::drain_inputs::{OURS, SOMEBODY_ELSE, answered, no_answer, reported};
use platitude_core::OperationKind as K;

pub(super) fn push_pressed() -> RepoTab {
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
pub(super) fn pushes(tab: &RepoTab) -> Vec<(String, bool)> {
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
