//! A menu standing under writes out: only the rows whose reliance a write's
//! footprint meets wait (`Why::Running`), after their own reasons — the rest
//! stay as they would with nothing out.

use std::collections::BTreeMap;

use super::testkit::{
    BRANCH, REMOTE, STASH, TAG, WORKTREE, at, greyed, on_graph, on_main, row, tag_far, tracking,
};
use crate::footprint::{Footprint, HeadThere, Scope};
use crate::menu::{
    Can, Class, Facts, On, Reader, Row, RowWorktree, Subject, UpstreamName, Why, lines, reliance,
};
use crate::offers::{Leads, TagDeleteHeld, TagSides, Tracks};

fn said_under(row: &Subject<'_>, under: &Footprint) -> BTreeMap<Row, Can> {
    lines(row.open, &On::Ref(Facts::of_subject(row)), under)
        .unwrap_or_default()
        .into_iter()
        .map(|line| (line.row, line.can))
        .collect()
}

/// The rows a footprint greys that nothing out leaves live.
fn waiting(row: &Subject<'_>, under: &Footprint) -> Vec<Row> {
    let free = said_under(row, &Footprint::none());
    said_under(row, under)
        .into_iter()
        .filter(|(row, can)| *can == Can::No(Why::Running) && free.get(row) == Some(&Can::Yes))
        .map(|(row, _)| row)
        .collect()
}

fn remote_delete(short: &str) -> Footprint {
    Footprint::of([Scope::Tracking(crate::remote::TrackingRef::listed(short))])
}

/// `name`, tracking `upstream` level with it, its push going there.
fn tracked<'a>(
    name: &'a str,
    upstream: &'a str,
    tree: &'a crate::offers::TreeStanding,
) -> Subject<'a> {
    Subject {
        far: tracking(Tracks::Together, 0),
        local: name,
        upstream: Some(UpstreamName::Remote(upstream)),
        push_to: upstream,
        ..row(BRANCH, name, tree)
    }
}

/// The branch HEAD is on, tracking a branch here the listing has not read
/// yet: its upstream is named off the tree (`TreeStanding::upstream_here`),
/// so the pull waits on a write moving that branch — not on a remote branch
/// of the same short name.
#[test]
fn heads_upstream_named_off_the_tree_is_the_branch_here_it_tracks() {
    let tree = crate::offers::TreeStanding {
        upstream: "base".into(),
        upstream_here: true,
        ..on_main()
    };
    let main = Subject {
        far: tracking(Tracks::Together, 0),
        local: "main",
        ..row(BRANCH, "main", &tree)
    };
    let base_moved = Footprint::of([Scope::BranchTip("base".into())]);
    assert!(waiting(&main, &base_moved).contains(&Row::Pull));
    assert!(!waiting(&main, &remote_delete("base")).contains(&Row::Pull));
}

/// A remote row's pull aside moves its reader, whatever the branch it lands
/// on: it waits on a write moving that branch, as on the reading itself.
#[test]
fn a_remote_rows_pull_aside_waits_on_the_branch_it_moves() {
    let tree = on_main();
    let solo = Subject {
        local: "solo",
        reader: Some(Reader {
            branch: "mywork",
            ahead: 0,
            held: false,
        }),
        ..row(REMOTE, "origin/solo", &tree)
    };
    let mywork_moved = Footprint::of([Scope::BranchTip("mywork".into())]);
    assert!(waiting(&solo, &mywork_moved).contains(&Row::Pull));
    assert!(waiting(&solo, &remote_delete("origin/solo")).contains(&Row::Pull));
    let landing_moved = Footprint::of([Scope::BranchTip("solo".into())]);
    assert!(!waiting(&solo, &landing_moved).contains(&Row::Pull));
}

#[test]
fn a_remote_branch_delete_holds_back_the_rows_reading_that_branch_alone() {
    let tree = on_main();
    let under = remote_delete("origin/x");

    assert_eq!(
        waiting(&tracked("x", "origin/x", &tree), &under),
        [
            Row::Pull,
            Row::Push,
            Row::DeleteBranch,
            Row::DeleteRemoteBranch,
            Row::DeleteBoth,
            Row::SetUpstream,
            Row::UnsetUpstream,
        ],
        "the branch reading it: every row its upstream is part of"
    );
    assert_eq!(
        waiting(&tracked("y", "origin/y", &tree), &under),
        [],
        "another branch's rows stay as they are"
    );

    let far_x = Subject {
        local: "x",
        ..row(REMOTE, "origin/x", &tree)
    };
    assert!(
        waiting(&far_x, &under).contains(&Row::DeleteRemoteBranch),
        "the remote branch's own delete waits"
    );
    let far_y = Subject {
        local: "y",
        ..row(REMOTE, "origin/y", &tree)
    };
    assert_eq!(
        waiting(&far_y, &under),
        [],
        "another remote branch's do not"
    );
}

#[test]
fn a_tag_delete_holds_back_that_tags_rows_alone() {
    let tree = on_main();
    let tag = |name| Subject {
        far: tag_far(TagSides::Both, "origin", TagDeleteHeld::No),
        ..row(TAG, name, &tree)
    };
    let here = Footprint::of([Scope::Tag("v1".into())]);
    // A merge or rebase onto the tag names it, and so does what stands
    // where it stands.
    assert_eq!(
        waiting(&tag("v1"), &here),
        [
            Row::BranchHere,
            Row::Merge,
            Row::Rebase,
            Row::WorktreeHere,
            Row::TagHere,
            Row::PushTag,
            Row::DeleteTag,
            Row::DeleteRemoteTag,
            Row::DeleteTagBoth
        ]
    );
    assert_eq!(waiting(&tag("v2"), &here), []);
    assert_eq!(waiting(&tracked("x", "origin/x", &tree), &here), []);

    let over_there = Footprint::of([Scope::far_tag("origin", "v1")]);
    assert_eq!(
        waiting(&tag("v1"), &over_there),
        [Row::PushTag, Row::DeleteRemoteTag, Row::DeleteTagBoth],
        "the tag here is left to its own delete"
    );
    assert_eq!(waiting(&tag("v2"), &over_there), []);
}

/// A tag's delete takes the tag only where it stands on the commit the row
/// shows, and is refused where it has left it (`Reading::shown`): a write
/// that may reach the tag among others — a fetch over every tag — does not
/// hold it back, and one naming the tag does. The tag's rows that read
/// where it stands, or what the remote holds of it, wait as the rest do.
#[test]
fn a_tags_delete_waits_only_for_a_write_naming_the_tag() {
    let tree = on_main();
    let tag = Subject {
        far: tag_far(TagSides::Both, "origin", TagDeleteHeld::No),
        ..row(TAG, "v1", &tree)
    };
    let fetch = Footprint::of([Scope::AllTracking, Scope::Tags, Scope::all_far_tags()]);
    let waits = waiting(&tag, &fetch);
    assert!(!waits.contains(&Row::DeleteTag), "{waits:?}");
    for row_ in [
        Row::Merge,
        Row::TagHere,
        Row::DeleteRemoteTag,
        Row::DeleteTagBoth,
    ] {
        assert!(waits.contains(&row_), "{row_:?}: {waits:?}");
    }
    let named = Footprint::of([Scope::Tag("v1".into())]);
    assert!(waiting(&tag, &named).contains(&Row::DeleteTag));
    assert!(waiting(&tag, &Footprint::everything()).contains(&Row::DeleteTag));
}

#[test]
fn a_stage_holds_back_what_reads_the_unmerged_paths_and_nothing_that_reads_head_alone() {
    let tree = on_main();
    let under = Footprint::of([Scope::Tree]);
    let side = tracked("side", "origin/side", &tree);
    assert_eq!(
        waiting(&side, &under),
        [Row::Reach],
        "whether the switch asks first reads the unmerged paths"
    );
}

/// A row leading to another worktree opens it and writes nothing here: it
/// waits only for what may change where it leads, the worktrees — as that
/// worktree's own row does (`On::Carried`) —, and a stage, a commit, here
/// or over there, or a delete of the remote branch it names goes by it.
#[test]
fn a_row_leading_to_another_worktree_waits_for_the_worktrees_alone() {
    let tree = on_main();
    let held = Subject {
        leads: Leads::Holder,
        local: "feat",
        ..row(BRANCH, "feat", &tree)
    };
    let held_by_name = Subject {
        leads: Leads::Holder,
        local: "feat",
        ..row(REMOTE, "origin/feat", &tree)
    };
    let on_no_branch = Subject {
        leads: Leads::Itself,
        worktree: Some(RowWorktree {
            main: false,
            here: false,
            locked: false,
            changed: false,
        }),
        ..row(WORKTREE, "/w/side", &tree)
    };
    let commit = Footprint::of([Scope::Tree, Scope::Head]);
    for subject in [&held, &held_by_name, &on_no_branch] {
        for (what, under) in [
            ("a stage", Footprint::of([Scope::Tree])),
            ("a commit", commit.clone()),
            (
                "a commit over there",
                commit.elsewhere(HeadThere::On("feat")),
            ),
            ("an operation's end", Footprint::of([Scope::Operation])),
            ("a remote branch's delete", remote_delete("origin/feat")),
        ] {
            assert!(
                !waiting(subject, &under).contains(&Row::Reach),
                "{:?}: {what}",
                subject.kind
            );
        }
        assert!(
            waiting(subject, &Footprint::of([Scope::Worktrees])).contains(&Row::Reach),
            "{:?}: where it leads",
            subject.kind
        );
    }
}

/// `git reset` with no paths and `git stash push` end a stopped merge and
/// move nothing else of HEAD's (`Scope::Operation`): the rows reading
/// whether an operation stands wait — every one a standing operation
/// greys —, and the rows reading only where HEAD is or which branch it
/// stands on do not. A write moving HEAD may end one too, and holds them.
#[test]
fn an_operations_end_holds_back_what_reads_whether_one_stands_alone() {
    let tree = on_main();
    let ends = Footprint::of([Scope::Operation]);
    let moves = Footprint::of([Scope::Head]);
    for row_ in [Row::Merge, Row::Rebase, Row::CherryPick, Row::Squash] {
        assert!(ends.meets(&graph_reliance(row_, &tree)), "{row_:?}");
        assert!(moves.meets(&graph_reliance(row_, &tree)), "{row_:?}");
    }
    // HEAD's branch's row reads that branch by name, HEAD's by the relation.
    let main = tracked("main", "origin/main", &tree);
    assert!(
        !waiting(&main, &ends).contains(&Row::DeleteRemoteBranch),
        "it reads where the branch is, not the operation"
    );
    assert!(waiting(&main, &moves).contains(&Row::DeleteRemoteBranch));
}

#[test]
fn a_row_its_own_facts_grey_says_those_under_any_write() {
    let tree = on_main();
    let main = tracked("main", "origin/main", &tree);
    let menu = said_under(&main, &Footprint::everything());
    assert_eq!(at(&menu, Row::DeleteBranch), greyed(Why::OnThisBranch));
}

/// Whether `row` writes nothing in the repository: a plan's rows edit only
/// the todo, and what the graph draws is the application's.
fn writes_nothing(row: Row) -> bool {
    matches!(
        row,
        Row::StepPick
            | Row::StepReword
            | Row::StepEdit
            | Row::StepSquash
            | Row::StepFixup
            | Row::StepDrop
            | Row::HideBranch
            | Row::HideWorktree
            | Row::HideTag
            | Row::HideStash
            | Row::HideRemote
    )
}

/// Every row that writes relies on something a write can change, so a write
/// nobody described holds it back.
#[test]
fn every_row_that_writes_relies_on_something() {
    let tree = on_main();
    let subject = tracked("x", "origin/x", &tree);
    let facts = Facts::of_subject(&subject);
    let ons = [
        On::Ref(facts),
        On::Carried {
            conflicts_here: false,
            conflicts_there: false,
        },
        On::Files {
            chosen: crate::menu::Chosen::of(true, true).expect("both"),
            stash: crate::stash::StashStanding::Ready,
            lfs_stuck: false,
        },
        On::Step(crate::menu::Below::Landing),
        On::Remote { marked: false },
    ];
    for on in &ons {
        let Some(class) = Class::on(on) else { continue };
        for row in class.rows() {
            let relies = !reliance(row, on).is_nothing();
            assert_eq!(relies, !writes_nothing(row), "{row:?} on {on:?}");
        }
    }
    for row in Row::ALL {
        let relies = !reliance(*row, &ons[0]).is_nothing();
        assert_eq!(relies, !writes_nothing(*row), "{row:?}");
    }
}

/// What the row `row` of a graph row's menu on `tree` relies on.
fn graph_reliance(row_: Row, tree: &crate::offers::TreeStanding) -> crate::footprint::Reliance {
    let commit = on_graph(row(None, "", tree));
    reliance(row_, &On::Ref(Facts::of_subject(&commit)))
}

/// `git branch -u` names what the branch is set to alone. Where it is
/// HEAD's, HEAD's own pull reads it — `git pull` brings in what that
/// setting names — and waits; a pull aside, which fast-forwards its own
/// branch, does not; the rows that read only where HEAD stands
/// (cherry-pick, revert, reset) leave it be, as they do another branch's.
/// A fast-forward of HEAD's branch, which moves it, holds those rows.
#[test]
fn a_set_upstream_of_heads_branch_holds_back_the_pull_and_not_the_rows_on_head() {
    let tree = on_main();
    let heads = Footprint::of([Scope::BranchConfig("main".into())]);
    let moved = Footprint::of([Scope::BranchTip("main".into())]);
    let other = Footprint::of([Scope::BranchTip("side".into())]);
    for row_ in [
        Row::CherryPick,
        Row::Revert,
        Row::ResetSoft,
        Row::ResetMixed,
        Row::ResetHard,
    ] {
        assert!(!heads.meets(&graph_reliance(row_, &tree)), "{row_:?}");
        assert!(moved.meets(&graph_reliance(row_, &tree)), "{row_:?}");
        assert!(!other.meets(&graph_reliance(row_, &tree)), "{row_:?}");
    }
    let main = tracked("main", "origin/main", &tree);
    assert!(
        waiting(&main, &heads).contains(&Row::Pull),
        "a pull into HEAD's branch reads its upstream"
    );
    let side = tracked("side", "origin/side", &tree);
    assert!(
        !waiting(&side, &heads).contains(&Row::Pull),
        "a pull aside reads its own branch's setting, not HEAD's"
    );
    // The remote branch HEAD's branch is measured against pulls here, and
    // reads what HEAD's branch is set to — no setting of its own.
    let measured = crate::offers::TreeStanding {
        upstream: "origin/main".to_string(),
        upstream_counted: true,
        upstream_here: false,
        ..on_main()
    };
    let upstream = row(REMOTE, "origin/main", &measured);
    assert!(
        waiting(&upstream, &heads).contains(&Row::Pull),
        "the tab's upstream pulls into HEAD's branch"
    );
}

/// Whether a drop is held is whether anything else holds the tip, which a
/// remote branch's delete or another branch's write can change; the
/// warnings that the commits are on a remote only go missing under what may
/// add to the remotes (`Scope::Published`).
#[test]
fn a_drop_waits_for_what_may_leave_the_branch_the_tips_only_holder() {
    let tree = on_main();
    let delete = remote_delete("origin/topic");
    let push = Footprint::of([Scope::BranchConfig("topic".into()), Scope::AllTracking]);
    assert!(delete.meets(&graph_reliance(Row::Drop, &tree)));
    assert!(
        Footprint::of([Scope::BranchTip("topic".into())]).meets(&graph_reliance(Row::Drop, &tree))
    );
    assert!(Footprint::of([Scope::Stash]).meets(&graph_reliance(Row::Drop, &tree)));
    // A tag on the tip keeps it, and a branch another worktree has out:
    // that tag's delete or that worktree's going may take the last keeper.
    assert!(Footprint::of([Scope::Tag("v1".into())]).meets(&graph_reliance(Row::Drop, &tree)));
    assert!(Footprint::of([Scope::Worktrees]).meets(&graph_reliance(Row::Drop, &tree)));
    for row_ in [Row::Squash, Row::RebaseInteractive, Row::Rebase] {
        assert!(
            !delete.meets(&graph_reliance(row_, &tree)),
            "{row_:?}: a delete only takes one away"
        );
        assert!(
            push.meets(&graph_reliance(row_, &tree)),
            "{row_:?}: a push may add one"
        );
    }
}

/// `--hard` says what it takes off the tree (`uncommitted too`), so a stage
/// out holds it; the other resets leave the tree be.
#[test]
fn a_hard_reset_waits_for_a_stage_and_the_soft_ones_do_not() {
    let tree = on_main();
    let stage = Footprint::of([Scope::Tree]);
    assert!(stage.meets(&graph_reliance(Row::ResetHard, &tree)));
    assert!(!stage.meets(&graph_reliance(Row::ResetSoft, &tree)));
    assert!(!stage.meets(&graph_reliance(Row::ResetMixed, &tree)));
}

/// A ref's row on facts it was not described for — a class that has it
/// without a ref — relies on everything rather than a guess.
#[test]
fn a_refs_row_on_no_refs_facts_waits_for_any_write() {
    let files = On::Files {
        chosen: crate::menu::Chosen::of(true, true).expect("both"),
        stash: crate::stash::StashStanding::Ready,
        lfs_stuck: false,
    };
    for row_ in [Row::Push, Row::Drop, Row::DeleteTag] {
        assert!(
            Footprint::of([Scope::ToolConfig]).meets(&reliance(row_, &files)),
            "{row_:?}"
        );
        assert!(
            !Footprint::none().meets(&reliance(row_, &files)),
            "{row_:?}"
        );
    }
}

/// Each way a row reads a fact (`menu::Reading`) holds the row back for a
/// write that changes what that read is off: taken out of a read, its row
/// would go on here. One case per read the other tests leave unwatched.
#[test]
fn every_read_holds_its_row_for_what_it_is_off() {
    let tree = on_main();
    let feat = || Subject {
        far: tracking(Tracks::Together, 1),
        local: "feat",
        upstream: Some(UpstreamName::Remote("origin/feat")),
        push_to: "origin/feat",
        ..row(BRANCH, "feat", &tree)
    };
    let remote = Subject {
        local: "topic",
        ..row(REMOTE, "origin/topic", &tree)
    };
    let tag = Subject {
        far: tag_far(TagSides::Here, "origin", TagDeleteHeld::No),
        ..row(TAG, "v1", &tree)
    };
    let nowhere = Subject {
        push_to: "",
        ..feat()
    };
    let stash = row(STASH, "stash@{0}", &tree);
    let cases: [(&str, &Subject<'_>, Row, Footprint); 9] = [
        (
            "worktrees: where a new one goes",
            &feat(),
            Row::WorktreeAdd,
            Footprint::of([Scope::Worktrees]),
        ),
        (
            "HEAD, on a name's row",
            &feat(),
            Row::Merge,
            Footprint::of([Scope::Head]),
        ),
        (
            "remotes: where a push goes",
            &feat(),
            Row::Push,
            Footprint::of([Scope::Remotes]),
        ),
        (
            "remotes: whether there is one to name",
            &feat(),
            Row::SetUpstream,
            Footprint::of([Scope::Remotes]),
        ),
        (
            "remotes: where a tag goes",
            &tag,
            Row::PushTag,
            Footprint::of([Scope::Remotes]),
        ),
        (
            "the local branch a remote row lands on",
            &remote,
            Row::Reach,
            Footprint::of([Scope::BranchTip("topic".into())]),
        ),
        (
            "a push whose destination is not known reads every remote branch",
            &nowhere,
            Row::Push,
            Footprint::of([Scope::Tracking(crate::remote::TrackingRef::listed(
                "origin/elsewhere",
            ))]),
        ),
        (
            "the paths an applied stash meets",
            &stash,
            Row::ApplyStash,
            Footprint::of([Scope::Tree]),
        ),
        (
            "the paths a popped stash meets",
            &stash,
            Row::PopStash,
            Footprint::of([Scope::Tree]),
        ),
    ];
    held_each(&cases);
}

/// No row's move reads the remotes' configuration, so a write to it holds
/// none: a remote row's press carries the commit and the landing the row
/// showed, and only whether the branch it makes tracks the reading is the
/// remotes' to decide, after the move (`branch::CheckoutTarget::Create`) —
/// and so for its `worktree add`.
#[test]
fn no_rows_move_waits_for_a_write_to_the_remotes() {
    let tree = on_main();
    let remotes = Footprint::of([Scope::Remotes]);
    for kind in [BRANCH, REMOTE] {
        let subject = row(kind, "origin/feat", &tree);
        let waits = waiting(&subject, &remotes);
        assert!(!waits.contains(&Row::Reach), "{kind:?}: {waits:?}");
        assert!(!waits.contains(&Row::WorktreeAdd), "{kind:?}: {waits:?}");
    }
}

/// Each case's row is live with nothing out and waits under its write.
fn held_each(cases: &[(&str, &Subject<'_>, Row, Footprint)]) {
    for (what, subject, row_, under) in cases {
        assert_eq!(
            at(&said_under(subject, &Footprint::none()), *row_),
            Some(Can::Yes),
            "{what}: live with nothing out"
        );
        assert!(waiting(subject, under).contains(row_), "{what}: {row_:?}");
    }
}

/// The worktrees' and the remotes' reads, each the one a row has of them:
/// taken out, the row goes on under a write that changes what it is off.
#[test]
fn every_worktrees_and_remotes_read_holds_its_row() {
    let tree = on_main();
    let feat = Subject {
        far: tracking(Tracks::Together, 1),
        local: "feat",
        upstream: Some(UpstreamName::Remote("origin/feat")),
        push_to: "origin/feat",
        ..row(BRANCH, "feat", &tree)
    };
    let level = Subject {
        far: tracking(Tracks::Together, 0),
        ..feat.clone()
    };
    let remote = Subject {
        local: "topic",
        ..row(REMOTE, "origin/topic", &tree)
    };
    let main = Subject {
        far: tracking(Tracks::Together, 0),
        local: "main",
        upstream: Some(UpstreamName::Remote("origin/main")),
        push_to: "origin/main",
        ..row(BRANCH, "main", &tree)
    };
    let commit = on_graph(row(None, "", &tree));
    held_each(&[
        (
            "worktrees: where a reach leads",
            &feat,
            Row::Reach,
            Footprint::of([Scope::Worktrees]),
        ),
        (
            "remotes: what a pull fetches over",
            &level,
            Row::Pull,
            Footprint::of([Scope::Remotes]),
        ),
        (
            "worktrees: who holds HEAD's branch a pull here moves",
            &main,
            Row::Pull,
            Footprint::of([Scope::Worktrees]),
        ),
        (
            "remotes: where a remote branch's delete goes",
            &remote,
            Row::DeleteRemoteBranch,
            Footprint::of([Scope::Remotes]),
        ),
        (
            "worktrees: whether another holds the branch a delete takes",
            &feat,
            Row::DeleteBranch,
            Footprint::of([Scope::Worktrees]),
        ),
        (
            "worktrees: where a worktree on the commit goes",
            &commit,
            Row::WorktreeHere,
            Footprint::of([Scope::Worktrees]),
        ),
    ]);
}

/// HEAD's branch counted by git with no row of the listing, its card naming
/// none: the decision names its upstream by the tree, and the pull waits for
/// that remote branch's write.
#[test]
fn a_counted_upstream_is_named_by_the_tree() {
    let tree = on_main();
    let subject = Subject {
        far: crate::offers::FarSide::Branch(crate::offers::BranchFar::default()),
        local: "main",
        ..row(BRANCH, "main", &tree)
    };
    let facts = Facts::of_subject(&subject);
    assert_eq!(
        facts.shape.upstream,
        Some(crate::menu::UpstreamShape::Counted)
    );
    let delete = Footprint::of([Scope::Tracking(crate::remote::TrackingRef::listed(
        "origin/main",
    ))]);
    assert!(delete.meets(&reliance(Row::Pull, &On::Ref(facts))));
}

/// The upstream is read by the name it goes by: a branch here by its tip,
/// none named — where one stands — every remote branch and every branch;
/// and the card's name is read where the tree has no upstream yet, the two
/// listings landing apart.
#[test]
fn an_upstream_is_read_by_its_name_whether_or_not_it_stands() {
    let tree = on_main();
    let pull = |subject: &Subject<'_>| reliance(Row::Pull, &On::Ref(Facts::of_subject(subject)));
    let here = Subject {
        far: tracking(Tracks::Here, 0),
        local: "feat",
        upstream: Some(UpstreamName::Here("base")),
        ..row(BRANCH, "feat", &tree)
    };
    assert!(Footprint::of([Scope::BranchTip("base".into())]).meets(&pull(&here)));
    assert!(!Footprint::of([Scope::BranchTip("other".into())]).meets(&pull(&here)));
    let nameless = Subject {
        far: tracking(Tracks::Together, 0),
        local: "feat",
        ..row(BRANCH, "feat", &tree)
    };
    let any_remote = Footprint::of([Scope::Tracking(crate::remote::TrackingRef::listed(
        "origin/anything",
    ))]);
    assert!(any_remote.meets(&pull(&nameless)));
    assert!(Footprint::of([Scope::BranchTip("anything".into())]).meets(&pull(&nameless)));

    let unread = crate::offers::TreeStanding {
        upstream: String::new(),
        upstream_counted: false,
        upstream_here: false,
        ..on_main()
    };
    let main = Subject {
        far: tracking(Tracks::Together, 0),
        local: "main",
        upstream: Some(UpstreamName::Remote("origin/main")),
        ..row(BRANCH, "main", &unread)
    };
    let facts = Facts::of_subject(&main);
    assert_eq!(facts.shape.upstream, None, "the tree has none yet");
    let delete = Footprint::of([Scope::Tracking(crate::remote::TrackingRef::listed(
        "origin/main",
    ))]);
    assert!(delete.meets(&reliance(Row::SetUpstream, &On::Ref(facts))));
}

/// A file row's stash relies on the tree it takes, as the press's door does
/// (`doors::Door::Stash`): the list it puts an entry on is not read, so a
/// drop of an entry out holds it back no more than it holds the door.
#[test]
fn a_files_stash_waits_on_the_tree_and_not_on_the_stash_list() {
    let on = On::Files {
        chosen: crate::menu::Chosen::of(true, true).expect("both"),
        stash: crate::stash::StashStanding::Ready,
        lfs_stuck: false,
    };
    let relies = reliance(Row::StashFiles, &on);
    let entry = crate::Oid::from_hex("01".repeat(20).as_bytes()).expect("hex");
    assert!(
        !Footprint::of([Scope::StashEntry(entry)]).meets(&relies),
        "a drop of an entry"
    );
    assert!(
        Footprint::of([Scope::Tree]).meets(&relies),
        "a write to the tree"
    );
}

/// A remote's removal takes the rows of its branches at the press
/// (`RemoteWrite::RemoveRemote`), which a fetch or a push may add to: it
/// waits under either, and the rows that read the configuration alone go on.
#[test]
fn a_remotes_removal_waits_for_what_lists_its_branches_and_its_settings_do_not() {
    let on = On::Remote { marked: false };
    let fetch = Footprint::of([Scope::AllTracking]);
    let push = Footprint::of([Scope::Tracking(crate::remote::TrackingRef::listed(
        "origin/new",
    ))]);
    let removal = reliance(Row::RemoveRemote, &on);
    assert!(fetch.meets(&removal), "a fetch");
    assert!(push.meets(&removal), "a push");
    for row_ in [Row::RemoteUrl, Row::MarkOrigin] {
        assert!(!fetch.meets(&reliance(row_, &on)), "{row_:?}");
    }
}
