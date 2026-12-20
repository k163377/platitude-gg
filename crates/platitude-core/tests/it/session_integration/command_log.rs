//! The command log holds what the user asked for, and not the background.

use crate::support::TestRepo;
use crate::support::session::{opened, scenario};
use crate::support::wait::bounded;
use platitude_core::integrate::StopSeen;
use platitude_core::session::{FollowUp, TreeWrite};
use platitude_core::session::{Recording, SessionEvent};

#[tokio::test(flavor = "multi_thread")]
async fn the_command_log_holds_what_the_user_asked_for() {
    let (repo, _head) = scenario();
    let (sink, session) = opened(&repo).await;
    sink.opened_graph(&session, 5).await;
    assert_eq!(
        sink.count(|e| matches!(e, SessionEvent::CommandStarted { .. })),
        0,
        "opening reads a dozen times over; none of it is the user's doing"
    );

    let stop = StopSeen::default();
    session
        .submit(TreeWrite::StageAll { stop })
        .expect("accepted");
    let id = sink
        .wait_for("the staging command", |evs| {
            evs.iter().find_map(|e| match e {
                SessionEvent::CommandStarted { id, display, .. } if display.contains(" add ") => {
                    Some(*id)
                }
                _ => None,
            })
        })
        .await;
    let (end, full) = sink
        .wait_for("its end", |evs| {
            let full = evs.iter().find_map(|e| match e {
                SessionEvent::CommandStarted { id: got, full, .. } if *got == id => {
                    Some(full.clone())
                }
                _ => None,
            })?;
            evs.iter().find_map(|e| match e {
                SessionEvent::CommandFinished { id: got, end, .. } if *got == id => {
                    Some((*end, full.clone()))
                }
                _ => None,
            })
        })
        .await;
    assert_eq!(end, platitude_core::CommandEnd::Exited(0));
    assert!(
        full.contains("LC_ALL=C") && full.contains("--no-optional-locks"),
        "the copyable form carries what is always applied: {full}"
    );

    // The refresh that follows the write is the session's own doing.
    let commands = sink.count(|e| matches!(e, SessionEvent::CommandStarted { .. }));
    assert_eq!(commands, 1, "only the write itself was recorded");

    // Switched on, the reads show up too — exact on a live session, since
    // the read below is asked for (and so spawned) after the store.
    session.set_recording(Recording::WithBackground);
    session.refresh_status();
    sink.wait_for("a background read", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::CommandStarted { display, .. } if display.contains("status")))
            .then_some(())
    })
    .await;
    session.close_and_wait().await;
}

/// A read the session makes on its own that fails is told once while it goes
/// on, with its row in the log — the screen sends the reader there for git's
/// words —, and told anew once a read of its kind has answered between. The
/// polls that fail behind the first leave no row: they would bury what
/// somebody did.
///
/// `git status` refuses a `status.aheadBehind` it cannot read as a boolean,
/// and no other read asks for it.
#[tokio::test(flavor = "multi_thread")]
async fn a_read_that_goes_on_failing_is_told_once_with_its_row() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "base\n", "root");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    let polled = async || {
        bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;
    };
    // Whether each failure told of the status goes on from one told before.
    let told = || -> Vec<bool> {
        let events = sink.events.lock().unwrap();
        events
            .iter()
            .filter_map(|e| match e {
                SessionEvent::OpFailed { op, again, .. } if *op == FollowUp::Status.label() => {
                    Some(*again)
                }
                _ => None,
            })
            .collect()
    };
    // git's words under each row of the log.
    let rows = || -> Vec<String> {
        let events = sink.events.lock().unwrap();
        events
            .iter()
            .filter_map(|e| match e {
                SessionEvent::CommandFinished { message, .. } => Some(message.clone()),
                _ => None,
            })
            .collect()
    };

    repo.git(&["config", "status.aheadBehind", "bogus"]);
    polled().await;
    polled().await;
    assert_eq!(told(), [false, true]);
    let kept = rows();
    assert_eq!(kept.len(), 1, "the first alone leaves its row: {kept:?}");
    assert!(kept[0].contains("bogus"), "with git's words: {kept:?}");

    repo.git(&["config", "--unset", "status.aheadBehind"]);
    polled().await;
    repo.git(&["config", "status.aheadBehind", "bogus"]);
    polled().await;
    assert_eq!(told(), [false, true, false], "it had gone well between");
    assert_eq!(rows().len(), 2);
    session.close_and_wait().await;
}
