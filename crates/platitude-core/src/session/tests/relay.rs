//! Laying a walked graph out again: the rows the readings put there
//! move, and nothing the walk found does.

use std::sync::Arc;

use super::super::relay::{
    Standing, Walked, accounted, lay, reads_work_at, still_where_the_listing_says,
};
use super::super::{Carried, CommitNode, LogRow, RowNode, Whose};
use crate::graph::GraphBuilder;
use crate::oid::Oid;
use crate::status::Kinds;

fn oid(n: u8) -> Oid {
    let hex = format!("{n:02x}").repeat(20);
    Oid::from_hex_str(&hex).unwrap()
}

fn walked(id: u8, parents: &[u8], builder: &mut GraphBuilder) -> LogRow {
    let mine = oid(id);
    let parents: Box<[Oid]> = parents.iter().map(|p| oid(*p)).collect();
    let g = builder.push_ids(&mine, &parents, false);
    LogRow {
        row: g.row,
        node_lane: g.node_lane,
        node_color: g.node_color,
        width: g.width,
        segments: g.segments,
        node: RowNode::Commit(CommitNode {
            oid: mine,
            short_sha: mine.short_hex(8),
            author: "Test".to_string(),
            author_email: "test@example.com".to_string(),
            co_authors: Vec::new(),
            time: 1_700_000_000 + i64::from(id),
            subject: format!("commit {id:02x}"),
            body: String::new(),
            labels: Vec::new(),
            stash_ref: String::new(),
            published: false,
            parents,
            provisional: false,
        }),
    }
}

fn is_another_worktrees(row: &LogRow) -> bool {
    matches!(row.node, RowNode::Worktree(Whose::Other(_)))
}

fn history() -> Vec<LogRow> {
    let mut b = GraphBuilder::new();
    vec![
        walked(3, &[2], &mut b),
        walked(2, &[1], &mut b),
        walked(1, &[], &mut b),
    ]
}

fn where_they_sit(rows: &[LogRow]) -> Vec<(String, u16, u8)> {
    rows.iter()
        .map(|r| {
            (
                r.oid().expect("a commit's row").to_hex(),
                r.node_lane,
                r.node_color,
            )
        })
        .collect()
}

fn standing(pending: Option<Vec<Oid>>, carried: Vec<Carried>) -> Standing {
    Standing {
        pending,
        carried: Arc::new(carried),
    }
}

/// The commits under the row sit exactly where the walk left them, which
/// is what makes laying out again safe at the moment of publishing.
#[test]
fn the_uncommitted_row_can_be_put_on_a_graph_that_was_walked_without_it() {
    let walked_rows = history();
    let before = where_they_sit(&walked_rows);

    let (laid, _) = lay(
        walked_rows,
        &standing(Some(Vec::new()), Vec::new()),
        Some(oid(3)),
    );

    assert_eq!(laid.len(), 4, "the row was not put on");
    assert_eq!(
        laid[0].node,
        RowNode::Worktree(Whose::Here),
        "the row is not the one at the top"
    );
    assert_eq!(
        where_they_sit(&laid[1..]),
        before,
        "the history moved under the row"
    );
}

#[test]
fn the_uncommitted_row_can_be_taken_off_a_graph_that_was_walked_with_it() {
    let walked_rows = history();
    let before = where_they_sit(&walked_rows);
    let (with_row, _) = lay(
        walked_rows,
        &standing(Some(Vec::new()), Vec::new()),
        Some(oid(3)),
    );

    let (without, _) = lay(with_row, &standing(None, Vec::new()), Some(oid(3)));

    assert_eq!(where_they_sit(&without), before, "the history moved");
}

#[test]
fn a_worktree_is_laid_where_its_reading_puts_it_now() {
    let worktree = |head: u8| Carried {
        name: "seat".into(),
        path: "/tmp/seat".to_string(),
        head: oid(head),
        kinds: Kinds::default(),
        main: false,
    };

    let (was, _) = lay(history(), &standing(None, vec![worktree(1)]), Some(oid(3)));
    let at_one = was
        .iter()
        .position(is_another_worktrees)
        .expect("the worktree drew no row");
    assert_eq!(
        was[at_one + 1].oid(),
        Some(oid(1)),
        "the row is not above the commit its reading names"
    );

    let (now, _) = lay(was, &standing(None, vec![worktree(3)]), Some(oid(3)));
    let at_three = now
        .iter()
        .position(is_another_worktrees)
        .expect("the worktree drew no row after it moved");
    assert_eq!(
        now[at_three + 1].oid(),
        Some(oid(3)),
        "the row stayed on the commit the worktree left"
    );
    assert_eq!(
        now.iter().filter(|r| is_another_worktrees(r)).count(),
        1,
        "the row the last reading drew was kept as well"
    );
}

/// An unborn branch: the row is the whole graph.
#[test]
fn the_row_stands_alone_where_there_is_no_commit_to_leash_to() {
    let (laid, _) = lay(Vec::new(), &standing(Some(Vec::new()), Vec::new()), None);
    assert_eq!(laid.len(), 1);
    assert_eq!(laid[0].node, RowNode::Worktree(Whose::Here));
    assert!(
        laid[0].segments.is_empty(),
        "a leash was drawn to nothing: {:?}",
        laid[0].segments
    );
}

/// The listing learns a worktree committed long before its `status` reading
/// does; until the next reading lands, the stale one draws nothing.
#[test]
fn a_reading_the_listing_has_moved_past_draws_nothing() {
    let reading = |path: &str, head: u8| Carried {
        name: "seat".into(),
        path: path.to_string(),
        head: oid(head),
        kinds: Kinds::default(),
        main: false,
    };
    let readings = vec![reading("/tmp/a", 1), reading("/tmp/b", 2)];

    let listed = std::collections::HashMap::from([
        (super::super::joins::same_path_key("/tmp/a"), oid(1)),
        // b committed since its reading was taken.
        (super::super::joins::same_path_key("/tmp/b"), oid(9)),
    ]);
    let current = still_where_the_listing_says(&readings, &listed);
    assert_eq!(current.len(), 1, "the reading left behind was kept");
    assert_eq!(current[0].path, "/tmp/a");

    let unlisted =
        std::collections::HashMap::from([(super::super::joins::same_path_key("/tmp/a"), oid(1))]);
    assert_eq!(
        still_where_the_listing_says(&readings, &unlisted).len(),
        2,
        "a worktree the listing has not named yet lost its row"
    );
}

/// One worktree's work, as the menu asks it (`RepoSession::carries_work`),
/// is known by the same rule as the rows: a reading the listing has moved
/// past holds none, one the listing has not named yet still does, and a
/// worktree with no reading holds none.
#[test]
fn one_worktrees_work_is_known_where_the_listing_still_says_it_stands() {
    let key = super::super::joins::same_path_key;
    let reading = |path: &str, head: u8| Carried {
        name: "seat".into(),
        path: path.to_string(),
        head: oid(head),
        kinds: Kinds::default(),
        main: false,
    };
    let readings = vec![reading("/tmp/a", 1), reading("/tmp/b", 2)];
    let listed = std::collections::HashMap::from([
        (key("/tmp/a"), oid(1)),
        // b committed since its reading was taken.
        (key("/tmp/b"), oid(9)),
    ]);
    assert!(reads_work_at(&readings, &listed, &key("/tmp/a")));
    assert!(
        reads_work_at(&readings, &listed, &key("\\TMP\\A")),
        "asked by its path's key, as the listing keys it"
    );
    assert!(
        !reads_work_at(&readings, &listed, &key("/tmp/b")),
        "the listing moved past its reading"
    );
    assert!(
        !reads_work_at(&readings, &listed, &key("/tmp/c")),
        "not read"
    );

    let unlisted = std::collections::HashMap::from([(key("/tmp/a"), oid(1))]);
    assert!(
        reads_work_at(&readings, &unlisted, &key("/tmp/b")),
        "taken since the last listing"
    );
}

/// What a graph laid from the readings answers for: every reading the walk
/// placed, and one that was there before the walk began even where the walk
/// did not reach it (below the window). One that came after, on a commit
/// the walk did not reach, is left out — still moved, so walked for.
#[test]
fn a_graph_answers_for_what_it_placed_and_what_its_walk_had_its_chance_at() {
    let reading = |path: &str, head: u8| Carried {
        name: "seat".into(),
        path: path.to_string(),
        head: oid(head),
        kinds: Kinds::default(),
        main: false,
    };
    let record = Walked::of(&history());
    let placed = reading("/tmp/a", 2);
    let below = reading("/tmp/b", 9);
    let late = reading("/tmp/c", 8);

    let all_placed = Arc::new(vec![placed.clone()]);
    assert!(
        Arc::ptr_eq(&accounted(&all_placed, &[], &record), &all_placed),
        "a laying that placed every reading answers for them as laid"
    );

    let standing = Arc::new(vec![placed.clone(), below.clone(), late]);
    let answered = accounted(&standing, std::slice::from_ref(&below), &record);
    assert_eq!(
        answered.as_slice(),
        [placed, below],
        "a reading that came after the walk began, on a commit it did not reach, \
         was taken as drawn"
    );
}

#[test]
fn laying_out_again_rewrites_the_lanes_and_nothing_a_row_says() {
    let mut walked_rows = history();
    let read = walked_rows[1].commit_mut().expect("a commit's row");
    read.published = true;
    read.subject = "the subject the walk read".to_string();

    let (laid, _) = lay(
        walked_rows,
        &standing(Some(Vec::new()), Vec::new()),
        Some(oid(3)),
    );

    let same = laid
        .iter()
        .filter_map(LogRow::commit)
        .find(|r| r.oid == oid(2))
        .expect("the commit was lost");
    assert!(same.published, "the published mark was dropped");
    assert_eq!(same.subject, "the subject the walk read");
}
