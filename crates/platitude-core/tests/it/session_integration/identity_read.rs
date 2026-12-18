//! The identity read again where git may answer otherwise than at the
//! opening (`RepoSession::refresh_author`): HEAD on another branch — an
//! `includeIf "onbranch:"` follows it, also between two branches on one
//! commit, which moves no HEAD — and a refresh asked by hand, since one
//! set in a terminal moves no ref.

use crate::support::TestRepo;
use crate::support::session::opened;
use crate::support::wait::bounded;
use platitude_core::session::SessionEvent;

/// The addresses the identity reads answered with, in the order they came.
fn read_addresses(events: &[SessionEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::AuthorLoaded { config } => config.identity.email.clone(),
            _ => None,
        })
        .collect()
}

/// Waits until the last identity read answered `email`.
fn last_read(email: &'static str) -> impl Fn(&[SessionEvent]) -> Option<()> {
    move |events| (read_addresses(events).last().map(String::as_str) == Some(email)).then_some(())
}

#[tokio::test]
async fn the_identity_is_read_again_where_head_switches_branch() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    std::fs::write(
        repo.path.join(".git").join("onbranch.inc"),
        "[user]\n\temail = topic@example.com\n",
    )
    .expect("the included file");
    // A path relative to the file naming it: `.git/onbranch.inc`.
    repo.git(&[
        "config",
        "--local",
        "includeIf.onbranch:topic.path",
        "onbranch.inc",
    ]);
    let (sink, session) = opened(&repo).await;
    sink.wait_for("the identity on main", last_read("test@example.com"))
        .await;
    // A status before the switch, so the one after it shows another branch.
    bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;

    repo.git(&["switch", "--quiet", "--create", "topic"]);
    bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;
    sink.wait_for("the identity on topic", last_read("topic@example.com"))
        .await;
    session.close_and_wait().await;
}

/// Whether the last identity read found a committer git can record with.
fn committer_read(events: &[SessionEvent]) -> Option<bool> {
    events.iter().rev().find_map(|e| match e {
        SessionEvent::AuthorLoaded { config } => Some(config.recorded.committer.is_some()),
        _ => None,
    })
}

/// A rebase stopped on a conflict has HEAD detached, where an identity only
/// `includeIf "onbranch:"` gives is git's no longer: the read behind the
/// status that shows the stop says the committer is missing, which the
/// step's `--continue` needs (`identity::Needs::of_continue`) — the exit
/// card greys it off that read.
#[tokio::test]
async fn a_rebase_stopped_off_the_branch_reads_the_identity_the_branch_gave_gone() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "base\n", "base");
    repo.git(&["switch", "--quiet", "--create", "topic"]);
    repo.commit_file("a.txt", "topic\n", "topic");
    repo.git(&["switch", "--quiet", "main"]);
    repo.commit_file("a.txt", "main\n", "main");
    repo.git(&["switch", "--quiet", "topic"]);
    std::fs::write(
        repo.path.join(".git").join("onbranch.inc"),
        "[user]\n\tname = Topic\n\temail = topic@example.com\n",
    )
    .expect("the included file");
    repo.git(&["config", "--local", "--unset", "user.name"]);
    repo.git(&["config", "--local", "--unset", "user.email"]);
    repo.git(&["config", "--local", "user.useConfigOnly", "true"]);
    repo.git(&[
        "config",
        "--local",
        "includeIf.onbranch:topic.path",
        "onbranch.inc",
    ]);
    let (sink, session) = opened(&repo).await;
    sink.wait_for("the identity on topic", last_read("topic@example.com"))
        .await;
    bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;

    let dir = repo.path.clone();
    let out = repo.git_attempt(&dir, &["rebase", "main"]);
    assert!(!out.status.success(), "the rebase stops on the conflict");
    bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;
    sink.wait_for("the identity read off the branch", |evs| {
        (committer_read(evs) == Some(false)).then_some(())
    })
    .await;
    session.close_and_wait().await;
}

#[tokio::test]
async fn a_refresh_by_hand_reads_an_identity_set_in_a_terminal() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    let (sink, session) = opened(&repo).await;
    sink.wait_for("the identity as opened", last_read("test@example.com"))
        .await;

    repo.git(&["config", "--local", "user.email", "terminal@example.com"]);
    session.refresh_quick();
    sink.wait_for(
        "the identity set in a terminal",
        last_read("terminal@example.com"),
    )
    .await;
    session.close_and_wait().await;
}
