//! Taking another worktree away, against real git: what goes, what
//! git keeps, and the report each refusal is.
//!
//! The half-done removal (a file held open part-way) needs a second
//! process holding the folder; its answer is pinned from a real run in
//! `report`'s unit tests.

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::path::PathBuf;

use crate::support::TestRepo;
use crate::support::exec::env;
use platitude_core::report::ReportKind;
use platitude_core::worktrees;

/// A repository with one commit and a linked worktree of it beside it, on a
/// branch of its own.
fn with_worktree(name: &str) -> (TestRepo, PathBuf) {
    with_worktree_at(name, name)
}

/// [`with_worktree`] in a folder named apart from the branch it has out.
fn with_worktree_at(folder: &str, branch: &str) -> (TestRepo, PathBuf) {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "a\n", "root");
    let worktree = repo.path.with_file_name(folder);
    let there = worktree.to_string_lossy();
    repo.git(&["worktree", "add", "-b", branch, &there]);
    (repo, worktree)
}

fn listed(repo: &mut TestRepo, worktree: &std::path::Path) -> bool {
    let leaf = worktree.file_name().unwrap().to_string_lossy().into_owned();
    repo.git(&["worktree", "list", "--porcelain"])
        .lines()
        .any(|l| l.starts_with("worktree ") && l.ends_with(&leaf))
}

/// The folder and its entry go — ignored files with them — and the
/// branch stays.
#[tokio::test]
async fn a_clean_worktree_goes_with_its_ignored_files_and_leaves_its_branch() {
    let (mut repo, worktree) = with_worktree("clean");
    std::fs::write(worktree.join(".gitignore"), "*.log\n").unwrap();
    repo.git_in(&worktree, &["add", ".gitignore"]);
    repo.git_in(&worktree, &["commit", "-m", "ignore logs"]);
    std::fs::write(worktree.join("build.log"), "noise\n").unwrap();
    let (exec, cancel) = env();

    worktrees::remove(
        &exec,
        &repo.path,
        &worktree.to_string_lossy(),
        "clean",
        &cancel,
    )
    .await
    .expect("git removes a worktree with nothing uncommitted");

    assert!(
        !worktree.exists(),
        "the folder is gone, ignored file and all"
    );
    assert!(
        !listed(&mut repo, &worktree),
        "and so is git's record of it"
    );
    assert!(
        repo.git_ok(&["rev-parse", "--verify", "--quiet", "refs/heads/clean"]),
        "the branch it had out stays"
    );
}

/// Uncommitted work keeps the worktree, and the screen writes the reason:
/// git's own ends in advice to force it, which the screen does not offer.
#[tokio::test]
async fn uncommitted_work_keeps_the_worktree_and_the_reason_is_the_screens() {
    let (mut repo, worktree) = with_worktree("dirty");
    std::fs::write(worktree.join("draft.txt"), "untracked\n").unwrap();
    let (exec, cancel) = env();

    let err = worktrees::remove(
        &exec,
        &repo.path,
        &worktree.to_string_lossy(),
        "dirty",
        &cancel,
    )
    .await
    .expect_err("git keeps a worktree holding work");

    let report = err.report().expect("a refusal is a report");
    assert_eq!(report.kind, ReportKind::WorktreeKept);
    assert_eq!(
        report.name, "dirty",
        "the heading names the worktree as the screen does"
    );
    assert!(
        report.fact.is_empty(),
        "the screen writes the reason: {}",
        report.fact
    );
    assert!(
        err.to_string().contains("modified or untracked"),
        "the log keeps git's words: {err}"
    );
    assert!(worktree.join("draft.txt").exists(), "nothing was deleted");
    assert!(listed(&mut repo, &worktree));
}

/// A lock the menu did not see (taken after it opened) keeps the worktree,
/// with a reason or none; the report carries no fact — the reason is its
/// owner's words, and the screen's line is its own — while the log keeps
/// git's sentence with the reason in it.
#[tokio::test]
async fn a_lock_keeps_the_worktree_and_the_line_is_the_screens() {
    let (mut repo, worktree) = with_worktree("locked");
    repo.git(&[
        "worktree",
        "lock",
        "--reason",
        "held",
        &worktree.to_string_lossy(),
    ]);
    let (exec, cancel) = env();

    let err = worktrees::remove(
        &exec,
        &repo.path,
        &worktree.to_string_lossy(),
        "locked",
        &cancel,
    )
    .await
    .expect_err("git keeps a locked worktree");

    let report = err.report().expect("a refusal is a report");
    assert_eq!(
        (report.kind, report.fact.as_str()),
        (ReportKind::WorktreeLocked, ""),
        "{err}"
    );
    assert!(
        err.to_string().contains("lock reason: held"),
        "the log keeps git's words: {err}"
    );
    assert!(worktree.exists());

    repo.git(&["worktree", "unlock", &worktree.to_string_lossy()]);
    repo.git(&["worktree", "lock", &worktree.to_string_lossy()]);
    let err = worktrees::remove(
        &exec,
        &repo.path,
        &worktree.to_string_lossy(),
        "locked",
        &cancel,
    )
    .await
    .expect_err("git keeps a locked worktree, reason or none");
    let report = err.report().expect("a refusal is a report");
    assert_eq!(
        (report.kind, report.fact.as_str()),
        (ReportKind::WorktreeLocked, "")
    );
}

/// git names the folder and quotes the lock's reason in what it says. One
/// that holds the words for a worktree git does not know — the folder's
/// name, or the whole line in a reason — is no such answer: git kept the
/// worktree, and says why.
#[tokio::test]
async fn a_name_or_a_reason_in_gits_words_is_no_worktree_gone() {
    let (repo, worktree) = with_worktree_at("x' is not a working tree", "odd");
    let there = worktree.to_string_lossy().into_owned();
    std::fs::write(worktree.join("draft.txt"), "untracked\n").unwrap();
    let (exec, cancel) = env();
    let err = worktrees::remove(&exec, &repo.path, &there, "odd", &cancel)
        .await
        .expect_err("git keeps a worktree holding work");
    assert_eq!(
        err.report().expect("a refusal is a report").kind,
        ReportKind::WorktreeKept
    );
    assert!(worktree.join("draft.txt").exists(), "nothing was deleted");

    let (mut repo, worktree) = with_worktree("held");
    let there = worktree.to_string_lossy().into_owned();
    let reason = format!("fatal: '{there}' is not a working tree");
    repo.git(&["worktree", "lock", "--reason", &reason, &there]);
    let err = worktrees::remove(&exec, &repo.path, &there, "held", &cancel)
        .await
        .expect_err("git keeps a locked worktree");
    assert_eq!(
        err.report().expect("a refusal is a report").kind,
        ReportKind::WorktreeLocked
    );
    assert!(worktree.exists(), "nothing was deleted");
}

/// A worktree removed elsewhere since the menu opened is gone as asked:
/// nothing to report.
#[tokio::test]
async fn a_worktree_already_gone_is_removed_as_asked() {
    let (mut repo, worktree) = with_worktree("twice");
    repo.git(&["worktree", "remove", &worktree.to_string_lossy()]);
    let (exec, cancel) = env();

    worktrees::remove(
        &exec,
        &repo.path,
        &worktree.to_string_lossy(),
        "twice",
        &cancel,
    )
    .await
    .expect("nothing left to remove is no refusal");
    assert!(!listed(&mut repo, &worktree));
}

/// The repository's own worktree is never git's to remove.
#[tokio::test]
async fn the_main_worktree_is_refused() {
    let (repo, _worktree) = with_worktree("side");
    let (exec, cancel) = env();

    let err = worktrees::remove(
        &exec,
        &repo.path,
        &repo.path.to_string_lossy(),
        "main",
        &cancel,
    )
    .await
    .expect_err("git refuses the main worktree");

    assert_eq!(
        err.report().expect("a report").kind,
        ReportKind::WorktreeRemoveRefused
    );
    assert!(repo.path.join("a.txt").exists());
}

/// What git itself does behind the fixed command lines the tests above
/// pass — left to the full gate (rules-refs/core.md `periodic`).
mod periodic {
    use super::*;

    /// A worktree whose folder is already gone: git drops the record.
    #[tokio::test]
    #[ignore = "git dropping the record of a listed worktree whose folder is gone: not worth the pre-merge run"]
    async fn a_worktree_whose_folder_is_gone_loses_its_record() {
        let (mut repo, worktree) = with_worktree("gone");
        std::fs::remove_dir_all(&worktree).unwrap();
        let (exec, cancel) = env();

        worktrees::remove(
            &exec,
            &repo.path,
            &worktree.to_string_lossy(),
            "gone",
            &cancel,
        )
        .await
        .expect("a missing folder is no refusal");

        assert!(!listed(&mut repo, &worktree));
    }
}
