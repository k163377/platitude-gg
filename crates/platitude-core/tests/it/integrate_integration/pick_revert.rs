//! Cherry-pick and revert, including the ones that land as nothing.

use crate::support::exec::{env, observed_env};
use crate::support::integrate::{conflicting_branches, current_op};
use crate::support::{TestRepo, in_each_store};
use platitude_core::integrate::{self, Continuation, InProgress, Landing};
use platitude_core::opstate;
use platitude_core::process::Kept;

/// Both the badge's marker and the sequence a `--skip` steps are gone. They
/// come apart — an empty revert leaves the sequence without the marker —
/// so `current_op` alone would call a half-walked sequence clean.
async fn nothing_in_progress(repo: &TestRepo) {
    assert_eq!(current_op(repo).await, None, "no operation for a badge");
    let (exec, cancel) = env();
    assert!(
        !opstate::sequence_pending(&exec, &repo.path, &cancel)
            .await
            .expect("sequence state"),
        "no sequence left standing"
    );
}

/// git stops an empty pick with exit 1 and the sequencer state standing —
/// a badge and a panel for something nobody has to act on. The branch must
/// be left as it was, with nothing in progress (デザイン規約 §履歴を合流させる).
#[tokio::test]
async fn a_cherry_pick_the_branch_already_has_leaves_nothing_behind() {
    use crate::support::Ends;
    use platitude_core::process::CommandEnd;
    use std::sync::Arc;

    let picked_already = || {
        let mut repo = TestRepo::init();
        repo.commit_file("f.txt", "base\n", "root");
        repo.git(&["checkout", "-b", "side"]);
        repo.commit_file("f.txt", "base\nsame\n", "the change");
        repo.git(&["checkout", "main"]);
        // The same content under main's own commit: the pick of `side` has
        // nothing to write.
        repo.commit_file("f.txt", "base\nsame\n", "the same change, arrived at here");
        repo
    };
    for (store, mut repo) in in_each_store(picked_already) {
        let picked = repo.git(&["rev-parse", "side"]);
        let before = repo.git(&["rev-parse", "HEAD"]);

        let ends = Arc::new(Ends::default());
        let (exec, cancel) = observed_env(ends.clone(), Kept::Asked);
        integrate::cherry_pick(&exec, &repo.path, &[picked], &cancel)
            .await
            .expect("a pick with nothing in it is not a failure");

        assert_eq!(
            repo.git(&["rev-parse", "HEAD"]),
            before,
            "{store}: no commit written"
        );
        nothing_in_progress(&repo).await;
        assert_eq!(
            repo.git(&["status", "--porcelain"]),
            "",
            "{store}: tree untouched"
        );

        // The stop is an answer, so the log keeps the row without raising
        // itself over it (デザイン規約「終了コードで答える問い合わせは」).
        let recorded = ends.0.lock().unwrap().clone();
        assert!(
            recorded
                .iter()
                .any(|end| matches!(end, CommandEnd::Answered(1))),
            "{store}: the stop was recorded as an answer: {recorded:?}"
        );
        assert!(
            !recorded
                .iter()
                .any(|end| matches!(end, CommandEnd::Exited(code) if *code != 0)),
            "{store}: nothing here failed: {recorded:?}"
        );
    }
}

/// `--allow-empty` lands it: without it git stops here in the same words as
/// an empty pick, though this one was asked for.
#[tokio::test]
async fn a_commit_that_was_always_empty_is_picked_as_it_stands() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.git(&["checkout", "-b", "side"]);
    repo.git(&["commit", "--allow-empty", "-m", "a marker of its own"]);
    let empty = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["checkout", "main"]);
    let (exec, cancel) = env();

    integrate::cherry_pick(&exec, &repo.path, &[empty], &cancel)
        .await
        .expect("cherry-pick");
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s"]),
        "a marker of its own"
    );
    nothing_in_progress(&repo).await;
}

/// `--skip` moves the sequence past the empty one.
#[tokio::test]
async fn the_commits_around_an_empty_pick_still_land() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "base\n", "root");
    repo.git(&["checkout", "-b", "side"]);
    let first = repo.commit_file_id("a.txt", "one\n", "before");
    let empty = repo.commit_file_id("f.txt", "base\nsame\n", "the change");
    let last = repo.commit_file_id("c.txt", "three\n", "after");
    repo.git(&["checkout", "main"]);
    repo.commit_file("f.txt", "base\nsame\n", "the same change, arrived at here");
    let (exec, cancel) = env();

    integrate::cherry_pick(&exec, &repo.path, &[first, empty, last], &cancel)
        .await
        .expect("cherry-pick");
    assert_eq!(
        repo.git(&["log", "-3", "--format=%s"]),
        "after\nbefore\nthe same change, arrived at here"
    );
    nothing_in_progress(&repo).await;
}

/// What else a tree holds as a revert runs, in no commit's way: git's
/// words for the empty commit are another sentence for each.
const IN_NOBODYS_WAY: [(&str, &str); 3] = [
    ("", "a clean tree"),
    ("?? new.txt", "an untracked file"),
    (" M other.txt", "an unstaged change"),
];

/// A commit taken back by hand already, and one after it that still
/// stands: the two ids.
fn taken_back_by_hand(repo: &mut TestRepo) -> [String; 2] {
    repo.commit_file("f.txt", "one\n", "root");
    repo.commit_file("other.txt", "other\n", "a file of its own");
    let added = repo.commit_file_id("f.txt", "one\ntwo\n", "adds the line");
    repo.commit_file("f.txt", "one\n", "takes it back by hand");
    let keeps = repo.commit_file_id("k.txt", "keep\n", "adds k");
    [added, keeps]
}

/// Puts one of [`IN_NOBODYS_WAY`] into the tree.
fn leave_about(repo: &TestRepo, status: &str) {
    if let Some((_, file)) = status.rsplit_once(' ') {
        repo.write_file(file, "being typed\n");
    }
}

/// A single revert with nothing to undo stops before the sequencer: git
/// refuses the commit, in `git commit`'s words on stdout with stderr empty,
/// and nothing is left to skip.
#[tokio::test]
async fn a_revert_with_nothing_left_to_undo_lands_as_nothing() {
    for (status, tree) in IN_NOBODYS_WAY {
        let mut repo = TestRepo::init();
        let [added, _] = taken_back_by_hand(&mut repo);
        leave_about(&repo, status);
        let before = repo.git(&["rev-parse", "HEAD"]);
        let (exec, cancel) = env();

        assert_eq!(
            integrate::revert(&exec, &repo.path, &[added], &cancel)
                .await
                .unwrap_or_else(|err| panic!("no failure over {tree}: {err}")),
            Landing::Done,
            "{tree}"
        );
        assert_eq!(
            repo.git(&["rev-parse", "HEAD"]),
            before,
            "no commit written over {tree}"
        );
        nothing_in_progress(&repo).await;
        assert_eq!(status_of(&mut repo), status, "{tree} is as it was");
    }
}

/// Several reverts go through the sequencer, where an empty one stops it
/// with the state standing — walked past like the pick, from other messages —
/// and what the tree held besides stays.
#[tokio::test]
async fn the_commits_around_an_empty_revert_still_land() {
    for (status, tree) in IN_NOBODYS_WAY {
        let mut repo = TestRepo::init();
        let [added, keeps] = taken_back_by_hand(&mut repo);
        leave_about(&repo, status);
        let (exec, cancel) = env();

        assert_eq!(
            integrate::revert(&exec, &repo.path, &[added, keeps], &cancel)
                .await
                .unwrap_or_else(|err| panic!("no failure over {tree}: {err}")),
            Landing::Done,
            "{tree}"
        );
        assert_eq!(
            repo.git(&["log", "-1", "--format=%s"]),
            r#"Revert "adds k""#,
            "{tree}"
        );
        assert!(!repo.path.join("k.txt").exists(), "{tree}");
        nothing_in_progress(&repo).await;
        assert_eq!(status_of(&mut repo), status, "{tree} is as it was");
    }
}

/// `status --porcelain` with its leading column, which [`TestRepo::git`]
/// trims away.
fn status_of(repo: &mut TestRepo) -> String {
    String::from_utf8_lossy(&repo.git_raw(&["status", "--porcelain"]))
        .trim_end()
        .to_string()
}

/// git prints the subject of the commit it stopped on beside its own words:
/// a conflict over one that holds the empty stop's sentence is a conflict
/// all the same, and nothing is skipped for it.
#[tokio::test]
async fn a_subject_in_gits_words_does_not_skip_a_conflict() {
    let picking = "The previous cherry-pick is now empty, possibly due to conflict resolution.";
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "base\n", "root");
    repo.git(&["checkout", "-b", "side"]);
    let picked = repo.commit_file_id("f.txt", "side\n", picking);
    repo.git(&["checkout", "main"]);
    repo.commit_file("f.txt", "main\n", "main change");
    let (exec, cancel) = env();
    assert_eq!(
        integrate::cherry_pick(&exec, &repo.path, &[picked], &cancel)
            .await
            .expect("a conflict is an answer"),
        Landing::Stopped
    );
    assert_eq!(current_op(&repo).await, Some(InProgress::CherryPick));
    assert_eq!(status_of(&mut repo), "UU f.txt", "the conflict is there");

    for reverting in [
        "nothing to commit, working tree clean",
        "nothing added to commit but untracked files present",
        "no changes added to commit",
    ] {
        let mut repo = TestRepo::init();
        repo.commit_file("f.txt", "one\n", "root");
        let added = repo.commit_file_id("f.txt", "one\ntwo\n", reverting);
        repo.commit_file("f.txt", "one\nrewritten\n", "says it another way");
        assert_eq!(
            integrate::revert(&exec, &repo.path, &[added], &cancel)
                .await
                .expect("a conflict is an answer"),
            Landing::Stopped,
            "{reverting}"
        );
        assert_eq!(current_op(&repo).await, Some(InProgress::Revert));
        assert_eq!(status_of(&mut repo), "UU f.txt", "{reverting}");
    }
}

/// [`conflicting_branches`], and the commit a pick of `side` replays.
fn conflicting_sides() -> (TestRepo, String) {
    let mut repo = conflicting_branches();
    let picked = repo.git(&["rev-parse", "side"]);
    (repo, picked)
}

#[tokio::test]
async fn a_conflicting_cherry_pick_is_routed_to_the_right_command() {
    for (store, mut repo) in in_each_store(conflicting_branches) {
        let picked = repo.git(&["rev-parse", "side"]);
        let (exec, cancel) = env();

        // A stop is a landing, as for a merge (デザイン規約 §進行中の操作から出る).
        assert_eq!(
            integrate::cherry_pick(&exec, &repo.path, &[picked], &cancel)
                .await
                .expect("a conflict is an answer, not a failure"),
            Landing::Stopped,
            "{store}"
        );
        assert_eq!(
            current_op(&repo).await,
            Some(InProgress::CherryPick),
            "{store}"
        );

        integrate::resolve_current(&exec, &repo.path, Continuation::Abort, &cancel)
            .await
            .expect("abort");
        assert_eq!(current_op(&repo).await, None, "{store}");
    }
}

/// The stop is recorded as an answer, so no panel rises over a conflict
/// that has a card (デザイン規約「終了コードで答える問い合わせは」).
#[tokio::test]
async fn a_conflicting_revert_stops_rather_than_failing() {
    use crate::support::Ends;
    use platitude_core::process::CommandEnd;
    use std::sync::Arc;

    let rewritten_line = || {
        let mut repo = TestRepo::init();
        repo.commit_file("f.txt", "one\n", "root");
        repo.commit_file("f.txt", "one\ntwo\n", "adds the line");
        // The line the revert would remove was rewritten, so it collides.
        repo.commit_file("f.txt", "one\nrewritten\n", "says it another way");
        repo
    };
    for (store, mut repo) in in_each_store(rewritten_line) {
        let added = repo.git(&["rev-parse", "HEAD~1"]);

        let ends = Arc::new(Ends::default());
        let (exec, cancel) = observed_env(ends.clone(), Kept::Asked);
        assert_eq!(
            integrate::revert(&exec, &repo.path, &[added], &cancel)
                .await
                .expect("a conflict is an answer, not a failure"),
            Landing::Stopped,
            "{store}"
        );
        assert_eq!(current_op(&repo).await, Some(InProgress::Revert), "{store}");

        let recorded = ends.0.lock().unwrap().clone();
        assert!(
            !recorded
                .iter()
                .any(|end| matches!(end, CommandEnd::Exited(code) if *code != 0)),
            "{store}: nothing here failed: {recorded:?}"
        );

        integrate::resolve_current(&exec, &repo.path, Continuation::Abort, &cancel)
            .await
            .expect("abort");
        assert_eq!(current_op(&repo).await, None, "{store}");
    }
}

/// Only a stop turns into a landing; other failures (exit 128, no marker)
/// stay failures, so the screen gets git's own words.
#[tokio::test]
async fn a_failure_that_left_nothing_standing_is_still_a_failure() {
    let (repo, _) = conflicting_sides();
    let (exec, cancel) = env();

    integrate::cherry_pick(&exec, &repo.path, &["no-such-rev".into()], &cancel)
        .await
        .expect_err("a name git cannot read is a failure");
    nothing_in_progress(&repo).await;

    // A dirty tree is refused before anything replays; nothing stands.
    std::fs::write(repo.path.join("f.txt"), "still being typed\n").expect("dirty the tree");
    integrate::revert(&exec, &repo.path, &["HEAD".into()], &cancel)
        .await
        .expect_err("work in the way is a failure");
    nothing_in_progress(&repo).await;
}

/// git exits 128 here with `CHERRY_PICK_HEAD` still standing, so reading
/// the marker without the code would call it a stop and hide the sentence
/// saying what is in the way.
#[tokio::test]
async fn a_second_pick_over_one_already_standing_is_still_a_failure() {
    let (mut repo, picked) = conflicting_sides();
    let (exec, cancel) = env();

    assert_eq!(
        integrate::cherry_pick(&exec, &repo.path, std::slice::from_ref(&picked), &cancel)
            .await
            .expect("the first one stops"),
        Landing::Stopped
    );
    // Resolved and staged, so only the standing pick refuses the second.
    std::fs::write(repo.path.join("f.txt"), "resolved\n").expect("resolve");
    repo.git(&["add", "--", "f.txt"]);

    integrate::cherry_pick(&exec, &repo.path, &[picked], &cancel)
        .await
        .expect_err("a pick over one already standing is a failure");
    assert_eq!(
        current_op(&repo).await,
        Some(InProgress::CherryPick),
        "and the one that was standing is still standing"
    );
}

#[tokio::test]
async fn resolving_with_nothing_in_progress_is_a_no_op() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    let (exec, cancel) = env();
    assert!(
        !integrate::resolve_current(&exec, &repo.path, Continuation::Abort, &cancel)
            .await
            .expect("no-op"),
        "nothing was in progress"
    );
}
