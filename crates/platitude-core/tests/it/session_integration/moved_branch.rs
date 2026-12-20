//! `Move <branch> to <remote branch>` (`TreeWrite::CheckoutMovingBranch`):
//! what it asks first, where it lands whatever is written to the branch and
//! to its start meanwhile, and what it says it wrote over.

use super::carry_move::colliding_branches;
use crate::support::TestRepo;
use crate::support::session::{CaptureSink, opened, write_answer, write_result};
use platitude_core::OperationKind;
use platitude_core::integrate::StopSeen;
use platitude_core::session::{SessionEvent, TreeWrite};

/// Walking away from `Move <branch> to <remote branch>?` costs the cherry-pick nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_that_has_to_ask_leaves_the_operation_standing() {
    let mut repo = colliding_branches();
    // `other` holds a commit `main` does not, so moving it onto `main`
    // would put that one out of reach: the case the question is for.
    repo.commit_file("both.txt", "ours\n", "main");
    repo.git_expect_failure(&["cherry-pick", "other"]);

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::CheckoutMovingBranch {
            local: "other".into(),
            start: "main".into(),
            leaving: Some(StopSeen::of("cherry-pick", 0, String::new())),
            agreed: None,
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Checkout).await, None);
    assert!(
        sink.count(|e| matches!(
            e,
            platitude_core::session::SessionEvent::MoveNeedsAsk { .. }
        )) > 0,
        "the move came back as a question"
    );
    assert!(
        repo.git(&["status", "--porcelain=v2"]).contains("u UU"),
        "and the pick it would have undone is still standing"
    );
    session.close_and_wait().await;
}

/// The question says how many commits the move takes off the branch — the
/// branch's own, whatever a tag of the same name points at.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_that_has_to_ask_counts_what_the_branch_loses() {
    let mut repo = colliding_branches();
    repo.git(&["switch", "other"]);
    repo.commit_file("more.txt", "more\n", "other again");
    repo.git(&["switch", "main"]);
    repo.git(&["tag", "other", "main"]);

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::CheckoutMovingBranch {
            local: "other".into(),
            start: "main".into(),
            leaving: None,
            agreed: None,
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Checkout).await, None);
    assert_eq!(
        sink.count(|e| matches!(
            e,
            platitude_core::session::SessionEvent::MoveNeedsAsk { lost: 2, .. }
        )),
        1,
        "the move came back as a question naming the two commits it would take off"
    );
    session.close_and_wait().await;
}

/// The last `Move <branch> to <remote branch>?` the session asked: how many commits, over which
/// two, and whether it asks to follow a start that moved on from where the
/// move landed.
fn last_asked(sink: &CaptureSink) -> (u32, platitude_core::session::MoveSeen, bool) {
    sink.events
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match e {
            SessionEvent::MoveNeedsAsk {
                lost, seen, follow, ..
            } => Some((*lost, *seen, *follow)),
            _ => None,
        })
        .expect("asked")
}

/// What the session said a landed move wrote over: the branch and how many
/// commits (`SessionEvent::MoveRanOver`).
fn ran_over(sink: &CaptureSink) -> Option<(String, u32)> {
    sink.events.lock().unwrap().iter().find_map(|e| match e {
        SessionEvent::MoveRanOver { local, count } => Some((local.clone(), *count)),
        _ => None,
    })
}

/// `other` moved onto `main`, answering the question with `agreed`.
fn moving_other(agreed: Option<platitude_core::session::MoveSeen>) -> TreeWrite {
    TreeWrite::CheckoutMovingBranch {
        local: "other".into(),
        start: "main".into(),
        leaving: None,
        agreed,
    }
}

/// The `Move <branch> to <remote branch>?` answer carries the two commits it showed: the move
/// lands on the one it moves onto whatever the branch holds by then — here
/// amended while the question stood, the same count over another commit —
/// and says what it wrote over beyond what the question showed, asking
/// nothing again.
#[tokio::test(flavor = "multi_thread")]
async fn an_agreed_move_lands_where_it_was_shown_and_says_what_more_it_took() {
    let mut repo = colliding_branches();
    let (sink, session) = opened(&repo).await;
    let asked_first = session.submit(moving_other(None)).expect("accepted").id;
    assert_eq!(write_answer(&sink, asked_first).await, None);
    let (lost, seen, follow) = last_asked(&sink);
    assert_eq!((lost, follow), (1, false), "a first asking");
    repo.git(&["switch", "other"]);
    repo.git(&["commit", "--amend", "-m", "other, amended"]);
    repo.git(&["switch", "main"]);
    let answer = session
        .submit(moving_other(Some(seen)))
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, answer).await, None);
    assert_eq!(asked(&sink), 1, "nothing asked again");
    assert_eq!(
        standing(&mut repo),
        (seen.onto.to_hex(), "other".to_string()),
        "moved onto the commit the question showed and landed on"
    );
    assert_eq!(
        ran_over(&sink),
        Some(("other".to_string(), 1)),
        "the amended commit it wrote over is said"
    );
    session.close_and_wait().await;
}

/// Where the move goes moving while the question stood — a fetch, here a
/// commit on `main` — changes neither of the two commits the answer agreed
/// to: the move lands on the one the question showed, then asks whether to
/// follow the start, naming it.
#[tokio::test(flavor = "multi_thread")]
async fn a_start_moved_while_the_question_stood_is_landed_short_of_and_asked_to_follow() {
    let mut repo = colliding_branches();
    let (sink, session) = opened(&repo).await;
    let asked_first = session.submit(moving_other(None)).expect("accepted").id;
    assert_eq!(write_answer(&sink, asked_first).await, None);
    let (_, seen, _) = last_asked(&sink);
    let later = repo.commit_file_id("later.txt", "later\n", "main, later");
    let answer = session
        .submit(moving_other(Some(seen)))
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, answer).await, None);
    assert_eq!(
        standing(&mut repo),
        (seen.onto.to_hex(), "other".to_string()),
        "landed on the commit the question showed"
    );
    let (lost, now, follow) = last_asked(&sink);
    assert_eq!(
        (lost, now.tip, now.onto.to_hex(), follow),
        (0, seen.onto, later, true),
        "asked to follow the start where it stands now"
    );
    session.close_and_wait().await;
}

/// An agreed move goes on whatever the branch holds: a commit written to it
/// from outside between the weighing and the move — held at the weighing's
/// count, and written as another tool would — leaves the held move reading
/// the branch again (`build::move_held`), goes with the move, and is said
/// once it landed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_commit_written_from_outside_mid_move_goes_with_it_and_is_said() {
    let mut repo = colliding_branches();
    let (sink, session) = opened(&repo).await;
    let asked_first = session.submit(moving_other(None)).expect("accepted").id;
    assert_eq!(write_answer(&sink, asked_first).await, None);
    let (_, seen, _) = last_asked(&sink);
    let tip = seen.tip.to_hex();
    let weighed = move |event: &SessionEvent| {
        matches!(event, SessionEvent::CommandStarted { display, .. }
            if display.starts_with("git rev-list --count") && display.contains(&tip))
    };
    let from = sink.events.lock().unwrap().len();
    let release = sink.park_once("the weighing", weighed.clone());
    let moving = session
        .submit(moving_other(Some(seen)))
        .expect("accepted")
        .id;
    sink.wait_for("the move weighing the branch", |events| {
        events[from..].iter().any(&weighed).then_some(())
    })
    .await;
    let outside = repo.git(&[
        "commit-tree",
        "-p",
        "other",
        "-m",
        "outside",
        "other^{tree}",
    ]);
    repo.git(&["update-ref", "refs/heads/other", &outside]);
    release.send(()).expect("the move is released");

    assert_eq!(write_answer(&sink, moving).await, None);
    assert_eq!(asked(&sink), 1, "nothing asked again");
    assert_eq!(
        standing(&mut repo),
        (seen.onto.to_hex(), "other".to_string()),
        "moved onto the commit the question showed and landed on"
    );
    assert_eq!(
        ran_over(&sink),
        Some(("other".to_string(), 1)),
        "the commit made from outside is said"
    );
    session.close_and_wait().await;
}

/// The `Move <branch> to <remote branch>?` questions asked so far.
fn asked(sink: &CaptureSink) -> usize {
    sink.count(|e| matches!(e, SessionEvent::MoveNeedsAsk { .. }))
}

/// Where the branch and HEAD stand.
fn standing(repo: &mut TestRepo) -> (String, String) {
    (
        repo.git(&["rev-parse", "other"]),
        repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]),
    )
}

/// An answer to other commits than the move finds is no answer, but a move
/// that takes nothing needs none: the branch moved while the question stood,
/// onto where the move goes, is moved and landed on unasked, as a first press
/// is.
#[tokio::test(flavor = "multi_thread")]
async fn an_agreed_move_whose_branch_moved_to_take_nothing_goes_unasked() {
    let mut repo = colliding_branches();
    let (sink, session) = opened(&repo).await;
    let asked_first = session.submit(moving_other(None)).expect("accepted").id;
    assert_eq!(write_answer(&sink, asked_first).await, None);
    let (_, seen, _) = last_asked(&sink);
    repo.git(&["branch", "--force", "other", "main"]);
    let answer = session
        .submit(moving_other(Some(seen)))
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, answer).await, None);
    assert_eq!(asked(&sink), 1, "nothing asked again");
    assert_eq!(
        standing(&mut repo),
        (repo.git(&["rev-parse", "main"]), "other".to_string()),
        "moved and landed on"
    );
    assert_eq!(ran_over(&sink), None, "nothing written over");
    session.close_and_wait().await;
}

/// `other` a commit off `main`'s parent, `main` one past it: moving `other`
/// onto `main` takes one, and `other` moved back to the parent takes none.
fn diverged_by_one() -> (TestRepo, String, String) {
    let mut repo = colliding_branches();
    let root = repo.git(&["rev-parse", "main"]);
    let later = repo.commit_file_id("later.txt", "later\n", "main, later");
    (repo, root, later)
}

/// The weighing of the move from `tip` onto `onto` (`commit::count_beyond`).
fn weighing(onto: &str, tip: &str) -> impl Fn(&SessionEvent) -> bool + Send + Clone + 'static {
    let range = format!("{onto}..{tip}");
    move |event: &SessionEvent| {
        matches!(event, SessionEvent::CommandStarted { display, .. }
            if display.starts_with("git rev-list --count") && display.contains(&range))
    }
}

/// A held move the branch moved under reads it again and goes on: moved
/// from outside, between the weighing and the move, back to a commit `main`
/// holds, it loses nothing past what the move onto `main` keeps.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_branch_moved_under_the_move_to_take_nothing_is_moved_unasked() {
    let (mut repo, root, later) = diverged_by_one();
    let (sink, session) = opened(&repo).await;
    let asked_first = session.submit(moving_other(None)).expect("accepted").id;
    assert_eq!(write_answer(&sink, asked_first).await, None);
    let (_, seen, _) = last_asked(&sink);
    let weighed = weighing(&later, &seen.tip.to_hex());
    let from = sink.events.lock().unwrap().len();
    let release = sink.park_once("the weighing", weighed.clone());
    let moving = session
        .submit(moving_other(Some(seen)))
        .expect("accepted")
        .id;
    sink.wait_for("the move weighing the branch", |events| {
        events[from..].iter().any(&weighed).then_some(())
    })
    .await;
    repo.git(&["update-ref", "refs/heads/other", &root]);
    release.send(()).expect("the move is released");

    assert_eq!(write_answer(&sink, moving).await, None);
    assert_eq!(asked(&sink), 1, "nothing asked again");
    assert_eq!(
        standing(&mut repo),
        (later, "other".to_string()),
        "moved and landed on"
    );
    assert_eq!(
        ran_over(&sink),
        None,
        "nothing past what main holds written over"
    );
    session.close_and_wait().await;
}

/// …but a branch that keeps moving under the move is asked about at the
/// second time, whatever the move would take: the move is not taken again
/// for as long as something outside writes the branch.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_branch_moved_under_the_move_twice_is_asked_about() {
    let (mut repo, root, later) = diverged_by_one();
    let (sink, session) = opened(&repo).await;
    let asked_first = session.submit(moving_other(None)).expect("accepted").id;
    assert_eq!(write_answer(&sink, asked_first).await, None);
    let (_, seen, _) = last_asked(&sink);
    let first = weighing(&later, &seen.tip.to_hex());
    let second = weighing(&later, &root);
    let from = sink.events.lock().unwrap().len();
    let release = sink.park_once("the first weighing", first.clone());
    let moving = session
        .submit(moving_other(Some(seen)))
        .expect("accepted")
        .id;
    sink.wait_for("the move weighing the branch", |events| {
        events[from..].iter().any(&first).then_some(())
    })
    .await;
    repo.git(&["update-ref", "refs/heads/other", &root]);
    let release_again = sink.park_once("the second weighing", second.clone());
    release.send(()).expect("the move is released");
    sink.wait_for("the move weighing the branch again", |events| {
        events[from..].iter().any(&second).then_some(())
    })
    .await;
    repo.git(&["update-ref", "refs/heads/other", &later]);
    release_again.send(()).expect("the move is released again");

    assert_eq!(write_answer(&sink, moving).await, None);
    assert_eq!(standing(&mut repo).1, "main", "nothing moved");
    let (lost, now, follow) = last_asked(&sink);
    assert_eq!(
        (lost, now.tip.to_hex(), follow),
        (0, later, false),
        "asked at the third weighing, taking nothing"
    );
    session.close_and_wait().await;
}

/// The branch HEAD stands on moves holding to no tip: a commit made on it in
/// this worktree between the weighing and the switch goes with the move, and
/// is said once the move landed, the discard log told
/// (`SessionEvent::MoveRanOver`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_move_of_the_current_branch_that_wrote_over_a_commit_says_so() {
    let mut repo = colliding_branches();
    repo.git(&["switch", "other"]);
    let (sink, session) = opened(&repo).await;
    let asked_first = session.submit(moving_other(None)).expect("accepted").id;
    assert_eq!(write_answer(&sink, asked_first).await, None);
    let (_, seen, _) = last_asked(&sink);
    let weighed = weighing(&seen.onto.to_hex(), &seen.tip.to_hex());
    let from = sink.events.lock().unwrap().len();
    let release = sink.park_once("the weighing", weighed.clone());
    let moving = session
        .submit(moving_other(Some(seen)))
        .expect("accepted")
        .id;
    sink.wait_for("the move weighing the branch", |events| {
        events[from..].iter().any(&weighed).then_some(())
    })
    .await;
    repo.commit_file("outside.txt", "outside\n", "outside");
    release.send(()).expect("the move is released");

    assert_eq!(write_answer(&sink, moving).await, None);
    assert_eq!(
        standing(&mut repo),
        (seen.onto.to_hex(), "other".to_string()),
        "moved and landed on"
    );
    assert_eq!(
        ran_over(&sink),
        Some(("other".to_string(), 1)),
        "the commit it wrote over is said"
    );
    session.close_and_wait().await;
}

/// A branch on the commit it goes to already is landed on, and nothing is
/// written over: the newest line of its reflog is an earlier write's — an
/// amend, whose new commit was pushed since, or an earlier move that took a
/// commit — and what that one replaced is no news, on the branch HEAD stands
/// on and on another.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_onto_where_the_branch_stands_says_nothing_was_written_over() {
    for (moved_before, on_it) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut repo = colliding_branches();
        repo.git(&["switch", "other"]);
        if moved_before {
            repo.git(&["switch", "--no-track", "--force-create", "other", "main"]);
        } else {
            repo.git(&["commit", "--amend", "-m", "other, amended"]);
            repo.git(&["branch", "--force", "main", "other"]);
        }
        repo.git(&["switch", if on_it { "other" } else { "main" }]);
        let there = repo.git(&["rev-parse", "main"]);
        let (sink, session) = opened(&repo).await;

        let moving = session.submit(moving_other(None)).expect("accepted").id;

        let case = format!("moved before {moved_before}, HEAD on it {on_it}");
        assert_eq!(write_answer(&sink, moving).await, None, "{case}");
        assert_eq!(asked(&sink), 0, "{case}: nothing to ask");
        assert_eq!(
            standing(&mut repo),
            (there, "other".to_string()),
            "{case}: landed on"
        );
        assert_eq!(ran_over(&sink), None, "{case}: nothing written over");
        assert_eq!(
            sink.count(|e| matches!(e, SessionEvent::DiscardsChanged { .. })),
            0,
            "{case}: nothing for the discard log"
        );
        session.close_and_wait().await;
    }
}

/// A landing git refuses after the branch moved puts the branch back where it
/// stood: here the branch out in another worktree, which `switch` will not
/// take — the move answers git's refusal, the branch on its tip.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_landing_puts_the_branch_back() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "root");
    let tip = repo.git(&["rev-parse", "HEAD"]);
    repo.git(&["branch", "behind"]);
    repo.commit_file("a.txt", "2\n", "ahead");
    let holder = repo.path.with_file_name("holder");
    let holder_at = holder.to_string_lossy().into_owned();
    repo.git(&["worktree", "add", &holder_at, "behind"]);

    let (sink, session) = opened(&repo).await;
    let moving = session
        .submit(TreeWrite::CheckoutMovingBranch {
            local: "behind".into(),
            start: "main".into(),
            leaving: None,
            agreed: None,
        })
        .expect("accepted")
        .id;
    assert!(
        write_answer(&sink, moving).await.is_some(),
        "git's refusal of the landing is the answer"
    );
    assert_eq!(
        (
            repo.git(&["rev-parse", "behind"]),
            repo.git(&["rev-parse", "--abbrev-ref", "HEAD"])
        ),
        (tip, "main".to_string()),
        "the branch is back on its tip, HEAD where it was"
    );
    session.close_and_wait().await;
}

/// …but a landing git made and then failed on — its post-checkout hook's
/// status here — has HEAD on the branch already: the branch stays under it,
/// with the files and the index it landed with.
#[tokio::test(flavor = "multi_thread")]
async fn a_landing_git_made_and_failed_on_keeps_the_branch_under_head() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "root");
    repo.git(&["branch", "behind"]);
    let ahead = repo.commit_file_id("a.txt", "2\n", "ahead");
    repo.write_hook("post-checkout", "exit 1\n");

    let (sink, session) = opened(&repo).await;
    let moving = session
        .submit(TreeWrite::CheckoutMovingBranch {
            local: "behind".into(),
            start: "main".into(),
            leaving: None,
            agreed: None,
        })
        .expect("accepted")
        .id;
    assert!(
        write_answer(&sink, moving).await.is_some(),
        "the hook's status is the answer"
    );
    assert_eq!(
        (
            repo.git(&["rev-parse", "behind"]),
            repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]),
            repo.git(&["status", "--porcelain"])
        ),
        (ahead, "behind".to_string(), String::new()),
        "HEAD on the branch at the commit it landed on, nothing staged against it"
    );
    session.close_and_wait().await;
}

/// A branch that fell behind the start takes nothing off it: moved and
/// landed on, nothing asked.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_that_takes_nothing_off_the_branch_lands_on_it() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n", "root");
    repo.git(&["branch", "behind"]);
    let ahead = repo.commit_file_id("a.txt", "2\n", "ahead");

    let (sink, session) = opened(&repo).await;
    session
        .submit(TreeWrite::CheckoutMovingBranch {
            local: "behind".into(),
            start: "main".into(),
            leaving: None,
            agreed: None,
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Checkout).await, None);
    assert_eq!(
        sink.count(|e| matches!(e, SessionEvent::MoveNeedsAsk { .. })),
        0,
        "nothing to ask about"
    );
    assert_eq!(
        (
            repo.git(&["rev-parse", "behind"]),
            repo.git(&["rev-parse", "--abbrev-ref", "HEAD"])
        ),
        (ahead, "behind".to_string())
    );
    session.close_and_wait().await;
}
