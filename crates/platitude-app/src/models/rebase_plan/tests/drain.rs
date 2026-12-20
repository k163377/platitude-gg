//! What a preview's refusal leaves behind — the name the page picks its
//! two lines from, and the shut plan underneath it (`drain::refused`) —
//! and what the refs moving under an open plan bring to it.

use super::super::{RebasePlanModel, refusal_kind};
use crate::hub::PlanMsg;
use platitude_core::rebase_plan::{PlanPreview, PlanRefusal, PlanRow};

/// A model waiting on one click's answer — the only state a refusal is
/// taken in (`qobject::open`).
fn asking(from: &str) -> RebasePlanModel {
    RebasePlanModel {
        loading: true,
        asked_from: from.to_string(),
        ..RebasePlanModel::default()
    }
}

/// Each refusal's name, and the plan left shut — which the model must
/// hold: a window that opened a plan and put it away frames exactly like
/// one that never opened it.
#[test]
fn every_refused_preview_reaches_the_page_under_its_own_name() {
    let named = [
        (PlanRefusal::AcrossMerge, "across-merge"),
        (PlanRefusal::OffBranch, "off-branch"),
        (PlanRefusal::UnfetchedBase, "unfetched-base"),
    ];
    for (refusal, name) in named {
        let mut model = asking("9f4a21c0");
        assert_eq!(model.refused("9f4a21c0", refusal), Some(name));
        assert!(!model.active, "{name}: no plan opened");
        assert!(!model.loading, "{name}: and none is still coming");
        assert!(model.steps.is_empty(), "{name}: with no rows behind it");
    }
}

/// A bar for a stale click would be about a commit the reader moved on
/// from (`crate::hub::tests::plan` holds the delivery orders that make one).
#[test]
fn a_refusal_for_another_click_raises_nothing() {
    let mut model = asking("deep");
    assert_eq!(model.refused("shallow", PlanRefusal::AcrossMerge), None);
    assert!(model.loading, "the click that is waiting is still waiting");

    // Nor is a standing plan taken down by an answer nobody awaits.
    let mut settled = RebasePlanModel {
        active: true,
        ..RebasePlanModel::default()
    };
    assert_eq!(settled.refused("deep", PlanRefusal::OffBranch), None);
    assert!(settled.active);
}

/// A plan standing on `upstream`, none of it pushed and `base` on its
/// base.
fn standing(upstream: &str) -> RebasePlanModel {
    RebasePlanModel {
        active: true,
        onto_oid: upstream.to_string(),
        onto_ref: "base".to_string(),
        ..RebasePlanModel::default()
    }
}

/// Either of the two facts moving is something to draw; the same two again
/// are not.
#[test]
fn the_refs_moving_under_a_plan_reach_its_count_and_its_name() {
    let mut model = standing("0aa1");
    assert!(
        model.refs_checked("0aa1", 0, "renamed".to_string()),
        "the branch on the base changed while the count stood"
    );
    assert_eq!(model.onto_ref, "renamed");
    assert!(
        model.refs_checked("0aa1", 2, String::new()),
        "pushed, and the branch is gone: the id is what is left to say"
    );
    assert_eq!((model.pushed_count, model.onto_ref.as_str()), (2, ""));
    assert!(!model.refs_checked("0aa1", 2, String::new()));
}

/// A preview of one commit, `from`, onto `upstream`.
fn preview(from: &str, upstream: &str) -> PlanPreview {
    PlanPreview {
        from: from.to_string(),
        upstream: upstream.to_string(),
        root: false,
        published: 0,
        rows: vec![PlanRow {
            oid: from.to_string(),
            ..PlanRow::default()
        }],
        onto: None,
        onto_ref: "base".to_string(),
    }
}

/// Refs that move while the preview is being read may have moved after it
/// read them: what they say is asked again as the plan stands, on the base
/// the preview brought. One they left alone is asked nothing.
#[test]
fn refs_that_move_under_the_previews_read_are_asked_about_as_the_plan_stands() {
    let mut model = asking("9f4a21c0");
    model.refs_moved();
    assert!(model.refs_owed, "no base to ask about yet");
    model.take(PlanMsg::Loaded {
        preview: preview("9f4a21c0", "0aa1"),
    });
    assert!(model.active && !model.refs_owed, "asked as it stands");

    let mut left_alone = asking("9f4a21c0");
    left_alone.take(PlanMsg::Loaded {
        preview: preview("9f4a21c0", "0aa1"),
    });
    assert_eq!(left_alone.refs_to_ask(), None);
    left_alone.refs_owed = true;
    assert_eq!(left_alone.refs_to_ask().as_deref(), Some("0aa1"));
}

/// A plan read to replace the one on screen is owed the same: the one
/// standing is asked about at once, which says nothing of the base its
/// replacement brings.
#[test]
fn refs_that_move_under_a_replacing_read_are_asked_about_for_both_plans() {
    let mut model = RebasePlanModel {
        loading: true,
        asked_from: "9f4a21c0".to_string(),
        ..standing("0aa1")
    };
    model.refs_owed = true;
    assert_eq!(model.refs_to_ask().as_deref(), Some("0aa1"), "on screen");
    assert!(model.refs_owed, "the plan on its way is owed the ask too");
    model.take(PlanMsg::Loaded {
        preview: preview("9f4a21c0", "0bb2"),
    });
    assert_eq!(model.onto_oid, "0bb2");
    assert!(!model.refs_owed, "asked as it stands");
}

#[test]
fn an_answer_about_another_plans_refs_is_dropped() {
    let mut model = standing("0aa1");
    assert!(!model.refs_checked("0bb2", 2, String::new()));
    assert_eq!((model.pushed_count, model.onto_ref.as_str()), (0, "base"));

    // Put away since: what it held of the base is no plan's.
    model.active = false;
    assert!(!model.refs_checked("0aa1", 2, String::new()));
    assert_eq!(model.pushed_count, 0);
}

/// The row menu's spelling of the same three is held by
/// `repo_tab::tests::drain_report::the_plan_door_names_the_same_refused_history_the_same_way`.
#[test]
fn no_two_refusals_reach_the_page_under_one_name() {
    let all = [
        refusal_kind(PlanRefusal::AcrossMerge),
        refusal_kind(PlanRefusal::OffBranch),
        refusal_kind(PlanRefusal::UnfetchedBase),
    ];
    for (at, name) in all.iter().enumerate() {
        assert!(!name.is_empty(), "every refusal is owed a name");
        assert!(
            !all[..at].contains(name),
            "`{name}` is two refusals' name, and the page has one sentence for it"
        );
    }
}
