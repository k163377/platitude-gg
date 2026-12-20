//! Tests of the sidebar row's field answers.

use super::super::testkit::*;
use super::super::*;
use platitude_core::offers::TagDeleteHeld;

#[test]
fn a_tag_row_reads_out_of_the_snapshot() {
    let mut model = section(
        "tags",
        Source::Tags(snapshot(
            Vec::new(),
            vec![tag("v1.0", true, true), tag("v2.0-theirs", true, false)],
        )),
    );
    model.arrange();

    assert_eq!(model.shown_rows(), 2);
    assert_eq!(says(&model, 0, Role::Name), "v1.0");
    // A tag never went through the tree, so it has no full name and
    // the sidebar keys it by what it shows.
    assert_eq!(says(&model, 0, Role::Full), "");
    assert_eq!(says(&model, 0, Role::OidHex), oid("a").to_hex());
    assert!(flags(&model, 0, Role::HasRemote));
    assert!(!flags(&model, 0, Role::OnlyRemote));
    assert!(flags(&model, 1, Role::OnlyRemote));
    assert!(!flags(&model, 1, Role::Folder));
    assert_eq!(depth_of(&model, 1), 0);
}

/// Asked by name **and by the push's destination**: a name two remotes
/// disagree about has one answer per remote, and only the destination's
/// bears on the tag menu's push row.
#[test]
fn a_drifted_tag_answers_for_the_remote_the_push_would_go_to() {
    let mut model = section(
        "tags",
        Source::Tags(drifted(
            Vec::new(),
            vec![tag("v1.0", true, true), tag("v2.0", true, true)],
            vec![
                drift("origin", "v1.0", "e"),
                drift("v1.0", "mirror", "c"),
                drift("v1.0", "origin", "b"),
                drift("v2.0", "mirror", "d"),
            ],
        )),
    );
    model.arrange();

    assert_eq!(
        model.remote_tag_drift("v1.0".into(), "origin".into()),
        oid("e").to_hex(),
        "a tag named like a remote on a remote named like a tag: the pair swapped is another one"
    );
    assert_eq!(
        model.remote_tag_drift("origin".into(), "v1.0".into()),
        oid("b").to_hex(),
        "the commit the lease has to be pinned to"
    );
    assert_eq!(
        model.remote_tag_drift("mirror".into(), "v1.0".into()),
        oid("c").to_hex(),
        "a second remote is a second answer, not the same one"
    );
    assert_eq!(
        model.remote_tag_drift("origin".into(), "v2.0".into()),
        "",
        "the destination agrees, whatever some other remote says"
    );
    assert_eq!(
        model.remote_tag_drift("origin".into(), "v3.0".into()),
        "",
        "no remote carries the name at all"
    );
    // The row is decided as the menu opens, so a half-formed question
    // has to answer "no drift".
    assert_eq!(model.remote_tag_drift(String::new(), "v1.0".into()), "");
    assert_eq!(model.remote_tag_drift("origin".into(), String::new()), "");
}

/// The branches and stashes are asked the same question by the same
/// shared row.
#[test]
fn only_the_tags_section_answers_for_a_drift() {
    let mut model = section("branches", Source::Locals(snapshot(Vec::new(), Vec::new())));
    model.arrange();
    assert_eq!(model.remote_tag_drift("origin".into(), "v1.0".into()), "");
    assert_eq!(model.tag_sides("v1.0".into()), "");
    assert!(model.tag_remotes("v1.0".into(), "origin".into()).is_empty());
}

/// Each carrier is marked against the remote this window's tag rows act
/// on, not the copy here — which reading is right is not a question the
/// commits answer (デザイン規約 §左メニューの所作 の TAGS の段).
#[test]
fn a_tag_row_opens_on_its_carriers_and_says_which_stand_apart() {
    let mut model = section(
        "tags",
        Source::Tags(carried(
            Vec::new(),
            vec![
                tag("v-agreed", true, true),
                tag("v-apart", true, true),
                tag("v-fork", true, true),
                tag("v-here", false, true),
            ],
            Vec::new(),
            vec![
                // Both remotes on one commit: nobody stands apart…
                ("v-agreed", "fork", "a"),
                ("v-agreed", "origin", "a"),
                // …and here the fork stands apart from the reference.
                ("v-apart", "fork", "b"),
                ("v-apart", "origin", "a"),
                ("v-fork", "fork", "b"),
            ],
        )),
    );
    model.arrange();
    let said = |name: &str, against: &str| {
        model
            .tag_remotes(name.into(), against.into())
            .iter()
            .map(|carrier| format!("{}:{}", carrier.remote, u8::from(carrier.apart)))
            .collect::<Vec<_>>()
            .join(",")
    };

    assert_eq!(said("v-agreed", "origin"), "fork:0,origin:0", "name order");
    assert_eq!(
        said("v-apart", "origin"),
        "fork:1,origin:0",
        "the reading that is not the reference's is the one marked"
    );
    assert_eq!(
        said("v-apart", "fork"),
        "fork:0,origin:1",
        "read against the other one, the mark moves with it"
    );
    assert_eq!(
        said("v-fork", "origin"),
        "fork:0",
        "nobody stands apart from a reading the reference has not got"
    );
    // Empty, not one empty record: the row with no lines under it is
    // drawn from that.
    assert!(
        model
            .tag_remotes("v-here".into(), "origin".into())
            .is_empty()
    );
    assert!(
        model
            .tag_remotes("v-nobody".into(), "origin".into())
            .is_empty()
    );
    assert!(model.tag_remotes(String::new(), "origin".into()).is_empty());
}

/// The same test for one reading by the commit it stands on: the copy
/// here is asked with its own, a graph row's reading with the row's, and
/// both are weighed against the reference alone.
#[test]
fn a_reading_of_a_tag_is_apart_by_its_commit() {
    let mut model = section(
        "tags",
        Source::Tags(carried(
            Vec::new(),
            // Every tag here stands on `a`.
            vec![tag("v-agreed", true, true), tag("v-moved", true, true)],
            Vec::new(),
            vec![
                ("v-agreed", "origin", "a"),
                ("v-agreed", "fork", "b"),
                ("v-moved", "origin", "b"),
            ],
        )),
    );
    model.arrange();
    let apart =
        |name: &str, at: &str| model.tag_apart_at(name.into(), oid(at).to_hex(), "origin".into());

    assert!(
        !apart("v-agreed", "a"),
        "the copy here stands where origin does"
    );
    assert!(apart("v-agreed", "b"), "the fork's reading does not");
    assert!(
        apart("v-moved", "a"),
        "the copy here, moved off origin's commit"
    );
    assert!(!apart("v-moved", "b"), "the reference's own reading");
    // Decided as a row opens, so a half-formed question answers "no".
    assert!(!model.tag_apart_at("v-moved".into(), "not an id".into(), "origin".into()));
    // With no remote to act on, the remotes decide as they would without
    // the reference among them — the same answer the lines are marked by.
    assert!(model.tag_apart_at("v-moved".into(), oid("a").to_hex(), String::new()));
    assert_eq!(
        model
            .tag_remotes("v-moved".into(), String::new())
            .iter()
            .map(|carrier| carrier.apart)
            .collect::<Vec<_>>(),
        [false],
        "origin's own reading, the only one"
    );
}

/// What the menus and notes of a tag are read off, through the section's
/// slots: who decides, where a delete reaches and why it greys, and which
/// remote a chip names on its own. Every tag here stands on `a`.
#[test]
fn a_tags_menu_and_note_come_off_the_readings() {
    let mut model = section(
        "tags",
        Source::Tags(carried(
            Vec::new(),
            vec![tag("v-pair", true, true), tag("v-split", true, true)],
            Vec::new(),
            vec![
                ("v-pair", "fork", "b"),
                ("v-pair", "mirror", "b"),
                ("v-split", "fork", "a"),
                ("v-split", "mirror", "c"),
            ],
        )),
    );
    model.arrange();

    assert_eq!(
        model.tag_weighed_against("v-pair".into(), "origin".into()),
        "fork, mirror",
        "remotes that agree, named as a sentence lists them"
    );
    assert_eq!(
        model.tag_weighed_against("v-split".into(), "origin".into()),
        ""
    );

    let pair = model.tag_card("v-pair", "origin".into(), "");
    assert_eq!(pair.far.push_remote, "origin");
    assert_eq!(pair.reach, "");
    assert_eq!(pair.far.held_back, TagDeleteHeld::Unnamed);
    assert_eq!(pair.carriers, "fork, mirror");
    let aimed = model.tag_card("v-pair", "origin".into(), "mirror");
    assert_eq!(aimed.far.push_remote, "mirror");
    assert_eq!(aimed.reach, "mirror");
    assert_eq!(aimed.far.held_back, TagDeleteHeld::No);
    assert_eq!(
        aimed.lease,
        oid("b").to_hex(),
        "mirror has it elsewhere than here"
    );

    assert_eq!(
        model.tag_aim_at("v-split".into(), oid("c").to_hex()),
        "mirror"
    );
    assert_eq!(
        model.tag_aim_at("v-split".into(), oid("a").to_hex()),
        "",
        "that chip is the copy here"
    );
    assert_eq!(model.tag_aim_at("v-pair".into(), oid("b").to_hex()), "");
}

/// Which sides a tag's name stands on — what tells the three delete rows
/// apart, since one row of TAGS carries both (`offers::TagSides`).
#[test]
fn a_tag_row_says_which_sides_its_name_stands_on() {
    let mut model = section(
        "tags",
        Source::Tags(snapshot(
            Vec::new(),
            vec![
                tag("v-here", false, true),
                tag("v-both", true, true),
                tag("v-theirs", true, false),
            ],
        )),
    );
    model.arrange();

    assert_eq!(model.tag_sides("v-here".into()), "here");
    assert_eq!(model.tag_sides("v-both".into()), "both");
    assert_eq!(model.tag_sides("v-theirs".into()), "remote");
    // Empty, not `here`, or a section still loading would offer the
    // everyday delete on a tag nobody has.
    assert_eq!(model.tag_sides("v-nobody".into()), "");
    assert_eq!(model.tag_sides(String::new()), "");
}
/// A path changed on both sides has a row in each bucket, and each warns
/// about its own change: the staged list reads the index's mark, the
/// unstaged list the working tree's — never the other side's.
#[test]
fn a_file_changed_on_both_sides_is_marked_on_each_side_for_its_own_change() {
    use platitude_core::eol::{Eol, Notice};
    use platitude_core::session::EolMark;
    let mark = |staged: bool, from: Eol, to: Eol| EolMark {
        path: "src/b.txt".to_string(),
        notice: Notice::Flipped { from, to },
        staged,
    };
    let both = Arc::new(vec![
        mark(true, Eol::Lf, Eol::Crlf),
        mark(false, Eol::Crlf, Eol::Lf),
    ]);
    for (run, staged) in [("staged", true), ("unstaged", false)] {
        let mut model = worktree(run, Source::files(pending()));
        model.tree_view = false;
        model.eol_marks = Arc::clone(&both);
        model.arrange();
        let at = (0..model.shown_rows())
            .find(|&at| says(&model, at, Role::Full) == "src/b.txt")
            .expect("the MM row in this run");
        assert!(
            flags(&model, at, Role::EolMark),
            "{run}: its own side's mark"
        );
        assert!(
            model.eol_marked("src/b.txt".to_string()),
            "{run}: alive on its own side"
        );
        model.point_eol("src/b.txt".to_string());
        assert_eq!(
            (
                model.pointed_eol_from.as_str(),
                model.pointed_eol_to.as_str()
            ),
            if staged {
                ("LF", "CRLF")
            } else {
                ("CRLF", "LF")
            },
            "{run}: worded for its own change"
        );

        // Only the other side's mark: this row has nothing to say.
        model.eol_marks = Arc::new(vec![mark(!staged, Eol::Lf, Eol::Crlf)]);
        assert!(
            !flags(&model, at, Role::EolMark),
            "{run}: the other side's mark is not this row's"
        );
        assert!(
            !model.eol_marked("src/b.txt".to_string()),
            "{run}: nor keeps a card alive"
        );
    }
}

#[test]
fn a_file_row_reads_out_of_the_status() {
    let mut model = section("files", Source::files(pending()));
    model.tree_view = false;
    model.arrange();

    assert_eq!(model.shown_rows(), 5, "the MM entry is a row on each side");
    let row = |at| {
        (
            says(&model, at, Role::Name),
            says(&model, at, Role::Full),
            says(&model, at, Role::Change),
            says(&model, at, Role::Bucket),
            says(&model, at, Role::Group),
        )
    };
    assert_eq!(
        row(0),
        (
            "a.txt".into(),
            "a.txt".into(),
            "UU".into(),
            "conflicts".into(),
            "conflicts".into()
        )
    );
    // Untracked routes as itself and shows in the unstaged run —
    // among the unstaged files by name.
    assert_eq!(
        row(1),
        (
            "c.txt".into(),
            "c.txt".into(),
            "?".into(),
            "untracked".into(),
            "unstaged".into()
        )
    );
    assert_eq!(
        row(2),
        (
            "src/b.txt".into(),
            "src/b.txt".into(),
            "M".into(),
            "unstaged".into(),
            "unstaged".into()
        )
    );
    assert_eq!(
        row(4),
        (
            "src/b.txt".into(),
            "src/b.txt".into(),
            "M".into(),
            "staged".into(),
            "staged".into()
        )
    );
    assert_eq!(says(&model, 3, Role::OrigPath), "old.txt");
    // A path asked for by name answers with its unstaged half.
    assert_eq!(model.change_of("src/b.txt".to_string()), "M");
    assert_eq!(model.change_of("a.txt".to_string()), "UU");
}
#[test]
fn the_short_sections_read_out_of_what_arrived() {
    let mut model = section(
        "stashes",
        Source::Stashes(vec![platitude_core::stash::StashEntry {
            name: "stash@{0}".to_string(),
            oid: oid("c"),
            time: 0,
            message: "On main: a thing".to_string(),
            stands: None,
        }]),
    );
    model.arrange();
    assert_eq!(says(&model, 0, Role::Name), "On main: a thing");
    assert_eq!(
        says(&model, 0, Role::Full),
        oid("c").to_hex(),
        "a stash is known by its commit, not by its place in the list"
    );
    assert_eq!(says(&model, 0, Role::OidHex), oid("c").to_hex());

    let entry = |path: &str, branch: Option<&str>, head: Option<&str>| {
        platitude_core::worktrees::WorktreeEntry {
            path: path.to_string(),
            branch: branch.map(str::to_string),
            head_hex: head.map(|digit| oid(digit).to_hex()),
            // A head-less entry here is the bare one, which carries no
            // branch either.
            bare: head.is_none(),
            detached: false,
            locked: false,
            lock_reason: String::new(),
            prunable: false,
            prune_reason: String::new(),
            // A real listing always opens with the repository's own worktree.
            main: path.ends_with("repo"),
            stopped: false,
            kept: None,
        }
    };
    let mut model = section(
        "worktrees",
        Source::Worktrees {
            list: vec![
                entry("C:/work/repo", Some("main"), Some("a")),
                // Spelled otherwise than `current`, which the mark folds.
                entry("C:\\work\\other", Some("topic"), Some("b")),
                entry("C:/work/bare", None, None),
            ],
            current: "c:/work/other".to_string(),
        },
    );
    model.arrange();
    assert_eq!(says(&model, 0, Role::Name), "repo");
    assert_eq!(says(&model, 0, Role::Full), "C:/work/repo");
    assert_eq!(says(&model, 0, Role::Bucket), "main");
    assert!(!flags(&model, 0, Role::IsHead));
    // The one this window is showing is marked, however git spelled it.
    assert!(flags(&model, 1, Role::IsHead));
    assert_eq!(model.head_row, 1);
    // Where a click on the row lands (デザイン規約 §左メニューの所作).
    assert_eq!(says(&model, 0, Role::OidHex), oid("a").to_hex());
    assert_eq!(says(&model, 1, Role::OidHex), oid("b").to_hex());
    assert_eq!(says(&model, 2, Role::OidHex), "");
}

/// The mark and the words both come out of slots shared with the other
/// kinds, so a change to either would draw the wrong mark
/// (`item::LOCKED`).
#[test]
fn a_worktree_row_wears_the_state_of_its_checkout() {
    let entry = |path: &str, locked: bool, reason: &str, prunable: bool| {
        platitude_core::worktrees::WorktreeEntry {
            path: path.to_string(),
            branch: Some("topic".to_string()),
            head_hex: None,
            bare: false,
            detached: false,
            locked,
            lock_reason: reason.to_string(),
            prunable,
            prune_reason: if prunable {
                "gitdir file points to non-existent location".to_string()
            } else {
                String::new()
            },
            main: path.ends_with("home"),
            stopped: false,
            kept: None,
        }
    };
    let mut model = section(
        "worktrees",
        Source::Worktrees {
            list: vec![
                entry("C:/work/home", false, "", false),
                entry("C:/work/plain", false, "", false),
                entry("C:/work/held", true, "release run", false),
                entry("C:/work/quiet", true, "", false),
                entry("C:/work/gone", false, "", true),
                // git can report both; the lock wins (`item::LOCKED`).
                entry("C:/work/both", true, "release run", true),
            ],
            current: String::new(),
        },
    );
    model.arrange();
    // The main worktree wears the house and has no words: nobody took it.
    assert_eq!(says(&model, 0, Role::Change), "MAIN");
    assert_eq!(says(&model, 0, Role::OrigPath), "");
    assert_eq!(says(&model, 1, Role::Change), "");
    assert_eq!(says(&model, 1, Role::OrigPath), "");
    assert_eq!(says(&model, 2, Role::Change), "LOCKED");
    assert_eq!(says(&model, 2, Role::OrigPath), "release run");
    // A lock given no reason is still a lock.
    assert_eq!(says(&model, 3, Role::Change), "LOCKED");
    assert_eq!(says(&model, 3, Role::OrigPath), "");
    assert_eq!(says(&model, 4, Role::Change), "PRUNABLE");
    assert_eq!(
        says(&model, 4, Role::OrigPath),
        "gitdir file points to non-existent location"
    );
    assert_eq!(says(&model, 5, Role::Change), "LOCKED");
    assert_eq!(says(&model, 5, Role::OrigPath), "release run");
}

/// The reading a branch names carries the branch's pair back, for the
/// line naming that branch (`NavRowFacts`, デザイン規約 §左メニューの所作).
#[test]
fn a_branch_and_the_reading_it_names_answer_the_same_pair() {
    let mut ours = local("main", true);
    ours.counts.ahead = 2;
    ours.counts.behind = 1;
    let mut mine = section("branches", Source::Locals(locals(vec![ours])));
    mine.arrange();
    assert_eq!(counts_at(&mine, 0).map(|c| c.ahead), Some(2));
    assert_eq!(counts_at(&mine, 0).map(|c| c.behind), Some(1));

    let mut read = remote("origin/main");
    read.tracked_by = "main".into();
    read.counts.ahead = 2;
    read.counts.behind = 1;
    let mut theirs = section(
        "remotes",
        // Name order, the way the join hands the list over: the lookups
        // are a binary search over it (`RefsSnapshot::remote_named`).
        Source::Remotes(snapshot(vec![remote("fork/main"), read], Vec::new())),
    );
    // Filtered, so each reading sits right under its remote's row
    // (`build_remote_groups`) rather than under name folders.
    theirs.filter = "main".to_string();
    theirs.arrange();
    assert_eq!(says(&theirs, 0, Role::Name), "fork");
    assert_eq!(says(&theirs, 1, Role::Full), "fork/main");
    assert_eq!(
        counts_at(&theirs, 1).map(|c| c.ahead),
        Some(0),
        "a name alone joins nothing"
    );
    assert_eq!(says(&theirs, 2, Role::Name), "origin");
    assert_eq!(says(&theirs, 3, Role::Full), "origin/main");
    assert_eq!(counts_at(&theirs, 3).map(|c| c.ahead), Some(2));
    assert_eq!(counts_at(&theirs, 3).map(|c| c.behind), Some(1));
    assert_eq!(theirs.tracked_by("origin/main".to_string()), "main");
    assert_eq!(theirs.tracked_by("fork/main".to_string()), "");
    assert_eq!(
        theirs.tracked_by("nobody".to_string()),
        "",
        "a name this section does not carry"
    );
}

/// The remotes section answers whether a remote has a branch by the remote
/// and the branch's own name — a folder of branches is not one, nor is the
/// same name on another remote.
#[test]
fn a_remote_has_a_branch_by_its_own_name() {
    let mut model = section(
        "remotes",
        Source::Remotes(snapshot(
            vec![remote("origin/feature/one"), remote("origin/main")],
            Vec::new(),
        )),
    );
    model.arrange();

    assert!(model.has_remote_branch("origin".to_string(), "main".to_string()));
    assert!(model.has_remote_branch("origin".to_string(), "feature/one".to_string()));
    assert!(
        !model.has_remote_branch("origin".to_string(), "feature".to_string()),
        "a folder of branches"
    );
    assert!(
        !model.has_remote_branch("fork".to_string(), "main".to_string()),
        "another remote's"
    );
}

/// One field, one mark, whichever section the row is in (`item::HELD`).
#[test]
fn a_branch_another_worktree_holds_wears_the_state_in_the_shared_slot() {
    let local = |short: &str, held: bool| platitude_core::session::BranchItem {
        short: short.into(),
        full: format!("refs/heads/{short}").into(),
        oid: oid("a"),
        has_remote: false,
        is_head: false,
        upstream: "".into(),
        upstream_gone: "".into(),
        upstream_local: "".into(),
        upstream_here: false,
        upstream_oid: None,
        upstream_drifted: false,
        held_elsewhere: held,
        tracked_by: "".into(),
        counts: platitude_core::AheadBehind::default(),
    };
    let mut snap = platitude_core::session::RefsSnapshot {
        locals: vec![local("main", false), local("feature/topic-a", true)],
        remotes: Vec::new(),
        tags: Vec::new(),
        tags_by_name: Vec::new(),
        locals_folded: Vec::new(),
        tags_folded: Vec::new(),
        tag_drifts: Vec::new(),
        remote_tags: Arc::default(),
        head: None,
        remote_names: Vec::new(),
        remote_urls: Vec::new(),
        owners: platitude_core::remote::Owners::default(),
        marks: platitude_core::remote::KeptMarks::default(),
        push_tracks: Vec::new(),
        upstream_keys: Vec::new(),
        renamed: Vec::new(),
    };
    snap.locals.sort_by(|a, b| a.short.cmp(&b.short));
    let mut model = section("branches", Source::Locals(std::sync::Arc::new(snap)));
    model.arrange();
    assert_eq!(model.oid_of_name("main".to_string()), oid("a").to_hex());
    assert_eq!(
        model.told(Role::Name, "feature/topic-a", Role::Change),
        "HELD"
    );
    assert_eq!(model.told(Role::Name, "main", Role::Change), "");

    // The worktree holding it is being removed: nobody's until the listing says
    // (デザイン規約 §消す操作は先に画面から消す).
    model.released = vec!["feature/topic-a".to_string()];
    assert_eq!(model.told(Role::Name, "feature/topic-a", Role::Change), "");
}

/// By name, not flag, so the badge and the line it opens cannot disagree
/// (デザイン規約 §左メニューの所作).
#[test]
fn a_branch_carries_the_upstream_that_is_not_here_in_the_shared_slot() {
    let local = |short: &str, gone: &str| platitude_core::session::BranchItem {
        short: short.into(),
        full: format!("refs/heads/{short}").into(),
        oid: oid("a"),
        // The far side deleted it, so no remote-tracking ref sets this.
        has_remote: false,
        is_head: false,
        upstream: "".into(),
        upstream_gone: gone.into(),
        upstream_local: "".into(),
        upstream_here: false,
        upstream_oid: None,
        upstream_drifted: false,
        held_elsewhere: false,
        tracked_by: "".into(),
        counts: platitude_core::AheadBehind::default(),
    };
    let mut snap = platitude_core::session::RefsSnapshot {
        locals: vec![
            local("main", ""),
            local("release-1.2", "origin/release-1.2"),
        ],
        remotes: Vec::new(),
        tags: Vec::new(),
        tags_by_name: Vec::new(),
        locals_folded: Vec::new(),
        tags_folded: Vec::new(),
        tag_drifts: Vec::new(),
        remote_tags: Arc::default(),
        head: None,
        remote_names: Vec::new(),
        remote_urls: Vec::new(),
        owners: platitude_core::remote::Owners::default(),
        marks: platitude_core::remote::KeptMarks::default(),
        push_tracks: Vec::new(),
        upstream_keys: Vec::new(),
        renamed: Vec::new(),
    };
    snap.locals.sort_by(|a, b| a.short.cmp(&b.short));
    let mut model = section("branches", Source::Locals(std::sync::Arc::new(snap)));
    model.arrange();
    assert_eq!(
        model.told(Role::Name, "release-1.2", Role::Bucket),
        "origin/release-1.2"
    );
    // An upstream that is here leaves it empty; the ordinary badge comes
    // off `has_remote`.
    assert_eq!(model.told(Role::Name, "main", Role::Bucket), "");
}

/// What the `switch` / `branch --delete` rows ask before offering
/// (`worktree_holding`).
#[test]
fn the_worktree_holding_a_branch_answers_for_every_other_worktree() {
    let entry = |path: &str, branch: Option<&str>| platitude_core::worktrees::WorktreeEntry {
        path: path.to_string(),
        branch: branch.map(str::to_string),
        head_hex: None,
        bare: false,
        detached: false,
        locked: false,
        lock_reason: String::new(),
        prunable: false,
        prune_reason: String::new(),
        main: path.ends_with("repo"),
        stopped: false,
        kept: None,
    };
    let mut model = section(
        "worktrees",
        Source::Worktrees {
            list: vec![
                // Spelled otherwise than `current`, which the mark folds.
                entry("C:\\work\\repo", Some("main")),
                entry("C:/work/other", Some("topic")),
                entry("C:/work/loose", None),
            ],
            current: "c:/work/repo".to_string(),
        },
    );
    model.arrange();
    assert_eq!(model.worktree_holding("topic".to_string()), "C:/work/other");
    // The worktree this window is in refuses nothing — moving onto the
    // branch it already has out is a no-op.
    assert_eq!(model.worktree_holding("main".to_string()), "");
    assert_eq!(model.worktree_holding("nobody".to_string()), "");
    // A detached row names no branch; the empty string finds nothing.
    assert_eq!(model.worktree_holding(String::new()), "");
}

/// A worktree stopped part-way through a rebase is listed detached, yet
/// holds its branch as git counts it (`WorktreeEntry::kept`) — and what
/// holds it, for the name box, which git turns a rename of it down for from
/// any worktree, the one this window stands on too (`held_by_operation`).
#[test]
fn a_branch_a_stopped_rebase_holds_is_held_by_that_worktree() {
    use platitude_core::worktrees::Keeper;
    let entry = |path: &str, branch: Option<&str>, kept: Option<(&str, Keeper)>| {
        platitude_core::worktrees::WorktreeEntry {
            path: path.to_string(),
            branch: branch.map(str::to_string),
            head_hex: None,
            bare: false,
            detached: branch.is_none(),
            locked: false,
            lock_reason: String::new(),
            prunable: false,
            prune_reason: String::new(),
            main: path.ends_with("repo"),
            stopped: false,
            kept: kept.map(|(branch, by)| platitude_core::worktrees::KeptBranch {
                branch: branch.to_string(),
                by,
            }),
        }
    };
    let mut model = section(
        "worktrees",
        Source::Worktrees {
            list: vec![
                entry("C:/work/repo", None, Some(("main", Keeper::Bisect))),
                entry("C:/work/rebasing", None, Some(("topic", Keeper::Rebase))),
                entry("C:/work/plain", Some("plain"), None),
            ],
            current: "c:/work/repo".to_string(),
        },
    );
    model.arrange();
    assert_eq!(
        model.worktree_holding("topic".to_string()),
        "C:/work/rebasing"
    );
    let held = |branch: &str| {
        model
            .held_by_operation_of(branch)
            .map(|mark| (mark.by, mark.path, mark.here))
    };
    assert_eq!(
        held("topic"),
        Some(("rebase".to_string(), "C:/work/rebasing".to_string(), false))
    );
    assert_eq!(
        held("main"),
        Some(("bisect".to_string(), "C:/work/repo".to_string(), true)),
        "this window's own worktree holds it too"
    );
    assert_eq!(
        held("plain"),
        None,
        "checked out is no stop: git renames it"
    );
    assert_eq!(held("nobody"), None);
}

/// What the BRANCH card names, and in which colour, when the upstream
/// comes off: wherever the configured upstream stands — a remote reading,
/// a branch here (the one the worktree is on, or another), or gone
/// (`card_of`'s `upstream` / `upstreamHere`, read by core's
/// `upstream_place` on the tree the menu stands on, デザイン規約 §ref の種別).
#[test]
fn an_upstream_is_named_wherever_it_stands() {
    let mut reads = local("reads", false);
    reads.upstream = "origin/reads".into();
    let here = |short: &str, on: &str| {
        let mut branch = local(short, false);
        branch.upstream_local = on.into();
        branch.upstream_here = true;
        branch
    };
    let mut lost = local("lost", false);
    lost.upstream_gone = "origin/lost".into();
    let mut lost_here = local("lost-here", false);
    lost_here.upstream_gone = "base".into();
    lost_here.upstream_here = true;
    let mut list = vec![
        reads,
        here("stacked", "main"),
        here("aside", "stacked"),
        lost,
        lost_here,
        local("main", true),
        local("plain", false),
    ];
    list.sort_by(|a, b| a.short.cmp(&b.short));
    let mut model = section("branches", Source::Locals(locals(list)));
    model.arrange();
    let on_main = platitude_core::offers::TreeStanding {
        branch: "main".to_string(),
        ..Default::default()
    };
    let told = |name: &str| {
        let card = model.all.branch_upstream(name);
        (
            card.upstream.clone(),
            platitude_core::offers::upstream_place(&card.upstream, card.upstream_here, &on_main)
                .word()
                .to_string(),
        )
    };
    let pair = |named: &str, place: &str| (named.to_string(), place.to_string());
    assert_eq!(told("reads"), pair("origin/reads", "remote"));
    assert_eq!(
        told("stacked"),
        pair("main", "current"),
        "the branch the worktree is on"
    );
    assert_eq!(told("aside"), pair("stacked", "local"));
    assert_eq!(
        told("lost"),
        pair("origin/lost", "remote"),
        "gone, named all the same"
    );
    assert_eq!(told("lost-here"), pair("base", "local"));
    assert_eq!(told("plain"), pair("", ""), "nothing to take off");
    assert_eq!(
        told("nobody"),
        pair("", ""),
        "a name this section does not carry"
    );
}

/// What the BRANCH card reads of its upstream comes in one record
/// (`card_of`): the reading and its commit, the upstream it is
/// configured with, and the far side core reads off the same row. A row
/// that is no local branch's reads nothing over there, even where a local
/// branch carries its name.
#[test]
fn a_branch_card_reads_its_upstream_off_one_record() {
    use platitude_core::offers::{BranchFar, Tracks};
    let mut reads = local("reads", false);
    reads.upstream = "origin/reads".into();
    reads.upstream_oid = Some(oid("b"));
    reads.upstream_drifted = true;
    let mut lost = local("lost", false);
    lost.upstream_gone = "origin/lost".into();
    let mut list = vec![reads, lost, local("origin/reads", false)];
    list.sort_by(|a, b| a.short.cmp(&b.short));
    let snapshot = platitude_core::session::RefsSnapshot {
        locals: list,
        remote_names: vec!["origin".to_string()],
        ..Default::default()
    };
    let mut model = section("branches", Source::Locals(Arc::new(snapshot)));
    model.arrange();
    let card = |kind: &str, name: &str| model.card_record(kind, name, String::new(), "");

    assert_eq!(
        card("branch", "reads"),
        Some(CardRecord::Branch(BranchUpstream {
            far: Some(BranchFar {
                tracks: Tracks::Drifted,
                has_remote: true,
                ahead: 0,
            }),
            counterpart: "origin/reads".to_string(),
            counterpart_oid: oid("b").to_hex(),
            upstream: "origin/reads".to_string(),
            upstream_here: false,
            upstream_oid: oid("b").to_hex(),
        }))
    );
    assert_eq!(
        card("branch", "lost"),
        Some(CardRecord::Branch(BranchUpstream {
            far: Some(BranchFar {
                tracks: Tracks::Gone,
                has_remote: true,
                ahead: 0,
            }),
            upstream: "origin/lost".to_string(),
            ..BranchUpstream::default()
        })),
        "gone: no reading to name or lease to, an upstream to take off"
    );
    assert_eq!(
        card("remote", "origin/reads"),
        Some(CardRecord::Branch(BranchUpstream::default())),
        "a remote branch's row, whatever local branch carries its name"
    );
    assert!(
        matches!(card("tag", "reads"), Some(CardRecord::Tag(_))),
        "a tag's row stands on its menu"
    );
    assert_eq!(
        card("stash", &oid("c").to_hex()),
        None,
        "a row with no card"
    );
}

/// Both doors' push answers off one snapshot, leased by one hand: the
/// toolbar's (`headPushFacts`, the branch HEAD is on as the worktree holds
/// it) and a branch row's (`branchPushFacts`) name as the overwrite's lease
/// the commit the remote branches list where the counts are against. The row
/// of the branch the tree is on has no seat: its door is the toolbar.
#[test]
fn both_doors_lease_to_the_listed_tip_off_one_snapshot() {
    use platitude_core::offers::TreeStanding;
    use platitude_core::remote::{HeadBranch, HeadPush};
    let mut topic = local("topic", false);
    topic.upstream = "origin/topic".into();
    topic.counts = platitude_core::AheadBehind {
        ahead: 1,
        behind: 1,
    };
    let snap = Arc::new(platitude_core::session::RefsSnapshot {
        locals: vec![local("main", true), topic],
        remotes: vec![remote("origin/main"), remote("origin/topic")],
        remote_names: vec!["origin".into()],
        ..Default::default()
    });
    let branches = section("branches", Source::Locals(Arc::clone(&snap)));
    let remotes = section("remotes", Source::Remotes(snap));
    let on_main = || {
        crate::encode::Standing::new(TreeStanding {
            branch: "main".into(),
            ..TreeStanding::default()
        })
    };
    let tip = oid("b").to_hex();

    let row = branches.branch_push_facts("topic".into(), "origin".into(), true, on_main());
    assert_eq!(
        (row.state.as_str(), row.overwrites, row.lease.as_str()),
        ("diverged", true, tip.as_str())
    );
    let head = HeadPush::Read(HeadBranch {
        name: "main".into(),
        upstream: Some("origin/main".into()),
        upstream_counts: Some(platitude_core::AheadBehind {
            ahead: 0,
            behind: 2,
        }),
        ..HeadBranch::default()
    });
    let toolbar = remotes.head_push_facts(One::new(head), "origin".into(), true);
    assert_eq!(
        (
            toolbar.state.as_str(),
            toolbar.target.as_str(),
            toolbar.lease.as_str()
        ),
        ("behind", "origin/main", tip.as_str())
    );
    let own = branches.branch_push_facts("main".into(), "origin".into(), true, on_main());
    assert_eq!(
        own.state, "closed",
        "the branch the tree is on: the toolbar's"
    );
    let closed = branches.branch_push_facts("topic".into(), "origin".into(), false, on_main());
    assert_eq!(closed.state, "closed", "a tab that is not open");
}

/// What `GitFacts.menuOn` reads off the record a card hands it as it was
/// read: its far side, whichever model's record it is (`CardRecord`).
#[test]
fn a_cards_record_is_read_as_its_far_side() {
    use platitude_core::offers::{BranchFar, FarSide, TagFar, TagSides, Tracks};
    let far = BranchFar {
        tracks: Tracks::Together,
        has_remote: true,
        ahead: 1,
    };
    let upstream = BranchUpstream {
        far: Some(far),
        counterpart: "origin/main".to_string(),
        counterpart_oid: oid("b").to_hex(),
        upstream: "origin/main".to_string(),
        upstream_here: false,
        upstream_oid: oid("b").to_hex(),
    };
    let read = |map: &qtbridge::qtbridge_type_lib::QVariantMap| {
        CardRecord::from_map(map).map(|card| card.far())
    };
    assert_eq!(read(&upstream.to_map()), Some(FarSide::Branch(far)));
    assert_eq!(
        CardRecord::from_map(&upstream.to_map()),
        Some(CardRecord::Branch(upstream.clone())),
        "handed back whole"
    );
    assert_eq!(
        read(&BranchUpstream::default().to_map()),
        Some(FarSide::Unread),
        "a row that is no local branch's"
    );
    let tag = TagFar {
        sides: Some(TagSides::Both),
        push_remote: "origin".to_string(),
        held_back: TagDeleteHeld::Drifted,
    };
    let menu = TagMenu {
        reach: "origin".to_string(),
        far: tag.clone(),
        ..TagMenu::default()
    };
    assert_eq!(read(&menu.to_map()), Some(FarSide::Tag(tag)));
}

/// What a rename asks about: the remote branch the renamed one is measured
/// against, whether its row is listed or gone from the list — and nothing
/// for a branch measured against one here, which no remote carries, nor for
/// one whose upstream is unlisted because it is fetched outside the remote
/// branches, which is there all the same (`upstream_to_carry`, デザイン規約
/// §手元の改名の後のリモート).
#[test]
fn a_rename_asks_about_a_remote_upstream_listed_or_gone() {
    let mut reads = local("reads", false);
    reads.upstream = "origin/reads".into();
    let mut stacked = local("stacked", false);
    stacked.upstream_local = "main".into();
    stacked.upstream_here = true;
    let mut lost = local("lost", false);
    lost.upstream_gone = "origin/lost".into();
    let mut lost_here = local("lost-here", false);
    lost_here.upstream_gone = "base".into();
    lost_here.upstream_here = true;
    // As `RefJoins::upstream_gone` leaves a ref outside `refs/remotes/`.
    let mut mirrored = local("mirrored", false);
    mirrored.upstream_gone = "refs/mirror/origin/mirrored".into();
    let mut list = vec![
        reads,
        stacked,
        lost,
        lost_here,
        mirrored,
        local("main", true),
        local("plain", false),
    ];
    list.sort_by(|a, b| a.short.cmp(&b.short));
    let snapshot = platitude_core::session::RefsSnapshot {
        locals: list,
        owners: crate::models::nav::testkit::owners(&["origin"]),
        ..Default::default()
    };
    let mut model = section("branches", Source::Locals(Arc::new(snapshot)));
    model.arrange();
    let asked = |name: &str| model.upstream_to_carry(name.to_string());
    assert_eq!(asked("reads"), "origin/reads");
    assert_eq!(
        asked("lost"),
        "origin/lost",
        "gone, asked about all the same"
    );
    assert_eq!(asked("stacked"), "", "a branch here");
    assert_eq!(asked("lost-here"), "", "a branch here, gone or not");
    assert_eq!(asked("mirrored"), "", "no remote here owns the name");
    assert_eq!(asked("plain"), "", "measured against nothing");
    assert_eq!(asked("nobody"), "", "a name this section does not carry");
}
