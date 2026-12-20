//! What a write, or the window coming back, reads behind itself: each
//! listing once, and the history walked once — after the reads that decide
//! whether it is walked, and only where one of them moved.

use std::sync::Arc;

use platitude_core::session::{
    FollowUp, PaceBounds, PassStep, Recording, RepoSession, RuleBook, SessionEvent,
};

use crate::support::TestRepo;
use crate::support::remote::{far, origin_and_clone};
use crate::support::session::{
    CaptureSink, PassDoors, drawn_in, open_by, open_unawaited, open_with_doors, opened,
    poll_landed, stand_in, write_settled,
};
use crate::support::wait::bounded;
use platitude_core::session::{NameWrite, RemoteWrite, TreeWrite};

fn times(commands: &[String], needle: &str) -> usize {
    commands.iter().filter(|c| c.contains(needle)).count()
}

/// Opened, with every read the opening started over, and the background
/// reads recorded from here on. Answers where the record starts. The
/// worktrees' pass first: one that lands moved asks for a walk, which the
/// graph's boundary then closes too.
async fn settled(sink: &CaptureSink, session: &Arc<RepoSession>) -> usize {
    sink.opening_settled(session).await;
    bounded(
        "the opening's other worktrees",
        session.wait_for_carried_pass(),
    )
    .await;
    bounded("the opening's reads", session.wait_for_snapshot_reads()).await;
    bounded("the opening's graph", session.wait_for_graph_passes()).await;
    session.set_recording(Recording::WithBackground);
    sink.events.lock().unwrap().len()
}

/// Waits for every read a focus or a poll started, the walk they asked for
/// included.
async fn reads_over(session: &Arc<RepoSession>) {
    bounded("the snapshot reads", session.wait_for_snapshot_reads()).await;
    bounded("the graph passes", session.wait_for_graph_passes()).await;
}

/// The stashes the graph on screen draws, by selector: the rows of the
/// newest picture, streamed or swapped in.
fn drawn_stashes(sink: &CaptureSink) -> Vec<String> {
    let mut generation = 0;
    let mut rows: Vec<platitude_core::session::LogRow> = Vec::new();
    for event in sink.events.lock().unwrap().iter() {
        match event {
            SessionEvent::LogStarted {
                generation: started,
            } => {
                generation = *started;
                rows.clear();
            }
            SessionEvent::LogChunk {
                generation: of,
                rows: more,
            } if *of == generation => rows.extend(more.iter().cloned()),
            SessionEvent::LogReplaced {
                generation: swapped,
                rows: all,
                ..
            } => {
                generation = *swapped;
                rows = all.clone();
            }
            _ => {}
        }
    }
    rows.into_iter()
        .filter_map(|row| row.commit().map(|commit| commit.stash_ref.clone()))
        .filter(|stash| !stash.is_empty())
        .collect()
}

/// A repository with one stash and a clean tree.
fn with_a_stash() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.write_file("a.txt", "kept aside\n");
    repo.git(&["stash", "push", "-m", "kept"]);
    repo
}

/// Puts one commit on `bare`'s main from a clone of its own.
fn commit_upstream(bare: &TestRepo) {
    let mut other = TestRepo::init();
    other.git(&["remote", "add", "origin", &bare.file_url()]);
    other.git(&["fetch", "origin"]);
    other.git(&["reset", "--hard", "origin/main"]);
    other.commit_file("b.txt", "upstream\n", "upstream work");
    other.git(&["push", "origin", "HEAD:main"]);
}

/// A fetch that brings nothing moves nothing the graph, the listings or the
/// line-ending context are drawn from — so it reads none of them again:
/// only the refs, which are how it knows.
#[tokio::test(flavor = "multi_thread")]
async fn a_fetch_that_brings_nothing_down_reads_only_the_refs() {
    let (_bare, repo) = origin_and_clone();
    // Dirty, so the line-ending marks are something to read.
    repo.write_file("a.txt", "two\n");
    let (sink, session) = opened(&repo).await;
    settled(&sink, &session).await;
    // The opening's first refs read drops the line-ending context behind
    // the opening's status read; one more read takes that up, so what
    // follows counts the fetch's doing alone.
    session.refresh_status();
    reads_over(&session).await;
    let from = sink.events.lock().unwrap().len();

    let id = session
        .submit(RemoteWrite::Fetch { remote: None })
        .map(|asked| asked.id)
        .expect("accepted");
    assert_eq!(write_settled(&sink, id).await, [], "every read landed");
    let ran = sink.commands_since(from);
    for (needle, expected) in [
        ("for-each-ref", 1),
        ("log -z", 0),
        ("status", 0),
        ("stash list", 0),
        ("worktree list", 0),
    ] {
        assert_eq!(times(&ran, needle), expected, "`{needle}`: {ran:#?}");
    }

    // The line-ending context was not dropped: the next status read over
    // the same tree reads no line endings again.
    let from = sink.events.lock().unwrap().len();
    session.refresh_status();
    reads_over(&session).await;
    let ran = sink.commands_since(from);
    assert_eq!(times(&ran, "status"), 1, "{ran:#?}");
    assert_eq!(times(&ran, "--eol"), 0, "{ran:#?}");
    session.close_and_wait().await;
}

/// One that brings nothing still walks where the graph is behind: a walk
/// that fell over left it so, and the fetch is the next read to try again.
#[tokio::test(flavor = "multi_thread")]
async fn a_fetch_that_brings_nothing_down_walks_a_graph_left_behind() {
    let (_bare, repo) = origin_and_clone();
    let (sink, session, doors) = open_with_doors(&repo);
    sink.opened_graph(&session, 1).await;
    doors.fail_every_pass(PassStep::Swapping);
    let fell = bounded(
        "a walk that falls over",
        session.refresh_log_tracked().outcome(),
    )
    .await;
    assert!(!fell.landed(), "{fell:?}");
    doors.stop_failing();
    session.set_recording(Recording::WithBackground);
    let from = sink.events.lock().unwrap().len();

    let id = session
        .submit(RemoteWrite::Fetch { remote: None })
        .map(|asked| asked.id)
        .expect("accepted");
    assert_eq!(
        write_settled(&sink, id).await,
        [],
        "the walk behind it landed"
    );
    let ran = sink.commands_since(from);
    assert_eq!(times(&ran, "log -z"), 1, "{ran:#?}");
    let stale = sink.events.lock().unwrap()[from..]
        .iter()
        .rev()
        .find_map(|e| match e {
            SessionEvent::LogStale { stale } => Some(*stale),
            _ => None,
        });
    assert_eq!(stale, Some(false), "the graph caught up");
    session.close_and_wait().await;
}

/// A read asked for a write of a session that went
/// (`RepoSession::read_for`) is said behind a read begun after the ask: a
/// branch made before it is in a listing told ahead of the word.
#[tokio::test(flavor = "multi_thread")]
async fn a_read_for_a_gone_write_is_said_behind_a_read_begun_after_it() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "root");
    let (sink, session) = opened(&repo).await;
    settled(&sink, &session).await;
    repo.git(&["branch", "made-outside"]);
    session.read_for(7);
    let (listed, said) = sink
        .wait_for("the word for the write", |evs| {
            let said = evs
                .iter()
                .position(|e| matches!(e, SessionEvent::ReadFor { id } if id.as_u64() == 7))?;
            let listed = evs.iter().position(|e| {
                matches!(e, SessionEvent::RefsLoaded { snapshot, .. }
                    if snapshot.local_named("made-outside").is_some())
            });
            Some((listed, said))
        })
        .await;
    assert!(
        listed.is_some_and(|at| at < said),
        "the listing with the branch goes out first: {listed:?} / {said}"
    );
    session.close_and_wait().await;
}

/// …and is not said behind a read that failed: the screen does not hold
/// what the write left. The next poll whose reads all land says it — the
/// same rule as a write of this session's own whose reads behind failed,
/// and told as that one is: which reads failed, once, at the first poll
/// that fails (a stage press is let off at a failed status by it).
///
/// `git status` refuses a `status.aheadBehind` it cannot read as a boolean.
#[tokio::test(flavor = "multi_thread")]
async fn a_read_for_a_gone_write_waits_for_a_read_that_lands() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "root");
    let (sink, session) = opened(&repo).await;
    settled(&sink, &session).await;
    repo.git(&["config", "status.aheadBehind", "bogus"]);
    session.read_for(7);
    let told = |events: &[SessionEvent]| {
        events
            .iter()
            .filter(|e| {
                matches!(e, SessionEvent::WriteUnseen { id, failed }
                    if id.as_u64() == 7 && failed.contains(&FollowUp::Status))
            })
            .count()
    };
    sink.wait_for("the failed status told for it", |evs| {
        (told(evs) > 0).then_some(())
    })
    .await;
    reads_over(&session).await;
    // A second poll that fails tells nothing more.
    poll_landed(&session).await;
    let said = |events: &[SessionEvent]| {
        events
            .iter()
            .position(|e| matches!(e, SessionEvent::ReadFor { id } if id.as_u64() == 7))
    };
    // Judged outside the events lock, which a panic would poison.
    let (early, times) = {
        let events = sink.events.lock().unwrap();
        (said(&events), told(&events))
    };
    assert_eq!(early, None, "nothing read for it landed");
    assert_eq!(times, 1, "told once");

    repo.git(&["config", "--unset", "status.aheadBehind"]);
    poll_landed(&session).await;
    let (landed, said) = {
        let events = sink.events.lock().unwrap();
        let landed = events
            .iter()
            .rposition(|e| matches!(e, SessionEvent::StatusLoaded { .. }));
        (landed, said(&events))
    };
    assert!(
        landed.zip(said).is_some_and(|(landed, said)| landed < said),
        "said behind the status that landed: {landed:?} / {said:?}"
    );
    session.close_and_wait().await;
}

/// Where the first word for the write under 7 stands among `evs`, and whether
/// it says that write unseen (`WriteUnseen`) and not read for.
fn first_word_for_7(evs: &[SessionEvent]) -> Option<(usize, bool)> {
    evs.iter().enumerate().find_map(|(at, e)| match e {
        SessionEvent::ReadFor { id } if id.as_u64() == 7 => Some((at, false)),
        SessionEvent::WriteUnseen { id, .. } if id.as_u64() == 7 => Some((at, true)),
        _ => None,
    })
}

/// A read asked for a gone write while the repository is still being opened
/// waits for the opening and is taken as that ends: no poll comes round here,
/// and no read is said to have failed for it.
///
/// Single-threaded, as `a_read_for_a_gone_write_fails_behind_an_opening_that_failed`
/// is, for the reason `an_ask_that_beats_the_opening_is_kept_for_it` gives.
#[tokio::test]
async fn a_read_for_a_gone_write_waits_for_the_opening() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "root");
    let (sink, session) = open_unawaited(&repo);
    session.read_for(7);
    let ((said, unseen), listed) = sink
        .wait_for("the first word for the write", |evs| {
            let word = first_word_for_7(evs)?;
            let listed = evs
                .iter()
                .position(|e| matches!(e, SessionEvent::RefsLoaded { .. }));
            Some((word, listed))
        })
        .await;
    assert!(!unseen, "read for before there was a repository to read");
    assert!(
        listed.is_some_and(|at| at < said),
        "said behind the listing: {listed:?} / {said}"
    );
    session.close_and_wait().await;
}

/// A read asked for a gone write is said behind the walk the opening makes
/// beside it, which is what draws a commit the write left: the read, among the
/// first of its session, finds nothing moved and walks for nothing.
///
/// That walk is parked at its door until the read's own reads are over, so
/// nothing but the walk is left to say the word behind.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_read_for_a_gone_write_waits_for_the_walk_of_the_opening() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "root");
    let beside = repo.path.with_file_name("beside");
    repo.git(&["worktree", "add", "-b", "beside", &beside.to_string_lossy()]);
    let (sink, left) = opened(&repo).await;
    settled(&sink, &left).await;
    let made = repo.commit_file_id("b.txt", "2\n", "what the write left");

    let doors = Arc::new(PassDoors::default());
    let (parked, at_the_door) = tokio::sync::oneshot::channel();
    let (release, held) = std::sync::mpsc::channel::<()>();
    doors.run_inside_next_pass(PassStep::Swapping, move || {
        parked
            .send(())
            .expect("the test is waiting to hear the pass parked");
        held.recv().expect("the test lets the pass go");
    });
    let (sink, next) = stand_in(&left, &beside, Some(doors));
    next.read_for(7);
    bounded("the opening's walk reached the door", at_the_door)
        .await
        .expect("the pass reached the door");
    // The opening lists no stashes but by its walk, parked ahead of its own
    // reads: the listing is of the read asked for, whose others began with it.
    sink.wait_for("the listings of the read for the write", |evs| {
        let listed = |of: fn(&SessionEvent) -> bool| evs.iter().any(of);
        (listed(|e| matches!(e, SessionEvent::StashesLoaded { .. }))
            && listed(|e| matches!(e, SessionEvent::WorktreesLoaded { .. })))
        .then_some(())
    })
    .await;
    bounded("its refs and status", next.wait_for_snapshot_reads()).await;
    release.send(()).expect("the pass is waiting");

    let ((said, unseen), drawn) = sink
        .wait_for("the first word for the write", |evs| {
            let word = first_word_for_7(evs)?;
            Some((word, evs.iter().position(|e| drawn_in(e, &made))))
        })
        .await;
    assert!(!unseen, "every read for it landed");
    assert!(
        drawn.is_some_and(|at| at < said),
        "said behind the graph with the commit: {drawn:?} / {said}"
    );
    next.close_and_wait().await;
    left.close_and_wait().await;
}

/// Where the opening finds no repository, a read asked for a gone write fails
/// behind its `OpenFailed`: the write is told unseen, as behind any read that
/// fails.
#[tokio::test]
async fn a_read_for_a_gone_write_fails_behind_an_opening_that_failed() {
    // Not inside a `TestRepo`: git walks up and would open that repository.
    let plain = crate::support::temp::dir();
    let (sink, session) = open_by(plain.path(), &RuleBook::default());
    session.read_for(7);
    let ((told, unseen), gave_up) = sink
        .wait_for("the first word for the write", |evs| {
            let word = first_word_for_7(evs)?;
            let gave_up = evs
                .iter()
                .position(|e| matches!(e, SessionEvent::OpenFailed { .. }));
            Some((word, gave_up))
        })
        .await;
    assert!(unseen, "nothing was read for it");
    assert!(
        gave_up.is_some_and(|at| at < told),
        "told behind the opening's end: {gave_up:?} / {told}"
    );
    session.close_and_wait().await;
}

/// A fetch that brings a commit walks once, and lists the stashes once — the
/// walk's own read, published.
#[tokio::test(flavor = "multi_thread")]
async fn a_fetch_that_brings_a_commit_down_walks_once() {
    let (bare, repo) = origin_and_clone();
    let (sink, session) = opened(&repo).await;
    let from = settled(&sink, &session).await;
    commit_upstream(&bare);

    let id = session
        .submit(RemoteWrite::Fetch { remote: None })
        .map(|asked| asked.id)
        .expect("accepted");
    assert_eq!(write_settled(&sink, id).await, []);
    let ran = sink.commands_since(from);
    for (needle, expected) in [("log -z", 1), ("status", 1), ("stash list", 1)] {
        assert_eq!(times(&ran, needle), expected, "`{needle}`: {ran:#?}");
    }
    session.close_and_wait().await;
}

/// `Set upstream…` writes two config keys: the refs listing and the status
/// say what moved, and no ref did, so nothing is walked or listed.
#[tokio::test(flavor = "multi_thread")]
async fn setting_an_upstream_walks_nothing() {
    let (_bare, repo) = origin_and_clone();
    let (sink, session) = opened(&repo).await;
    let from = settled(&sink, &session).await;

    let id = session
        .submit(NameWrite::SetUpstream {
            branch: "main".into(),
            target: far("origin", "main"),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    assert_eq!(write_settled(&sink, id).await, []);
    let ran = sink.commands_since(from);
    for (needle, expected) in [
        ("for-each-ref", 1),
        ("status", 1),
        ("log -z", 0),
        ("stash list", 0),
        ("worktree list", 0),
    ] {
        assert_eq!(times(&ran, needle), expected, "`{needle}`: {ran:#?}");
    }
    session.close_and_wait().await;
}

/// A commit walks once and lists the stashes once: the walk takes the
/// listing's answer instead of reading its own.
#[tokio::test(flavor = "multi_thread")]
async fn a_commit_lists_the_stashes_once() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.write_file("a.txt", "two\n");
    repo.git(&["add", "--", "a.txt"]);
    let (sink, session) = opened(&repo).await;
    let from = settled(&sink, &session).await;

    let id = session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "second".into(),
            options: Default::default(),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    assert_eq!(write_settled(&sink, id).await, []);
    let ran = sink.commands_since(from);
    for (needle, expected) in [("log -z", 1), ("stash list", 1), ("worktree list", 1)] {
        assert_eq!(times(&ran, needle), expected, "`{needle}`: {ran:#?}");
    }
    session.close_and_wait().await;
}

/// A worktree on no branch is a row only the walk puts there: removing it is
/// walked once, with the listing that no longer has it — not before the
/// listing and again after.
#[tokio::test(flavor = "multi_thread")]
async fn removing_a_worktree_on_no_branch_walks_once() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    let worktree = repo.path.with_file_name("loose");
    let worktree_arg = worktree.to_string_lossy().into_owned();
    repo.git(&["worktree", "add", "--detach", &worktree_arg]);
    repo.git(&[
        "-C",
        &worktree_arg,
        "commit",
        "--allow-empty",
        "-m",
        "only the worktree has this",
    ]);
    let (sink, session) = opened(&repo).await;
    let from = settled(&sink, &session).await;

    let id = session
        .submit(TreeWrite::RemoveWorktree {
            path: worktree_arg.clone(),
            name: "loose".into(),
        })
        .map(|asked| asked.id)
        .expect("accepted");
    assert_eq!(write_settled(&sink, id).await, []);
    let ran = sink.commands_since(from);
    assert_eq!(times(&ran, "log -z"), 1, "{ran:#?}");
    assert_eq!(
        times(&ran, "worktree list"),
        2,
        "the write's and the listing's: {ran:#?}"
    );
    session.close_and_wait().await;
}

/// The window coming back after a commit made in a terminal: the refs moved
/// and the tree came clean, and the graph is asked for once, with the
/// stash list read once for the listing and the walk together.
#[tokio::test(flavor = "multi_thread")]
async fn coming_back_to_a_commit_made_outside_reads_each_thing_once() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.write_file("a.txt", "two\n");
    let (sink, session) = opened(&repo).await;
    let from = settled(&sink, &session).await;
    repo.git(&["commit", "-am", "made in a terminal"]);

    session.refresh_quick();
    reads_over(&session).await;
    bounded("the other worktrees", session.wait_for_carried_pass()).await;
    let ran = sink.commands_since(from);
    for (needle, expected) in [
        ("for-each-ref", 1),
        ("status", 1),
        ("stash list", 1),
        ("log -z", 1),
    ] {
        assert_eq!(times(&ran, needle), expected, "`{needle}`: {ran:#?}");
    }
    session.close_and_wait().await;
}

/// Coming back to a repository nothing moved in reads each snapshot once
/// and walks nothing.
#[tokio::test(flavor = "multi_thread")]
async fn coming_back_to_nothing_new_walks_nothing() {
    let repo = with_a_stash();
    let (sink, session) = opened(&repo).await;
    let from = settled(&sink, &session).await;

    session.refresh_quick();
    reads_over(&session).await;
    bounded("the other worktrees", session.wait_for_carried_pass()).await;
    let ran = sink.commands_since(from);
    for (needle, expected) in [("stash list", 1), ("log -z", 0)] {
        assert_eq!(times(&ran, needle), expected, "`{needle}`: {ran:#?}");
    }
    session.close_and_wait().await;
}

/// A stash dropped in a terminal moves no ref the refs read lists, nor
/// HEAD, nor the tree: the stash listing is the only read that sees it,
/// and coming back walks the history for it.
#[tokio::test(flavor = "multi_thread")]
async fn a_stash_dropped_outside_is_walked_off_when_the_window_comes_back() {
    let mut repo = with_a_stash();
    let (sink, session) = opened(&repo).await;
    let from = settled(&sink, &session).await;
    assert_eq!(drawn_stashes(&sink), ["stash@{0}"], "the stash is drawn");
    repo.git(&["stash", "drop"]);

    session.refresh_quick();
    reads_over(&session).await;
    bounded("the other worktrees", session.wait_for_carried_pass()).await;
    let ran = sink.commands_since(from);
    assert_eq!(times(&ran, "log -z"), 1, "{ran:#?}");
    assert_eq!(
        drawn_stashes(&sink),
        Vec::<String>::new(),
        "the dropped stash is gone"
    );
    session.close_and_wait().await;
}

/// This tree's read the window coming back asks for at its pace
/// (`RepoSession::poll_now`) reads what the focus read does: each listing
/// once, the stashes included, and one walk for a commit made outside.
#[tokio::test(flavor = "multi_thread")]
async fn the_paced_read_the_window_asks_for_reads_each_thing_once() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.write_file("a.txt", "two\n");
    let (sink, session) = opened(&repo).await;
    let from = settled(&sink, &session).await;
    repo.git(&["commit", "-am", "made in a terminal"]);

    asked_paced_read(&sink, &session, from).await;
    let ran = sink.commands_since(from);
    for (needle, expected) in [
        ("for-each-ref", 1),
        ("status", 1),
        ("stash list", 1),
        ("worktree list", 1),
        ("log -z", 1),
    ] {
        assert_eq!(times(&ran, needle), expected, "`{needle}`: {ran:#?}");
    }
    session.close_and_wait().await;
}

/// A stash dropped in a terminal is walked off by the read the window
/// asks for, as by the focus read: the stash listing rides that read alone.
#[tokio::test(flavor = "multi_thread")]
async fn a_stash_dropped_outside_is_walked_off_by_the_paced_read_the_window_asks_for() {
    let mut repo = with_a_stash();
    let (sink, session) = opened(&repo).await;
    let from = settled(&sink, &session).await;
    assert_eq!(drawn_stashes(&sink), ["stash@{0}"], "the stash is drawn");
    repo.git(&["stash", "drop"]);

    asked_paced_read(&sink, &session, from).await;
    let ran = sink.commands_since(from);
    assert_eq!(times(&ran, "log -z"), 1, "{ran:#?}");
    assert_eq!(
        drawn_stashes(&sink),
        Vec::<String>::new(),
        "the dropped stash is gone"
    );
    session.close_and_wait().await;
}

/// Paces the page with bounds no read falls due under, asks for this
/// tree's read as the window coming back does, and waits for its end —
/// the walk it asked for included, which runs inside the read.
async fn asked_paced_read(sink: &CaptureSink, session: &Arc<RepoSession>, from: usize) {
    let hour = std::time::Duration::from_secs(3600);
    session.set_pace_bounds(PaceBounds::new(hour..=hour, hour..=hour));
    session.set_paced(true);
    session.poll_now();
    sink.wait_for("this tree's paced read", |events| {
        events[from..]
            .iter()
            .any(|e| matches!(e, SessionEvent::PacedRead { worktree: None }))
            .then_some(())
    })
    .await;
    reads_over(session).await;
}

/// The stash list a focus read is not walked once a newer listing has
/// published: the focus asks for its walk last, and with the older list it
/// would draw back a stash the newer walk took off.
///
/// A refs read of its own is parked holding the refs flight, so the
/// focus's refs read waits behind it while its status and stash list come
/// in; the stash is then dropped and a walk lands without it; let go, the
/// focus walks (its status turned the tree dirty) and must not bring the
/// stash back. Parking the focus's own refs read would park its whole
/// task — the three reads are one join.
// `worker_threads = 2`: the hook below parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_focus_does_not_walk_a_stash_list_a_newer_one_replaced() {
    let mut repo = with_a_stash();
    let (sink, session) = opened(&repo).await;
    let from = settled(&sink, &session).await;
    assert_eq!(drawn_stashes(&sink), ["stash@{0}"], "the stash is drawn");
    // The tree turns dirty, so the focus walks once it is let go.
    repo.write_file("a.txt", "dirty\n");

    let release = sink.park_once("the parked refs read", |e| {
        matches!(e, SessionEvent::RefsLoaded { .. })
    });
    session.refresh_refs();
    sink.wait_for("the refs read parked", |events| {
        events[from..]
            .iter()
            .any(|e| matches!(e, SessionEvent::RefsLoaded { .. }))
            .then_some(())
    })
    .await;
    session.refresh_quick();
    sink.wait_for("the focus's stash list", |events| {
        events[from..]
            .iter()
            .any(|e| matches!(e, SessionEvent::StashesLoaded { stashes, .. } if stashes.len() == 1))
            .then_some(())
    })
    .await;

    repo.git(&["stash", "drop"]);
    let walked = bounded(
        "a walk with the stash dropped",
        session.refresh_log_tracked().outcome(),
    )
    .await;
    assert!(walked.landed(), "{walked:?}");
    assert_eq!(
        drawn_stashes(&sink),
        Vec::<String>::new(),
        "the newer walk drops it"
    );

    let released = sink.events.lock().unwrap().len();
    release.send(()).expect("let the parked refs read go");
    reads_over(&session).await;
    let ran = sink.commands_since(released);
    assert_eq!(
        times(&ran, "log -z"),
        1,
        "the focus walked, or the check below proves nothing: {ran:#?}"
    );
    assert_eq!(
        drawn_stashes(&sink),
        Vec::<String>::new(),
        "the focus's walk drew the dropped stash back"
    );
    session.close_and_wait().await;
}

/// A write left unseen settles with a close that comes while a poll holds
/// it: the close finds the list empty, and the poll's reads, dying on the
/// close, hand the write back to nobody — so the poll says it as the close
/// would have.
///
/// `git status` refuses a `status.aheadBehind` it cannot read as a boolean,
/// so the reads behind the write fail and keep it unseen; the poll is
/// parked on its refs read (a branch made outside moves them) while the
/// session closes.
// `worker_threads = 2`: the hook below parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_write_left_unseen_settles_with_a_close_that_comes_during_a_poll() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "root");
    let (sink, session) = opened(&repo).await;
    settled(&sink, &session).await;
    repo.git(&["config", "status.aheadBehind", "bogus"]);
    let id = session
        .submit(NameWrite::CreateBranch {
            name: "made".into(),
            start_point: None,
            switch_to: false,
        })
        .expect("accepted")
        .id;
    sink.wait_for("the write unseen", |events| {
        events
            .iter()
            .any(|e| matches!(e, SessionEvent::WriteUnseen { id: got, .. } if *got == id))
            .then_some(())
    })
    .await;

    repo.git(&["branch", "outside"]);
    let from = sink.events.lock().unwrap().len();
    let release = sink.park_once("the poll's refs read", |e| {
        matches!(e, SessionEvent::RefsLoaded { .. })
    });
    let poll = session.refresh_poll_tracked();
    sink.wait_for("the poll parked on its refs read", |events| {
        events[from..]
            .iter()
            .any(|e| matches!(e, SessionEvent::RefsLoaded { .. }))
            .then_some(())
    })
    .await;
    session.close();
    release.send(()).expect("let the poll go");
    bounded("the poll", poll.outcome()).await;
    let said = || {
        sink.events
            .lock()
            .unwrap()
            .iter()
            .filter(|e| matches!(e, SessionEvent::WriteSettled { id: got, .. } if *got == id))
            .count()
    };
    // Judged before the wait below closes again: a second close would find
    // what the poll handed back, and the application closes once.
    assert_eq!(said(), 1, "settled with the close");
    session.close_and_wait().await;
    assert_eq!(said(), 1, "settled once");
}
