//! What a section's source answers about the refs it holds.

use super::super::testkit::*;
use super::super::*;

/// A remote's branches and the commits they stand on are the rows it owns
/// by its refspec, not every row its name opens: a remote named `my` is
/// not `team/fork`'s, and beside one called `my/fork` (a hand-written
/// config: `git remote add` refuses the pair) both fetch into
/// `my/fork/main`, which git sets up tracking for under neither.
#[test]
fn a_remotes_branches_and_their_tips_are_the_rows_it_owns() {
    let mut fork = remote("team/fork/main");
    fork.oid = oid("d");
    let source = Source::Remotes(named(vec![fork, remote("team/main")], &["team/fork", "my"]));
    assert_eq!(source.branches_on("team/fork"), vec!["main"]);
    assert_eq!(source.tips_on("team/fork"), vec![oid("d")]);
    assert!(source.branches_on("team").is_empty(), "no remote `team`");
    assert!(source.tips_on("other").is_empty());

    let mut nested = remote("my/fork/main");
    nested.oid = oid("d");
    let source = Source::Remotes(named(vec![nested, remote("my/main")], &["my", "my/fork"]));
    assert_eq!(source.branches_on("my"), vec!["main"]);
    assert_eq!(source.tips_on("my"), vec![oid("b")]);
    assert!(
        source.branches_on("my/fork").is_empty(),
        "both own it: neither"
    );
}

/// A row is asked for by what its key names it by: a ref by its full name —
/// a tag whichever side has it —, a stash by its commit, a worktree by its
/// path — never by the label a stash's or a worktree's row shows, nor by a
/// folder the refs stand under.
#[test]
fn a_section_says_whether_a_row_still_stands_by_the_name_its_key_carries() {
    let source = Source::Locals(locals(vec![local("feature/login", false)]));
    assert!(source.lists("feature/login"));
    assert!(!source.lists("login") && !source.lists("feature") && !source.lists("gone"));

    let source = Source::Remotes(named(vec![remote("origin/main")], &["origin"]));
    assert!(source.lists("origin/main"));
    assert!(!source.lists("main") && !source.lists("origin"));

    let source = Source::Tags(snapshot(Vec::new(), vec![tag("v1", true, false)]));
    assert!(source.lists("v1"));
    assert!(!source.lists("v2"));

    let source = Source::Stashes(vec![platitude_core::stash::StashEntry {
        name: "stash@{0}".into(),
        oid: oid("a"),
        time: 0,
        message: "WIP a".into(),
        stands: None,
    }]);
    assert!(source.lists(&oid("a").to_hex()));
    assert!(!source.lists("WIP a") && !source.lists("stash@{0}"));

    let source = Source::Worktrees {
        list: vec![worktree_entry("C:/work/side", None, None)],
        current: "c:/work/repo".to_string(),
    };
    assert!(
        source.lists("C:/work/side"),
        "no commit yet, and listed all the same"
    );
    assert!(!source.lists("side"));

    assert!(!Source::Waiting.lists(""));
}

/// A remote row's PR is looked up by its name over there, read where the
/// writes read the row: `my/fork/main` is `main`, not `fork/main`; a row no
/// remote owns is on no remote to hold one.
#[test]
fn a_remote_rows_pr_key_is_its_name_on_the_owning_remote() {
    let source = Source::Remotes(named(Vec::new(), &["origin", "my/fork"]));
    let owners = source.owners();
    assert_eq!(pr_key("my/fork/main", owners).as_deref(), Some("main"));
    assert_eq!(pr_key("origin/main", owners).as_deref(), Some("main"));
    assert_eq!(pr_key("gone/feature/x", owners), None);
    assert_eq!(pr_key("main", owners), None);
}

/// A local branch reaches over there through its upstream, so whose that
/// reading is and the remotes that fetch into it are asked of the branches
/// section, off the remotes' refspecs: `12` tracks `prs/12`, which
/// `origin` fetches from `refs/pull/12/head`, and `y` tracks a reading
/// `mirror` and `origin` both fetch into. One measured against a branch
/// here, or against nothing, greys nothing over there.
#[test]
fn a_local_branch_reads_whose_its_upstream_is_off_the_refspecs() {
    use platitude_core::remote::{Owners, Owning, Remote};
    let tracking = |short: &str, upstream: &str| platitude_core::session::BranchItem {
        upstream: upstream.into(),
        ..local(short, false)
    };
    let here = platitude_core::session::BranchItem {
        upstream_local: "main".into(),
        upstream_here: true,
        ..local("base", false)
    };
    let remote = |name: &str, fetch: &[&str]| Remote {
        name: name.into(),
        fetch: fetch.iter().map(|spec| (*spec).to_string()).collect(),
        ..Default::default()
    };
    let mut refs = platitude_core::session::RefsSnapshot {
        locals: vec![
            tracking("12", "prs/12"),
            here,
            local("free", false),
            tracking("x", "origin/x"),
            tracking("y", "origin/y"),
        ],
        owners: Owners::of_remotes(&[
            remote("mirror", &["+refs/heads/y:refs/remotes/origin/y"]),
            remote(
                "origin",
                &[
                    "+refs/heads/*:refs/remotes/origin/*",
                    "+refs/pull/*/head:refs/remotes/prs/*",
                ],
            ),
        ]),
        ..Default::default()
    };
    refs.index_locals();
    let model = section("branches", Source::Locals(Arc::new(refs)));
    let read = |name: &str| {
        (
            model.owning_of("branch", name),
            model.fetchers_of("branch", name),
        )
    };
    assert_eq!(read("12"), (Owning::Ref, vec!["origin"]));
    assert_eq!(
        model.fetched_from_of("branch", "12").as_deref(),
        Some("refs/pull/12/head"),
        "the ref over there the words name"
    );
    assert_eq!(
        model.fetched_from_of("branch", "y"),
        None,
        "two remotes fetch into it"
    );
    assert_eq!(read("x"), (Owning::Branch, vec!["origin"]));
    assert_eq!(read("y"), (Owning::Shared, vec!["mirror", "origin"]));
    assert_eq!(read("base"), (Owning::Branch, vec![]));
    assert_eq!(read("free"), (Owning::Branch, vec![]));
    assert_eq!(
        model.owning_of("remote", "prs/12"),
        Owning::Nobody,
        "a remote row is the remotes section's to answer"
    );
}

/// A remote row's rename box asks the remotes section what that remote
/// would turn down (`RefsSnapshot::remote_clash`): the branch replaced is
/// in the way of a folder made of it, and names the row as listed.
#[test]
fn a_remote_branch_replaced_clashes_with_its_own_folder() {
    let mut model = section(
        "remotes",
        Source::Remotes(named(
            vec![remote("origin/feature"), remote("origin/main")],
            &["origin"],
        )),
    );
    model.arrange();
    let clash = |name: &str, except: &str| {
        model
            .remote_clash("origin".into(), name.into(), except.into())
            .as_ref()
            .map(|clash| (clash.kind.clone(), clash.with.clone()))
    };

    assert_eq!(
        clash("feature/renamed", "feature"),
        Some(("under".into(), "origin/feature".into()))
    );
    assert_eq!(
        clash("main", "feature"),
        Some(("taken".into(), String::new()))
    );
    assert_eq!(clash("feature", "feature"), None, "unchanged");
    assert_eq!(clash("renamed", "feature"), None);
}
