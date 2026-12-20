//! The cases for `selection`.

use std::sync::Arc;

use platitude_core::parse::diff::{FilePatch, parse_patch};

use super::super::{DiffModel, LayoutPosition, LineSpan, SourcePosition, Washed};
use crate::encode::Optional;

/// The two positions the way the slots build them, from the signed values
/// QML hands.
fn source(row: i32, byte: i32) -> SourcePosition {
    SourcePosition::new(row, byte).unwrap()
}

fn layout(row: i32, utf16: i32) -> LayoutPosition {
    LayoutPosition::new(row, utf16).unwrap()
}

/// One side's wash the way the tests read it: `""` for none, `*` for
/// the whole line, and the runs as `from:len,…` for a cut one.
fn said(sel: &Optional<Washed>) -> String {
    match sel.as_ref() {
        None => String::new(),
        Some(w) if w.whole => "*".to_string(),
        Some(w) => w
            .runs
            .iter()
            .map(|r| format!("{}:{}", r.from, r.len))
            .collect::<Vec<_>>()
            .join(","),
    }
}

/// So the tabs these cases turn on are visible in their source.
const TAB: &str = "\t";

/// The rows laid out by hand (`rows::line_items`) — no QObject side here.
pub(super) fn model(patch: &str, coloured: bool) -> DiffModel {
    laid_out(parse_patch(patch.as_bytes()), coloured)
}

fn laid_out(patches: Vec<FilePatch>, coloured: bool) -> DiffModel {
    let colors = if coloured {
        platitude_core::highlight::colors(&patches, None)
    } else {
        Default::default()
    };
    DiffModel {
        lines: super::super::rows::line_items(&patches, true, &colors, None, false, None, None),
        shown: Some(Arc::new(patches)),
        ..DiffModel::default()
    }
}

/// hunk / ctx / del / add / ctx on rows 0..4.
fn one_change() -> DiffModel {
    model(
        "\
--- a/f
+++ b/f
@@ -1,3 +1,3 @@
 fn main() {
-    let a = 1;
+    let a = 2;
 }
",
        false,
    )
}

#[test]
fn a_drag_over_the_lot_takes_the_new_side_and_leaves_the_old_one() {
    let mut model = one_change();
    model.start_select(0, source(1, 0));
    model.drag_select(0, source(4, 1));
    assert_eq!(model.copied_new(), "fn main() {\n    let a = 2;\n}");
    assert_eq!(model.copied_removed(), "    let a = 1;");
    assert!(model.sel_has_new);
    assert_eq!(model.sel_removed, 1);
}

#[test]
fn only_the_rows_the_copy_takes_are_washed() {
    let mut model = one_change();
    model.start_select(0, source(0, 0));
    model.drag_select(0, source(4, 1));
    let washed: Vec<String> = model.lines.iter().map(|row| said(&row.sel)).collect();
    // The heading and the removed line stay bare; the rest is whole.
    assert_eq!(washed, vec!["", "*", "", "*", "*"]);
}

#[test]
fn the_two_ends_are_cut_and_the_rows_between_them_are_not() {
    let mut model = one_change();
    model.start_select(0, source(1, 3));
    model.drag_select(0, source(3, 7));
    assert_eq!(model.copied_new(), "main() {\n    let");
    assert_eq!(said(&model.lines[3].sel), "0:7");
}

#[test]
fn a_drag_made_upwards_reads_the_same_as_one_made_down() {
    let mut down = one_change();
    down.start_select(0, source(1, 3));
    down.drag_select(0, source(3, 7));
    let mut up = one_change();
    up.start_select(0, source(3, 7));
    up.drag_select(0, source(1, 3));
    assert_eq!(up.copied_new(), down.copied_new());
}

#[test]
fn one_removed_row_taken_whole_offers_the_old_line_and_nothing_new() {
    let mut model = one_change();
    model.select_whole_row(0, 2);
    assert!(!model.sel_has_new);
    assert_eq!(model.sel_removed, 1);
    assert_eq!(model.copied_removed(), "    let a = 1;");
    assert!(model.copied_new().is_empty());
    assert!(model.lines[2].sel.is_none(), "a removed line is not washed");
}

#[test]
fn a_press_with_no_drag_behind_it_copies_nothing() {
    let mut model = one_change();
    model.start_select(0, source(1, 4));
    assert!(!model.sel_has_new);
    assert!(model.copied_new().is_empty());
    assert_eq!(model.line_span(), None, "and links no line");
}

#[test]
fn a_selection_says_which_places_it_holds() {
    let mut model = one_change();
    model.start_select(0, source(1, 2));
    model.drag_select(0, source(3, 4));
    assert!(
        model.holds(0, source(1, 2))
            && model.holds(0, source(2, 0))
            && model.holds(0, source(3, 4))
    );
    assert!(!model.holds(0, source(1, 1)));
    assert!(!model.holds(0, source(3, 5)));
    assert!(!model.holds(0, source(4, 0)));
}

#[test]
fn the_rows_going_take_the_selection_with_them() {
    // What a re-read does before it swaps the rows.
    let mut model = one_change();
    model.start_select(0, source(1, 0));
    model.drag_select(0, source(4, 1));
    model.forget_selection();
    assert_eq!(model.selection, None);
    assert!(!model.sel_has_new);
    assert_eq!(model.sel_removed, 0);
    assert!(model.copied_new().is_empty());
    assert!(model.copied_removed().is_empty());
    assert!(!model.holds(0, source(1, 0)));
}

#[test]
fn a_copy_of_a_coloured_row_still_pastes_the_file_s_own_tabs() {
    // The trap in `selection`'s module doc: tabs spelled as `&nbsp;` on
    // screen.
    let mut model = model(
        &format!(
            "\
diff --git a/src/a.rs b/src/a.rs
--- a/src/a.rs
+++ b/src/a.rs
@@ -1,3 +1,3 @@
 fn main() {{
-{TAB}let a = 1;
+{TAB}let a = 2;
 }}
"
        ),
        true,
    );
    assert!(
        model.lines[3].text.starts_with("<font"),
        "the row under test wears the theme's colours"
    );
    assert!(!model.lines[3].text.contains(TAB), "and its tab is spelled");
    model.select_whole_row(0, 3);
    assert_eq!(model.copied_new(), format!("{TAB}let a = 2;"));
    model.select_whole_row(0, 2);
    assert_eq!(model.copied_removed(), format!("{TAB}let a = 1;"));
}

#[test]
fn a_place_along_a_row_comes_back_as_a_byte_of_its_line() {
    // The row spells the tab as the four spaces to its stop, so places
    // 0..4 are byte 0 and the line's other bytes start after them.
    let model = model(
        &format!(
            "\
--- a/f
+++ b/f
@@ -1,3 +1,3 @@
 fn main() {{
-{TAB}let a = 1;
+{TAB}let a = 2;
 }}
"
        ),
        false,
    );
    assert_eq!(model.byte_at(0, layout(3, 0)), 0);
    assert_eq!(model.byte_at(0, layout(3, 4)), 1);
    assert_eq!(model.byte_at(0, layout(3, 5)), 2);
    // Past the end is the end — a press right of the last character.
    assert_eq!(model.byte_at(0, layout(3, 9999)), 11);
    // A heading and a missing row answer 0.
    assert_eq!(model.byte_at(0, layout(0, 4)), 0);
    assert_eq!(model.byte_at(0, layout(99, 4)), 0);
}

#[test]
fn a_wash_on_a_wide_line_names_places_and_not_columns() {
    // 日 is one place and two columns; runs count places, since only the
    // row's layout turns a place into an x.
    let mut model = model(
        "\
--- a/f
+++ b/f
@@ -1,1 +1,1 @@
-日本語 kept
+日本語 torn
",
        false,
    );
    model.start_select(0, source(2, 10));
    model.drag_select(0, source(2, 14));
    assert_eq!(said(&model.lines[2].sel), "4:4");
    assert_eq!(model.copied_new(), "torn");
}

/// hunk / add / add on rows 0..2. Row 1 spells its tab as four places, a
/// kanji as one and the astral glyph as two: places 4, 5, 6, 8 and 9 are
/// bytes 1, 4, 7, 11 and 12.
fn tab_kanji_astral() -> DiffModel {
    model(
        &format!(
            "\
--- a/f
+++ b/f
@@ -0,0 +1,2 @@
+{TAB}日本😀x
+ab
"
        ),
        false,
    )
}

#[test]
fn a_place_read_off_the_layout_is_the_byte_it_stands_at() {
    let model = tab_kanji_astral();
    let byte = |place| model.byte_at(0, layout(1, place));
    assert_eq!(
        [byte(4), byte(5), byte(6), byte(8), byte(9)],
        [1, 4, 7, 11, 12]
    );
    // Inside one character's spelling the nearer end wins, ties right.
    assert_eq!(byte(1), 0, "a quarter into the tab");
    assert_eq!(byte(2), 1, "half way through the tab");
    assert_eq!(byte(7), 11, "between the astral glyph's two units");
}

#[test]
fn a_drag_between_two_places_copies_what_lies_between_them() {
    let mut down = tab_kanji_astral();
    let from = down.byte_at(0, layout(1, 5));
    let to = down.byte_at(0, layout(1, 8));
    down.start_select(0, source(1, from));
    down.drag_select(0, source(1, to));
    assert_eq!(down.copied_new(), "本😀");
    let mut up = tab_kanji_astral();
    up.start_select(0, source(1, to));
    up.drag_select(0, source(1, from));
    assert_eq!(up.copied_new(), "本😀", "dragged the other way");
    // Onto the next row, and past the end of it.
    let below = down.byte_at(0, layout(2, 1));
    down.drag_select(0, source(2, below));
    assert_eq!(down.copied_new(), "本😀x\na");
    let past = down.byte_at(0, layout(2, 99));
    down.drag_select(0, source(2, past));
    assert_eq!(down.copied_new(), "本😀x\nab");
}

#[test]
fn a_drag_with_nothing_selected_starts_where_it_is() {
    let mut model = tab_kanji_astral();
    assert!(model.drag_select(0, source(1, 4)));
    assert!(model.selection.is_some());
    assert!(model.copied_new().is_empty(), "it holds nothing yet");
    model.drag_select(0, source(1, 7));
    assert_eq!(model.copied_new(), "本");
}

#[test]
fn a_drag_that_stays_on_one_place_moves_nothing() {
    let mut model = tab_kanji_astral();
    model.start_select(0, source(1, 4));
    assert!(model.drag_select(0, source(1, 7)));
    assert!(!model.drag_select(0, source(1, 7)), "the same place again");
    assert!(model.drag_select(0, source(1, 11)));
    assert_eq!(model.copied_new(), "本😀");
    assert!(model.drop_selection());
    assert!(!model.drop_selection(), "nothing is selected twice over");
}

/// The moving end as `(side, row, place)`, or nothing.
fn end_of(model: &DiffModel) -> Option<(i32, i32, i32)> {
    model
        .moving_end()
        .as_ref()
        .map(|end| (end.side, end.row, end.place))
}

#[test]
fn the_moving_end_follows_the_hand_in_the_places_its_row_spells() {
    // Row 3 spells its tab as the four spaces to the stop, so its byte 3
    // (after `\tle`) is place 6.
    let mut model = model(
        &format!(
            "\
--- a/f
+++ b/f
@@ -1,3 +1,3 @@
 fn main() {{
-{TAB}let a = 1;
+{TAB}let a = 2;
 }}
"
        ),
        false,
    );
    assert_eq!(end_of(&model), None, "nothing selected, no end");
    model.start_select(0, source(1, 2));
    model.drag_select(0, source(3, 3));
    assert_eq!(
        end_of(&model),
        Some((0, 3, 6)),
        "dragged down: the lower end"
    );
    model.drag_select(0, source(1, 0));
    assert_eq!(
        end_of(&model),
        Some((0, 1, 0)),
        "back up past the start: the end the hand carried"
    );
    model.select_whole_row(0, 3);
    assert_eq!(
        end_of(&model),
        Some((0, 3, 14)),
        "a whole row ends at the line's end"
    );
    model.drop_selection();
    assert_eq!(end_of(&model), None);
}

// ---- the same text read side by side ----------------------------------

/// The rows laid out side by side (`encode::pair_rows`), coloured — a
/// fence is the highlighter's to say (`highlight::LineColors.fence`).
pub(super) fn split_model(patch: &str) -> DiffModel {
    let patches = parse_patch(patch.as_bytes());
    let colors = platitude_core::highlight::colors(&patches, None);
    DiffModel {
        split: true,
        lines: super::super::rows::line_items(&patches, true, &colors, None, true, None, None),
        shown: Some(Arc::new(patches)),
        ..DiffModel::default()
    }
}

/// hunk / ctx / del+add / ctx on rows 0..3, the change read across row 2.
fn one_change_split() -> DiffModel {
    split_model(
        "\
--- a/f
+++ b/f
@@ -1,3 +1,3 @@
 fn main() {
-    let a = 1;
+    let a = 2;
 }
",
    )
}

/// What every row wears, on each side.
fn washes(model: &DiffModel) -> (Vec<String>, Vec<String>) {
    (
        model.lines.iter().map(|row| said(&row.sel)).collect(),
        model.lines.iter().map(|row| said(&row.pair_sel)).collect(),
    )
}

/// The two sides as a test spells them, in [`washes`]'s own shape.
fn sides(own: &[&str], pair: &[&str]) -> (Vec<String>, Vec<String>) {
    (
        own.iter().map(|s| s.to_string()).collect(),
        pair.iter().map(|s| s.to_string()).collect(),
    )
}

#[test]
fn a_drag_down_the_old_column_takes_the_old_file() {
    // The old column copies the old file, so `Copy removed lines` has
    // nothing left to offer.
    let mut model = one_change_split();
    model.start_select(0, source(1, 0));
    model.drag_select(0, source(3, 1));
    assert_eq!(model.copied_new(), "fn main() {\n    let a = 1;\n}");
    assert!(model.sel_has_new);
    assert_eq!(model.sel_removed, 0);
    assert!(model.copied_removed().is_empty());
    assert_eq!(
        washes(&model),
        sides(&["", "*", "*", "*"], &["", "", "", ""])
    );
}

#[test]
fn a_drag_down_the_new_column_takes_the_new_file_and_offers_the_removed_line_across() {
    let mut model = one_change_split();
    model.start_select(1, source(1, 0));
    model.drag_select(1, source(3, 1));
    assert_eq!(model.copied_new(), "fn main() {\n    let a = 2;\n}");
    // The removed line across from the added one is offered, whole.
    assert_eq!(model.sel_removed, 1);
    assert_eq!(model.copied_removed(), "    let a = 1;");
    assert_eq!(
        washes(&model),
        sides(&["", "", "", ""], &["", "*", "*", "*"])
    );
}

#[test]
fn a_press_in_the_other_column_moves_the_whole_wash_across() {
    // The rows inside both selections are the ones that change column,
    // so the ends are not enough to revisit.
    let mut model = one_change_split();
    model.start_select(0, source(1, 0));
    model.drag_select(0, source(3, 1));
    model.start_select(1, source(2, 0));
    model.drag_select(1, source(2, 3));
    assert_eq!(
        washes(&model),
        sides(&["", "", "", ""], &["", "", "0:3", ""])
    );
    assert_eq!(model.copied_new(), "   ");
}

#[test]
fn a_selection_is_of_one_column() {
    let mut model = one_change_split();
    model.start_select(1, source(1, 3));
    model.drag_select(1, source(3, 1));
    assert!(model.holds(1, source(2, 0)));
    assert!(
        !model.holds(0, source(2, 0)),
        "the same row in the other column is outside it"
    );
    // A drag that wandered into the other column stays in its own.
    model.drag_select(0, source(3, 0));
    assert!(
        model.holds(1, source(2, 0)),
        "still of the column it began in"
    );
    assert!(!model.holds(0, source(2, 0)));
    assert_eq!(model.copied_new(), "main() {\n    let a = 2;\n");
}

#[test]
fn a_place_on_the_right_side_is_a_byte_of_the_line_on_the_right() {
    let model = one_change_split();
    // Row 2 holds `    let a = 1;` on the left and `    let a = 2;` on
    // the right; place 12 is the digit of each.
    assert_eq!(model.byte_at(0, layout(2, 12)), 12);
    assert_eq!(model.byte_at(1, layout(2, 12)), 12);
    assert_eq!(model.source_line(0, 2), Some("    let a = 1;"));
    assert_eq!(model.source_line(1, 2), Some("    let a = 2;"));
    // A context row is the same line on both sides; a heading is none.
    assert_eq!(model.source_line(1, 1), model.source_line(0, 1));
    assert_eq!(model.source_line(1, 0), None);
}

/// Which line of the patches each column of a row draws
/// (`DiffLineItem::location`): a side names one only where it holds one —
/// no heading does, nor an empty seat, nor the right of a row read as one
/// column.
#[test]
fn a_row_names_a_line_only_on_the_sides_that_hold_one() {
    use platitude_core::parse::diff::DiffLineLocation;

    use super::super::RIGHT;

    // Two removed against one added, then another file's added line with
    // nothing across from it.
    const PATCH: &str = "\
diff --git a/f b/f
--- a/f
+++ b/f
@@ -1,3 +1,2 @@
-one
-two
+uno
 same
diff --git a/g b/g
--- a/g
+++ b/g
@@ -1,1 +1,2 @@
 kept
+new
";
    let at = |patch, hunk, line| Some(DiffLineLocation { patch, hunk, line });
    let sides = |model: &DiffModel| -> Vec<_> {
        let patches = model.laid_patches().expect("a read");
        model
            .lines
            .iter()
            .map(|row| (row.location(0, patches), row.location(RIGHT, patches)))
            .collect()
    };
    assert_eq!(
        sides(&split_model(PATCH)),
        [
            (None, None),
            (at(0, 0, 0), at(0, 0, 2)),
            (at(0, 0, 1), None),
            (at(0, 0, 3), at(0, 0, 3)),
            (None, None),
            (at(1, 0, 0), at(1, 0, 0)),
            (None, at(1, 0, 1)),
        ],
        "heading, one|uno, two|seat, same, heading, kept, seat|new"
    );
    assert_eq!(
        sides(&model(PATCH, false)),
        [
            (None, None),
            (at(0, 0, 0), None),
            (at(0, 0, 1), None),
            (at(0, 0, 2), None),
            (at(0, 0, 3), None),
            (None, None),
            (at(1, 0, 0), None),
            (at(1, 0, 1), None),
        ],
        "one column: every line a row of its own, nothing on the right"
    );
}

#[test]
fn the_same_place_is_a_byte_of_each_side_s_own_line() {
    // Row 1 holds `x\t日` on the left, whose tab stands at column 1 and
    // spells three places, and `\t日本😀x` on the right: place 5 is just
    // past the kanji on both, at byte 5 on the left and 4 on the right.
    let mut model = split_model(&format!(
        "\
--- a/f
+++ b/f
@@ -1,1 +1,1 @@
-x{TAB}日
+{TAB}日本😀x
"
    ));
    assert_eq!(model.byte_at(0, layout(1, 5)), 5);
    assert_eq!(model.byte_at(1, layout(1, 5)), 4);
    let from = model.byte_at(0, layout(1, 1));
    model.start_select(0, source(1, from));
    model.drag_select(0, source(1, model.byte_at(0, layout(1, 5))));
    assert_eq!(model.copied_new(), "\t日", "the old column's line");
    let from = model.byte_at(1, layout(1, 4));
    model.start_select(1, source(1, from));
    model.drag_select(1, source(1, model.byte_at(1, layout(1, 9))));
    assert_eq!(model.copied_new(), "日本😀x", "the new column's line");
}

#[test]
fn an_empty_seat_takes_nothing_and_breaks_nothing() {
    // Two removed against one added: row 1 is the pair, row 2 a removed
    // line with an empty seat across. A drag down the new column over the
    // seat copies the lines either side of it.
    let mut model = split_model(
        "\
--- a/f
+++ b/f
@@ -1,3 +1,2 @@
-one
-two
+uno
 same
",
    );
    model.start_select(1, source(1, 0));
    model.drag_select(1, source(3, 4));
    assert_eq!(model.copied_new(), "uno\nsame");
    assert_eq!(model.sel_removed, 2);
    assert_eq!(model.copied_removed(), "one\ntwo");
    assert_eq!(washes(&model).1, vec!["", "*", "", "*"]);
    assert_eq!(
        model.byte_at(1, layout(2, 3)),
        0,
        "the seat has no line to be a byte of"
    );
}

#[test]
fn the_marks_spell_each_side_s_facts() {
    // A conflict's combined diff read side by side: the fence and the
    // side it came from ride the row as the `own` and `pair` records of
    // its marks (`encode::Marks`), and the tally reads both.
    let model = split_model(
        "\
diff --cc f
index 1111111,2222222..0000000
--- a/f
+++ b/f
@@@ -1,3 -1,3 +1,5 @@@
  same
++<<<<<<< HEAD
 +ours
++=======
+ theirs
++>>>>>>> topic
",
    );
    let marks: Vec<super::super::super::super::encode::Marks> =
        model.lines.iter().map(|row| (*row.marks).clone()).collect();
    let context = &marks[1];
    assert!(
        !context.own.fence && context.own.side.is_empty(),
        "a context line carries nothing on its own side: {context:?}"
    );
    assert!(
        context
            .pair
            .as_ref()
            .is_some_and(|p| !p.fence && p.side.is_empty()),
        "nor on the other: {context:?}"
    );
    let pairs = || marks.iter().filter_map(|m| m.pair.as_ref());
    assert!(
        pairs().any(|p| p.fence),
        "a fence is on the new side: {marks:?}"
    );
    assert!(
        pairs().any(|p| p.side == "ours"),
        "our line is on the new side: {marks:?}"
    );
    assert!(
        pairs().any(|p| p.side == "theirs"),
        "their line is on the new side: {marks:?}"
    );
    assert_eq!(model.side_count("ours".into()), 1);
    assert_eq!(model.side_count("theirs".into()), 1);
}

// ---- the lines a link points at -----------------------------------------

/// The old file's lines 10–12 against the new file's 12–14, so a number
/// read off the wrong side is a different number: hunk / ctx / del / add /
/// ctx on rows 0..4, or hunk / ctx / del+add / ctx on rows 0..3 split.
const NUMBERED: &str = "\
--- a/f
+++ b/f
@@ -10,3 +12,3 @@
 fn main() {
-    let a = 1;
+    let a = 2;
 }
";

fn span(newer: bool, first: i32, last: i32) -> Option<LineSpan> {
    Some(LineSpan { newer, first, last })
}

#[test]
fn a_link_points_at_the_lines_the_copy_takes() {
    let mut model = model(NUMBERED, false);
    model.start_select(0, source(1, 0));
    model.drag_select(0, source(4, 1));
    assert_eq!(
        model.line_span(),
        span(true, 12, 14),
        "the new file's three lines"
    );
    model.select_whole_row(0, 2);
    assert_eq!(
        model.line_span(),
        span(false, 11, 11),
        "a removed line alone is the old file's"
    );
    model.select_whole_row(0, 0);
    assert_eq!(model.line_span(), None, "a heading is no line");
    model.drop_selection();
    assert_eq!(model.line_span(), None);
}

#[test]
fn a_link_from_a_split_diff_is_of_the_column_dragged_down() {
    let mut model = split_model(NUMBERED);
    model.start_select(0, source(1, 0));
    model.drag_select(0, source(3, 1));
    assert_eq!(
        model.line_span(),
        span(false, 10, 12),
        "the old column is the old file"
    );
    model.select_whole_row(1, 2);
    assert_eq!(
        model.line_span(),
        span(true, 13, 13),
        "the new column the new one"
    );
}

/// A drag that ends at the head of the next row, or starts at the end of
/// the row above, copies that line break and none of that line.
#[test]
fn a_row_the_selection_only_touches_the_edge_of_is_not_linked() {
    let mut model = model(NUMBERED, false);
    model.start_select(0, source(1, 0));
    model.drag_select(0, source(3, 0));
    assert_eq!(
        model.line_span(),
        span(true, 12, 12),
        "the added row only reached at its head"
    );
    model.start_select(0, source(2, 0));
    model.drag_select(0, source(3, 0));
    assert_eq!(
        model.line_span(),
        span(false, 11, 11),
        "with no line of the new file left, the removed one it reaches over"
    );
    model.start_select(0, source(1, 99));
    model.drag_select(0, source(4, 1));
    assert_eq!(
        model.line_span(),
        span(true, 13, 14),
        "the row above only reached at its end"
    );
}

/// The old file's lines 11 and 12 removed: hunk / ctx / del / del / ctx on
/// rows 0..4.
#[test]
fn removed_lines_alone_link_the_old_files_first_to_last() {
    let mut model = model(
        "\
--- a/f
+++ b/f
@@ -10,4 +20,2 @@
 fn main() {
-    let a = 1;
-    let b = 2;
 }
",
        false,
    );
    model.start_select(0, source(2, 0));
    model.drag_select(0, source(3, 99));
    assert_eq!(model.line_span(), span(false, 11, 12));
}

/// Two commits' patches of one file, one under the other: commit / hunk /
/// ctx / del / add / ctx on rows 0..5 as `NUMBERED` numbers them (the new
/// file's 12–14), and the same on rows 6..11 as 1–3.
#[test]
fn lines_of_several_commits_patches_are_no_range_of_a_file() {
    let mut stacked = parse_patch(NUMBERED.as_bytes());
    stacked.extend(parse_patch(
        NUMBERED
            .replace("@@ -10,3 +12,3 @@", "@@ -1,3 +1,3 @@")
            .as_bytes(),
    ));
    stacked[0].from_commit = "1234abcd edit it".into();
    stacked[1].from_commit = "5678ef90 edit it again".into();
    let mut model = laid_out(stacked, false);

    model.start_select(0, source(5, 0));
    model.drag_select(0, source(8, 1));
    assert_eq!(
        model.line_span(),
        None,
        "each commit numbers the file its own way"
    );
    model.drag_select(0, source(8, 0));
    assert_eq!(
        model.line_span(),
        span(true, 14, 14),
        "the second commit's line only reached at its head"
    );
    model.start_select(0, source(3, 0));
    model.drag_select(0, source(9, 0));
    assert_eq!(model.line_span(), None);
    model.start_select(0, source(8, 0));
    model.drag_select(0, source(11, 1));
    assert_eq!(
        model.line_span(),
        span(true, 1, 3),
        "one commit's lines are a range as that commit numbers them"
    );
}

// ---- a double-click takes a word (`take_word`) ---------------------------

/// What a double-click on place `at` of row `row` copies.
fn word_at(model: &mut DiffModel, side: i32, row: i32, at: i32) -> String {
    model.take_word(side, layout(row, at));
    model.copied_new()
}

#[test]
fn a_double_click_takes_the_word_under_the_pointer() {
    // Row 1 is `fn main() {`, row 3 `    let a = 2;`.
    let mut model = one_change();
    assert_eq!(word_at(&mut model, 0, 1, 3), "main", "its head");
    assert_eq!(word_at(&mut model, 0, 1, 6), "main", "its last character");
    assert_eq!(word_at(&mut model, 0, 1, 7), "(", "a bracket alone");
    assert_eq!(word_at(&mut model, 0, 3, 1), "    ", "the indent whole");
    assert_eq!(word_at(&mut model, 0, 3, 12), "2");
    assert_eq!(
        said(&model.lines[3].sel),
        "12:1",
        "washed over the word alone"
    );
}

#[test]
fn a_double_click_past_the_line_s_end_takes_nothing() {
    let mut model = one_change();
    model.take_word(0, layout(1, 4));
    // The second press past the end of `fn main() {` (11 bytes), and the
    // double behind it.
    model.start_select(0, source(1, 11));
    assert!(!model.take_word(0, layout(1, 11)), "nothing moved");
    assert_eq!(model.copied_new(), "");
    // A drag behind it goes place by place from the press: no word is held.
    model.drag_select(0, source(1, 3));
    assert_eq!(model.copied_new(), "main() {");
}

/// A double-click on a word a plain drag already took end to end moves
/// nothing drawn — and is still a double-click: the drag behind it grows
/// word by word.
#[test]
fn a_word_taken_under_the_same_ends_moves_nothing_and_still_grows_by_word() {
    let mut model = one_change();
    model.start_select(0, source(1, 3));
    model.drag_select(0, source(1, 7));
    assert_eq!(model.copied_new(), "main");
    assert!(
        !model.take_word(0, layout(1, 4)),
        "the ends are the word's already"
    );
    model.drag_select(0, source(3, 5));
    assert_eq!(model.copied_new(), "main() {\n    let");
}

/// A double-click that takes no word, with no press laid before it, lets
/// go of the word the selection grew by and of nothing drawn: the ends
/// stay, and the drag behind it goes place by place.
#[test]
fn a_double_click_on_no_word_lets_the_held_word_go_and_the_ends_stay() {
    let mut model = one_change();
    model.take_word(0, layout(1, 4));
    assert!(!model.take_word(0, layout(1, 11)), "nothing drawn moved");
    assert_eq!(model.copied_new(), "main", "the ends stay");
    model.drag_select(0, source(3, 5));
    assert_eq!(model.copied_new(), "main() {\n    l");
}

#[test]
fn a_word_names_its_character_through_the_row_s_spelling() {
    // Row 1 is `{TAB}日本😀x`: the tab spells places 0..4 and the glyph
    // 6..8, so its second unit names it too.
    let mut model = tab_kanji_astral();
    assert_eq!(word_at(&mut model, 0, 1, 2), TAB, "inside the tab");
    assert_eq!(
        word_at(&mut model, 0, 1, 4),
        "日本",
        "letters of any script"
    );
    assert_eq!(
        word_at(&mut model, 0, 1, 7),
        "😀",
        "the glyph's second unit"
    );
}

#[test]
fn a_drag_behind_a_double_click_grows_word_by_word() {
    let mut model = one_change();
    model.take_word(0, layout(1, 4));
    // Into `let` on row 3, past the removed row 2.
    model.drag_select(0, source(3, 5));
    assert_eq!(
        model.copied_new(),
        "main() {\n    let",
        "on to the end of `let`"
    );
    // Back over the word and up into `fn`.
    model.drag_select(0, source(1, 1));
    assert_eq!(model.copied_new(), "fn main", "back to the start of `fn`");
    // Inside the word it was started on.
    model.drag_select(0, source(1, 5));
    assert_eq!(model.copied_new(), "main", "the word itself");
}

#[test]
fn a_drag_behind_a_double_click_stands_on_a_boundary_between_words() {
    let mut model = one_change();
    model.take_word(0, layout(3, 8));
    // Between `=` and the space after it: no word to snap out to.
    model.drag_select(0, source(3, 11));
    assert_eq!(model.copied_new(), "a =");
    // Up to the start of `main`, the double-clicked `a` kept whole.
    model.drag_select(0, source(1, 3));
    assert_eq!(model.copied_new(), "main() {\n    let a");
}

#[test]
fn a_press_after_a_double_click_drags_place_by_place_again() {
    let mut model = one_change();
    model.take_word(0, layout(1, 4));
    model.start_select(0, source(1, 4));
    model.drag_select(0, source(1, 6));
    assert_eq!(model.copied_new(), "ai");
    // A right-click's row is no word either.
    model.take_word(0, layout(1, 4));
    model.select_whole_row(0, 3);
    model.drag_select(0, source(3, 5));
    assert_eq!(model.copied_new(), "    l");
}

#[test]
fn a_double_click_on_the_old_column_takes_a_word_of_the_removed_line() {
    // Row 2 reads `    let a = 1;` on the left and `    let a = 2;` on the
    // right.
    let mut model = one_change_split();
    assert_eq!(word_at(&mut model, 0, 2, 12), "1", "the old file's");
    assert_eq!(
        word_at(&mut model, super::super::RIGHT, 2, 12),
        "2",
        "the new file's"
    );
    assert_eq!(
        washes(&model),
        sides(&["", "", "", ""], &["", "", "12:1", ""])
    );
}
