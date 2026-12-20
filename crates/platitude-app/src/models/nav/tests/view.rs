//! What the rows come out as once a filter, a fold and a tree have had
//! their say.

use super::super::testkit::*;
use super::super::*;
use crate::models::notify::{Edit, runs_of};
use platitude_core::remote::Owning;

/// The match reads the whole name, and the row is still named to git by
/// it (`build_remote_groups`).
#[test]
fn a_filtered_remote_keeps_its_row_and_lays_its_branches_flat_under_it() {
    let mut model = section(
        "remotes",
        Source::Remotes(named(
            vec![
                remote("fork/feature/two"),
                remote("origin/feature/one"),
                remote("origin/main"),
            ],
            &["origin", "fork"],
        )),
    );
    model.filter = "feature".to_string();
    model.arrange();

    assert_eq!(model.shown_rows(), 4);
    assert_eq!(says(&model, 0, Role::Name), "fork");
    assert_eq!(says(&model, 0, Role::Full), "fork");
    assert!(flags(&model, 0, Role::Folder));
    assert_eq!(
        says(&model, 0, Role::Change),
        "",
        "open, whatever the fold's default"
    );
    assert_eq!(says(&model, 1, Role::Name), "feature/two");
    assert_eq!(says(&model, 1, Role::Full), "fork/feature/two");
    assert_eq!(depth_of(&model, 1), 1);
    assert_eq!(says(&model, 2, Role::Name), "origin");
    assert_eq!(says(&model, 3, Role::Name), "feature/one");
    assert_eq!(says(&model, 3, Role::Full), "origin/feature/one");

    // The match reaches across the two halves of the name.
    model.filter = "origin/feat".to_string();
    model.arrange();
    assert_eq!(model.shown_rows(), 2);
    assert_eq!(says(&model, 0, Role::Name), "origin");
    assert_eq!(says(&model, 1, Role::Full), "origin/feature/one");
}

/// A row goes under the remote that owns it, whose name may hold a
/// slash; `gone` owns nothing, so its row goes under the folder the tree
/// draws for it, at the first slash.
#[test]
fn the_filtered_remotes_are_grouped_by_owner_and_then_by_the_first_slash() {
    let mut model = section(
        "remotes",
        Source::Remotes(named(
            vec![
                remote("gone/topic"),
                remote("team/fork/topic"),
                remote("my/topic"),
            ],
            &["my", "team/fork"],
        )),
    );
    model.filter = "topic".to_string();
    model.arrange();

    assert_eq!(model.shown_rows(), 6);
    assert_eq!(says(&model, 0, Role::Name), "gone");
    assert_eq!(says(&model, 1, Role::Full), "gone/topic");
    assert_eq!(says(&model, 2, Role::Name), "team/fork");
    assert_eq!(says(&model, 3, Role::Name), "topic");
    assert_eq!(says(&model, 3, Role::Full), "team/fork/topic");
    assert_eq!(says(&model, 4, Role::Name), "my");
    assert_eq!(says(&model, 5, Role::Full), "my/topic");
}

/// The fold is one answer for both shapes (`folder_expanded`).
#[test]
fn a_filtered_remote_starts_open_and_folds_like_its_row_in_the_tree() {
    let mut model = section(
        "remotes",
        Source::Remotes(named(
            vec![remote("fork/feature/two"), remote("origin/feature/one")],
            &["origin", "fork"],
        )),
    );
    // In the tree the remote's root is folded by default.
    model.arrange();
    assert_eq!(says(&model, 0, Role::Change), FOLDED);
    assert!(!model.folder_expanded("origin", 0));

    // Under a filter it is open by default, so the first toggle folds it.
    model.filter = "feature".to_string();
    model.arrange();
    assert!(model.folder_expanded("origin", 0));
    model.folder_overrides.insert("origin".to_string(), false);
    model.arrange();
    assert_eq!(
        model.shown_rows(),
        3,
        "fork open over its branch, origin folded over its own"
    );
    assert_eq!(says(&model, 2, Role::Name), "origin");
    assert_eq!(says(&model, 2, Role::Change), FOLDED);

    // And the fold carries over into the tree once the filter is gone.
    model.filter.clear();
    model.arrange();
    assert!(!model.folder_expanded("origin", 0));
}

/// The stand-in's indent (`HeadPinRow`) is its row's, and 0 while it has
/// none.
#[test]
fn the_head_row_reports_the_fold_its_stand_in_takes() {
    // `head_name` comes from `RefsMsg::Head`.
    let branches = |head: &str| {
        let mut model = section(
            "branches",
            Source::Locals(locals(vec![
                local("feature/topic-a", false),
                local("main", false),
            ])),
        );
        model.head_name = head.to_string();
        model.arrange();
        model
    };

    // feature / topic-a / main.
    let model = branches("feature/topic-a");
    assert_eq!(model.head_row, 1);
    assert_eq!(depth_of(&model, 1), 1);
    assert_eq!(model.head_depth, 1);

    // No `/`: nested by nothing, nor is its stand-in.
    let mut model = branches("main");
    assert_eq!(model.head_row, 2);
    assert_eq!(depth_of(&model, 2), 0);
    assert_eq!(model.head_depth, 0);

    // Filtered away: no row to follow, so the head of the list.
    model.filter = "feature".to_string();
    model.arrange();
    assert_eq!(model.head_row, -1);
    assert_eq!(model.head_depth, 0);
}

/// Read by `HeadPinRow.seatedUnder`.
#[test]
fn a_folded_head_names_the_row_it_stands_behind() {
    let mut model = section(
        "branches",
        Source::Locals(locals(vec![
            local("feature/topic-a", false),
            local("main", false),
        ])),
    );
    model.head_name = "feature/topic-a".to_string();
    model.arrange();

    // Open, so the branch has a row of its own and is behind nothing.
    assert_eq!(model.head_row, 1);
    assert_eq!(model.head_under_row, -1);

    // Closed over: the stand-in belongs under the folder on row 0, in its
    // column; nothing is above that folder, so the name is whole.
    model.folder_overrides.insert("feature".to_string(), false);
    model.arrange();
    assert_eq!(model.head_row, -1);
    assert_eq!(model.head_under_row, 0);
    assert_eq!(model.head_depth, 0);
    assert_eq!(model.head_shown, "feature/topic-a");

    // A filter flattens the tree: no folder row to stand behind even
    // while one is folded, and the whole name.
    model.filter = "main".to_string();
    model.arrange();
    assert_eq!(model.head_row, -1);
    assert_eq!(model.head_under_row, -1);
    assert_eq!(model.head_shown, "feature/topic-a");
}

/// Whichever level closes, the stand-in takes that row's seat and column.
#[test]
fn the_stand_in_follows_whichever_fold_closed_over_it() {
    let folded = |key: &str| {
        let mut model = section(
            "branches",
            Source::Locals(locals(vec![
                local("main", false),
                local("team/backend/api/add-cache", false),
                local("team/backend/api/fix-auth", false),
                local("team/web/landing", false),
            ])),
        );
        model.head_name = "team/backend/api/fix-auth".to_string();
        model.folder_overrides.insert(key.to_string(), false);
        model.arrange();
        model
    };

    // main / team / team/backend / team/backend/api / …; the name begins
    // at the folder that closed.
    let model = folded("team");
    assert_eq!(model.head_under_row, 1);
    assert_eq!(model.head_depth, 0);
    assert_eq!(model.head_shown, "team/backend/api/fix-auth");

    let model = folded("team/backend");
    assert_eq!(model.head_under_row, 2);
    assert_eq!(model.head_depth, 1);
    assert_eq!(model.head_shown, "backend/api/fix-auth");

    let model = folded("team/backend/api");
    assert_eq!(model.head_under_row, 3);
    assert_eq!(model.head_depth, 2);
    assert_eq!(model.head_shown, "api/fix-auth");

    // A fold not over the branch leaves its row alone.
    let model = folded("team/web");
    assert_eq!(model.head_row, 5);
    assert_eq!(model.head_under_row, -1);
    assert_eq!(model.head_depth, 3);
    assert_eq!(model.head_shown, "team/backend/api/fix-auth");
}

/// Both key shapes: a tree leaf's full name, and a tag's shown one.
#[test]
fn a_row_is_found_by_the_name_it_is_keyed_by() {
    let mut model = section(
        "remotes",
        Source::Remotes(snapshot(
            vec![remote("origin/feature/one"), remote("origin/main")],
            Vec::new(),
        )),
    );
    // A remote root starts closed; a folded-away row is nowhere to scroll.
    model.arrange();
    assert_eq!(model.row_of("origin/main"), -1);

    model.folder_overrides.insert("origin".to_string(), true);
    model.arrange();
    // origin / feature / one / main.
    assert_eq!(model.row_of("origin/feature/one"), 2);
    assert_eq!(model.row_of("origin/main"), 3);
    // The leaf answers to its whole name.
    assert_eq!(model.row_of("one"), -1);
    assert_eq!(model.row_of("origin/feature/two"), -1);

    // A tag carries no full name: it is keyed by what it shows.
    let mut tags = section(
        "tags",
        Source::Tags(snapshot(Vec::new(), vec![tag("v1.0", false, true)])),
    );
    tags.arrange();
    assert_eq!(tags.row_of("v1.0"), 0);
}

/// The landing is read off the section's own snapshot, by the remote that
/// owns the row; a row no remote owns lands on the name past its first
/// segment, as git names it, and is the one owned by no one (`owning_of`).
#[test]
fn a_remote_row_derives_its_local_name_from_its_own_snapshot() {
    let model = section(
        "remotes",
        Source::Remotes(Arc::new(platitude_core::session::RefsSnapshot {
            remote_names: vec!["origin".into(), "my/fork".into()],
            owners: owners(&["origin", "my/fork"]),
            ..Default::default()
        })),
    );

    assert_eq!(
        model.landing_of("remote", "my/fork/feature/one"),
        "feature/one"
    );
    let owning = |kind: &str, full: &str| model.owning_of(kind, full);
    assert_eq!(owning("remote", "my/fork/feature/one"), Owning::Branch);
    assert_eq!(model.landing_of("remote", "unknown/feature"), "feature");
    assert_eq!(model.landing_of("remote", "unknown"), "", "no name past it");
    assert_eq!(owning("remote", "unknown/feature"), Owning::Nobody);
    assert_eq!(owning("branch", "my/fork/feature/one"), Owning::Nobody);
    assert_eq!(
        model.landing_of("branch", "my/fork/feature/one"),
        "my/fork/feature/one",
        "a branch row lands on itself, whatever it is called"
    );
    assert_eq!(model.landing_of("tag", "v1.0"), "", "no other row lands");
}

/// A filtered remote row is grouped under the remote that owns it, else
/// the name before the first slash; a name no slash divides stands flat,
/// in none.
#[test]
fn a_filtered_remote_rows_group_is_its_owner_or_its_first_segment() {
    let model = section(
        "remotes",
        Source::Remotes(Arc::new(platitude_core::session::RefsSnapshot {
            remote_names: vec!["origin".into(), "my/fork".into()],
            owners: owners(&["origin", "my/fork"]),
            ..Default::default()
        })),
    );
    let folder = |name: &str| model.remote_group_of(name).map(|(folder, _)| folder);
    assert_eq!(folder("my/fork/feature/one").as_deref(), Some("my/fork"));
    assert_eq!(folder("origin/main").as_deref(), Some("origin"));
    assert_eq!(
        folder("unknown/feature").as_deref(),
        Some("unknown"),
        "no remote owns it"
    );
    assert_eq!(folder("flat"), None);
    assert_eq!(
        section("branches", Source::default()).remote_group_of("origin/main"),
        None,
        "another section has no remote groups"
    );
}

/// The folders a remote row is hidden under are the list's as it is
/// arranged now: in the tree, every `/` level over it, the remote's root
/// folded from the start (`my`, then `my/fork`); under a filter, its
/// remote's row (`my/fork`). Each flipped as `toggleFolder` flips it
/// (`flip_folder`), the row is on show in either.
#[test]
fn opening_the_folds_over_a_remote_row_shows_it_with_or_without_a_filter() {
    let mut model = section(
        "remotes",
        Source::Remotes(named(
            vec![remote("my/fork/main"), remote("origin/main")],
            &["origin", "my/fork"],
        )),
    );
    let open = |model: &mut NavSectionModel| {
        for folder in model.folded_over("my/fork/main") {
            model.flip_folder(folder);
        }
        model.arrange();
    };
    model.arrange();
    assert_eq!(model.row_of("my/fork/main"), -1, "under the folded root");
    assert_eq!(
        model.folded_over("my/fork/main"),
        ["my"],
        "`my/fork` starts open"
    );
    model.folder_overrides.insert("my/fork".to_string(), false);
    assert_eq!(model.folded_over("my/fork/main"), ["my", "my/fork"]);
    open(&mut model);
    assert!(model.row_of("my/fork/main") >= 0, "on show in the tree");
    assert!(model.folded_over("my/fork/main").is_empty());

    model.folder_overrides.clear();
    model.filter = "main".to_string();
    model.folder_overrides.insert("my/fork".to_string(), false);
    model.arrange();
    assert_eq!(model.row_of("my/fork/main"), -1, "under its folded remote");
    assert_eq!(model.folded_over("my/fork/main"), ["my/fork"]);
    open(&mut model);
    assert!(
        model.row_of("my/fork/main") >= 0,
        "on show under the filter"
    );
    assert!(
        model.folded_over("flat").is_empty(),
        "a name no slash divides stands flat"
    );
    assert!(
        section("tags", Source::default())
            .folded_over("v1/a")
            .is_empty(),
        "a flat section has no folds"
    );
}

/// A remote row's name is read by the remote that owns it, as the writes
/// read it; a row no remote owns, and a name no slash divides, are all
/// branch, on no remote — the shape a rename box is typed in — and are
/// listed beside nothing.
#[test]
fn a_remote_rows_far_side_is_on_the_remote_that_owns_it() {
    let model = section(
        "remotes",
        Source::Remotes(Arc::new(platitude_core::session::RefsSnapshot {
            remote_names: vec!["origin".into(), "my/fork".into()],
            owners: owners(&["origin", "my/fork"]),
            ..Default::default()
        })),
    );
    let cut = |full: &str| {
        let far = model.far_side_of(full.to_string());
        (far.remote, far.branch)
    };
    let pair = |remote: &str, branch: &str| (remote.to_string(), branch.to_string());
    assert_eq!(cut("my/fork/feature/x"), pair("my/fork", "feature/x"));
    assert_eq!(cut("origin/main"), pair("origin", "main"));
    assert_eq!(
        cut("gone/feature/x"),
        pair("", "gone/feature/x"),
        "no owner: no remote"
    );
    assert_eq!(cut("main"), pair("", "main"), "no slash: no remote");
    assert_eq!(
        model.listed_beside("my/fork/feature/x", "renamed"),
        "my/fork/renamed"
    );
    assert_eq!(model.listed_beside("gone/feature/x", "renamed"), "");
}

/// The question of a branch's place over there opens on its upstream where a
/// remote here owns that name, fetched or not, and on the fallback under the
/// branch's own name else: with no upstream, and with one no remote here
/// owns.
#[test]
fn a_branchs_place_is_asked_from_its_upstream_where_a_remote_here_owns_it() {
    let model = section(
        "remotes",
        Source::Remotes(named(Vec::new(), &["origin", "my/fork"])),
    );
    let opens = |upstream: &str| {
        let place = model.question_opens_on(upstream.into(), "origin".into(), "topic".into());
        (place.remote.clone(), place.branch.clone())
    };
    let pair = |remote: &str, branch: &str| (remote.to_string(), branch.to_string());
    assert_eq!(opens("my/fork/feature/x"), pair("my/fork", "feature/x"));
    assert_eq!(opens(""), pair("origin", "topic"), "no upstream");
    assert_eq!(
        opens("gone/feature/x"),
        pair("origin", "topic"),
        "no remote here owns it"
    );
    assert_eq!(opens("topic"), pair("origin", "topic"), "no slash");
}

/// Same tags, no model reset.
#[test]
fn a_republished_snapshot_moves_nothing() {
    let mut model = section("tags", Source::default());
    assert!(model.take(Source::Tags(snapshot(
        Vec::new(),
        vec![tag("v1.0", true, true)]
    ))));
    assert!(!model.take(Source::Tags(snapshot(
        Vec::new(),
        vec![tag("v1.0", true, true)]
    ))));
    assert!(model.take(Source::Tags(snapshot(
        Vec::new(),
        vec![tag("v1.1", true, true)]
    ))));
}

/// Every snapshot the section takes moves `refsRevision`, its rows moved or
/// not — what a binding that asks a slot about the snapshot follows
/// (`PublishFlow.pushFacts`) —, and the same snapshot published again
/// moves nothing.
#[test]
fn each_snapshot_taken_moves_the_refs_revision() {
    let feed = Arc::new(Feed::<RefsMsg>::default());
    let mut model = section("remotes", Source::default());
    model.refs_feed = Some(Arc::clone(&feed));
    let listed = Arc::new(platitude_core::session::RefsSnapshot {
        remotes: vec![remote("origin/main")],
        ..Default::default()
    });
    let take = |model: &mut NavSectionModel, at: &Arc<_>, looked| {
        feed.push(RefsMsg::Snapshot {
            snapshot: Arc::clone(at),
            looked,
        });
        model.drain();
        model.refs_revision
    };
    assert_eq!(take(&mut model, &listed, 1), 1);
    assert_eq!(take(&mut model, &listed, 2), 1, "the same snapshot again");
    let named = Arc::new(platitude_core::session::RefsSnapshot {
        remote_names: vec!["origin".into()],
        ..(*listed).clone()
    });
    assert_eq!(
        take(&mut model, &named, 3),
        2,
        "no row moved, the remotes' names did"
    );
}

/// A hidden row also takes the folder it was the last of
/// (デザイン規約 §消す操作は先に画面から消す).
#[test]
fn a_row_shown_as_gone_leaves_the_list_and_the_count() {
    let mut model = section(
        "remotes",
        Source::Remotes(snapshot(
            vec![
                remote("origin/feature/one"),
                remote("origin/feature/two"),
                remote("origin/main"),
            ],
            Vec::new(),
        )),
    );
    model.folder_overrides.insert("origin".to_string(), true);
    model.arrange();
    // origin / feature / one / two / main.
    assert_eq!(model.shown_rows(), 5);
    assert_eq!(model.total, 3);

    // One of the two under `feature`: its sibling keeps the folder.
    model.hidden = vec!["origin/feature/one".to_string()];
    model.arrange();
    assert_eq!(model.shown_rows(), 4);
    assert_eq!(says(&model, 1, Role::Name), "feature");
    assert_eq!(says(&model, 2, Role::Name), "two");
    assert_eq!(says(&model, 3, Role::Name), "main");
    assert_eq!(model.total, 2);

    // Both: their folder goes too.
    model.hidden = vec![
        "origin/feature/one".to_string(),
        "origin/feature/two".to_string(),
    ];
    model.arrange();
    assert_eq!(model.shown_rows(), 2);
    assert_eq!(says(&model, 0, Role::Name), "origin");
    assert_eq!(says(&model, 1, Role::Name), "main");
    assert_eq!(model.total, 1);

    // A refused delete puts them all back, folders included.
    model.hidden = Vec::new();
    model.arrange();
    assert_eq!(model.shown_rows(), 5);
    assert_eq!(model.total, 3);
}

/// A flat section reads the source directly until a row is hidden
/// (`arrange`).
#[test]
fn a_flat_section_leaves_out_the_row_shown_as_gone() {
    let mut model = section(
        "tags",
        Source::Tags(snapshot(
            Vec::new(),
            vec![tag("v1.0", false, true), tag("v1.1", false, true)],
        )),
    );
    model.arrange();
    assert!(model.arranged.is_none(), "nothing to arrange yet");
    assert_eq!(model.total, 2);

    model.hidden = vec!["v1.0".to_string()];
    model.arrange();
    assert_eq!(model.shown_rows(), 1);
    assert_eq!(says(&model, 0, Role::Name), "v1.1");
    assert_eq!(model.total, 1);
}

/// The page hands over a stash entry's commit (`ops::stand_in::Rows`) —
/// not its message, nor its selector, which a drop ahead of it moves onto
/// another entry.
#[test]
fn a_stash_is_hidden_by_its_commit() {
    let entry = |name: &str, at: &str, message: &str| platitude_core::stash::StashEntry {
        name: name.to_string(),
        oid: oid(at),
        time: 0,
        message: message.to_string(),
        stands: None,
    };
    let mut model = section(
        "stashes",
        Source::Stashes(vec![
            entry("stash@{0}", "a", "WIP on main"),
            entry("stash@{1}", "b", "WIP on topic"),
        ]),
    );
    for unseen in ["WIP on main", "stash@{0}"] {
        model.hidden = vec![unseen.to_string()];
        model.arrange();
        assert_eq!(model.shown_rows(), 2, "{unseen} hides nothing");
    }

    model.hidden = vec![oid("a").to_hex()];
    model.arrange();
    assert_eq!(model.shown_rows(), 1);
    assert_eq!(says(&model, 0, Role::Name), "WIP on topic");
    assert_eq!(model.total, 1);
}

/// The filter and the hidden list are separate cuts; a row can meet both.
#[test]
fn a_filtered_list_leaves_out_the_row_shown_as_gone_as_well() {
    let mut model = section(
        "remotes",
        Source::Remotes(snapshot(
            vec![remote("origin/feature/one"), remote("origin/feature/two")],
            Vec::new(),
        )),
    );
    model.filter = "feature".to_string();
    model.hidden = vec!["origin/feature/one".to_string()];
    model.arrange();

    assert_eq!(
        model.shown_rows(),
        2,
        "the remote's row and the one branch left"
    );
    assert_eq!(says(&model, 1, Role::Full), "origin/feature/two");
    assert_eq!(model.total, 1);
}

/// How a read moved the rows on screen, weighed by their keys
/// (`view::row_key`) as the reshape weighs them.
fn kept_across(model: &mut NavSectionModel, arrived: Source) -> Edit {
    let before = model.shown_keys.clone();
    model.take(arrived);
    model.reshape();
    crate::models::edit_between(&before, &model.shown_keys)
}

/// A read that writes a branch in between two others tells the one row
/// that came: the rows either side stay, with their delegates
/// (デザイン規約 §hover のツールチップ「外乱では閉じない」).
#[test]
fn a_branch_written_in_comes_and_the_rows_either_side_stay() {
    let mut model = section(
        "branches",
        Source::Locals(locals(vec![local("alpha", false), local("gamma", true)])),
    );
    model.reshape();
    let edit = kept_across(
        &mut model,
        Source::Locals(locals(vec![
            local("alpha", false),
            local("beta", false),
            local("gamma", true),
        ])),
    );
    assert_eq!(edit.come, runs_of([1]));
    assert!(edit.gone.is_empty());
    assert_eq!(edit.kept, vec![(0, 0), (1, 2)]);
}

/// A stash pushed over the others moves every selector down a place: the
/// rows are the same stashes all the same, kept by their commits.
#[test]
fn a_stash_pushed_over_the_others_leaves_them_standing() {
    let entry = |name: &str, digit: &str| platitude_core::stash::StashEntry {
        name: name.to_string(),
        oid: oid(digit),
        time: 0,
        message: format!("WIP {digit}"),
        stands: None,
    };
    let mut model = section(
        "stashes",
        Source::Stashes(vec![entry("stash@{0}", "a"), entry("stash@{1}", "b")]),
    );
    model.reshape();
    let edit = kept_across(
        &mut model,
        Source::Stashes(vec![
            entry("stash@{0}", "c"),
            entry("stash@{1}", "a"),
            entry("stash@{2}", "b"),
        ]),
    );
    assert_eq!(edit.come, runs_of([0]));
    assert!(edit.gone.is_empty());
    assert_eq!(edit.kept, vec![(0, 1), (1, 2)]);
}

/// What a row is known by is what the panel keys the click, the open row,
/// the name box and the menu's door on (`NavList.keyOf`): for a stash its
/// commit, which still finds the same entry — its row, its message — once a
/// stash pushed over it has moved every place in the list, and finds
/// nothing once it has left the list.
#[test]
fn a_stash_is_known_by_its_commit_through_a_push_over_it() {
    let entry = |name: &str, digit: &str| platitude_core::stash::StashEntry {
        name: name.to_string(),
        oid: oid(digit),
        time: 0,
        message: format!("WIP {digit}"),
        stands: None,
    };
    let mut model = section(
        "stashes",
        Source::Stashes(vec![entry("stash@{0}", "a"), entry("stash@{1}", "b")]),
    );
    model.arrange();
    let key = says(&model, 1, Role::Full);
    assert_eq!(key, oid("b").to_hex());

    model.take(Source::Stashes(vec![
        entry("stash@{0}", "c"),
        entry("stash@{1}", "a"),
        entry("stash@{2}", "b"),
    ]));
    model.arrange();
    assert_eq!(model.row_of(&key), 2, "the row moved down with its entry");
    assert_eq!(says(&model, 2, Role::Name), "WIP b");
    assert_eq!(model.told(Role::Full, &key, Role::Name), "WIP b");
    assert_eq!(model.told(Role::Full, &key, Role::OidHex), key);

    model.take(Source::Stashes(vec![
        entry("stash@{0}", "c"),
        entry("stash@{1}", "a"),
    ]));
    model.arrange();
    assert_eq!(model.row_of(&key), -1);
    assert_eq!(
        model.told(Role::Full, &key, Role::OidHex),
        "",
        "an entry gone from the list is no row to stand on"
    );
}

/// A tag deleted from outside goes alone; the tags either side stay.
#[test]
fn a_tag_taken_away_goes_alone() {
    let tags = |names: &[&str]| {
        Source::Tags(snapshot(
            Vec::new(),
            names.iter().map(|name| tag(name, false, true)).collect(),
        ))
    };
    let mut model = section("tags", tags(&["v1.0", "v1.1", "v1.2"]));
    model.reshape();
    let edit = kept_across(&mut model, tags(&["v1.0", "v1.2"]));
    assert_eq!(edit.gone, runs_of([1]));
    assert!(edit.come.is_empty());
    assert_eq!(edit.kept, vec![(0, 0), (2, 1)]);
}

/// Told run by run — the runs that went from the foot up, then the runs
/// that came from the head down — the rows Qt holds end as the new
/// arrangement, each at its own place: what `transit` answers `rowCount`
/// and `data` with between the steps (`view::tell_rows`).
#[test]
fn told_run_by_run_the_rows_qt_holds_end_as_the_new_arrangement() {
    let cases: [(&[u64], &[u64]); 5] = [
        (&[1, 2, 3], &[0, 1, 2, 3]),
        (&[1, 2, 3, 4, 5, 6], &[1, 7, 8, 4, 9]),
        (&[10, 20, 30], &[30, 10, 20]),
        (&[], &[1, 2]),
        (&[1, 2], &[]),
    ];
    for (before, after) in cases {
        let edit = edit_between(before, after);
        let mut held = view::held_before(before.len(), &edit);
        for run in edit.gone.iter().rev() {
            view::held_without(&mut held, run);
        }
        // Every run gone, the rows left are the ones that stay, in order.
        assert!(held.iter().all(Option::is_some), "{before:?} → {after:?}");
        for run in &edit.come {
            view::held_with(&mut held, run);
        }
        let arranged: Vec<Option<u32>> =
            (0..after.len()).map(|at| u32::try_from(at).ok()).collect();
        assert_eq!(held, arranged, "{before:?} → {after:?}");
    }
}

/// A remote the listing holds no branch of still has its row, by name
/// among the others, so its menu has somewhere to open
/// (`with_branchless_remotes`); under a filter only where its name
/// matches. One whose rows are only hidden — its removal pressed — has
/// branches and gets none: the row goes with them.
#[test]
fn a_remote_with_no_branch_listed_keeps_a_row_of_its_own() {
    let mut model = section(
        "remotes",
        Source::Remotes(named(
            vec![remote("origin/main"), remote("upstream/main")],
            &["fork", "origin", "pending", "upstream"],
        )),
    );
    let names = |model: &NavSectionModel| -> Vec<String> {
        (0..model.shown_rows())
            .map(|row| says(model, row, Role::Name))
            .collect()
    };
    model.arrange();
    assert_eq!(names(&model), ["fork", "origin", "pending", "upstream"]);
    assert!(flags(&model, 0, Role::Folder));
    assert_eq!(says(&model, 0, Role::Full), "fork");
    assert_eq!(model.total, 2, "the count is of the branches");
    assert_eq!(model.holds, 4, "what the band holds counts their rows too");

    model.filter = "pend".to_string();
    model.arrange();
    assert_eq!(names(&model), ["pending"]);

    model.filter = String::new();
    model.hidden = vec!["upstream/main".to_string()];
    model.arrange();
    assert_eq!(names(&model), ["fork", "origin", "pending"]);
    assert_eq!(model.holds, 3);
}

/// A remote whose refspec writes a reading another remote writes too
/// (`my`'s default writes `my/fork/main` as `my/fork`'s does) holds it:
/// neither gets a row of its own — the tree's folders `my` and `my/fork`
/// are theirs, menu and all.
#[test]
fn remotes_sharing_a_reading_each_hold_it_and_get_no_second_row() {
    let mut model = section(
        "remotes",
        Source::Remotes(named(vec![remote("my/fork/main")], &["my", "my/fork"])),
    );
    assert!(model.branchless_remotes().is_empty());
    model.arrange();
    let names: Vec<String> = (0..model.shown_rows())
        .map(|row| says(&model, row, Role::Full))
        .collect();
    assert_eq!(names, ["my"]);
}

/// A branchless remote whose name the tree already makes a row of — the
/// first segment of a reading no remote owns (`gone` of `gone/main`, the
/// remote `gone` fetching elsewhere) — gets no second row: that row is
/// its row, menu and all.
#[test]
fn a_branchless_remote_the_tree_already_names_gets_no_second_row() {
    let gone = platitude_core::remote::Remote {
        name: "gone".into(),
        fetch: vec!["+refs/heads/*:refs/remotes/elsewhere/*".into()],
        ..Default::default()
    };
    let mut model = section(
        "remotes",
        Source::Remotes(Arc::new(platitude_core::session::RefsSnapshot {
            remotes: vec![remote("gone/main")],
            remote_names: vec!["gone".into()],
            owners: platitude_core::remote::Owners::of_remotes(&[gone]),
            ..Default::default()
        })),
    );
    model.arrange();
    let names: Vec<String> = (0..model.shown_rows())
        .map(|row| says(&model, row, Role::Full))
        .collect();
    assert_eq!(names, ["gone"]);
}

/// With branchless remotes alone the band still holds something: their
/// rows, under a count of no branch (`holds`).
#[test]
fn a_band_of_branchless_remotes_alone_still_holds_their_rows() {
    let mut model = section("remotes", Source::Remotes(named(Vec::new(), &["fork"])));
    model.arrange();
    assert_eq!((model.total, model.holds), (0, 1));
    assert_eq!(model.shown_rows(), 1);

    let mut none = section("remotes", Source::Remotes(named(Vec::new(), &[])));
    none.arrange();
    assert_eq!((none.total, none.holds), (0, 0));
}
