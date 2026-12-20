//! A local branch renamed outside the window, told apart from one deleted
//! and another made on its commit by the new name's reflog: the snapshot
//! says which name an old one answers to now (`RefsSnapshot::renamed_to`),
//! so a menu standing on the old name can follow it. A listing from inside
//! the rename, which has the branch by neither name, is not the one a read
//! goes by.

use std::sync::Arc;

use crate::support::TestRepo;
use crate::support::rename_held::{renamed_past_listings, renaming_beside};
use crate::support::session::{
    CaptureSink, TestSession, is_refs_spawn, opened, poll_landed, quiet,
};
use platitude_core::session::{Recording, RefsSnapshot, SessionEvent};

/// What `answer` reads off the last snapshot `listing` holds for.
async fn read_off<T>(
    sink: &Arc<CaptureSink>,
    listing: impl Fn(&RefsSnapshot) -> bool,
    answer: impl Fn(&RefsSnapshot) -> T,
) -> T {
    sink.wait_for("a snapshot listing the branches", move |evs| {
        evs.iter().rev().find_map(|e| match e {
            SessionEvent::RefsLoaded { snapshot, .. } if listing(snapshot) => {
                Some(answer(snapshot))
            }
            _ => None,
        })
    })
    .await
}

/// The name `old` answers to in the last snapshot that lists `new` and
/// not `old`.
async fn answer_after(
    sink: &Arc<CaptureSink>,
    old: &'static str,
    new: &'static str,
) -> Option<String> {
    read_off(
        sink,
        move |s| s.local_named(new).is_some() && s.local_named(old).is_none(),
        move |s| s.renamed_to(old).map(str::to_string),
    )
    .await
}

fn with_topic() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "a\n", "root");
    repo.git(&["branch", "topic"]);
    repo
}

#[tokio::test(flavor = "multi_thread")]
async fn a_branch_renamed_outside_answers_to_its_new_name() {
    let mut repo = with_topic();
    let (sink, session) = opened(&repo).await;
    let before = read_off(
        &sink,
        |s| s.local_named("topic").is_some(),
        |s| s.renamed_to("topic").map(str::to_string),
    )
    .await;
    assert_eq!(before, None, "nothing renamed yet");

    repo.git(&["branch", "-m", "topic", "topic-two"]);
    poll_landed(&session).await;
    assert_eq!(
        answer_after(&sink, "topic", "topic-two").await.as_deref(),
        Some("topic-two"),
        "git's own reflog line says it was renamed"
    );
    session.close_and_wait().await;
}

/// The branch the worktree is on renamed the same way: HEAD goes along, and
/// the old name answers to the new one as well.
#[tokio::test(flavor = "multi_thread")]
async fn the_branch_the_tree_is_on_renamed_answers_too() {
    let mut repo = with_topic();
    repo.git(&["switch", "-q", "topic"]);
    let (sink, session) = opened(&repo).await;
    read_off(&sink, |s| s.local_named("topic").is_some(), |_| ()).await;
    repo.git(&["branch", "-m", "topic", "topic-two"]);
    poll_landed(&session).await;
    assert_eq!(
        answer_after(&sink, "topic", "topic-two").await.as_deref(),
        Some("topic-two")
    );
    session.close_and_wait().await;
}

/// Deleted and another made on the same commit between two reads: the same
/// listing as a rename, but the new name's reflog says it was made, not
/// renamed — the old name answers to nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_branch_deleted_and_another_made_on_its_commit_is_no_rename() {
    let mut repo = with_topic();
    let (sink, session) = opened(&repo).await;
    read_off(&sink, |s| s.local_named("topic").is_some(), |_| ()).await;

    repo.git(&["branch", "-D", "topic"]);
    repo.git(&["branch", "topic-two", "HEAD"]);
    poll_landed(&session).await;
    assert_eq!(answer_after(&sink, "topic", "topic-two").await, None);
    session.close_and_wait().await;
}

/// Renamed twice, a read between: both old names answer to the last one.
#[tokio::test(flavor = "multi_thread")]
async fn a_rename_of_a_rename_answers_with_the_last_name() {
    let mut repo = with_topic();
    let (sink, session) = opened(&repo).await;
    read_off(&sink, |s| s.local_named("topic").is_some(), |_| ()).await;

    repo.git(&["branch", "-m", "topic", "topic-two"]);
    poll_landed(&session).await;
    answer_after(&sink, "topic", "topic-two").await;
    repo.git(&["branch", "-m", "topic-two", "topic-three"]);
    poll_landed(&session).await;
    let last = read_off(
        &sink,
        |s| s.local_named("topic-three").is_some(),
        |s| {
            (
                s.renamed_to("topic").map(str::to_string),
                s.renamed_to("topic-two").map(str::to_string),
            )
        },
    )
    .await;
    assert_eq!(
        last,
        (
            Some("topic-three".to_string()),
            Some("topic-three".to_string())
        )
    );
    session.close_and_wait().await;
}

/// The old name made again is a branch of its own: it answers to itself,
/// not to the name it was renamed to.
#[tokio::test(flavor = "multi_thread")]
async fn an_old_name_made_again_is_a_branch_of_its_own() {
    let mut repo = with_topic();
    let (sink, session) = opened(&repo).await;
    read_off(&sink, |s| s.local_named("topic").is_some(), |_| ()).await;

    repo.git(&["branch", "-m", "topic", "topic-two"]);
    poll_landed(&session).await;
    answer_after(&sink, "topic", "topic-two").await;
    repo.git(&["branch", "topic", "HEAD"]);
    poll_landed(&session).await;
    let again = read_off(
        &sink,
        |s| s.local_named("topic").is_some() && s.local_named("topic-two").is_some(),
        |s| s.renamed_to("topic").map(str::to_string),
    )
    .await;
    assert_eq!(again, None);
    session.close_and_wait().await;
}

/// [`with_topic`] opened, the opening's reads over and the background ones
/// recorded.
async fn topic_listed() -> (TestRepo, Arc<CaptureSink>, TestSession) {
    let repo = with_topic();
    let (sink, session) = opened(&repo).await;
    quiet(&sink, &session).await;
    session.set_recording(Recording::WithBackground);
    (repo, sink, session)
}

/// One poll: the refs listings it took, and the snapshots it sent, each as
/// the branches it lists with the name `topic` answers to.
async fn polled(
    sink: &CaptureSink,
    session: &TestSession,
) -> (usize, Vec<(Vec<String>, Option<String>)>) {
    let from = sink.events.lock().unwrap().len();
    poll_landed(session).await;
    let events = sink.events.lock().unwrap();
    let events = &events[from..];
    let sent = events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::RefsLoaded { snapshot, .. } => Some((
                snapshot
                    .locals
                    .iter()
                    .map(|b| b.short.to_string())
                    .collect(),
                snapshot.renamed_to("topic").map(str::to_string),
            )),
            _ => None,
        })
        .collect();
    (events.iter().filter(|e| is_refs_spawn(e)).count(), sent)
}

/// A listing from inside the rename has the branch by neither name. The one
/// behind it has the new one, and is the first to be sent — and where a
/// `reference-transaction` hook keeps git inside for several listings, the
/// first behind those.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_rename_read_midway_answers_to_its_new_name() {
    for inside in [1, 3] {
        let (repo, sink, session) = topic_listed().await;
        renamed_past_listings(&repo, &sink, ("topic", "topic-two"), inside).await;
        let (listings, sent) = polled(&sink, &session).await;
        assert_eq!(
            sent,
            [(
                vec!["main".to_string(), "topic-two".to_string()],
                Some("topic-two".to_string())
            )],
            "{inside} listings from inside the rename"
        );
        assert_eq!(listings, inside + 1);
        session.close_and_wait().await;
    }
}

/// A rename no listing of one read sees the end of counts as the branch
/// gone, and its new name as a branch of its own.
#[tokio::test(flavor = "multi_thread")]
async fn a_rename_that_outlasts_the_read_is_a_branch_gone() {
    let (repo, sink, session) = topic_listed().await;
    let (held, git) = renaming_beside(&repo, "topic", "topic-two").await;
    let (_, sent) = polled(&sink, &session).await;
    assert_eq!(sent, [(vec!["main".to_string()], None)]);

    drop(held);
    git.join().expect("the rename landed");
    let (_, sent) = polled(&sink, &session).await;
    assert_eq!(
        sent,
        [(vec!["main".to_string(), "topic-two".to_string()], None)]
    );
    session.close_and_wait().await;
}

/// A branch deleted outside is listed for once more, in case it was being
/// renamed, and by no read after.
#[tokio::test(flavor = "multi_thread")]
async fn a_branch_deleted_outside_is_listed_for_once_more() {
    let (mut repo, sink, session) = topic_listed().await;
    repo.git(&["branch", "-D", "topic"]);
    let gone = || vec![(vec!["main".to_string()], None)];
    assert_eq!(polled(&sink, &session).await, (2, gone()));
    assert_eq!(polled(&sink, &session).await, (1, gone()));
    session.close_and_wait().await;
}
