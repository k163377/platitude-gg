//! Taking another worktree away, against real git: what goes, what
//! git keeps, the report each refusal is, and the session's own reads of the
//! worktree, which are no part of either.

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use crate::support::TestRepo;
use crate::support::exec::env;
use crate::support::held_worktree::{BesideAHeldWorktree, DIFF, FILES, asks, listed_path};
use crate::support::session::{write_answer, write_settled};
use crate::support::wait::bounded;
use platitude_core::report::ReportKind;
use platitude_core::session::{CarriedOutcome, SessionEvent, TreeWrite};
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

/// The removal of the worktree `held` is beside.
fn removed(held: &BesideAHeldWorktree) -> TreeWrite {
    TreeWrite::RemoveWorktree {
        path: held.at.clone(),
        name: "read".into(),
    }
}

/// The pane's read of the worktree's files is over before git begins: on
/// Windows a git standing in the folder has the removal fail half-way
/// (`periodic::a_git_standing_in_the_folder_has_the_removal_fail_half_way`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_worktree_goes_once_the_panes_list_is_read() {
    let held = BesideAHeldWorktree::open("1\n").await;
    held.lands_behind(
        FILES,
        |session, held| session.read_carried_status(held.at.clone(), "read".into()),
        removed(&held),
    )
    .await;
    assert!(!Path::new(&held.at).exists());
    held.session.close_and_wait().await;
}

/// So is the read its row is made of.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_worktree_goes_once_the_read_of_its_row_is_over() {
    let held = BesideAHeldWorktree::open("1\n").await;
    held.lands_behind(
        FILES,
        |session, _| drop(session.refresh_carried().expect("nothing reads the rows")),
        removed(&held),
    )
    .await;
    assert!(!Path::new(&held.at).exists());
    held.session.close_and_wait().await;
}

/// What the removal's line holds.
const REMOVE: &str = "worktree remove";

/// Deleting the folder takes git as long as it takes: no read asked
/// meanwhile stands in it, and the other worktrees' rows are read all the
/// same.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_read_stands_in_the_folder_while_git_deletes_it() {
    let held = BesideAHeldWorktree::open("1\n").await;
    std::fs::write(&held.release, "").expect("nothing is held in its filter");
    let release = held
        .sink
        .park_once("the removal", |event| asks(event, REMOVE));
    let id = held.submit(removed(&held));
    held.asked_of_git(REMOVE).await;
    held.session
        .read_carried_status(held.at.clone(), "read".into());
    held.session.load_carried_diff(held.at.clone(), held.file());
    let rows = held
        .session
        .refresh_carried()
        .expect("the removal keeps no read of the rows waiting");
    assert!(matches!(
        bounded("the rows read beside the removal", rows.outcome()).await,
        CarriedOutcome::Landed { .. }
    ));
    release.send(()).expect("the removal carries on");

    assert_eq!(write_answer(&held.sink, id).await, None, "git removed it");
    assert!(!Path::new(&held.at).exists());
    held.sink
        .wait_for("the file's read answered", |events| {
            events
                .iter()
                .any(|event| {
                    matches!(
                        event,
                        SessionEvent::DiffLoaded { .. } | SessionEvent::DiffUnread { .. }
                    )
                })
                .then_some(())
        })
        .await;
    write_settled(&held.sink, id).await;
    held.session.close_and_wait().await;
    let beside: Vec<_> = held
        .beside(REMOVE)
        .into_iter()
        .filter(|run| run.holds(FILES) || run.holds(DIFF))
        .collect();
    assert!(
        beside.is_empty(),
        "these began while git deleted the folder: {beside:#?}"
    );
}

/// A worktree git keeps is the pane's to read as before: what was asked
/// while git was at it is answered.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_worktree_git_keeps_answers_the_reads_asked_meanwhile() {
    let mut held = BesideAHeldWorktree::open("2\n").await;
    std::fs::write(&held.release, "").expect("nothing is held in its filter");
    let release = held
        .sink
        .park_once("the removal", |event| asks(event, REMOVE));
    let id = held.submit(removed(&held));
    held.asked_of_git(REMOVE).await;
    held.session
        .read_carried_status(held.at.clone(), "read".into());
    held.session.load_carried_diff(held.at.clone(), held.file());
    release.send(()).expect("the removal carries on");

    assert!(
        write_answer(&held.sink, id).await.is_some(),
        "its file holds a change"
    );
    assert!(listed_path(&mut held.repo, "read").is_some());
    let (files, diff) = held.the_panes_reads().await;
    assert_eq!((files, diff), ((held.at.clone(), true), held.file()));
    write_settled(&held.sink, id).await;
    held.session.close_and_wait().await;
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

    /// Windows deletes no folder a process stands in: git empties it, fails
    /// on it and drops its record all the same.
    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "how git leaves a removal it could not finish: not worth the pre-merge run"]
    async fn a_git_standing_in_the_folder_has_the_removal_fail_half_way() {
        let (mut repo, worktree) = with_worktree("stood-in");
        let mut standing = std::process::Command::new(crate::support::exec::path_git())
            .args(["cat-file", "--batch"])
            .current_dir(&worktree)
            .envs(crate::support::exec::isolated_env())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .expect("a git waiting for its input in the folder");
        let (exec, cancel) = env();

        let answer = worktrees::remove(
            &exec,
            &repo.path,
            &worktree.to_string_lossy(),
            "stood-in",
            &cancel,
        )
        .await;
        drop(standing.stdin.take());
        standing.wait().expect("the git standing there ends");

        let err = answer.expect_err("git says it failed");
        let report = err.report().expect("as a report");
        assert_eq!(report.kind, ReportKind::WorktreeHalfRemoved);
        assert!(worktree.exists(), "the folder is left");
        assert!(!worktree.join("a.txt").exists(), "and emptied");
        assert!(!listed(&mut repo, &worktree), "and no worktree of git's");
    }
}
