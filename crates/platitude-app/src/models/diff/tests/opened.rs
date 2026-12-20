//! The cases for `opened`: what the rows lay round a gap, what a press on
//! its opener brings in, and what reads the opened lines.

use std::sync::Arc;

use platitude_core::details::DiffTarget;
use platitude_core::parse::diff::parse_patch;
use platitude_core::reveal::Source;
use platitude_core::textfind::Options;

use super::super::DiffModel;
use crate::hub::DiffMsg;

/// Sixty lines, line 30 changed: one hunk of 27–33, 26 lines over it and
/// 27 after it.
const ONE_CHANGE: &str = "\
diff --git a/f.txt b/f.txt
--- a/f.txt
+++ b/f.txt
@@ -27,7 +27,7 @@
 l27
 l28
 l29
-l30
+L30
 l31
 l32
 l33
";

/// Sixty lines, lines 5 and 50 changed: hunks of 2–8 and 47–53, 38 lines
/// between them.
const TWO_CHANGES: &str = "\
diff --git a/f.txt b/f.txt
--- a/f.txt
+++ b/f.txt
@@ -2,7 +2,7 @@
 l2
 l3
 l4
-l5
+L5
 l6
 l7
 l8
@@ -47,7 +47,7 @@
 l47
 l48
 l49
-l50
+L50
 l51
 l52
 l53
";

fn source() -> Arc<Source> {
    source_with(&[30])
}

/// The sixty lines' new side, the lines `changed` capitalised.
fn source_with(changed: &[u32]) -> Arc<Source> {
    let lines: Vec<String> = (1..=60)
        .map(|no| {
            if changed.contains(&no) {
                format!("L{no}")
            } else {
                format!("l{no}")
            }
        })
        .collect();
    Arc::new(Source::new(Arc::from(format!("{}\n", lines.join("\n")))))
}

fn target() -> DiffTarget {
    DiffTarget::Unstaged {
        path: "f.txt".to_string(),
    }
}

/// The diff laid out with its side held, nothing opened.
fn opened_model() -> DiffModel {
    let mut model = DiffModel {
        shown: Some(Arc::new(parse_patch(ONE_CHANGE.as_bytes()))),
        ..DiffModel::default()
    };
    assert!(model.take_source(target(), source()));
    model.lay_out_rows(&Default::default());
    model
}

/// `(kind, new number, text)` of every row.
fn rows(model: &DiffModel) -> Vec<(String, i32, String)> {
    model
        .lines
        .iter()
        .map(|row| (row.kind.clone(), row.new_no, row.text.clone()))
        .collect()
}

/// `(opens, hidden)` of row `row`'s opener: the way it opens, and how many
/// lines the gap it opens hides (`hidden_over`) — none where it opens
/// nothing.
fn opener(model: &DiffModel, row: usize) -> (&str, Option<i32>) {
    let own = &model.lines[row].marks.own;
    let hidden = if own.opens.is_empty() {
        None
    } else {
        model.hidden_over(own.over)
    };
    (own.opens.as_str(), hidden)
}

/// A gap open whole hides no line; where no gap stands — past the hunks,
/// with no hunk over it, before any side is held — there is no count.
#[test]
fn a_gap_open_whole_hides_none_and_one_that_is_not_there_has_no_count() {
    let mut model = opened_model();
    assert_eq!(model.hidden_over(0), Some(26));
    assert_eq!(model.hidden_over(-1), Some(27), "after the last hunk");
    assert_eq!(model.hidden_over(1), None, "the diff has one hunk");
    assert!(model.open_gap_at(0, "up"));
    assert!(model.open_gap_at(0, "up"));
    assert_eq!(model.hidden_over(0), Some(0));

    let unread = DiffModel::default();
    assert_eq!(unread.hidden_over(0), None);
    assert_eq!(unread.hidden_over(-1), None);
}

#[test]
fn the_heading_opens_up_and_the_last_hunk_s_footer_opens_down() {
    let model = opened_model();
    assert_eq!(model.lines[0].kind, "hunk");
    assert_eq!(opener(&model, 0), ("up", Some(26)));
    let last = model.lines.len() - 1;
    assert_eq!(model.lines[last].kind, "gap");
    assert_eq!(opener(&model, last), ("down", Some(27)));
    assert_eq!(
        model.lines.len(),
        1 + 8 + 1,
        "the heading, the hunk's lines, its footer"
    );
}

#[test]
fn the_footer_between_hunks_holds_its_place_until_the_side_comes_and_goes_where_it_does_not() {
    // The first hunk's heading and its seven lines and one more, then the
    // place of its footer.
    let footer = 1 + 8;
    for (source, footer_then) in [
        (Some(source_with(&[5, 50])), Some(("down", Some(38)))),
        (None, None),
    ] {
        let mut model = DiffModel::default();
        let read = parse_patch(TWO_CHANGES.as_bytes());
        model.read_came(&read);
        model.shown = Some(Arc::new(read));
        model.lay_out_rows(&Default::default());
        let before = rows(&model);
        assert_eq!(before[footer].0, "gap");
        assert_eq!(
            opener(&model, footer),
            ("", None),
            "nothing to open until the side comes"
        );
        assert!(
            model.lines[footer].marks.own.ruled,
            "the next hunk's heading under it: a hairline between the two bands"
        );

        let came = source.is_some();
        model.gap_came(DiffMsg::Source {
            target: target(),
            source,
        });
        let after = rows(&model);
        match footer_then {
            Some(then) => {
                assert_eq!(
                    after[..before.len()],
                    before[..],
                    "every row the read laid stands where it stood"
                );
                assert_eq!(opener(&model, footer), then);
                assert_eq!(
                    after.len(),
                    before.len() + 1,
                    "the last hunk's footer comes with the side, under every row"
                );
            }
            None => assert!(
                after.iter().all(|row| row.0 != "gap"),
                "a side that does not come takes the held places with it (came: {came})"
            ),
        }
    }
}

#[test]
fn rows_a_failed_re_read_leaves_on_screen_wait_on_no_side() {
    let mut model = DiffModel::default();
    let read = parse_patch(TWO_CHANGES.as_bytes());
    model.read_came(&read);
    model.shown = Some(Arc::new(read));
    model.lay_out_rows(&Default::default());
    assert!(!model.gaps_settled(), "the read's side is awaited");
    // A re-read passed it, and the side of the read on screen was dropped for
    // it; the re-read fails, and the rows stay.
    model.went_unread(String::new());
    assert!(model.gaps_settled(), "no side comes for the rows on screen");
    assert!(
        model.lines.iter().all(|row| row.kind != "gap"),
        "the places held for its openers go, as for a side that could not be read"
    );
}

#[test]
fn a_hunk_opens_down_from_its_footer_and_up_from_its_heading_and_its_heading_stays_on_its_lines() {
    let mut model = DiffModel {
        shown: Some(Arc::new(parse_patch(TWO_CHANGES.as_bytes()))),
        ..DiffModel::default()
    };
    assert!(model.take_source(target(), source_with(&[5, 50])));
    model.lay_out_rows(&Default::default());
    let heading_of = |model: &DiffModel| {
        model
            .lines
            .iter()
            .position(|row| row.kind == "hunk" && row.hunk == 1)
            .expect("the second heading")
    };
    // The first hunk's heading and its seven lines and one more, then its
    // footer.
    let footer = 1 + 8;
    assert_eq!(
        heading_of(&model),
        footer + 1,
        "the footer, then the heading under the gap"
    );
    assert_eq!(model.lines[footer].kind, "gap");
    let own = &model.lines[footer].marks.own;
    assert_eq!(
        (own.opens.as_str(), model.hidden_over(own.over), own.over),
        ("down", Some(38), 1)
    );
    assert!(
        own.ruled,
        "a hairline between the footer and the heading under it"
    );
    assert_eq!(
        model.lines[footer].hunk, -1,
        "the footer names no hunk: no hand on it aims one"
    );
    let own = &model.lines[footer + 1].marks.own;
    assert_eq!(
        (own.opens.as_str(), model.hidden_over(own.over), own.over),
        ("up", Some(38), 1)
    );

    assert!(model.open_gap_at(1, "down"));
    let heading = heading_of(&model);
    assert_eq!(
        model.lines[footer].new_no, 9,
        "the lines come in where the footer stood, under the hunk's own"
    );
    assert_eq!(model.lines[footer + 19].new_no, 28);
    assert_eq!(
        heading,
        footer + 20,
        "the eighteen left fit one press: the footer goes, the heading opens them"
    );
    assert_eq!(opener(&model, heading), ("up", Some(18)));

    assert!(model.open_gap_at(1, "up"));
    let heading = heading_of(&model);
    assert_eq!(
        model.lines[heading - 1].new_no,
        46,
        "the eighteen left fit one press: they lead into the heading"
    );
    assert_eq!(opener(&model, heading), ("", None));
    assert!(
        model.lines[..heading].iter().all(|row| row.kind != "gap"),
        "open whole: the lines alone between the two hunks, no footer left"
    );
    assert_eq!(heading, footer + 38);
}

/// Sixty lines, lines 5 and 20 changed: hunks of 2–8 and 17–23, eight lines
/// between them.
const NEAR_CHANGES: &str = "\
diff --git a/f.txt b/f.txt
--- a/f.txt
+++ b/f.txt
@@ -2,7 +2,7 @@
 l2
 l3
 l4
-l5
+L5
 l6
 l7
 l8
@@ -17,7 +17,7 @@
 l17
 l18
 l19
-l20
+L20
 l21
 l22
 l23
";

#[test]
fn a_gap_between_hunks_that_fits_one_press_has_no_footer_only_the_heading_s_up() {
    let mut model = DiffModel::default();
    let read = parse_patch(NEAR_CHANGES.as_bytes());
    model.read_came(&read);
    model.shown = Some(Arc::new(read));
    model.lay_out_rows(&Default::default());
    let heading = 1 + 8;
    assert_eq!(
        model.lines[heading].kind, "hunk",
        "no footer holds a place while the side is awaited: the read says eight"
    );

    model.gap_came(DiffMsg::Source {
        target: target(),
        source: Some(source_with(&[5, 20])),
    });
    assert_eq!(model.lines[heading].kind, "hunk", "and none comes with it");
    assert_eq!(opener(&model, heading), ("up", Some(8)));
    assert!(
        model.lines[..heading].iter().all(|row| row.kind != "gap"),
        "the hunk's lines run straight into the next heading"
    );
    assert!(model.open_gap_at(1, "up"));
    assert_eq!(model.lines[heading].new_no, 9, "all eight in one press");
    assert_eq!(model.lines[heading + 8].kind, "hunk");
}

#[test]
fn opening_up_brings_twenty_lines_in_over_the_heading_under_an_empty_one_that_opens_on() {
    let mut model = opened_model();
    assert!(model.open_gap_at(0, "up"));
    let laid = rows(&model);
    assert_eq!(laid[0].0, "gap");
    assert_eq!(
        opener(&model, 0),
        ("up", Some(6)),
        "the empty heading opens on up"
    );
    assert_eq!(laid[1], ("ctx".to_string(), 7, "l7".to_string()));
    assert_eq!(laid[20], ("ctx".to_string(), 26, "l26".to_string()));
    assert_eq!(laid[21].0, "hunk", "the heading stays on its hunk");
    assert_eq!(opener(&model, 21), ("", None), "and opens no more");
    assert_eq!(laid[22].2, "l27", "the hunk's own lines follow it");
    assert!(
        model.lines[1].hunk >= 1,
        "an opened line is addressed past the diff's own hunks: no press stages it"
    );

    assert!(model.open_gap_at(0, "up"));
    let laid = rows(&model);
    assert_eq!(
        laid[0],
        ("ctx".to_string(), 1, "l1".to_string()),
        "the six left fit one press: up to the file's head, and the empty heading goes"
    );
    assert_eq!(laid[26].0, "hunk");
}

#[test]
fn opening_down_brings_twenty_lines_in_where_the_footer_stood_and_the_footer_goes_on_under_them() {
    let mut model = opened_model();
    assert!(model.open_gap_at(-1, "down"));
    let laid = rows(&model);
    // The heading, then the hunk's seven lines and one more.
    let hunk_end = 1 + 8;
    assert_eq!(
        laid[hunk_end],
        ("ctx".to_string(), 34, "l34".to_string()),
        "the lines come in where the footer stood"
    );
    assert_eq!(
        laid[hunk_end + 19],
        ("ctx".to_string(), 53, "l53".to_string())
    );
    let footer = laid.len() - 1;
    assert_eq!(
        footer,
        hunk_end + 20,
        "the footer under them is the last row"
    );
    assert_eq!(laid[footer].0, "gap");
    assert_eq!(opener(&model, footer), ("down", Some(7)));
    assert!(
        !model.open_gap_at(-1, "up"),
        "the file's end opens down only"
    );
    assert!(model.open_gap_at(-1, "down"));
    assert!(
        model.lines.iter().all(|row| row.kind != "gap"),
        "the seven left fit one press: the footer goes with the last of them"
    );
}

#[test]
fn the_find_bar_and_the_copy_read_the_opened_lines() {
    let mut model = opened_model();
    assert!(model.open_gap_at(0, "up"));
    model.set_find_query("l12".to_string(), Options::default());
    assert_eq!(model.find_count, 1, "found in an opened line");
    let row = model
        .lines
        .iter()
        .position(|row| row.new_no == 12)
        .expect("line 12 is open");
    assert_eq!(model.source_line(0, row), Some("l12"));
}

/// Opened lines join the read after its own hunks (`plan_opened`), but the
/// bar steps through the hits as they stand down the page.
#[test]
fn the_find_bar_steps_through_the_hits_down_the_page_opened_lines_included() {
    let mut model = opened_model();
    assert!(model.open_gap_at(0, "up"));
    model.set_find_query("l2".to_string(), Options::default());
    let rows: Vec<i32> = (0..model.find_count).map(|_| model.find_step(1)).collect();
    assert!(
        rows.iter()
            .any(|&row| model.lines[row as usize].new_no < 27)
            && rows
                .iter()
                .any(|&row| model.lines[row as usize].new_no >= 27),
        "hits in the opened lines and in the hunk's own: {rows:?}"
    );
    assert!(
        rows.windows(2).all(|pair| pair[0] < pair[1]),
        "down the page: {rows:?}"
    );
}

#[test]
fn the_hit_stood_on_stays_the_one_stood_on_as_lines_with_hits_open_over_it() {
    let mut model = opened_model();
    model.set_find_query("3".to_string(), Options::default());
    let place = |model: &DiffModel, row: i32| {
        let row = &model.lines[usize::try_from(row).expect("a hit's row")];
        (row.kind.clone(), row.old_no, row.new_no)
    };
    let stood = model.find_step(1);
    let before = place(&model, stood);
    assert!(
        before.2 >= 27 || before.1 >= 27,
        "a hit of the hunk's own: {before:?}"
    );
    // Twenty lines open over the hunk, `l13` and `l23` among them: hits ahead
    // of the one stood on.
    assert!(model.open_gap_at(0, "up"));
    let now = model.find_step(0);
    assert_eq!(
        place(&model, now),
        before,
        "the same line, under its new ordinal"
    );
}

#[test]
fn an_answer_for_a_side_let_go_does_not_settle_the_asks_for_the_side_held() {
    let mut model = opened_model();
    let let_go = model.source.clone().expect("the side held");
    // An ask out for the opened lines' colours of the side held.
    model.opened_pending = 1;
    // The file is edited: the side held goes, and the new read's own comes and
    // is asked for its colours in turn.
    let edited = parse_patch(ONE_CHANGE.replace("+L30", "+M30").as_bytes());
    model.check_source(&edited);
    model.shown = Some(Arc::new(edited));
    let text: Vec<String> = (1..=60)
        .map(|no| {
            if no == 30 {
                "M30".to_string()
            } else {
                format!("l{no}")
            }
        })
        .collect();
    let held = Arc::new(Source::new(Arc::from(format!("{}\n", text.join("\n")))));
    assert!(model.take_source(target(), Arc::clone(&held)));
    model.opened_pending += 1;
    model.gap_came(DiffMsg::OpenedColoured {
        target: target(),
        source: let_go,
        lines: Vec::new(),
    });
    assert!(
        !model.gaps_settled(),
        "the answer for the side let go is dropped, and the ask for the one held stays out"
    );
    model.gap_came(DiffMsg::OpenedColoured {
        target: target(),
        source: held,
        lines: Vec::new(),
    });
    assert!(model.gaps_settled());
}

#[test]
fn a_read_the_side_still_says_keeps_the_lines_open_and_one_it_does_not_hides_them() {
    let mut model = opened_model();
    assert!(model.open_gap_at(0, "up"));
    let same = parse_patch(ONE_CHANGE.as_bytes());
    model.check_source(&same);
    model.shown = Some(Arc::new(same));
    model.lay_out_rows(&Default::default());
    assert_eq!(model.lines[1].new_no, 7, "still open");

    let edited = ONE_CHANGE.replace("+L30", "+M30");
    let edited = parse_patch(edited.as_bytes());
    model.check_source(&edited);
    model.shown = Some(Arc::new(edited));
    model.lay_out_rows(&Default::default());
    assert_eq!(model.lines[0].kind, "hunk");
    assert_eq!(
        model.lines[1].new_no, 27,
        "nothing opened until the read's own side comes"
    );
    assert!(model.lines.iter().all(|row| row.kind != "gap"));
}
