//! Making another worktree, against real git: the three things one can
//! stand on, and the report each refusal is.

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::path::{Path, PathBuf};

use crate::support::exec::{env, logged};
use crate::support::held_worktree::listed_path;
use crate::support::remote::origin_and_clone;
use crate::support::{TestRepo, in_each_store};
use platitude_core::report::ReportKind;
use platitude_core::worktrees::{self, WorktreeOn};

/// Two commits on `main`, and `free` — a branch no worktree has out — on the
/// first. Answers the second commit's id.
fn two_commits() -> (TestRepo, String) {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "a\n", "root");
    repo.git(&["branch", "free"]);
    let tip = repo.commit_file_id("b.txt", "b\n", "second");
    (repo, tip)
}

fn beside(repo: &TestRepo, leaf: &str) -> PathBuf {
    repo.path.with_file_name(leaf)
}

async fn add(
    repo: &TestRepo,
    worktree: &Path,
    on: &WorktreeOn,
) -> Result<(), platitude_core::GitError> {
    let (exec, cancel) = env();
    let name = worktree.file_name().unwrap().to_string_lossy().into_owned();
    worktrees::add(
        &exec,
        &repo.path,
        &worktree.to_string_lossy(),
        on,
        &name,
        &cancel,
    )
    .await
}

/// A branch made for the worktree, on the commit asked for — not on HEAD.
#[tokio::test]
async fn a_new_branch_is_made_where_it_was_asked_for() {
    let (mut repo, _tip) = two_commits();
    let root = repo.git(&["rev-parse", "HEAD~1"]);
    let worktree = beside(&repo, "fresh");

    add(
        &repo,
        &worktree,
        &WorktreeOn::NewBranch {
            name: "feature/fresh".to_string(),
            start: root.clone(),
        },
    )
    .await
    .expect("git makes the worktree");

    assert!(listed_path(&mut repo, "fresh").is_some());
    assert_eq!(repo.git(&["rev-parse", "feature/fresh"]), root);
    assert_eq!(
        repo.git_in(&worktree, &["symbolic-ref", "--short", "HEAD"]),
        "feature/fresh",
        "the worktree has the new branch out"
    );
}

/// An existing branch is checked out as it is: no branch is made.
#[tokio::test]
async fn an_existing_branch_is_checked_out_in_the_new_worktree() {
    let (mut repo, _tip) = two_commits();
    let worktree = beside(&repo, "freeworktree");
    let before = repo.git(&["for-each-ref", "--format=%(refname)", "refs/heads"]);

    add(&repo, &worktree, &WorktreeOn::Branch("free".to_string()))
        .await
        .expect("git makes the worktree");

    assert_eq!(
        repo.git_in(&worktree, &["symbolic-ref", "--short", "HEAD"]),
        "free"
    );
    assert_eq!(
        repo.git(&["for-each-ref", "--format=%(refname)", "refs/heads"]),
        before,
        "no branch was made"
    );
}

/// A remote branch with no local one: a local one is made at the commit
/// its row showed, with no upstream until the write sets it
/// (`branch::track`, right after) — as `switch` makes one.
#[tokio::test]
async fn a_remote_branch_gets_a_local_one_at_its_commit() {
    let (_origin, mut clone) = origin_and_clone();
    clone.git(&["push", "origin", "main:topic"]);
    clone.git(&["fetch", "origin"]);
    // A local branch spelled like the remote one makes `origin/topic`
    // ambiguous to git; the full name is not.
    clone.git(&["branch", "origin/topic"]);
    let worktree = beside(&clone, "topic");
    let reading = platitude_core::remote::TrackingRef::listed("origin/topic");
    let at = platitude_core::Oid::from_hex_str(&clone.git(&["rev-parse", reading.as_str()]))
        .expect("an object name");

    add(
        &clone,
        &worktree,
        &WorktreeOn::Tracking {
            local: "topic".to_string(),
            at,
            reading: reading.clone(),
        },
    )
    .await
    .expect("git makes the worktree");

    assert_eq!(
        clone.git_in(&worktree, &["symbolic-ref", "--short", "HEAD"]),
        "topic"
    );
    assert_eq!(clone.git_in(&worktree, &["rev-parse", "HEAD"]), at.to_hex());
    assert!(
        !clone.git_ok(&["config", "branch.topic.merge"]),
        "no upstream yet"
    );
    let (exec, cancel) = env();
    platitude_core::branch::track(&exec, &clone.path, "topic", &reading, &cancel)
        .await
        .expect("track");
    assert_eq!(
        clone.git(&["rev-parse", "--symbolic-full-name", "topic@{upstream}"]),
        "refs/remotes/origin/topic"
    );
}

/// The one the menus cannot see coming — another worktree took the branch
/// after they opened: a report under the folder's name, git's words the
/// log's, and nothing of git's ahead of them (`--quiet`).
#[tokio::test]
async fn a_branch_out_in_another_worktree_is_a_report() {
    let (mut repo, _tip) = two_commits();
    let holder = beside(&repo, "holder");
    repo.git(&["worktree", "add", &holder.to_string_lossy(), "free"]);
    let worktree = beside(&repo, "again");

    let err = add(&repo, &worktree, &WorktreeOn::Branch("free".to_string()))
        .await
        .expect_err("git keeps a branch to one worktree");

    let report = err.report().expect("a refusal is a report");
    assert_eq!(report.kind, ReportKind::WorktreeNotAdded);
    assert_eq!(report.name, "again", "the heading names the folder");
    assert!(report.fact.is_empty(), "the screen says it: {report:?}");
    assert!(
        err.to_string()
            .contains("fatal: 'free' is already used by worktree at"),
        "git's own sentence is the log's: {err}"
    );
    assert!(
        !err.to_string().contains("Preparing worktree"),
        "no progress line in what the log keeps: {err}"
    );
    assert!(!worktree.exists(), "nothing was made");
}

/// A place git still lists for a worktree whose folder went: git makes the
/// `-b` branch first and turns the place down after — the report says the
/// place, or the branch it left where it made one.
#[tokio::test]
async fn a_place_still_listed_is_a_report_and_says_what_it_left() {
    let (mut repo, tip) = two_commits();
    let worktree = beside(&repo, "gone");
    repo.git(&[
        "worktree",
        "add",
        "-b",
        "elsewhere",
        &worktree.to_string_lossy(),
    ]);
    std::fs::remove_dir_all(&worktree).expect("the folder goes, the record stays");

    let err = add(&repo, &worktree, &WorktreeOn::Branch("free".to_string()))
        .await
        .expect_err("git keeps the place for the listed one");
    let report = err.report().expect("a refusal is a report");
    assert_eq!(report.kind, ReportKind::WorktreePlaceTaken, "{err}");

    let err = add(
        &repo,
        &worktree,
        &WorktreeOn::NewBranch {
            name: "topic".to_string(),
            start: tip,
        },
    )
    .await
    .expect_err("the same place, with a branch made for it");
    let report = err.report().expect("a refusal is a report");
    assert_eq!(report.kind, ReportKind::WorktreeBranchLeft, "{err}");
    assert_eq!(report.fact, "topic", "the branch git made before saying no");
    assert!(repo.git_ok(&["rev-parse", "--verify", "--quiet", "refs/heads/topic"]));
}

/// A `post-checkout` hook that fails leaves the worktree made — git keeps
/// it — so the report says that, not that nothing was made.
#[tokio::test]
async fn a_post_checkout_hook_that_fails_leaves_the_worktree_made() {
    let (mut repo, _tip) = two_commits();
    repo.write_hook(
        "post-checkout",
        "echo \"git-lfs was not found\" >&2\nexit 2\n",
    );
    let worktree = beside(&repo, "hooked");

    let err = add(&repo, &worktree, &WorktreeOn::Branch("free".to_string()))
        .await
        .expect_err("the hook's failure is git's answer");
    let report = err.report().expect("a report");
    assert_eq!(report.kind, ReportKind::WorktreeHookFailed, "{err}");
    assert_eq!(report.name, "hooked");
    assert!(
        listed_path(&mut repo, "hooked").is_some(),
        "git kept the worktree"
    );
    assert!(
        err.to_string().contains("git-lfs was not found"),
        "the hook's words are the log's: {err}"
    );
}

/// A checkout past two seconds has git's child `reset` write its progress
/// to the pipe as well, ahead of whatever fails after it; `--quiet` reaches
/// that `reset`. The delay is taken to zero, and a failing `post-checkout`
/// hook is the failure after the checkout.
#[tokio::test]
async fn a_slow_checkout_says_nothing_before_a_refusal() {
    let (repo, _tip) = two_commits();
    repo.write_hook("post-checkout", "echo \"the hook says no\" >&2\nexit 1\n");
    let worktree = beside(&repo, "slow");
    let exec = crate::support::exec::progress_at_once();
    let cancel = tokio_util::sync::CancellationToken::new();

    let err = worktrees::add(
        &exec,
        &repo.path,
        &worktree.to_string_lossy(),
        &WorktreeOn::Branch("free".to_string()),
        "slow",
        &cancel,
    )
    .await
    .expect_err("the hook fails the add");

    let said = err.to_string();
    assert!(said.contains("the hook says no"), "{said}");
    assert!(
        !said.contains("Updating files"),
        "the checkout's progress stays out of it: {said}"
    );
}

/// git lists a worktree whose folder holds another repository by now as it did
/// before. What is stopped over there keeps no branch of this repository.
#[tokio::test]
async fn an_operation_of_another_repository_in_a_worktrees_folder_is_not_listed() {
    let (mut repo, _tip) = two_commits();
    let turned = beside(&repo, "turned");
    let at = turned.to_string_lossy();
    repo.git(&["worktree", "add", "--detach", &at]);
    std::fs::remove_dir_all(&turned).expect("the worktree's folder is cleared");
    repo.git(&["init", "-q", &at]);
    std::fs::write(turned.join(".git/BISECT_LOG"), "").expect("a bisect stands there");
    std::fs::write(turned.join(".git/BISECT_START"), "main\n").expect("begun on main");
    let (exec, cancel) = env();

    let listed = worktrees::load(&exec, &repo.path, &cancel)
        .await
        .expect("a listing");
    let turned = listed.iter().find(|entry| !entry.main).expect("listed");
    assert!(turned.detached && !turned.prunable, "{turned:?}");
    assert_eq!((turned.kept.as_ref(), turned.stopped), (None, false));
}

/// A worktree stopped part-way through a rebase, or in a bisect, is
/// listed `detached`, yet git refuses its branch to any other worktree.
/// The listing names the branch it holds, so the menus can say so first.
#[tokio::test]
async fn a_branch_a_stopped_rebase_or_bisect_holds_is_named_by_the_listing() {
    let (mut repo, _tip) = two_commits();
    repo.git(&["branch", "rebasing"]);
    repo.git(&["branch", "bisecting"]);
    let rebasing = beside(&repo, "rebasing");
    let bisecting = beside(&repo, "bisecting");
    repo.git(&["worktree", "add", &rebasing.to_string_lossy(), "rebasing"]);
    repo.git(&["worktree", "add", &bisecting.to_string_lossy(), "bisecting"]);
    let rebased = repo.git_ok(&[
        "-C",
        &rebasing.to_string_lossy(),
        "rebase",
        "--exec",
        "exit 1",
        "HEAD~1",
    ]);
    assert!(!rebased, "the exec stops the rebase");
    // Two more commits, so the bisect has a middle to check out: one with
    // nothing between good and bad leaves the branch out as it was.
    repo.git_in(&bisecting, &["commit", "--allow-empty", "-m", "third"]);
    repo.git_in(&bisecting, &["commit", "--allow-empty", "-m", "fourth"]);
    repo.git_in(&bisecting, &["bisect", "start", "HEAD", "HEAD~3"]);
    let (exec, cancel) = env();

    let listed = worktrees::load(&exec, &repo.path, &cancel)
        .await
        .expect("a listing");
    let held = |leaf: &str| {
        listed
            .iter()
            .find(|entry| entry.path.ends_with(leaf))
            .map(|entry| (entry.detached, entry.kept.clone()))
    };
    let by = |branch: &str, by| worktrees::KeptBranch {
        branch: branch.to_string(),
        by,
    };
    assert_eq!(
        held("rebasing"),
        Some((true, Some(by("rebasing", worktrees::Keeper::Rebase))))
    );
    assert_eq!(
        held("bisecting"),
        Some((true, Some(by("bisecting", worktrees::Keeper::Bisect))))
    );
    assert_eq!(
        listed
            .iter()
            .find(|entry| entry.main)
            .map(|entry| entry.kept.clone()),
        Some(None),
        "a worktree on its branch holds nothing more"
    );
    for branch in ["rebasing", "bisecting"] {
        assert!(
            !repo.git_ok(&["switch", branch]),
            "git keeps {branch} to the worktree it stopped in"
        );
        // A rename of it is turned down from any worktree, the one it stopped
        // in too — the name box asks first (`NavSectionModel.heldByOperation`).
        assert!(
            !repo.git_ok(&["branch", "-m", branch, "renamed"]),
            "git renames no {branch} here"
        );
    }
    assert!(
        !repo.git_ok(&[
            "-C",
            &rebasing.to_string_lossy(),
            "branch",
            "-m",
            "rebasing",
            "renamed"
        ]),
        "nor in the worktree it stopped in"
    );
    // A branch checked out elsewhere, nothing standing, is renamed: git moves
    // that worktree's HEAD with it.
    let plain = beside(&repo, "plain");
    repo.git(&["worktree", "add", "-b", "plain", &plain.to_string_lossy()]);
    assert!(repo.git_ok(&["branch", "-m", "plain", "plain-renamed"]));
}

/// Stands `worktree` on no branch with `op` of `commit` stopped in it, over
/// a commit of its own on `base` that writes the same `b.txt`.
fn stop_on_no_branch(repo: &mut TestRepo, worktree: &Path, base: &str, op: &str, commit: &str) {
    repo.git_in(worktree, &["checkout", "-q", "--detach", base]);
    std::fs::write(worktree.join("b.txt"), "here\n").expect("writing b.txt");
    repo.git_in(worktree, &["add", "b.txt"]);
    repo.git_in(worktree, &["commit", "-m", "b here"]);
    let ran = repo.git_attempt(worktree, &[op, commit]);
    assert!(!ran.status.success(), "{op}: both sides write b.txt");
}

/// A worktree with a cherry-pick or a revert stopped in it on no branch: no
/// branch is kept to it, yet something stands there, and git takes no
/// `switch` until it is through — what keeps a road in from making a branch
/// there (`WorktreeBranchFlow`). A detached one with nothing standing is not.
/// Told alike with the refs in files and in a reftable, which shows the two in
/// no file and is asked by one git more for them all, and of the main worktree
/// as of a linked one.
#[tokio::test]
async fn a_worktree_an_operation_stopped_in_on_no_branch_is_listed_stopped() {
    for (store, mut repo) in in_each_store(|| two_commits().0) {
        let tip = repo.git(&["rev-parse", "HEAD"]);
        let root = repo.git(&["rev-parse", "HEAD~1"]);
        let [picking, reverting, loose] =
            ["picking", "reverting", "loose"].map(|leaf| beside(&repo, leaf));
        for worktree in [&picking, &reverting, &loose] {
            let path = worktree.to_string_lossy();
            repo.git(&["worktree", "add", "--detach", &path, &root]);
        }
        stop_on_no_branch(&mut repo, &picking, &root, "cherry-pick", &tip);
        stop_on_no_branch(&mut repo, &reverting, &tip, "revert", &tip);
        let main = repo.path.clone();
        stop_on_no_branch(&mut repo, &main, &root, "cherry-pick", &tip);

        for from in [&main, &loose, &picking] {
            let (exec, log, cancel) = logged();
            let opened = platitude_core::repo::open(&exec, from, &cancel)
                .await
                .expect("open repo");
            let before = log.displays().len();
            let listed = worktrees::load_in(&exec, &opened, &cancel)
                .await
                .expect("a listing");
            assert_eq!(
                log.displays().len() - before,
                1 + usize::from(store == "reftable"),
                "{store}: {:?}",
                log.displays()
            );
            let stands: Vec<(&str, bool, bool)> = listed
                .iter()
                .map(|entry| {
                    let leaf = entry.path.rsplit(['/', '\\']).next().unwrap_or_default();
                    assert_eq!(entry.kept, None, "{store}: {leaf}");
                    (leaf, entry.detached, entry.stopped)
                })
                .collect();
            assert_eq!(
                stands,
                [
                    ("repo", true, true),
                    ("loose", true, false),
                    ("picking", true, true),
                    ("reverting", true, true),
                ],
                "{store}, from {}",
                from.display()
            );
        }
        for worktree in [&picking, &reverting] {
            let moved = repo.git_attempt(worktree, &["switch", "--create", "made"]);
            assert!(
                !moved.status.success(),
                "{store}: git takes no switch while either stands"
            );
        }
    }
}

/// A worktree on a branch with no commits yet: git lists it on that branch
/// with an all-zero `HEAD`, which names no object, so the listing gives it no
/// commit — as it gives a bare entry none — and nothing downstream reads the
/// zeros as one (a WORKTREES row's click, a worktree's row in the graph).
#[tokio::test]
async fn a_worktree_with_no_commits_yet_stands_on_no_commit() {
    let (mut repo, _) = two_commits();
    let lonely = beside(&repo, "lonely");
    repo.git(&["worktree", "add", "-b", "lonely", &lonely.to_string_lossy()]);
    repo.git_in(&lonely, &["switch", "--orphan", "empty"]);
    let raw = repo.git(&["worktree", "list", "--porcelain"]);
    let entry = raw
        .split("\n\n")
        .find(|entry| {
            entry
                .lines()
                .any(|l| l.ends_with("lonely") && l.starts_with("worktree "))
        })
        .expect("git lists the worktree");
    let head = entry
        .lines()
        .find_map(|l| l.strip_prefix("HEAD "))
        .expect("git prints a HEAD line for it");
    assert!(
        !head.is_empty() && head.bytes().all(|b| b == b'0'),
        "git's HEAD for it is all zeros: {entry}"
    );
    assert!(
        entry.lines().any(|l| l == "branch refs/heads/empty"),
        "and names the branch: {entry}"
    );
    // The branch has no ref yet — nothing to merge, rebase or start on —,
    // and its delete is refused as the worktree's, as one with commits is
    // (git's words for that moved between versions).
    assert!(!repo.git_ok(&["rev-parse", "--verify", "-q", "refs/heads/empty"]));
    let path = repo.path.clone();
    let refused = repo.git_attempt(&path, &["branch", "--delete", "empty"]);
    let said = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success()
            && (said.contains("used by worktree") || said.contains("checked out at")),
        "git refuses it as held: {said}"
    );
    let (exec, cancel) = env();

    let listed = worktrees::load(&exec, &repo.path, &cancel)
        .await
        .expect("a listing");
    let entry = listed
        .iter()
        .find(|entry| entry.path.ends_with("lonely"))
        .expect("the listing has it");

    assert_eq!(entry.head_hex, None, "the zeros name no commit");
    assert_eq!(entry.branch.as_deref(), Some("empty"));
    assert!(!entry.detached && !entry.bare);
}

/// The branch name rules are git's own for a branch: a tag's, less a name
/// opening with `-` or one that is `HEAD`.
#[test]
fn the_branch_name_rules_are_the_ones_git_applies() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "a\n", "root");
    for name in [
        "feature/login",
        "a-b",
        "feature/-inner",
        "-dash",
        "-m",
        "HEAD",
        "a..b",
        "with space",
    ] {
        let git_says = repo.git_ok(&["check-ref-format", "--branch", name]);
        assert_eq!(
            platitude_core::ref_name::refusal(
                platitude_core::ref_name::RefKind::Branch,
                name,
                platitude_core::repo::RefStore::Reftable,
                None,
            )
            .is_none(),
            git_says,
            "disagreed about {name:?} (git says {git_says})"
        );
    }
}

/// An empty folder is git's to fill, as it would be from a terminal.
#[tokio::test]
async fn an_empty_folder_is_filled() {
    let (mut repo, tip) = two_commits();
    let worktree = beside(&repo, "empty");
    std::fs::create_dir_all(&worktree).unwrap();

    add(
        &repo,
        &worktree,
        &WorktreeOn::NewBranch {
            name: "emp".to_string(),
            start: tip,
        },
    )
    .await
    .expect("git takes an empty folder");

    assert!(listed_path(&mut repo, "empty").is_some());
}

/// A `-b` name git's own `git branch` turns down ends the add with 255
/// before anything is made: no branch left to speak of.
#[tokio::test]
async fn a_branch_git_would_not_make_leaves_nothing_behind() {
    let (mut repo, tip) = two_commits();
    let worktree = beside(&repo, "bad");

    let err = add(
        &repo,
        &worktree,
        &WorktreeOn::NewBranch {
            name: "a..b".to_string(),
            start: tip,
        },
    )
    .await
    .expect_err("git will not take the name");

    let report = err.report().expect("a refusal is a report");
    assert_eq!(report.kind, ReportKind::WorktreeNotAdded, "{err}");
    assert!(report.fact.is_empty());
    assert!(listed_path(&mut repo, "bad").is_none());
}

/// A `-b` name taken since the menu opened: git's `git branch` turns it
/// down (255), and the branch there is somebody else's, not one git left
/// behind — the one case where the branch exists after the refusal.
#[tokio::test]
async fn a_name_taken_since_is_not_a_branch_left_behind() {
    let (mut repo, tip) = two_commits();
    let worktree = beside(&repo, "taken");

    let err = add(
        &repo,
        &worktree,
        &WorktreeOn::NewBranch {
            name: "free".to_string(),
            start: tip,
        },
    )
    .await
    .expect_err("the name is taken");

    let report = err.report().expect("a refusal is a report");
    assert_eq!(report.kind, ReportKind::WorktreeNotAdded, "{err}");
    assert!(
        report.fact.is_empty(),
        "nothing of git's own was left: {report:?}"
    );
    assert!(listed_path(&mut repo, "taken").is_none());
}

/// What git itself does behind the fixed command lines the tests above
/// pass — left to the full gate (rules-refs/core.md `periodic`).
mod periodic {
    use super::*;

    /// What git does with a folder that holds something: it makes the `-b`
    /// branch and only then looks — the reason `worktrees::add` asks first.
    #[test]
    #[ignore = "git making the -b branch before it looks at the folder: not worth the pre-merge run"]
    fn git_makes_the_branch_before_it_turns_the_folder_down() {
        let (mut repo, _tip) = two_commits();
        let worktree = beside(&repo, "occupied");
        std::fs::create_dir_all(&worktree).unwrap();
        std::fs::write(worktree.join("mine.txt"), "mine\n").unwrap();

        repo.git_expect_failure(&[
            "worktree",
            "add",
            "-b",
            "occ",
            "--",
            &worktree.to_string_lossy(),
        ]);

        assert!(repo.git_ok(&["rev-parse", "--verify", "--quiet", "refs/heads/occ"]));
    }

    /// The same for a place git still lists, its folder taken away by hand:
    /// the branch is made, then the place turned down. The menus say this one
    /// before the press (`NavSectionModel.newWorktreeFor`'s `listed`).
    #[test]
    #[ignore = "git making the -b branch before it turns a listed place down: not worth the pre-merge run"]
    fn git_makes_the_branch_before_it_turns_a_listed_place_down() {
        let (mut repo, _tip) = two_commits();
        let worktree = beside(&repo, "gone");
        repo.git(&[
            "worktree",
            "add",
            "--detach",
            "--",
            &worktree.to_string_lossy(),
        ]);
        std::fs::remove_dir_all(&worktree).unwrap();

        repo.git_expect_failure(&[
            "worktree",
            "add",
            "-b",
            "lst",
            "--",
            &worktree.to_string_lossy(),
        ]);

        assert!(repo.git_ok(&["rev-parse", "--verify", "--quiet", "refs/heads/lst"]));
    }

    /// The same for a folder Windows keeps for itself, whose branch's name a
    /// reftable store takes (one that keeps refs as files turns it down
    /// first). The branch there, its worktree is turned down again.
    #[cfg(windows)]
    #[test]
    #[ignore = "git making the -b branch before Windows turns the folder down: not worth the pre-merge run"]
    fn git_makes_the_branch_before_windows_turns_the_folder_down() {
        let Some(mut repo) = TestRepo::init_reftable() else {
            return;
        };
        repo.commit_file("a.txt", "a\n", "root");
        for name in ["con", "a|b"] {
            let worktree = beside(&repo, name);

            repo.git_expect_failure(&[
                "worktree",
                "add",
                "-b",
                name,
                "--",
                &worktree.to_string_lossy(),
            ]);

            assert!(
                repo.git_ok(&[
                    "show-ref",
                    "--verify",
                    "--quiet",
                    &format!("refs/heads/{name}")
                ]),
                "{name}"
            );
            repo.git_expect_failure(&["worktree", "add", "--", &worktree.to_string_lossy(), name]);
            assert!(listed_path(&mut repo, name).is_none(), "{name}");
        }
    }

    /// What git does with a `-b` name opening with `-`: its own `git branch`
    /// gets the name with nothing to end the options before it, so the name
    /// runs as one — `-m` renames the branch out here to the start commit.
    #[test]
    #[ignore = "git's own branch taking a dash-led -b name as an option: not worth the pre-merge run"]
    fn git_hands_a_dash_led_name_to_its_branch_as_an_option() {
        let (mut repo, _tip) = two_commits();
        let root = repo.git(&["rev-parse", "HEAD~1"]);
        let worktree = beside(&repo, "dashed");

        repo.git_expect_failure(&[
            "worktree",
            "add",
            "-b",
            "-m",
            "--",
            &worktree.to_string_lossy(),
            &root,
        ]);

        assert!(!repo.git_ok(&["rev-parse", "--verify", "--quiet", "refs/heads/main"]));
        assert!(repo.git_ok(&[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{root}")
        ]));
    }
}
