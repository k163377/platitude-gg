//! Where a link to the log sends the reader (`send_to`): the failed row it
//! is about, however many came in after it.

use super::super::*;

fn ran(id: u64, operation: u64, command: &str, code: i32) -> [CommandMsg; 2] {
    [
        CommandMsg::Started {
            run: 1,
            id,
            display: command.to_string(),
            full: command.to_string(),
            at_ms: 0,
            asked: operation != 0,
            operation,
        },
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
        },
    ]
}

/// Three failures unread and one command that went through since: each
/// notice's link goes to its own row, the newest of a write's failed ones.
#[test]
fn a_link_goes_to_the_row_of_its_own_failure() {
    let mut log = CommandsModel::default();
    log.take_in(
        [
            ran(1, 7, "git push origin main", 1),
            ran(2, 8, "git fetch origin", 0),
            ran(3, 8, "git merge --ff-only", 1),
            ran(4, 0, "git status --porcelain=v2", 128),
            ran(5, 0, "git status --porcelain=v2", 128),
            ran(6, 9, "git add -- a.txt", 0),
        ]
        .into_iter()
        .flatten()
        .collect(),
    );
    for (place, row) in [
        ("write/7", 0),
        ("write/8", 2),
        ("run/git status --porcelain=v2", 4),
        // Landed, so no failure to show.
        ("write/9", -1),
        // Not a write's id: the reads' rows carry it.
        ("write/0", -1),
        ("run/git log", -1),
        ("", -1),
    ] {
        log.send_to(place.to_string());
        assert_eq!(log.sent_row(), row, "{place:?}");
    }
}

/// The row keeps its place in the reader's eye while older ones fall off
/// the end, and names none once it is among them — nor once the log is
/// cleared.
#[test]
fn the_row_a_reader_was_sent_to_moves_with_the_log() {
    let mut log = CommandsModel::default();
    let filler =
        |from: u64, count: u64| (from..from + count).flat_map(|id| ran(id, 0, "git log", 0));
    log.take_in(filler(1, 2).chain(ran(3, 7, "git push", 1)).collect());
    log.send_to("write/7".to_string());
    assert_eq!(log.sent_row(), 2);
    log.take_in(filler(10, KEEP as u64 - 1).collect());
    assert_eq!(log.sent_row(), 0, "two rows went from over it");
    log.take_in(filler(2000, 1).collect());
    assert_eq!(log.sent_row(), -1, "and then it went itself");

    log.take_in(ran(3000, 7, "git push", 1).into());
    log.send_to("write/7".to_string());
    assert!(log.sent_row() >= 0);
    log.clear();
    assert_eq!(log.sent_row(), -1);
}

/// A run stopped from this end shows as one that did not go through, and
/// is nobody's failure: the link passes it for the one git refused.
#[test]
fn a_link_passes_a_run_stopped_from_here() {
    let mut log = CommandsModel::default();
    let mut stopped = ran(2, 0, "git status --porcelain=v2", -1);
    if let CommandMsg::Finished { code, stopped, .. } = &mut stopped[1] {
        (*code, *stopped) = (None, true);
    }
    log.take_in(
        ran(1, 0, "git status --porcelain=v2", 128)
            .into_iter()
            .chain(stopped)
            .collect(),
    );
    log.send_to("run/git status --porcelain=v2".to_string());
    assert_eq!(log.sent_row(), 0);
}

/// A read goes on failing in silence once it was told, so a write that goes
/// through does not take its mark down, nor a report telling its own
/// refusal; emptying the log does.
#[test]
fn a_failed_reads_mark_outlives_the_writes_after_it() {
    let mut log = CommandsModel::default();
    log.note_read_failed();
    log.take_in(ran(1, 7, "git add -- a.txt", 0).into());
    assert!(log.failed, "a write that landed says nothing of the read");
    log.take_in(ran(2, 8, "git push", 1).into());
    log.note_reported(8);
    assert!(log.failed);
    log.clear();
    assert!(!log.failed);
    log.take_in(ran(3, 9, "git push", 1).into());
    log.take_in(ran(4, 10, "git push", 0).into());
    assert!(
        !log.failed,
        "a write's own goes with the next one's landing"
    );
}
