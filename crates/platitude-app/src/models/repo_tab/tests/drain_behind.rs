//! A write that landed and then failed on something behind the landing
//! (`TabMsg::WriteFailedBehind`), as the tab takes its answer: a refusal to
//! tell, and a landing to whatever goes by what stands now.

use super::super::*;
use super::drain::last_meaning;
use super::drain_inputs::{OURS, answered, reported, started};
use platitude_core::OperationKind as K;

/// A move that landed and then failed on something behind it — its hook's no,
/// work left in the stash — is a refusal to tell and a moved HEAD to the page:
/// the diff over the tree it rewrote is as stale, and what it put on its way
/// to the screen is on its way. Its own alone: the next one's refusal left
/// HEAD where it was.
#[test]
fn a_move_that_failed_behind_its_landing_moved_head_all_the_same() {
    let mut tab = RepoTab::default();
    let no = "the hook says no";
    tab.hear(vec![
        started(OURS, K::Checkout),
        TabMsg::WriteFailedBehind,
        answered(OURS, K::Checkout, no),
    ]);
    let meaning = last_meaning(&tab);
    assert!(!meaning.answer.landed);
    assert!(meaning.moved_head);
    assert!(!meaning.move_refused);
    assert_eq!(tab.refusals().len(), 1, "told as it failed");

    tab.hear(vec![
        started(OURS, K::Checkout),
        answered(OURS, K::Checkout, "fatal: invalid reference"),
    ]);
    let meaning = last_meaning(&tab);
    assert!(!meaning.moved_head);
    assert!(meaning.move_refused);
}

/// The open discard log reads again behind a write that may have taken a
/// name a restore was to go under — the branch a move made stands, whatever
/// failed behind it, as the one git kept for a worktree over its hook's no
/// does.
#[test]
fn a_name_taken_by_a_write_that_failed_behind_itself_is_taken() {
    let reads = |kind: K, behind: bool, report| {
        let mut tab = RepoTab::default();
        let landed = behind.then_some(TabMsg::WriteFailedBehind);
        tab.hear(
            std::iter::once(started(OURS, kind))
                .chain(landed)
                .chain([reported(OURS, kind, "the hook says no", report)])
                .collect(),
        );
        tab.discard_seq
    };
    assert_eq!(reads(K::Checkout, true, None), 1);
    assert_eq!(reads(K::Checkout, false, None), 0, "refused");
    let kept = platitude_core::WriteReport::about(
        platitude_core::report::ReportKind::WorktreeHookFailed,
        "topic",
    );
    assert_eq!(reads(K::Worktree, false, Some(kept)), 1);
    assert_eq!(reads(K::Worktree, false, None), 0, "refused");
}
