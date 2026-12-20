//! Local branch operations on real repositories. What git itself does
//! behind a switch and a reset is in [`periodic`].

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use crate::support::TestRepo;
use crate::support::exec::env;
use platitude_core::branch::{self, CheckoutOutcome, CheckoutTarget, OverWork, ResetMode};

#[tokio::test]
async fn a_branch_made_stands_by_until_it_is_switched_to() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    let (exec, cancel) = env();

    branch::create(&exec, &repo.path, "feature", None, false, &cancel)
        .await
        .expect("create");
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");

    let feature = CheckoutTarget::Branch {
        name: "feature".into(),
    };
    branch::checkout(&exec, &repo.path, &feature, OverWork::Refused, &cancel)
        .await
        .expect("switch");
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "feature");
}

#[tokio::test]
async fn renaming_the_branch_head_is_on_takes_head_along() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    let (exec, cancel) = env();

    branch::rename(&exec, &repo.path, "main", "renamed", false, &cancel)
        .await
        .expect("rename");

    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "renamed");
    assert_eq!(
        repo.git(&["branch", "--format=%(refname:short)"]),
        "renamed",
        "the old name is gone"
    );
}

#[tokio::test]
async fn a_merged_branch_is_deleted_without_force() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.git(&["branch", "done"]);
    let (exec, cancel) = env();

    branch::delete(&exec, &repo.path, "done", false, &cancel)
        .await
        .expect("delete merged branch");

    assert!(!repo.git_ok(&["rev-parse", "--verify", "--quiet", "refs/heads/done"]));
}

#[tokio::test]
async fn unmerged_branch_needs_the_forced_delete() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.git(&["checkout", "-b", "wip"]);
    repo.commit_file("b.txt", "two\n", "unmerged work");
    repo.git(&["checkout", "main"]);
    let (exec, cancel) = env();

    assert!(
        !branch::is_merged_into(&exec, &repo.path, "wip", "HEAD", &cancel)
            .await
            .expect("merge check"),
        "wip is not reachable from main"
    );
    let err = branch::delete(&exec, &repo.path, "wip", false, &cancel)
        .await
        .expect_err("plain delete refused");
    assert!(err.to_string().contains("not fully merged"), "{err}");

    branch::delete(&exec, &repo.path, "wip", true, &cancel)
        .await
        .expect("forced delete");
    assert!(!repo.git(&["branch", "--list"]).contains("wip"));
}

/// A remote branch's local one made at the commit its row showed lands
/// whoever owns the reading (`CheckoutTarget::Create`): the tree on that
/// commit, HEAD on the new branch. Only its tracking is the owner's —
/// set where one remote fetches the reading (from a branch, or from a ref
/// that is none: `prs/12`), turned down with nothing written where none
/// does or two do (`branch::Tracking::Refused`).
#[tokio::test]
async fn a_branch_made_at_a_readings_commit_lands_and_tracks_only_where_one_remote_owns_it() {
    let mut far = TestRepo::init();
    far.commit_file("a.txt", "one\n", "root");
    far.commit_file("a.txt", "two\n", "second");
    far.git(&["update-ref", "refs/pull/12/head", "main"]);
    let mut repo = TestRepo::init();
    let url = far.file_url();
    repo.git(&["remote", "add", "origin", &url]);
    repo.git(&[
        "config",
        "--add",
        "remote.origin.fetch",
        "+refs/pull/*/head:refs/remotes/prs/*",
    ]);
    repo.git(&["fetch", "origin"]);
    repo.git(&["switch", "--create", "main", "origin/main"]);
    repo.git(&["update-ref", "refs/remotes/gone/main", "origin/main~1"]);
    repo.git(&["remote", "add", "mirror", &url]);
    repo.git(&[
        "config",
        "--replace-all",
        "remote.mirror.fetch",
        "+refs/heads/*:refs/remotes/shared/*",
    ]);
    repo.git(&[
        "config",
        "--add",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/shared/*",
    ]);
    repo.git(&["fetch", "--all"]);
    let (exec, cancel) = env();

    for (short, local, tracks) in [
        ("gone/main", "from-gone", branch::Tracking::Refused),
        ("shared/main", "from-shared", branch::Tracking::Refused),
        ("prs/12", "from-pull", branch::Tracking::Set),
        ("origin/main", "from-origin", branch::Tracking::Set),
    ] {
        let reading = platitude_core::remote::TrackingRef::listed(short);
        let at = platitude_core::Oid::from_hex_str(&repo.git(&["rev-parse", reading.as_str()]))
            .expect("an object name");
        let made = CheckoutTarget::Create {
            local: local.into(),
            at,
            reading: reading.clone(),
        };
        let moved = branch::checkout(&exec, &repo.path, &made, OverWork::Refused, &cancel)
            .await
            .expect("made at the commit, whoever owns the reading");
        assert!(matches!(moved, CheckoutOutcome::Moved), "{short}");
        assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), local);
        assert_eq!(repo.git(&["rev-parse", "HEAD"]), at.to_hex(), "{short}");
        let tracked = branch::track(&exec, &repo.path, local, &reading, &cancel)
            .await
            .expect("git answers the tracking");
        assert_eq!(tracked, tracks, "{short}");
        assert_eq!(
            repo.git_ok(&["config", &format!("branch.{local}.merge")]),
            tracks == branch::Tracking::Set,
            "{short}: written only where set"
        );
        repo.git(&["switch", "main"]);
    }
}

/// What git does behind the fixed command lines of a switch and a reset,
/// so the full gate runs it (`-- --ignored ::periodic::`), not every
/// change. Our side is pinned elsewhere: the refusals' wording in
/// `branch::tests`, the carry in `session_integration::carry_move`, each
/// mode's command line in
/// `branch::tests::a_reset_names_its_mode_and_the_revision_with_no_path_after`.
mod periodic {
    use super::*;

    /// Why a press makes a remote branch's local one at the commit and sets
    /// it to track after, never with `--track` (`CheckoutTarget::Create`):
    /// asked to track a reading no remote's refspec fetches into, git puts
    /// the working tree and the index on it first and then refuses (`cannot
    /// set up tracking information`), HEAD left where it was.
    #[tokio::test]
    #[ignore = "git's own order behind a refused --track: not worth the pre-merge run"]
    async fn git_moves_the_tree_before_it_refuses_to_track_a_reading_no_remote_owns() {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "one\n", "root");
        repo.commit_file("a.txt", "two\n", "second");
        repo.git(&["update-ref", "refs/remotes/gone/main", "HEAD~1"]);

        let dir = repo.path.clone();
        let refusal = repo.git_attempt(
            &dir,
            &["switch", "--create", "made", "--track", "gone/main"],
        );
        assert!(
            !refusal.status.success(),
            "git sets up tracking for no remote"
        );
        let said = String::from_utf8_lossy(&refusal.stderr);
        assert!(
            said.contains("cannot set up tracking information"),
            "{said}"
        );
        assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
        assert_eq!(
            std::fs::read_to_string(repo.path.join("a.txt")).unwrap(),
            "one\n",
            "the tree stands on the reading all the same"
        );
    }

    /// Nothing here detaches HEAD, but git and the command line do (bisect,
    /// `checkout <tag>`); leaving it is an ordinary switch.
    #[tokio::test]
    #[ignore = "git's switch off a detached HEAD: not worth the pre-merge run"]
    async fn a_detached_head_switches_back_onto_a_branch() {
        let mut repo = TestRepo::init();
        let root = repo.commit_file_id("a.txt", "one\n", "root");
        repo.commit_file("a.txt", "two\n", "second");
        let (exec, cancel) = env();
        repo.git(&["checkout", "--detach", &root]);
        assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "HEAD");

        branch::checkout(
            &exec,
            &repo.path,
            &CheckoutTarget::Branch {
                name: "main".into(),
            },
            OverWork::Refused,
            &cancel,
        )
        .await
        .expect("switch off the detached HEAD");
        assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
    }

    /// Two commits on `main`; returns the first, where each reset goes back to.
    fn one_commit_back() -> (TestRepo, String) {
        let mut repo = TestRepo::init();
        let root = repo.commit_file_id("a.txt", "one\n", "root");
        repo.commit_file("a.txt", "two\n", "second");
        (repo, root)
    }

    #[tokio::test]
    #[ignore = "what git's reset modes do: not worth the pre-merge run"]
    async fn a_soft_reset_moves_the_branch_and_leaves_the_work_staged() {
        let (mut repo, root) = one_commit_back();
        let (exec, cancel) = env();

        branch::reset(&exec, &repo.path, &root, ResetMode::Soft, &cancel)
            .await
            .expect("soft reset");

        assert_eq!(repo.git(&["rev-parse", "HEAD"]), root);
        assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
        assert_eq!(
            std::fs::read_to_string(repo.path.join("a.txt")).unwrap(),
            "two\n",
            "the working tree kept what the commit left behind wrote"
        );
        assert_eq!(
            repo.git(&["diff", "--cached", "--name-only"]),
            "a.txt",
            "and the difference is staged"
        );
    }

    #[tokio::test]
    #[ignore = "what git's reset modes do: not worth the pre-merge run"]
    async fn a_mixed_reset_moves_the_branch_and_unstages_the_work() {
        let (mut repo, root) = one_commit_back();
        let (exec, cancel) = env();

        branch::reset(&exec, &repo.path, &root, ResetMode::Mixed, &cancel)
            .await
            .expect("mixed reset");

        assert_eq!(repo.git(&["rev-parse", "HEAD"]), root);
        assert_eq!(
            std::fs::read_to_string(repo.path.join("a.txt")).unwrap(),
            "two\n"
        );
        assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "");
        assert_eq!(
            repo.git(&["diff", "--name-only"]),
            "a.txt",
            "the difference is there to stage again"
        );
    }

    #[tokio::test]
    #[ignore = "what git's reset modes do: not worth the pre-merge run"]
    async fn a_hard_reset_throws_tracked_work_away_and_leaves_untracked_files() {
        let (mut repo, root) = one_commit_back();
        repo.write_file("a.txt", "uncommitted\n");
        repo.write_file("staged.txt", "also mine\n");
        repo.git(&["add", "--", "staged.txt"]);
        repo.write_file("untracked.txt", "never recorded\n");
        let (exec, cancel) = env();

        branch::reset(&exec, &repo.path, &root, ResetMode::Hard, &cancel)
            .await
            .expect("hard reset");

        assert_eq!(repo.git(&["rev-parse", "HEAD"]), root);
        assert_eq!(
            std::fs::read_to_string(repo.path.join("a.txt")).unwrap(),
            "one\n",
            "back to the content of the commit it landed on"
        );
        assert_eq!(repo.git(&["status", "--porcelain"]), "?? untracked.txt");
        assert!(
            !repo.path.join("staged.txt").exists(),
            "a staged new file is tracked work: it goes with the rest"
        );
        assert!(repo.path.join("untracked.txt").exists());
    }

    /// `main` and `other` differ in `both.txt` and agree on `same.txt`;
    /// `theirs.txt` exists only on `other`. HEAD is left on `main`.
    fn two_branches() -> TestRepo {
        let mut repo = TestRepo::init();
        repo.write_file("both.txt", "base\n");
        repo.write_file("same.txt", "shared\n");
        repo.git(&["add", "--all"]);
        repo.git(&["commit", "-m", "root"]);
        repo.git(&["switch", "-c", "other"]);
        repo.write_file("both.txt", "theirs\n");
        repo.write_file("theirs.txt", "only over there\n");
        repo.git(&["add", "--all"]);
        repo.git(&["commit", "-m", "other"]);
        repo.git(&["switch", "main"]);
        repo
    }

    async fn move_to_other(repo: &TestRepo) -> CheckoutOutcome {
        let (exec, cancel) = env();
        branch::checkout(
            &exec,
            &repo.path,
            &CheckoutTarget::Branch {
                name: "other".into(),
            },
            OverWork::GoesRound,
            &cancel,
        )
        .await
        .expect("switch")
    }

    /// Nothing is asked (デザイン規約 §未コミット変更がある状態での移動).
    #[tokio::test]
    #[ignore = "what git's switch carries: not worth the pre-merge run"]
    async fn a_move_carries_uncommitted_work_along() {
        let mut repo = two_branches();
        repo.write_file("same.txt", "mine\n");

        assert!(matches!(move_to_other(&repo).await, CheckoutOutcome::Moved));
        assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "other");
        assert_eq!(
            std::fs::read_to_string(repo.path.join("same.txt")).unwrap(),
            "mine\n",
            "the change came along"
        );
    }

    /// A refusal changes nothing, which is what makes the carry safe after it.
    #[tokio::test]
    #[ignore = "git's own refusal wording: not worth the pre-merge run"]
    async fn a_move_is_refused_when_the_changes_are_in_the_way() {
        let mut repo = two_branches();
        repo.write_file("both.txt", "mine\n");

        let outcome = move_to_other(&repo).await;
        let CheckoutOutcome::Blocked(refusal) = outcome else {
            panic!("expected a refusal, got {outcome:?}");
        };
        assert!(
            refusal.to_string().contains("would be overwritten"),
            "git's own words came back: {refusal}"
        );
        assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
        assert_eq!(
            std::fs::read_to_string(repo.path.join("both.txt")).unwrap(),
            "mine\n",
            "the refusal left the working tree alone"
        );
    }

    /// Untracked files are refused in words of their own, which the session
    /// must recognise too: a stash carries the tracked changes past them but
    /// leaves the untracked file behind in the entry.
    #[tokio::test]
    #[ignore = "git's own refusal wording: not worth the pre-merge run"]
    async fn untracked_files_in_the_way_are_a_refusal_too() {
        let mut repo = two_branches();
        repo.write_file("theirs.txt", "mine, uncommitted\n");

        let outcome = move_to_other(&repo).await;
        let CheckoutOutcome::Blocked(refusal) = outcome else {
            panic!("expected a refusal, got {outcome:?}");
        };
        assert!(
            refusal.to_string().contains("untracked working tree file"),
            "{refusal}"
        );
        assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "main");
    }
}
