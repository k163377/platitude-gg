//! What a verb's run has to have read true at its picture, beside what it
//! says.

use super::row::{Arg, Typed};

/// The claims a verb's run has to have read true at its app picture
/// (`Awaited.claim` / `pictured`): the state it completed on, read again
/// at the picture. Keyed like the judgment rows; a verb absent here owes
/// only the window's own claim, which every run makes.
const CLAIMS: &[(&str, Arg, &[&str])] = &[
    // The card back after the dismissal and the tremor (`back`, the plain
    // form and the `row-late` diagnostic).
    (
        "card-latch",
        Arg::OneOf(&["", "back", "back:row-late"]),
        &["card_latch"],
    ),
    // The worktree row gone with the status the write asked for.
    (
        "rebase-plan-run",
        Arg::OneOf(&["", "drawn", "away", "chosen"]),
        &["rebase_plan_ran"],
    ),
    // The commit's landing: the tree emptied, the WIP face left and HEAD's
    // row — as the write left it — selected, whichever of the answer and
    // the status drained first; files left keep the face.
    ("commit", Arg::Starts(""), &["landed_on_head"]),
    ("amend", Arg::Starts(""), &["landed_on_head"]),
    ("commit-typing", Arg::Starts(""), &["landed_on_head"]),
    // The panel drawn for the width and page it was measured over, and the
    // four buttons' shape over the fetch's answer: the opening fetch lands
    // after the panel does, and would redraw it under the picture.
    ("ops-panel", Arg::Starts(""), &["ops_panel"]),
    ("band-actions", Arg::Starts(""), &["band_actions"]),
    ("band-actions-none", Arg::Starts(""), &["band_actions"]),
    ("band-actions-fold", Arg::Starts(""), &["band_actions"]),
    ("band-actions-alert", Arg::Starts(""), &["band_actions"]),
    ("band-actions-stopped", Arg::Starts(""), &["band_actions"]),
];

/// The claims `run` owes at its app picture.
pub(in crate::verify) fn claims_for(run: &Typed) -> &'static [&'static str] {
    CLAIMS
        .iter()
        .find(|(name, when, _)| *name == run.verb && when.answers(run))
        .map_or(&[], |(_, _, names)| *names)
}

/// Every verb the claims table names, for the check that each is one the
/// harness answers (`verify::coverage`).
pub(crate) fn verbs_with_claims() -> impl Iterator<Item = &'static str> {
    CLAIMS.iter().map(|(name, _, _)| *name)
}
