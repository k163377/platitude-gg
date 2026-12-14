use super::*;
use crate::parse::diff::parse_patch;
use crate::parts::{Moves, Part, after};

/// `l1` … `l<count>`, one a line, ending on a newline.
fn numbered(count: u32) -> Vec<String> {
    (1..=count).map(|no| format!("l{no}")).collect()
}

fn source_of(lines: &[String]) -> Source {
    Source::new(Arc::from(format!("{}\n", lines.join("\n"))))
}

/// `f.txt`'s patch: `body` under the header git writes first, which is what
/// names the two sides.
fn read_of(body: &[u8]) -> Vec<FilePatch> {
    let mut bytes = b"diff --git a/f.txt b/f.txt\n".to_vec();
    bytes.extend_from_slice(body);
    parse_patch(&bytes)
}

/// Sixty lines, line 30 changed: one hunk of 27–33, a gap of 26 above it and
/// one of 27 below.
const ONE_CHANGE: &str = "\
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

fn one_change() -> (Vec<FilePatch>, Source) {
    let mut lines = numbered(60);
    lines[29] = "L30".to_string();
    (read_of(ONE_CHANGE.as_bytes()), source_of(&lines))
}

/// Sixty lines, lines 10 and 30 changed: hunks of 7–13 and 27–33, thirteen
/// lines between.
const TWO_CHANGES: &str = "\
--- a/f.txt
+++ b/f.txt
@@ -7,7 +7,7 @@
 l7
 l8
 l9
-l10
+L10
 l11
 l12
 l13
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

fn two_changes() -> (Vec<FilePatch>, Source) {
    let mut lines = numbered(60);
    lines[9] = "L10".to_string();
    lines[29] = "L30".to_string();
    (read_of(TWO_CHANGES.as_bytes()), source_of(&lines))
}

fn texts(hunk: &DiffHunk) -> Vec<&str> {
    hunk.lines.iter().map(|line| line.text.as_str()).collect()
}

#[test]
fn a_source_splits_its_lines_as_the_diff_does() {
    let source = Source::new(Arc::from("one\r\ntwo\nthree"));
    assert_eq!(source.len(), 3);
    assert_eq!(
        source.line(1),
        Some("one"),
        "a CRLF ends a line without its CR"
    );
    assert_eq!(
        source.line(3),
        Some("three"),
        "the last line needs no newline"
    );
    assert_eq!(source.line(0), None);
    assert_eq!(source.line(4), None);
    assert_eq!(
        Source::new(Arc::from("a\n")).len(),
        1,
        "a final newline ends a line, opens none"
    );
}

#[test]
fn a_source_agrees_only_where_it_says_every_new_line_the_diff_shows() {
    let (read, source) = one_change();
    assert!(source.agrees(&read));
    let mut saved = numbered(60);
    saved[30] = "edited".to_string();
    assert!(
        !source_of(&saved).agrees(&read),
        "line 31 says otherwise: saved between the reads"
    );
    let added = read_of(b"--- /dev/null\n+++ b/f.txt\n@@ -0,0 +1,2 @@\n+l1\n+l2\n");
    assert!(
        !source_of(&numbered(2)).agrees(&added),
        "an added file has no gap"
    );
}

#[test]
fn opened_lines_run_together_where_they_meet() {
    let mut runs = Runs::default();
    runs.add(10..=12);
    runs.add(20..=25);
    runs.add(13..=19);
    assert_eq!(runs.runs, vec![(10, 25)], "touching runs are one");
    runs.add(5..=6);
    assert_eq!(runs.runs, vec![(5, 6), (10, 25)]);
    assert_eq!(runs.head_open(10, 30), 16);
    assert_eq!(runs.tail_open(1, 25), 16);
    assert_eq!(runs.tail_open(1, 8), 0);
}

#[test]
fn lines_opened_up_lead_into_the_hunk_however_many_presses_brought_them() {
    let (read, source) = one_change();
    let mut revealed = Revealed::default();
    let over = |revealed: &Revealed| {
        plan(&read[0], None, &read, &source, revealed)
            .over(0)
            .cloned()
            .expect("a gap over the hunk")
    };
    assert!(over(&revealed).open(Way::Up, &mut revealed));
    assert!(over(&revealed).open(Way::Up, &mut revealed));
    let opened = plan(&read[0], None, &read, &source, &revealed);
    let gap = opened.over(0).expect("open whole");
    assert_eq!(
        gap.top, None,
        "the twenty opened up and the six over them are one run into the hunk"
    );
    assert_eq!(opened.hunks[gap.bottom.expect("all of it")].new_count, 26);
}

#[test]
fn every_gap_says_its_ways_by_its_ends_and_what_it_hides() {
    let (read, source) = one_change();
    let laid = plan(&read[0], None, &read, &source, &Revealed::default());
    let over = laid.over(0).expect("lines 1–26 stand over the hunk");
    assert_eq!(over.hidden(), 26);
    assert_eq!(over.ways, vec![Way::Up], "the file's head opens up only");
    let tail = laid.tail().expect("lines 34–60 stand after it");
    assert_eq!(tail.hidden(), 27);
    assert_eq!(tail.ways, vec![Way::Down], "the file's end opens down only");
    assert!(laid.hunks.is_empty(), "nothing open, nothing laid");

    let (read, source) = two_changes();
    let laid = plan(&read[0], None, &read, &source, &Revealed::default());
    assert_eq!(laid.over(0).map(Gap::hidden), Some(6));
    assert_eq!(
        laid.over(0).map(|gap| gap.ways.clone()),
        Some(vec![Way::Up]),
        "six fit in a step, and the file's head still opens up only"
    );
    let between = laid.over(1).expect("lines 14–26");
    assert_eq!(between.hidden(), 13);
    assert_eq!(
        between.ways,
        vec![Way::Up],
        "thirteen fit in a step: the heading under them opens them all"
    );
    assert!(!opens_down_between(&read[0].hunks[0], &read[0].hunks[1]));
}

#[test]
fn opening_up_lays_twenty_lines_into_the_hunk_and_the_rest_opens_up_still() {
    let (read, source) = one_change();
    let mut revealed = Revealed::default();
    let first = plan(&read[0], None, &read, &source, &revealed);
    assert!(first.over(0).expect("a gap").open(Way::Up, &mut revealed));
    let opened = plan(&read[0], None, &read, &source, &revealed);
    let gap = opened.over(0).expect("still a gap");
    assert_eq!(gap.top, None);
    let bottom = &opened.hunks[gap.bottom.expect("the twenty lines over the hunk")];
    assert_eq!(texts(bottom).first(), Some(&"l7"));
    assert_eq!(texts(bottom).last(), Some(&"l26"));
    assert_eq!(
        (bottom.new_start, bottom.old_start, bottom.new_count),
        (7, 7, 20)
    );
    assert_eq!(gap.hidden(), 6);
    assert_eq!(gap.ways, vec![Way::Up]);
    assert_eq!(opened.source_no(gap.bottom.expect("laid"), 0), Some(7));
}

#[test]
fn opening_down_after_an_insertion_numbers_each_side_as_the_diff_does() {
    // Thirty lines, one written in after line 5.
    let read =
        read_of(b"--- a/f.txt\n+++ b/f.txt\n@@ -3,6 +3,7 @@\n l3\n l4\n l5\n+new\n l6\n l7\n l8\n");
    let mut lines = numbered(30);
    lines.insert(5, "new".to_string());
    let source = source_of(&lines);
    assert!(source.agrees(&read));
    let mut revealed = Revealed::default();
    let tail = plan(&read[0], None, &read, &source, &revealed)
        .tail()
        .cloned()
        .expect("lines 9–30 of the old side, 10–31 of the new");
    assert_eq!(tail.hidden(), 22);
    assert!(tail.open(Way::Down, &mut revealed));
    let opened = plan(&read[0], None, &read, &source, &revealed);
    let gap = opened.tail().expect("two still hidden");
    let top = &opened.hunks[gap.top.expect("the twenty lines after the hunk")];
    let first = &top.lines[0];
    assert_eq!(
        (first.old_no, first.new_no, first.text.as_str()),
        (Some(9), Some(10), "l9")
    );
    assert_eq!(gap.hidden(), 2);
    assert_eq!(gap.ways, vec![Way::Down]);
}

#[test]
fn a_gap_between_hunks_that_fits_in_a_step_opens_whole_from_the_heading_alone() {
    let (read, source) = two_changes();
    let mut revealed = Revealed::default();
    let between = plan(&read[0], None, &read, &source, &revealed)
        .over(1)
        .cloned()
        .expect("lines 14–26");
    assert!(
        !between.open(Way::Down, &mut revealed),
        "no footer opens what the heading opens in one press"
    );
    assert!(between.open(Way::Up, &mut revealed));
    let opened = plan(&read[0], None, &read, &source, &revealed);
    let gap = opened.over(1).expect("the gap stands, open");
    assert_eq!(gap.hidden(), 0);
    assert!(gap.ways.is_empty());
    let run = &opened.hunks[gap.bottom.expect("all of it, leading into the hunk")];
    assert_eq!(run.new_count, 13);
    assert_eq!(gap.top, None, "one run");
}

#[test]
fn a_gap_between_hunks_opens_down_while_more_than_a_step_is_left() {
    // Ninety lines, lines 10 and 60 changed: hunks of 7–13 and 57–63, 43
    // lines between.
    let body = "--- a/f.txt\n+++ b/f.txt\n@@ -7,7 +7,7 @@\n l7\n l8\n l9\n-l10\n+L10\n l11\n l12\n l13\n\
                @@ -57,7 +57,7 @@\n l57\n l58\n l59\n-l60\n+L60\n l61\n l62\n l63\n";
    let read = read_of(body.as_bytes());
    let mut lines = numbered(90);
    lines[9] = "L10".to_string();
    lines[59] = "L60".to_string();
    let source = source_of(&lines);
    assert!(source.agrees(&read));
    assert!(opens_down_between(&read[0].hunks[0], &read[0].hunks[1]));
    let mut revealed = Revealed::default();
    let between = |revealed: &Revealed| {
        plan(&read[0], None, &read, &source, revealed)
            .over(1)
            .cloned()
            .expect("lines 14–56")
    };
    assert_eq!(between(&revealed).ways, vec![Way::Down, Way::Up]);
    assert!(between(&revealed).open(Way::Down, &mut revealed));
    let gap = between(&revealed);
    assert_eq!(gap.hidden(), 23);
    assert_eq!(gap.ways, vec![Way::Down, Way::Up]);
    assert!(gap.open(Way::Down, &mut revealed));
    let gap = between(&revealed);
    assert_eq!(gap.hidden(), 3);
    assert_eq!(
        gap.ways,
        vec![Way::Up],
        "what is left fits in a step: the heading opens it, no footer"
    );
}

#[test]
fn the_gap_after_the_last_hunk_opens_down_a_step_a_press_to_the_file_s_end() {
    let (read, source) = two_changes();
    let mut revealed = Revealed::default();
    let mut tail = plan(&read[0], None, &read, &source, &revealed)
        .tail()
        .cloned()
        .expect("lines 34–60");
    assert!(tail.open(Way::Down, &mut revealed));
    tail = plan(&read[0], None, &read, &source, &revealed)
        .tail()
        .cloned()
        .expect("seven left");
    assert_eq!(tail.ways, vec![Way::Down], "the file's end opens down only");
    assert!(tail.open(Way::Down, &mut revealed));
    let opened = plan(&read[0], None, &read, &source, &revealed);
    let gap = opened.tail().expect("open whole");
    assert_eq!((gap.hidden(), gap.bottom), (0, None));
    assert_eq!(opened.hunks[gap.top.expect("all of it")].new_count, 27);
}

#[test]
fn opened_lines_stay_where_they_are_when_a_stage_takes_a_hunk_out_ahead() {
    let (read, source) = two_changes();
    let mut revealed = Revealed::default();
    // Opened up from the second hunk.
    revealed.below.add(20..=26);
    // A stage moves the old side: the lines keep their new numbers.
    let laid = after(
        &read,
        &[Part {
            hunk: 0,
            line: None,
            moves: Moves::Old,
        }],
    );
    let opened = plan(&laid.patches[0], Some(&laid), &read, &source, &revealed);
    let gap = opened
        .over(0)
        .expect("the gap over what was the second hunk");
    let bottom = &opened.hunks[gap.bottom.expect("lines 20–26 open")];
    assert_eq!((bottom.new_start, texts(bottom)[0]), (20, "l20"));
    assert_eq!(gap.hidden(), 26 - 7);
}

#[test]
fn lines_opened_in_the_middle_of_a_gap_are_hidden_with_it() {
    let (read, source) = two_changes();
    let mut revealed = Revealed::default();
    // Opened down from the first hunk; staged, that hunk leaves them in the
    // middle of the gap over the second.
    revealed.above.add(14..=20);
    let laid = after(
        &read,
        &[Part {
            hunk: 0,
            line: None,
            moves: Moves::Old,
        }],
    );
    let opened = plan(&laid.patches[0], Some(&laid), &read, &source, &revealed);
    let gap = opened.over(0).expect("lines 1–26");
    assert_eq!((gap.top, gap.bottom, gap.hidden()), (None, None, 26));
}

#[test]
fn a_gap_a_discard_moved_one_end_of_opens_nothing_until_its_read() {
    // Thirty lines, one written in after line 5 and line 20 changed.
    let read = read_of(
        b"--- a/f.txt\n+++ b/f.txt\n@@ -3,6 +3,7 @@\n l3\n l4\n l5\n+new\n l6\n l7\n l8\n\
          @@ -17,7 +18,7 @@\n l17\n l18\n l19\n-l20\n+L20\n l21\n l22\n l23\n",
    );
    let mut lines = numbered(30);
    lines[19] = "L20".to_string();
    lines.insert(5, "new".to_string());
    let source = source_of(&lines);
    assert!(source.agrees(&read));
    // The written-in line discarded: every new number below it moves up one.
    let laid = after(
        &read,
        &[Part {
            hunk: 0,
            line: None,
            moves: Moves::New,
        }],
    );
    let opened = plan(
        &laid.patches[0],
        Some(&laid),
        &read,
        &source,
        &Revealed::default(),
    );
    let over = opened.over(0).expect("a gap over the hunk left");
    assert!(
        over.ways.is_empty(),
        "its head stands still and its foot moved"
    );
    let tail = opened.tail().expect("the end moved with the hunk");
    assert_eq!(tail.hidden(), 30 - 23);
}

#[test]
fn a_gap_under_a_hunk_a_part_shortened_ahead_of_its_read_opens_by_the_hunk_s_foot() {
    // Thirty lines: one written in after line 5 and line 7 changed in one
    // hunk, line 20 changed in the next.
    let read = read_of(
        b"--- a/f.txt\n+++ b/f.txt\n@@ -3,7 +3,8 @@\n l3\n l4\n l5\n+new\n l6\n-l7\n+L7\n l8\n l9\n\
          @@ -17,7 +18,7 @@\n l17\n l18\n l19\n-l20\n+L20\n l21\n l22\n l23\n",
    );
    let mut lines = numbered(30);
    lines[6] = "L7".to_string();
    lines[19] = "L20".to_string();
    lines.insert(5, "new".to_string());
    let source = source_of(&lines);
    assert!(source.agrees(&read));
    // The written-in line alone taken out ahead: the first hunk stays, a line
    // shorter, and every new number under it moves up one.
    let laid = after(
        &read,
        &[Part {
            hunk: 0,
            line: Some(3),
            moves: Moves::New,
        }],
    );
    assert_eq!(
        laid.patches[0].hunks.len(),
        2,
        "the first hunk keeps its change"
    );
    let opened = plan(
        &laid.patches[0],
        Some(&laid),
        &read,
        &source,
        &Revealed::default(),
    );
    let between = opened.over(1).expect("a gap between the two hunks");
    assert!(
        !between.ways.is_empty(),
        "both ends moved alike: the first hunk's foot with the second's head"
    );
    assert_eq!(between.hidden(), 17 - 10);
}

#[test]
fn the_tail_under_a_hunk_a_part_shortened_ahead_of_its_read_starts_past_its_foot() {
    // Forty lines: one written in after line 26 and line 28 changed.
    let read = read_of(
        b"--- a/f.txt\n+++ b/f.txt\n@@ -24,7 +24,8 @@\n l24\n l25\n l26\n+new\n l27\n-l28\n+L28\n l29\n l30\n",
    );
    let mut lines = numbered(40);
    lines[27] = "L28".to_string();
    lines.insert(26, "new".to_string());
    let source = source_of(&lines);
    assert!(source.agrees(&read));
    let laid = after(
        &read,
        &[Part {
            hunk: 0,
            line: Some(3),
            moves: Moves::New,
        }],
    );
    let opened = plan(
        &laid.patches[0],
        Some(&laid),
        &read,
        &source,
        &Revealed::default(),
    );
    let tail = opened.tail().expect("the lines after the hunk");
    assert_eq!(tail.hidden(), 41 - 31, "l31 to l40, and not l30 again");
}

#[test]
fn a_chosen_commit_s_patch_opens_nothing_even_alone() {
    // One commit of the ones chosen touched the file: its patch alone, named
    // for its commit, with no one side to open onto (`DiffTarget::Choice`).
    let body = b"\x01c0ffee one commit\ndiff --git a/f.txt b/f.txt\n--- a/f.txt\n+++ b/f.txt\n\
                 @@ -27,7 +27,7 @@\n l27\n l28\n l29\n-l30\n+L30\n l31\n l32\n l33\n";
    let read = parse_patch(body);
    assert_eq!(read.len(), 1);
    assert!(!read[0].from_commit.is_empty(), "named for its commit");
    assert!(!opens(&read));
}

#[test]
fn opened_lines_take_the_colours_the_file_gives_them_there() {
    // Line 3 is inside a comment opened on line 1: read cold it is code.
    let text = "/*\nfirst\nlet x = 1;\n*/\nfn main() {}\n";
    let source = Source::new(Arc::from(text));
    let warm = colours("f.rs", &source, &[3]);
    let cold = crate::highlight::colors(
        &[FilePatch {
            old_path: Some("f.rs".to_string()),
            new_path: Some("f.rs".to_string()),
            hunks: vec![
                context_hunk(&source, 3, 1, |no| (i64::from(no), i64::from(no))).expect("a line"),
            ],
            ..FilePatch::default()
        }],
        None,
    );
    let cold_line = cold.line(DiffLineLocation {
        patch: 0,
        hunk: 0,
        line: 0,
    });
    assert_eq!(warm.len(), 1);
    assert_eq!(warm[0].0, 3);
    assert_ne!(&warm[0].1, cold_line, "the comment above colours it");
}
