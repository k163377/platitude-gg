//! The refs join: what the sidebar and the graph chips are built from,
//! and what one join costs at scale.

#![expect(
    clippy::print_stdout,
    reason = "the scale measurement reports its number to whoever ran it"
)]

use super::super::joins::{RefJoins, WorktreeHolders, build_label_map, build_snapshot};
use super::super::*;
use crate::hiding::{Hiding, TAGS};
use crate::offers::{BranchFar, TagDeleteHeld, TagFar, TagSides, Tracks};
use crate::remote::AdvertisedTag;

/// A graph that hides `keys`.
fn hides(keys: &[&str]) -> Showing {
    Showing {
        hiding: Arc::new(Hiding::from_keys(keys.iter().copied())),
        shown: None,
    }
}

/// The names of the chips commit `at` wears.
fn worn(map: &LabelIndex, at: u8, showing: &Showing) -> Vec<String> {
    let chips = map.labels_of(&oid(at), showing);
    chips.iter().map(|label| label.text.to_string()).collect()
}

/// One worktree: no branch is held anywhere else.
fn held_by_nobody() -> WorktreeHolders {
    WorktreeHolders::default()
}

fn tag(name: &str, commit: Oid, annotated: bool) -> RefEntry {
    RefEntry {
        name: crate::Name::from(format!("refs/tags/{name}")),
        short: crate::Name::from(name),
        kind: RefNamespace::Tag,
        target: commit,
        peeled: annotated.then_some(commit),
        upstream: None,
        is_head: false,
        created_unix: 0,
        counts: crate::AheadBehind::default(),
        tracks: None,
        merge: None,
    }
}

fn branch(name: &str, commit: Oid) -> RefEntry {
    RefEntry {
        name: crate::Name::from(format!("refs/heads/{name}")),
        short: crate::Name::from(name),
        kind: RefNamespace::LocalBranch,
        target: commit,
        peeled: None,
        upstream: None,
        is_head: false,
        created_unix: 0,
        counts: crate::AheadBehind::default(),
        tracks: None,
        merge: None,
    }
}

fn oid(byte: u8) -> Oid {
    Oid::from_hex_str(&format!("{byte:02x}").repeat(20)).expect("valid sha")
}

fn head_at(commit: Oid) -> HeadState {
    HeadState {
        branch: Some("main".to_string()),
        oid: Some(commit),
        detached: false,
        kept: None,
    }
}

fn index_of(remote: &str, tags: Vec<AdvertisedTag>) -> std::sync::Arc<RemoteTagIndex> {
    std::sync::Arc::new(RemoteTagIndex::build(
        tags.into_iter()
            .map(|t| (t.name, t.commit, t.annotated, crate::Name::from(remote))),
    ))
}

/// A drifted pair is two rows on the graph, and the menu's rows that
/// reach the remote read this to say why (デザイン規約 §左メニューの所作 の削除の表).
#[test]
fn a_branch_says_whether_its_reading_stands_on_the_same_commit() {
    let tracking = |commit: Oid| RefEntry {
        name: crate::Name::from("refs/remotes/origin/main"),
        short: crate::Name::from("origin/main"),
        kind: RefNamespace::RemoteBranch,
        target: commit,
        peeled: None,
        upstream: None,
        is_head: false,
        created_unix: 0,
        counts: crate::AheadBehind::default(),
        tracks: None,
        merge: None,
    };
    let mut main = branch("main", oid(1));
    main.upstream = Some(crate::Name::from("refs/remotes/origin/main"));
    let remote_tags = index_of("origin", Vec::new());
    let held = held_by_nobody();

    let agreed = vec![main.clone(), tracking(oid(1))];
    let joins = RefJoins::new(&agreed, &held);
    let snapshot = build_snapshot(&agreed, &head_at(oid(1)), &remote_tags, &joins);
    assert_eq!(snapshot.locals[0].upstream, "origin/main");
    assert!(!snapshot.locals[0].upstream_drifted);

    let apart = vec![main, tracking(oid(2))];
    let joins = RefJoins::new(&apart, &held);
    let snapshot = build_snapshot(&apart, &head_at(oid(1)), &remote_tags, &joins);
    assert_eq!(
        snapshot.locals[0].upstream, "origin/main",
        "the reading it speaks for is the same one wherever it stands"
    );
    assert!(snapshot.locals[0].upstream_drifted);
}

/// What a branch's card reads of its upstream (`RefsSnapshot::branch_far`):
/// where the reading stands, an upstream of any kind and whether it is
/// gone, and a remote to name one on.
#[test]
fn a_branchs_card_reads_where_its_upstream_stands() {
    let tracking = |short: &str, commit: Oid| RefEntry {
        name: crate::Name::from(format!("refs/remotes/{short}")),
        short: crate::Name::from(short),
        kind: RefNamespace::RemoteBranch,
        target: commit,
        peeled: None,
        upstream: None,
        is_head: false,
        created_unix: 0,
        counts: crate::AheadBehind::default(),
        tracks: None,
        merge: None,
    };
    let tracks = |name: &str, upstream: &str| RefEntry {
        upstream: Some(crate::Name::from(format!("refs/remotes/{upstream}"))),
        ..branch(name, oid(1))
    };
    let refs = vec![
        tracks("main", "origin/main"),
        tracks("side", "origin/side"),
        tracks("gone", "origin/gone"),
        RefEntry {
            counts: crate::AheadBehind {
                ahead: 2,
                behind: 0,
            },
            ..tracks("mine", "origin/side")
        },
        branch("plain", oid(1)),
        RefEntry {
            upstream: Some(crate::Name::from("refs/heads/main")),
            ..branch("local", oid(1))
        },
        tracking("origin/main", oid(2)),
        tracking("origin/side", oid(1)),
    ];
    let held = held_by_nobody();
    let joins = RefJoins::new(&refs, &held);
    let remote_tags = index_of("origin", Vec::new());
    let mut snapshot = build_snapshot(&refs, &head_at(oid(1)), &remote_tags, &joins);
    snapshot.remote_names = vec!["origin".to_string()];
    let far = |tracks| BranchFar {
        tracks,
        has_remote: true,
        ahead: 0,
    };

    assert_eq!(snapshot.branch_far("main"), far(Tracks::Drifted));
    assert_eq!(snapshot.branch_far("side"), far(Tracks::Together));
    assert_eq!(
        snapshot.branch_far("gone"),
        far(Tracks::Gone),
        "a gone upstream names no reading and is there to take off"
    );
    assert_eq!(snapshot.branch_far("plain"), far(Tracks::Nothing));
    assert_eq!(
        snapshot.branch_far("mine").ahead,
        2,
        "what the branch has that its reading lacks"
    );
    assert_eq!(
        snapshot.branch_far("local"),
        far(Tracks::Here),
        "a branch here as the upstream is no reading, and not gone"
    );
    assert_eq!(
        snapshot.branch_far("never"),
        far(Tracks::Nothing),
        "the remotes are the repository's, whichever name is asked"
    );
    snapshot.remote_names.clear();
    assert!(!snapshot.branch_far("main").has_remote);
}

/// The upstream setting read from the other end: a remote-tracking row
/// carries the branch measured against it and its counts, for its opened
/// lines (デザイン規約 §左メニューの所作). A matching name alone joins
/// nothing, as in git (`refs::RemoteBranches::spoken_for`).
#[test]
fn a_reading_carries_the_branch_that_is_measured_against_it() {
    let tracking = |short: &str| RefEntry {
        name: crate::Name::from(format!("refs/remotes/{short}")),
        short: crate::Name::from(short),
        kind: RefNamespace::RemoteBranch,
        target: oid(1),
        peeled: None,
        upstream: None,
        is_head: false,
        created_unix: 0,
        counts: crate::AheadBehind::default(),
        tracks: None,
        merge: None,
    };
    let mut main = branch("main", oid(2));
    main.upstream = Some(crate::Name::from("refs/remotes/origin/main"));
    main.counts.ahead = 2;
    main.counts.behind = 1;
    // Matches `fork/side` by name only: a different branch.
    let stray = branch("side", oid(2));

    let refs = vec![main, stray, tracking("origin/main"), tracking("fork/side")];
    let held = held_by_nobody();
    let joins = RefJoins::new(&refs, &held);
    let snapshot = build_snapshot(
        &refs,
        &head_at(oid(2)),
        &index_of("origin", Vec::new()),
        &joins,
    );
    let read = |short: &str| {
        snapshot
            .remote_named(short)
            .expect("the listing holds this reading")
    };
    assert_eq!(read("origin/main").tracked_by, "main");
    assert_eq!(
        (
            read("origin/main").counts.ahead,
            read("origin/main").counts.behind
        ),
        (2, 1),
        "the measurement is the branch's, read from the far side"
    );
    assert_eq!(read("fork/side").tracked_by, "");
    assert_eq!(
        (
            read("fork/side").counts.ahead,
            read("fork/side").counts.behind
        ),
        (0, 0)
    );
    assert_eq!(
        snapshot.local_named("main").expect("the branch").tracked_by,
        "",
        "the setting reads one way on this side"
    );
}

/// An upstream pruned away while the configuration still names it (git's
/// `[gone]`): the name must survive the join, as it is all the row can
/// say (デザイン規約 §左メニューの所作). An upstream configured
/// `remote = .` names a branch here, so nothing is gone.
#[test]
fn a_branch_keeps_the_name_of_an_upstream_that_is_not_here() {
    let remote_tags = index_of("origin", Vec::new());
    let held = held_by_nobody();

    let mut pruned = branch("release-1.2", oid(1));
    pruned.upstream = Some(crate::Name::from("refs/remotes/origin/release-1.2"));
    let alone = vec![pruned];
    let joins = RefJoins::new(&alone, &held);
    let snapshot = build_snapshot(&alone, &head_at(oid(1)), &remote_tags, &joins);
    assert_eq!(
        snapshot.locals[0].upstream, "",
        "there is no reading to speak for"
    );
    assert!(!snapshot.locals[0].has_remote);
    assert_eq!(snapshot.locals[0].upstream_gone, "origin/release-1.2");
    assert_eq!(snapshot.locals[0].upstream_local, "");

    let mut tracks_a_branch_here = branch("topic", oid(1));
    tracks_a_branch_here.upstream = Some(crate::Name::from("refs/heads/main"));
    let here = vec![branch("main", oid(1)), tracks_a_branch_here];
    let joins = RefJoins::new(&here, &held);
    let snapshot = build_snapshot(&here, &head_at(oid(1)), &remote_tags, &joins);
    assert_eq!(
        snapshot.locals[1].upstream_gone, "",
        "the ref it names is a branch in this listing"
    );
    assert_eq!(
        snapshot.locals[1].upstream_local, "main",
        "and it is named, as the other two name theirs"
    );
    assert_eq!(snapshot.locals[1].upstream, "", "no reading to speak for");

    // The branch here deleted: gone, by its short name.
    let mut lost = branch("topic", oid(1));
    lost.upstream = Some(crate::Name::from("refs/heads/base"));
    let alone = vec![lost];
    let joins = RefJoins::new(&alone, &held);
    let snapshot = build_snapshot(&alone, &head_at(oid(1)), &remote_tags, &joins);
    assert_eq!(snapshot.locals[0].upstream_gone, "base");
    assert_eq!(snapshot.locals[0].upstream_local, "");
}

/// The cloud is on a chip exactly while its upstream stands on its row,
/// folded into it or beside it (デザイン規約 §グラフ行のダブルクリック); drifted, neither
/// row wears one, while the sidebar still says the branch has a remote.
#[test]
fn the_graph_cloud_on_a_branch_says_its_upstream_is_on_the_row() {
    let tracking = |remote: &str, commit: Oid| RefEntry {
        name: crate::Name::from(format!("refs/remotes/{remote}/main")),
        short: crate::Name::from(format!("{remote}/main")),
        kind: RefNamespace::RemoteBranch,
        target: commit,
        peeled: None,
        upstream: None,
        is_head: false,
        created_unix: 0,
        counts: crate::AheadBehind::default(),
        tracks: None,
        merge: None,
    };
    let tracks_main = |name: &str, commit: Oid| RefEntry {
        upstream: Some(crate::Name::from("refs/remotes/origin/main")),
        tracks: Some(crate::Name::from("origin")),
        merge: Some(crate::Name::from("refs/heads/main")),
        ..branch(name, commit)
    };
    let main = tracks_main("main", oid(1));
    let remote_tags = index_of("origin", Vec::new());
    let held = held_by_nobody();

    let agreed = vec![main.clone(), tracking("origin", oid(1))];
    let joins = RefJoins::new(&agreed, &held);
    let map = build_label_map(&agreed, &head_at(oid(1)), &remote_tags, &joins);
    let folded = map.labels_of(&oid(1), &Showing::default());
    assert_eq!(folded.len(), 1, "one chip between the two: {folded:?}");
    assert!(folded[0].has_remote, "the cloud stands for what it folded");

    let apart = vec![main.clone(), tracking("origin", oid(2))];
    let joins = RefJoins::new(&apart, &held);
    let map = build_label_map(&apart, &head_at(oid(1)), &remote_tags, &joins);
    let ours = map.labels_of(&oid(1), &Showing::default());
    assert!(!ours[0].has_remote, "the remote is not on this row");
    let theirs = map.labels_of(&oid(2), &Showing::default());
    assert_eq!(theirs[0].text, "origin/main", "the unfolded remote's chip");
    assert!(!theirs[0].has_remote);
    let snapshot = build_snapshot(&apart, &head_at(oid(1)), &remote_tags, &joins);
    assert!(
        snapshot.locals[0].has_remote,
        "the sidebar answers the wider question: the name is out there"
    );

    // No upstream: a same-named remote on the same commit is still a
    // different branch — nothing folds or is badged.
    let mut loose = branch("main", oid(1));
    loose.upstream = None;
    let untracked = vec![loose, tracking("origin", oid(1))];
    let joins = RefJoins::new(&untracked, &held);
    let map = build_label_map(&untracked, &head_at(oid(1)), &remote_tags, &joins);
    let chips = map.labels_of(&oid(1), &Showing::default());
    assert_eq!(chips.len(), 2, "two branches, two chips: {chips:?}");
    assert!(
        chips.iter().all(|c| !c.has_remote),
        "no upstream, so nothing here has a remote: {chips:?}"
    );
    let snapshot = build_snapshot(&untracked, &head_at(oid(1)), &remote_tags, &joins);
    assert!(
        !snapshot.locals[0].has_remote,
        "and the sidebar says the same — git reports no tracking branch either"
    );

    // A branch started from `origin/main` tracks it under another name, and
    // lists ahead of `main`: the remote keeps its own chip, the branch level
    // with it wears the cloud, and the reading is still `main`'s.
    let started = vec![
        tracks_main("investigate", oid(1)),
        tracks_main("main", oid(2)),
        tracking("origin", oid(1)),
    ];
    let joins = RefJoins::new(&started, &held);
    let map = build_label_map(&started, &head_at(oid(2)), &remote_tags, &joins);
    let chips = map.labels_of(&oid(1), &Showing::default());
    assert_eq!(
        chips.len(),
        2,
        "investigate and origin/main, each its own: {chips:?}"
    );
    let clouded = |text: &str| {
        chips
            .iter()
            .find(|c| c.text == text)
            .unwrap_or_else(|| panic!("{text} is on the row: {chips:?}"))
            .has_remote
    };
    assert!(clouded("investigate"), "its upstream is on the row");
    assert!(!clouded("origin/main"));
    let snapshot = build_snapshot(&started, &head_at(oid(2)), &remote_tags, &joins);
    let investigate = snapshot
        .locals
        .iter()
        .find(|b| b.short == "investigate")
        .expect("investigate is listed");
    assert!(
        investigate.has_remote && !investigate.upstream_drifted,
        "the sidebar still reads investigate's upstream, level with it"
    );
    assert_eq!(
        snapshot.remotes[0].tracked_by, "main",
        "the reading is measured against the branch carrying its name"
    );
}

/// One bit for both halves: a chip offering a move the row refused would
/// be two answers to one question.
#[test]
fn a_branch_another_worktree_holds_is_marked_on_the_row_and_the_chip() {
    let refs = vec![branch("main", oid(1)), branch("feature/topic-a", oid(2))];
    let remote_tags = index_of("origin", Vec::new());
    let mut held = WorktreeHolders::default();
    held.branches.insert("feature/topic-a".to_string(), false);
    let joins = RefJoins::new(&refs, &held);

    let snapshot = build_snapshot(&refs, &head_at(oid(1)), &remote_tags, &joins);
    let topic = snapshot
        .locals
        .iter()
        .find(|b| b.short == "feature/topic-a")
        .expect("the branch is listed");
    assert!(topic.held_elsewhere);
    // The worktree this session is in never reaches the set, so the branch
    // the reader is standing on is not marked (`note_worktree_holders`).
    let main = snapshot
        .locals
        .iter()
        .find(|b| b.short == "main")
        .expect("the branch is listed");
    assert!(!main.held_elsewhere);

    let map = build_label_map(&refs, &head_at(oid(1)), &remote_tags, &joins);
    assert!(map.labels_of(&oid(2), &Showing::default())[0].held_elsewhere);
    assert!(!map.labels_of(&oid(1), &Showing::default())[0].held_elsewhere);
    assert!(
        !map.labels_of(&oid(2), &Showing::default())[0].locked,
        "the worktree holding it was not locked, so the chip wears no padlock"
    );
}

/// The lock rides with the held mark: one lookup answers both
/// (デザイン規約 §ref の種別).
#[test]
fn a_locked_worktree_puts_the_padlock_on_the_branch_it_holds() {
    let refs = vec![branch("main", oid(1)), branch("hotfix/urgent", oid(2))];
    let remote_tags = index_of("origin", Vec::new());
    let mut held = WorktreeHolders::default();
    held.branches.insert("hotfix/urgent".to_string(), true);
    let joins = RefJoins::new(&refs, &held);

    let map = build_label_map(&refs, &head_at(oid(1)), &remote_tags, &joins);
    let chip = &map.labels_of(&oid(2), &Showing::default())[0];
    assert!(chip.held_elsewhere && chip.locked);
    let here = &map.labels_of(&oid(1), &Showing::default())[0];
    assert!(!here.held_elsewhere && !here.locked);
}

/// No ref there could carry the mark a held branch's chip wears.
#[test]
fn a_worktree_standing_on_no_branch_gets_a_chip_of_its_own() {
    let refs = vec![branch("main", oid(1)), tag("v1", oid(2), false)];
    let remote_tags = index_of("origin", Vec::new());
    let mut held = WorktreeHolders::default();
    held.detached.push(super::super::joins::DetachedCheckout {
        oid: oid(2),
        name: crate::Name::const_new("spike"),
        locked: true,
        path: "c:/work/spike".to_string(),
        main: false,
    });
    let joins = RefJoins::new(&refs, &held);
    let map = build_label_map(&refs, &head_at(oid(1)), &remote_tags, &joins);

    let run = map.labels_of(&oid(2), &Showing::default());
    let worktree = run
        .iter()
        .find(|l| l.kind == LabelKind::Worktree)
        .expect("the worktree is on the row it is standing on");
    assert_eq!(worktree.text.as_str(), "spike");
    assert!(!worktree.held_elsewhere, "it names no branch to be holding");
    assert!(
        worktree.locked,
        "the padlock is the worktree's, whether or not it has a branch out"
    );
    assert!(
        !map.labels_of(&oid(1), &Showing::default())
            .iter()
            .any(|l| l.kind == LabelKind::Worktree)
    );
    assert!(
        map.labels_of(&oid(2), &hides(&[TAGS]))
            .iter()
            .any(|l| l.kind == LabelKind::Worktree),
        "hiding the tags takes the tag and leaves the worktree"
    );
    assert!(!worktree.main, "a linked worktree's chip wears the tree");
}

/// A worktree's chip says its folder's name alone: of two on one commit
/// called alike, hiding one leaves the other's to stand.
#[test]
fn of_two_worktrees_called_alike_the_one_drawn_keeps_its_chip() {
    let refs = vec![branch("main", oid(1))];
    let detached = |path: &str| super::super::joins::DetachedCheckout {
        oid: oid(2),
        name: crate::Name::const_new("app"),
        locked: false,
        path: path.to_string(),
        main: false,
    };
    let held = WorktreeHolders {
        detached: vec![detached("c:/a/app"), detached("c:/b/app")],
        ..WorktreeHolders::default()
    };
    let joins = RefJoins::new(&refs, &held);
    let map = build_label_map(&refs, &head_at(oid(1)), &index_of("origin", vec![]), &joins);

    for hidden in ["worktrees/c:/a/app", "worktrees/c:/b/app"] {
        assert_eq!(worn(&map, 2, &hides(&[hidden])), ["app", "app"]);
    }
    let both = hides(&["worktrees/c:/a/app", "worktrees/c:/b/app"]);
    assert!(worn(&map, 2, &both).is_empty());
}

/// The repository's own worktree, detached while this window stands in a
/// linked one, says so on its chip: the house instead of the tree.
#[test]
fn the_repositorys_own_worktree_standing_on_no_branch_says_it_is_home() {
    let refs = vec![branch("main", oid(1))];
    let remote_tags = index_of("origin", Vec::new());
    let mut held = WorktreeHolders::default();
    held.detached.push(super::super::joins::DetachedCheckout {
        oid: oid(2),
        name: crate::Name::const_new("repo"),
        locked: false,
        path: "c:/work/repo".to_string(),
        main: true,
    });
    let joins = RefJoins::new(&refs, &held);
    let map = build_label_map(&refs, &head_at(oid(1)), &remote_tags, &joins);

    let run = map.labels_of(&oid(2), &Showing::default());
    let worktree = run
        .iter()
        .find(|l| l.kind == LabelKind::Worktree)
        .expect("the worktree is on the row it is standing on");
    assert!(worktree.main);
    assert!(
        map.labels_of(&oid(1), &Showing::default())
            .iter()
            .all(|l| !l.main),
        "and no other chip says it"
    );
}

/// `set-url` moves no ref, so the join key must move for it or the held
/// snapshot is resent with the old URL — and a refspec added, or the rows
/// keep their old owners.
#[test]
fn a_changed_remote_url_or_refspec_moves_the_join_key() {
    let remotes = |url: &str, fetch: &[&str]| crate::remote::Remotes {
        list: vec![crate::remote::Remote {
            name: "origin".to_string(),
            fetch_url: url.to_string(),
            push_url: url.to_string(),
            fetch: fetch.iter().map(|spec| (*spec).to_string()).collect(),
        }],
        marks: crate::remote::KeptMarks::default(),
    };
    let default = ["+refs/heads/*:refs/remotes/origin/*"];
    assert_ne!(
        joins::join_key(1, 0, 0, &remotes("https://old.example/repo", &default)),
        joins::join_key(1, 0, 0, &remotes("https://new.example/repo", &default)),
    );
    assert_ne!(
        joins::join_key(1, 0, 0, &remotes("https://old.example/repo", &default)),
        joins::join_key(1, 0, 0, &remotes("https://old.example/repo", &[])),
    );
}

/// Finishing a half-set origin mark changes `checkout.defaultRemote`
/// alone, and that change must take away the row offering it.
#[test]
fn a_moved_checkout_mark_moves_the_join_key() {
    let remotes = |checkout: Option<&str>| crate::remote::Remotes {
        list: Vec::new(),
        marks: crate::remote::KeptMarks {
            origin: crate::remote::OriginMarks {
                push_default: None,
                checkout_default: checkout.map(str::to_string),
            },
            branch_push_remotes: Vec::new(),
        },
    };
    assert_ne!(
        joins::join_key(1, 0, 0, &remotes(None)),
        joins::join_key(1, 0, 0, &remotes(Some("fork"))),
    );
}

/// A branch's own push mark moves no ref, and the menu of that branch
/// reads where its push goes off the snapshot.
#[test]
fn a_moved_branch_push_mark_moves_the_join_key() {
    let remotes = |remote: &str| crate::remote::Remotes {
        marks: crate::remote::KeptMarks {
            branch_push_remotes: vec![crate::remote::BranchPushRemote {
                branch: "topic".to_string(),
                remote: remote.to_string(),
            }],
            ..crate::remote::KeptMarks::default()
        },
        ..crate::remote::Remotes::default()
    };
    assert_ne!(
        joins::join_key(1, 0, 0, &remotes("origin")),
        joins::join_key(1, 0, 0, &remotes("fork")),
    );
}

/// The local label carries the cloud; the remote's reading adds no chip.
#[test]
fn an_agreed_tag_gets_one_label() {
    let refs = vec![tag("v1", oid(1), false)];
    let remote_tags = index_of(
        "origin",
        vec![AdvertisedTag {
            name: crate::Name::const_new("v1"),
            commit: oid(1),
            annotated: false,
        }],
    );
    let nobody = held_by_nobody();
    let joins = RefJoins::new(&refs, &nobody);
    let map = build_label_map(&refs, &head_at(oid(1)), &remote_tags, &joins);
    let labels = map.labels_of(&oid(1), &Showing::default());
    assert_eq!(labels.len(), 1, "one name, one chip: {labels:?}");
    assert!(labels[0].has_remote, "the cloud says the remote has it");
    assert!(labels[0].here);

    let snapshot = build_snapshot(&refs, &head_at(oid(1)), &remote_tags, &joins);
    assert_eq!(snapshot.tags.len(), 1, "the sidebar lists the name once");
    assert!(snapshot.tags[0].here && snapshot.tags[0].has_remote);
}

/// The row that is not here says whose reading it is.
#[test]
fn a_drifted_tag_stands_on_both_rows() {
    let refs = vec![tag("v1", oid(1), false)];
    let remote_tags = index_of(
        "origin",
        vec![AdvertisedTag {
            name: crate::Name::const_new("v1"),
            commit: oid(2),
            annotated: false,
        }],
    );
    let nobody = held_by_nobody();
    let joins = RefJoins::new(&refs, &nobody);
    let map = build_label_map(&refs, &head_at(oid(1)), &remote_tags, &joins);
    let ours = map.labels_of(&oid(1), &Showing::default());
    assert!(ours[0].here);
    assert!(
        !ours[0].has_remote,
        "the two rows are the drift; a cloud here would answer for the wrong one"
    );
    let theirs = map.labels_of(&oid(2), &Showing::default());
    assert!(!theirs.is_empty(), "the remote's reading");
    assert!(!theirs[0].here);
    assert_eq!(theirs[0].remote, "origin");
    assert!(!theirs[0].has_remote, "and the far half goes bare with it");

    let snapshot = build_snapshot(&refs, &head_at(oid(1)), &remote_tags, &joins);
    assert_eq!(snapshot.tags.len(), 1);
    assert!(snapshot.tags[0].here);
    assert!(
        snapshot.tags[0].has_remote,
        "the sidebar answers the wider question: the name is out there"
    );
}

/// On the rows that stay too: a tag on a commit a branch also reaches is
/// the chip the walk cannot take away.
#[test]
fn a_section_hidden_whole_takes_its_chips_off_the_rows_that_stay() {
    let refs = vec![
        branch("main", oid(1)),
        tag("v1", oid(1), false),
        tag("islet", oid(2), false),
    ];
    let nobody = held_by_nobody();
    let joins = RefJoins::new(&refs, &nobody);
    let map = build_label_map(&refs, &head_at(oid(1)), &index_of("origin", vec![]), &joins);

    assert_eq!(worn(&map, 1, &Showing::default()), ["main", "v1"]);
    let none = hides(&[TAGS]);
    assert_eq!(worn(&map, 1, &none), ["main"]);
    assert!(
        worn(&map, 2, &none).is_empty(),
        "a commit nothing but a tag names carries no chip at all"
    );
    let carried: Vec<Oid> = map.commits(&none).map(|(commit, _)| commit).collect();
    assert_eq!(
        carried,
        vec![oid(1)],
        "a commit cut down to no chips is not one of the commits carrying them"
    );
    assert_eq!(map.undrawn_tips(&none), vec![oid(1), oid(2)]);
    assert!(map.undrawn_tips(&Showing::default()).is_empty());
}

/// The one thing a click put on the graph past the rules keeps its chip,
/// wherever it stands among the commit's others, and nothing else comes
/// back with it.
#[test]
fn the_hidden_ref_shown_keeps_its_chip_alone() {
    let refs = vec![
        branch("main", oid(1)),
        tag("v0", oid(1), false),
        tag("v1", oid(1), false),
        tag("v2", oid(1), false),
        tag("islet", oid(2), false),
    ];
    let nobody = held_by_nobody();
    let joins = RefJoins::new(&refs, &nobody);
    let map = build_label_map(&refs, &head_at(oid(1)), &index_of("origin", vec![]), &joins);
    let showing = |key: &str| Showing {
        shown: Some(key.into()),
        ..hides(&[TAGS])
    };

    let v1 = showing("refs/tags/v1");
    assert_eq!(worn(&map, 1, &v1), ["main", "v1"], "between two not drawn");
    assert!(
        worn(&map, 2, &v1).is_empty(),
        "another tag's commit stays bare"
    );
    let islet = showing("refs/tags/islet");
    assert_eq!(worn(&map, 2, &islet), ["islet"], "a commit only it names");
    assert_eq!(worn(&map, 1, &islet), ["main"]);
    let carried: Vec<Oid> = map.commits(&islet).map(|(commit, _)| commit).collect();
    assert_eq!(carried, vec![oid(1), oid(2)]);

    assert_eq!(
        map.tips_of("refs/tags/islet"),
        vec![oid(2)],
        "where the walk starts from it"
    );
    assert!(map.tips_of("refs/tags/nope").is_empty());
    assert!(
        map.tips_of("refs/heads/islet").is_empty(),
        "a branch of that name is another ref"
    );
}

/// A remote's reading of a tag is no start for the walk, as `--tags` takes
/// none: only where this repository holds it.
#[test]
fn a_hidden_tag_shown_is_walked_from_where_it_is_here() {
    let refs = vec![branch("main", oid(1)), tag("v1", oid(1), false)];
    let remote_tags = index_of(
        "origin",
        vec![AdvertisedTag {
            name: crate::Name::const_new("v1"),
            commit: oid(2),
            annotated: false,
        }],
    );
    let nobody = held_by_nobody();
    let joins = RefJoins::new(&refs, &nobody);
    let map = build_label_map(&refs, &head_at(oid(1)), &remote_tags, &joins);
    let v1 = Showing {
        shown: Some("refs/tags/v1".into()),
        ..hides(&[TAGS])
    };

    assert_eq!(map.tips_of("refs/tags/v1"), vec![oid(1)]);
    assert!(
        !map.labels_of(&oid(2), &v1).is_empty(),
        "the remote's reading keeps its chip, on a row drawn for something else"
    );
    // Where the history keeps the tag up: on every chip of it, the
    // remote's reading's too (`RepoSession::reading_at`).
    let mut on = map.worn_on("refs/tags/v1");
    on.sort();
    assert_eq!(on, vec![oid(1), oid(2)]);
    assert_eq!(
        map.undrawn_tips(&hides(&[TAGS])),
        vec![oid(1)],
        "a reading over there held no row to begin with"
    );
}

/// A tag only a remote has is a TAGS row too: its chip is all it shows,
/// and where it keeps the tag up — no start for the walk.
#[test]
fn a_tag_only_a_remote_has_is_worn_where_it_reads() {
    let refs = vec![branch("main", oid(1))];
    let remote_tags = index_of(
        "origin",
        vec![AdvertisedTag {
            name: crate::Name::const_new("v9"),
            commit: oid(1),
            annotated: false,
        }],
    );
    let nobody = held_by_nobody();
    let joins = RefJoins::new(&refs, &nobody);
    let map = build_label_map(&refs, &head_at(oid(1)), &remote_tags, &joins);

    assert!(map.tips_of("refs/tags/v9").is_empty());
    assert_eq!(map.worn_on("refs/tags/v9"), vec![oid(1)]);
}

/// The branch HEAD is on keeps its chip whatever the rules say, and a
/// remote branch whose chip a hidden local branch carried stands as a chip
/// of its own: hiding one name does not take the other off the row.
#[test]
fn a_hidden_ref_wears_no_chip_but_heads_own() {
    let tracked = |name: &str, commit: Oid| RefEntry {
        upstream: Some(crate::Name::from(format!("refs/remotes/origin/{name}"))),
        tracks: Some(crate::Name::from("origin")),
        merge: Some(crate::Name::from(format!("refs/heads/{name}"))),
        ..branch(name, commit)
    };
    let reading = |name: &str, commit: Oid| RefEntry {
        name: crate::Name::from(format!("refs/remotes/origin/{name}")),
        short: crate::Name::from(format!("origin/{name}")),
        kind: RefNamespace::RemoteBranch,
        ..branch(name, commit)
    };
    let refs = vec![
        tracked("feature/a", oid(2)),
        branch("main", oid(1)),
        branch("topic", oid(1)),
        reading("feature/a", oid(2)),
    ];
    let nobody = held_by_nobody();
    let joins = RefJoins::new(&refs, &nobody);
    let map = build_label_map(&refs, &head_at(oid(1)), &index_of("origin", vec![]), &joins);

    let locals = hides(&["refs/heads/"]);
    assert_eq!(worn(&map, 1, &locals), ["main"], "where HEAD is");
    assert_eq!(worn(&map, 2, &locals), ["origin/feature/a"]);
    assert!(map.undrawn_tips(&locals).contains(&oid(2)));
    assert_eq!(map.worn_on("refs/remotes/origin/feature/a"), vec![oid(2)]);

    let remotes = hides(&["refs/remotes/origin/"]);
    assert_eq!(worn(&map, 2, &remotes), ["feature/a"], "the local stays");
    assert_eq!(map.undrawn_tips(&remotes), vec![oid(2)]);

    let both = hides(&["refs/heads/feature/", "refs/remotes/"]);
    assert!(worn(&map, 2, &both).is_empty());
}

/// A name only a remote has reaches no graph row, so the sidebar is
/// where it can be read at all.
#[test]
fn a_tag_only_a_remote_has_is_listed_and_marked() {
    let refs = vec![tag("v1", oid(1), false)];
    let remote_tags = index_of(
        "origin",
        vec![AdvertisedTag {
            name: crate::Name::const_new("v9"),
            commit: oid(9),
            annotated: true,
        }],
    );
    let nobody = held_by_nobody();
    let joins = RefJoins::new(&refs, &nobody);
    let snapshot = build_snapshot(&refs, &head_at(oid(1)), &remote_tags, &joins);
    let v9 = snapshot
        .tags
        .iter()
        .find(|t| t.short == "v9")
        .expect("listed");
    assert!(!v9.here && v9.has_remote && v9.annotated);
    assert_eq!(v9.created_unix, 0, "an advertisement carries no date");
}

/// What a tag row opens on, answered off the index rather than the rows
/// (デザイン規約 §左メニューの所作). One row per name however many remotes
/// have it, so four shapes: two carriers agreeing, one carrier elsewhere
/// than here, no carrier, and a name only a remote has.
///
/// The readings are weighed against the reference remote (the one tag
/// rows act on), never the local tag — the copy here is one opinion among
/// them.
#[test]
fn the_snapshot_says_which_remotes_carry_a_tag() {
    let refs = vec![
        branch("main", oid(1)),
        tag("v1", oid(1), false),
        tag("v2", oid(2), false),
        tag("v3-local", oid(1), false),
    ];
    let remote_tags = std::sync::Arc::new(RemoteTagIndex::build(
        [
            ("v1", oid(1), "origin"),
            ("v1", oid(1), "fork"),
            // Elsewhere than here: a carrier all the same.
            ("v2", oid(5), "fork"),
            ("v9", oid(9), "origin"),
        ]
        .into_iter()
        .map(|(name, commit, remote)| {
            (
                crate::Name::from(name),
                commit,
                false,
                crate::Name::from(remote),
            )
        }),
    ));
    let nobody = held_by_nobody();
    let joins = RefJoins::new(&refs, &nobody);
    let snapshot = build_snapshot(&refs, &head_at(oid(1)), &remote_tags, &joins);

    assert_eq!(
        snapshot.tag_remotes("v1", "origin"),
        vec![("fork", false), ("origin", false)],
        "both carriers, each said once and in name order, neither apart"
    );
    assert_eq!(
        snapshot.tag_remotes("v2", "origin"),
        vec![("fork", false)],
        "nobody stands apart from a reading the reference does not have"
    );
    assert!(
        snapshot.tag_remotes("v3-local", "origin").is_empty(),
        "a tag nobody out there has opens on nothing"
    );
    assert_eq!(
        snapshot.tag_remotes("v9", "origin"),
        vec![("origin", false)],
        "a name only a remote has is a row of its own, and says whose"
    );
    assert!(snapshot.tag_remotes("never", "origin").is_empty());

    // With the other carrier as reference; the local tag has no say.
    assert_eq!(
        snapshot.tag_remotes("v2", "fork"),
        vec![("fork", false)],
        "the reference never stands apart from itself"
    );
}

/// Every reading but the reference's is apart, including the one this
/// repository has.
#[test]
fn the_carriers_of_a_tag_stand_apart_from_the_reference_alone() {
    let refs = vec![branch("main", oid(1)), tag("v1", oid(3), false)];
    let remote_tags = std::sync::Arc::new(RemoteTagIndex::build(
        [
            ("v1", oid(2), "origin"),
            ("v1", oid(3), "fork"),
            ("v1", oid(4), "mirror"),
        ]
        .into_iter()
        .map(|(name, commit, remote)| {
            (
                crate::Name::from(name),
                commit,
                false,
                crate::Name::from(remote),
            )
        }),
    ));
    let nobody = held_by_nobody();
    let joins = RefJoins::new(&refs, &nobody);
    let snapshot = build_snapshot(&refs, &head_at(oid(1)), &remote_tags, &joins);

    assert_eq!(
        snapshot.tag_remotes("v1", "origin"),
        vec![("fork", true), ("mirror", true), ("origin", false)],
        "the reading here (fork's) is apart like any other"
    );
}

/// A snapshot over `refs` and the remotes' readings as
/// `(name, commit, remote)`.
fn read_with(refs: &[RefEntry], readings: &[(&str, u8, &str)]) -> RefsSnapshot {
    let remote_tags = std::sync::Arc::new(RemoteTagIndex::build(readings.iter().map(
        |(name, commit, remote)| {
            (
                crate::Name::from(*name),
                oid(*commit),
                false,
                crate::Name::from(*remote),
            )
        },
    )));
    let nobody = held_by_nobody();
    let joins = RefJoins::new(refs, &nobody);
    build_snapshot(refs, &head_at(oid(1)), &remote_tags, &joins)
}

/// The same test for one reading by its commit: the copy here (asked with
/// its own commit) and the reading a graph row carries (asked with that
/// row's). The reference decides wherever it carries the name.
#[test]
fn a_reading_of_a_tag_is_apart_where_the_reference_has_it_elsewhere() {
    let refs = [branch("main", oid(1)), tag("v1", oid(3), false)];
    let snapshot = read_with(
        &refs,
        &[("v1", 2, "origin"), ("v1", 3, "fork"), ("v1", 4, "mirror")],
    );

    assert!(
        snapshot.tag_apart_at("v1", oid(3), "origin"),
        "the copy here stands where origin does not"
    );
    assert!(
        snapshot.tag_apart_at("v1", oid(4), "origin"),
        "so does a reading only another remote carries"
    );
    assert!(
        !snapshot.tag_apart_at("v1", oid(2), "origin"),
        "the reference's own reading is never apart"
    );
    assert!(
        !snapshot.tag_apart_at("v1", oid(3), "fork"),
        "against fork, the copy here agrees"
    );
    assert_eq!(snapshot.tag_weighed_against("v1", "origin"), ["origin"]);
    assert!(!snapshot.tag_apart_at("never", oid(2), "origin"));
    assert!(snapshot.tag_weighed_against("never", "origin").is_empty());
}

/// Without the reference among them, the remotes decide by agreeing: one
/// commit among them is the right one, whoever carries it, and the
/// sentence names every one of them.
#[test]
fn remotes_that_agree_decide_where_the_reference_is_silent() {
    let refs = [branch("main", oid(1)), tag("v2", oid(2), false)];
    let snapshot = read_with(&refs, &[("v2", 5, "fork"), ("v2", 5, "mirror")]);

    assert!(
        snapshot.tag_apart_at("v2", oid(2), "origin"),
        "the copy here stands off the commit both remotes agree on"
    );
    assert!(
        !snapshot.tag_apart_at("v2", oid(5), "origin"),
        "and the remotes that agree are not apart"
    );
    assert_eq!(
        snapshot.tag_remotes("v2", "origin"),
        vec![("fork", false), ("mirror", false)]
    );
    assert_eq!(
        snapshot.tag_weighed_against("v2", "origin"),
        ["fork", "mirror"]
    );
}

/// Remotes that disagree with no reference among them leave no right
/// reading: every holder stands apart, the copy here included.
#[test]
fn remotes_that_disagree_without_the_reference_put_every_holder_apart() {
    let refs = [branch("main", oid(1)), tag("v3", oid(5), false)];
    let snapshot = read_with(&refs, &[("v3", 5, "fork"), ("v3", 6, "mirror")]);

    assert!(
        snapshot.tag_apart_at("v3", oid(5), "origin"),
        "the copy here, though it stands where fork does"
    );
    assert!(snapshot.tag_apart_at("v3", oid(6), "origin"));
    assert_eq!(
        snapshot.tag_remotes("v3", "origin"),
        vec![("fork", true), ("mirror", true)]
    );
    assert!(
        snapshot.tag_weighed_against("v3", "origin").is_empty(),
        "nobody to name"
    );
}

/// Unasked, a delete reaches the reference, else the one remote carrying
/// the name; with several and no reference, no remote can be named.
#[test]
fn a_tag_delete_reaches_the_reference_or_the_only_carrier() {
    let snapshot = read_with(
        &[branch("main", oid(1))],
        &[
            ("both", 2, "origin"),
            ("both", 3, "fork"),
            ("solo", 2, "fork"),
            ("pair", 2, "fork"),
            ("pair", 2, "mirror"),
        ],
    );

    assert_eq!(snapshot.tag_delete_target("both", "origin"), Some("origin"));
    assert_eq!(snapshot.tag_delete_target("solo", "origin"), Some("fork"));
    assert_eq!(
        snapshot.tag_delete_target("pair", "origin"),
        None,
        "two carriers agreeing are still two remotes to pick from"
    );
    assert_eq!(snapshot.tag_delete_target("never", "origin"), None);
}

/// A chip names one remote on its own only where it draws that one
/// remote's reading — not the copy here, not a reading two remotes share.
#[test]
fn a_chip_names_the_one_remote_whose_reading_it_draws() {
    let refs = [branch("main", oid(1)), tag("v1", oid(3), false)];
    let snapshot = read_with(
        &refs,
        &[
            ("v1", 2, "origin"),
            ("v1", 3, "fork"),
            ("v1", 4, "mirror"),
            ("v1", 4, "backup"),
        ],
    );

    assert_eq!(snapshot.tag_aim_at("v1", oid(2)), Some("origin"));
    assert_eq!(
        snapshot.tag_aim_at("v1", oid(3)),
        None,
        "that chip is the copy here, which fork happens to agree with"
    );
    assert_eq!(
        snapshot.tag_aim_at("v1", oid(4)),
        None,
        "two remotes' reading"
    );
    assert_eq!(snapshot.tag_aim_at("v1", oid(9)), None);
}

/// What a tag's menu stands on, for each way the rows reaching over there
/// are decided (デザイン規約 §左メニューの所作 の削除の表).
#[test]
fn a_tag_menu_reaches_the_remote_it_can_name() {
    let refs = [
        branch("main", oid(1)),
        tag("moved", oid(3), false),
        tag("pair-here", oid(2), false),
    ];
    let snapshot = read_with(
        &refs,
        &[
            ("moved", 2, "origin"),
            ("moved", 3, "fork"),
            ("theirs", 5, "fork"),
            ("pair-here", 2, "fork"),
            ("pair-here", 4, "mirror"),
        ],
    );

    // The reference reached, off the commit here: the plain rows are
    // held back and the push is the leased one.
    let moved = snapshot.tag_menu("moved", "origin", "");
    assert_eq!(moved.far.push_remote, "origin");
    assert_eq!(moved.lease, Some(oid(2)));
    assert_eq!(moved.reach, "origin");
    assert_eq!(moved.far.held_back, TagDeleteHeld::Drifted);
    assert!(!moved.row_goes, "the copy here stays");

    // Named on its own, fork takes every row, and agrees with here.
    let aimed = snapshot.tag_menu("moved", "origin", "fork");
    assert_eq!(aimed.far.push_remote, "fork");
    assert_eq!(aimed.lease, None);
    assert_eq!(aimed.reach, "fork");
    assert_eq!(aimed.far.held_back, TagDeleteHeld::No);

    // Named on its own, origin is reached drifted or not.
    let pointed = snapshot.tag_menu("moved", "origin", "origin");
    assert_eq!(pointed.far.held_back, TagDeleteHeld::No);
    assert_eq!(pointed.lease, Some(oid(2)));

    // Only fork has it and nothing here does: fork is reached, and the
    // row goes with the one reading there is.
    let theirs = snapshot.tag_menu("theirs", "origin", "");
    assert_eq!(theirs.far.push_remote, "origin");
    assert_eq!(theirs.reach, "fork");
    assert_eq!(theirs.far.held_back, TagDeleteHeld::No);
    assert!(theirs.row_goes);

    // Two remotes, no reference: none can be named unasked.
    let pair = snapshot.tag_menu("pair-here", "origin", "");
    assert_eq!(pair.reach, "");
    assert_eq!(pair.far.held_back, TagDeleteHeld::Unnamed);
    assert_eq!(pair.carriers, ["fork", "mirror"]);
    assert!(!pair.row_goes);
}

/// What the card's rows read over there comes with the menu
/// (`TagMenuFacts::far`): the sides the name stands on, where the push
/// goes, and why the deletes are held back.
#[test]
fn a_tag_menu_hands_its_card_what_the_rows_read_over_there() {
    let refs = [
        branch("main", oid(1)),
        tag("moved", oid(3), false),
        tag("mine", oid(3), false),
    ];
    let snapshot = read_with(&refs, &[("moved", 2, "origin"), ("theirs", 5, "fork")]);

    assert_eq!(
        snapshot.tag_menu("moved", "origin", "").far,
        TagFar {
            sides: Some(TagSides::Both),
            push_remote: "origin".into(),
            held_back: TagDeleteHeld::Drifted,
        }
    );
    assert_eq!(
        snapshot.tag_menu("mine", "origin", "").far.sides,
        Some(TagSides::Here)
    );
    assert_eq!(
        snapshot.tag_menu("theirs", "origin", "").far.sides,
        Some(TagSides::Remote)
    );
    assert_eq!(
        snapshot.tag_menu("never", "origin", "").far.sides,
        None,
        "no tag of the name is listed"
    );
    assert!(
        !snapshot.tag_menu("mine", "", "").far.has_remote(),
        "no remote for the push to go to"
    );
}

/// Times one `publish_refs` join — what every poll tick does on top of
/// the two git reads. How to run it and the record:
/// `ci/baseline/refs-join-windows-x64.md`.
#[test]
#[ignore = "needs _PGG_PERF_REPO pointed at a large repository"]
fn refs_join_at_scale() {
    let repo = std::env::var("_PGG_PERF_REPO").unwrap_or_else(|_| ".".to_string());
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(&repo)
        .args([
            "for-each-ref",
            refs::REFS_FORMAT_ARG,
            "refs/heads",
            "refs/remotes",
            "refs/tags",
        ])
        .output()
        .expect("git for-each-ref");
    let refs = refs::parse_refs(&out.stdout);
    let head = head_at(refs.first().map(RefEntry::commit_oid).unwrap_or(oid(0)));

    // What a remote carrying every tag this repository has would
    // advertise — the steady state once a fetch has been through.
    let remote_tags = index_of(
        "origin",
        refs.iter()
            .filter(|r| r.kind == RefNamespace::Tag)
            .map(|r| AdvertisedTag {
                name: r.short.clone(),
                commit: r.commit_oid(),
                annotated: r.peeled.is_some(),
            })
            .collect(),
    );

    // waits(measured): printed for the record, judged by nothing
    let started = Instant::now();
    let nobody = held_by_nobody();
    let joins = RefJoins::new(&refs, &nobody);
    let snapshot = build_snapshot(&refs, &head, &remote_tags, &joins);
    let labels = build_label_map(&refs, &head, &remote_tags, &joins);
    println!(
        "refs={} tags={} remote_branches={} | one publish_refs join: {:.1} ms \
         ({} sidebar tags, {} labelled commits)",
        refs.len(),
        refs.iter().filter(|r| r.kind == RefNamespace::Tag).count(),
        refs.iter()
            .filter(|r| r.kind == RefNamespace::RemoteBranch)
            .count(),
        started.elapsed().as_secs_f64() * 1000.0,
        snapshot.tags.len(),
        labels.len(),
    );
}

/// The chips wear the HEAD the record names, whichever read brought it:
/// the branch HEAD moved to is bold and first on its commit, the one it
/// left is neither, and a HEAD on no branch gets a chip of its own
/// (`LabelIndex::marked_by`).
#[test]
fn the_chips_wear_the_head_the_record_names() {
    let mut main = branch("main", oid(1));
    main.is_head = true;
    let refs = vec![main, branch("zz-two", oid(1)), branch("aside", oid(2))];
    let remote_tags = index_of("origin", Vec::new());
    let held = held_by_nobody();
    let joins = RefJoins::new(&refs, &held);
    let on_main = head_at(oid(1));
    let map = build_label_map(&refs, &on_main, &remote_tags, &joins);
    // The current branch starred, in the order the row draws them.
    let drawn = |map: &LabelIndex, at: u8| -> Vec<String> {
        map.labels_of(&oid(at), &Showing::default())
            .iter()
            .map(|label| format!("{}{}", if label.is_head { "*" } else { "" }, label.text))
            .collect()
    };
    assert!(map.marked_as(&on_main));
    assert_eq!(drawn(&map, 1), ["*main", "zz-two"]);

    let on_two = HeadState {
        branch: Some("zz-two".to_string()),
        ..head_at(oid(1))
    };
    assert!(!map.marked_as(&on_two));
    // A listing that marks no ref, told its HEAD by a later process that
    // saw HEAD on a branch: the chips wear what they are said to wear.
    let unmarked: Vec<RefEntry> = refs
        .iter()
        .cloned()
        .map(|r| RefEntry {
            is_head: false,
            ..r
        })
        .collect();
    let told = build_label_map(&unmarked, &on_two, &remote_tags, &joins);
    assert!(told.marked_as(&on_two));
    assert_eq!(drawn(&told, 1), ["*zz-two", "main"]);

    let moved = map.marked_by(&on_two);
    assert!(moved.marked_as(&on_two));
    assert_eq!(drawn(&moved, 1), ["*zz-two", "main"]);
    assert_eq!(drawn(&moved, 2), ["aside"]);

    let detached = HeadState {
        branch: None,
        oid: Some(oid(2)),
        detached: true,
        kept: None,
    };
    let off = moved.marked_by(&detached);
    assert_eq!(drawn(&off, 1), ["main", "zz-two"]);
    assert_eq!(drawn(&off, 2), ["*HEAD", "aside"]);
    assert_eq!(
        drawn(&off.marked_by(&on_main), 2),
        ["aside"],
        "back on a branch, the HEAD's own chip goes"
    );
}
