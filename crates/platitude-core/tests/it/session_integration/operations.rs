//! One id from the press to the last publish: everything a write says
//! carries the id the queue handed back on accepting it
//! (`platitude_core::operation`).

use std::sync::Arc;

use crate::support::session::{
    CaptureSink, PassDoors, TestSession, open_with_doors, opened, poll_landed, write_answer,
    write_settled,
};
use crate::support::wait::bounded;
use crate::support::{TestRepo, oid};
use platitude_core::commit::CommitOptions;
use platitude_core::session::{FollowUp, PassStep, RepoSession, SessionEvent};
use platitude_core::session::{HistoryWrite, NameWrite, StashWrite, TreeWrite};
use platitude_core::{OperationId, OperationKind};

/// A clean tree with one entry on the stash: a change to `f.txt`.
fn holding_one_stash() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "base\n", "root");
    repo.write_file("f.txt", "changed\n");
    repo.git(&["stash", "push", "-m", "held"]);
    repo
}

/// Two entries on the stash, each a change to `f.txt`: `first` older
/// (`stash@{1}`), `second` on top (`stash@{0}`).
fn holding_two_stashes() -> TestRepo {
    let mut repo = holding_one_stash();
    repo.write_file("f.txt", "second\n");
    repo.git(&["stash", "push", "-m", "second"]);
    repo
}

/// Where the first event `wanted` accepts stands.
fn index_of(events: &[SessionEvent], wanted: impl Fn(&SessionEvent) -> bool) -> usize {
    events
        .iter()
        .position(wanted)
        .expect("the session sent the event")
}

/// Every write event about `id`, in the order the session sent them.
fn lifecycle_of(events: &[SessionEvent], id: OperationId) -> Vec<&'static str> {
    events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::WriteStarted { id: got, .. } if *got == id => Some("started"),
            SessionEvent::WriteStopped { id: got, .. } if *got == id => Some("stopped"),
            SessionEvent::WriteFinished { id: got, .. } if *got == id => Some("finished"),
            SessionEvent::WriteSettled { id: got, .. } if *got == id => Some("settled"),
            _ => None,
        })
        .collect()
}

/// An apply pressed just before a pop of the same entry: both answer under
/// the same kind, the apply lands on a conflict and the pop is refused over
/// it, before git runs. Only the id tells the answers apart.
#[tokio::test(flavor = "multi_thread")]
async fn a_pop_behind_an_apply_answers_under_its_own_id() {
    let mut repo = holding_one_stash();
    repo.commit_file("f.txt", "moved on\n", "moved on");
    let (sink, session) = opened(&repo).await;

    let apply = session
        .submit(StashWrite::Apply {
            oid: oid(&repo.git(&["rev-parse", "stash@{0}"])),
        })
        .map(|asked| asked.id)
        .expect("the session is open");
    let pop = session
        .submit(StashWrite::Pop {
            oid: oid(&repo.git(&["rev-parse", "stash@{0}"])),
        })
        .map(|asked| asked.id)
        .expect("the session is open");
    assert_ne!(apply, pop, "two presses, two ids");

    assert_eq!(write_answer(&sink, apply).await, None, "the apply landed");
    let refusal = write_answer(&sink, pop).await.expect("the pop was refused");
    assert!(
        refusal.contains("unmerged paths here: f.txt"),
        "the pop's own reason travels under its id: {refusal}"
    );
    assert!(
        write_settled(&sink, pop).await.is_empty(),
        "every read behind the pop landed"
    );

    {
        let events = sink.events.lock().unwrap();
        let kinds: Vec<OperationKind> = events
            .iter()
            .filter_map(|e| match e {
                SessionEvent::WriteFinished { kind, .. } => Some(*kind),
                _ => None,
            })
            .collect();
        assert_eq!(
            kinds,
            [OperationKind::Stash, OperationKind::Stash],
            "the kind alone could not have told the two answers apart"
        );
    }
    assert_eq!(
        repo.git(&["stash", "list"]).lines().count(),
        1,
        "the refused pop kept the entry"
    );
    session.close_and_wait().await;
}

/// Under each id: start, git's answer, then the settling of the reads it
/// invalidated (the stash listing included) — and the queue takes the next
/// write only once the one in front is settled, a stash being a write that
/// joins no burst (`OperationKind::joins_a_burst`).
#[tokio::test(flavor = "multi_thread")]
async fn a_write_that_joins_no_burst_starts_once_the_one_in_front_is_settled() {
    let mut repo = holding_one_stash();
    let (sink, session) = opened(&repo).await;

    let apply = session
        .submit(StashWrite::Apply {
            oid: oid(&repo.git(&["rev-parse", "stash@{0}"])),
        })
        .map(|asked| asked.id)
        .expect("the session is open");
    let pop = session
        .submit(StashWrite::Pop {
            oid: oid(&repo.git(&["rev-parse", "stash@{0}"])),
        })
        .map(|asked| asked.id)
        .expect("the session is open");
    assert!(
        write_settled(&sink, pop).await.is_empty(),
        "every read behind the pop landed"
    );

    {
        let events = sink.events.lock().unwrap();
        assert_eq!(
            lifecycle_of(&events, apply),
            ["started", "finished", "settled"]
        );
        assert_eq!(
            lifecycle_of(&events, pop),
            ["started", "finished", "settled"]
        );

        let apply_settled = index_of(
            &events,
            |e| matches!(e, SessionEvent::WriteSettled { id, .. } if *id == apply),
        );
        let pop_started = index_of(
            &events,
            |e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == pop),
        );
        assert!(
            apply_settled < pop_started,
            "a stash waits for the settled boundary of the write in front"
        );

        let pop_finished = index_of(
            &events,
            |e| matches!(e, SessionEvent::WriteFinished { id, .. } if *id == pop),
        );
        let pop_settled = index_of(
            &events,
            |e| matches!(e, SessionEvent::WriteSettled { id, .. } if *id == pop),
        );
        assert!(
            events[pop_finished..pop_settled]
                .iter()
                .any(|e| matches!(e, SessionEvent::StashesLoaded { .. })),
            "the stash listing is one of the reads the settling waits for"
        );
    }
    session.close_and_wait().await;
}

/// A pop is several commands (status reads around the pop itself), and
/// each stands in the log under the pop's id.
///
/// The last assertion is the one the window is built on
/// (rules/core.md「`Asked` は書き込みの中にしか無い」): a command run under no
/// write would be a failure nothing on screen answers for.
#[tokio::test(flavor = "multi_thread")]
async fn every_command_of_a_compound_write_carries_its_id() {
    let mut repo = holding_one_stash();
    let (sink, session) = opened(&repo).await;

    let apply = session
        .submit(StashWrite::Apply {
            oid: oid(&repo.git(&["rev-parse", "stash@{0}"])),
        })
        .map(|asked| asked.id)
        .expect("the session is open");
    let pop = session
        .submit(StashWrite::Pop {
            oid: oid(&repo.git(&["rev-parse", "stash@{0}"])),
        })
        .map(|asked| asked.id)
        .expect("the session is open");
    assert!(
        write_settled(&sink, pop).await.is_empty(),
        "every read behind the pop landed"
    );

    {
        let events = sink.events.lock().unwrap();
        let pop_started = index_of(
            &events,
            |e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == pop),
        );
        let pop_finished = index_of(
            &events,
            |e| matches!(e, SessionEvent::WriteFinished { id, .. } if *id == pop),
        );
        let under_the_pop: Vec<Option<OperationId>> = events[pop_started..pop_finished]
            .iter()
            .filter_map(|e| match e {
                SessionEvent::CommandStarted { operation, .. } => Some(*operation),
                _ => None,
            })
            .collect();
        assert!(
            under_the_pop.len() >= 2,
            "a pop is at least the status read and the pop: {under_the_pop:?}"
        );
        assert!(
            under_the_pop.iter().all(|op| *op == Some(pop)),
            "every command between the pop's boundaries is the pop's: {under_the_pop:?}"
        );
        let under = |id: OperationId| {
            events
                .iter()
                .filter(|e| {
                    matches!(e, SessionEvent::CommandStarted { operation, .. } if *operation == Some(id))
                })
                .count()
        };
        assert!(under(apply) >= 2, "the apply is several commands too");
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(
                    e,
                    SessionEvent::CommandStarted {
                        operation: None,
                        ..
                    }
                ))
                .count(),
            0,
            "nothing in the log ran under no write"
        );
    }
    session.close_and_wait().await;
}

/// A detached worktree made in a terminal reaches the graph only
/// through the walk the worktree listing asks for, and the write whose
/// listing found it is not settled until that walk answers. The walk is
/// parked from inside (`PassDoors`), so "not settled" is read off a pass
/// provably still out.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_write_is_not_settled_until_the_reads_its_listings_asked_for_have_landed() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "base\n", "root");
    let (sink, session, doors) = open_with_doors(&repo);
    sink.opened_graph(&session, 1).await;

    // Taken outside the window, with a commit of its own: no ref moves,
    // and the commit is in the graph only if the listing's walk names it.
    let elsewhere = crate::support::temp::dir();
    let spike = elsewhere.path().join("spike");
    repo.git(&["worktree", "add", "--detach", &spike.to_string_lossy()]);
    std::fs::write(spike.join("idea.txt"), "an idea\n").expect("write the spike's file");
    repo.git_in(&spike, &["add", "idea.txt"]);
    repo.git_in(&spike, &["commit", "-m", "spike: try the idea"]);

    // Parks the next off-screen pass on its own task, taking its worker —
    // hence `worker_threads = 2`.
    let (parked, at_the_door) = tokio::sync::oneshot::channel();
    let (release, held) = std::sync::mpsc::channel::<()>();
    doors.run_inside_next_pass(PassStep::Swapping, move || {
        parked
            .send(())
            .expect("the test is waiting to hear the pass parked");
        held.recv().expect("the test lets the pass go");
    });

    // A write that moves nothing the graph draws — `merge.tool`, read
    // again with both listings (`AfterWrite::Snapshots`): the tree and the
    // refs read the same, so the only walk behind it is the listing's.
    let id = session
        .submit(HistoryWrite::SetMergeTool {
            tool: "vimdiff".to_string(),
        })
        .map(|asked| asked.id)
        .expect("the session is open");
    bounded("the listing's walk reached the door", at_the_door)
        .await
        .expect("the pass reached the door");
    {
        let events = sink.events.lock().unwrap();
        let answered = index_of(
            &events,
            |e| matches!(e, SessionEvent::WriteFinished { id: got, .. } if *got == id),
        );
        assert!(
            events[answered..]
                .iter()
                .any(|e| matches!(e, SessionEvent::WorktreesLoaded { .. })),
            "the listing has published behind the answer"
        );
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, SessionEvent::WriteSettled { id: got, .. } if *got == id))
                .count(),
            0,
            "not settled while the walk the listing asked for is still out"
        );
    }
    release.send(()).expect("the pass is waiting");
    assert!(
        write_settled(&sink, id).await.is_empty(),
        "settled once the walk landed, with every read landed"
    );
    session.close_and_wait().await;
}

/// The settling names the failed read under the write's id, where the
/// failure itself (`OpFailed`) carries none.
#[tokio::test(flavor = "multi_thread")]
async fn a_read_that_failed_is_named_under_the_writes_own_id() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "base\n", "root");
    repo.write_file("f.txt", "changed\n");
    repo.git(&["add", "f.txt"]);
    let (sink, session, doors) = open_with_doors(&repo);
    // The root and the worktree row.
    sink.opened_graph(&session, 2).await;

    doors.fail_every_pass(PassStep::Swapping);
    let id = session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "record it".into(),
            options: CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the session is open");
    assert_eq!(
        write_answer(&sink, id).await,
        None,
        "git recorded the commit"
    );
    assert_eq!(
        write_settled(&sink, id).await,
        [FollowUp::Graph],
        "the rebuild the commit asked for did not land, and the write says so by id"
    );
    assert!(
        sink.count(|e| matches!(e, SessionEvent::OpFailed { op: "log", .. })) >= 1,
        "the failure itself still reaches the error surface"
    );
    session.close_and_wait().await;
}

/// A stage whose status read failed is not settled: no status on screen
/// looked after it, so a page holding it out until its settle keeps holding.
/// The writes behind it go on; the next poll whose reads all land settles
/// it, behind the status that looked past its fence.
///
/// `git status` refuses a `status.aheadBehind` it cannot read as a boolean;
/// `git add` reads none of it.
#[tokio::test(flavor = "multi_thread")]
async fn a_stage_whose_status_failed_settles_at_the_next_read_that_lands() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "base\n", "root");
    repo.commit_file("g.txt", "base\n", "second");
    repo.write_file("f.txt", "changed\n");
    repo.write_file("g.txt", "changed\n");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    repo.git(&["config", "status.aheadBehind", "bogus"]);

    let stage = |path: &str| {
        session
            .submit(TreeWrite::StagePaths {
                paths: vec![path.to_string()],
            })
            .map(|asked| asked.id)
            .expect("the session is open")
    };
    let id = stage("f.txt");
    assert_eq!(write_answer(&sink, id).await, None, "git staged the file");
    sink.wait_for("the status behind the stage failed", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::OpFailed { op, .. } if *op == FollowUp::Status.label()))
            .then_some(())
    })
    .await;
    repo.git(&["config", "--unset", "status.aheadBehind"]);
    // Asked once the stage's reads are under way, so served after them.
    let next = stage("g.txt");
    assert_eq!(
        write_settled(&sink, next).await,
        [],
        "every read behind it landed"
    );
    let settled = |events: &[SessionEvent]| {
        events
            .iter()
            .position(|e| matches!(e, SessionEvent::WriteSettled { id: got, .. } if *got == id))
    };
    // Judged outside the events lock, which a panic would poison.
    let early = settled(&sink.events.lock().unwrap());
    assert_eq!(
        early, None,
        "nothing that landed has looked after the stage"
    );

    poll_landed(&session).await;
    assert_eq!(
        write_settled(&sink, id).await,
        [],
        "settled at the read that landed"
    );
    let (said, spoken) = {
        let events = sink.events.lock().unwrap();
        let fence = events.iter().find_map(|e| match e {
            SessionEvent::WriteFinished {
                id: got,
                reads_from,
                ..
            } if *got == id => Some(*reads_from),
            _ => None,
        });
        let spoken = events.iter().position(|e| {
            matches!(e, SessionEvent::StatusLoaded { looked, .. } if fence.is_some_and(|fence| *looked >= fence))
        });
        (settled(&events), spoken)
    };
    assert!(
        spoken.zip(said).is_some_and(|(spoken, said)| spoken < said),
        "the status past the fence goes out first: {spoken:?} / {said:?}"
    );
    assert_eq!(
        repo.git(&["diff", "--cached", "--name-only"]),
        "f.txt\ng.txt"
    );
    session.close_and_wait().await;
}

/// One commit and a staged change, opened with the doors into its passes
/// and the opening's passes over — so the next pass at a door is the
/// write's. A commit then moves both tree and ref, so its rebuild really
/// changes the graph.
async fn staged_with_doors() -> (TestRepo, Arc<CaptureSink>, TestSession, Arc<PassDoors>) {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "base\n", "root");
    repo.write_file("f.txt", "changed\n");
    repo.git(&["add", "f.txt"]);
    let (sink, session, doors) = open_with_doors(&repo);
    // The root and the worktree row.
    sink.opened_graph(&session, 2).await;
    (repo, sink, session, doors)
}

/// Leaves a hook on the next graph pass to reach `at` that takes the stream
/// over from inside it, on that pass's own task — so the pass displaced is
/// exactly the one running. `take_over` asks for the newer graph, and
/// whatever it leaves at the doors is left before the ask.
pub(super) fn taken_over_from_inside(
    doors: &Arc<PassDoors>,
    session: &Arc<RepoSession>,
    at: PassStep,
    take_over: impl FnOnce(&Arc<PassDoors>, &Arc<RepoSession>) + Send + 'static,
) {
    // Weak: the session holds the doors and the doors this hook, so a
    // strong handle would be a cycle nothing drops.
    let doors_later = Arc::downgrade(doors);
    let session_later = Arc::downgrade(session);
    doors.run_inside_next_pass(at, move || {
        if let (Some(doors), Some(session)) = (doors_later.upgrade(), session_later.upgrade()) {
            take_over(&doors, &session);
        }
    });
}

/// A rebuild another ask took over is not an answer: the write is not
/// settled until the one that took over has answered for the graph.
///
/// The replacement is parked until the test releases it, so its picture
/// cannot exist before the release. Read off the recorded order: a look
/// taken while it is parked races the settling's reads
/// (rules/core.md「「もう起きない」は完了後の件数・状態で証明する」).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_write_waits_for_the_rebuild_that_took_its_own_over() {
    let (_repo, sink, session, doors) = staged_with_doors().await;
    let (reached, at_the_door) = tokio::sync::oneshot::channel();
    let (release, held) = std::sync::mpsc::channel::<()>();
    taken_over_from_inside(
        &doors,
        &session,
        PassStep::Swapping,
        move |doors, session| {
            // Parks the replacement until the test lets it go.
            doors.run_inside_next_pass(PassStep::Swapping, move || {
                reached
                    .send(())
                    .expect("the test is waiting for the replacement");
                held.recv().expect("the test lets the replacement go");
            });
            session.refresh_log();
        },
    );

    let id = session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "record it".into(),
            options: CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the session is open");
    assert_eq!(
        write_answer(&sink, id).await,
        None,
        "git recorded the commit"
    );
    bounded("the replacement reached the door", at_the_door)
        .await
        .expect("the replacement parked");

    release.send(()).expect("the replacement is waiting");
    // Both halves are waited for before either is read, so the order
    // below is the order they happened in.
    sink.wait_for("the graph the replacement walked", |evs| {
        let answered = evs
            .iter()
            .position(|e| matches!(e, SessionEvent::WriteFinished { id: got, .. } if *got == id))?;
        evs[answered..]
            .iter()
            .any(|e| matches!(e, SessionEvent::LogReplaced { .. }))
            .then_some(())
    })
    .await;
    assert!(
        write_settled(&sink, id).await.is_empty(),
        "the replacement landed, and the write reads its answer as its own"
    );

    {
        let events = sink.events.lock().unwrap();
        // The write's own pass was taken over and published nothing, so the
        // one picture after its answer is the replacement's.
        let answered = index_of(
            &events,
            |e| matches!(e, SessionEvent::WriteFinished { id: got, .. } if *got == id),
        );
        let replaced = answered
            + index_of(&events[answered..], |e| {
                matches!(e, SessionEvent::LogReplaced { .. })
            });
        let settled = index_of(
            &events,
            |e| matches!(e, SessionEvent::WriteSettled { id: got, .. } if *got == id),
        );
        assert!(
            replaced < settled,
            "the write settled only once the parked rebuild had published, \
             which nothing before the release could have done"
        );
    }
    session.close_and_wait().await;
}

/// The request behind the write does not start until the rebuild that took
/// the write's own over has landed — a branch, which joins no burst
/// (`OperationKind::joins_a_burst`). Parked and released as above.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_queue_holds_a_write_that_joins_no_burst_until_the_replacement_has_landed() {
    let (_repo, sink, session, doors) = staged_with_doors().await;
    let (reached, at_the_door) = tokio::sync::oneshot::channel();
    let (release, held) = std::sync::mpsc::channel::<()>();
    taken_over_from_inside(
        &doors,
        &session,
        PassStep::Swapping,
        move |doors, session| {
            doors.run_inside_next_pass(PassStep::Swapping, move || {
                reached
                    .send(())
                    .expect("the test is waiting for the replacement");
                held.recv().expect("the test lets the replacement go");
            });
            session.refresh_log();
        },
    );

    let id = session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "record it".into(),
            options: CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the session is open");
    // Queued behind the commit, before anything of the commit's has
    // settled: what the queue has to hold.
    let behind = session
        .submit(NameWrite::CreateBranch {
            name: "behind".into(),
            start_point: None,
            switch_to: false,
        })
        .map(|asked| asked.id)
        .expect("the session is open");
    assert_eq!(
        write_answer(&sink, id).await,
        None,
        "git recorded the commit"
    );
    bounded("the replacement reached the door", at_the_door)
        .await
        .expect("the replacement parked");

    release.send(()).expect("the replacement is waiting");
    assert!(
        write_settled(&sink, id).await.is_empty(),
        "the replacement landed, and that is the commit's answer"
    );
    assert_eq!(
        write_answer(&sink, behind).await,
        None,
        "and the write behind it ran once it could"
    );

    {
        let events = sink.events.lock().unwrap();
        let answered = index_of(
            &events,
            |e| matches!(e, SessionEvent::WriteFinished { id: got, .. } if *got == id),
        );
        let replaced = answered
            + index_of(&events[answered..], |e| {
                matches!(e, SessionEvent::LogReplaced { .. })
            });
        let started = index_of(
            &events,
            |e| matches!(e, SessionEvent::WriteStarted { id: got, .. } if *got == behind),
        );
        assert!(
            replaced < started,
            "the queue took the next write only once the rebuild the commit \
             was waiting on had published"
        );
    }
    session.close_and_wait().await;
}

/// The settling names the replacement's failure under the write's id.
///
/// The replacement restarts the stream, so its fault (`Streaming`) is one
/// the write's own rebuild (`Swapping`) cannot walk into.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_write_whose_replacement_failed_says_the_graph_did_not_land() {
    let (_repo, sink, session, doors) = staged_with_doors().await;
    taken_over_from_inside(&doors, &session, PassStep::Swapping, |doors, session| {
        doors.fail_every_pass(PassStep::Streaming);
        session.restart_log();
    });

    let id = session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "record it".into(),
            options: CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the session is open");
    assert_eq!(
        write_answer(&sink, id).await,
        None,
        "git recorded the commit"
    );
    assert_eq!(
        write_settled(&sink, id).await,
        [FollowUp::Graph],
        "the rebuild that replaced the write's own failed, and the write says so by id"
    );
    session.close_and_wait().await;
}

/// Once the write loop has ended, a request gets no id: nothing would
/// ever answer one.
#[tokio::test(flavor = "multi_thread")]
async fn a_closed_session_accepts_nothing() {
    let mut repo = holding_one_stash();
    let entry = oid(&repo.git(&["rev-parse", "stash@{0}"]));
    let (sink, session) = opened(&repo).await;
    let drop = session
        .submit(StashWrite::Drop { oid: entry })
        .map(|asked| asked.id)
        .expect("an open session accepts");
    assert!(write_settled(&sink, drop).await.is_empty());

    session.close();
    let ended = bounded(
        "the write loop ends",
        session.take_write_join().expect("the loop's task"),
    )
    .await;
    assert!(ended.is_ok(), "the loop ended without panicking: {ended:?}");

    assert_eq!(
        session
            .submit(StashWrite::Drop { oid: entry })
            .map(|asked| asked.id),
        None,
        "nothing is accepted once the loop has ended"
    );
    assert_eq!(
        session.asked_writes_pending(),
        0,
        "and nothing was counted for the request that was not taken"
    );
    session.close_and_wait().await;
}

/// Where an entry stands is read as the write runs (`stash::place`): a drop
/// queued ahead renumbers the entry behind it, and the apply still takes the
/// entry the screen chose, by its commit — not whatever stands at its old
/// place, nor git's refusal of a place no longer there.
#[tokio::test(flavor = "multi_thread")]
async fn an_apply_queued_behind_a_drop_takes_the_entry_it_was_asked_for() {
    let mut repo = holding_two_stashes();
    let first = oid(&repo.git(&["rev-parse", "stash@{1}"]));
    let second = oid(&repo.git(&["rev-parse", "stash@{0}"]));
    let (sink, session) = opened(&repo).await;

    let drop = session
        .submit(StashWrite::Drop { oid: second })
        .map(|asked| asked.id)
        .expect("the session is open");
    let apply = session
        .submit(StashWrite::Apply { oid: first })
        .map(|asked| asked.id)
        .expect("the session is open");
    assert_eq!(write_answer(&sink, drop).await, None, "the drop landed");
    assert_eq!(
        write_answer(&sink, apply).await,
        None,
        "the apply found its entry where the drop left it"
    );
    assert_eq!(
        std::fs::read_to_string(repo.path.join("f.txt")).expect("f.txt"),
        "changed\n",
        "and brought back the first change"
    );
    assert_eq!(
        repo.git(&["stash", "list"]).lines().count(),
        1,
        "an apply keeps it"
    );
    session.close_and_wait().await;
}

/// An entry gone from the list by the time a pop, an apply or a drop of it
/// runs is refused as gone (`report::stash_gone`), never taken for whatever
/// stands at its old place: nothing is restored, and the entry below it —
/// at its old number by then — stays. The drop names its entry by time
/// (`stash::place`), so this holds of the name it would have given git too.
#[tokio::test(flavor = "multi_thread")]
async fn a_write_on_an_entry_dropped_ahead_of_it_is_refused_as_gone() {
    /// A write on the entry named by its commit.
    type OnEntry = fn(platitude_core::Oid) -> StashWrite;
    let writes: [(&str, OnEntry); 3] = [
        ("pop", |oid| StashWrite::Pop { oid }),
        ("apply", |oid| StashWrite::Apply { oid }),
        ("drop", |oid| StashWrite::Drop { oid }),
    ];
    for (what, write) in writes {
        let mut repo = holding_two_stashes();
        let first = oid(&repo.git(&["rev-parse", "stash@{1}"]));
        let second = repo.git(&["rev-parse", "stash@{0}"]);
        let (sink, session) = opened(&repo).await;

        let drop = session
            .submit(StashWrite::Drop { oid: first })
            .map(|asked| asked.id)
            .expect("the session is open");
        let asked = session
            .submit(write(first))
            .map(|asked| asked.id)
            .expect("the session is open");
        assert_eq!(write_answer(&sink, drop).await, None, "the drop landed");
        let refusal = write_answer(&sink, asked)
            .await
            .unwrap_or_else(|| panic!("the {what} was refused"));
        assert!(
            refusal.contains("no longer in the list"),
            "the {what} refused as gone: {refusal}"
        );
        assert_eq!(
            repo.git(&["stash", "list", "--format=%H"]),
            second,
            "the {what}: the entry standing at its old place stays"
        );
        assert_eq!(
            repo.git(&["status", "--porcelain"]),
            "",
            "the {what}: nothing restored"
        );
        session.close_and_wait().await;
    }
}
