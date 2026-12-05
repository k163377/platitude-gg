//! What a menu's `push` row on a branch the worktree is not on stands on
//! (`RefsSnapshot::branch_push`): the toolbar's table, read off the row,
//! the branch's own mark and the counts of where a mark sends it.

use super::super::{BranchItem, RefsSnapshot};
use crate::offers::TreeStanding;
use crate::oid::Oid;
use crate::remote::{BranchPushRemote, PushDefault, PushFacts, PushStanding, PushTrack};

fn oid(byte: u8) -> Oid {
    Oid::from_hex(&[byte; 40]).expect("an oid")
}

fn branch(short: &str, at: u8) -> BranchItem {
    BranchItem {
        short: short.into(),
        full: format!("refs/heads/{short}").into(),
        oid: oid(at),
        has_remote: false,
        is_head: false,
        upstream: "".into(),
        upstream_gone: "".into(),
        upstream_local: "".into(),
        upstream_here: false,
        upstream_oid: None,
        upstream_drifted: false,
        held_elsewhere: false,
        tracked_by: "".into(),
        counts: crate::AheadBehind::default(),
    }
}

/// `short` tracking `upstream`, which is here, `ahead` / `behind` it.
fn tracking(short: &str, upstream: &str, ahead: u32, behind: u32) -> BranchItem {
    BranchItem {
        upstream: upstream.into(),
        counts: crate::AheadBehind { ahead, behind },
        ..branch(short, b'1')
    }
}

fn remote_branch(short: &str, at: u8) -> BranchItem {
    BranchItem {
        full: format!("refs/remotes/{short}").into(),
        ..branch(short, at)
    }
}

/// A repository with `origin` and `fork`, the remote branches named, and
/// `locals` (sorted here, as the listing sorts them). A branch measured
/// against one here tracks `.`, as the listing reads its keys: git names
/// an upstream here under that key alone.
fn snapshot(mut locals: Vec<BranchItem>, remotes: &[(&str, u8)]) -> RefsSnapshot {
    locals.sort_by(|a, b| a.short.cmp(&b.short));
    let mut remotes: Vec<BranchItem> = remotes
        .iter()
        .map(|(short, at)| remote_branch(short, *at))
        .collect();
    remotes.sort_by(|a, b| a.short.cmp(&b.short));
    let upstream_keys = locals
        .iter()
        .filter(|branch| branch.upstream_here)
        .map(|branch| {
            let keys = crate::remote::UpstreamKeys {
                remote: Some(".".to_string()),
                merge: Some(format!("refs/heads/{}", branch.upstream_named())),
            };
            (branch.short.clone(), keys)
        })
        .collect();
    RefsSnapshot {
        locals,
        remotes,
        remote_names: vec!["fork".to_string(), "origin".to_string()],
        upstream_keys,
        ..RefsSnapshot::default()
    }
}

/// What a menu on an open tab reads of `short`'s `push` row, the worktree
/// on `main`.
fn row(at: &RefsSnapshot, short: &str) -> PushFacts {
    at.branch_push(short, "origin", true, &TreeStanding::on("main"))
}

fn marked(branch: &str, remote: &str) -> BranchPushRemote {
    BranchPushRemote {
        branch: branch.to_string(),
        remote: remote.to_string(),
    }
}

#[test]
fn a_tracked_branch_stands_against_its_upstream_as_the_toolbar_would() {
    let at = snapshot(
        vec![
            tracking("ahead", "origin/ahead", 2, 0),
            tracking("behind", "origin/behind", 0, 3),
            tracking("level", "origin/level", 0, 0),
            tracking("split", "origin/trunk", 1, 1),
        ],
        &[
            ("origin/ahead", b'a'),
            ("origin/behind", b'b'),
            ("origin/level", b'c'),
            ("origin/trunk", b'd'),
        ],
    );
    assert_eq!(
        row(&at, "ahead"),
        PushFacts {
            standing: PushStanding::Ready,
            target: Some("origin/ahead".to_string()),
            counts: crate::AheadBehind {
                ahead: 2,
                behind: 0
            },
            lease: Some(oid(b'a')),
            upstream: Some("origin/ahead".to_string()),
        }
    );
    assert_eq!(row(&at, "behind").standing, PushStanding::Behind);
    assert_eq!(row(&at, "level").standing, PushStanding::Clean);
    let split = row(&at, "split");
    assert_eq!(split.standing, PushStanding::Diverged);
    assert_eq!(
        (split.target.as_deref(), split.lease),
        (Some("origin/trunk"), Some(oid(b'd'))),
        "the upstream names the branch over there, and the overwrite is leased to its tip"
    );
}

#[test]
fn a_branch_with_nothing_to_count_against_asks_where_it_goes() {
    let at = snapshot(
        vec![
            branch("fresh", b'1'),
            BranchItem {
                upstream_gone: "origin/gone".into(),
                upstream_local: "".into(),
                ..branch("pruned", b'2')
            },
        ],
        &[],
    );
    let fresh = row(&at, "fresh");
    assert_eq!(fresh.standing, PushStanding::Publish);
    assert_eq!((fresh.upstream, fresh.lease), (None, None));
    let pruned = row(&at, "pruned");
    assert_eq!(pruned.standing, PushStanding::Publish);
    assert_eq!(
        pruned.upstream.as_deref(),
        Some("origin/gone"),
        "the question opens where the branch already points"
    );
    assert_eq!(
        row(&at, "nowhere"),
        PushFacts::default(),
        "no such branch, nothing to send"
    );
}

/// The branch HEAD is on is the toolbar's to push, off the status tick: the
/// snapshot keeps none of its marks or counts, so it answers nothing — HEAD
/// on it as this listing has it, or as the tree does, a listing behind a
/// switch holding the old branch's place.
#[test]
fn the_branch_head_is_on_answers_nothing_here() {
    let at = snapshot(
        vec![
            BranchItem {
                is_head: true,
                ..tracking("main", "origin/main", 2, 0)
            },
            tracking("topic", "origin/topic", 1, 0),
        ],
        &[("origin/main", b'a'), ("origin/topic", b'b')],
    );
    assert_eq!(row(&at, "main"), PushFacts::default());
    assert_eq!(
        at.branch_push("topic", "origin", true, &TreeStanding::on("topic")),
        PushFacts::default(),
        "the tree is on it, the listing not yet"
    );
    assert_eq!(row(&at, "topic").standing, PushStanding::Ready);
}

/// A tab that is not open sends nothing from a row either: the row stands
/// closed, and greys while the menu waits for the opening
/// (`menu::Why::Opening`).
#[test]
fn a_row_on_a_tab_that_is_not_open_stands_closed() {
    let at = snapshot(
        vec![tracking("topic", "origin/topic", 1, 0)],
        &[("origin/topic", b'b')],
    );
    let closed = at.branch_push("topic", "origin", false, &TreeStanding::on("main"));
    assert_eq!(closed.standing, PushStanding::Closed);
}

/// `short` measured against the branch here called `upstream`, `ahead` of
/// it; listed where `listed`, else gone (git's `[gone]`).
fn against_here(short: &str, upstream: &str, ahead: u32, listed: bool) -> BranchItem {
    BranchItem {
        upstream_here: true,
        upstream_oid: listed.then(|| oid(b'1')),
        upstream_gone: if listed { "" } else { upstream }.into(),
        upstream_local: if listed { upstream } else { "" }.into(),
        counts: crate::AheadBehind { ahead, behind: 0 },
        ..branch(short, b'2')
    }
}

/// `remote = .` marked to no remote: nowhere to send it, so the row is the
/// toolbar's `StaysHere` and nothing else — a first push's answer would
/// replace that upstream with a remote one. Gone, it reads as git's
/// `[gone]` anywhere, and the question opens on no remote: the gone name
/// is a branch here's, whatever it looks like.
#[test]
fn a_branch_measured_against_one_here_sends_only_once_that_one_is_gone() {
    let at = snapshot(
        vec![
            branch("main", b'1'),
            against_here("topic", "main", 1, true),
            against_here("orphan", "origin/deleted", 0, false),
        ],
        &[("origin/deleted", b'd')],
    );
    assert_eq!(
        row(&at, "topic"),
        PushFacts {
            standing: PushStanding::StaysHere,
            counts: crate::AheadBehind {
                ahead: 1,
                behind: 0
            },
            ..PushFacts::default()
        }
    );
    let orphan = row(&at, "orphan");
    assert_eq!(
        (orphan.standing, orphan.upstream, orphan.lease),
        (PushStanding::Publish, None, None),
        "not origin's `deleted`, which only shares the name"
    );
}

/// A mark sends a branch measured against one here to a remote all the
/// same — the push names the branch there and leaves the upstream be
/// (`remote::push_spec`) —, so its row is the toolbar's form, not out.
#[test]
fn a_mark_sends_a_branch_measured_against_one_here_where_it_says() {
    let mut at = snapshot(
        vec![branch("main", b'1'), against_here("topic", "main", 1, true)],
        &[],
    );
    at.marks.branch_push_remotes = vec![marked("topic", "origin")];
    let own = row(&at, "topic");
    assert_eq!(
        (own.standing, own.target.as_deref()),
        (PushStanding::Elsewhere, Some("origin/topic")),
        "the branch's own mark"
    );

    at.marks.branch_push_remotes.clear();
    at.marks.origin.push_default = Some(PushDefault {
        remote: "fork".to_string(),
        local: true,
    });
    let repository = row(&at, "topic");
    assert_eq!(
        (repository.standing, repository.target.as_deref()),
        (PushStanding::Elsewhere, Some("fork/topic")),
        "the repository's mark"
    );
}

/// `topic` measured against the branch here called `origin/base`, two
/// commits ahead of it, its own mark on origin: the destination is
/// origin/topic, its counts and tip are what speak, and origin's own
/// `base` — the same short name — plays no part.
#[test]
fn a_branch_here_named_like_a_remote_branch_is_still_a_branch_here() {
    let mut at = snapshot(
        vec![
            branch("origin/base", b'1'),
            against_here("topic", "origin/base", 2, true),
        ],
        &[("origin/base", b'b'), ("origin/topic", b'f')],
    );
    at.marks.branch_push_remotes = vec![marked("topic", "origin")];
    at.push_tracks = vec![(
        "topic".to_string(),
        PushTrack {
            remote: "origin".to_string(),
            tracking: "origin/topic".to_string(),
            counts: crate::AheadBehind::default(),
        },
    )];
    assert_eq!(
        row(&at, "topic"),
        PushFacts {
            standing: PushStanding::Clean,
            target: Some("origin/topic".to_string()),
            counts: crate::AheadBehind::default(),
            lease: Some(oid(b'f')),
            upstream: None,
        },
        "level with origin/topic: nothing to send, however far ahead of the branch here"
    );

    at.marks.branch_push_remotes.clear();
    assert_eq!(
        row(&at, "topic").standing,
        PushStanding::StaysHere,
        "unmarked, it does not go to origin for its upstream's name"
    );
}

/// The branch's own mark, then the repository's: the counts that speak are
/// the destination's, and with no tracking ref there no count speaks.
#[test]
fn a_mark_sends_the_branch_elsewhere_and_its_counts_go_with_it() {
    let mut at = snapshot(
        vec![
            tracking("counted", "origin/counted", 1, 0),
            tracking("unfetched", "origin/unfetched", 1, 0),
            tracking("home", "origin/home", 1, 0),
        ],
        &[
            ("origin/counted", b'a'),
            ("origin/unfetched", b'b'),
            ("origin/home", b'c'),
            ("fork/counted", b'e'),
        ],
    );
    at.marks.branch_push_remotes = vec![
        marked("counted", "fork"),
        marked("home", "origin"),
        marked("unfetched", "fork"),
    ];
    at.push_tracks = vec![(
        "counted".to_string(),
        PushTrack {
            remote: "fork".to_string(),
            tracking: "fork/counted".to_string(),
            counts: crate::AheadBehind {
                ahead: 1,
                behind: 2,
            },
        },
    )];
    assert_eq!(
        row(&at, "counted"),
        PushFacts {
            standing: PushStanding::Diverged,
            target: Some("fork/counted".to_string()),
            counts: crate::AheadBehind {
                ahead: 1,
                behind: 2
            },
            lease: Some(oid(b'e')),
            upstream: Some("origin/counted".to_string()),
        },
        "ready against the upstream, diverged where the push goes, leased to the tip there"
    );
    let unfetched = row(&at, "unfetched");
    assert_eq!(unfetched.standing, PushStanding::Elsewhere);
    assert_eq!(
        (unfetched.target.as_deref(), unfetched.lease),
        (Some("fork/unfetched"), None)
    );
    assert_eq!(
        row(&at, "home").standing,
        PushStanding::Ready,
        "a mark on the upstream's own remote leaves the upstream's counts speaking"
    );

    at.marks.branch_push_remotes.clear();
    at.marks.origin.push_default = Some(PushDefault {
        remote: "fork".to_string(),
        local: true,
    });
    assert_eq!(
        row(&at, "home").standing,
        PushStanding::Elsewhere,
        "the repository's mark sends every branch there"
    );
}

/// The destination counted a read ahead of its row — the counts and the
/// rows are two reads: the standing is the counts', and there is no commit
/// here to lease the overwrite to (`remote::PushForce::WithTrackingLease`).
#[test]
fn counts_ahead_of_their_row_stand_with_nothing_to_lease_to() {
    let mut at = snapshot(
        vec![tracking("counted", "origin/counted", 1, 0)],
        &[("origin/counted", b'a')],
    );
    at.marks.branch_push_remotes = vec![marked("counted", "fork")];
    at.push_tracks = vec![(
        "counted".to_string(),
        PushTrack {
            remote: "fork".to_string(),
            tracking: "fork/counted".to_string(),
            counts: crate::AheadBehind {
                ahead: 1,
                behind: 2,
            },
        },
    )];
    let facts = row(&at, "counted");
    assert_eq!(
        (facts.standing, facts.target.as_deref(), facts.lease),
        (PushStanding::Diverged, Some("fork/counted"), None)
    );
}

/// Counts read before a mark moved — repeated by a read that could not
/// tell — are about where the branch no longer goes: nothing speaks.
#[test]
fn counts_against_where_a_mark_used_to_send_the_branch_speak_for_nothing() {
    let mut at = snapshot(
        vec![tracking("counted", "origin/counted", 1, 0)],
        &[("origin/counted", b'a'), ("fork/counted", b'e')],
    );
    at.remote_names.push("mirror".to_string());
    at.marks.branch_push_remotes = vec![marked("counted", "mirror")];
    at.push_tracks = vec![(
        "counted".to_string(),
        PushTrack {
            remote: "fork".to_string(),
            tracking: "fork/counted".to_string(),
            counts: crate::AheadBehind {
                ahead: 1,
                behind: 2,
            },
        },
    )];
    assert_eq!(
        row(&at, "counted"),
        PushFacts {
            standing: PushStanding::Elsewhere,
            target: Some("mirror/counted".to_string()),
            counts: crate::AheadBehind::default(),
            lease: None,
            upstream: Some("origin/counted".to_string()),
        },
        "not an overwrite of mirror leased to fork's tip"
    );
}

/// What a row's press sends is decided off the same listing the row draws
/// from (`RefsSnapshot::branch_push_spec`): where the branch tracks — the
/// merge's name over there, its upstream left as it is —, where its own
/// mark sends it under its own name, and nothing where it tracks nothing —
/// the row asks where it goes, and the question sends —, for the branch
/// the worktree is on, or one the listing does not hold.
#[test]
fn a_rows_press_sends_where_its_listing_decides() {
    use crate::remote::{PushForce, RemoteBranch, UpstreamKeys};
    let mut at = snapshot(
        vec![
            branch("main", b'1'),
            tracking("topic", "origin/work", 1, 0),
            branch("fresh", b'1'),
        ],
        &[("origin/work", b'2')],
    );
    at.upstream_keys = vec![(
        "topic".into(),
        UpstreamKeys {
            remote: Some("origin".into()),
            merge: Some("refs/heads/work".into()),
        },
    )];
    let on_main = TreeStanding::on("main");
    let sent = |at: &RefsSnapshot, short: &str| {
        at.branch_push_spec(short, "origin", PushForce::None, &on_main)
            .map(|spec| (spec.target, spec.set_upstream))
    };
    let far = |remote: &str, branch: &str| RemoteBranch {
        remote: remote.to_string(),
        branch: branch.to_string(),
    };
    assert_eq!(sent(&at, "topic"), Some((far("origin", "work"), false)));
    assert_eq!(sent(&at, "fresh"), None, "it asks where it goes");
    assert_eq!(sent(&at, "main"), None, "the toolbar's");
    assert_eq!(sent(&at, "gone"), None, "not in the listing");
    at.marks.branch_push_remotes = vec![marked("topic", "fork")];
    assert_eq!(sent(&at, "topic"), Some((far("fork", "topic"), false)));
}

/// The label a row draws (`branch_push`) and what its press sends
/// (`branch_push_spec`), read off one listing over every arrangement of the
/// branch's mark and what it tracks: the press goes where the label names
/// and lands on the ref the label names — under a fetch refspec that files
/// the upstream elsewhere too —, and sends nothing where the row asks where
/// it goes or names nowhere.
#[test]
fn a_rows_press_goes_and_lands_where_its_label_names() {
    use crate::remote::{PushForce, TrackingRef, UpstreamKeys};
    let keys = |remote: &str, merge: &str| UpstreamKeys {
        remote: Some(remote.into()),
        merge: Some(merge.into()),
    };
    // (what the listing holds of `topic`, its keys, whether the remote
    // branch it tracks is filed under the default refspec's name)
    let tracked = [
        (
            tracking("topic", "origin/trunk", 1, 0),
            Some(keys("origin", "refs/heads/trunk")),
            true,
        ),
        (
            tracking("topic", "copy/trunk", 1, 0),
            Some(keys("origin", "refs/heads/trunk")),
            false,
        ),
        (
            against_here("topic", "base", 1, true),
            Some(keys(".", "refs/heads/base")),
            true,
        ),
        // A remote-tracking ref set by hand under `.`: drawn as the remote
        // branch, its commit read off that row (`RefJoins::upstream_commit`),
        // and a push by the keys stays here.
        (
            BranchItem {
                upstream_oid: Some(oid(b'2')),
                ..tracking("topic", "origin/trunk", 1, 0)
            },
            Some(keys(".", "refs/remotes/origin/trunk")),
            true,
        ),
        (branch("topic", b'2'), None, true),
    ];
    let on_main = TreeStanding::on("main");
    for (item, upstream_keys, default_named) in tracked {
        for mark in ["", "fork", "origin"] {
            let mut at = snapshot(
                vec![branch("main", b'1'), branch("base", b'1'), item.clone()],
                &[
                    ("origin/trunk", b'2'),
                    ("copy/trunk", b'2'),
                    ("fork/topic", b'3'),
                ],
            );
            at.upstream_keys = upstream_keys
                .clone()
                .map(|keys| ("topic".into(), keys))
                .into_iter()
                .collect();
            if !mark.is_empty() {
                at.marks.branch_push_remotes = vec![marked("topic", mark)];
            }
            // Filed elsewhere and marked to its own remote, the upstream's
            // name is cut as another remote's, and the label names where a
            // mark elsewhere would send it: the exception
            // `PushMarks::upstream_name` leaves as it is.
            if !default_named && mark == "origin" {
                continue;
            }
            let what = format!("{:?} marked {mark:?}", item.upstream);
            let facts = row(&at, "topic");
            let sent = at.branch_push_spec("topic", "origin", PushForce::None, &on_main);
            match (facts.target.as_deref(), sent) {
                (Some(label), Some(sent)) => {
                    assert!(!facts.standing.asks(), "{what}: the question sends");
                    assert_eq!(sent.lands, TrackingRef::listed(label), "{what}");
                    if default_named {
                        assert_eq!(sent.target.to_string(), label, "{what}");
                    }
                }
                (_, None) => {
                    assert!(
                        facts.target.is_none() || facts.standing.asks(),
                        "{what}: the label names {:?}, the press sends nothing",
                        facts.target
                    );
                    assert!(
                        upstream_keys.is_none() || mark.is_empty(),
                        "{what}: a branch that tracks somewhere, marked, sends"
                    );
                }
                (None, Some(sent)) => panic!("{what}: sent to {} under no label", sent.target),
            }
        }
    }
}
