//! Which commits a delete takes off the graph, and how what stays is laid
//! out without them.

use std::collections::HashSet;
use std::sync::Arc;

use super::super::leaving::{Going, Holders, doomed, footer_without};
use super::super::model::LabelIndex;
use super::super::relay::Standing;
use super::super::relay::{Walked, lay_walked};
use super::super::{
    BranchItem, CommitNode, Footer, LabelKind, LogRow, RefLabel, RefsSnapshot, RelaidRow, RowNode,
    RowPrint, Showing, Whose,
};
use crate::graph::GraphBuilder;
use crate::hiding::Hiding;
use crate::oid::Oid;

fn oid(n: u8) -> Oid {
    Oid::from_hex_str(&format!("{n:02x}").repeat(20)).unwrap()
}

/// Rows as a walk gives them, children first: `(id, parents, stash)`.
fn walk(rows: &[(u8, &[u8], bool)]) -> Vec<LogRow> {
    let mut builder = GraphBuilder::new();
    rows.iter()
        .map(|(id, parents, stash)| {
            let mine = oid(*id);
            let parents: Box<[Oid]> = parents.iter().map(|p| oid(*p)).collect();
            let g = builder.push_ids(&mine, &parents, *stash);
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
                    time: 1_700_000_000 + i64::from(*id),
                    subject: format!("commit {id:02x}"),
                    body: String::new(),
                    labels: Vec::new(),
                    stash_ref: if *stash {
                        "stash@{0}".to_string()
                    } else {
                        String::new()
                    },
                    published: false,
                    parents,
                    provisional: false,
                }),
            }
        })
        .collect()
}

/// main: 1 ─ 2 ─ 3; topic forks at 2: 4 ─ 5. The walk puts the topic's tip
/// first.
fn forked() -> Vec<(u8, &'static [u8], bool)> {
    vec![
        (5, &[4], false),
        (3, &[2], false),
        (4, &[2], false),
        (2, &[1], false),
        (1, &[], false),
    ]
}

fn ids(set: &HashSet<Oid>) -> Vec<u8> {
    let mut out: Vec<u8> = (1..=9).filter(|n| set.contains(&oid(*n))).collect();
    out.sort_unstable();
    out
}

fn gone(rows: &[(u8, &[u8], bool)], tips: &[u8], held: &[u8]) -> Vec<u8> {
    let walked = Walked::of(&walk(rows));
    let tips: Vec<Oid> = tips.iter().map(|n| oid(*n)).collect();
    let held: HashSet<Oid> = held.iter().map(|n| oid(*n)).collect();
    ids(&doomed(&walked, &tips, |oid, stash| {
        stash || held.contains(oid)
    }))
}

#[test]
fn a_branch_of_its_own_goes_down_to_where_it_forked() {
    assert_eq!(gone(&forked(), &[5], &[3]), [4, 5]);
}

#[test]
fn a_commit_another_name_stands_on_stays_and_so_does_all_below_it() {
    assert_eq!(gone(&forked(), &[5], &[3, 5]), Vec::<u8>::new());
    assert_eq!(
        gone(&forked(), &[5], &[3, 4]),
        [5],
        "only the tip went: a name holds its parent"
    );
}

/// A branch stacked on the one going holds it through its own commits,
/// though no name stands on the commits in between.
#[test]
fn a_commit_a_kept_branch_reaches_stays() {
    let mut stacked = vec![(6, &[5][..], false)];
    stacked.extend(forked());
    assert_eq!(gone(&stacked, &[5], &[3, 6]), Vec::<u8>::new());
}

/// A stash is a starting point of the walk: taken on the branch going, it
/// holds the commit it was taken on.
#[test]
fn a_stash_holds_the_commit_it_was_taken_on() {
    let mut stashed = vec![(7, &[4][..], true)];
    stashed.extend(forked());
    assert_eq!(gone(&stashed, &[5], &[3]), [5]);
}

/// Two deletes out at once each take their own.
#[test]
fn two_names_leaving_take_both_runs() {
    assert_eq!(gone(&forked(), &[5, 3], &[]), [1, 2, 3, 4, 5]);
    assert_eq!(gone(&forked(), &[5, 3], &[1]), [2, 3, 4, 5]);
}

fn label(text: &str, kind: LabelKind) -> RefLabel {
    RefLabel {
        text: text.into(),
        kind,
        has_remote: false,
        is_head: false,
        here: true,
        remote: String::new(),
        held_elsewhere: false,
        locked: false,
        main: false,
    }
}

/// A local branch as the snapshot lists it, measured against `upstream`.
fn branch(short: &str, upstream: &str, drifted: bool) -> BranchItem {
    BranchItem {
        short: short.into(),
        full: format!("refs/heads/{short}").into(),
        oid: oid(5),
        has_remote: !upstream.is_empty(),
        is_head: false,
        upstream: upstream.into(),
        upstream_gone: crate::Name::default(),
        upstream_local: crate::Name::default(),
        upstream_here: false,
        upstream_oid: None,
        upstream_drifted: drifted,
        held_elsewhere: false,
        tracked_by: crate::Name::default(),
        counts: crate::AheadBehind::default(),
    }
}

/// What stands, the graph hiding `keys`.
fn holders(locals: Vec<BranchItem>, keys: &[&str]) -> Holders {
    Holders {
        snapshot: Some(Arc::new(RefsSnapshot {
            locals,
            ..RefsSnapshot::default()
        })),
        head_tip: None,
        incoming: Vec::new(),
        detached: Vec::new(),
        shown_tips: Vec::new(),
        showing: Showing {
            hiding: Arc::new(Hiding::from_keys(keys.iter().copied())),
            shown: None,
        },
    }
}

/// Whether commit 5, wearing `chips`, stays while `leaving` goes.
fn held(holders: &Holders, chips: Vec<RefLabel>, leaving: &[&str]) -> bool {
    let labels = LabelIndex::from_pairs(chips.into_iter().map(|chip| (oid(5), chip)).collect());
    let going = Going {
        refs: leaving.iter().copied().collect(),
        ..Going::default()
    };
    holders.hold(&oid(5), false, &labels, &going)
}

/// An upstream on the same commit holds the commit when only the local
/// branch goes, ridden on its chip or not.
#[test]
fn an_upstream_on_the_same_commit_holds_until_it_goes_too() {
    let chip = || {
        vec![RefLabel {
            has_remote: true,
            ..label("topic", LabelKind::LocalBranch)
        }]
    };
    let folded = holders(vec![branch("topic", "origin/topic", false)], &[]);
    assert!(held(&folded, chip(), &["refs/heads/topic"]));
    assert!(
        !held(
            &folded,
            chip(),
            &["refs/heads/topic", "refs/remotes/origin/topic"]
        ),
        "Delete both takes both"
    );
    let alone = holders(
        vec![branch("topic", "origin/topic", false)],
        &["refs/remotes/origin/"],
    );
    assert!(held(&alone, chip(), &[]));
    assert!(
        !held(&alone, chip(), &["refs/heads/topic"]),
        "the upstream is hidden: the walk does not start from it"
    );
    // Drifted, the remote branch is a chip on a row of its own.
    let drifted = holders(vec![branch("topic", "origin/topic", true)], &[]);
    assert!(!held(&drifted, chip(), &["refs/heads/topic"]));
    assert!(held(
        &drifted,
        vec![label("origin/topic", LabelKind::RemoteBranch)],
        &["refs/heads/topic"]
    ));
}

/// A tag starts the walk only where this repository holds it and the
/// graph walks tags at all.
#[test]
fn a_tag_holds_only_where_the_walk_starts_from_it() {
    let shown = holders(Vec::new(), &[]);
    assert!(held(&shown, vec![label("v1", LabelKind::Tag)], &[]));
    assert!(!held(
        &shown,
        vec![label("v1", LabelKind::Tag)],
        &["refs/tags/v1"]
    ));
    let theirs = RefLabel {
        here: false,
        ..label("v1", LabelKind::Tag)
    };
    assert!(!held(&shown, vec![theirs], &[]), "a tag only a remote has");
    assert!(
        !held(
            &holders(Vec::new(), &["refs/tags/"]),
            vec![label("v1", LabelKind::Tag)],
            &[]
        ),
        "the tags are not walked"
    );
    // The one hidden tag a click put on the graph is walked from.
    let mut one = holders(Vec::new(), &["refs/tags/"]);
    one.showing.shown = Some("refs/tags/v1".into());
    assert!(held(&one, vec![label("v1", LabelKind::Tag)], &[]));
    assert!(!held(
        &one,
        vec![label("v1", LabelKind::Tag)],
        &["refs/tags/v1"]
    ));
    assert!(
        !held(&one, vec![label("v2", LabelKind::Tag)], &[]),
        "another tag is still not walked"
    );
}

/// A stash and a worktree on no branch start the walk only where the rules
/// leave them on the graph.
#[test]
fn a_hidden_stash_or_worktree_holds_nothing() {
    let none = LabelIndex::default();
    let nothing = Going::default();
    let shut = Holders {
        detached: vec![("c:/work/spike".to_string(), oid(5))],
        ..holders(Vec::new(), &["stashes/", "worktrees/c:/work/spike"])
    };
    assert!(!shut.hold(&oid(5), false, &none, &nothing));
    assert!(!shut.hold(&oid(5), true, &none, &nothing));
}

#[test]
fn head_a_stash_a_merge_side_and_a_worktree_hold_what_they_stand_on() {
    let none = LabelIndex::default();
    let nothing = Going::default();
    let plain = holders(Vec::new(), &[]);
    assert!(!plain.hold(&oid(5), false, &none, &nothing));
    assert!(plain.hold(&oid(5), true, &none, &nothing), "a stash");
    assert!(held(&plain, vec![label("HEAD", LabelKind::Head)], &[]));
    for standing in [
        Holders {
            head_tip: Some(oid(5)),
            ..holders(Vec::new(), &[])
        },
        Holders {
            incoming: vec![oid(5)],
            ..holders(Vec::new(), &[])
        },
        Holders {
            detached: vec![("c:/work/spike".to_string(), oid(5))],
            ..holders(Vec::new(), &[])
        },
        Holders {
            shown_tips: vec![oid(5)],
            ..holders(Vec::new(), &[])
        },
    ] {
        assert!(standing.hold(&oid(5), false, &none, &nothing));
    }
}

/// A worktree on no branch is known by where it is: its chip names the folder
/// alone, which two worktrees can share.
#[test]
fn a_worktree_going_lets_go_of_its_commit_and_another_on_it_holds_on() {
    let none = LabelIndex::default();
    let going = Going {
        worktrees: ["c:/work/spike"].into(),
        ..Going::default()
    };
    let alone = Holders {
        detached: vec![("c:/work/spike".to_string(), oid(5))],
        ..holders(Vec::new(), &[])
    };
    assert!(!alone.hold(&oid(5), false, &none, &going));
    let beside = Holders {
        detached: vec![
            ("c:/work/spike".to_string(), oid(5)),
            ("c:/other/spike".to_string(), oid(5)),
        ],
        ..holders(Vec::new(), &[])
    };
    assert!(beside.hold(&oid(5), false, &none, &going));
    assert!(
        !held(
            &holders(Vec::new(), &[]),
            vec![label("spike", LabelKind::Worktree)],
            &[]
        ),
        "the chip says nothing the listing does not: a worktree gone from it holds nothing"
    );
}

/// A stash going lets go of its own row; another stash's row still holds.
#[test]
fn a_stash_going_lets_go_of_its_row() {
    let none = LabelIndex::default();
    let going = Going {
        stashes: [oid(7)].into(),
        ..Going::default()
    };
    let plain = holders(Vec::new(), &[]);
    assert!(!plain.hold(&oid(7), true, &none, &going));
    assert!(plain.hold(&oid(6), true, &none, &going));
}

/// The stash's row goes, and the commits only it reached with it.
#[test]
fn a_stash_dropped_takes_its_row_and_what_only_it_reached() {
    let mut stashed = vec![(7, &[4][..], true)];
    stashed.extend(forked());
    let walked = Walked::of(&walk(&stashed));
    let going = Going {
        stashes: [oid(7)].into(),
        ..Going::default()
    };
    let plain = holders(Vec::new(), &[]);
    let labels = LabelIndex::default();
    let named = |names: &[u8]| -> Vec<u8> {
        let named: HashSet<Oid> = names.iter().map(|n| oid(*n)).collect();
        ids(&doomed(&walked, &[oid(7)], |at, stash| {
            named.contains(at) || plain.hold(at, stash, &labels, &going)
        }))
    };
    assert_eq!(named(&[3, 5]), [7], "the topic's 5 reaches 4");
    // The topic gone before it: the stash was all that held 4 on screen.
    let mut orphaned = vec![(7, &[4][..], true)];
    orphaned.extend([
        (3, &[2][..], false),
        (4, &[2][..], false),
        (2, &[1][..], false),
        (1, &[][..], false),
    ]);
    let walked = Walked::of(&walk(&orphaned));
    let gone = doomed(&walked, &[oid(7)], |at, stash| {
        *at == oid(3) || plain.hold(at, stash, &labels, &going)
    });
    assert_eq!(ids(&gone), [4, 7]);
}

#[test]
fn the_footer_counts_fewer_only_where_the_window_held_every_commit() {
    let gone: HashSet<Oid> = [oid(4), oid(5)].into();
    let whole = Footer {
        walked: 7,
        truncated: false,
    };
    let full = Footer {
        walked: 2000,
        truncated: true,
    };
    assert_eq!(footer_without(whole, &gone).walked, 5);
    assert_eq!(footer_without(full, &gone), full);
}

fn no_standing() -> Standing {
    Standing {
        pending: None,
        carried: Arc::new(Vec::new()),
    }
}

/// What stays is laid as a walk that never saw the commits would lay it:
/// the lanes a fresh builder gives the same rows.
#[test]
fn what_stays_is_laid_as_if_the_commits_had_never_been_walked() {
    let walked = Walked::of(&walk(&forked()));
    let gone: HashSet<Oid> = [oid(5), oid(4)].into();

    let laid = lay_walked(
        &walked,
        &no_standing(),
        None,
        &gone,
        &LabelIndex::default(),
        &Showing::default(),
    );

    let fresh = walk(&[(3, &[2], false), (2, &[1], false), (1, &[], false)]);
    let moved: Vec<_> = laid
        .rows
        .iter()
        .map(|row| match row {
            RelaidRow::Moved { oid, lanes, .. } => (
                oid.to_hex(),
                lanes.row,
                lanes.node_lane,
                lanes.node_color,
                lanes.segments.clone(),
            ),
            RelaidRow::Made(row) => panic!("nothing stands to be made: {row:?}"),
        })
        .collect();
    let expected: Vec<_> = fresh
        .iter()
        .map(|row| {
            (
                row.oid().expect("a commit's row").to_hex(),
                row.row,
                row.node_lane,
                row.node_color,
                row.segments.clone(),
            )
        })
        .collect();
    assert_eq!(moved, expected);
    assert_eq!(
        laid.prints,
        fresh.iter().map(RowPrint::of).collect::<Vec<_>>(),
        "the walk behind the delete would find this a changed picture"
    );
}

/// Nothing going lays out what the walk drew, to the print: the delete
/// refused puts back exactly the screen it took from.
#[test]
fn nothing_going_lays_out_the_walk_itself() {
    let rows = walk(&forked());
    let laid = lay_walked(
        &Walked::of(&rows),
        &no_standing(),
        None,
        &HashSet::new(),
        &LabelIndex::default(),
        &Showing::default(),
    );
    assert_eq!(
        laid.prints,
        rows.iter().map(RowPrint::of).collect::<Vec<_>>()
    );
}

/// This window's uncommitted row is made again on top, where the walk
/// puts it, whatever went from under it.
#[test]
fn the_uncommitted_row_is_made_again_on_top() {
    let walked = Walked::of(&walk(&forked()));
    let laid = lay_walked(
        &walked,
        &Standing {
            pending: Some(Vec::new()),
            carried: Arc::new(Vec::new()),
        },
        Some(oid(3)),
        &[oid(5), oid(4)].into(),
        &LabelIndex::default(),
        &Showing::default(),
    );
    assert!(
        matches!(&laid.rows[0], RelaidRow::Made(row) if row.node == RowNode::Worktree(Whose::Here)),
        "{:?}",
        laid.rows[0]
    );
    assert_eq!(laid.rows.len(), 4, "the row and the three commits left");
}
