//! Unmerged paths standing with no operation over them — what a `--quit`
//! leaves, and a stash applied onto conflicts —: every row git refuses over
//! them greys saying so (`Why::ConflictsHere`), and the rows git takes stay.

use super::testkit::*;
use crate::menu::{History, Row, Subject, Why};
use crate::offers::{Tracks, TreeStanding};

/// On `main` with unmerged paths and nothing stopped: the move's gate
/// stands, no operation does.
fn unmerged() -> TreeStanding {
    TreeStanding {
        moves_blocked: true,
        ..on_main()
    }
}

/// Each row of a commit's, a stash's and the tab's branch's menu that git
/// turns down over an unmerged index (`needs merge` / `… is not possible
/// because you have unmerged files`, measured on 2.55), on the subject that
/// has it with every other reason away.
#[test]
fn every_row_git_refuses_over_unmerged_paths_greys_for_them() {
    let tree = unmerged();
    let commit = said(&on_graph(Subject {
        history: Some(History::Straight),
        parents: Some(1),
        ..row(None, "", &tree)
    }));
    let stash = said(&on_graph(Subject {
        conflicts: true,
        ..row(STASH, "stash@{0}", &tree)
    }));
    let current = said(&Subject {
        commit: Some(oid(HEAD)),
        far: tracking(Tracks::Drifted, 0),
        ..row(BRANCH, "main", &tree)
    });
    for (menu, row) in [
        (&commit, Row::CherryPick),
        (&commit, Row::Revert),
        (&commit, Row::Squash),
        (&commit, Row::Drop),
        (&commit, Row::RebaseInteractive),
        (&commit, Row::Merge),
        (&commit, Row::Rebase),
        (&commit, Row::ResetSoft),
        (&stash, Row::ApplyStash),
        (&stash, Row::PopStash),
        (&current, Row::Pull),
    ] {
        assert_eq!(at(menu, row), greyed(Why::ConflictsHere), "{row:?}");
    }
    // `--mixed` and `--hard` take the index back, unmerged paths and all;
    // a stash's drop and a new name touch no index.
    for row in [
        Row::ResetMixed,
        Row::ResetHard,
        Row::BranchHere,
        Row::TagHere,
    ] {
        assert_eq!(at(&commit, row), LIVE, "{row:?}");
    }
    assert_eq!(at(&stash, Row::DropStash), LIVE);
}

/// A stash's apply and pop meet the unmerged paths whatever operation
/// stands over them — git turns both down over a stopped merge's
/// conflicts (`needs merge`, exit 1, measured on 2.55) — and go through
/// over a stopped operation that holds none.
#[test]
fn a_stash_greys_over_unmerged_paths_an_operation_stands_over() {
    let tree = stopped(on_main());
    let stash = |conflicts: bool| {
        said(&on_graph(Subject {
            conflicts,
            ..row(STASH, "stash@{0}", &tree)
        }))
    };
    for row in [Row::ApplyStash, Row::PopStash] {
        assert_eq!(at(&stash(true), row), greyed(Why::ConflictsHere), "{row:?}");
        assert_eq!(at(&stash(false), row), LIVE, "{row:?}");
    }
}
