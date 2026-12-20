//! The report bar and the question bar (`NoticeBar`, `AskBar`) given the
//! keyboard while a key is still down, on [`SCENE`]: a bar answers a press
//! made with it standing, so neither the repeats nor the release of a key
//! that went down before it — an Enter on its pill or in its form's box, an
//! Escape anywhere in the window — read the report, or answer or leave the
//! question.

use std::sync::OnceLock;

use super::child::{Said, run_scene, trace_in};

/// The scene the child runs, under `tests/presses`.
const SCENE: &str = "BarKeys.qml";

fn said() -> &'static Said {
    static SAID: OnceLock<Said> = OnceLock::new();
    SAID.get_or_init(|| run_scene(SCENE))
}

/// What came of the held key until it came up, and of a press of the bar's
/// own after it, in order.
fn trace(case: &str) -> &'static str {
    trace_in(said(), case).unwrap_or_else(|why| panic!("{why}"))
}

/// A report that came while the key was down stands unread.
#[test]
fn a_held_enter_reads_no_report_that_came_after_it() {
    assert_eq!(trace("report-under-enter"), "held[] fresh[read]");
}

#[test]
fn a_held_escape_reads_no_report_that_came_after_it() {
    assert_eq!(trace("report-under-escape"), "held[] fresh[read]");
}

/// The key that read a report reads that one alone, however many stand
/// behind it.
#[test]
fn a_held_enter_reads_no_second_report() {
    assert_eq!(trace("next-report-under-enter"), "held[read] fresh[read]");
}

#[test]
fn a_held_escape_reads_no_second_report() {
    assert_eq!(trace("next-report-under-escape"), "held[read] fresh[read]");
}

/// The key that read a report answers no question it stood over, neither
/// on its pill nor in its form's box.
#[test]
fn a_held_enter_answers_no_question_that_came_after_it() {
    assert_eq!(trace("question-under-enter"), "held[read] fresh[answered]");
    assert_eq!(trace("form-under-enter"), "held[read] fresh[answered]");
}

/// …and walks away from none, what is typed in its form with it.
#[test]
fn a_held_escape_leaves_no_question_that_came_after_it() {
    assert_eq!(trace("question-under-escape"), "held[read] fresh[left]");
    assert_eq!(trace("form-under-escape"), "held[read] fresh[left]");
}
