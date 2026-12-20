//! Asked writes given up on (`RepoSession::abandon_asked_writes`), where the
//! person chose to leave without waiting for them: the queued ones answer
//! without running, a push git is sending is cancelled, and a local write
//! git is running runs to its end. Beside it, the count of asked writes git
//! answered with a failure, which a give-up does not raise.

use crate::support::remote::{far, origin_and_clone};
use crate::support::session::{opened, write_answer, write_result};
use crate::support::{TestRepo, barrier_hook};
use platitude_core::OperationKind;
use platitude_core::commit::CommitOptions;
use platitude_core::remote::{PushForce, PushSpec};
use platitude_core::session::SessionEvent;
use platitude_core::session::{NameWrite, RemoteWrite, TreeWrite};

/// A push of `branch` to origin's branch of the same name.
fn push_of(branch: &str) -> RemoteWrite {
    RemoteWrite::Push {
        spec: PushSpec {
            target: far("origin", branch),
            lands: far("origin", branch).tracking_ref(),
            local: format!("refs/heads/{branch}"),
            set_upstream: false,
            force: PushForce::None,
        },
    }
}

/// Waits until git is running the first write of `kind`.
async fn started(sink: &crate::support::session::CaptureSink, kind: OperationKind) {
    sink.wait_for(kind.label(), |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::WriteStarted { kind: got, .. } if *got == kind))
            .then_some(())
    })
    .await;
}

/// Given up on while a commit is held in its hook: the commit git is running
/// lands — stopped part way it would leave the index locked —, the push and
/// the branch queued behind it answer as cancelled without running, and the
/// count the gates read drains. A write asked afterwards runs as asked.
#[tokio::test(flavor = "multi_thread")]
async fn a_give_up_drops_the_queue_and_lets_the_running_local_write_land() {
    let (mut bare, mut work) = origin_and_clone();
    work.git(&["branch", "sent"]);
    work.write_file("new.txt", "content\n");
    work.git(&["add", "new.txt"]);
    let release = work.path.join("hook-release");
    work.write_hook("pre-commit", &barrier_hook(&release));

    let (sink, session) = opened(&work).await;
    let commit = session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "held in its hook".into(),
            options: CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit is accepted");
    started(&sink, OperationKind::Commit).await;
    let push = session
        .submit(push_of("sent"))
        .map(|asked| asked.id)
        .expect("the push is accepted");
    let branch = session
        .submit(NameWrite::CreateBranch {
            name: "queued-behind".into(),
            start_point: None,
            switch_to: false,
        })
        .map(|asked| asked.id)
        .expect("the branch is accepted");
    assert_eq!(session.asked_writes_pending(), 3, "all three are counted");

    session.abandon_asked_writes();
    std::fs::write(&release, b"go").expect("release the hook");

    assert_eq!(write_answer(&sink, commit).await, None, "the commit landed");
    let pushed = write_answer(&sink, push).await.unwrap_or_default();
    assert!(pushed.contains("cancelled"), "the push never ran: {pushed}");
    let made = write_answer(&sink, branch).await.unwrap_or_default();
    assert!(made.contains("cancelled"), "the branch never ran: {made}");
    assert_eq!(work.git(&["log", "-1", "--format=%s"]), "held in its hook");
    assert!(
        !work.git_ok(&[
            "rev-parse",
            "--verify",
            "--quiet",
            "refs/heads/queued-behind"
        ]),
        "the queued branch was not made"
    );
    assert!(
        !bare.git_ok(&["rev-parse", "--verify", "--quiet", "refs/heads/sent"]),
        "the queued push sent nothing"
    );
    assert_eq!(session.asked_writes_pending(), 0, "the count drained");
    assert_eq!(session.asked_writes_failed(), 0, "a give-up is no failure");

    let after = session
        .submit(NameWrite::CreateBranch {
            name: "asked-after".into(),
            start_point: None,
            switch_to: false,
        })
        .map(|asked| asked.id)
        .expect("a write asked after the give-up is accepted");
    assert_eq!(write_answer(&sink, after).await, None, "and it runs");
    session.close_and_wait().await;
}

/// A push git is sending when the give-up comes is cancelled: held in its
/// pre-push hook, it ends cancelled and the remote has nothing of it.
#[tokio::test(flavor = "multi_thread")]
async fn a_give_up_cancels_the_push_git_is_sending() {
    let (mut bare, mut work) = origin_and_clone();
    work.git(&["branch", "sent"]);
    let release = work.path.join("hook-release");
    work.write_hook("pre-push", &barrier_hook(&release));

    let (sink, session) = opened(&work).await;
    session
        .submit(push_of("sent"))
        .map(|asked| asked.id)
        .expect("the push is accepted");
    started(&sink, OperationKind::Push).await;

    session.abandon_asked_writes();
    let pushed = write_result(&sink, OperationKind::Push)
        .await
        .unwrap_or_default();
    // Let the hook the cancelled push left behind go.
    std::fs::write(&release, b"go").expect("release the hook");
    assert!(
        pushed.contains("cancelled"),
        "the push was stopped: {pushed}"
    );
    assert!(
        !bare.git_ok(&["rev-parse", "--verify", "--quiet", "refs/heads/sent"]),
        "the remote has nothing of it"
    );
    assert_eq!(session.asked_writes_pending(), 0, "the count drained");
    assert_eq!(session.asked_writes_failed(), 0, "a give-up is no failure");
    session.close_and_wait().await;
}

/// An asked write git turns down is counted as failed: once git answered
/// it, nothing is pending and the failure is counted. That the failure is
/// counted first, so a gate finding nothing pending finds it too, is
/// `run_write`'s order, which this does not watch.
#[tokio::test(flavor = "multi_thread")]
async fn an_asked_write_git_turns_down_is_counted_as_failed() {
    let mut repo = TestRepo::init();
    repo.commit_file("root.txt", "0\n", "root");
    repo.git(&["branch", "taken"]);

    let (sink, session) = opened(&repo).await;
    assert_eq!(session.asked_writes_failed(), 0);
    let made = session
        .submit(NameWrite::CreateBranch {
            name: "taken".into(),
            start_point: None,
            switch_to: false,
        })
        .map(|asked| asked.id)
        .expect("the branch is accepted");
    assert!(
        write_answer(&sink, made).await.is_some(),
        "git turned the name down"
    );
    assert_eq!(session.asked_writes_pending(), 0);
    assert_eq!(session.asked_writes_failed(), 1, "and it is counted");
    session.close_and_wait().await;
}
