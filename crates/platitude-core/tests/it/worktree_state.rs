//! status / stash against real git: regenerates the committed parser
//! fixtures under tests/fixtures/ (`capture_fixtures`; the parsing checks
//! are unit tests beside each parser) and reads the same scenarios live in
//! [`periodic`]. Op-state detection is pinned in `integrate_integration`.

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use crate::support::TestRepo;
use crate::support::exec::env;
use platitude_core::status::StatusItem;
use platitude_core::{stash, status};

/// staged add + staged rename + unstaged modify + untracked, on main with
/// two commits of history.
fn dirty_scenario() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "line1\nline2\n", "initial");
    repo.commit_file("old name.txt", "rename me\n", "add file to rename");
    repo.write_file("staged.txt", "new\n");
    repo.git(&["add", "--", "staged.txt"]);
    // The rename keeps spaces and unicode in both names.
    repo.git(&["mv", "old name.txt", "новый 名前.txt"]);
    repo.write_file("a.txt", "line1 changed\nline2\n");
    repo.write_file("untracked dir/inner.txt", "u\n");
    repo
}

fn fixture_dir() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
}

/// Writes the committed fixtures anew from real git
/// (`tests/fixtures/README.md` has the command). The variable is what asks
/// for it: this writes into the source tree, and `--ignored` under any
/// broader filter reaches it too. Without it the test fails rather than
/// passes, so nobody takes a run that wrote nothing for a regeneration.
#[tokio::test]
#[ignore = "rewrites the committed fixtures: run by hand, as tests/fixtures/README.md says"]
async fn capture_fixtures() {
    assert!(
        std::env::var_os("_PGG_WRITE_FIXTURES").is_some(),
        "_PGG_WRITE_FIXTURES is not set: the committed fixtures are left as they are"
    );
    let mut repo = dirty_scenario();
    let status_bytes = repo.git_raw(&["status", "--porcelain=v2", "-z", "--branch", "-uall"]);
    std::fs::create_dir_all(fixture_dir()).unwrap();
    std::fs::write(fixture_dir().join("status_v2.bin"), &status_bytes).unwrap();

    let mut stash_repo = TestRepo::init();
    stash_repo.commit_file("f.txt", "base\n", "base");
    stash_repo.write_file("f.txt", "wip 1\n");
    stash_repo.git(&["stash", "push", "-m", "first stash メッセージ"]);
    stash_repo.write_file("f.txt", "wip 2\n");
    stash_repo.git(&["stash", "push"]);
    let stash_bytes = stash_repo.git_raw(&["stash", "list", "-z", stash::STASH_FORMAT_ARG]);
    std::fs::write(fixture_dir().join("stash_list.bin"), &stash_bytes).unwrap();
}

/// What the pre-merge run leaves out: the fixtures' two scenarios read
/// live. The parsers read the committed bytes pre-merge
/// (`status::tests::committed_status_fixture_parses`,
/// `stash::list::tests::committed_stash_fixture_parses`) and every session open
/// reads both live, so what is left is whether git still writes those bytes.
mod periodic {
    use super::*;

    #[tokio::test]
    #[ignore = "duplicates committed_status_fixture_parses: not worth the pre-merge run"]
    async fn status_buckets_reflect_the_worktree() {
        let repo = dirty_scenario();
        let (executor, cancel) = env();

        let s = status::load(&executor, &repo.path, &cancel).await.unwrap();
        assert_eq!(s.branch_head.as_deref(), Some("main"));
        assert!(s.branch_oid.is_some());
        assert!(!s.has_conflicts());

        let staged: Vec<&str> = s.staged().map(StatusItem::path).collect();
        assert!(staged.contains(&"staged.txt"));
        assert!(staged.contains(&"новый 名前.txt"), "renamed target staged");

        let rename = s
            .items
            .iter()
            .find_map(|i| match i {
                StatusItem::Tracked {
                    staged: 'R',
                    path,
                    orig_path: Some(orig),
                    ..
                } => Some((path.as_str(), orig.as_str())),
                _ => None,
            })
            .expect("rename entry present");
        assert_eq!(rename, ("новый 名前.txt", "old name.txt"));

        let unstaged: Vec<&str> = s.unstaged().map(StatusItem::path).collect();
        assert_eq!(unstaged, vec!["a.txt"]);

        let untracked: Vec<&str> = s.untracked().map(StatusItem::path).collect();
        assert_eq!(
            untracked,
            vec!["untracked dir/inner.txt"],
            "-uall expands a new directory into its files"
        );
    }

    #[tokio::test]
    #[ignore = "duplicates committed_stash_fixture_parses: not worth the pre-merge run"]
    async fn stash_list_round_trips() {
        let mut repo = TestRepo::init();
        repo.commit_file("f.txt", "base\n", "base");

        repo.write_file("f.txt", "wip 1\n");
        repo.git(&["stash", "push", "-m", "first stash メッセージ"]);
        repo.write_file("f.txt", "wip 2\n");
        repo.git(&["stash", "push"]);

        let (executor, cancel) = env();
        let stashes = stash::load(&executor, &repo.path, &cancel).await.unwrap();

        assert_eq!(stashes.len(), 2);
        assert_eq!(stashes[0].name, "stash@{0}");
        assert_eq!(stashes[1].name, "stash@{1}");
        assert!(stashes[0].message.starts_with("WIP on main"));
        assert!(stashes[1].message.contains("first stash メッセージ"));
        assert!(stashes.iter().all(|s| s.time > 0));
    }
}
