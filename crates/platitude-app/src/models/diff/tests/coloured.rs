//! The cases for the colours laid over the rows. They come behind the rows
//! (`DiffMsg::Coloured`), and the reader goes between one column and two
//! whenever they like, so either may come first.

use std::sync::Arc;

use platitude_core::details::DiffTarget;
use platitude_core::parse::diff::{FilePatch, parse_patch};

use super::super::DiffModel;
use crate::encode::diff_key;
use crate::hub::DiffMsg;

/// One line changed in place: both sides on one row of two columns.
const ONE_CHANGE: &str = "\
diff --git a/steps.rs b/steps.rs
--- a/steps.rs
+++ b/steps.rs
@@ -1,3 +1,3 @@
 fn main() {
-    let old = 1;
+    let new = 2;
 }
";

fn target() -> DiffTarget {
    DiffTarget::Unstaged {
        path: "steps.rs".to_string(),
    }
}

fn patches() -> Vec<FilePatch> {
    parse_patch(ONE_CHANGE.as_bytes())
}

/// `msg` as the pane's feed brings it.
fn hear(model: &mut DiffModel, msg: DiffMsg) {
    model.feed.as_ref().expect("a pane on its feed").push(msg);
    model.drain();
}

/// The file open in one column or two, its rows read and its colours still
/// to come.
fn uncoloured(split: bool) -> DiffModel {
    let mut model = DiffModel {
        feed: Some(Arc::default()),
        current_key: diff_key(&target()),
        split,
        ..DiffModel::default()
    };
    hear(
        &mut model,
        DiffMsg::Loaded {
            target: target(),
            asked: 0,
            patches: Arc::new(patches()),
            preview: None,
            fingerprint: 0,
            endings: None,
            marks: Arc::default(),
            embedded: None,
        },
    );
    model
}

fn colours_come(model: &mut DiffModel) {
    hear(
        model,
        DiffMsg::Coloured {
            target: target(),
            colors: platitude_core::highlight::colors(&patches(), None),
            settled: true,
        },
    );
}

/// What the two columns say, line by line: the left one, then the right.
fn columns(model: &DiffModel) -> (Vec<String>, Vec<String>) {
    let lines = model.lines.iter().filter(|row| row.kind != "hunk");
    lines
        .map(|row| (row.text.clone(), row.pair_text.clone()))
        .unzip()
}

/// The same lines as one column draws them once coloured: the old side's,
/// then the new side's.
fn coloured_sides() -> (Vec<String>, Vec<String>) {
    let mut model = uncoloured(false);
    colours_come(&mut model);
    let without = |other: &str| -> Vec<String> {
        let lines = model.lines.iter();
        lines
            .filter(|row| row.kind != "hunk" && row.kind != other)
            .map(|row| row.text.clone())
            .collect()
    };
    let (old, new) = (without("add"), without("del"));
    for changed in [&old[1], &new[1]] {
        assert!(changed.contains("<font color="), "no colour in {changed}");
    }
    (old, new)
}

#[test]
fn the_colours_landing_on_two_columns_are_laid_over_both() {
    let mut model = uncoloured(true);
    let (left, right) = columns(&model);
    assert!(
        left.iter()
            .chain(&right)
            .all(|line| !line.contains("<font")),
        "the rows come first"
    );
    colours_come(&mut model);
    assert_eq!(columns(&model), coloured_sides());
}

#[test]
fn two_columns_laid_after_the_colours_wear_them_on_both() {
    let mut model = uncoloured(false);
    colours_come(&mut model);
    model.relay_rows(true);
    assert_eq!(columns(&model), coloured_sides());
}
