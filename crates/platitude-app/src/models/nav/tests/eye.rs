//! Tests of the eye a row and a heading wear for the graph
//! (`Role::GraphEye`, `NavSectionModel::graph_eye`) and the key a press on
//! one is about (`graph_key`).

use super::super::testkit::*;
use super::super::*;
use platitude_core::hiding::{self, Hiding};

fn rules(hidden: &[&str]) -> Arc<Hiding> {
    Arc::new(Hiding::from_keys(hidden.iter().copied()))
}

fn branches(hidden: &[&str]) -> NavSectionModel {
    let mut model = section(
        "branches",
        Source::Locals(locals(vec![
            local("feature/a", false),
            local("feature/b", false),
            local("main", true),
        ])),
    );
    model.head_name = "main".to_string();
    model.hiding = rules(hidden);
    model.arrange();
    model
}

/// A hidden folder says so on its own row and on every row in it, and the
/// rest of the section stays shown.
#[test]
fn a_hidden_folder_hides_its_rows() {
    let model = branches(&["refs/heads/feature/"]);
    assert!(flags(&model, 0, Role::Folder));
    assert_eq!(says(&model, 0, Role::GraphEye), "hidden");
    assert_eq!(says(&model, 1, Role::GraphEye), "hidden");
    assert_eq!(says(&model, 2, Role::GraphEye), "hidden");
    assert_eq!(says(&model, 3, Role::Full), "main");
    assert_eq!(says(&model, 3, Role::GraphEye), "shown");
    assert_eq!(
        model.graph_eye("", true),
        "shown",
        "a rule on some of the section is not one on all of it"
    );

    // The press is about what the row names: the folder with its slash, a
    // branch by its ref.
    assert_eq!(
        model.graph_key(&says(&model, 0, Role::Full), true).unwrap(),
        "refs/heads/feature/"
    );
    assert_eq!(
        model
            .graph_key(&says(&model, 2, Role::Full), false)
            .unwrap(),
        "refs/heads/feature/b"
    );
}

/// The section hidden whole hides the branch HEAD is on like any other: the
/// graph draws it while HEAD is there, and the row says what stands.
#[test]
fn a_hidden_section_hides_the_current_branch_too() {
    let model = branches(&[hiding::BRANCHES]);
    assert_eq!(model.graph_eye("", true), "hidden");
    assert_eq!(model.graph_eye("main", false), "hidden");
    assert_eq!(says(&model, 3, Role::GraphEye), "hidden");
}

/// A remote's own row is the folder of that remote's branches, and a tag
/// row is keyed by the name it shows (it has no tree path).
#[test]
fn a_remote_row_is_its_branches_folder_and_a_tag_row_its_ref() {
    let mut remotes = section(
        "remotes",
        Source::Remotes(named(vec![remote("origin/main")], &["origin"])),
    );
    remotes.hiding = rules(&["refs/remotes/origin/"]);
    remotes.arrange();
    assert_eq!(says(&remotes, 0, Role::Full), "origin");
    assert_eq!(says(&remotes, 0, Role::GraphEye), "hidden");
    assert_eq!(
        remotes.graph_key("origin", true).unwrap(),
        "refs/remotes/origin/"
    );
    remotes.hiding = rules(&["refs/remotes/origin/main"]);
    assert_eq!(
        remotes.graph_eye("origin", true),
        "shown",
        "a rule on one of its branches is not one on all"
    );

    let mut tags = section(
        "tags",
        Source::Tags(snapshot(
            Vec::new(),
            vec![tag("v1.0", true, true), tag("v2.0", false, true)],
        )),
    );
    tags.hiding = rules(&["refs/tags/v2.0"]);
    tags.arrange();
    assert_eq!(says(&tags, 0, Role::GraphEye), "shown");
    assert_eq!(says(&tags, 1, Role::GraphEye), "hidden");
    assert_eq!(tags.graph_key("v2.0", false).unwrap(), "refs/tags/v2.0");
}

/// Every row of a section has a key among the ones a press on an eye is
/// weighed with, a remote with no branch listed by its own row's: shown one
/// branch of another, the remote stays hidden.
#[test]
fn a_remote_with_no_branch_listed_is_among_the_sections_keys() {
    let remotes = section(
        "remotes",
        Source::Remotes(named(
            vec![remote("origin/dev"), remote("origin/main")],
            &["fork", "origin"],
        )),
    );
    let mut listed: Vec<String> = remotes.graph_keys().collect();
    listed.sort();
    assert_eq!(
        listed,
        [
            "refs/remotes/fork/",
            "refs/remotes/origin/dev",
            "refs/remotes/origin/main"
        ]
    );
    let shown = rules(&[hiding::REMOTES]).toggled(
        "refs/remotes/origin/main",
        listed.iter().map(String::as_str),
    );
    assert!(shown.hides("refs/remotes/fork/") && shown.hides("refs/remotes/origin/dev"));
}

/// A click on a hidden row names what puts it back: itself, or the hidden
/// branch a worktree stands on, which took its commit off the graph. By the
/// rules as they stand at the click, not as the rows were drawn: the listing
/// of the branches moves the one on a branch, and none of the worktrees need
/// follow it.
#[test]
fn a_click_names_the_hidden_branch_its_worktree_stands_on() {
    let tab = crate::hub::testkit::installed_tab();
    crate::hub::testkit::open_installed_tab(tab);
    let mut trees = section(
        "worktrees",
        Source::Worktrees {
            list: vec![
                worktree_entry("C:/work/repo", Some("main"), None),
                worktree_entry("C:/work/other", Some("topic"), None),
                worktree_entry("C:/work/loose", None, None),
            ],
            current: "c:/work/repo".to_string(),
        },
    );
    trees.tab_id = tab;
    trees.arrange();
    for key in ["refs/heads/topic", "worktrees/c:/work/loose"] {
        crate::hub::with_session(tab, |session| session.toggle_hiding(key, []));
    }
    let key = |path| trees.hidden_key(path);
    assert_eq!(key("C:/work/other").as_deref(), Some("refs/heads/topic"));
    assert_eq!(
        key("C:/work/loose").as_deref(),
        Some("worktrees/c:/work/loose")
    );
    assert_eq!(key("C:/work/repo"), None, "nothing it stands on is hidden");
}

/// Every section's heading is keyed by the section, and a name that is not
/// there keys nothing.
#[test]
fn a_heading_is_keyed_by_its_section() {
    let of = |kind| section(kind, Source::default()).graph_key("", true);
    assert_eq!(
        ["branches", "remotes", "worktrees", "stashes", "tags"].map(|kind| of(kind).unwrap()),
        hiding::SECTIONS
    );
    assert_eq!(
        section("stashes", Source::default()).graph_key("", false),
        None
    );
}
