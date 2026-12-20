//! Two sessions, one worktree (`session::write_order`): the order
//! their writes run in, what each may read while the other is writing,
//! and what a session closed mid-write lets go of.
//!
//! Every step is held open by a barrier (a hook, a clean filter, a parked
//! sink delivery). Where the barrier is the whole arrangement it is read
//! back too: a filter that does not hold makes a test green for the wrong
//! reason.

use std::sync::Arc;

use crate::support::graph::replay_screen;
use crate::support::remote::{far, row};
use crate::support::session::{
    CaptureSink, open_by, open_hiding, opened, pass_of, poll_landed, write_answer, write_settled,
};
use crate::support::wait::bounded;
use crate::support::{TestRepo, barrier_filter, barrier_hook, oid};
use platitude_core::hiding::{Hiding, WORKTREES};
use platitude_core::session::{NameWrite, RemoteWrite, TreeWrite};
use platitude_core::session::{RefreshOutcome, RepoSession, SessionEvent};

/// A repository with one commit, a file staged for a second, and a hook
/// that holds that second one until the answered path is written.
fn held_at_the_first_commit() -> (TestRepo, std::path::PathBuf) {
    let mut repo = TestRepo::init();
    repo.commit_file("root.txt", "0\n", "root");
    repo.write_file("new.txt", "content\n");
    repo.git(&["add", "new.txt"]);
    let release = repo.path.join("hook-release");
    repo.write_hook("pre-commit", &barrier_hook(&release));
    (repo, release)
}

/// The order a reopened tab joins is the tree's.
///
/// Both writes are outstanding at once, so only the order separates them.
/// The witness is the repository: a branch cut on the root commit would
/// say the reopened tab went first.
///
/// Also reads both ends of the quit gate: the closed session's loop is what
/// `Hub::parked_writes` holds, the pending count what `Hub::writes_settled` asks.
#[tokio::test(flavor = "multi_thread")]
async fn a_reopened_tab_writes_behind_the_close_it_found_running() {
    let (mut repo, release) = held_at_the_first_commit();
    let root = repo.git(&["rev-parse", "HEAD"]);

    let (closing_sink, closing) = opened(&repo).await;
    let commit = closing
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&closing),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "held by the hook".into(),
            options: platitude_core::commit::CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit was accepted");
    closing_sink
        .wait_for("the commit reached git", |evs| {
            evs.iter()
                .any(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == commit))
                .then_some(())
        })
        .await;

    closing.close();

    // A second session on the same index, with a queue of its own.
    let (reopened_sink, reopened) = opened(&repo).await;
    let branch = reopened
        .submit(NameWrite::CreateBranch {
            name: "after-the-close".into(),
            start_point: None,
            switch_to: false,
        })
        .map(|asked| asked.id)
        .expect("the branch was accepted");

    // Only now may the commit finish.
    std::fs::write(&release, b"go").expect("release the hook");

    assert_eq!(
        write_answer(&closing_sink, commit).await,
        None,
        "the commit the close let run on landed"
    );
    assert_eq!(
        write_answer(&reopened_sink, branch).await,
        None,
        "and so did the branch the reopened tab asked for"
    );

    let head = repo.git(&["rev-parse", "HEAD"]);
    assert_ne!(head, root, "the commit moved HEAD");
    assert_eq!(
        repo.git(&["rev-parse", "refs/heads/after-the-close"]),
        head,
        "the reopened tab's branch was cut from the commit the closed one made, \
         so it ran behind it"
    );

    write_settled(&reopened_sink, branch).await;
    reopened.close();
    for (whose, session) in [("the closed", &closing), ("the reopened", &reopened)] {
        let ended = crate::support::wait::bounded(
            "the write loop ends with its queue drained",
            session.take_write_join().expect("the loop's task"),
        )
        .await;
        assert!(ended.is_ok(), "{whose} loop ended cleanly: {ended:?}");
        assert_eq!(
            session.asked_writes_pending(),
            0,
            "{whose} session has nothing left for the gate to wait on"
        );
    }
    closing.close_and_wait().await;
    reopened.close_and_wait().await;
}

/// A push that records an upstream here takes its turn in the tree's order,
/// as a push that changes nothing here does not: a rename the reopened tab
/// asks while the closed tab's publish is still out runs behind it, and the
/// renamed branch tracks what the publish recorded. Run ahead of it, the
/// rename leaves git writing `branch.topic.*` for a branch gone — or the
/// push finding no `topic` to send.
#[tokio::test(flavor = "multi_thread")]
async fn a_rename_waits_behind_a_closed_tabs_publish() {
    let (_origin, mut work) = crate::support::remote::origin_and_clone();
    work.git(&["branch", "topic"]);
    let release = work.path.join("hook-release");
    work.write_hook("pre-push", &barrier_hook(&release));

    let (closing_sink, closing) = opened(&work).await;
    let publish = closing
        .submit(RemoteWrite::Publish {
            branch: "topic".into(),
            target: far("origin", "topic"),
            expect: None,
        })
        .map(|asked| asked.id)
        .expect("the publish was accepted");
    closing_sink
        .wait_for("the publish reached git", |evs| {
            evs.iter()
                .any(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == publish))
                .then_some(())
        })
        .await;
    closing.close();

    let (reopened_sink, reopened) = opened(&work).await;
    let rename = reopened
        .submit(NameWrite::RenameBranch {
            from: "topic".into(),
            to: "t2".into(),
            force: false,
        })
        .map(|asked| asked.id)
        .expect("the rename was accepted");

    std::fs::write(&release, b"go").expect("release the hook");
    assert_eq!(
        write_answer(&closing_sink, publish).await,
        None,
        "the publish landed"
    );
    assert_eq!(
        write_answer(&reopened_sink, rename).await,
        None,
        "and the rename behind it"
    );
    assert_eq!(
        work.git(&["config", "--get", "branch.t2.merge"]),
        "refs/heads/topic",
        "the renamed branch tracks what the publish recorded"
    );
    assert!(
        !work.git_ok(&["config", "--get", "branch.topic.merge"]),
        "nothing is left for the old name"
    );
    closing.close_and_wait().await;
    reopened.close_and_wait().await;
}

/// The reopened tab reads the tree only when nobody is writing it, and is
/// told to look again the moment the write it kept out of lands.
///
/// Without the first half a status read between a write's steps is
/// published, and a fresh tab offers to abort an operation still being done.
/// Without the second that reading stands until the next poll.
#[tokio::test(flavor = "multi_thread")]
async fn a_reopened_tab_keeps_out_of_the_tree_and_is_told_when_it_is_free() {
    let (mut repo, release) = held_at_the_first_commit();

    let (closing_sink, closing) = opened(&repo).await;
    let commit = closing
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&closing),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "held by the hook".into(),
            options: platitude_core::commit::CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit was accepted");
    closing_sink
        .wait_for("the commit reached git", |evs| {
            evs.iter()
                .any(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == commit))
                .then_some(())
        })
        .await;
    closing.close();

    let (reopened_sink, reopened) = opened(&repo).await;
    // Judged after the hook is let go: a failing assertion before it would
    // leave git held for the hook's whole cap.
    let mid_write = crate::support::wait::bounded(
        "the tick taken over another session's write answers",
        reopened.refresh_poll_tracked().outcome(),
    )
    .await;

    std::fs::write(&release, b"go").expect("release the hook");
    assert_eq!(
        mid_write,
        RefreshOutcome::WriteBusy,
        "a tick taken while another session's write is in the tree reads nothing"
    );
    assert_eq!(
        write_answer(&closing_sink, commit).await,
        None,
        "the commit landed"
    );

    // Nothing asks the reopened session to look: only the writing
    // session's news can bring it this commit.
    let landed = repo.git(&["rev-parse", "HEAD"]);
    reopened_sink
        .wait_for(
            "the reopened tab reads the commit it was kept out of",
            |evs| {
                evs.iter()
                    .filter_map(|e| match e {
                        SessionEvent::HeadObserved { head, .. } => head.oid,
                        _ => None,
                    })
                    .any(|oid| oid.to_string() == landed)
                    .then_some(())
            },
        )
        .await;

    reopened.close_and_wait().await;
    closing.close_and_wait().await;
}

/// What the page drew is given back by the close, while the write
/// carries on.
///
/// A tab released mid-write keeps its session alive to the end of that
/// write (`Hub::park_writes_of`), and at budget scale the drawn graph and
/// refs snapshot are the largest things in the process. Measured by the
/// session's own report, which the memory budget is read off.
#[tokio::test(flavor = "multi_thread")]
async fn a_close_lets_go_of_the_screens_copy_while_its_write_runs() {
    let (mut repo, _head) = crate::support::session::scenario();
    repo.write_file("new.txt", "content\n");
    repo.git(&["add", "new.txt"]);
    let release = repo.path.join("hook-release");
    repo.write_hook("pre-commit", &barrier_hook(&release));

    let (sink, session) = opened(&repo).await;
    // "Let go" says nothing until the opening's reads have filled the parts.
    sink.opening_settled(&session).await;
    sink.wait_for("a graph pass landed", |evs| {
        evs.iter().find_map(pass_of).map(|_| ())
    })
    .await;
    assert!(
        drawn_bytes(&session) > 0,
        "the opening filled what the page draws from: {:?}",
        session.heap_report()
    );

    let commit = session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "held by the hook".into(),
            options: platitude_core::commit::CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit was accepted");
    sink.wait_for("the commit reached git", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == commit))
            .then_some(())
    })
    .await;

    session.close();
    // Git is still inside the hook: this is the session the close kept alive.
    let left = session.heap_report();
    assert_eq!(
        drawn_bytes(&session),
        0,
        "the close gave the page's copy back, buckets included: {left:?}"
    );
    assert!(
        left.iter()
            .filter(|part| drawn(part))
            .all(|part| part.count == 0),
        "and nothing it drew is still counted: {left:?}"
    );

    std::fs::write(&release, b"go").expect("release the hook");
    assert_eq!(
        write_answer(&sink, commit).await,
        None,
        "and the write it was holding the session open for still landed"
    );
    let ended = crate::support::wait::bounded(
        "the write loop ends with its queue drained",
        session.take_write_join().expect("the loop's task"),
    )
    .await;
    assert!(ended.is_ok(), "the loop ended cleanly: {ended:?}");
    session.close_and_wait().await;
}

/// Whether a part of the memory report holds the page's copy of the
/// repository — what [`RepoSession::close`] gives back.
///
/// Named one by one, so the parts a close keeps (pending line-ending
/// marks) do not sway it.
///
/// The tag index is counted but not weighed: empty, it still costs its
/// `Arc` and struct, so its bytes never reach zero.
fn drawn(part: &platitude_core::mem::Part) -> bool {
    matches!(
        part.name,
        "sent-rows"
            | "label-map"
            | "applied"
            | "graph-builder"
            | "publish-marks"
            | "refs-snapshot"
            | "remote-tag-index"
            | "eol-baselines"
    )
}

fn drawn_bytes(session: &Arc<RepoSession>) -> usize {
    session
        .heap_report()
        .iter()
        .filter(|part| drawn(part) && part.name != "remote-tag-index")
        .map(|part| part.bytes)
        .sum()
}

/// `writer`'s push of `late` to origin: a write that changes nothing here,
/// so it tells no other session's tree.
fn push_late(writer: &Arc<RepoSession>) -> platitude_core::OperationId {
    writer
        .submit(RemoteWrite::Push {
            spec: platitude_core::remote::PushSpec {
                target: far("origin", "late"),
                lands: far("origin", "late").tracking_ref(),
                local: "late".into(),
                set_upstream: false,
                force: platitude_core::remote::PushForce::None,
            },
        })
        .map(|asked| asked.id)
        .expect("the push was accepted")
}

/// A write that lands while another session is already reading is still
/// read by it afterwards.
///
/// The tick a landed write sets off is refused by the single-flight slot
/// while that session is mid-read, and that read began before the write:
/// dropping the refused tick would leave it showing a stale repository.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_write_landing_inside_a_read_is_read_again_when_that_read_ends() {
    let (_origin, repo) = crate::support::remote::origin_and_clone();
    let (reader_sink, reader) = opened(&repo).await;
    reader_sink.opening_settled(&reader).await;
    let (writer_sink, writer) = opened(&repo).await;
    writer_sink.opening_settled(&writer).await;

    // The reader is parked inside a read of its own, so the write's tick
    // finds the slot taken. Parked in the sink's delivery: only this test's
    // root future may wait meanwhile.
    let (release, parked) = std::sync::mpsc::channel::<()>();
    reader_sink.hook_once(
        |e| matches!(e, SessionEvent::RefsLoaded { .. }),
        move || {
            let _ = parked.recv();
        },
    );
    reader.refresh_poll();

    let late = writer
        .submit(NameWrite::CreateBranch {
            name: "late".into(),
            start_point: None,
            switch_to: false,
        })
        .map(|asked| asked.id)
        .expect("the branch was accepted");
    write_settled(&writer_sink, late).await;
    // The next request starts only after the branch's `tell_the_tree`, so
    // the refused tick is provably behind us. A push, because it writes
    // nothing here: a second local write would tell the tree again and
    // supply the very wake this test must miss.
    let pushed = push_late(&writer);
    writer_sink
        .wait_for("the writer's loop moved on to the next request", |evs| {
            evs.iter()
                .any(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == pushed))
                .then_some(())
        })
        .await;

    drop(release);
    // Nothing asks the reader to look: only the owed read can bring the branch.
    reader_sink
        .wait_for(
            "the reader reads the branch made while it was busy",
            |evs| {
                evs.iter()
                    .filter_map(|e| match e {
                        SessionEvent::RefsLoaded { snapshot, .. } => Some(snapshot),
                        _ => None,
                    })
                    .any(|snapshot| snapshot.locals.iter().any(|b| b.short == "late"))
                    .then_some(())
            },
        )
        .await;

    // Answered before the close, which would cancel it: the test sees the
    // push it asked for to its end rather than leave it to the close.
    assert_eq!(
        write_answer(&writer_sink, pushed).await,
        None,
        "the push landed"
    );
    reader.close_and_wait().await;
    writer.close_and_wait().await;
}

/// A read this session owes is taken when its own write ends too.
///
/// The poll's tail alone is not enough: a read refused for being busy is
/// refused again there if a write of its own started meanwhile, that
/// write's `tell_the_tree` speaks only to the other sessions, and a write
/// that only moved the index reads no refs behind itself ([`AfterWrite::Tree`]).
///
/// The poll's whole task is waited out through its graph pass, so the
/// second refusal has provably happened before the stage is let go.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_read_owed_is_taken_when_this_session_s_own_write_ends() {
    let (_origin, mut repo) = crate::support::remote::origin_and_clone();
    let held = repo.path.join("stage-release");
    repo.git(&["config", "filter.hold.clean", &barrier_filter(&held)]);
    repo.git(&["config", "filter.hold.required", "true"]);
    repo.write_file(".gitattributes", "held.txt filter=hold\n");
    repo.write_file("held.txt", "content\n");
    // Both halves of the barrier are read back (module doc).
    assert_eq!(
        repo.git(&["check-attr", "filter", "--", "held.txt"]),
        "held.txt: filter: hold",
        "the clean filter is wired to the path"
    );
    assert_eq!(
        repo.git(&["config", "--get", "filter.hold.clean"]),
        barrier_filter(&held),
        "and the filter itself is the barrier"
    );

    let (reader_sink, reader) = opened(&repo).await;
    reader_sink.opening_settled(&reader).await;
    let (writer_sink, writer) = opened(&repo).await;
    writer_sink.opening_settled(&writer).await;

    // (1) The reader is held inside a read of its own.
    let (release, parked) = std::sync::mpsc::channel::<()>();
    reader_sink.hook_once(
        |e| matches!(e, SessionEvent::RefsLoaded { .. }),
        move || {
            let _ = parked.recv();
        },
    );
    let polled = reader.refresh_poll_tracked();

    // (2) The news arrives and is refused for being busy. The push
    // witnesses that `tell_the_tree` is behind us and wakes nobody itself.
    let late = writer
        .submit(NameWrite::CreateBranch {
            name: "late".into(),
            start_point: None,
            switch_to: false,
        })
        .map(|asked| asked.id)
        .expect("the branch was accepted");
    write_settled(&writer_sink, late).await;
    let pushed = push_late(&writer);
    writer_sink
        .wait_for("the writer's loop moved on to the next request", |evs| {
            evs.iter()
                .any(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == pushed))
                .then_some(())
        })
        .await;

    // (3) A write of the reader's own, held inside git by the filter.
    let staged = reader
        .submit(TreeWrite::StagePaths {
            paths: vec!["held.txt".into()],
        })
        .map(|asked| asked.id)
        .expect("the stage was accepted");
    reader_sink
        .wait_for("the stage reached git", |evs| {
            evs.iter()
                .any(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == staged))
                .then_some(())
        })
        .await;

    // (4) The poll ends and tries what it owes: refused again, the stage
    // still inside the filter.
    drop(release);
    let parked_poll =
        crate::support::wait::bounded("the parked poll answers", polled.outcome()).await;
    assert!(
        parked_poll.landed(),
        "the poll that was parked is the one that read, not one the slot turned away: {parked_poll:?}"
    );
    crate::support::wait::bounded(
        "the poll's task ends, so the read it was owed has been refused twice",
        reader.wait_for_graph_passes(),
    )
    .await;

    // (5) Only the reader's own write is left to take it. The stage still
    // being in git is the premise, so it is read.
    assert_eq!(
        reader_sink.count(|e| matches!(e, SessionEvent::WriteFinished { id, .. } if *id == staged)),
        0,
        "the stage is still held by the filter"
    );
    std::fs::write(&held, b"go").expect("release the filter");
    assert_eq!(
        write_answer(&reader_sink, staged).await,
        None,
        "the stage landed, so the barrier was a barrier and not a broken filter"
    );
    reader_sink
        .wait_for("the reader reads the branch it was twice refused", |evs| {
            evs.iter()
                .filter_map(|e| match e {
                    SessionEvent::RefsLoaded { snapshot, .. } => Some(snapshot),
                    _ => None,
                })
                .any(|snapshot| snapshot.locals.iter().any(|b| b.short == "late"))
                .then_some(())
        })
        .await;

    // Answered before the close (the test above).
    assert_eq!(
        write_answer(&writer_sink, pushed).await,
        None,
        "the push landed"
    );
    reader.close_and_wait().await;
    writer.close_and_wait().await;
}

/// What a close gave back stays given back, even to a read already in
/// flight when it happened.
///
/// A refs pass stores its snapshot as it sends `RefsLoaded` and installs
/// its chips after, so a close between the two would find the chips
/// written back into the `Shared` it had emptied. The hook puts the close
/// there.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_read_in_flight_at_the_close_does_not_refill_what_it_gave_back() {
    let (mut repo, _head) = crate::support::session::scenario();
    repo.write_file("new.txt", "content\n");
    repo.git(&["add", "new.txt"]);
    let release = repo.path.join("hook-release");
    repo.write_hook("pre-commit", &barrier_hook(&release));

    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;

    let commit = session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "held by the hook".into(),
            options: platitude_core::commit::CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit was accepted");
    sink.wait_for("the commit reached git", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == commit))
            .then_some(())
    })
    .await;

    // Nothing is parked here: the hook closes and returns.
    let closing = Arc::clone(&session);
    let closed_inside = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let closed_here = Arc::clone(&closed_inside);
    sink.hook_once(
        |e| matches!(e, SessionEvent::RefsLoaded { .. }),
        move || {
            closing.close();
            closed_here.store(true, std::sync::atomic::Ordering::SeqCst);
        },
    );
    // The refs must move, or the pass returns before the chips on the
    // join-key fast path (`publish_refs`).
    repo.git(&["branch", "moved-outside"]);
    session.refresh_refs();
    // The read's completion, not its event: the sink records the event
    // before running the hook, so the close would not have happened yet.
    crate::support::wait::bounded(
        "the refs pass that carries the close",
        session.wait_for_snapshot_reads(),
    )
    .await;
    assert!(
        closed_inside.load(std::sync::atomic::Ordering::SeqCst),
        "the close ran inside the read's own delivery, which is the whole arrangement"
    );

    let left = session.heap_report();
    assert_eq!(
        drawn_bytes(&session),
        0,
        "the read that was in flight put nothing back: {left:?}"
    );
    assert!(
        left.iter()
            .filter(|part| drawn(part))
            .all(|part| part.count == 0),
        "and counted nothing back either: {left:?}"
    );

    std::fs::write(&release, b"go").expect("release the hook");
    assert_eq!(
        write_answer(&sink, commit).await,
        None,
        "the write that kept the session alive still landed"
    );
    let ended = crate::support::wait::bounded(
        "the write loop ends with its queue drained",
        session.take_write_join().expect("the loop's task"),
    )
    .await;
    assert!(ended.is_ok(), "the loop ended cleanly: {ended:?}");
    assert_eq!(
        drawn_bytes(&session),
        0,
        "and nothing behind it filled the report again: {:?}",
        session.heap_report()
    );
    session.close_and_wait().await;
}

/// A worktree whose removal a closed tab let run on is out of what a tab
/// opened meanwhile lists (`session::removals`) — git can take minutes over
/// a large folder — and listed again the moment git refuses it: the landing
/// tells the tree, and the reopened tab reads the listings with the rest
/// (`RepoSession::read_again`). Refused, because only a worktree still there
/// can say the listing was read again.
#[tokio::test(flavor = "multi_thread")]
async fn a_worktree_being_removed_is_out_of_a_reopened_tab_s_listing_until_git_answers() {
    let (mut repo, release) = held_at_the_first_commit();
    let kept = repo.path.with_file_name("kept");
    let kept_arg = kept.to_string_lossy().into_owned();
    repo.git(&["worktree", "add", "--detach", &kept_arg]);
    // Work git will not throw away unforced.
    std::fs::write(kept.join("untracked.txt"), b"work\n").expect("write into the worktree");
    // As the menu hands it over: the listing's spelling.
    let listed = repo.git_in(&kept, &["rev-parse", "--show-toplevel"]);
    let lists = |worktrees: &[platitude_core::worktrees::WorktreeEntry]| {
        let key = platitude_core::session::same_path_key(&listed);
        worktrees
            .iter()
            .any(|worktree| platitude_core::session::same_path_key(&worktree.path) == key)
    };

    let (closing_sink, closing) = opened(&repo).await;
    let commit = closing
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&closing),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "held by the hook".into(),
            options: platitude_core::commit::CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit was accepted");
    closing_sink
        .wait_for("the commit reached git", |evs| {
            evs.iter()
                .any(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == commit))
                .then_some(())
        })
        .await;
    // Queued behind the held commit: what the close lets run on.
    let removal = closing
        .submit(TreeWrite::RemoveWorktree {
            path: listed.clone(),
            name: "kept".into(),
        })
        .map(|asked| asked.id)
        .expect("the removal was accepted");
    closing.close();

    // Hidden, it keeps its rule through a listing it is left out of.
    let key = platitude_core::session::same_path_key(&listed);
    let key = format!("{WORKTREES}{key}");
    let (reopened_sink, reopened, rules) = open_hiding(&repo, &[&key]);
    let opening = reopened_sink
        .wait_for("the reopened tab's first worktree listing", |evs| {
            evs.iter().find_map(|e| match e {
                SessionEvent::WorktreesLoaded { worktrees, .. } => Some(lists(worktrees)),
                _ => None,
            })
        })
        .await;

    // Judged once git has answered the hook's commit: a failure with git held
    // takes the repository away under the release file, and the run would
    // wait out the hook's cap.
    std::fs::write(&release, b"go").expect("release the hook");
    assert_eq!(
        write_answer(&closing_sink, commit).await,
        None,
        "the commit landed"
    );
    assert!(!opening, "the worktree being removed was listed");
    let kept = Hiding::from_keys([key.as_str()]);
    assert_eq!(*rules.hiding(), kept, "left out is not gone");
    assert!(
        write_answer(&closing_sink, removal).await.is_some(),
        "git kept the worktree for its untracked work"
    );
    // Nothing asks the reopened tab to look: only the landing's news can.
    reopened_sink
        .wait_for("the worktree git kept, listed again", |evs| {
            evs.iter()
                .any(|e| {
                    matches!(e, SessionEvent::WorktreesLoaded { worktrees, .. } if lists(worktrees))
                })
                .then_some(())
        })
        .await;

    reopened.close_and_wait().await;
    closing.close_and_wait().await;
}

/// A rename a closed tab let run on lands in the session it was asked of,
/// and the rule on what it renamed goes along for the one opened meanwhile:
/// they have one book.
#[tokio::test(flavor = "multi_thread")]
async fn a_rename_a_closed_tab_let_run_on_takes_its_rule_along() {
    let (mut repo, release) = held_at_the_first_commit();
    repo.git(&["tag", "t-old"]);
    let (closing_sink, closing, rules) = open_hiding(&repo, &["refs/tags/t-old"]);
    closing_sink.opening_settled(&closing).await;
    let commit = closing
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&closing),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "held by the hook".into(),
            options: platitude_core::commit::CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit was accepted");
    // Queued behind the held commit: what the close lets run on.
    let rename = closing
        .submit(NameWrite::RenameTag {
            from: "t-old".into(),
            to: "t-new".into(),
        })
        .map(|asked| asked.id)
        .expect("the rename was accepted");
    closing.close();

    let (sink, reopened) = open_by(&repo.path, &rules);
    sink.opening_settled(&reopened).await;
    std::fs::write(&release, b"go").expect("release the hook");
    assert_eq!(write_answer(&closing_sink, commit).await, None);
    let renamed = closing_sink
        .wait_for("the rename's answer", |evs| {
            evs.iter().find_map(|e| match e {
                SessionEvent::WriteFinished {
                    id,
                    error: None,
                    reads_from,
                    ..
                } if *id == rename => Some(*reads_from),
                _ => None,
            })
        })
        .await;
    // The news of it has the reopened tab list again.
    sink.wait_for("a listing that looked behind the rename", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::RefsLoaded { looked, .. } if *looked >= renamed))
            .then_some(())
    })
    .await;
    assert_eq!(*rules.hiding(), Hiding::from_keys(["refs/tags/t-new"]));
    reopened.close_and_wait().await;
    closing.close_and_wait().await;
}

/// A listing that looks inside a rename — the old name off, git still at it
/// — lets go of nothing: the rule goes along at the answer. Made in another
/// worktree, whose reads no write of this one holds up, and whose graph then
/// draws the tag by the name nothing hides yet: its next read finds the refs
/// where they were, and takes it off all the same.
#[tokio::test(flavor = "multi_thread")]
async fn a_listing_from_inside_a_rename_leaves_the_rule_on_it() {
    let mut repo = TestRepo::init();
    repo.commit_file("root.txt", "0\n", "root");
    let aside = repo.commit_file_id("aside.txt", "0\n", "tagged, and on no branch");
    repo.git(&["tag", "t-old"]);
    repo.git(&["reset", "--hard", "HEAD~1"]);
    let there = repo.path.with_file_name("beside");
    repo.git(&["worktree", "add", "--detach", &there.to_string_lossy()]);
    let release = repo.path.join("hook-release");
    // The second half is held, the old name gone already.
    let in_the_delete = "gone=\n\
                         while read -r _ _ ref; do\n\
                         [ \"$ref\" = refs/tags/t-old ] && gone=1\n\
                         done\n\
                         [ \"$1\" = committed ] && [ -n \"$gone\" ] || exit 0\n";
    let hook = format!("{in_the_delete}{}", barrier_hook(&release));
    repo.write_hook("reference-transaction", &hook);
    let (sink, session, rules) = open_hiding(&repo, &["refs/tags/t-old"]);
    sink.opening_settled(&session).await;
    let (beside_sink, beside) = open_by(&there, &rules);
    beside_sink.opening_settled(&beside).await;

    let rename = session
        .submit(NameWrite::RenameTag {
            from: "t-old".into(),
            to: "t-new".into(),
        })
        .map(|asked| asked.id)
        .expect("the rename was accepted");
    let lists_the_old = |sink: &CaptureSink| {
        let events = sink.events.lock().expect("the events");
        let listed = events.iter().rev().find_map(|e| match e {
            SessionEvent::RefsLoaded { snapshot, .. } => Some(Arc::clone(snapshot)),
            _ => None,
        });
        let listed = listed.expect("the opening's");
        listed.tags.iter().any(|tag| tag.short == "t-old")
    };
    let draws_it = |sink: &CaptureSink| {
        let rows = replay_screen(&sink.events.lock().expect("the events"));
        rows.values().any(|row| row.oid_hex == aside)
    };
    assert!(!draws_it(&beside_sink));
    let inside = async {
        while lists_the_old(&beside_sink) {
            poll_landed(&beside).await;
        }
    };
    bounded("a listing without the old name", inside).await;
    assert_eq!(*rules.hiding(), Hiding::from_keys(["refs/tags/t-old"]));
    assert!(draws_it(&beside_sink), "by the new name");

    std::fs::write(&release, b"go").expect("release the hook");
    assert_eq!(write_answer(&sink, rename).await, None);
    assert!(rules.hiding().hides("refs/tags/t-new"));
    poll_landed(&beside).await;
    assert!(!draws_it(&beside_sink));
    beside.close_and_wait().await;
    session.close_and_wait().await;
}

/// A tab stood in another worktree of the repository is on a write order
/// of its own, which the removal's landing does not tell: the removal does,
/// having written down who left it out (`session::removals`) — refused,
/// the worktree is listed there again at once, not at the next paced read.
#[tokio::test(flavor = "multi_thread")]
async fn a_tab_in_another_worktree_lists_a_refused_removal_again() {
    let (mut repo, release) = held_at_the_first_commit();
    let kept = repo.path.with_file_name("kept");
    let beside = repo.path.with_file_name("beside");
    for at in [&kept, &beside] {
        repo.git(&["worktree", "add", "--detach", &at.to_string_lossy()]);
    }
    std::fs::write(kept.join("untracked.txt"), b"work\n").expect("write into the worktree");
    let listed = repo.git_in(&kept, &["rev-parse", "--show-toplevel"]);
    let lists = |worktrees: &[platitude_core::worktrees::WorktreeEntry]| {
        let key = platitude_core::session::same_path_key(&listed);
        worktrees
            .iter()
            .any(|worktree| platitude_core::session::same_path_key(&worktree.path) == key)
    };

    let (writer_sink, writer) = opened(&repo).await;
    let commit = writer
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&writer),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "held by the hook".into(),
            options: platitude_core::commit::CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit was accepted");
    writer_sink
        .wait_for("the commit reached git", |evs| {
            evs.iter()
                .any(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == commit))
                .then_some(())
        })
        .await;
    let removal = writer
        .submit(TreeWrite::RemoveWorktree {
            path: listed.clone(),
            name: "kept".into(),
        })
        .map(|asked| asked.id)
        .expect("the removal was accepted");

    let (beside_sink, beside_tab) = crate::support::session::opened_at(&beside).await;
    let opening = beside_sink
        .wait_for("the other worktree's first listing", |evs| {
            evs.iter().find_map(|e| match e {
                SessionEvent::WorktreesLoaded { worktrees, .. } => Some(lists(worktrees)),
                _ => None,
            })
        })
        .await;

    // Judged once git has answered the hook's commit (the test above).
    std::fs::write(&release, b"go").expect("release the hook");
    assert_eq!(
        write_answer(&writer_sink, commit).await,
        None,
        "the commit landed"
    );
    assert!(!opening, "the worktree being removed was listed");
    assert!(
        write_answer(&writer_sink, removal).await.is_some(),
        "git kept the worktree for its untracked work"
    );
    beside_sink
        .wait_for("the worktree git kept, listed again beside", |evs| {
            evs.iter()
                .any(|e| {
                    matches!(e, SessionEvent::WorktreesLoaded { worktrees, .. } if lists(worktrees))
                })
                .then_some(())
        })
        .await;

    beside_tab.close_and_wait().await;
    writer.close_and_wait().await;
}

/// A write whose far half reaches the network still takes its turn for
/// the half that is here.
///
/// Composite deletes are supervised as remote writes but delete a ref here
/// first, and that half queues behind a rename accepted before it. The
/// witness is which of the two git refused: in order, the rename finds its
/// branch and the delete does not.
#[tokio::test(flavor = "multi_thread")]
async fn a_composite_delete_takes_its_turn_for_the_half_that_is_here() {
    let (_origin, mut repo) = crate::support::remote::origin_and_clone();
    repo.git(&["branch", "victim"]);
    repo.git(&["push", "origin", "victim"]);
    repo.write_file("new.txt", "content\n");
    repo.git(&["add", "new.txt"]);
    let release = repo.path.join("hook-release");
    repo.write_hook("pre-commit", &barrier_hook(&release));

    let (closing_sink, closing) = opened(&repo).await;
    let commit = closing
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&closing),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "held by the hook".into(),
            options: platitude_core::commit::CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit was accepted");
    closing_sink
        .wait_for("the commit reached git", |evs| {
            evs.iter()
                .any(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == commit))
                .then_some(())
        })
        .await;
    // Queued behind the held commit: what the close has to keep.
    let rename = closing
        .submit(NameWrite::RenameBranch {
            from: "victim".into(),
            to: "survivor".into(),
            force: false,
        })
        .map(|asked| asked.id)
        .expect("the rename was accepted");
    closing.close();

    let (reopened_sink, reopened) = opened(&repo).await;
    // The lease is never weighed: the local half is what refuses.
    let unweighed = oid(&repo.git(&["rev-parse", "HEAD"]));
    let removal = reopened
        .submit(RemoteWrite::DeleteBranchEverywhere {
            at: crate::support::seen::at(&reopened, "refs/heads/victim"),
            branch: "victim".into(),
            target: row("origin", "victim"),
            force: false,
            expect: unweighed,
        })
        .map(|asked| asked.id)
        .expect("the delete was accepted");

    std::fs::write(&release, b"go").expect("release the hook");

    assert_eq!(
        write_answer(&closing_sink, rename).await,
        None,
        "the rename accepted before the close still found the branch it was given"
    );
    assert!(
        write_answer(&reopened_sink, removal).await.is_some(),
        "and the delete asked for afterwards found it already renamed"
    );
    assert!(
        repo.git_ok(&["rev-parse", "--verify", "--quiet", "refs/heads/survivor"]),
        "the rename landed"
    );
    assert!(
        !repo.git_ok(&["rev-parse", "--verify", "--quiet", "refs/heads/victim"]),
        "under the name it was asked for and not the one the delete named"
    );

    reopened.close();
    for session in [&closing, &reopened] {
        let ended = crate::support::wait::bounded(
            "the write loop ends with its queue drained",
            session.take_write_join().expect("the loop's task"),
        )
        .await;
        assert!(ended.is_ok(), "the loop ended cleanly: {ended:?}");
    }
    closing.close_and_wait().await;
    reopened.close_and_wait().await;
}
