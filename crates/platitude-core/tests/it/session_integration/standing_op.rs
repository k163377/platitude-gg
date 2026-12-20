//! Rewrites fired while another operation stands: refused whole, with
//! nothing rewritten and nothing stashed. A bisect stops a plan's run the
//! same way, and no carry.
//!
//! The trap (measured in `integrate_integration::standing_op`): git refuses
//! a rebase under a standing merge in the words of a dirty tree, and the
//! carry's stash would then put the merge down and report a success.

use crate::support::integrate::branch_row;
use crate::support::session::{
    CaptureSink, command_words, install_todo_editor, opened, write_result,
};
use crate::support::{TestRepo, in_each_store, oid};
use platitude_core::OperationKind;
use platitude_core::sequencer::{RebaseStep, TodoAction};
use platitude_core::session::{HistoryWrite, SessionEvent};
use std::sync::{Arc, Mutex};

fn diverged() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "base\n", "root");
    repo.commit_file("keep.txt", "keep\n", "second");
    repo.git(&["checkout", "-b", "side"]);
    repo.commit_file("f.txt", "side\n", "side change");
    repo.git(&["checkout", "main"]);
    repo.commit_file("f.txt", "main\n", "main change");
    repo
}

/// A merge stopped on a conflict, settled by hand and staged, waiting for
/// its commit — HEAD has not moved, which is what makes the tip check
/// blind to it.
fn standing_merge() -> TestRepo {
    let mut repo = diverged();
    repo.git_expect_failure(&["merge", "side"]);
    repo.write_file("f.txt", "resolved by hand\n");
    repo.git(&["add", "f.txt"]);
    repo
}

/// A plan's run over the tip alone, picked as it is.
fn plan_of_the_tip(repo: &mut TestRepo) -> HistoryWrite {
    let head = repo.git(&["rev-parse", "HEAD"]);
    HistoryWrite::RebaseInteractive {
        upstream: repo.git(&["rev-parse", "HEAD~1"]),
        steps: vec![RebaseStep::pick(head.clone(), "the tip")],
        options: platitude_core::integrate::RebaseOptions::default(),
        expect_head: oid(&head),
        head: repo.head_seen(),
    }
}

/// Every writing git command the session spawned.
fn wrote_anything(sink: &CaptureSink) -> Vec<String> {
    sink.commands_since(0)
        .into_iter()
        .filter(|display| {
            [
                "rebase",
                "stash push",
                "stash pop",
                "merge",
                "cherry-pick",
                "revert",
            ]
            .iter()
            .any(|verb| command_words(display).starts_with(verb))
        })
        .collect()
}

/// The report the write of `kind` carried, and the one thing its line
/// names — what the notice bar is written from, which the error string
/// alone cannot say.
async fn report_kind(
    sink: &CaptureSink,
    kind: OperationKind,
) -> Option<(platitude_core::report::ReportKind, String)> {
    sink.wait_for(kind.label(), |evs| {
        evs.iter().find_map(|e| match e {
            SessionEvent::WriteFinished {
                kind: got, report, ..
            } if *got == kind => Some(report.as_ref().map(|r| (r.kind, r.fact.clone()))),
            _ => None,
        })
    })
    .await
}

fn merge_stands(repo: &TestRepo) -> bool {
    repo.path.join(".git").join("MERGE_HEAD").exists()
}

/// The plan's premise check: the pin agrees (the tip has not moved), so the
/// standing operation is what refuses the run, before anything spawns.
#[tokio::test(flavor = "multi_thread")]
async fn a_plan_run_under_a_standing_merge_is_refused_before_anything_is_spawned() {
    install_todo_editor();
    let mut repo = standing_merge();
    let head = repo.git(&["rev-parse", "HEAD"]);
    let resolved = std::fs::read_to_string(repo.path.join("f.txt")).expect("read");

    let (sink, session) = opened(&repo).await;
    session
        .submit(plan_of_the_tip(&mut repo))
        .expect("accepted");
    let refusal = write_result(&sink, OperationKind::Rebase)
        .await
        .expect("the run is refused");
    assert!(
        refusal.contains("merge") && refusal.contains("nothing was rewritten"),
        "the refusal names what is standing: {refusal}"
    );
    // Nothing ran, so no command-log row raises the panel: the report is
    // what reaches the notice bar (デザイン規約 §答えの要らない報せ).
    assert_eq!(
        report_kind(&sink, OperationKind::Rebase).await,
        Some((
            platitude_core::report::ReportKind::RewriteWhileStanding,
            "merge".to_string()
        ))
    );
    assert_eq!(
        wrote_anything(&sink),
        Vec::<String>::new(),
        "nothing was spawned at all"
    );
    assert!(merge_stands(&repo), "the merge is still standing");
    assert_eq!(
        repo.git(&["rev-parse", "HEAD"]),
        head,
        "the tip is untouched"
    );
    assert_eq!(
        std::fs::read_to_string(repo.path.join("f.txt")).expect("read"),
        resolved,
        "and the settled conflict is where it was left"
    );
    assert_eq!(repo.git(&["stash", "list"]), "", "nothing was stashed");
    session.close_and_wait().await;
}

/// A rebase stopped since the press has taken HEAD off the branch it was made
/// on, and the rebase is what the refusal says: the one the reader has to
/// finish, where the branch comes back with it.
#[tokio::test(flavor = "multi_thread")]
async fn a_plan_run_under_a_rebase_stopped_since_says_the_rebase() {
    install_todo_editor();
    let mut repo = diverged();
    let head = repo.git(&["rev-parse", "HEAD"]);
    let run = plan_of_the_tip(&mut repo);
    let (sink, session) = opened(&repo).await;
    repo.git_expect_failure(&["rebase", "side"]);
    let stopped_on = repo.git(&["rev-parse", "HEAD"]);

    session.submit(run).expect("accepted");
    assert_eq!(
        report_kind(&sink, OperationKind::Rebase).await,
        Some((
            platitude_core::report::ReportKind::RewriteWhileStanding,
            "rebase".to_string()
        ))
    );
    assert_eq!(wrote_anything(&sink), Vec::<String>::new());
    assert!(repo.path.join(".git/rebase-merge").exists());
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), stopped_on);
    assert_eq!(repo.git(&["rev-parse", "main"]), head);
    session.close_and_wait().await;
}

/// What stands is asked behind everything the plan's run reads for itself: a
/// merge begun while it reads and settled to what HEAD has leaves git nothing
/// to turn the rebase down over.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_plan_run_is_refused_under_a_merge_begun_while_it_reads() {
    install_todo_editor();
    let mut repo = diverged();
    let head = repo.git(&["rev-parse", "HEAD"]);
    let run = HistoryWrite::RebaseInteractive {
        upstream: repo.git(&["rev-parse", "HEAD~1"]),
        steps: vec![RebaseStep {
            action: TodoAction::Reword,
            oid: head.clone(),
            subject: "main change".into(),
            message: Some("said again".into()),
        }],
        options: platitude_core::integrate::RebaseOptions::default(),
        expect_head: oid(&head),
        head: repo.head_seen(),
    };
    let (sink, session) = opened(&repo).await;
    let repo = Arc::new(Mutex::new(repo));
    let beside = Arc::clone(&repo);
    sink.hook_once(
        |e| {
            matches!(e, SessionEvent::CommandStarted { display, operation: Some(_), .. }
                if display.contains("HEAD^{commit}"))
        },
        move || {
            let mut repo = beside.lock().unwrap();
            repo.git_expect_failure(&["merge", "side"]);
            repo.git(&["checkout", "-q", "HEAD", "--", "."]);
        },
    );
    session.submit(run).expect("accepted");
    assert_eq!(
        report_kind(&sink, OperationKind::Rebase).await,
        Some((
            platitude_core::report::ReportKind::RewriteWhileStanding,
            "merge".to_string()
        ))
    );
    assert_eq!(wrote_anything(&sink), Vec::<String>::new());
    session.close_and_wait().await;
    let mut repo = repo.lock().unwrap();
    assert!(merge_stands(&repo), "the merge is still standing");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
}

/// `line` stopped on its conflict and settled by hand, from another program,
/// as the session's `rebase` is asked for: past the write's own look at what
/// stands, ahead of git's.
fn stopped_as_the_rebase_starts(
    sink: &CaptureSink,
    repo: &Arc<Mutex<TestRepo>>,
    line: &'static [&'static str],
) {
    let repo = Arc::clone(repo);
    sink.hook_once(
        |e| {
            matches!(e, SessionEvent::CommandStarted { display, .. }
                if command_words(display).starts_with("rebase"))
        },
        move || {
            let mut repo = repo.lock().unwrap();
            repo.git_expect_failure(line);
            repo.write_file("f.txt", "resolved by hand\n");
            repo.git(&["add", "f.txt"]);
        },
    );
}

/// The carry's own guard, for an operation begun since the write asked what
/// stands: one spawn — git's refusal — and no stash after it.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_squash_that_meets_a_merge_begun_since_stops_at_the_carry() {
    install_todo_editor();
    let mut repo = diverged();
    let head = repo.git(&["rev-parse", "HEAD"]);
    let squash = HistoryWrite::Squash {
        oid: oid(&head),
        head: repo.head_seen(),
    };

    let (sink, session) = opened(&repo).await;
    let repo = Arc::new(Mutex::new(repo));
    stopped_as_the_rebase_starts(&sink, &repo, &["merge", "side"]);
    session.submit(squash).expect("accepted");
    let refusal = write_result(&sink, OperationKind::Squash)
        .await
        .expect("the squash is refused");
    assert!(
        refusal.contains("merge") && refusal.contains("nothing was rewritten"),
        "the refusal names what is standing rather than repeating git's \
         advice to commit or stash: {refusal}"
    );
    // The same report as the plan's guard, though git did run here and
    // refused in a dirty tree's words.
    assert_eq!(
        report_kind(&sink, OperationKind::Squash).await,
        Some((
            platitude_core::report::ReportKind::RewriteWhileStanding,
            "merge".to_string()
        ))
    );
    let spawned = wrote_anything(&sink);
    assert_eq!(
        spawned.len(),
        1,
        "git refused once and the carry did not go round: {spawned:?}"
    );
    assert!(
        command_words(&spawned[0]).starts_with("rebase --interactive"),
        "and the one spawn is the replay git turned down: {spawned:?}"
    );
    session.close_and_wait().await;
    let mut repo = repo.lock().unwrap();
    assert!(merge_stands(&repo), "the merge is still standing");
    assert_eq!(
        repo.git(&["rev-parse", "HEAD"]),
        head,
        "the tip is untouched"
    );
    assert_eq!(repo.git(&["stash", "list"]), "", "nothing was stashed");
}

/// The same guard on plain `rebase <upstream>`, under a cherry-pick.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_rebase_onto_that_meets_a_cherry_pick_begun_since_stops_at_the_carry() {
    for (store, mut repo) in in_each_store(diverged) {
        let head = repo.git(&["rev-parse", "HEAD"]);
        let rebase = HistoryWrite::Rebase {
            head: repo.head_seen(),
            onto: branch_row(&mut repo, "side"),
            options: platitude_core::integrate::RebaseOptions::default(),
        };

        let (sink, session) = opened(&repo).await;
        let repo = Arc::new(Mutex::new(repo));
        stopped_as_the_rebase_starts(&sink, &repo, &["cherry-pick", "side"]);
        session.submit(rebase).expect("accepted");
        assert!(write_result(&sink, OperationKind::Rebase).await.is_some());
        assert_eq!(
            report_kind(&sink, OperationKind::Rebase).await,
            Some((
                platitude_core::report::ReportKind::RewriteWhileStanding,
                "cherry-pick".to_string()
            )),
            "{store}: the refusal names what is standing"
        );
        session.close_and_wait().await;
        let mut repo = repo.lock().unwrap();
        assert!(
            repo.git_ok(&["rev-parse", "--verify", "CHERRY_PICK_HEAD"]),
            "{store}: the cherry-pick is still standing"
        );
        assert_eq!(
            repo.git(&["rev-parse", "HEAD"]),
            head,
            "{store}: the tip is untouched"
        );
        assert_eq!(
            repo.git(&["stash", "list"]),
            "",
            "{store}: nothing was stashed"
        );
    }
}

/// A bisect refuses a plan's run, where every other rewrite goes on under one:
/// what the row's badge names is what the run is held to.
#[tokio::test(flavor = "multi_thread")]
async fn a_plan_run_under_a_bisect_is_refused_for_the_bisect() {
    install_todo_editor();
    let mut repo = diverged();
    let head = repo.git(&["rev-parse", "HEAD"]);
    // No commit is named good or bad yet, so HEAD stays on the branch and the
    // bisect is all there is to refuse the run for.
    repo.git(&["bisect", "start"]);

    let (sink, session) = opened(&repo).await;
    session
        .submit(plan_of_the_tip(&mut repo))
        .expect("accepted");
    assert_eq!(
        report_kind(&sink, OperationKind::Rebase).await,
        Some((
            platitude_core::report::ReportKind::RewriteWhileStanding,
            "bisect".to_string()
        ))
    );
    assert_eq!(wrote_anything(&sink), Vec::<String>::new());
    assert_eq!(repo.git(&["rev-parse", "main"]), head);
    session.close_and_wait().await;
}

/// A stash leaves a bisect running, and a bisect is none of the operations the
/// carry's guard reads (`InProgress`): the work carries under one.
#[tokio::test(flavor = "multi_thread")]
async fn a_dirty_tree_under_a_bisect_still_carries() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.git(&["switch", "-c", "topic"]);
    repo.commit_file("t.txt", "topic\n", "topic one");
    repo.git(&["switch", "main"]);
    repo.commit_file("m.txt", "main\n", "main moved");
    repo.git(&["switch", "topic"]);
    repo.git(&["bisect", "start"]);
    repo.git(&["bisect", "bad", "topic"]);
    repo.git(&["bisect", "good", "main~1"]);
    // HEAD is detached at the bisect's midpoint; what is proved is only that
    // the carry ran.
    repo.write_file("a.txt", "uncommitted\n");

    let (sink, session) = opened(&repo).await;
    session
        .submit(HistoryWrite::Rebase {
            head: repo.head_seen(),
            onto: branch_row(&mut repo, "main"),
            options: platitude_core::integrate::RebaseOptions::default(),
        })
        .expect("accepted");
    assert_eq!(
        write_result(&sink, OperationKind::Rebase).await,
        None,
        "the rewrite was not refused for the bisect"
    );
    assert!(
        wrote_anything(&sink)
            .iter()
            .any(|display| command_words(display).starts_with("stash push")),
        "the carry went round through a stash: {:?}",
        wrote_anything(&sink)
    );
    assert!(
        repo.path.join(".git").join("BISECT_LOG").exists(),
        "and the bisect is still running"
    );
    session.close_and_wait().await;
}
