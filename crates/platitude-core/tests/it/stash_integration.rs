//! Stash operations against real repositories. What git does with the two
//! push options nothing here asks for is in [`periodic`].

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use crate::support::exec::env;
use crate::support::{TestRepo, oid};
use platitude_core::stash::{self, PushOptions};
use platitude_core::status;

#[tokio::test]
async fn stash_push_drop_and_pop() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.write_file("a.txt", "edited\n");
    let (exec, cancel) = env();

    stash::push(
        &exec,
        &repo.path,
        "my work in progress",
        PushOptions::default(),
        &[],
        &cancel,
    )
    .await
    .expect("stash push");

    let entries = stash::load(&exec, &repo.path, &cancel)
        .await
        .expect("stash list");
    assert_eq!(entries.len(), 1);
    assert!(
        entries[0].message.contains("my work in progress"),
        "custom message kept: {}",
        entries[0].message
    );
    assert_eq!(
        std::fs::read_to_string(repo.path.join("a.txt")).unwrap(),
        "one\n",
        "working tree restored"
    );

    stash::pop(&exec, &repo.path, entries[0].oid, &cancel)
        .await
        .expect("stash pop");
    assert_eq!(
        std::fs::read_to_string(repo.path.join("a.txt")).unwrap(),
        "edited\n"
    );
    assert!(
        stash::load(&exec, &repo.path, &cancel)
            .await
            .expect("stash list")
            .is_empty(),
        "pop removes the entry"
    );
}

/// git 2.55's `stash.index` would make a plain apply or pop put back what
/// was staged as staged (`--index`); here they put it back unstaged, as
/// their names say, and only `pop_with_index` keeps the split.
#[tokio::test]
async fn apply_and_pop_put_staged_work_back_unstaged_whatever_stash_index_says() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.git(&["config", "stash.index", "true"]);
    repo.write_file("a.txt", "staged\n");
    repo.git(&["add", "a.txt"]);
    repo.git(&["stash", "push", "-m", "staged work"]);
    let entry = oid(&repo.git(&["rev-parse", "stash@{0}"]));
    let (exec, cancel) = env();

    stash::apply(&exec, &repo.path, entry, &cancel)
        .await
        .expect("stash apply");
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "", "apply");
    repo.git(&["checkout", "--", "a.txt"]);

    stash::pop(&exec, &repo.path, entry, &cancel)
        .await
        .expect("stash pop");
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "", "pop");
    assert_eq!(
        std::fs::read_to_string(repo.path.join("a.txt")).unwrap(),
        "staged\n"
    );
}

#[tokio::test]
async fn stash_includes_untracked_when_asked() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.write_file("new.txt", "fresh\n");
    let (exec, cancel) = env();

    stash::push(
        &exec,
        &repo.path,
        "with untracked",
        PushOptions {
            include_untracked: true,
            ..Default::default()
        },
        &[],
        &cancel,
    )
    .await
    .expect("stash push -u");
    assert!(
        !repo.path.join("new.txt").exists(),
        "untracked file stashed"
    );

    let entries = stash::load(&exec, &repo.path, &cancel).await.expect("list");
    stash::apply(&exec, &repo.path, entries[0].oid, &cancel)
        .await
        .expect("apply");
    assert!(repo.path.join("new.txt").exists());
    assert_eq!(
        stash::load(&exec, &repo.path, &cancel)
            .await
            .expect("list")
            .len(),
        1,
        "apply keeps the entry"
    );

    let placed = stash::place(&exec, &repo.path, entries[0].oid, &cancel)
        .await
        .expect("still listed");
    stash::drop(&exec, &repo.path, &placed, &cancel)
        .await
        .expect("drop");
    assert!(
        stash::load(&exec, &repo.path, &cancel)
            .await
            .expect("list")
            .is_empty()
    );
}

/// The entry [`stash::place`] found is the one a drop takes, whatever was
/// put on or taken off the list after it was found — here one put on top
/// and an older one taken off, which leave its number naming its newer
/// neighbour: git finds it by its reflog time as it removes it. In both
/// ref stores. (`TestRepo` stamps each git run a minute after the last, so
/// every entry has a second of its own.)
#[tokio::test]
async fn a_drop_takes_its_entry_whatever_moved_on_the_list_since() {
    let repos = [Some(TestRepo::init()), TestRepo::init_reftable()];
    for mut repo in repos.into_iter().flatten() {
        repo.commit_file("a.txt", "0\n", "root");
        for n in 1..=4 {
            repo.write_file("a.txt", &format!("{n}\n"));
            repo.git(&["stash", "push", "-m", &format!("s{n}")]);
        }
        let (exec, cancel) = env();
        let s2 = oid(&repo.git(&["rev-parse", "stash@{2}"]));
        let placed = stash::place(&exec, &repo.path, s2, &cancel)
            .await
            .expect("listed");

        // Meanwhile, elsewhere.
        repo.write_file("a.txt", "5\n");
        repo.git(&["stash", "push", "-m", "s5"]);
        repo.git(&["stash", "drop", "stash@{4}"]);
        assert_ne!(
            oid(&repo.git(&["rev-parse", "stash@{2}"])),
            s2,
            "its number names another entry by now"
        );

        stash::drop(&exec, &repo.path, &placed, &cancel)
            .await
            .expect("drop");
        let left: Vec<String> = stash::load(&exec, &repo.path, &cancel)
            .await
            .expect("list")
            .into_iter()
            .map(|entry| entry.message)
            .collect();
        assert_eq!(left, ["On main: s5", "On main: s4", "On main: s3"]);
    }
}

/// A pop takes the entry asked for with another stashed on top of it since
/// — the carried moves' entry, put back after a move another program
/// stashed during (`session::stash_round`).
#[tokio::test]
async fn a_pop_takes_its_entry_under_another_stashed_since() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "0\n", "root");
    repo.write_file("a.txt", "mine\n");
    repo.git(&["stash", "push", "-m", "mine"]);
    let mine = oid(&repo.git(&["rev-parse", "stash@{0}"]));
    repo.write_file("b.txt", "theirs\n");
    repo.git(&["stash", "push", "--include-untracked", "-m", "theirs"]);
    let (exec, cancel) = env();

    stash::pop(&exec, &repo.path, mine, &cancel)
        .await
        .expect("pop");
    assert_eq!(
        std::fs::read_to_string(repo.path.join("a.txt")).unwrap(),
        "mine\n"
    );
    assert!(!repo.path.join("b.txt").exists(), "theirs stays stashed");
    let left: Vec<String> = stash::load(&exec, &repo.path, &cancel)
        .await
        .expect("list")
        .into_iter()
        .map(|entry| entry.message)
        .collect();
    assert_eq!(left, ["On main: theirs"]);
}

#[tokio::test]
async fn stash_limited_to_one_path_leaves_the_rest_behind() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.commit_file("b.txt", "one\n", "second");
    // The file that goes is changed on both sides at once, which the
    // path form handles: unlike `--staged`, it takes the whole path.
    repo.write_file("a.txt", "staged\n");
    repo.git(&["add", "--", "a.txt"]);
    repo.write_file("a.txt", "staged then edited\n");
    repo.write_file("b.txt", "stays\n");
    repo.write_file("new.txt", "untracked, stays\n");
    let (exec, cancel) = env();

    stash::push(
        &exec,
        &repo.path,
        "just a.txt",
        PushOptions {
            include_untracked: true,
            ..Default::default()
        },
        &["a.txt".to_string()],
        &cancel,
    )
    .await
    .expect("stash push -- a.txt");

    assert_eq!(
        std::fs::read_to_string(repo.path.join("a.txt")).unwrap(),
        "one\n",
        "the named path went"
    );
    assert_eq!(
        std::fs::read_to_string(repo.path.join("b.txt")).unwrap(),
        "stays\n",
        "everything else stayed"
    );
    assert!(
        repo.path.join("new.txt").exists(),
        "an untracked file outside the path stays"
    );

    let entry = oid(&repo.git(&["rev-parse", "stash@{0}"]));
    stash::pop_with_index(&exec, &repo.path, entry, &cancel)
        .await
        .expect("pop --index");
    let s = status::load(&exec, &repo.path, &cancel)
        .await
        .expect("status");
    assert_eq!(
        s.partially_staged().count(),
        1,
        "the staged/unstaged split of the stashed path came back"
    );
}

/// Left out of the pre-merge run: git's `--keep-index` and `--staged`, which
/// `PushOptions` can ask for and the application never does. Run by the
/// full gate (`-- --ignored ::periodic::`).
mod periodic {
    use super::*;

    #[tokio::test]
    #[ignore = "git's --keep-index, which nothing here asks for: not worth the pre-merge run"]
    async fn stash_keep_index_leaves_the_staged_part_alone() {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "one\n", "root");
        repo.write_file("a.txt", "staged\n");
        repo.git(&["add", "--", "a.txt"]);
        repo.write_file("b.txt", "unstaged\n");
        repo.git(&["add", "--", "b.txt"]);
        repo.write_file("b.txt", "unstaged edited\n");
        let (exec, cancel) = env();

        stash::push(
            &exec,
            &repo.path,
            "keep index",
            PushOptions {
                keep_index: true,
                ..Default::default()
            },
            &[],
            &cancel,
        )
        .await
        .expect("stash --keep-index");

        let s = status::load(&exec, &repo.path, &cancel)
            .await
            .expect("status");
        assert_eq!(s.staged().count(), 2, "index survives");
        assert_eq!(s.unstaged().count(), 0, "working tree matches the index");
    }

    #[tokio::test]
    #[ignore = "git's --staged, which nothing here asks for: not worth the pre-merge run"]
    async fn staged_only_stash_needs_a_tree_split_git_can_separate() {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "one\n", "root");
        repo.commit_file("b.txt", "one\n", "second");
        repo.write_file("a.txt", "staged\n");
        repo.git(&["add", "--", "a.txt"]);
        repo.write_file("b.txt", "unstaged\n");
        let (exec, cancel) = env();

        let staged_only = PushOptions {
            staged_only: true,
            ..Default::default()
        };
        stash::push(&exec, &repo.path, "index only", staged_only, &[], &cancel)
            .await
            .expect("stash --staged");
        let s = status::load(&exec, &repo.path, &cancel)
            .await
            .expect("status");
        assert_eq!(s.staged().count(), 0, "the index went");
        assert_eq!(s.unstaged().count(), 1, "the rest of the tree stayed");

        // Changed on both sides: git writes the entry, then fails to take
        // the staged half out of the tree and does nothing else.
        repo.git(&["add", "--", "b.txt"]);
        repo.write_file("b.txt", "unstaged again\n");
        let before = stash::load(&exec, &repo.path, &cancel).await.expect("list");
        let err = stash::push(&exec, &repo.path, "doomed", staged_only, &[], &cancel)
            .await
            .expect_err("git cannot separate a file changed on both sides");
        assert!(
            err.to_string().contains("Cannot remove worktree changes"),
            "git's own wording: {err}"
        );
        let after = stash::load(&exec, &repo.path, &cancel).await.expect("list");
        assert_eq!(after.len(), before.len() + 1, "the entry is written anyway");
        let s = status::load(&exec, &repo.path, &cancel)
            .await
            .expect("status");
        assert_eq!(s.partially_staged().count(), 1, "and the tree is untouched");
    }
}
