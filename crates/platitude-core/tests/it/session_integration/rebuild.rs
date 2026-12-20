//! When a pass rebuilds the graph, and when it leaves the one on screen
//! alone.

use std::sync::Arc;

use crate::support::TestRepo;
use crate::support::graph::SeenRow;
use crate::support::remote::far;
use crate::support::rename_held::renaming_head_beside;
use crate::support::session::{
    CaptureSink, TestSession, end_of, is_refs_spawn, is_status_spawn, is_stream_event,
    is_walk_spawn, open_unawaited, opened, pass_of, scenario, whatever_at, write_answer,
    write_settled,
};
use crate::support::wait::bounded;
use platitude_core::OperationKind;
use platitude_core::session::{NameWrite, RuleBook, TreeWrite};
use platitude_core::session::{Recording, RefreshOutcome, RepoSession, SessionEvent, SessionSink};

/// Committing also turns the tree clean (the WIP row goes); reacting to
/// that apart from the write would stream the graph twice.
#[tokio::test(flavor = "multi_thread")]
async fn a_write_rebuilds_the_graph_once() {
    let mut repo = TestRepo::init();
    repo.commit_file("root.txt", "0\n", "root");
    repo.write_file("new.txt", "content\n");

    let (sink, session) = open_unawaited(&repo);
    // Root + WIP row settled, so every later stream event reacts to a write.
    sink.opened_graph(&session, 2).await;

    let stop = platitude_core::integrate::StopSeen::default();
    session
        .submit(TreeWrite::StageAll { stop: stop.clone() })
        .expect("accepted");
    let commit = session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            stop,
            message: "add new file".into(),
            options: platitude_core::commit::CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit was accepted");
    // Settled is the end of the commit's refresh: the reads behind it, the
    // rebuild included, have published.
    assert_eq!(write_settled(&sink, commit).await, [], "every read landed");

    {
        let events = sink.events.lock().unwrap();
        let stage_at = position_of(&events, OperationKind::Stage).expect("stage finished");
        let commit_at = position_of(&events, OperationKind::Commit).expect("commit finished");
        let settled_at = events
            .iter()
            .position(|e| matches!(e, SessionEvent::WriteSettled { id, .. } if *id == commit))
            .expect("the commit settled");
        assert_eq!(
            log_starts(&events[stage_at..commit_at]),
            0,
            "staging left the tree dirty, so the graph did not change"
        );
        assert_eq!(
            log_starts(&events[commit_at..settled_at]),
            0,
            "the rebuild replaces atomically; it never resets and re-streams"
        );
        assert_eq!(
            events[commit_at..settled_at]
                .iter()
                .filter(|e| matches!(e, SessionEvent::LogReplaced { .. }))
                .count(),
            1,
            "the commit replaced the rebuilt graph exactly once"
        );
    }
    session.close_and_wait().await;
}

/// Opens `scenario()` and returns the stream-event baseline once the
/// opening graph and snapshot reads have answered.
async fn settled_graph() -> (TestRepo, Arc<CaptureSink>, TestSession, usize) {
    let (repo, _) = scenario();
    let (sink, session) = open_unawaited(&repo);
    sink.opened_graph(&session, 5).await;
    let baseline = sink.count(is_stream_event);
    (repo, sink, session, baseline)
}

/// A background rebuild that finds nothing changed stays silent, or every
/// quiet refresh flickers the graph.
#[tokio::test(flavor = "multi_thread")]
async fn background_refresh_swaps_only_on_change() {
    let (mut repo, sink, session, baseline) = settled_graph().await;

    let quiet = crate::support::wait::bounded(
        "the tracked graph refresh",
        session.refresh_log_tracked().outcome(),
    )
    .await;
    assert_eq!(quiet, RefreshOutcome::Unchanged);
    assert_eq!(
        sink.count(is_stream_event),
        baseline,
        "an unchanged rebuild stayed silent: {:?}",
        sink.events.lock().unwrap()
    );

    // History moved outside: one `LogReplaced` with every row, so the
    // consumer never holds an empty model.
    repo.commit_file("h.txt", "x\n", "outside commit");
    let changed = crate::support::wait::bounded(
        "the tracked graph refresh",
        session.refresh_log_tracked().outcome(),
    )
    .await;
    assert_eq!(changed, RefreshOutcome::Changed);
    {
        let events = sink.events.lock().unwrap();
        let after: Vec<&SessionEvent> = events
            .iter()
            .filter(|e| is_stream_event(e))
            .skip(baseline)
            .collect();
        assert_eq!(after.len(), 1, "one event for the whole change: {after:?}");
        match after[0] {
            SessionEvent::LogReplaced {
                generation, rows, ..
            } => {
                assert!(*generation > 0);
                assert_eq!(rows.len(), 6, "the replacement carries the whole graph");
            }
            other => panic!("expected LogReplaced, got {other:?}"),
        }
    }
    session.close_and_wait().await;
}

/// A ref moved outside the session points at commits this graph never
/// walked, so the refs read has to rebuild — chips alone cannot show them.
/// Unmoved refs stay silent.
#[tokio::test(flavor = "multi_thread")]
async fn an_external_ref_move_rebuilds_the_graph() {
    let (mut repo, sink, session, baseline) = settled_graph().await;
    // Whether the opening's own stream started before the tracked refresh
    // took it over is the scheduler's call, so streams count from here.
    let opened_at = sink.events.lock().unwrap().len();

    let quiet_refs = sink.count(|event| matches!(event, SessionEvent::RefsLoaded { .. }));
    session.refresh_refs();
    sink.wait_for("the unchanged refs read", |events| {
        (events
            .iter()
            .filter(|event| matches!(event, SessionEvent::RefsLoaded { .. }))
            .count()
            > quiet_refs)
            .then_some(())
    })
    .await;
    assert_eq!(
        sink.count(is_stream_event),
        baseline,
        "unchanged refs requested no graph refresh"
    );

    // Now main moves under the session, with the working tree clean on
    // both sides: nothing but the refs can report this.
    repo.commit_file("outside.txt", "x\n", "outside commit");
    session.refresh_refs();
    sink.settled_pass(6).await;
    {
        let events = sink.events.lock().unwrap();
        let replacements = events[..]
            .iter()
            .skip_while(|e| !matches!(e, SessionEvent::LogReplaced { rows, .. } if rows.len() == 6))
            .filter(|e| matches!(e, SessionEvent::LogReplaced { .. }))
            .count();
        assert_eq!(
            replacements,
            1,
            "the moved ref rebuilt once: {:?}",
            events[..].iter().collect::<Vec<_>>()
        );
        assert_eq!(
            log_starts(&events[opened_at..]),
            0,
            "the rebuild replaced in place: nothing has streamed since the opening"
        );
    }
    session.close_and_wait().await;
}

/// Chips are diffed against the graph on screen, so they are only sent for
/// that one. A rebuild landing mid-read shifts every row (the WIP row goes
/// on top), and chips numbered before it land on other commits — for good,
/// since the session believes them drawn.
///
/// The hook holds the read at the sink call that publishes its snapshot
/// while the test rebuilds under it.
// `worker_threads = 2`: the hook below parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn chips_read_from_one_graph_do_not_land_on_another() {
    let mut repo = TestRepo::init();
    let root = repo.commit_file_id("f.txt", "0\n", "root");
    repo.commit_file("f.txt", "1\n", "middle");
    let head = repo.commit_file_id("f.txt", "2\n", "head");

    let (sink, session) = open_unawaited(&repo);
    sink.opened_graph(&session, 3).await;

    // Something for the read to find on the graph's last row: a chip that
    // travels as a diff.
    repo.git(&["tag", "v2", &root]);

    let release = sink.park_once("the refs read", |e| {
        matches!(e, SessionEvent::RefsLoaded { snapshot, .. }
            if snapshot.tags.iter().any(|t| t.short == "v2"))
    });
    session.refresh_refs();
    sink.wait_for("the read reached the window", |events| {
        events
            .iter()
            .any(|event| {
                matches!(event, SessionEvent::RefsLoaded { snapshot, .. }
                    if snapshot.tags.iter().any(|tag| tag.short == "v2"))
            })
            .then_some(())
    })
    .await;

    // With the read held, dirtying the tree puts the WIP row on top and
    // shifts every row that read numbered.
    repo.write_file("f.txt", "dirty\n");
    session.refresh_status();
    sink.wait_for("the rebuild that adds the WIP row", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::LogReplaced { rows, .. } if rows.len() == 4))
            .then_some(())
    })
    .await;
    release.send(()).expect("let the read finish");

    sink.wait_for("the tag chips on the rebuilt graph", |evs| {
        let rows = crate::support::replay_graph(evs);
        rows.values()
            .any(|row| row.oid_hex == root && row.labels.iter().any(|label| label.text == "v2"))
            .then_some(())
    })
    .await;

    {
        let events = sink.events.lock().unwrap();
        let rows = crate::support::replay_graph(&events[..]);
        let wearing = |name: &str| -> Vec<&str> {
            rows.values()
                .filter(|seen| seen.labels.iter().any(|l| l.text == name))
                .map(|seen| seen.oid_hex.as_str())
                .collect()
        };
        assert_eq!(
            wearing("v2"),
            vec![root.as_str()],
            "the tag reached the commit it names, and only it: {rows:?}"
        );
        assert_eq!(
            wearing("main"),
            vec![head.as_str()],
            "and the branch stayed where it was: {rows:?}"
        );
    }
    session.close_and_wait().await;
}

/// A pass superseded before it could start leaves the graph alone: both
/// entry points cancel the running token before spawning, so a late reset
/// is dropped. Clearing would wipe the record a rebuild compares against,
/// numbering later chip diffs for a graph nobody was shown.
///
/// Held under the graph lock, the losing pass cannot reach its reset
/// before the cancel that supersedes it.
// `worker_threads = 2`: the hook below parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pass_nobody_asked_for_any_more_leaves_the_graph_alone() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "root");
    repo.commit_file("f.txt", "1\n", "middle");
    repo.commit_file("f.txt", "2\n", "head");

    let (sink, session) = open_unawaited(&repo);
    sink.opened_graph(&session, 3).await;

    // Park in the swap that adds the WIP row: it sends under the graph
    // lock, so everything else waits with the graph fully installed.
    let release = sink.park_once(
        "the graph swap",
        |e| matches!(e, SessionEvent::LogReplaced { rows, .. } if rows.len() == 4),
    );
    repo.write_file("f.txt", "dirty\n");
    session.refresh_status();
    sink.wait_for("the rebuild reached the window", |events| {
        events
            .iter()
            .any(|event| matches!(event, SessionEvent::LogReplaced { rows, .. } if rows.len() == 4))
            .then_some(())
    })
    .await;
    let settled = sink.count(|_| true);

    // Asked for, then superseded while it waits for the lock.
    session.restart_log();
    let refresh = session.refresh_log_tracked();
    release.send(()).expect("let the rebuild finish");
    assert_eq!(
        crate::support::wait::bounded("refresh", refresh.outcome()).await,
        RefreshOutcome::Unchanged
    );

    {
        let events = sink.events.lock().unwrap();
        let after: Vec<&SessionEvent> = events[settled..]
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    SessionEvent::LogStarted { .. } | SessionEvent::LogReplaced { .. }
                )
            })
            .collect();
        assert!(
            after.is_empty(),
            "nothing repainted the graph: {after:?}\nall: {:?}",
            events[settled..].iter().collect::<Vec<_>>()
        );

        let rows = crate::support::replay_graph(&events[..]);
        assert_eq!(rows.len(), 4, "the WIP row and three commits: {rows:?}");
    }
    session.close_and_wait().await;
}

/// One tick, one rebuild: an outside commit moves a ref *and* cleans the
/// tree, and the poll reads both.
///
/// Counted after `refresh_poll_tracked().outcome()`: the task closes the
/// tick, an unchanged one included, and the swap it asked for.
#[tokio::test(flavor = "multi_thread")]
async fn a_poll_rebuilds_the_graph_once() {
    let mut repo = TestRepo::init();
    repo.commit_file("root.txt", "0\n", "root");
    repo.write_file("new.txt", "content\n");

    let (sink, session) = open_unawaited(&repo);
    // root + WIP row.
    sink.opened_graph(&session, 2).await;

    let replacements = || sink.count(|e| matches!(e, SessionEvent::LogReplaced { .. }));
    let starts = || sink.count(|e| matches!(e, SessionEvent::LogStarted { .. }));
    let (quiet_replacements, quiet_starts) = (replacements(), starts());

    let idle =
        crate::support::wait::bounded("the tracked poll", session.refresh_poll_tracked().outcome())
            .await;
    assert_eq!(idle, RefreshOutcome::Unchanged);
    assert_eq!(
        crate::support::wait::bounded("the tracked poll", session.refresh_poll_tracked().outcome())
            .await,
        RefreshOutcome::Unchanged,
        "the completion returned the single-flight slot before waking us"
    );
    assert_eq!(
        (replacements(), starts()),
        (quiet_replacements, quiet_starts),
        "a poll over an unchanged repository stayed silent: {:?}",
        sink.events.lock().unwrap()
    );

    // Both signals move at once: `new.txt` becomes a commit, so the ref
    // advances and the WIP row goes away.
    repo.commit_file("new.txt", "content\n", "outside commit");
    let changed =
        crate::support::wait::bounded("the tracked poll", session.refresh_poll_tracked().outcome())
            .await;
    assert_eq!(changed, RefreshOutcome::Changed);
    assert_eq!(
        replacements(),
        quiet_replacements + 1,
        "the moved ref and the cleaned tree rebuilt once between them: {:?}",
        sink.events.lock().unwrap()
    );
    assert_eq!(
        starts(),
        quiet_starts,
        "the rebuild replaced in place; a poll never resets the graph"
    );
    session.close_and_wait().await;
}

/// One ask, one set of reads: a restart with tags runs two passes
/// (`restart_log`), the second the moment the first lands on an unmoved
/// repository, and re-asking there is a process launch apiece
/// (ci/baseline/code-costs-windows-x64.md).
///
/// `stash list` is the one of those reads that always goes to git (HEAD
/// comes from the refs read, `known_head_tip`), so counting it counts how
/// many times the pair asked.
#[tokio::test(flavor = "multi_thread")]
async fn the_two_passes_of_one_ask_read_the_stashes_once() {
    let (_repo, sink, session, _baseline) = settled_graph().await;
    // The baseline closed the opening's passes, so what is recorded from
    // here is this ask's.
    session.set_recording(Recording::WithBackground);
    let ran = |needle: &'static str| {
        sink.count(
            |e| matches!(e, SessionEvent::CommandStarted { display, .. } if display.contains(needle)),
        )
    };
    assert_eq!(ran("stash list"), 0, "nothing from before the baseline");

    // A new window is one ask and two passes, since the options carry tags
    // (`LogOptions::default`).
    session.set_log_limit(Some(platitude_core::session::DEFAULT_LOG_LIMIT + 1));
    crate::support::wait::bounded("the graph passes", session.wait_for_graph_passes()).await;

    assert_eq!(
        ran("log -z"),
        2,
        "the ask ran both of its passes: {:?}",
        sink.commands_since(0)
    );
    assert_eq!(
        ran("stash list"),
        1,
        "and read the stashes once between them: {:?}",
        sink.commands_since(0)
    );
    session.close_and_wait().await;
}

/// A rebuild taken over before it started does not walk: a cancelled pass
/// has nobody left to answer, and its walk would be read for nothing.
///
/// The opening hits this: its tag-inclusive pass waits out the tag-less one
/// (`restart_log`), and a walk left running there turns up after the
/// boundary meant to close the opening.
///
/// The single-threaded runtime makes the order a fact: a spawned pass is
/// not polled until this test awaits, so the second ask arrives first.
#[tokio::test]
async fn a_rebuild_taken_over_before_it_started_never_walks() {
    let (_repo, sink, session, _baseline) = settled_graph().await;
    // The baseline closed the opening's passes, so what the two asks below
    // spend is countable.
    session.set_recording(Recording::WithBackground);
    let walks = || {
        sink.count(
            |e| matches!(e, SessionEvent::CommandStarted { display, .. } if display.contains("log -z")),
        )
    };
    assert_eq!(walks(), 0, "nothing is recorded from before the baseline");

    let taken_over = session.refresh_log_tracked();
    let winner = session.refresh_log_tracked();
    assert_eq!(
        crate::support::wait::bounded("taken_over", taken_over.outcome()).await,
        RefreshOutcome::Cancelled,
        "the second ask owns the stream"
    );
    assert_eq!(
        crate::support::wait::bounded("winner", winner.outcome()).await,
        RefreshOutcome::Unchanged
    );
    crate::support::wait::bounded("the graph passes", session.wait_for_graph_passes()).await;
    assert_eq!(
        walks(),
        1,
        "only the pass that still owned the stream walked: {:?}",
        sink.commands_since(0)
    );
    session.close_and_wait().await;
}

/// Setting an upstream moves no ref (it is two config keys), but the
/// listing carries each branch's upstream and distance, which the badge and
/// chips are built from — a key over positions alone would republish the
/// snapshot from before the write.
#[tokio::test(flavor = "multi_thread")]
async fn setting_an_upstream_rebuilds_what_the_rows_read() {
    let mut origin = TestRepo::init();
    origin.commit_file("a.txt", "one\n", "root");
    origin.git(&["branch", "other"]);

    let mut work = TestRepo::init();
    let url = origin.file_url();
    work.git(&["remote", "add", "origin", &url]);
    work.git(&["fetch", "origin"]);
    work.git(&["checkout", "-b", "topic", "origin/main"]);

    let (sink, session) = opened(&work).await;
    sink.opening_snapshots().await;

    session
        .submit(NameWrite::SetUpstream {
            branch: "topic".into(),
            target: far("origin", "other"),
        })
        .expect("accepted");

    let upstream = sink
        .wait_for("the snapshot published after the upstream write", |evs| {
            let done = evs.iter().position(|e| match e {
                SessionEvent::WriteFinished {
                    kind: OperationKind::Branch,
                    error,
                    ..
                } => {
                    assert!(error.is_none(), "the write failed: {error:?}");
                    true
                }
                _ => false,
            })?;
            evs[done..].iter().find_map(|e| match e {
                SessionEvent::RefsLoaded { snapshot, .. } => Some(
                    snapshot
                        .local_named("topic")
                        .map(|branch| branch.upstream.as_str().to_string())
                        .unwrap_or_default(),
                ),
                _ => None,
            })
        })
        .await;

    assert_eq!(
        upstream, "origin/other",
        "the rows read what the write said, not what they read before it"
    );
    session.close_and_wait().await;
}

/// Taking an upstream off rebuilds the rows as setting one does, wherever
/// the upstream stands — a reading the listing shows, a branch here
/// (`remote = .`), or gone (git's `[gone]`) — the three the menu offers
/// it on (`menu::Row::UnsetUpstream`).
#[tokio::test(flavor = "multi_thread")]
async fn unsetting_an_upstream_rebuilds_what_the_rows_read() {
    let mut origin = TestRepo::init();
    origin.commit_file("a.txt", "one\n", "root");

    let mut work = TestRepo::init();
    let url = origin.file_url();
    work.git(&["remote", "add", "origin", &url]);
    work.git(&["fetch", "origin"]);
    work.git(&["checkout", "-b", "topic", "--track", "origin/main"]);
    work.git(&["branch", "--track", "stacked", "topic"]);
    work.git(&["branch", "stale"]);
    work.git(&["config", "branch.stale.remote", "origin"]);
    work.git(&["config", "branch.stale.merge", "refs/heads/nowhere"]);

    let (sink, session) = opened(&work).await;
    let opening = sink
        .wait_for("the opening listing", |evs| evs.iter().find_map(tracking))
        .await;
    let reads =
        |remote: &str, here: &str, gone: &str| Some([remote, here, gone].map(str::to_string));
    assert_eq!(
        opening,
        [
            reads("origin/main", "", ""),
            reads("", "topic", ""),
            reads("", "", "origin/nowhere"),
        ]
    );

    for branch in UNSET {
        let id = session
            .submit(NameWrite::UnsetUpstream {
                branch: branch.into(),
            })
            .map(|asked| asked.id)
            .expect("accepted");
        assert_eq!(write_answer(&sink, id).await, None, "{branch}: git took it");
        assert_eq!(write_settled(&sink, id).await, []);
    }
    // Settled is after the refs read the write asked for.
    let left = sink
        .wait_for("the listing after the writes", |evs| {
            evs.iter().rev().find_map(tracking)
        })
        .await;
    let nothing = reads("", "", "");
    assert_eq!(
        left,
        [nothing.clone(), nothing.clone(), nothing],
        "none tracks anything now"
    );
    for branch in UNSET {
        for field in ["remote", "merge"] {
            let key = format!("branch.{branch}.{field}");
            assert!(!work.git_ok(&["config", "--get", &key]), "{key}");
        }
    }
    session.close_and_wait().await;
}

/// The branches [`unsetting_an_upstream_rebuilds_what_the_rows_read`]
/// takes the upstream off.
const UNSET: [&str; 3] = ["topic", "stacked", "stale"];

/// What each of [`UNSET`] is measured against in a listing: the reading
/// the listing has, the branch here, and the gone name.
fn tracking(event: &SessionEvent) -> Option<[Option<[String; 3]>; 3]> {
    let SessionEvent::RefsLoaded { snapshot, .. } = event else {
        return None;
    };
    Some(UNSET.map(|name| {
        snapshot.local_named(name).map(|branch| {
            [
                &branch.upstream,
                &branch.upstream_local,
                &branch.upstream_gone,
            ]
            .map(|named| named.as_str().to_string())
        })
    }))
}

/// A repository opened while HEAD's branch is being renamed: a walk asks git
/// for HEAD where that is on a branch gone, as in a repository with no
/// commits, and draws no history. The first refs listing finds HEAD on the
/// new name, and the history is walked behind it — also where that listing
/// was asked for ahead of the walk, as one queued for a process is. No status
/// speaks of HEAD beside it: git refuses the setting.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_opening_midway_of_a_rename_walks_the_history_behind_its_first_listing() {
    let (mut repo, history) = on_topic();
    repo.git(&["config", "status.aheadBehind", "bogus"]);
    let (held, git) = renaming_head_beside(&repo, "topic", "topic-two").await;

    let (sink, session, release) = opening_with_reads_held(&repo).await;
    let opening = sink
        .wait_for("the opening's walk", |evs| evs.iter().find_map(pass_of))
        .await;
    session.restart_log();
    let behind = sink
        .pass_after("a walk behind the listing's ask", opening.generation)
        .await;
    assert_eq!(
        (opening.total, behind.total),
        (0, 0),
        "HEAD was on no commit"
    );
    drop(held);
    git.join().expect("the rename landed");
    release.send(()).expect("let the reads go");

    let rows = drawn_behind_the_reads(&sink, &session).await;
    assert_eq!(oids(&rows), history);
    assert!(
        rows[0].labels.iter().any(|label| label.text == "topic-two"),
        "{rows:?}"
    );
    session.close_and_wait().await;
}

/// A status read midway of that rename, which answers ahead of the first
/// listing, does not put HEAD on no commit: it waits for the listing, and the
/// history is walked from the commit that one has.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_status_from_midway_of_a_rename_leaves_an_opening_its_history() {
    let (repo, history) = on_topic();
    let (held, git) = renaming_head_beside(&repo, "topic", "topic-two").await;

    let (sink, session, release) = opening_with_reads_held(&repo).await;
    let drawn = sink
        .wait_for("the opening's walk", |evs| evs.iter().find_map(pass_of))
        .await;
    assert_eq!(drawn.total, 0, "HEAD was on no commit");
    session.refresh_status();
    sink.wait_for("the status from midway", |evs| {
        let ended = end_of(is_status_spawn);
        evs.iter().any(ended).then_some(())
    })
    .await;
    drop(held);
    git.join().expect("the rename landed");
    release.send(()).expect("let the reads go");

    let rows = drawn_behind_the_reads(&sink, &session).await;
    assert_eq!(oids(&rows), history);
    let told_without_a_commit = sink.count(
        |event| matches!(event, SessionEvent::HeadObserved { head, .. } if head.oid.is_none()),
    );
    assert_eq!(told_without_a_commit, 0);
    session.close_and_wait().await;
}

/// A commit made outside behind the opening's walks and ahead of its first
/// refs listing, which has no earlier one to find it by, is drawn.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_commit_made_behind_the_openings_walk_is_drawn_behind_its_first_listing() {
    let mut repo = TestRepo::init();
    let root = repo.commit_file_id("f.txt", "0\n", "root");

    let (sink, session, release) = opening_with_reads_held(&repo).await;
    // Both passes: the one that paints, and the one with the tags.
    sink.wait_for("the opening's walks", |evs| {
        let walks: Vec<_> = evs
            .iter()
            .filter(|e| is_walk_spawn(e))
            .filter_map(|e| match e {
                SessionEvent::CommandStarted { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        let ended = evs.iter().filter(
            |e| matches!(e, SessionEvent::CommandFinished { id, .. } if walks.contains(id)),
        );
        (ended.count() == 2).then_some(())
    })
    .await;
    let made = repo.commit_file_id("f.txt", "1\n", "made meanwhile");
    release.send(()).expect("let the reads go");

    let rows = drawn_behind_the_reads(&sink, &session).await;
    assert_eq!(oids(&rows), [made, root]);
    session.close_and_wait().await;
}

/// Two commits with HEAD on `topic`, and what the graph draws of them.
fn on_topic() -> (TestRepo, [String; 2]) {
    let mut repo = TestRepo::init();
    let root = repo.commit_file_id("f.txt", "0\n", "root");
    let head = repo.commit_file_id("f.txt", "1\n", "second");
    repo.git(&["switch", "-q", "-c", "topic"]);
    (repo, [head, root])
}

/// A session opening on `repo` with its snapshot reads held where they ask
/// for the refs — before git is, and ahead of the status, which the same
/// task reads — while its walk goes on; and what lets them go.
async fn opening_with_reads_held(
    repo: &TestRepo,
) -> (Arc<CaptureSink>, TestSession, std::sync::mpsc::Sender<()>) {
    let sink = CaptureSink::over(&repo.path);
    let release = sink.park_once("the opening's reads", is_refs_spawn);
    let session = RepoSession::open_recording(
        crate::support::exec::isolated(),
        tokio::runtime::Handle::current(),
        whatever_at(&repo.path),
        Arc::clone(&sink) as Arc<dyn SessionSink>,
        None,
        RuleBook::default(),
        Recording::WithBackground,
    );
    let session = TestSession::new(session);
    sink.wait_for("the listing asked for", |evs| {
        evs.iter().any(is_refs_spawn).then_some(())
    })
    .await;
    (sink, session, release)
}

/// The graph on screen, from the top, once the reads the opening holds and
/// the walk they ask for are over.
async fn drawn_behind_the_reads(sink: &CaptureSink, session: &TestSession) -> Vec<SeenRow> {
    bounded("the opening's reads", session.wait_for_snapshot_reads()).await;
    bounded("the graph behind them", session.wait_for_graph_passes()).await;
    let rows = crate::support::replay_graph(&sink.events.lock().unwrap());
    rows.into_values().collect()
}

fn oids(rows: &[SeenRow]) -> Vec<&str> {
    rows.iter().map(|row| row.oid_hex.as_str()).collect()
}

fn position_of(events: &[SessionEvent], kind: OperationKind) -> Option<usize> {
    events
        .iter()
        .position(|e| matches!(e, SessionEvent::WriteFinished { kind: got, .. } if *got == kind))
}

fn log_starts(events: &[SessionEvent]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, SessionEvent::LogStarted { .. }))
        .count()
}
