//! Writes go through the session's queue: one at a time, a stop answered
//! as a landing, and a close that waits the queue out. The reads behind
//! them are `write_burst`'s. The periodic part walks single writes whose
//! remaining claim is git's.

use crate::support::integrate::branch_row;
use crate::support::session::{opened, write_answer, write_result};
use crate::support::wait::bounded;
use crate::support::{TestRepo, barrier_hook, oid};
use platitude_core::OperationKind;
use platitude_core::branch::ResetMode;
use platitude_core::commit::CommitOptions;
use platitude_core::footprint::{Reliance, Scope};
use platitude_core::integrate::{MergeOptions, StopSeen};
use platitude_core::remote::TrackingRef;
use platitude_core::report::ReportKind;
use platitude_core::session::SessionEvent;
use platitude_core::session::{HistoryWrite, NameWrite, RemoteWrite, TreeWrite};
use platitude_core::{branch::CheckoutTarget, remote::PushForce};

/// Writes are serialized per session: stage requests asked for at once
/// must all land. Without the lock they race on `.git/index.lock` and some
/// silently fail.
///
/// Six, not more: two already race the lock. How many reads are made behind
/// them is `write_burst`'s.
#[tokio::test(flavor = "multi_thread")]
async fn concurrent_writes_are_serialized() {
    let mut repo = TestRepo::init();
    repo.commit_file("root.txt", "0\n", "root");
    const COUNT: usize = 6;
    for n in 0..COUNT {
        repo.write_file(&format!("f{n}.txt"), "content\n");
    }

    let (sink, session) = opened(&repo).await;

    for n in 0..COUNT {
        session
            .submit(TreeWrite::StagePaths {
                paths: vec![format!("f{n}.txt")],
            })
            .expect("accepted");
    }

    let finished = sink
        .wait_for("all writes finished", |evs| {
            let done: Vec<Option<String>> = evs
                .iter()
                .filter_map(|e| match e {
                    SessionEvent::WriteFinished { error, .. } => Some(error.clone()),
                    _ => None,
                })
                .collect();
            (done.len() == COUNT).then_some(done)
        })
        .await;
    assert!(
        finished.iter().all(Option::is_none),
        "every write succeeded: {finished:?}"
    );
    assert_eq!(
        sink.count(|e| matches!(e, SessionEvent::WriteStarted { .. })),
        COUNT,
        "one start per write"
    );

    let staged = repo.git(&["diff", "--cached", "--name-only"]);
    assert_eq!(staged.lines().count(), COUNT, "all files staged: {staged}");
    session.close_and_wait().await;
}

/// A conflicting rebase driven through the session: the stop is answered
/// as a landing, the status refresh carries the step counter, and the
/// abort lands through the same write path.
#[tokio::test(flavor = "multi_thread")]
async fn a_conflicting_rebase_reports_progress_and_aborts_through_the_session() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "base\n", "root");
    repo.git(&["checkout", "-b", "topic"]);
    repo.commit_file("f.txt", "topic\n", "topic change");
    repo.commit_file("g.txt", "extra\n", "topic extra");
    repo.git(&["checkout", "main"]);
    repo.commit_file("f.txt", "main\n", "main change");
    repo.git(&["checkout", "topic"]);

    let (sink, session) = opened(&repo).await;

    session
        .submit(HistoryWrite::Rebase {
            head: repo.head_seen(),
            onto: branch_row(&mut repo, "main"),
            options: platitude_core::integrate::RebaseOptions::default(),
        })
        .expect("accepted");

    let error = sink
        .wait_for("rebase reported", |evs| {
            evs.iter().find_map(|e| match e {
                SessionEvent::WriteFinished {
                    kind: OperationKind::Rebase,
                    error,
                    ..
                } => Some(error.clone()),
                _ => None,
            })
        })
        .await;
    // The stop's own event goes out between the write's start and its
    // answer, so it is already published.
    assert_eq!(error, None, "a stop is not a failed write");
    assert!(
        crate::support::session::write_stopped(&sink, OperationKind::Rebase),
        "the landing is said out loud, because the answer cannot say it"
    );

    let progress = sink
        .wait_for("progress in a status refresh", |evs| {
            evs.iter().rev().find_map(|e| match e {
                SessionEvent::StatusLoaded {
                    progress: Some(p),
                    op_state,
                    ..
                } if op_state.rebasing => Some(*p),
                _ => None,
            })
        })
        .await;
    assert_eq!((progress.current, progress.total), (1, 2));

    session
        .submit(HistoryWrite::Resolve {
            seen: platitude_core::integrate::StopSeen::default(),
            continuation: platitude_core::integrate::Continuation::Abort,
        })
        .expect("accepted");
    // The clean status must come after the abort: `wait_for` never drains,
    // so a bare "any clean StatusLoaded" matches the opening one and races
    // the abort.
    sink.wait_for("clean again", |evs| {
        let aborted = evs.iter().position(|e| {
            matches!(
                e,
                SessionEvent::WriteFinished {
                    kind: OperationKind::Resolve,
                    ..
                }
            )
        })?;
        evs[aborted..].iter().rev().find_map(|e| match e {
            SessionEvent::StatusLoaded {
                op_state, progress, ..
            } if !op_state.any() && progress.is_none() => Some(()),
            _ => None,
        })
    })
    .await;
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "topic extra");
    session.close_and_wait().await;
}

/// `TreeWrite::StageConflicted` is `git add` over the unmerged paths and nothing
/// else: a merge stopped on all four kinds of conflict (`UU`, `AA`, `DU`,
/// `UD`) settles whole, and a modification beside it stays out of the
/// index (the difference from `git add --all`).
#[tokio::test(flavor = "multi_thread")]
async fn marking_the_conflicts_resolved_leaves_the_rest_of_the_tree_alone() {
    let mut repo = TestRepo::init();
    repo.commit_file("both.txt", "base\n", "root");
    repo.commit_file("ours-del.txt", "base\n", "one we will drop");
    repo.commit_file("theirs-del.txt", "base\n", "one they will drop");
    repo.commit_file("bystander.txt", "base\n", "one nobody touches");

    repo.git(&["checkout", "-b", "topic"]);
    repo.write_file("both.txt", "topic side\n");
    repo.write_file("ours-del.txt", "topic keeps editing\n");
    repo.write_file("added.txt", "topic's new file\n");
    std::fs::remove_file(repo.path.join("theirs-del.txt")).expect("the topic side drops it");
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "the topic side of all four"]);

    repo.git(&["checkout", "main"]);
    repo.write_file("both.txt", "main side\n");
    repo.write_file("theirs-del.txt", "main keeps editing\n");
    repo.write_file("added.txt", "main's new file\n");
    std::fs::remove_file(repo.path.join("ours-del.txt")).expect("the main side drops it");
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "the main side of all four"]);

    assert!(
        !repo.git_ok(&["merge", "--no-edit", "topic"]),
        "the merge stopped on the conflicts, which is the point of it"
    );
    assert_eq!(
        repo.git(&["diff", "--name-only", "--diff-filter=U"])
            .lines()
            .count(),
        4,
        "all four kinds are standing"
    );
    // Written after the merge so nothing could carry it into one.
    repo.write_file("bystander.txt", "read while settling this\n");

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::StageConflicted {
            stop: StopSeen::of("merge", 0, String::new()),
        })
        .expect("accepted");
    assert_eq!(
        write_result(&sink, OperationKind::Stage).await,
        None,
        "the write landed"
    );

    assert_eq!(
        repo.git(&["ls-files", "--unmerged"]),
        "",
        "nothing is unmerged any more"
    );
    let staged = repo.git(&["diff", "--cached", "--name-only"]);
    assert!(
        staged.lines().any(|l| l == "added.txt"),
        "the conflicted paths went into the index: {staged}"
    );
    assert!(
        !staged.lines().any(|l| l == "bystander.txt"),
        "the file beside them did not: {staged}"
    );
    assert!(
        repo.git(&["diff", "--name-only"])
            .lines()
            .any(|l| l == "bystander.txt"),
        "and is still where it was"
    );
    session.close_and_wait().await;
}

/// More conflicts than one command line names are all marked resolved by the
/// one press.
#[tokio::test(flavor = "multi_thread")]
async fn conflicts_past_one_command_line_are_all_marked_resolved() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "root\n", "root");
    repo.git(&["branch", "topic"]);
    let names = repo.long_paths(200);
    for side in ["main", "topic"] {
        repo.git(&["switch", side]);
        for name in &names {
            repo.write_file(name, side);
        }
        repo.git(&["add", "--all"]);
        repo.git(&["commit", "-m", side]);
    }
    repo.git_expect_failure(&["merge", "main"]);

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::StageConflicted {
            stop: StopSeen::of("merge", 0, String::new()),
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Stage).await, None);

    assert_eq!(repo.git(&["ls-files", "--unmerged"]), "");
    session.close_and_wait().await;
}

/// The count the quit gate reads lets a write go at git's answer, not
/// after the reads behind it: those stop with a close, so none of them is
/// worth the window held open (`write::git_answered`). Read from inside the
/// sink call that tells the answer — the moment those reads begin.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_quit_gate_lets_a_write_go_at_its_answer() {
    let mut repo = TestRepo::init();
    repo.commit_file("root.txt", "0\n", "root");
    repo.write_file("new.txt", "content\n");
    repo.git(&["add", "new.txt"]);

    let (sink, session) = opened(&repo).await;
    let (counted, at_answer) = tokio::sync::oneshot::channel();
    let watched = std::sync::Arc::clone(&session);
    sink.hook_once(
        |e| {
            matches!(
                e,
                SessionEvent::WriteFinished {
                    kind: OperationKind::Commit,
                    ..
                }
            )
        },
        move || {
            counted
                .send(watched.asked_writes_pending())
                .expect("the test waits for the count");
        },
    );
    session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "answered".into(),
            options: CommitOptions::default(),
        })
        .expect("accepted");
    assert_eq!(
        bounded("the count at the commit's answer", at_answer)
            .await
            .expect("the hook ran"),
        0,
        "counted out at git's answer, the reads behind it still ahead"
    );
    assert_eq!(write_result(&sink, OperationKind::Commit).await, None);
    session.close_and_wait().await;
}

/// A push somebody asked for is not given up with the tab
/// (`operation::Lane::Remote`): queued behind a commit held in its hook, it
/// still goes out after a close, and the pending count the quit gate reads
/// counts it until git has answered.
#[tokio::test(flavor = "multi_thread")]
async fn a_close_lets_an_asked_push_run_out() {
    let (bare, mut work) = crate::support::remote::origin_and_clone();
    let mut bare = bare;
    work.git(&["branch", "sent"]);
    work.write_file("new.txt", "content\n");
    work.git(&["add", "new.txt"]);
    let release = work.path.join("hook-release");
    work.write_hook("pre-commit", &barrier_hook(&release));

    let (sink, session) = opened(&work).await;
    session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "held in its hook".into(),
            options: platitude_core::commit::CommitOptions::default(),
        })
        .expect("accepted");
    sink.wait_for("the commit started", |evs| {
        evs.iter()
            .any(|e| {
                matches!(
                    e,
                    SessionEvent::WriteStarted {
                        kind: OperationKind::Commit,
                        ..
                    }
                )
            })
            .then_some(())
    })
    .await;
    session
        .submit(RemoteWrite::Push {
            spec: platitude_core::remote::PushSpec {
                target: crate::support::remote::far("origin", "sent"),
                lands: crate::support::remote::far("origin", "sent").tracking_ref(),
                local: "refs/heads/sent".into(),
                set_upstream: false,
                force: platitude_core::remote::PushForce::None,
            },
        })
        .expect("accepted");
    assert_eq!(
        session.asked_writes_pending(),
        2,
        "the commit and the push queued behind it are counted"
    );

    session.close();
    std::fs::write(&release, b"go").expect("release the hook");

    assert_eq!(
        write_result(&sink, OperationKind::Push).await,
        None,
        "the push went out behind the close"
    );
    let done = crate::support::wait::bounded(
        "the write loop ends with the queue drained",
        session.take_write_join().expect("the loop's task"),
    )
    .await;
    assert!(done.is_ok(), "the loop ended without panicking: {done:?}");
    assert!(
        bare.git_ok(&["rev-parse", "--verify", "--quiet", "refs/heads/sent"]),
        "the remote has what was asked for before the close"
    );
    assert_eq!(session.asked_writes_pending(), 0, "and the count drained");
    session.close_and_wait().await;
}

/// A close loses nothing the queue was already asked for. The running
/// commit outlives it: the token is the write's own and no budget binds
/// the local lane (`operation::Lane::Local`), because a commit killed
/// mid-write is simply gone. The branch queued behind it still lands (a
/// close only stops intake), and the pending count the quit gate reads
/// drains to zero when the loop ends.
#[tokio::test(flavor = "multi_thread")]
async fn a_close_waits_out_the_running_write_and_the_queue() {
    let mut repo = TestRepo::init();
    repo.commit_file("root.txt", "0\n", "root");
    repo.write_file("new.txt", "content\n");
    repo.git(&["add", "new.txt"]);
    let release = repo.path.join("hook-release");
    repo.write_hook("pre-commit", &barrier_hook(&release));

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "survives the close".into(),
            options: platitude_core::commit::CommitOptions::default(),
        })
        .expect("accepted");
    sink.wait_for("the commit started", |evs| {
        evs.iter()
            .any(|e| {
                matches!(
                    e,
                    SessionEvent::WriteStarted {
                        kind: OperationKind::Commit,
                        ..
                    }
                )
            })
            .then_some(())
    })
    .await;
    // Queued while the commit is held: the close below must keep it.
    session
        .submit(NameWrite::CreateBranch {
            name: "queued-behind".into(),
            start_point: None,
            switch_to: false,
        })
        .expect("accepted");

    session.close();
    // Released only after the close, so git was provably alive when the
    // cancel landed.
    std::fs::write(&release, b"go").expect("release the hook");

    assert_eq!(
        write_result(&sink, OperationKind::Commit).await,
        None,
        "the commit landed"
    );
    assert_eq!(
        write_result(&sink, OperationKind::Branch).await,
        None,
        "the queued branch landed behind it"
    );
    let done = crate::support::wait::bounded(
        "the write loop ends with the queue drained",
        session.take_write_join().expect("the loop's task"),
    )
    .await;
    assert!(done.is_ok(), "the loop ended without panicking: {done:?}");

    assert_eq!(
        repo.git(&["log", "-1", "--format=%s"]),
        "survives the close"
    );
    assert!(
        repo.git_ok(&[
            "rev-parse",
            "--verify",
            "--quiet",
            "refs/heads/queued-behind"
        ]),
        "the branch asked for before the close exists after it"
    );
    assert_eq!(
        session.asked_writes_pending(),
        0,
        "the pending count drained with the loop"
    );
    session.close_and_wait().await;
}

/// The id the queue hands back is the caller's own, and the events about
/// that write are found by it and by nothing else. There is no shared
/// "last one accepted" to read instead: the next caller would overwrite it.
///
/// `OperationId::next()` is taken under the queue's lock, so numbering and
/// order agree; readers still match by equality alone ([`OperationId`]),
/// so nothing depends on that.
///
/// The first ask is held inside git by its hook, so both are outstanding
/// and "which id is mine" is a real question.
#[tokio::test(flavor = "multi_thread")]
async fn each_ask_is_answered_under_the_id_it_was_given() {
    let mut repo = TestRepo::init();
    repo.commit_file("root.txt", "0\n", "root");
    repo.write_file("new.txt", "content\n");
    repo.git(&["add", "new.txt"]);
    let release = repo.path.join("hook-release");
    repo.write_hook("pre-commit", &barrier_hook(&release));

    let (sink, session) = opened(&repo).await;
    let held = session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "held by the hook".into(),
            options: CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit was accepted");
    let mine = session
        .submit(NameWrite::CreateBranch {
            name: "topic".into(),
            start_point: None,
            switch_to: false,
        })
        .map(|asked| asked.id)
        .expect("the branch was accepted");
    assert_ne!(held, mine, "two asks, two ids");
    assert!(
        held.as_u64() < mine.as_u64(),
        "numbered under the lock they queue under: {held:?} then {mine:?}"
    );

    std::fs::write(&release, b"go").expect("the hook is released");
    assert_eq!(write_answer(&sink, held).await, None, "the commit landed");
    assert_eq!(write_answer(&sink, mine).await, None, "and the branch did");
    session.close_and_wait().await;
}

/// An unasked fetch waiting in the queue yields to a write somebody asked
/// for that queued behind it (`session::write`'s `Line::next`). The commit
/// held inside git by its hook keeps both waiting until they are in line.
#[tokio::test(flavor = "multi_thread")]
async fn a_waiting_unasked_fetch_yields_to_an_asked_write_behind_it() {
    let mut origin = TestRepo::init();
    origin.commit_file("f.txt", "0\n", "root");
    let mut repo = TestRepo::init();
    repo.commit_file("root.txt", "0\n", "root");
    let url = origin.file_url();
    repo.git(&["remote", "add", "origin", &url]);
    repo.write_file("new.txt", "content\n");
    repo.git(&["add", "new.txt"]);
    let release = repo.path.join("hook-release");
    repo.write_hook("pre-commit", &barrier_hook(&release));

    let (sink, session) = opened(&repo).await;
    // An hour, so only the hand-stepped tick fires.
    session.set_auto_fetch(Some(std::time::Duration::from_secs(3600)));
    let held = session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "held by the hook".into(),
            options: CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit was accepted");
    let ticker = session.auto_fetch_ticker().expect("auto fetch is on");
    assert!(
        bounded("the fetch tick", ticker.tick()).await,
        "the running timer took the tick"
    );
    let branch = session
        .submit(NameWrite::CreateBranch {
            name: "topic".into(),
            start_point: None,
            switch_to: false,
        })
        .map(|asked| asked.id)
        .expect("the branch was accepted");

    std::fs::write(&release, b"go").expect("the hook is released");
    assert_eq!(write_answer(&sink, held).await, None, "the commit landed");
    assert_eq!(write_answer(&sink, branch).await, None, "the branch landed");
    assert_eq!(write_result(&sink, OperationKind::AutoFetch).await, None);
    let finished = |kind: OperationKind| {
        sink.events
            .lock()
            .unwrap()
            .iter()
            .position(
                |e| matches!(e, SessionEvent::WriteFinished { kind: got, .. } if *got == kind),
            )
            .expect("the write finished")
    };
    assert!(
        finished(OperationKind::Branch) < finished(OperationKind::AutoFetch),
        "the branch asked for after the fetch was served first"
    );
    session.close_and_wait().await;
}

/// Taking the branch back a commit runs as a queued write of its own,
/// under the name the page keys its follow-up off: a reset rewrites the
/// working tree the diff on screen was read from.
#[tokio::test(flavor = "multi_thread")]
async fn a_reset_moves_the_branch_through_the_write_queue() {
    let mut repo = TestRepo::init();
    let root = repo.commit_file_id("f.txt", "0\n", "root");
    repo.commit_file("f.txt", "1\n", "second");

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::Reset {
            head: repo.head_seen(),
            at: oid(&root),
            mode: platitude_core::branch::ResetMode::Mixed,
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Reset).await, None);

    assert_eq!(repo.git(&["rev-parse", "HEAD"]), root);
    assert_eq!(
        repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]),
        "main",
        "the branch moved, not just HEAD"
    );
    session.close_and_wait().await;
}

/// A push queued behind a switch sends the branch its press named, not the
/// one HEAD stands on as it runs (`RemoteWrite::Push`, decided as pressed):
/// the far side gets `main`'s commit and no `side`.
#[tokio::test(flavor = "multi_thread")]
async fn a_push_queued_behind_a_switch_sends_the_branch_its_press_named() {
    let (mut bare, mut work) = crate::support::remote::origin_and_clone();
    work.git(&["branch", "side"]);
    let pressed = work.commit_file_id("main.txt", "1\n", "on main");
    let (sink, session) = opened(&work).await;
    let spec = crate::support::push::toolbar_spec_from(&sink, 0, "main", PushForce::None)
        .await
        .expect("a destination");
    let switch = session
        .submit(TreeWrite::Checkout {
            target: CheckoutTarget::Branch {
                name: "side".into(),
            },
        })
        .map(|asked| asked.id)
        .expect("the switch is accepted");
    let push = session
        .submit(RemoteWrite::Push { spec })
        .map(|asked| asked.id)
        .expect("the push is accepted");
    assert_eq!(write_answer(&sink, switch).await, None);
    assert_eq!(write_answer(&sink, push).await, None);
    assert_eq!(work.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "side");
    assert_eq!(bare.git(&["rev-parse", "refs/heads/main"]), pressed);
    assert!(
        bare.git(&["for-each-ref", "refs/heads/side"]).is_empty(),
        "the branch HEAD went to stays here"
    );
    session.close_and_wait().await;
}

/// The report kind the write accepted under `id` was refused with.
async fn refused_as(
    sink: &crate::support::session::CaptureSink,
    id: platitude_core::OperationId,
) -> Option<ReportKind> {
    sink.wait_for("the write's own answer", |evs| {
        evs.iter().find_map(|e| match e {
            SessionEvent::WriteFinished {
                id: got, report, ..
            } if *got == id => Some(report.as_ref().map(|report| report.kind)),
            _ => None,
        })
    })
    .await
}

/// A merge pressed on `main` and queued behind a switch to `side` acts on
/// the branch it was pressed on or on nothing (`HeadSeen`): refused before
/// git runs it, `side` where it was and no merge standing.
#[tokio::test(flavor = "multi_thread")]
async fn a_merge_queued_behind_a_switch_is_refused_with_nothing_touched() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "0\n", "root");
    repo.git(&["branch", "side"]);
    repo.git(&["switch", "-q", "-c", "topic"]);
    repo.commit_file("t.txt", "t\n", "on topic");
    repo.git(&["switch", "-q", "main"]);
    let side = repo.git(&["rev-parse", "side"]);
    let seen = repo.head_seen();
    let (sink, session) = opened(&repo).await;
    let switch = session
        .submit(TreeWrite::Checkout {
            target: CheckoutTarget::Branch {
                name: "side".into(),
            },
        })
        .map(|asked| asked.id)
        .expect("the switch is accepted");
    let merge = session
        .submit(HistoryWrite::Merge {
            on: branch_row(&mut repo, "topic"),
            options: MergeOptions::default(),
            head: seen,
        })
        .map(|asked| asked.id)
        .expect("the merge is accepted");
    assert_eq!(write_answer(&sink, switch).await, None);
    assert_eq!(refused_as(&sink, merge).await, Some(ReportKind::HeadLeft));
    assert_eq!(
        repo.git(&["rev-parse", "side"]),
        side,
        "nothing merged into side"
    );
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "side");
    assert!(!repo.path.join(".git/MERGE_HEAD").exists());
    session.close_and_wait().await;
}

/// A reset holds to the commit its press weighed: queued behind a commit
/// on the same branch it is refused, and the commit stays; a merge queued
/// behind the same commit still goes into the branch it was pressed on.
#[tokio::test(flavor = "multi_thread")]
async fn a_reset_queued_behind_a_commit_is_refused_and_a_merge_is_not() {
    let mut repo = TestRepo::init();
    let root = repo.commit_file_id("a.txt", "0\n", "root");
    repo.git(&["switch", "-q", "-c", "topic"]);
    repo.commit_file("t.txt", "t\n", "on topic");
    repo.git(&["switch", "-q", "main"]);
    repo.commit_file("b.txt", "1\n", "one");
    repo.write_file("c.txt", "2\n");
    repo.git(&["add", "c.txt"]);
    let seen = repo.head_seen();
    let (sink, session) = opened(&repo).await;
    let commit = session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "two".into(),
            options: CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit is accepted");
    let reset = session
        .submit(TreeWrite::Reset {
            at: oid(&root),
            mode: ResetMode::Hard,
            head: seen.clone(),
        })
        .map(|asked| asked.id)
        .expect("the reset is accepted");
    let merge = session
        .submit(HistoryWrite::Merge {
            on: branch_row(&mut repo, "topic"),
            options: MergeOptions::default(),
            head: seen,
        })
        .map(|asked| asked.id)
        .expect("the merge is accepted");
    assert_eq!(write_answer(&sink, commit).await, None);
    assert_eq!(refused_as(&sink, reset).await, Some(ReportKind::HeadMoved));
    assert_eq!(write_answer(&sink, merge).await, None);
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s", "HEAD^1"]),
        "two",
        "the commit stayed"
    );
    session.close_and_wait().await;
}

/// A push goes where its press saw it go: decided off the keys the status
/// read (`HeadPush::spec`), it sends there whatever the keys say by its
/// turn — `main` measured against `origin/other` from a terminal after
/// the press lands on `origin/main`, under the footprint it was accepted
/// with. The next status reads the move, and a press then goes there.
#[tokio::test(flavor = "multi_thread")]
async fn a_push_goes_where_its_press_saw_it_go() {
    let (mut bare, mut work) = crate::support::remote::origin_and_clone();
    work.git(&["config", "branch.main.remote", "origin"]);
    work.git(&["config", "branch.main.merge", "refs/heads/main"]);
    let pressed = work.commit_file_id("main.txt", "1\n", "on main");
    let (sink, session) = opened(&work).await;
    let spec = crate::support::push::toolbar_spec_from(&sink, 0, "main", PushForce::None)
        .await
        .expect("a destination");
    work.git(&["config", "branch.main.merge", "refs/heads/other"]);
    let accepted = session
        .submit(RemoteWrite::Push { spec })
        .expect("the push is accepted");
    let tracking =
        |short: &str| Reliance::nothing().on(Scope::Tracking(TrackingRef::listed(short)));
    assert!(accepted.footprint.meets(&tracking("origin/main")));
    assert!(!accepted.footprint.meets(&tracking("origin/other")));
    assert_eq!(write_answer(&sink, accepted.id).await, None);
    crate::support::session::write_settled(&sink, accepted.id).await;
    assert_eq!(bare.git(&["rev-parse", "main"]).trim(), pressed.trim());
    assert!(
        !bare.git_ok(&["rev-parse", "--verify", "--quiet", "refs/heads/other"]),
        "nothing sent where the press did not see it go"
    );
    let from = sink.events.lock().unwrap().len();
    crate::support::session::poll_landed(&session).await;
    let next = crate::support::push::toolbar_spec_from(&sink, from, "main", PushForce::None)
        .await
        .expect("a destination");
    assert_eq!(next.target.branch, "other", "the next press goes there");
    session.close_and_wait().await;
}

/// Left out of the pre-merge run: single writes whose only claim beyond
/// the queue is what git does behind a fixed command line. The order is
/// held by `operations` and the close above, the `switch --create` command
/// line by `branch::tests`. Run by the full gate (`-- --ignored ::periodic::`).
mod periodic {
    use super::*;

    /// The full local round trip through the session: stage, commit, branch,
    /// in that order — any other order produces a different repository.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "duplicates operations::a_write_that_joins_no_burst_starts_once_the_one_in_front_is_settled: not worth the pre-merge run"]
    async fn stage_commit_and_branch_through_the_session() {
        let mut repo = TestRepo::init();
        repo.commit_file("root.txt", "0\n", "root");
        repo.write_file("new.txt", "content\n");

        let (sink, session) = opened(&repo).await;

        session
            .submit(TreeWrite::StagePaths {
                paths: vec!["new.txt".into()],
            })
            .expect("accepted");
        session
            .submit(TreeWrite::Commit {
                head: crate::support::seen::head(&session),
                stop: platitude_core::integrate::StopSeen::default(),
                message: "add new file".into(),
                options: CommitOptions::default(),
            })
            .expect("accepted");
        session
            .submit(NameWrite::CreateBranch {
                name: "feature".into(),
                start_point: None,
                switch_to: true,
            })
            .expect("accepted");

        let done = sink
            .wait_for("three writes finished", |evs| {
                let done: Vec<(OperationKind, Option<String>)> = evs
                    .iter()
                    .filter_map(|e| match e {
                        SessionEvent::WriteFinished { kind, error, .. } => {
                            Some((*kind, error.clone()))
                        }
                        _ => None,
                    })
                    .collect();
                (done.len() == 3).then_some(done)
            })
            .await;
        assert!(
            done.iter().all(|(_, error)| error.is_none()),
            "all succeeded: {done:?}"
        );
        assert_eq!(
            done.iter().map(|(kind, _)| *kind).collect::<Vec<_>>(),
            vec![
                OperationKind::Stage,
                OperationKind::Commit,
                OperationKind::Branch
            ],
            "they ran in the order they were asked for"
        );

        assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "add new file");
        assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), "feature");
        session.close_and_wait().await;
    }
}
