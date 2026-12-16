//! A failure a report told (`note_reported`): the mark stays quiet for that
//! write's rows only, whichever of the report and the rows comes first.

use super::super::*;

fn started(id: u64, operation: u64) -> CommandMsg {
    CommandMsg::Started {
        run: 1,
        id,
        display: format!("git push {id}"),
        full: format!("git push {id}"),
        at_ms: 0,
        asked: true,
        operation,
    }
}

fn finished(id: u64, code: i32) -> CommandMsg {
    CommandMsg::Finished {
        run: 1,
        id,
        code: Some(code),
        note: String::new(),
        answered: false,
        stopped: false,
        waited_ms: 0,
        elapsed_ms: 5,
        message: String::new(),
    }
}

/// A command stopped from this end — a read for the page under way as the tab
/// was stood in another worktree — is no failure: its row says it was stopped,
/// and the mark stays as it was, red from a failure before it or quiet.
#[test]
fn a_command_stopped_from_here_leaves_the_mark_as_it_was() {
    let stopped = |id| CommandMsg::Finished {
        run: 1,
        id,
        code: None,
        note: "cancelled".to_string(),
        answered: false,
        stopped: true,
        waited_ms: 0,
        elapsed_ms: 5,
        message: String::new(),
    };
    let mut log = CommandsModel::default();
    log.take_in(vec![started(1, 7), stopped(1)]);
    assert!(!log.failed, "git said no to nothing");
    assert_eq!(log.rows[0].result, "cancelled");
    assert!(!log.running, "and nothing is out");
    log.take_in(vec![
        started(2, 8),
        finished(2, 1),
        started(3, 9),
        stopped(3),
    ]);
    assert!(log.failed, "a failure before it stands");
}

/// The row first: the report quiets the mark and finds the row to point at.
#[test]
fn a_report_after_its_row_quiets_the_mark_and_finds_the_row() {
    let mut log = CommandsModel::default();
    log.take_in(vec![started(1, 7), finished(1, 1)]);
    assert!(log.failed);
    assert!(log.note_reported(7), "the failed row is in the log");
    assert!(!log.failed);
}

/// The report first: the row arrives quiet.
#[test]
fn a_row_after_its_report_arrives_quiet() {
    let mut log = CommandsModel::default();
    assert!(!log.note_reported(7), "no row yet");
    log.take_in(vec![started(1, 7), finished(1, 1)]);
    assert!(!log.failed);
    assert_eq!(log.rows[0].status, "failed", "the row keeps its red edge");
}

/// A report whose write left no row — turned down before git ran, or its
/// rows gone with a session the tab left — quiets nobody else's failure.
#[test]
fn a_report_with_no_row_leaves_a_later_failure_red() {
    let mut log = CommandsModel::default();
    assert!(!log.note_reported(9));
    log.take_in(vec![started(1, 7), finished(1, 1)]);
    assert!(log.failed, "another write's failure nobody told");
}

/// A report quiets its own write's failure, not one standing from another.
#[test]
fn a_report_leaves_another_writes_failure_red() {
    let mut log = CommandsModel::default();
    log.take_in(vec![started(1, 7), finished(1, 1)]);
    assert!(!log.note_reported(8));
    assert!(log.failed);
}
