//! The branch HEAD is on renamed outside the window, read midway. git
//! points HEAD at the new name last, so for the length of the rename HEAD
//! names a branch that is gone, as in a repository with no commits: git
//! answers a status with every file as added, and there is no history to
//! walk. Neither is what a read goes by, while a branch really gone from
//! under HEAD is told at the same read.

use std::sync::Arc;

use crate::support::TestRepo;
use crate::support::exec::beside;
use crate::support::rename_held::{Renaming, let_go_past, renaming_beside, renaming_head_beside};
use crate::support::session::{
    CaptureSink, TestSession, is_refs_spawn, opened, pass_of, poll_landed, quiet,
};
use crate::support::wait::bounded;
use platitude_core::refs::HeadState;
use platitude_core::session::{Recording, RepoSession, SessionEvent};

/// Two commits with HEAD on `topic`, opened, the opening's reads over and
/// the background ones recorded.
async fn on_topic() -> (TestRepo, Arc<CaptureSink>, TestSession) {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "a\n", "root");
    repo.commit_file("b.txt", "b\n", "second");
    repo.git(&["switch", "-q", "-c", "topic"]);
    let (sink, session) = opened(&repo).await;
    quiet(&sink, &session).await;
    session.set_recording(Recording::WithBackground);
    (repo, sink, session)
}

/// [`on_topic`] with the tree dirty already, HEAD then put on an orphan
/// branch: the tree stays dirty, so the status alone gives no reason to walk.
async fn dirty_on_an_orphan() -> (TestRepo, Arc<CaptureSink>, TestSession) {
    let (mut repo, sink, session) = on_topic().await;
    repo.write_file("new.txt", "new\n");
    let dirty = read(&sink, &session, RepoSession::refresh_status).await;
    assert_eq!(dirty.rows, [3], "the uncommitted row over both commits");
    repo.git(&["checkout", "-q", "--orphan", "fresh"]);
    (repo, sink, session)
}

/// A HEAD as the branch it names, and whether it has a commit.
type At = (String, bool);

fn at(branch: &str, born: bool) -> At {
    (branch.to_string(), born)
}

fn place(head: &HeadState) -> At {
    (head.branch.clone().unwrap_or_default(), head.oid.is_some())
}

/// What the reads asked for were heard to do and to say.
#[derive(Debug, Default, PartialEq, Eq)]
struct Heard {
    statuses: usize,
    listings: usize,
    /// Each report of HEAD.
    observed: Vec<At>,
    /// Each status sent, as its HEAD and how many files it lists.
    told: Vec<(At, usize)>,
    /// Each snapshot sent, as its HEAD, the branch it marks as the one
    /// HEAD is on, and the name `topic` answers to.
    sent: Vec<(At, Option<String>, Option<String>)>,
    /// The rows of each graph put up.
    rows: Vec<u32>,
}

fn is_status_spawn(event: &SessionEvent) -> bool {
    matches!(
        event,
        SessionEvent::CommandStarted { display, .. } if display.contains("status --porcelain")
    )
}

/// `ask` made, and everything it led to landed.
async fn read(
    sink: &CaptureSink,
    session: &TestSession,
    ask: impl FnOnce(&Arc<RepoSession>),
) -> Heard {
    let from = sink.events.lock().unwrap().len();
    ask(session);
    bounded("the reads asked for", session.wait_for_snapshot_reads()).await;
    bounded("the graph behind them", session.wait_for_graph_passes()).await;
    let mut heard = Heard::default();
    for event in &sink.events.lock().unwrap()[from..] {
        heard.statuses += usize::from(is_status_spawn(event));
        heard.listings += usize::from(is_refs_spawn(event));
        heard.rows.extend(pass_of(event).map(|pass| pass.total));
        match event {
            SessionEvent::HeadObserved { head, .. } => heard.observed.push(place(head)),
            SessionEvent::StatusLoaded { status, .. } => {
                heard.told.push((place(&status.head()), status.items.len()));
            }
            SessionEvent::RefsLoaded { snapshot, .. } => {
                let marked = snapshot.locals.iter().find(|b| b.is_head);
                heard.sent.push((
                    snapshot.head.as_ref().map(place).unwrap_or_default(),
                    marked.map(|b| b.short.to_string()),
                    snapshot.renamed_to("topic").map(str::to_string),
                ));
            }
            _ => {}
        }
    }
    heard
}

/// `topic` renamed to `topic-two`, held before git writes the new name, or
/// with that written and HEAD still on the old one.
async fn held_midway(repo: &TestRepo, written: bool) -> Renaming {
    if written {
        renaming_head_beside(repo, "topic", "topic-two").await
    } else {
        renaming_beside(repo, "topic", "topic-two").await
    }
}

/// A status from inside the rename is not told: the refs are read, and the
/// status behind them has HEAD on the new name.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_status_read_midway_of_a_rename_is_not_told() {
    for written in [false, true] {
        let (repo, sink, session) = on_topic().await;
        let_go_past(&sink, held_midway(&repo, written).await, is_status_spawn, 1);
        let heard = read(&sink, &session, RepoSession::refresh_status).await;
        assert_eq!(
            heard.told,
            [(at("topic-two", true), 0)],
            "the new name written: {written}"
        );
        assert_eq!(heard.observed, [at("topic-two", true)]);
        assert_eq!(heard.rows, [] as [u32; 0], "the graph stands: {heard:?}");
        assert_eq!((heard.statuses, heard.listings), (2, 1));
        session.close_and_wait().await;
    }
}

/// A listing with the new name and HEAD still on the old one is taken
/// again, also where HEAD moves between the listing and the look at HEAD:
/// the one gone by marks the branch HEAD is on.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_listing_from_before_head_moves_is_not_sent() {
    for inside in [1, 3] {
        let (repo, sink, session) = on_topic().await;
        let_go_past(&sink, held_midway(&repo, true).await, is_refs_spawn, inside);
        let heard = read(&sink, &session, RepoSession::refresh_refs).await;
        let renamed = || Some("topic-two".to_string());
        assert_eq!(
            heard.sent,
            [(at("topic-two", true), renamed(), renamed())],
            "{inside} listings from before HEAD moves"
        );
        assert_eq!(heard.observed, [at("topic-two", true)]);
        assert_eq!(heard.rows, [] as [u32; 0], "the graph stands: {heard:?}");
        assert_eq!(heard.listings, inside + 1);
        session.close_and_wait().await;
    }
}

/// A rename that takes a step behind each listing — the new name written, its
/// line in the reflog, then HEAD moved — is listed to its end: the listing
/// with the new name is not the last for having been the one more behind a
/// branch gone.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_rename_moving_on_between_two_listings_is_listed_to_its_end() {
    let (mut repo, sink, session) = on_topic().await;
    let tip = repo.git(&["rev-parse", "topic"]);
    repo.git(&["update-ref", "-d", "refs/heads/topic"]);
    let (dir, steps) = (repo.path.clone(), Arc::clone(&sink));
    behind_the_next_listing(&sink, move || {
        let line = "Branch: renamed refs/heads/topic to refs/heads/topic-two";
        beside(
            &dir,
            &["update-ref", "-m", line, "refs/heads/topic-two", &tip],
        );
        behind_the_next_listing(&steps, move || {
            beside(&dir, &["symbolic-ref", "HEAD", "refs/heads/topic-two"]);
        });
    });
    let heard = read(&sink, &session, RepoSession::refresh_refs).await;
    let renamed = || Some("topic-two".to_string());
    assert_eq!(heard.sent, [(at("topic-two", true), renamed(), renamed())]);
    assert_eq!(heard.listings, 3);
    session.close_and_wait().await;
}

/// Runs `step` as the next refs listing `sink` hears of ends.
fn behind_the_next_listing(sink: &CaptureSink, step: impl FnOnce() + Send + 'static) {
    let listing = std::sync::Mutex::new(None);
    sink.hook_once(
        move |event| match event {
            SessionEvent::CommandStarted { id, .. } if is_refs_spawn(event) => {
                *listing.lock().unwrap() = Some(*id);
                false
            }
            SessionEvent::CommandFinished { id, .. } => *listing.lock().unwrap() == Some(*id),
            _ => false,
        },
        step,
    );
}

/// HEAD really on a branch with no commits — its own taken from under it,
/// an orphan begun — is told by the read that finds it, the status read
/// once more behind the refs, and the reads after cost one each again.
#[tokio::test(flavor = "multi_thread")]
async fn a_head_left_without_a_commit_is_told_at_the_same_read() {
    for (gone, on, listings) in [
        (&["update-ref", "-d", "refs/heads/topic"][..], "topic", 2),
        (&["checkout", "-q", "--orphan", "fresh"], "fresh", 1),
    ] {
        let (mut repo, sink, session) = on_topic().await;
        repo.git(gone);
        let heard = read(&sink, &session, RepoSession::refresh_status).await;
        assert_eq!(heard.told, [(at(on, false), 2)], "{gone:?}");
        assert_eq!(heard.observed, [at(on, false)]);
        assert_eq!((heard.statuses, heard.listings), (2, listings), "{gone:?}");

        let again = read(&sink, &session, RepoSession::refresh_status).await;
        assert_eq!(again.told, [(at(on, false), 2)]);
        assert_eq!((again.statuses, again.listings), (1, 0));
        session.close_and_wait().await;
    }
}

/// The history of a HEAD left without a commit goes at the same read where
/// the tree was dirty before too: the refs read under the status asks for the
/// walk.
#[tokio::test(flavor = "multi_thread")]
async fn a_dirty_tree_left_without_a_commit_loses_its_history_at_the_same_read() {
    let (_repo, sink, session) = dirty_on_an_orphan().await;
    let heard = read(&sink, &session, RepoSession::refresh_status).await;
    assert_eq!(heard.told, [(at("fresh", false), 3)]);
    assert_eq!(heard.rows, [1], "the uncommitted row alone: {heard:?}");
    session.close_and_wait().await;
}

/// The status behind that refs read fails: the history goes all the same,
/// since no later read finds those refs moved, and the next status is told.
///
/// `git status` refuses a `status.aheadBehind` it cannot read as a boolean,
/// and no other read asks for it.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_history_goes_with_heads_commit_where_the_status_behind_fails() {
    let (mut repo, sink, session) = dirty_on_an_orphan().await;
    let dir = repo.path.clone();
    behind_the_next_listing(&sink, move || {
        beside(&dir, &["config", "status.aheadBehind", "bogus"]);
    });
    let heard = read(&sink, &session, RepoSession::refresh_status).await;
    assert_eq!((heard.statuses, heard.listings), (2, 1));
    assert_eq!(heard.told, [] as [(At, usize); 0], "the second one failed");
    assert_eq!(heard.rows, [1], "the uncommitted row alone: {heard:?}");

    repo.git(&["config", "--unset", "status.aheadBehind"]);
    let again = read(&sink, &session, RepoSession::refresh_status).await;
    assert_eq!(again.told, [(at("fresh", false), 3)]);
    session.close_and_wait().await;
}

/// A git that never gets to HEAD's move (one killed there) leaves HEAD
/// without a commit: told once the read has listed its most, by one
/// listing after that, and back on a branch once HEAD is moved.
#[tokio::test(flavor = "multi_thread")]
async fn a_head_never_moved_is_told_as_it_stands() {
    let (repo, sink, session) = on_topic().await;
    let (held, git) = held_midway(&repo, true).await;
    let heard = read(&sink, &session, RepoSession::refresh_refs).await;
    assert_eq!(heard.observed, [at("topic", false)]);
    assert_eq!(heard.listings, 8);
    let again = read(&sink, &session, RepoSession::refresh_refs).await;
    assert_eq!(again.listings, 1);

    drop(held);
    git.join().expect("the rename landed");
    let from = sink.events.lock().unwrap().len();
    poll_landed(&session).await;
    let moved = sink.events.lock().unwrap()[from..]
        .iter()
        .filter_map(|e| match e {
            SessionEvent::HeadObserved { head, .. } => Some(place(head)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(moved, [at("topic-two", true)]);
    session.close_and_wait().await;
}
