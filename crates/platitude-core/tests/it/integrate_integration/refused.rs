//! A rewrite something here turned down after git started it. Before
//! anything moved: the `pre-rebase` hook, and another git's lock or
//! untracked files at the first checkout. Over a commit the replay remade:
//! one that could not be signed, that a hook said no to, or that another
//! git's lock stopped — put back where it began, or, where a commit landed
//! on the branch meanwhile, ended with the branch where it is. Each is a
//! report, and the rebase's row in the log is a failure with git's words
//! under it, where the report sends the reader.

use std::sync::Arc;

use crate::support::exec::{isolated_global, observed_env};
use crate::support::integrate::{EVERY_REFUSAL, current_op, helper};
use crate::support::{Said, TestRepo, info, oid};
use platitude_core::GitError;
use platitude_core::ReportKind;
use platitude_core::integrate::{self, InProgress, RebaseOptions, RebaseOutcome};
use platitude_core::process::{CommandEnd, Kept};
use platitude_core::sequencer;

/// The failed `rebase` row's words, whichever code it ended with — 1 at
/// 2.55, 128 for the `pre-rebase` refusal at the minimum.
fn failed_row(said: &Said) -> String {
    said.0
        .lock()
        .unwrap()
        .iter()
        .find(|(end, _)| matches!(end, CommandEnd::Exited(code) if *code != 0))
        .map(|(_, words)| words.clone())
        .expect("a failed row")
}

fn kind_of(err: &GitError) -> Option<ReportKind> {
    err.report().map(|report| report.kind)
}

/// Three commits on `main`; answers the middle one.
fn three_commits() -> (TestRepo, String) {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    let middle = repo.commit_file_id("b.txt", "two\n", "middle");
    repo.commit_file("c.txt", "three\n", "last");
    (repo, middle)
}

/// Runs the plan for `edit` on `target`, watched, which something here
/// turns down.
async fn run_plan(
    repo: &TestRepo,
    target: &str,
    edit: sequencer::Edit,
    said: &Arc<Said>,
) -> GitError {
    outcome_of_plan(repo, target, edit, said)
        .await
        .expect_err("something here says no")
}

/// Runs the plan for `edit` on `target`, watched.
async fn outcome_of_plan(
    repo: &TestRepo,
    target: &str,
    edit: sequencer::Edit,
    said: &Arc<Said>,
) -> Result<RebaseOutcome, GitError> {
    let (exec, cancel) = observed_env(said.clone(), Kept::Asked);
    let plan = sequencer::plan_edit(&exec, &repo.path, oid(target), edit, &cancel)
        .await
        .expect("plan");
    sequencer::rebase_interactive(
        &exec,
        &info(repo).await,
        &plan.upstream,
        &plan.steps,
        &plan.options(),
        &helper(),
        &cancel,
    )
    .await
}

/// The plan stopped and was left where it stopped, for the band to carry,
/// and its row in the log is an answer.
async fn left_on_the_band(repo: &TestRepo, outcome: Result<RebaseOutcome, GitError>, said: &Said) {
    assert!(
        matches!(outcome, Ok(RebaseOutcome::Stopped)),
        "a stop is an answer: {outcome:?}"
    );
    assert_eq!(
        current_op(repo).await,
        Some(InProgress::Rebase),
        "nobody put it back"
    );
    assert!(
        said.message_of(CommandEnd::Answered(1)).is_some(),
        "the stop is an answer in the log: {:?}",
        said.0.lock().unwrap()
    );
}

/// A conflict over a commit whose subject holds every refusal's words is
/// the reader's to settle: git prints the subject beside its own words, and
/// a plan is put back for a refusal alone.
#[tokio::test]
async fn a_subject_in_gits_words_does_not_put_a_conflicting_plan_back() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "one\n", "root");
    let middle = repo.commit_file_id("f.txt", "two\n", "middle");
    repo.commit_file("f.txt", "three\n", EVERY_REFUSAL);

    let said = Arc::new(Said::default());
    let outcome = outcome_of_plan(&repo, &middle, sequencer::Edit::Drop, &said).await;
    left_on_the_band(&repo, outcome, &said).await;
    assert_eq!(
        repo.git(&["diff", "--name-only", "--diff-filter=U"]),
        "f.txt",
        "the conflict is there"
    );
}

/// A commit hook that writes over a file and says yes leaves the tree dirty
/// under the reword's `exec`, where git stops in the words of the check a
/// rebase starts with. The rebase stands: no stash gets past it.
#[tokio::test]
async fn a_reword_whose_hook_leaves_changes_is_a_stop() {
    let (mut repo, middle) = three_commits();
    repo.write_hook("pre-commit", "echo formatted >> b.txt\n");

    let said = Arc::new(Said::default());
    let edit = sequencer::Edit::Reword("a better subject\n".into());
    let outcome = outcome_of_plan(&repo, &middle, edit, &said).await;
    left_on_the_band(&repo, outcome, &said).await;
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s"]),
        "a better subject",
        "the reword itself landed"
    );
    assert_eq!(
        repo.git(&["diff", "--name-only"]),
        "b.txt",
        "what the hook wrote is there"
    );
}

#[tokio::test]
async fn a_pre_rebase_hook_that_says_no_is_a_report() {
    let (mut repo, middle) = three_commits();
    // Somewhere to go that is not already under main: a rebase with
    // nothing to do ends before the hook runs.
    repo.git(&["switch", "-c", "base", "HEAD~2"]);
    repo.commit_file("x.txt", "elsewhere\n", "base moves on");
    repo.git(&["switch", "main"]);
    // No newline after its words: git's own follow them on the same line.
    repo.write_hook("pre-rebase", "printf 'no rebases on main' >&2\nexit 1\n");
    let before = repo.git(&["rev-parse", "HEAD"]);

    let said = Arc::new(Said::default());
    let (exec, cancel) = observed_env(said.clone(), Kept::Asked);
    let err = integrate::rebase(
        &exec,
        &repo.path,
        "base",
        &RebaseOptions::default(),
        &cancel,
    )
    .await
    .expect_err("the hook says no");
    assert_eq!(kind_of(&err), Some(ReportKind::RewritePreRebase), "{err}");
    assert!(
        failed_row(&said).contains("no rebases on main"),
        "the hook's words are under the failed row"
    );

    let said = Arc::new(Said::default());
    let err = run_plan(&repo, &middle, sequencer::Edit::Drop, &said).await;
    assert_eq!(kind_of(&err), Some(ReportKind::RewritePreRebase), "{err}");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), before, "nothing moved");
    assert_eq!(current_op(&repo).await, None);
}

/// Dropping the middle commit remakes the last, which cannot be signed
/// with a key that is not there: the replay is put back.
#[tokio::test]
async fn a_replay_with_no_signing_key_named_is_put_back_and_reported() {
    let (mut repo, middle) = three_commits();
    repo.git(&["config", "commit.gpgsign", "true"]);
    repo.git(&["config", "gpg.format", "ssh"]);
    let before = repo.git(&["rev-parse", "HEAD"]);

    // git dies (128) inside the rebase's own process, the replay left
    // standing — not the exit 1 a stop answers with.
    let said = Arc::new(Said::default());
    let err = run_plan(&repo, &middle, sequencer::Edit::Drop, &said).await;
    assert_eq!(kind_of(&err), Some(ReportKind::RewriteUnsigned), "{err}");
    assert_eq!(current_op(&repo).await, None, "put back, nothing standing");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), before, "where it began");
}

#[tokio::test]
async fn a_replay_that_could_not_sign_is_put_back_and_reported() {
    let (mut repo, middle) = three_commits();
    repo.git(&["config", "commit.gpgsign", "true"]);
    repo.git(&["config", "gpg.format", "ssh"]);
    let key = repo.path.join("no-such-key.pub");
    repo.git(&["config", "user.signingkey", &key.to_string_lossy()]);
    let before = repo.git(&["rev-parse", "HEAD"]);

    let said = Arc::new(Said::default());
    let err = run_plan(&repo, &middle, sequencer::Edit::Drop, &said).await;
    assert_eq!(kind_of(&err), Some(ReportKind::RewriteUnsigned), "{err}");
    assert_eq!(current_op(&repo).await, None, "put back, nothing standing");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), before, "where it began");
    assert!(
        failed_row(&said).contains("failed to write commit object"),
        "git's words are under the failed row"
    );
}

/// The same where gpg is the program, and gives no signature. Any program
/// git can run stands in for it.
#[tokio::test]
async fn a_replay_gpg_would_not_sign_is_put_back_and_reported() {
    let (mut repo, middle) = three_commits();
    repo.write_hook("gpg", "echo 'gpg: no secret key' >&2\nexit 2\n");
    let gpg = repo.path.join(".git/hooks/gpg");
    repo.git(&["config", "gpg.program", &gpg.to_string_lossy()]);
    repo.git(&["config", "user.signingkey", "nobody"]);
    repo.git(&["config", "commit.gpgsign", "true"]);
    let before = repo.git(&["rev-parse", "HEAD"]);

    let said = Arc::new(Said::default());
    let err = run_plan(&repo, &middle, sequencer::Edit::Drop, &said).await;
    assert_eq!(kind_of(&err), Some(ReportKind::RewriteUnsigned), "{err}");
    assert_eq!(current_op(&repo).await, None, "put back, nothing standing");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), before, "where it began");
}

/// A pick remade turned down by `prepare-commit-msg`, the one hook it
/// runs — in the rebase's own process, not a `git commit` under it.
#[tokio::test]
async fn a_pick_its_prepare_commit_msg_hook_turns_down_is_put_back_and_reported() {
    let (mut repo, middle) = three_commits();
    repo.write_hook("prepare-commit-msg", "exit 1\n");
    let before = repo.git(&["rev-parse", "HEAD"]);

    let said = Arc::new(Said::default());
    let err = run_plan(&repo, &middle, sequencer::Edit::Drop, &said).await;
    assert_eq!(kind_of(&err), Some(ReportKind::RewriteCommitHook), "{err}");
    assert_eq!(current_op(&repo).await, None, "put back, nothing standing");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), before, "where it began");
    failed_row(&said);
}

/// A reword's new message turned down by the `commit-msg` hook — the
/// `exec` that writes it runs every commit hook.
#[tokio::test]
async fn a_reword_a_commit_hook_turns_down_is_put_back_and_reported() {
    let (mut repo, middle) = three_commits();
    repo.write_hook("commit-msg", "echo \"subject must say why\" >&2\nexit 1\n");
    let before = repo.git(&["rev-parse", "HEAD"]);

    let said = Arc::new(Said::default());
    let err = run_plan(
        &repo,
        &middle,
        sequencer::Edit::Reword("a subject the hook will not have\n".into()),
        &said,
    )
    .await;
    assert_eq!(kind_of(&err), Some(ReportKind::RewriteCommitHook), "{err}");
    assert_eq!(current_op(&repo).await, None, "put back, nothing standing");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), before, "where it began");
    assert!(
        failed_row(&said).contains("subject must say why"),
        "the hook's words are under the failed row"
    );
}

/// A commit lands on the branch while git replays — here from the hook that
/// then says no — and the replay is put back without it being taken off:
/// `--abort` would put the branch back on the tip the replay began from. The
/// index and the tree end up the branch's. Refused in the rebase's own
/// process, a pick stands staged; under a reword's `exec`, it is committed.
#[tokio::test]
async fn a_commit_landed_before_a_refusal_stays_on_the_branch() {
    let reword = sequencer::Edit::Reword("a subject the hook will not have\n".into());
    for (edit, hook) in [
        (sequencer::Edit::Drop, "prepare-commit-msg"),
        (reword, "commit-msg"),
    ] {
        let (mut repo, middle) = three_commits();
        repo.git(&["switch", "-q", "-c", "elsewhere"]);
        let landed = repo.commit_file_id("d.txt", "landed\n", "landed");
        repo.git(&["switch", "-q", "main"]);
        repo.git(&["branch", "-q", "-D", "elsewhere"]);
        let body = format!("git update-ref refs/heads/main {landed}\nexit 1\n");
        repo.write_hook(hook, &body);

        let said = Arc::new(Said::default());
        let err = run_plan(&repo, &middle, edit, &said).await;
        assert_eq!(
            kind_of(&err),
            Some(ReportKind::RewriteCommitHook),
            "{hook}: {err}"
        );
        assert_eq!(current_op(&repo).await, None, "{hook}: nothing standing");
        assert_eq!(
            repo.git(&["symbolic-ref", "HEAD"]),
            "refs/heads/main",
            "{hook}"
        );
        assert_eq!(
            repo.git(&["log", "--format=%s"]),
            "landed\nlast\nmiddle\nroot",
            "{hook}: nothing dropped, nothing rewritten"
        );
        assert_eq!(
            repo.git(&["status", "--porcelain"]),
            "",
            "{hook}: the index and the tree are the branch's"
        );
    }
}

/// A user's `trace2.eventBrief` would leave the times out of git's record,
/// and with them what tells the replay's own `git commit` from a git a hook
/// ran: the record is asked for whole all the same.
#[tokio::test]
async fn a_brief_trace_setting_still_names_a_reworded_commits_hook() {
    let (mut repo, middle) = three_commits();
    repo.write_hook("commit-msg", "exit 1\n");
    repo.git(&["config", "--global", "trace2.eventBrief", "true"]);

    let exec = isolated_global(repo.global_config());
    let cancel = tokio_util::sync::CancellationToken::new();
    let edit = sequencer::Edit::Reword("a subject the hook will not have\n".into());
    let plan = sequencer::plan_edit(&exec, &repo.path, oid(&middle), edit, &cancel)
        .await
        .expect("plan");
    let err = sequencer::rebase_interactive(
        &exec,
        &info(&repo).await,
        &plan.upstream,
        &plan.steps,
        &plan.options(),
        &helper(),
        &cancel,
    )
    .await
    .expect_err("the hook says no");
    assert_eq!(kind_of(&err), Some(ReportKind::RewriteCommitHook), "{err}");
}

/// Another git holding a lock the replayed pick needs (`CHERRY_PICK_HEAD`'s,
/// which the abort does not take): the pick stops with the lock's words,
/// and the replay is put back — the reader presses again once it is gone.
#[tokio::test]
async fn a_replay_another_gits_lock_stops_is_put_back_and_reported() {
    let (mut repo, middle) = three_commits();
    let before = repo.git(&["rev-parse", "HEAD"]);
    let lock = repo.path.join(".git/CHERRY_PICK_HEAD.lock");
    std::fs::write(&lock, "").expect("lock");

    let said = Arc::new(Said::default());
    let err = run_plan(&repo, &middle, sequencer::Edit::Drop, &said).await;
    std::fs::remove_file(&lock).expect("unlock");
    assert_eq!(kind_of(&err), Some(ReportKind::RewriteLocked), "{err}");
    assert_eq!(current_op(&repo).await, None, "put back, nothing standing");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), before, "where it began");
    assert!(
        failed_row(&said).contains("CHERRY_PICK_HEAD.lock': File exists"),
        "the lock's words are under the failed row"
    );
}

/// The same at the replay's first checkout (the index's lock): turned down
/// before anything moved, with nothing to put back.
#[tokio::test]
async fn a_replay_another_gits_lock_turns_down_at_the_start_is_reported() {
    let (mut repo, middle) = three_commits();
    let before = repo.git(&["rev-parse", "HEAD"]);
    let lock = repo.path.join(".git/index.lock");

    let said = Arc::new(Said::default());
    let (exec, cancel) = observed_env(said.clone(), Kept::Asked);
    let plan = sequencer::plan_edit(
        &exec,
        &repo.path,
        oid(&middle),
        sequencer::Edit::Drop,
        &cancel,
    )
    .await
    .expect("plan");
    std::fs::write(&lock, "").expect("lock");
    let err = sequencer::rebase_interactive(
        &exec,
        &info(&repo).await,
        &plan.upstream,
        &plan.steps,
        &plan.options(),
        &helper(),
        &cancel,
    )
    .await
    .expect_err("the index is another git's");
    std::fs::remove_file(&lock).expect("unlock");
    assert_eq!(kind_of(&err), Some(ReportKind::RewriteLocked), "{err}");
    assert_eq!(current_op(&repo).await, None, "nothing standing");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), before, "nothing moved");
    assert!(
        failed_row(&said).contains("index.lock': File exists"),
        "the lock's words are under the failed row"
    );
}

/// A squash's commit turned down by `prepare-commit-msg`, the one hook it
/// runs (`-n`): git adds no words to the hook's, and the replay is put
/// back as for any other commit hook. The commit folded into is no root, so
/// the replay's first pick is the squash itself.
#[tokio::test]
async fn a_squash_its_prepare_commit_msg_hook_turns_down_is_put_back_and_reported() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.commit_file("b.txt", "two\n", "second");
    let third = repo.commit_file_id("c.txt", "three\n", "third");
    repo.commit_file("d.txt", "four\n", "last");
    repo.write_hook(
        "prepare-commit-msg",
        "echo \"no squashes here\" >&2\nexit 1\n",
    );
    let before = repo.git(&["rev-parse", "HEAD"]);

    let said = Arc::new(Said::default());
    let err = run_plan(&repo, &third, sequencer::Edit::SquashIntoParent, &said).await;
    assert_eq!(kind_of(&err), Some(ReportKind::RewriteCommitHook), "{err}");
    assert_eq!(current_op(&repo).await, None, "put back, nothing standing");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), before, "where it began");
    assert!(
        failed_row(&said).contains("no squashes here"),
        "the hook's words are under the failed row"
    );
}

/// An untracked file where the commit under the range has one — the
/// commit dropped deleted it — would be overwritten by the replay's first
/// checkout: git turns the rewrite down, nothing moved, and its words are
/// under the failed row. An ignored one is git's to write over, and not in
/// the way.
#[tokio::test]
async fn a_rewrite_whose_first_checkout_would_overwrite_untracked_files_is_turned_down() {
    let mut repo = TestRepo::init();
    repo.commit_file("old.txt", "kept once\n", "root");
    repo.git(&["rm", "-q", "old.txt"]);
    repo.commit_file("a.txt", "a\n", "drops old");
    let dropping = repo.git(&["rev-parse", "HEAD"]);
    repo.commit_file("b.txt", "b\n", "last");
    repo.write_file("old.txt", "untracked now\n");
    let before = repo.git(&["rev-parse", "HEAD"]);

    let said = Arc::new(Said::default());
    let err = run_plan(&repo, &dropping, sequencer::Edit::Drop, &said).await;
    assert_eq!(
        kind_of(&err),
        Some(ReportKind::RewriteUntrackedInTheWay),
        "{err}"
    );
    assert!(
        matches!(err, GitError::Reported { .. }),
        "git's own refusal: {err:?}"
    );
    assert!(
        failed_row(&said).contains("old.txt"),
        "git's words name the file under the failed row"
    );
    assert_eq!(current_op(&repo).await, None, "nothing standing");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), before, "nothing moved");
    assert_eq!(
        std::fs::read_to_string(repo.path.join("old.txt")).expect("read"),
        "untracked now\n"
    );

    repo.write_file(".git/info/exclude", "old.txt\n");
    let (exec, cancel) = observed_env(Arc::new(Said::default()), Kept::Asked);
    let plan = sequencer::plan_edit(
        &exec,
        &repo.path,
        oid(&dropping),
        sequencer::Edit::Drop,
        &cancel,
    )
    .await
    .expect("plan");
    sequencer::rebase_interactive(
        &exec,
        &info(&repo).await,
        &plan.upstream,
        &plan.steps,
        &plan.options(),
        &helper(),
        &cancel,
    )
    .await
    .expect("an ignored file is not in the way");
}

/// The plain rebase meets the same file at its first checkout: git turns
/// it down, and its row in the log is a failure with git's words under it.
#[tokio::test]
async fn a_rebase_untracked_files_turn_down_leaves_gits_words_on_its_row() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "a\n", "root");
    repo.git(&["switch", "-q", "-c", "base"]);
    repo.commit_file("new.txt", "theirs\n", "base adds new");
    repo.git(&["switch", "-q", "main"]);
    repo.commit_file("b.txt", "b\n", "ours");
    repo.write_file("new.txt", "untracked here\n");

    let said = Arc::new(Said::default());
    let (exec, cancel) = observed_env(said.clone(), Kept::Asked);
    let err = integrate::rebase(
        &exec,
        &repo.path,
        "base",
        &RebaseOptions::default(),
        &cancel,
    )
    .await
    .expect_err("the checkout would overwrite new.txt");
    assert!(matches!(err, GitError::Failed { .. }), "{err:?}");
    assert!(
        failed_row(&said).contains("would be overwritten by checkout"),
        "git's words are under the failed row"
    );
}

/// What git itself does behind the fixed command lines the tests above
/// pass — left to the full gate (rules-refs/core.md `periodic`).
mod periodic {
    use super::*;

    /// Which commit a replay's first checkout lands on is git's to work out: a
    /// reword's starts on the commit reworded, not the one under it
    /// (sequencer.c `skip_unnecessary_picks`). That commit deleted the file
    /// standing untracked here, so nothing writes over it and the reword goes
    /// through.
    #[tokio::test]
    #[ignore = "git's skip_unnecessary_picks placing a reword's first checkout: not worth the pre-merge run"]
    async fn a_reword_whose_commit_let_go_of_an_untracked_file_goes_through() {
        let mut repo = TestRepo::init();
        repo.commit_file("old.txt", "kept once\n", "root");
        repo.git(&["rm", "-q", "--cached", "old.txt"]);
        repo.commit_file("a.txt", "a\n", "stops tracking old");
        let letting_go = repo.git(&["rev-parse", "HEAD"]);
        repo.commit_file("b.txt", "b\n", "last");
        assert_eq!(
            std::fs::read_to_string(repo.path.join("old.txt")).expect("read"),
            "kept once\n",
            "the file stays, untracked"
        );

        let (exec, cancel) = observed_env(Arc::new(Said::default()), Kept::Asked);
        let edit = sequencer::Edit::Reword("let old.txt go\n".to_string());
        let plan = sequencer::plan_edit(&exec, &repo.path, oid(&letting_go), edit, &cancel)
            .await
            .expect("plan");
        sequencer::rebase_interactive(
            &exec,
            &info(&repo).await,
            &plan.upstream,
            &plan.steps,
            &plan.options(),
            &helper(),
            &cancel,
        )
        .await
        .expect("nothing writes over the file");
        assert_eq!(
            repo.git(&["log", "-1", "--format=%s", "HEAD~1"]),
            "let old.txt go"
        );
        assert_eq!(
            std::fs::read_to_string(repo.path.join("old.txt")).expect("read"),
            "kept once\n"
        );
    }
}
