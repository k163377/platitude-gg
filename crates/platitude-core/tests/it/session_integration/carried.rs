//! The other worktrees' rows against a real second worktree: the pass
//! that reads them, and what turning the worktrees off does to a pass in
//! flight.
//!
//! A slot the test holds keeps the pass on the queue, so the turning-off
//! lands on a pass that has begun and not yet read
//! (rules/core.md §非同期・並行テストの実装方針).

use std::sync::Arc;

use crate::support::TestRepo;
use crate::support::held_worktree::listed_path;
use crate::support::session::{CaptureSink, opened_with, scenario};
use crate::support::wait::bounded;
use platitude_core::process::{Limits, Pace, Priority, Slots};
use platitude_core::session::{CarriedOutcome, Recording, SessionEvent, WorktreesPace};

/// A second worktree of `repo` beside it, carrying an untracked
/// file — a row for the graph to draw, leashed to the commit both
/// worktrees stand on.
fn a_worktree_beside(repo: &mut TestRepo) {
    let worktree = repo.path.with_file_name("worktree");
    let at = worktree.to_string_lossy().into_owned();
    repo.git(&["worktree", "add", "-b", "worktree", &at]);
    std::fs::write(worktree.join("carried.txt"), "u\n").expect("a file in the worktree");
}

/// A picture's generation, and whether any of its rows is another worktree's.
fn worktree_drawn(event: &SessionEvent) -> Option<(u64, bool)> {
    crate::support::session::other_worktree_rows(event)
        .map(|(generation, rows)| (generation, !rows.is_empty()))
}

/// The generation of the first picture whose rows draw another worktree.
fn draws_a_worktree(events: &[SessionEvent]) -> Option<u64> {
    events
        .iter()
        .filter_map(worktree_drawn)
        .find_map(|(generation, drawn)| drawn.then_some(generation))
}

fn pass_draws_a_worktree(events: &[SessionEvent], generation: u64) -> bool {
    events
        .iter()
        .filter_map(worktree_drawn)
        .any(|(at, drawn)| at == generation && drawn)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_settled_graph_waits_for_carried_reads_and_their_applied_generation() {
    let (mut repo, _head) = scenario();
    a_worktree_beside(&mut repo);
    let slots = Arc::new(Slots::new(Limits {
        total: 1,
        reserve: 0,
    }));
    let exec = crate::support::exec::isolated().scheduled(Arc::clone(&slots));
    let (sink, session) = opened_with(&repo, exec).await;
    sink.opening_settled(&session).await;
    bounded(
        "the opening's carried read",
        session.wait_for_carried_pass(),
    )
    .await;
    let opened = bounded(
        "the opening's graph",
        session.refresh_log_tracked().outcome(),
    )
    .await;
    assert!(opened.landed());
    bounded("all opening graph passes", session.wait_for_graph_passes()).await;
    let before = sink.newest_picture().expect("the opening's last graph");
    assert!(session.graph_settled_at(before));

    // A counted read is already pending while its git is queued. The old graph still has a finished pass and its
    // own WIP row still agrees with its status; neither closes the other worktree's outstanding read.
    let held = bounded(
        "the test's git slot",
        slots.acquire(Priority::Interactive, Pace::Here),
    )
    .await
    .expect("a free slot");
    let path = repo.path.with_file_name("worktree").join("carried.txt");
    std::fs::remove_file(path).expect("the other worktree goes clean");
    let carried = session.refresh_carried().expect("a new carried pass");
    assert!(!session.graph_settled_at(before));
    drop(held);
    assert_eq!(
        bounded("the carried answer", carried.outcome()).await,
        CarriedOutcome::Landed { moved: true }
    );
    bounded("the carried owner leaving", session.wait_for_carried_pass()).await;
    // Laid again off the walk's record before the pass answered: no walk.
    let after = sink
        .picture_after("the graph without the carried row", before)
        .await;
    assert!(
        !session.graph_settled_at(before),
        "the consumer has not applied the replacement"
    );
    assert!(session.graph_settled_at(after));

    // The other ordering: an unchanged rebuild is counted before its worker starts, and closes without publishing
    // another generation — the walk finds the graph laid again its own. Its owner still has to leave before that
    // same applied graph is settled again.
    let held = bounded(
        "the test's git slot again",
        slots.acquire(Priority::Interactive, Pace::Here),
    )
    .await
    .expect("a free slot");
    let graph = session.refresh_log_tracked();
    assert!(!session.graph_settled_at(after));
    drop(held);
    assert!(
        bounded("the unchanged rebuild", graph.outcome())
            .await
            .landed()
    );
    bounded("the rebuild owner leaving", session.wait_for_graph_passes()).await;
    assert!(session.graph_settled_at(after));
    session.close_and_wait().await;
}

/// A pass that landed after the switch would put the worktree's row back up,
/// with the tick stopped and nothing left to take it down again.
#[tokio::test(flavor = "multi_thread")]
async fn a_pass_in_flight_when_the_worktrees_are_turned_off_lands_nothing() {
    let (mut repo, _head) = scenario();
    a_worktree_beside(&mut repo);
    let slots = Arc::new(Slots::new(Limits {
        total: 1,
        reserve: 0,
    }));
    let exec = crate::support::exec::isolated().scheduled(Arc::clone(&slots));
    let (sink, session) = opened_with(&repo, exec).await;
    sink.wait_for("a graph drawing the worktree's row", draws_a_worktree)
        .await;
    // Let the opening's pass and its walks land, so what follows is the
    // test's own subject.
    bounded(
        "the opening's pass over the worktrees",
        session.wait_for_carried_pass(),
    )
    .await;
    bounded("the opening's walks", session.wait_for_graph_passes()).await;
    let opened = sink.newest_picture().expect("the opening drew the graph");

    let held = bounded(
        "the test's own slot",
        slots.acquire(Priority::Interactive, Pace::Here),
    )
    .await
    .expect("the pool is free");
    let pass = session
        .refresh_carried()
        .expect("a pass begins: the worktrees are read and none is out");
    // The pass queued behind the held slot: the rows come down, laid again
    // off the walk's record with no git to wait for.
    session.set_worktrees_pace(WorktreesPace::Off);
    drop(held);
    assert_eq!(
        bounded("the pass", pass.outcome()).await,
        CarriedOutcome::Dropped,
        "the pass begun before the turning lands nothing"
    );
    let after = sink
        .picture_after("the graph without the worktree's row", opened)
        .await;
    {
        let events = sink.events.lock().unwrap();
        assert!(
            !pass_draws_a_worktree(&events, after),
            "the rows stayed down"
        );
    }
    bounded("the pass's end", session.wait_for_carried_pass()).await;
    assert!(
        session.refresh_carried().is_none(),
        "and no pass begins while the worktrees are off"
    );
    session.close_and_wait().await;
}

/// What the pane was handed, by worktree name, and whether each list was dirty.
fn handed_in(events: &[SessionEvent]) -> Vec<(String, bool)> {
    events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::CarriedStatusLoaded { name, status, .. } => {
                Some((name.clone(), status.is_dirty()))
            }
            _ => None,
        })
        .collect()
}

fn handed(sink: &CaptureSink, from: usize) -> Vec<(String, bool)> {
    handed_in(&sink.events.lock().unwrap()[from..])
}

/// Opened beside one worktree carrying a file, with the opening's pass over,
/// and the pane standing on that worktree with its own read in.
async fn standing_on_the_worktree(
    repo: &mut TestRepo,
    exec: platitude_core::process::GitExecutor,
) -> (Arc<CaptureSink>, crate::support::session::TestSession) {
    let (sink, session) = opened_with(repo, exec).await;
    sink.opening_settled(&session).await;
    bounded("the opening's pass", session.wait_for_carried_pass()).await;
    let at = listed_path(repo, "worktree").expect("the worktree is listed");
    session.read_carried_status(at, "worktree".into());
    sink.wait_for("the pane's own read", |events| {
        (!handed_in(events).is_empty()).then_some(())
    })
    .await;
    (sink, session)
}

/// The pass reads the worktree the pane stands on with the rest — the same
/// `status` — so it hands the pane its list, and the worktrees' tick reads
/// that worktree once, not once for the rows and again for the pane.
#[tokio::test(flavor = "multi_thread")]
async fn a_pass_hands_the_pane_the_worktree_it_stands_on() {
    let (mut repo, _head) = scenario();
    a_worktree_beside(&mut repo);
    let (sink, session) =
        standing_on_the_worktree(&mut repo, crate::support::exec::isolated()).await;

    session.set_recording(Recording::WithBackground);
    let from = sink.events.lock().unwrap().len();
    let pass = session.refresh_carried().expect("a pass begins");
    assert!(
        matches!(
            bounded("the pass", pass.outcome()).await,
            CarriedOutcome::Landed { .. }
        ),
        "the pass landed"
    );
    assert_eq!(handed(&sink, from), [("worktree".to_string(), true)]);
    let ran = sink.commands_since(from);
    assert_eq!(
        ran.iter()
            .filter(|c| c.contains("status --porcelain"))
            .count(),
        1,
        "{ran:#?}"
    );
    session.close_and_wait().await;
}

/// A worktree gone clean drops its row, yet the pane standing on it still
/// hears so: an empty list, handed before the pass leaves clean worktrees out.
#[tokio::test(flavor = "multi_thread")]
async fn a_worktree_gone_clean_is_handed_its_empty_list() {
    let (mut repo, _head) = scenario();
    a_worktree_beside(&mut repo);
    let (sink, session) =
        standing_on_the_worktree(&mut repo, crate::support::exec::isolated()).await;
    let worktree = repo.path.with_file_name("worktree");
    std::fs::remove_file(worktree.join("carried.txt")).expect("the worktree goes clean");

    let from = sink.events.lock().unwrap().len();
    let pass = session.refresh_carried().expect("a pass begins");
    bounded("the pass", pass.outcome()).await;
    assert_eq!(handed(&sink, from), [("worktree".to_string(), false)]);
    session.close_and_wait().await;
}

/// Another repository in the folder of a worktree of `repo`, its files in the
/// worktree's place. git lists the entry as before: it asks only whether a
/// `.git` is there.
fn another_repository_in(repo: &mut TestRepo, worktree: &std::path::Path) {
    std::fs::remove_dir_all(worktree).expect("the worktree's folder is cleared");
    repo.git(&["init", "-q", &worktree.to_string_lossy()]);
    std::fs::write(worktree.join("theirs.txt"), "t\n").expect("a file of the other repository");
}

/// A worktree's folder may hold another repository by now, or its `.git` be
/// gone and git answer from it for the repository around: what git says there
/// is no change of the worktree's, and no row of this repository's graph.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_that_is_no_worktree_any_more_draws_no_row() {
    let (mut turned, _head) = scenario();
    a_worktree_beside(&mut turned);
    let worktree = turned.path.with_file_name("worktree");
    another_repository_in(&mut turned, &worktree);

    let (mut without, _head) = scenario();
    let inside = without.path.join("inside");
    let at = inside.to_string_lossy();
    without.git(&["worktree", "add", "-b", "inside", &at]);
    // Locked, or git lists it as prunable: it looks at no locked one's folder.
    without.git(&["worktree", "lock", &at]);
    std::fs::remove_file(inside.join(".git")).expect("its .git goes");

    for (stands, repo) in [("another repository", turned), ("no .git", without)] {
        let (sink, session) = opened_with(&repo, crate::support::exec::isolated()).await;
        sink.opening_settled(&session).await;
        let pass = session.refresh_carried().expect("a pass begins");
        bounded("the pass", pass.outcome()).await;
        bounded("its drawing", session.wait_for_graph_passes()).await;
        assert_eq!(
            draws_a_worktree(&sink.events.lock().unwrap()),
            None,
            "{stands}"
        );
        session.close_and_wait().await;
    }
}

/// Nor is the pane handed what git says there: the row goes, and the page
/// lets go of the pane with it.
#[tokio::test(flavor = "multi_thread")]
async fn a_worktree_turned_into_another_repository_hands_the_pane_nothing() {
    let (mut repo, _head) = scenario();
    a_worktree_beside(&mut repo);
    let (sink, session) =
        standing_on_the_worktree(&mut repo, crate::support::exec::isolated()).await;
    let worktree = repo.path.with_file_name("worktree");
    another_repository_in(&mut repo, &worktree);

    let from = sink.events.lock().unwrap().len();
    let pass = session.refresh_carried().expect("a pass begins");
    assert_eq!(
        bounded("the pass", pass.outcome()).await,
        CarriedOutcome::Landed { moved: true },
        "the row goes"
    );
    assert_eq!(handed(&sink, from), []);
    session.close_and_wait().await;
}

/// A pass asked while the pane stood on one worktree, reading after it moved
/// to another, hands neither: not the worktree left — its files would show
/// under the other's name — and not the other, which the pane's own read
/// answers.
#[tokio::test(flavor = "multi_thread")]
async fn a_pass_hands_nothing_to_a_pane_that_moved_on() {
    let (mut repo, _head) = scenario();
    a_worktree_beside(&mut repo);
    let other = repo.path.with_file_name("other");
    let other_at = other.to_string_lossy().into_owned();
    repo.git(&["worktree", "add", "-b", "other", &other_at]);
    std::fs::write(other.join("other.txt"), "o\n").expect("a file in the other worktree");
    let slots = Arc::new(Slots::new(Limits {
        total: 1,
        reserve: 0,
    }));
    let exec = crate::support::exec::isolated().scheduled(Arc::clone(&slots));
    let (sink, session) = standing_on_the_worktree(&mut repo, exec).await;

    let from = sink.events.lock().unwrap().len();
    // The pass and the pane's next read queue behind the held slot, so the
    // pane has moved on before the pass reads anything.
    let held = bounded(
        "the test's own slot",
        slots.acquire(Priority::Interactive, Pace::Here),
    )
    .await
    .expect("the pool is free");
    let pass = session.refresh_carried().expect("a pass begins");
    let at = listed_path(&mut repo, "other").expect("the worktree is listed");
    session.read_carried_status(at, "other".into());
    drop(held);
    bounded("the pass", pass.outcome()).await;
    sink.wait_for("the pane's read of the other worktree", |events| {
        handed_in(&events[from..])
            .iter()
            .any(|(name, _)| name == "other")
            .then_some(())
    })
    .await;
    assert_eq!(handed(&sink, from), [("other".to_string(), true)]);
    session.close_and_wait().await;
}
