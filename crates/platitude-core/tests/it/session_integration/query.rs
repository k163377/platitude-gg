//! The session's reads against a real repository: what a read reuses from
//! one already landed, what sends it back to git, and what it answers.
//!
//! Not a second copy of a unit: what these hold is how the reads go in a
//! real session — one at a time, in order, and cancelled.

use crate::support::integrate::branch_row;
use std::sync::Arc;

use crate::support::TestRepo;
use crate::support::session::{CaptureSink, opened, opened_with, poll_landed, write_result};
use platitude_core::OperationKind;
use platitude_core::details::DiffTarget;
use platitude_core::session::{DiffReadOutcome, Recording, RefreshOutcome, SessionEvent};
use platitude_core::session::{HistoryWrite, NameWrite, TreeWrite};

/// Asks coalesce, but one made while a read runs books a repeat, and the
/// repeat sees what changed in between.
///
/// A flight that dropped the second ask would answer a refresh behind a
/// write with the reading from before it — and still pass tests that ask
/// three times in a row; only holding the read inside its window catches it.
// `worker_threads = 2`: the hook below parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_request_made_while_a_read_runs_gets_a_read_of_its_own() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "root");
    let (sink, session) = opened(&repo).await;
    sink.wait_for("the opening status read", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::StatusLoaded { .. }))
            .then_some(())
    })
    .await;

    // Park a read between seeing the repository and asking whether to go
    // round again; everything below happens inside that window.
    let clean_reads = sink
        .count(|e| matches!(e, SessionEvent::StatusLoaded { status, .. } if !status.is_dirty()));
    let release = sink.park_once(
        "the status read",
        |e| matches!(e, SessionEvent::StatusLoaded { status, .. } if !status.is_dirty()),
    );
    session.refresh_status();
    sink.wait_for("the read reached the window", |events| {
        (events
            .iter()
            .filter(
                |e| matches!(e, SessionEvent::StatusLoaded { status, .. } if !status.is_dirty()),
            )
            .count()
            > clean_reads)
            .then_some(())
    })
    .await;

    // The tree turns dirty behind the parked read, which has already looked,
    // and somebody asks again.
    repo.write_file("f.txt", "dirty\n");
    session.refresh_status();
    release.send(()).expect("let the read finish");

    sink.wait_for("a status read that sees the dirty tree", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::StatusLoaded { status, .. } if status.is_dirty()))
            .then_some(())
    })
    .await;
    session.close_and_wait().await;
}

fn is_status_spawn(event: &SessionEvent) -> bool {
    matches!(event, SessionEvent::CommandStarted { display, .. } if display.starts_with("git status"))
}

/// The most `git status` processes running at once, read off the command log.
fn status_reads_at_once(sink: &CaptureSink) -> usize {
    let mut running = std::collections::HashSet::new();
    let mut most = 0;
    for event in sink.events.lock().unwrap().iter() {
        match event {
            SessionEvent::CommandStarted { id, .. } if is_status_spawn(event) => {
                running.insert(*id);
                most = most.max(running.len());
            }
            SessionEvent::CommandFinished { id, .. } => {
                running.remove(id);
            }
            _ => {}
        }
    }
    most
}

/// The ways in to a status read — the tick, a write settling its tree, the
/// window asking again — do not know about each other; two reading at once
/// pay a whole `status -uall` twice for one answer.
// `worker_threads = 2`: the hook below parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_ways_in_to_a_status_read_never_run_two_at_once() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "root");
    let (sink, session) = opened(&repo).await;
    // The opening's reads first, or the hook below fires on one of them.
    sink.opened_graph(&session, 1).await;
    session.set_recording(Recording::WithBackground);

    // Park a read at its spawn, while it owns the flight; everything below
    // is asked from inside that window.
    let release = sink.park_once("the parked read", is_status_spawn);
    let spawned = sink.count(is_status_spawn);
    session.refresh_status();
    sink.wait_for("the parked read reached its process", move |evs| {
        (evs.iter().filter(|e| is_status_spawn(e)).count() > spawned).then_some(())
    })
    .await;

    // The two ways in that could read straight past it.
    session.refresh_poll();
    repo.write_file("f.txt", "dirty\n");
    session
        .submit(TreeWrite::StagePaths {
            paths: vec!["f.txt".to_string()],
        })
        .expect("accepted");
    // git's answer comes before the reads that settle behind the write, so
    // all three asks are out before the parked read is let go.
    write_result(&sink, OperationKind::Stage).await;
    release.send(()).expect("let the parked read finish");

    sink.wait_for("a status read that sees the staged file", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::StatusLoaded { status, .. } if status.is_dirty()))
            .then_some(())
    })
    .await;
    crate::support::wait::bounded(
        "the readers left the flight",
        session.wait_for_snapshot_reads(),
    )
    .await;
    assert_eq!(
        status_reads_at_once(&sink),
        1,
        "two status reads overlapped: {:?}",
        sink.commands_since(0)
    );
    session.close_and_wait().await;
}

/// The same pair under a replay, the one write the poll is let through
/// (`RepoSession::refresh_poll`). `TreeWrite::StagePaths` cannot make this pair: a
/// write that does not replay turns the tick away before it reads.
///
/// The tick is asked on git's answer to the write, which arrives before
/// the write's refreshes and inside the flags the tick reads
/// (`RepoSession::running_write`) — so it always meets the replay.
// `worker_threads = 2`: the hook below parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_poll_let_through_by_a_replay_does_not_read_beside_it() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.git(&["switch", "-c", "topic"]);
    repo.commit_file("t.txt", "topic\n", "topic one");
    repo.git(&["switch", "main"]);
    repo.commit_file("m.txt", "main\n", "main moved");
    repo.git(&["switch", "topic"]);

    let (sink, session) = opened(&repo).await;
    // The opening's reads first, as above.
    sink.opened_graph(&session, 3).await;
    session.set_recording(Recording::WithBackground);

    // Park a read at its spawn: everything asked below queues behind its
    // flight, the replay's own settling included.
    let release = sink.park_once("the parked read", is_status_spawn);
    let spawned = sink.count(is_status_spawn);
    session.refresh_status();
    sink.wait_for("the parked read reached its process", move |evs| {
        (evs.iter().filter(|e| is_status_spawn(e)).count() > spawned).then_some(())
    })
    .await;

    session
        .submit(HistoryWrite::Rebase {
            head: repo.head_seen(),
            onto: branch_row(&mut repo, "main"),
            options: Default::default(),
        })
        .expect("accepted");
    // The reads that settle behind the replay are stuck on the park, so the
    // write still holds the repository at the line below.
    assert_eq!(write_result(&sink, OperationKind::Rebase).await, None);

    let poll = session.refresh_poll_tracked();
    release.send(()).expect("let the parked read finish");
    assert_ne!(
        crate::support::wait::bounded("the tracked poll", poll.outcome()).await,
        RefreshOutcome::WriteBusy,
        "the tick was turned away, so nothing of it ever met the replay"
    );
    crate::support::wait::bounded(
        "the readers left the flight",
        session.wait_for_snapshot_reads(),
    )
    .await;
    assert_eq!(
        status_reads_at_once(&sink),
        1,
        "the tick read status beside the replay's own: {:?}",
        sink.commands_since(0)
    );
    session.close_and_wait().await;
}

/// The refs listing already marks the branch HEAD is on, so a refs read
/// takes HEAD out of it.
#[tokio::test(flavor = "multi_thread")]
async fn a_refs_read_takes_head_out_of_the_listing_it_already_has() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "root");
    let (sink, session) = opened(&repo).await;
    // The opening's reads first (`Opened` is too early), or this counts
    // them as the refresh's.
    sink.opened_graph(&session, 1).await;
    session.set_recording(Recording::WithBackground);
    // The wait reads past this index; the history stays for the failure message.
    let from = sink.events.lock().unwrap().len();

    session.refresh_refs();
    sink.wait_for("the refs answer", move |evs| {
        evs[from..]
            .iter()
            .any(|e| matches!(e, SessionEvent::RefsLoaded { .. }))
            .then_some(())
    })
    .await;
    let seen = sink.commands_since(0);
    assert!(
        !seen.iter().any(|c| c.contains("symbolic-ref")),
        "HEAD came out of the listing: {seen:?}"
    );
    assert!(
        !seen.iter().any(|c| c.contains("rev-parse --verify")),
        "and so did the commit it is on: {seen:?}"
    );
    session.close_and_wait().await;
}

/// Detached HEAD marks no ref in the listing, so it is asked for.
#[tokio::test(flavor = "multi_thread")]
async fn a_detached_head_is_still_read_correctly() {
    let mut repo = TestRepo::init();
    let root = repo.commit_file_id("f.txt", "0\n", "root");
    repo.commit_file("g.txt", "1\n", "second");
    repo.git(&["checkout", "--detach", &root]);

    let (sink, session) = opened(&repo).await;
    let head = sink
        .wait_for("the refs snapshot", |evs| {
            evs.iter().rev().find_map(|e| match e {
                SessionEvent::RefsLoaded { snapshot, .. } => snapshot.head.clone(),
                _ => None,
            })
        })
        .await;
    assert!(head.detached, "{head:?}");
    assert_eq!(head.branch, None);
    assert_eq!(head.oid.map(|o| o.to_hex()), Some(root));
    session.close_and_wait().await;
}

/// A read that finds nothing moved republishes the last snapshot, by
/// pointer: re-sorting every ref on every tick only to compare equal costs
/// in proportion to the refs (ci/baseline/code-costs-windows-x64.md).
#[tokio::test(flavor = "multi_thread")]
async fn an_unmoved_repository_republishes_the_snapshot_it_already_built() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "root");
    repo.git(&["branch", "side"]);
    let (sink, session) = opened(&repo).await;

    let latest = |sink: &CaptureSink| {
        sink.events
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find_map(|e| match e {
                SessionEvent::RefsLoaded { snapshot, .. } => Some(Arc::clone(snapshot)),
                _ => None,
            })
            .expect("a snapshot")
    };
    let settle = async |want: usize| {
        sink.wait_for("a refs snapshot", move |evs| {
            (evs.iter()
                .filter(|e| matches!(e, SessionEvent::RefsLoaded { .. }))
                .count()
                >= want)
                .then_some(())
        })
        .await
    };

    settle(1).await;
    let first = latest(&sink);
    let before = sink.count(|e| matches!(e, SessionEvent::RefsLoaded { .. }));

    session.refresh_refs();
    settle(before + 1).await;
    let again = latest(&sink);
    assert!(
        Arc::ptr_eq(&first, &again),
        "the same snapshot, not an equal one"
    );

    // A ref moving still rebuilds, and the sidebar is told.
    repo.git(&["branch", "-D", "side"]);
    let before = sink.count(|e| matches!(e, SessionEvent::RefsLoaded { .. }));
    session.refresh_refs();
    settle(before + 1).await;
    let after = latest(&sink);
    assert!(
        !Arc::ptr_eq(&first, &after),
        "a moved ref is a new snapshot"
    );
    assert_eq!(
        after.locals.len(),
        1,
        "and it is the repository as it stands: {:?}",
        after.locals
    );
    session.close_and_wait().await;
}

/// Once a refs read has said where HEAD is, the walk stops asking:
/// `symbolic-ref` and `rev-parse` would be two processes in front of the
/// first chunk of every rebuild.
#[tokio::test(flavor = "multi_thread")]
async fn the_walk_reads_head_from_the_refs_read_that_already_landed() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "root");
    let (sink, session) = opened(&repo).await;
    sink.opened_graph(&session, 1).await;
    // Recording starts after the opening, so the commands below are the refresh's.
    session.set_recording(Recording::WithBackground);

    // An external commit moves the refs, which is what rebuilds the graph.
    repo.commit_file("g.txt", "1\n", "second");
    session.refresh_refs();
    sink.settled_pass(2).await;

    let seen = sink.commands_since(0);
    assert!(
        seen.iter().any(|c| c.contains("log -z")),
        "the walk did run: {seen:?}"
    );
    assert!(
        !seen.iter().any(|c| c.contains("symbolic-ref")),
        "and did not ask where HEAD is: {seen:?}"
    );
    session.close_and_wait().await;
}

/// The remotes are not read once per refs listing: a poll tick that
/// finds nothing moved spawns no `git config` to re-read them. A write
/// puts the question back, because a write is what can add one.
#[tokio::test(flavor = "multi_thread")]
async fn the_remotes_are_read_once_until_something_could_have_changed_them() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "root");
    let (sink, session) = opened(&repo).await;
    sink.opened_graph(&session, 1).await;
    // Recording starts after the opening, so `reads` counts the work below.
    session.set_recording(Recording::WithBackground);

    let reads = |sink: &CaptureSink| {
        sink.commands_since(0)
            .iter()
            .filter(|c| c.contains("remote\\..*\\.(url|pushurl|fetch)"))
            .count()
    };
    // Counted in snapshots delivered, not time: a slow read still counts.
    let snapshots =
        |sink: &CaptureSink| sink.count(|e| matches!(e, SessionEvent::RefsLoaded { .. })) as u32;
    let settle = async |want: u32| {
        sink.wait_for("a refs snapshot", move |evs| {
            (evs.iter()
                .filter(|e| matches!(e, SessionEvent::RefsLoaded { .. }))
                .count() as u32
                >= want)
                .then_some(())
        })
        .await
    };

    // The opening already warmed it; an unchanged listing reuses that answer.
    let base = snapshots(&sink);
    session.refresh_refs();
    settle(base + 1).await;
    assert_eq!(reads(&sink), 0, "{:?}", sink.commands_since(0));

    // A write drops the answer; its post-write snapshot is the boundary
    // after the replacement read.
    let before_write = snapshots(&sink);
    session
        .submit(NameWrite::CreateBranch {
            name: "side".into(),
            start_point: None,
            switch_to: false,
        })
        .expect("accepted");
    write_result(&sink, OperationKind::Branch).await;
    settle(before_write + 1).await;
    assert_eq!(reads(&sink), 1, "{:?}", sink.commands_since(0));

    // Now nothing moves, and the listings that follow ask git nothing.
    let from = snapshots(&sink);
    for n in 1..=3 {
        session.refresh_refs();
        settle(from + n).await;
    }
    assert_eq!(
        reads(&sink),
        1,
        "still the one: {:?}",
        sink.commands_since(0)
    );
    session.close_and_wait().await;
}

/// A push mark written into the global configuration reaches the refs
/// snapshot by the poll: it moves no ref and leaves the repository's own
/// config (the one the remotes cache stats) untouched, so the status tick's
/// marks read has to notice (`RepoSession::note_push_default`). Without it
/// the toolbar names the old destination while the send obeys the new one.
#[tokio::test(flavor = "multi_thread")]
async fn a_global_mark_moved_in_a_terminal_reaches_the_snapshot() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "root");
    let exec = crate::support::exec::isolated_global(repo.global_config());
    let (sink, session) = opened_with(&repo, exec).await;
    sink.opened_graph(&session, 1).await;
    session.set_recording(Recording::WithBackground);
    let listed = |sink: &CaptureSink| {
        sink.commands_since(0)
            .iter()
            .filter(|c| c.contains("remote\\..*\\.(url|pushurl|fetch)"))
            .count()
    };

    repo.git(&["config", "--global", "remote.pushDefault", "fork"]);

    poll_landed(&session).await;
    sink.wait_for("the global mark in the snapshot", |evs| {
        evs.iter()
            .any(|e| match e {
                SessionEvent::RefsLoaded { snapshot, .. } => snapshot
                    .marks
                    .origin
                    .push_default
                    .as_ref()
                    .is_some_and(|marked| marked.remote == "fork" && !marked.local),
                _ => false,
            })
            .then_some(())
    })
    .await;

    // The move re-read the remotes once; the next poll finds the held answer
    // equal and asks for no listing. Exactly one: the opening's boundary
    // leaves no remotes read in flight, so the move's forget is the only
    // invalidation and the listing behind it the only miss. A two is one of
    // those broken, and the commands say which — two listings either side of
    // a `config` read are a read an invalidation met part-way, which reads
    // again and caches nothing (`Derived::get_or_try_init`); two apart are a
    // second forget, the config stat taking the repository's own file for
    // moved (`forget_what_the_config_decides`). Neither is answered by
    // allowing two.
    assert_eq!(
        listed(&sink),
        1,
        "the global mark's move asked for one listing of the remotes: {:?}",
        sink.commands_since(0)
    );
    poll_landed(&session).await;
    assert_eq!(
        listed(&sink),
        1,
        "a settled mark is not re-read: {:?}",
        sink.commands_since(0)
    );
    session.close_and_wait().await;
}

/// A path changed on both sides has a row in each bucket, and each warns
/// about its own change: the index's for what a commit now would record,
/// the working tree's for what the next `git add` would — one mark per
/// side, not one per path.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_changed_on_both_sides_is_marked_once_per_side() {
    use platitude_core::eol::{Eol, Notice};
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "one\ntwo\n", "root");
    // Every line's ending flips in the index, and flips back in the tree.
    std::fs::write(repo.path.join("f.txt"), "one\r\ntwo\r\n").expect("rewrite with CRLF");
    repo.git(&["add", "--", "f.txt"]);
    std::fs::write(repo.path.join("f.txt"), "one\ntwo\n").expect("rewrite with LF");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    let marks = sink
        .wait_for("both sides warned about", |events| {
            events.iter().rev().find_map(|e| match e {
                SessionEvent::StatusLoaded { eol_marks, .. } if eol_marks.len() == 2 => {
                    Some(eol_marks.iter().cloned().collect::<Vec<_>>())
                }
                _ => None,
            })
        })
        .await;
    let side = |staged: bool| {
        marks
            .iter()
            .find(|mark| mark.staged == staged && mark.path == "f.txt")
            .unwrap_or_else(|| {
                panic!(
                    "the mark on the {} side: {marks:?}",
                    if staged { "index" } else { "tree" }
                )
            })
    };
    assert_eq!(
        side(true).notice,
        Notice::Flipped {
            from: Eol::Lf,
            to: Eol::Crlf
        },
        "the index's: what a commit now would record"
    );
    assert_eq!(
        side(false).notice,
        Notice::Flipped {
            from: Eol::Crlf,
            to: Eol::Lf
        },
        "the tree's: what the next add would"
    );
    session.close_and_wait().await;
}

/// The marks read the bytes, past a text conversion that fails: a
/// textconv describes what it prints, and one that fails would fail every
/// read of the pending change, a tracked file's and a new one's alike.
#[tokio::test(flavor = "multi_thread")]
async fn a_failing_textconv_leaves_the_marks_to_the_bytes() {
    use platitude_core::eol::{Eol, Notice};
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "one\ntwo\n", "root");
    repo.write_file("f.txt", "one\r\ntwo\r\n");
    repo.write_file("new.txt", "a\r\nb\nc\n");
    repo.write_file(".git/info/attributes", "*.txt diff=boom\n");
    repo.git(&["config", "diff.boom.textconv", "false"]);
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    let marks = sink
        .wait_for("both files marked", |events| {
            events.iter().rev().find_map(|e| match e {
                SessionEvent::StatusLoaded { eol_marks, .. } if eol_marks.len() == 2 => {
                    Some(eol_marks.iter().cloned().collect::<Vec<_>>())
                }
                _ => None,
            })
        })
        .await;
    let notice = |path: &str| {
        marks
            .iter()
            .find(|mark| mark.path == path && !mark.staged)
            .map(|mark| mark.notice.clone())
    };
    assert_eq!(
        notice("f.txt"),
        Some(Notice::Flipped {
            from: Eol::Lf,
            to: Eol::Crlf
        })
    );
    assert_eq!(
        notice("new.txt"),
        Some(Notice::Mixed {
            lines: 1,
            added: Eol::Crlf,
            file: Eol::Lf
        })
    );
    session.close_and_wait().await;
}

/// The marks of a status read, once it carries `count` of them.
async fn marks_of(sink: &CaptureSink, count: usize) -> Vec<platitude_core::session::EolMark> {
    sink.wait_for("the pending files marked", |events| {
        events.iter().rev().find_map(|e| match e {
            SessionEvent::StatusLoaded { eol_marks, .. } if eol_marks.len() == count => {
                Some(eol_marks.iter().cloned().collect::<Vec<_>>())
            }
            _ => None,
        })
    })
    .await
}

/// The marks' two diffs among the commands from event `from` on; a new
/// file's patch is read with `--no-index`.
fn pending_diffs(sink: &CaptureSink, from: usize) -> Vec<String> {
    sink.commands_since(from)
        .into_iter()
        .filter(|c| c.contains("--no-ext-diff --no-textconv") && !c.contains("--no-index"))
        .collect()
}

/// A tree with no new file is not walked for one: the read of untracked
/// files is of the ones the status listed, and with none listed git is not
/// asked — `ls-files --others` goes through every directory of the tree.
#[tokio::test(flavor = "multi_thread")]
async fn a_tree_with_no_new_file_is_not_walked_for_one() {
    use platitude_core::eol::{Eol, Notice};
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "one\ntwo\n", "root");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    session.set_recording(Recording::WithBackground);

    repo.write_file("f.txt", "one\r\ntwo\r\n");
    poll_landed(&session).await;
    let marks = marks_of(&sink, 1).await;
    assert_eq!(
        marks[0].notice,
        Notice::Flipped {
            from: Eol::Lf,
            to: Eol::Crlf
        }
    );
    let walked: Vec<String> = sink
        .commands_since(0)
        .into_iter()
        .filter(|c| c.contains("--others"))
        .collect();
    assert_eq!(
        walked,
        Vec::<String>::new(),
        "no file is new, so none is asked about"
    );
    session.close_and_wait().await;
}

/// A new file is asked about by name, so git goes to it alone.
#[tokio::test(flavor = "multi_thread")]
async fn a_new_file_is_asked_about_by_name() {
    use platitude_core::eol::{Eol, Notice};
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "one\ntwo\n", "root");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    session.set_recording(Recording::WithBackground);

    repo.write_file("deep/new file.txt", "a\r\nb\nc\n");
    poll_landed(&session).await;
    let marks = marks_of(&sink, 1).await;
    assert_eq!(
        (marks[0].path.as_str(), &marks[0].notice),
        (
            "deep/new file.txt",
            &Notice::Mixed {
                lines: 1,
                added: Eol::Crlf,
                file: Eol::Lf
            }
        )
    );
    let asked: Vec<String> = sink
        .commands_since(0)
        .into_iter()
        .filter(|c| c.contains("--others"))
        .collect();
    assert!(
        !asked.is_empty() && asked.iter().all(|c| c.contains("deep/new file.txt")),
        "the new file is named to the read: {asked:?}"
    );
    session.close_and_wait().await;
}

/// Each pending diff is read only where the status lists a change on its
/// side: the working tree's by name — unnamed, git stats every tracked
/// file — and the index's not at all while nothing is staged.
#[tokio::test(flavor = "multi_thread")]
async fn each_pending_diff_is_read_only_where_the_status_lists_a_change() {
    let mut repo = TestRepo::init();
    repo.commit_file("deep/f one.txt", "one\ntwo\n", "root");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    session.set_recording(Recording::WithBackground);

    repo.write_file("deep/f one.txt", "one\r\ntwo\r\n");
    poll_landed(&session).await;
    let marks = marks_of(&sink, 1).await;
    assert!(!marks[0].staged, "the tree's side: {marks:?}");
    let tree = pending_diffs(&sink, 0);
    assert!(
        !tree.is_empty()
            && tree
                .iter()
                .all(|c| !c.contains("--cached") && c.contains("deep/f one.txt")),
        "the working tree's side alone, by name: {tree:?}"
    );

    let from = sink.events.lock().unwrap().len();
    repo.git(&["add", "--", "deep/f one.txt"]);
    poll_landed(&session).await;
    sink.wait_for("the mark on the index's side", |events| {
        events.iter().rev().find_map(|e| match e {
            SessionEvent::StatusLoaded { eol_marks, .. }
                if eol_marks.len() == 1 && eol_marks[0].staged =>
            {
                Some(())
            }
            _ => None,
        })
    })
    .await;
    let index = pending_diffs(&sink, from);
    assert!(
        !index.is_empty() && index.iter().all(|c| c.contains("--cached")),
        "the index's side alone: {index:?}"
    );
    session.close_and_wait().await;
}

/// A file renamed in the working tree and added in intent alone (`git add
/// -N`) is one rename to git, both of its names handed to the read: by the
/// new one alone its lines are all a new file's, warned about against its
/// neighbours though not one of them changed.
#[tokio::test(flavor = "multi_thread")]
async fn a_rename_in_the_working_tree_is_not_read_as_a_new_file() {
    let mut repo = TestRepo::init();
    for n in 0..3 {
        repo.write_file(&format!("{n}.txt"), "one\ntwo\n");
    }
    repo.write_file("old.txt", "x\r\ny\r\nz\r\n");
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "the neighbours"]);
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;

    std::fs::rename(repo.path.join("old.txt"), repo.path.join("new.txt")).expect("rename");
    repo.git(&["add", "--intent-to-add", "--", "new.txt"]);
    poll_landed(&session).await;
    let marks = sink
        .wait_for("the rename listed", |events| {
            events.iter().rev().find_map(|e| match e {
                SessionEvent::StatusLoaded {
                    status, eol_marks, ..
                } if status.items.iter().any(|item| item.path() == "new.txt") => {
                    Some(Arc::clone(eol_marks))
                }
                _ => None,
            })
        })
        .await;
    assert!(marks.is_empty(), "no line of the file changed: {marks:?}");
    session.close_and_wait().await;
}

/// A conflict stands on the working tree's side alone: git prints a patch
/// of its own for the file one side deleted, and of a path without a merged
/// entry the index's diff says only that.
#[tokio::test(flavor = "multi_thread")]
async fn a_conflict_is_read_on_the_working_trees_side_alone() {
    use platitude_core::eol::{Eol, Notice};
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "one\ntwo\n", "root");
    repo.git(&["switch", "-c", "other"]);
    repo.git(&["rm", "--", "f.txt"]);
    repo.git(&["commit", "-m", "the file deleted"]);
    repo.git(&["switch", "main"]);
    repo.commit_file("f.txt", "one\ntwo\nthree\n", "the file changed");
    repo.git_expect_failure(&["merge", "other"]);
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    session.set_recording(Recording::WithBackground);

    repo.write_file("f.txt", "one\r\ntwo\r\nthree\r\n");
    poll_landed(&session).await;
    let marks = marks_of(&sink, 1).await;
    assert_eq!(
        (&marks[0].notice, marks[0].staged),
        (
            &Notice::Flipped {
                from: Eol::Lf,
                to: Eol::Crlf
            },
            false
        )
    );
    assert_eq!(
        pending_diffs(&sink, 0)
            .into_iter()
            .filter(|c| c.contains("--cached"))
            .collect::<Vec<_>>(),
        Vec::<String>::new(),
        "nothing is staged, so the index's side is not read"
    );
    session.close_and_wait().await;
}

/// The baselines behind a status read ask git only for the neighbours: what
/// git's settings and the paths' attributes decide was read for the whole
/// pass, and a pass over files in several directories lists the index once.
#[tokio::test(flavor = "multi_thread")]
async fn the_baselines_of_one_read_ask_the_settings_once() {
    use platitude_core::eol::{Eol, Notice};
    let mut repo = TestRepo::init();
    for dir in ["a", "b"] {
        for n in 0..3 {
            repo.write_file(&format!("{dir}/{n}.txt"), "one\ntwo\n");
        }
    }
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "the neighbours"]);
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    session.set_recording(Recording::WithBackground);

    repo.write_file("a/new.txt", "x\r\ny\r\n");
    repo.write_file("b/new.txt", "x\r\ny\r\n");
    poll_landed(&session).await;
    let marks = marks_of(&sink, 2).await;
    for mark in &marks {
        assert!(
            matches!(&mark.notice, Notice::NewFile { eol: Eol::Crlf, .. }),
            "a new file against its neighbours: {mark:?}"
        );
    }
    let commands = sink.commands_since(0);
    let count = |what: &str| commands.iter().filter(|c| c.contains(what)).count();
    assert_eq!(
        count("--others"),
        1,
        "the one poll is one pass of marks: {commands:?}"
    );
    assert_eq!(
        count("check-attr -z text eol"),
        1,
        "the attributes are read for the pass, not again per baseline: {commands:?}"
    );
    assert_eq!(
        count("autocrlf"),
        1,
        "the setting is the session's one read: {commands:?}"
    );
    // Three neighbours are fewer than a baseline may read, so each pair
    // widens to the whole index — the same list for both.
    assert_eq!(
        commands
            .iter()
            .filter(|c| c.ends_with("ls-files -z"))
            .count(),
        1,
        "the index is listed once for the pass: {commands:?}"
    );
    session.close_and_wait().await;
}

/// A new file whose ending git decides is not measured against its
/// neighbours: what goes into the index cannot disagree with them.
#[tokio::test(flavor = "multi_thread")]
async fn a_new_file_git_decides_the_ending_of_goes_unmarked() {
    let mut repo = TestRepo::init();
    repo.write_file(".gitattributes", "decided/* text\n");
    for dir in ["decided", "open"] {
        for n in 0..3 {
            repo.write_file(&format!("{dir}/{n}.txt"), "one\ntwo\n");
        }
    }
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-m", "the neighbours"]);
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;

    repo.write_file("decided/new.txt", "x\r\ny\r\n");
    repo.write_file("open/new.txt", "x\r\ny\r\n");
    poll_landed(&session).await;
    let marked = sink
        .wait_for("the new files listed", |events| {
            events.iter().rev().find_map(|e| match e {
                SessionEvent::StatusLoaded {
                    status, eol_marks, ..
                } if status.untracked().count() == 2 => Some(
                    eol_marks
                        .iter()
                        .map(|mark| mark.path.clone())
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
        })
        .await;
    assert_eq!(marked, ["open/new.txt"]);
    session.close_and_wait().await;
}

/// The line-ending setting written into this repository's own file
/// reaches the notices by the poll. The settings screen writes it outside
/// the session (`models::line_endings`), like `git config core.autocrlf` in
/// a terminal, so the per-tick config stat has to notice it
/// (`RepoSession::forget_what_the_config_decides`); without that the
/// repository keeps warning about files git now converts.
#[tokio::test(flavor = "multi_thread")]
async fn the_line_ending_setting_written_beside_the_session_reaches_the_notices() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "one\ntwo\n", "root");
    // Every line's ending flips: warned about from the patch bytes alone,
    // and silenced by the setting.
    std::fs::write(repo.path.join("f.txt"), "one\r\ntwo\r\n").expect("rewrite with CRLF");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    // The last status read: the one sent before any marks were settled
    // also says nothing.
    let marked = |events: &[SessionEvent]| {
        events.iter().rev().find_map(|e| match e {
            SessionEvent::StatusLoaded { eol_marks, .. } => Some(eol_marks.len()),
            _ => None,
        })
    };
    sink.wait_for("the flip warned about", |evs| {
        (marked(evs) == Some(1)).then_some(())
    })
    .await;

    repo.git(&["config", "--local", "core.autocrlf", "true"]);
    poll_landed(&session).await;

    sink.wait_for("the notice withdrawn", |evs| {
        (marked(evs) == Some(0)).then_some(())
    })
    .await;
    session.close_and_wait().await;
}

/// A file already modified and saved over again from outside — another
/// editor, a terminal — prints the same status line, and the poll reads
/// its line-ending marks again all the same: the working tree's change is
/// part of what the poll weighs (`joins::status_key`), so the mark says
/// what the file holds now, not what it held.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_saved_over_in_place_is_marked_for_what_it_holds_now() {
    use platitude_core::eol::{Eol, Notice};
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "a\nb\nc\nd\ne\n", "root");
    // One line lands with the other ending.
    std::fs::write(repo.path.join("f.txt"), "a\nb\nc\r\nd\ne\n").expect("one CRLF line");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    // The tree's mark on f.txt as the last status read said it.
    let said = |events: &[SessionEvent]| {
        events.iter().rev().find_map(|e| match e {
            SessionEvent::StatusLoaded { eol_marks, .. } => Some(
                eol_marks
                    .iter()
                    .find(|mark| mark.path == "f.txt" && !mark.staged)
                    .map(|mark| mark.notice.clone()),
            ),
            _ => None,
        })
    };
    let lines = |lines: u32| {
        Some(Some(Notice::Mixed {
            lines,
            added: Eol::Crlf,
            file: Eol::Lf,
        }))
    };
    sink.wait_for("one line warned about", |evs| {
        (said(evs) == lines(1)).then_some(())
    })
    .await;
    // A poll over the tree as it was first: the opening's reads leave the
    // marks to be read again once (`forget_eol_derived`), and this is that
    // once — the next is weighed on what moved alone. Without it the
    // overwrite below would be read on that staleness and pass with no
    // stat in the status key.
    poll_landed(&session).await;
    assert_eq!(
        said(&sink.events.lock().unwrap()),
        lines(1),
        "nothing moved, nothing new to say"
    );

    // A second line with the other ending: git's status line is the same.
    std::fs::write(repo.path.join("f.txt"), "a\nb\r\nc\r\nd\ne\n").expect("two CRLF lines");
    poll_landed(&session).await;
    sink.wait_for("two lines warned about", |evs| {
        (said(evs) == lines(2)).then_some(())
    })
    .await;
    session.close_and_wait().await;
}

/// Whether git normalises line endings is repository configuration, so
/// concurrent diff reads share one in-flight settings query.
#[tokio::test(flavor = "multi_thread")]
async fn concurrent_diffs_share_the_line_ending_setting_read() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.commit_file("b.txt", "two\n", "second");
    let (sink, session) = opened(&repo).await;
    // The reader's tail (the eol forget bumps the `Derived` generation)
    // runs after the snapshot events, and a diff racing it reads git twice.
    sink.opening_settled(&session).await;
    session.set_recording(Recording::WithBackground);

    let head = platitude_core::Oid::from_hex_str(&repo.git(&["rev-parse", "HEAD"])).unwrap();
    let parent = platitude_core::Oid::from_hex_str(&repo.git(&["rev-parse", "HEAD^"])).unwrap();
    let file = |path: &str| DiffTarget::Commit {
        oid: head,
        parent: Some(parent),
        path: path.to_string(),
        orig_path: None,
    };

    // The first read is held where it asks for the setting, so the second
    // meets it in flight. Both read: the row the reader left is dropped only
    // after its ask (`RepoSession::diff_epoch`).
    let mut first = Box::pin(session.read_diff_asked(file("a.txt"), 0));
    assert!(
        crate::support::wait::poll_once(&mut first).is_pending(),
        "the first read is waiting on the reads it shares"
    );
    session.load_diff_asked(file("b.txt"), 0);
    assert_eq!(
        crate::support::wait::bounded("the row the reader left", first).await,
        DiffReadOutcome::Overtaken
    );
    sink.wait_for("the diff the reader stayed on", |events| {
        events
            .iter()
            .any(|event| {
                matches!(event, SessionEvent::DiffLoaded { target, .. }
                    if matches!(target, DiffTarget::Commit { path: seen, .. }
                        if seen == "b.txt"))
            })
            .then_some(())
    })
    .await;

    let reads = sink
        .commands_since(0)
        .iter()
        .filter(|c| c.contains("autocrlf"))
        .count();
    assert_eq!(reads, 1, "{:?}", sink.commands_since(0));
    session.close_and_wait().await;
}

/// A file git's attributes send through Git LFS says so with its diff,
/// whether or not Git LFS runs here (the isolated config defines no
/// filter): the pane offers it whole only. A file beside it does not.
#[tokio::test(flavor = "multi_thread")]
async fn a_diff_of_a_file_through_git_lfs_says_so() {
    let mut repo = TestRepo::init();
    repo.commit_file(
        ".gitattributes",
        "*.psd filter=lfs diff=lfs merge=lfs -text\n",
        "lfs",
    );
    repo.commit_file("art/cover.psd", "8BPS cover v1\n", "cover");
    repo.commit_file("notes.txt", "one\n", "notes");
    repo.write_file("art/cover.psd", "8BPS cover v2\n");
    repo.write_file("notes.txt", "two\n");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;

    let lfs_of = |path: &'static str| {
        move |events: &[SessionEvent]| {
            events.iter().find_map(|event| match event {
                SessionEvent::DiffLoaded {
                    target: DiffTarget::Unstaged { path: seen },
                    patches,
                    ..
                } if seen == path => Some(patches.iter().map(|p| p.lfs).collect::<Vec<_>>()),
                _ => None,
            })
        }
    };
    session.load_diff_asked(
        DiffTarget::Unstaged {
            path: "art/cover.psd".to_string(),
        },
        0,
    );
    assert_eq!(
        sink.wait_for("the picture file's diff", lfs_of("art/cover.psd"))
            .await,
        [true]
    );
    session.load_diff_asked(
        DiffTarget::Unstaged {
            path: "notes.txt".to_string(),
        },
        0,
    );
    assert_eq!(
        sink.wait_for("the text file's diff", lfs_of("notes.txt"))
            .await,
        [false]
    );
    session.close_and_wait().await;
}

/// An ask about a delete no newer one stopped is answered, a failed read
/// included — as "cannot say". The row draws that like a merged branch, so
/// this event is the only place the two are told apart.
#[tokio::test(flavor = "multi_thread")]
async fn an_ask_about_a_delete_is_answered_even_where_the_read_fails() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.git(&["branch", "topic"]);

    let (sink, session) = opened(&repo).await;

    session.check_branch_delete("topic".into());
    assert_eq!(
        branch_delete_answer(&sink, "topic").await,
        Some(true),
        "a branch its reference point reaches deletes quietly"
    );

    // git resolves no such name and leaves with 128, which is neither of
    // the two answers `merge-base --is-ancestor` gives.
    session.check_branch_delete("gone".into());
    assert_eq!(
        branch_delete_answer(&sink, "gone").await,
        None,
        "the failed read answered instead of going quiet"
    );
    session.close_and_wait().await;
}

/// The answer to one `check_branch_delete`, waited for by the name it echoes.
async fn branch_delete_answer(sink: &CaptureSink, branch: &str) -> Option<bool> {
    sink.wait_for("BranchDeleteChecked", |evs| {
        evs.iter().find_map(|e| match e {
            SessionEvent::BranchDeleteChecked {
                branch: named,
                merged,
            } if named == branch => Some(*merged),
            _ => None,
        })
    })
    .await
}

/// Worktree reads take different times, and the pane shows the worktree
/// stepped onto last.
#[tokio::test(flavor = "multi_thread")]
async fn the_worktree_asked_about_last_is_the_one_the_pane_is_handed() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "one\n", "root");
    let first = repo.path.parent().expect("a parent").join("first-worktree");
    let second = repo
        .path
        .parent()
        .expect("a parent")
        .join("second-worktree");
    repo.git(&["worktree", "add", "--detach", &first.to_string_lossy()]);
    repo.git(&["worktree", "add", "--detach", &second.to_string_lossy()]);
    std::fs::write(first.join("f.txt"), "first\n").expect("write the first worktree's file");
    std::fs::write(second.join("f.txt"), "second\n").expect("write the second worktree's file");

    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    let at = |p: &std::path::Path| p.to_string_lossy().to_string();
    session.read_carried_status(at(&first), "first-worktree".to_string());
    session.read_carried_status(at(&second), "second-worktree".to_string());

    let carried = sink
        .wait_for("the worktree the pane is showing", |events| {
            events
                .iter()
                .filter_map(|e| match e {
                    SessionEvent::CarriedStatusLoaded { name, .. } => Some(name.clone()),
                    _ => None,
                })
                .next_back()
        })
        .await;
    assert_eq!(
        carried, "second-worktree",
        "the read the reader stepped off was left on screen"
    );
    // Passed before it starts: the second ask takes the slot on the caller's
    // thread, so the worktree stepped off spends no `status` (`session::latest`).
    let names: Vec<String> = sink
        .events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            SessionEvent::CarriedStatusLoaded { name, .. } => Some(name.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        names,
        vec!["second-worktree".to_string()],
        "the worktree the reader stepped off answered as well"
    );
    session.close_and_wait().await;
}
