//! A write holds to what its press showed: the commit a name's row stood on
//! (`writes::held`), where HEAD was (`HeadSeen`), the stopped operation it
//! was made on (`integrate::StopSeen`). What changed between the press and the
//! write's turn — from outside the window, or by a write queued ahead — has
//! the write refused before git runs anything, never act on what the name
//! holds by then. Two go on instead: a pull follows the branch it was pressed
//! on, which git can be handed wherever HEAD has gone, and a press on a stopped
//! cherry-pick or revert, held to the kind of operation alone
//! (`integrate::StopSeen`), acts on the one of that kind standing by then.

use crate::support::integrate::conflicting_branches;
use crate::support::remote::{
    a_branch_over_there, far_tag, moved_over_there, origin_and_clone, row,
};
use crate::support::session::{CaptureSink, TestSession, opened, write_answer};
use crate::support::wait::bounded;
use crate::support::{TestRepo, in_each_store, oid};
use platitude_core::branch::CheckoutTarget;
use platitude_core::commit::CommitOptions;
use platitude_core::integrate::{Continuation, InProgress, StopSeen};
use platitude_core::report::{ReportKind, StopPress};
use platitude_core::session::{
    FarTagWrite, HistoryWrite, NameWrite, RemoteWrite, SessionEvent, TreeWrite,
};
use platitude_core::{Oid, OperationId};
use std::sync::Arc;

/// What a refusal says, for the screen to write both lines from: its kind,
/// the name it is about and the one fact beside it (`WriteReport`).
type Said = (ReportKind, String, String);

fn said(kind: ReportKind, name: &str, fact: &str) -> Option<Said> {
    Some((kind, name.to_string(), fact.to_string()))
}

/// What the write accepted under `id` was refused with; `None` where it
/// went in.
async fn refused_as(sink: &CaptureSink, id: OperationId) -> Option<Said> {
    sink.wait_for("the write's own answer", |evs| {
        evs.iter().find_map(|e| match e {
            SessionEvent::WriteFinished {
                id: got, report, ..
            } if *got == id => Some(
                report
                    .as_ref()
                    .map(|report| (report.kind, report.name.clone(), report.fact.clone())),
            ),
            _ => None,
        })
    })
    .await
}

/// `main` on two commits, `side` on the first, and a commit off the first
/// that no ref keeps. Answers `side`'s commit and the loose one.
fn side_and_a_loose_commit() -> (TestRepo, Oid, Oid) {
    let mut repo = TestRepo::init();
    let root = repo.commit_file_id("a.txt", "0\n", "root");
    repo.git(&["branch", "side"]);
    repo.git(&["switch", "-q", "-c", "loose"]);
    let loose = repo.commit_file_id("l.txt", "l\n", "loose");
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["branch", "-q", "-D", "loose"]);
    repo.commit_file("b.txt", "1\n", "one");
    (repo, oid(&root), oid(&loose))
}

fn stands_on(repo: &mut TestRepo, name: &str) -> Option<Oid> {
    repo.git_ok(&["rev-parse", "--verify", "-q", name])
        .then(|| oid(&repo.git(&["rev-parse", &format!("{name}^{{commit}}")])))
}

/// A branch's delete, plain and forced, takes the branch only where it
/// stands on the commit its row showed: moved since, it stays where it
/// went; gone and made again elsewhere, the new one stays; gone, the
/// refusal says so. Back on the row's commit, it goes.
#[tokio::test(flavor = "multi_thread")]
async fn a_branch_that_left_its_rows_commit_is_not_deleted() {
    for force in [false, true] {
        let (mut repo, shown, loose) = side_and_a_loose_commit();
        let (sink, session) = opened(&repo).await;
        let delete = |at| NameWrite::DeleteBranch {
            name: "side".into(),
            force,
            at,
        };

        repo.git(&["branch", "-q", "-f", "side", &loose.to_hex()]);
        let id = session.submit(delete(shown)).expect("accepted").id;
        assert_eq!(
            refused_as(&sink, id).await,
            said(ReportKind::BranchMoved, "side", ""),
            "force {force}"
        );
        assert_eq!(stands_on(&mut repo, "refs/heads/side"), Some(loose));

        repo.git(&["branch", "-q", "-D", "side"]);
        let id = session.submit(delete(shown)).expect("accepted").id;
        assert_eq!(
            refused_as(&sink, id).await,
            said(ReportKind::BranchGone, "side", ""),
            "force {force}: gone"
        );

        repo.git(&["branch", "-q", "side", &shown.to_hex()]);
        let id = session.submit(delete(shown)).expect("accepted").id;
        assert_eq!(write_answer(&sink, id).await, None, "force {force}");
        assert_eq!(stands_on(&mut repo, "refs/heads/side"), None);
        session.close_and_wait().await;
    }
}

/// The delete is weighed as its turn comes, not as it is asked: pressed
/// while a write ahead of it runs, with the branch moved from outside
/// before that write ends, it is refused.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_delete_waiting_in_the_queue_is_weighed_as_its_turn_comes() {
    let (mut repo, shown, loose) = side_and_a_loose_commit();
    repo.write_file("w.txt", "w\n");
    let (sink, session) = opened(&repo).await;
    let staging = |e: &SessionEvent| matches!(e, SessionEvent::CommandStarted { display, .. } if display.starts_with("git add"));
    let release = sink.park_once("the stage ahead", staging);
    let stage = session
        .submit(TreeWrite::StagePaths {
            paths: vec!["w.txt".into()],
        })
        .expect("accepted")
        .id;
    sink.wait_for("the stage reached its git", |evs| {
        evs.iter().any(staging).then_some(())
    })
    .await;
    let delete = session
        .submit(NameWrite::DeleteBranch {
            name: "side".into(),
            force: true,
            at: shown,
        })
        .expect("accepted")
        .id;
    repo.git(&["branch", "-q", "-f", "side", &loose.to_hex()]);
    release.send(()).expect("the stage is released");

    assert_eq!(write_answer(&sink, stage).await, None);
    assert_eq!(
        refused_as(&sink, delete).await,
        said(ReportKind::BranchMoved, "side", "")
    );
    assert_eq!(stands_on(&mut repo, "refs/heads/side"), Some(loose));
    session.close_and_wait().await;
}

/// A tag's delete holds to the commit its row showed, a lightweight tag's
/// and an annotated one's alike — the row shows the commit the tag object
/// peels to.
#[tokio::test(flavor = "multi_thread")]
async fn a_tag_that_left_its_rows_commit_is_not_deleted() {
    for annotated in [false, true] {
        let (mut repo, shown, loose) = side_and_a_loose_commit();
        let tag = |repo: &mut TestRepo, at: Oid| {
            if annotated {
                repo.git(&["tag", "-f", "-a", "-m", "cut", "v1", &at.to_hex()]);
            } else {
                repo.git(&["tag", "-f", "v1", &at.to_hex()]);
            }
        };
        tag(&mut repo, shown);
        let (sink, session) = opened(&repo).await;
        let delete = || NameWrite::DeleteTag {
            name: "v1".into(),
            at: shown,
        };

        tag(&mut repo, loose);
        let id = session.submit(delete()).expect("accepted").id;
        assert_eq!(
            refused_as(&sink, id).await,
            said(ReportKind::TagMoved, "v1", ""),
            "annotated {annotated}"
        );
        assert_eq!(stands_on(&mut repo, "refs/tags/v1"), Some(loose));

        tag(&mut repo, shown);
        let id = session.submit(delete()).expect("accepted").id;
        assert_eq!(write_answer(&sink, id).await, None, "annotated {annotated}");
        assert_eq!(stands_on(&mut repo, "refs/tags/v1"), None);
        session.close_and_wait().await;
    }
}

/// `Delete both` of a branch whose local half moved since the press takes
/// neither half: the branch here stays where it went, and the remote's
/// stays too — the lease alone would have let the far half go.
#[tokio::test(flavor = "multi_thread")]
async fn delete_both_takes_neither_half_of_a_branch_that_moved_here() {
    let (mut bare, mut work) = origin_and_clone();
    let shown = oid(&a_branch_over_there(&mut work, "topic"));
    let (sink, session) = opened(&work).await;
    work.git(&["switch", "-q", "topic"]);
    let later = oid(&work.commit_file_id("later.txt", "l\n", "since the press"));
    work.git(&["switch", "-q", "main"]);

    let id = session
        .submit(RemoteWrite::DeleteBranchEverywhere {
            branch: "topic".into(),
            target: row("origin", "topic"),
            force: true,
            expect: shown,
            at: shown,
        })
        .expect("accepted")
        .id;

    assert_eq!(
        refused_as(&sink, id).await,
        said(ReportKind::BranchMoved, "topic", "")
    );
    assert_eq!(stands_on(&mut work, "refs/heads/topic"), Some(later));
    assert_eq!(oid(&bare.git(&["rev-parse", "refs/heads/topic"])), shown);
    session.close_and_wait().await;
}

/// The same for a tag: the tag here moved since the press, and neither
/// side loses it.
#[tokio::test(flavor = "multi_thread")]
async fn delete_both_takes_neither_side_of_a_tag_that_moved_here() {
    let (mut bare, mut work) = origin_and_clone();
    let shown = oid(&work.git(&["rev-parse", "HEAD"]));
    work.git(&["tag", "v1"]);
    work.git(&["push", "-q", "origin", "v1"]);
    let (sink, session) = opened(&work).await;
    let later = oid(&work.commit_file_id("later.txt", "l\n", "since the press"));
    work.git(&["tag", "-f", "v1"]);

    let id = session
        .submit(FarTagWrite::DeleteEverywhere {
            target: far_tag("origin", "v1"),
            expect: shown,
            at: shown,
        })
        .expect("accepted")
        .id;

    assert_eq!(
        refused_as(&sink, id).await,
        said(ReportKind::TagMoved, "v1", "")
    );
    assert_eq!(stands_on(&mut work, "refs/tags/v1"), Some(later));
    assert_eq!(oid(&bare.git(&["rev-parse", "refs/tags/v1"])), shown);
    session.close_and_wait().await;
}

/// A chip drawing the remote's reading of a tag shows it on another commit
/// than the tag here stands on: each half of `Delete both` holds to its
/// own — the remote's to the reading, the one here to where it stands —
/// and both go; so does the tag here alone, by its own commit.
#[tokio::test(flavor = "multi_thread")]
async fn a_tag_the_remote_holds_elsewhere_is_deleted_by_each_sides_own_commit() {
    let (mut bare, mut work) = origin_and_clone();
    let there = oid(&work.git(&["rev-parse", "HEAD"]));
    work.git(&["tag", "v1"]);
    work.git(&["push", "-q", "origin", "v1"]);
    let here = oid(&work.commit_file_id("later.txt", "l\n", "the tag here moved on"));
    work.git(&["tag", "-f", "v1"]);
    work.git(&["tag", "v2"]);
    let (sink, session) = opened(&work).await;

    let id = session
        .submit(FarTagWrite::DeleteEverywhere {
            target: far_tag("origin", "v1"),
            expect: there,
            at: here,
        })
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, id).await, None);
    assert_eq!(stands_on(&mut work, "refs/tags/v1"), None);
    assert!(!bare.git_ok(&["rev-parse", "--verify", "-q", "refs/tags/v1"]));

    let id = session
        .submit(NameWrite::DeleteTag {
            name: "v2".into(),
            at: here,
        })
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, id).await, None);
    assert_eq!(stands_on(&mut work, "refs/tags/v2"), None);
    session.close_and_wait().await;
}

fn commit_of(message: &str, amend: bool, head: platitude_core::session::HeadSeen) -> TreeWrite {
    commit_under(&StopSeen::default(), message, amend, head)
}

/// [`commit_of`], pressed on a box that showed `stop` standing.
fn commit_under(
    stop: &StopSeen,
    message: &str,
    amend: bool,
    head: platitude_core::session::HeadSeen,
) -> TreeWrite {
    TreeWrite::Commit {
        message: message.into(),
        options: CommitOptions {
            amend,
            ..CommitOptions::default()
        },
        head,
        stop: stop.clone(),
    }
}

/// A commit pressed on `main` goes onto `main` or nowhere: HEAD switched
/// to another branch since, it is refused with the index as it was and
/// nothing on that branch; a commit landed on `main` since, it goes on top
/// of it.
#[tokio::test(flavor = "multi_thread")]
async fn a_commit_lands_on_the_branch_it_was_pressed_on_or_not_at_all() {
    let (mut repo, side, _) = side_and_a_loose_commit();
    repo.write_file("c.txt", "c\n");
    repo.git(&["add", "c.txt"]);
    let seen = repo.head_seen();
    let (sink, session) = opened(&repo).await;

    repo.git(&["switch", "-q", "side"]);
    let id = session
        .submit(commit_of("pressed on main", false, seen.clone()))
        .expect("accepted")
        .id;
    assert_eq!(
        refused_as(&sink, id).await,
        said(ReportKind::HeadLeft, "main", "commit")
    );
    assert_eq!(stands_on(&mut repo, "refs/heads/side"), Some(side));
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "c.txt");

    repo.git(&["switch", "-q", "main"]);
    // A commit on `main` from outside that leaves the index as it is.
    let since = repo.git(&[
        "commit-tree",
        "HEAD^{tree}",
        "-p",
        "HEAD",
        "-m",
        "from a terminal",
    ]);
    repo.git(&["update-ref", "refs/heads/main", &since]);
    let id = session
        .submit(commit_of("pressed on main", false, seen))
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, id).await, None);
    assert_eq!(repo.git(&["rev-parse", "HEAD^"]), since);
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "pressed on main");
    session.close_and_wait().await;
}

/// An amend replaces the commit its box showed or none: a commit landed on
/// the branch since the press, and the amend — which would rewrite that one
/// under the older one's words — is refused, HEAD where it was.
#[tokio::test(flavor = "multi_thread")]
async fn an_amend_replaces_the_commit_it_was_pressed_on_or_none() {
    let (mut repo, _, _) = side_and_a_loose_commit();
    let seen = repo.head_seen();
    let (sink, session) = opened(&repo).await;
    repo.commit_file("t.txt", "t\n", "from a terminal");
    let since = repo.git(&["rev-parse", "HEAD"]);

    let id = session
        .submit(commit_of("one, reworded", true, seen))
        .expect("accepted")
        .id;
    assert_eq!(
        refused_as(&sink, id).await,
        said(ReportKind::HeadMoved, "main", "amend")
    );
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), since);
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "from a terminal");

    let id = session
        .submit(commit_of("reworded", true, repo.head_seen()))
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, id).await, None);
    assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "reworded");
    session.close_and_wait().await;
}

/// On no branch, a commit goes on top of the commit HEAD was detached on as
/// it was pressed, or nowhere: refused once HEAD is on a branch, and once
/// it is detached on another commit — no name stayed to say it is the same
/// place.
#[tokio::test(flavor = "multi_thread")]
async fn a_commit_pressed_on_no_branch_stays_off_the_branches() {
    let (mut repo, side, loose) = side_and_a_loose_commit();
    repo.git(&["switch", "-q", "--detach", &side.to_hex()]);
    repo.write_file("c.txt", "c\n");
    repo.git(&["add", "c.txt"]);
    let seen = repo.head_seen();
    let (sink, session) = opened(&repo).await;

    repo.git(&["switch", "-q", "main"]);
    let main = repo.git(&["rev-parse", "main"]);
    let id = session
        .submit(commit_of("pressed on none", false, seen.clone()))
        .expect("accepted")
        .id;
    assert_eq!(
        refused_as(&sink, id).await,
        said(ReportKind::HeadLeft, "", "commit"),
        "pressed on no branch, so the refusal names none"
    );
    assert_eq!(repo.git(&["rev-parse", "main"]), main);

    repo.git(&["switch", "-q", "--detach", &loose.to_hex()]);
    let id = session
        .submit(commit_of("pressed on none", false, seen.clone()))
        .expect("accepted")
        .id;
    assert_eq!(
        refused_as(&sink, id).await,
        said(ReportKind::HeadMoved, "", "commit")
    );
    assert_eq!(oid(&repo.git(&["rev-parse", "HEAD"])), loose);

    repo.git(&["switch", "-q", "--detach", &side.to_hex()]);
    let id = session
        .submit(commit_of("pressed on none", false, seen))
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, id).await, None);
    assert_eq!(oid(&repo.git(&["rev-parse", "HEAD^"])), side);
    session.close_and_wait().await;
}

/// Every write held to HEAD says what it was asked to do — the screen's
/// heading is written from it —, each refused on a branch HEAD is not on
/// before git runs anything.
#[tokio::test(flavor = "multi_thread")]
async fn each_write_held_to_head_says_what_it_was_asked() {
    use platitude_core::branch::ResetMode;
    use platitude_core::integrate::{MergeOptions, Pressed, RebaseOptions};
    use platitude_core::session::{HeadSeen, Write};

    let mut repo = TestRepo::init();
    let tip = oid(&repo.commit_file_id("a.txt", "0\n", "root"));
    let (sink, session) = opened(&repo).await;
    let head = || HeadSeen::on("elsewhere", Some(tip));
    let row = || Pressed {
        oid: tip,
        name: None,
    };
    let asked: Vec<(Write, &str)> = vec![
        (
            HistoryWrite::Merge {
                on: row(),
                options: MergeOptions::default(),
                head: head(),
            }
            .into(),
            "merge",
        ),
        (
            HistoryWrite::Rebase {
                onto: row(),
                options: RebaseOptions::default(),
                head: head(),
            }
            .into(),
            "rebase",
        ),
        (
            HistoryWrite::CherryPick {
                oid: tip,
                head: head(),
            }
            .into(),
            "cherry-pick",
        ),
        (
            HistoryWrite::Revert {
                oid: tip,
                head: head(),
            }
            .into(),
            "revert",
        ),
        (
            HistoryWrite::Squash {
                oid: tip,
                head: head(),
            }
            .into(),
            "squash",
        ),
        (
            HistoryWrite::Drop {
                oid: tip,
                head: head(),
            }
            .into(),
            "drop",
        ),
        (
            HistoryWrite::Reword {
                oid: tip,
                message: "said again".into(),
                head: head(),
            }
            .into(),
            "reword",
        ),
        (
            TreeWrite::Reset {
                at: tip,
                mode: ResetMode::Hard,
                head: head(),
            }
            .into(),
            "reset",
        ),
        (commit_of("made", false, head()).into(), "commit"),
        (commit_of("made again", true, head()).into(), "amend"),
    ];
    for (write, word) in asked {
        let id = session.submit(write).expect("accepted").id;
        assert_eq!(
            refused_as(&sink, id).await,
            said(ReportKind::HeadLeft, "elsewhere", word),
            "{word}"
        );
    }
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), tip.to_hex());
    session.close_and_wait().await;
}

/// Whether the session said the write `id` landed on a branch aside
/// (`SessionEvent::WriteAside`), read once the write has answered.
fn went_aside(sink: &CaptureSink, id: OperationId) -> bool {
    sink.count(|e| matches!(e, SessionEvent::WriteAside { id: got, .. } if *got == id)) > 0
}

/// A clone whose `main` tracks `origin/main`, with a branch `side` beside
/// it and the session opened on `main`.
async fn tracking_main_beside_side() -> (TestRepo, TestRepo, Arc<CaptureSink>, TestSession) {
    let (bare, mut work) = origin_and_clone();
    work.git(&["branch", "--set-upstream-to=origin/main", "main"]);
    work.git(&["branch", "side"]);
    let (sink, session) = opened(&work).await;
    (bare, work, sink, session)
}

/// A pull pressed on `main` brings `main` up to date wherever HEAD is by
/// its turn. HEAD switched to another branch since: `main` is fetched into
/// by its name, that branch, the files and the index stay as they were, and
/// the screen is told nothing landed at the tip. HEAD on it: the pull lands
/// in the worktree.
#[tokio::test(flavor = "multi_thread")]
async fn a_pull_follows_the_branch_it_was_pressed_on() {
    let (bare, mut work, sink, session) = tracking_main_beside_side().await;
    let pressed = work.head_seen();
    let theirs = moved_over_there(&bare, "main", "theirs.txt", "pushed since our fetch");
    work.git(&["switch", "-q", "side"]);
    let side = work.git(&["rev-parse", "side"]);
    work.write_file("a.txt", "mine\n");

    let id = session
        .submit(RemoteWrite::Pull { head: pressed })
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, id).await, None);
    assert_eq!(work.git(&["rev-parse", "main"]), theirs, "main came up");
    assert_eq!(work.git(&["rev-parse", "origin/main"]), theirs);
    assert_eq!(work.git(&["rev-parse", "side"]), side, "side stayed");
    assert_eq!(work.git(&["symbolic-ref", "--short", "HEAD"]), "side");
    assert_eq!(work.git(&["status", "--porcelain"]), "M a.txt");
    assert!(
        !work.path.join("theirs.txt").exists(),
        "nothing was checked out here"
    );
    assert!(went_aside(&sink, id));

    work.git(&["restore", "a.txt"]);
    work.git(&["switch", "-q", "main"]);
    let later = moved_over_there(&bare, "main", "later.txt", "and again");
    let id = session
        .submit(RemoteWrite::Pull {
            head: work.head_seen(),
        })
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, id).await, None);
    assert_eq!(work.git(&["rev-parse", "HEAD"]), later);
    assert!(
        work.path.join("later.txt").exists(),
        "landed in the worktree"
    );
    assert!(!went_aside(&sink, id));
    session.close_and_wait().await;
}

/// HEAD off the branch pressed on, and the branch with a commit of its own
/// by the pull's turn: git turns the fetch down (no `+`), the branch keeps
/// the commit, and the branch HEAD is on is not pulled in its place.
#[tokio::test(flavor = "multi_thread")]
async fn a_pull_whose_branch_head_left_never_sets_that_branch_back() {
    let (bare, mut work, sink, session) = tracking_main_beside_side().await;
    let pressed = work.head_seen();
    moved_over_there(&bare, "main", "theirs.txt", "pushed since our fetch");
    let ours = work.commit_file_id("mine.txt", "mine\n", "from a terminal");
    work.git(&["switch", "-q", "side"]);
    let side = work.git(&["rev-parse", "side"]);

    let id = session
        .submit(RemoteWrite::Pull { head: pressed })
        .expect("accepted")
        .id;
    let error = write_answer(&sink, id).await.expect("git turns it down");
    assert!(error.contains("non-fast-forward"), "{error}");
    assert_eq!(work.git(&["rev-parse", "main"]), ours, "nothing was lost");
    assert_eq!(work.git(&["rev-parse", "side"]), side);
    assert!(!went_aside(&sink, id), "nothing landed anywhere");
    session.close_and_wait().await;
}

/// Pressed on no branch there is none to name: HEAD on a branch by the
/// pull's turn, it is refused with nothing fetched.
#[tokio::test(flavor = "multi_thread")]
async fn a_pull_pressed_on_no_branch_is_refused_once_head_is_on_one() {
    let (bare, mut work, sink, session) = tracking_main_beside_side().await;
    let tip = oid(&work.git(&["rev-parse", "HEAD"]));
    let theirs = moved_over_there(&bare, "main", "theirs.txt", "pushed since our fetch");
    let before = work.git(&["rev-parse", "main"]);

    let id = session
        .submit(RemoteWrite::Pull {
            head: platitude_core::session::HeadSeen::on("", Some(tip)),
        })
        .expect("accepted")
        .id;
    assert_eq!(
        refused_as(&sink, id).await,
        said(ReportKind::HeadLeft, "", "pull")
    );
    assert_eq!(work.git(&["rev-parse", "main"]), before);
    assert_ne!(before, theirs);
    session.close_and_wait().await;
}

/// The stop as the screen shows it: what the newest status says stands, read
/// now.
async fn stop_shown(sink: &CaptureSink, session: &TestSession) -> StopSeen {
    session.refresh_status();
    bounded("the status read", session.wait_for_snapshot_reads()).await;
    let events = sink.events.lock().unwrap();
    events
        .iter()
        .rev()
        .find_map(|e| match e {
            SessionEvent::StatusLoaded {
                op_state,
                progress,
                op_commits,
                ..
            } => Some(StopSeen::of(
                InProgress::from_state(op_state).map_or("", InProgress::command),
                progress.map_or(0, |p| p.current),
                op_commits.clone(),
            )),
            _ => None,
        })
        .expect("a status was read")
}

/// `side`, two commits each changing a file `main` changed too: a rebase of
/// it onto `main` stops on the first, and on the second once the first is
/// left out. Left stopped on the first.
fn rebase_stopped_on_the_first_of_two() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "base\n", "root");
    repo.commit_file("g.txt", "base\n", "root g");
    repo.git(&["switch", "-q", "-c", "side"]);
    repo.commit_file("f.txt", "side\n", "side f");
    repo.commit_file("g.txt", "side\n", "side g");
    repo.git(&["switch", "-q", "main"]);
    repo.commit_file("f.txt", "main\n", "main f");
    repo.commit_file("g.txt", "main\n", "main g");
    repo.git(&["switch", "-q", "side"]);
    repo.git_expect_failure(&["rebase", "main"]);
    repo
}

fn rebase_step(repo: &TestRepo) -> String {
    let at = repo.path.join(".git/rebase-merge/msgnum");
    std::fs::read_to_string(at)
        .map(|step| step.trim().to_string())
        .unwrap_or_default()
}

/// `--skip` drops whichever commit the rebase stands on. Pressed on the
/// first stop, with the rebase taken to the second from a terminal since,
/// it is refused: the second commit — which the card never showed — stays
/// to be resolved. Pressed on the stop that stands, it goes.
#[tokio::test(flavor = "multi_thread")]
async fn a_skip_pressed_on_a_step_the_rebase_has_left_drops_nothing() {
    let mut repo = rebase_stopped_on_the_first_of_two();
    assert_eq!(rebase_step(&repo), "1");
    let (sink, session) = opened(&repo).await;
    let skip = |seen| HistoryWrite::Resolve {
        continuation: Continuation::Skip,
        seen,
    };
    let first = stop_shown(&sink, &session).await;

    repo.git_expect_failure(&["rebase", "--skip"]);
    assert_eq!(rebase_step(&repo), "2");
    let id = session.submit(skip(first)).expect("accepted").id;
    assert_eq!(
        refused_as(&sink, id).await,
        said(ReportKind::StopMoved(StopPress::WayOut), "", "rebase")
    );
    assert_eq!(rebase_step(&repo), "2", "the second stop still stands");

    let second = stop_shown(&sink, &session).await;
    let id = session.submit(skip(second)).expect("accepted").id;
    assert_eq!(write_answer(&sink, id).await, None);
    assert!(!repo.path.join(".git/rebase-merge").exists());
    session.close_and_wait().await;
}

/// `--abort` undoes whichever operation stands. Pressed on a stopped merge
/// that was ended from a terminal, with a cherry-pick stopped there since,
/// it is refused and the cherry-pick stands; with nothing standing by its
/// turn there is nothing to leave, and nothing is said.
#[tokio::test(flavor = "multi_thread")]
async fn an_abort_pressed_on_a_stop_that_ended_undoes_no_other() {
    let mut repo = conflicting_branches();
    repo.git_expect_failure(&["merge", "side"]);
    let (sink, session) = opened(&repo).await;
    let merge = stop_shown(&sink, &session).await;
    let abort = || HistoryWrite::Resolve {
        continuation: Continuation::Abort,
        seen: merge.clone(),
    };

    repo.git(&["merge", "--abort"]);
    let id = session.submit(abort()).expect("accepted").id;
    assert_eq!(refused_as(&sink, id).await, None, "nothing stands");
    assert_eq!(write_answer(&sink, id).await, None);

    repo.git_expect_failure(&["cherry-pick", "side"]);
    let id = session.submit(abort()).expect("accepted").id;
    assert_eq!(
        refused_as(&sink, id).await,
        said(ReportKind::StopEnded(StopPress::WayOut), "", "merge"),
        "the merge its card showed is what ended"
    );
    assert!(repo.path.join(".git/CHERRY_PICK_HEAD").exists());
    session.close_and_wait().await;
}

/// A cherry-pick gone on to the next of its commits has not ended: a press on
/// the stop before is never told that it has. Held to the kind alone, it goes
/// through on the stop standing by then.
#[tokio::test(flavor = "multi_thread")]
async fn an_abort_pressed_on_a_pick_gone_on_is_not_told_it_ended() {
    for (store, mut repo) in in_each_store(four_branches_over_one_line) {
        repo.git_expect_failure(&["cherry-pick", "side", "other"]);
        let (sink, session) = opened(&repo).await;
        let seen = stop_shown(&sink, &session).await;
        repo.git_expect_failure(&["cherry-pick", "--skip"]);
        let id = session
            .submit(HistoryWrite::Resolve {
                continuation: Continuation::Abort,
                seen,
            })
            .expect("accepted")
            .id;
        assert_eq!(write_answer(&sink, id).await, None, "{store}");
        assert!(
            !repo.git_ok(&["rev-parse", "--verify", "CHERRY_PICK_HEAD"]),
            "{store}: the pick is undone"
        );
        session.close_and_wait().await;
    }
}

/// `main` and three branches off its first commit, each with the one line of
/// `f.txt` its own way: any two of them stop on it, joined in any order.
fn four_branches_over_one_line() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "base\n", "root");
    for branch in ["side", "other", "topic"] {
        repo.git(&["switch", "-q", "-c", branch, "main"]);
        repo.commit_file("f.txt", &format!("{branch}\n"), branch);
    }
    repo.git(&["switch", "-q", "main"]);
    repo.commit_file("f.txt", "main\n", "main change");
    repo
}

/// `op` stopped on a branch, shown on the exit card, undone from a terminal
/// and begun anew by the second of the two lines: `--abort` pressed on the
/// first leaves the second standing, as the stop of a kind that has ended.
/// Pressed on the second, it undoes it.
async fn an_abort_undoes_only_what_its_card_showed(op: &str, begun: [(&str, &[&str]); 2]) {
    let mut repo = four_branches_over_one_line();
    let [(branch, line), (next_branch, next_line)] = begun;
    repo.git(&["switch", "-q", branch]);
    repo.git_expect_failure(line);
    let (sink, session) = opened(&repo).await;
    let abort = |seen| HistoryWrite::Resolve {
        continuation: Continuation::Abort,
        seen,
    };
    let shown = stop_shown(&sink, &session).await;

    repo.git(&[op, "--abort"]);
    repo.git(&["switch", "-q", next_branch]);
    repo.git_expect_failure(next_line);
    let id = session.submit(abort(shown)).expect("accepted").id;
    assert_eq!(
        refused_as(&sink, id).await,
        said(ReportKind::StopEnded(StopPress::WayOut), "", op),
        "{line:?} on {branch}, then {next_line:?} on {next_branch}"
    );
    assert_eq!(
        repo.git(&["status", "--porcelain"]),
        "UU f.txt",
        "{next_line:?} on {next_branch} still stands"
    );

    let shown = stop_shown(&sink, &session).await;
    let id = session.submit(abort(shown)).expect("accepted").id;
    assert_eq!(write_answer(&sink, id).await, None);
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
    session.close_and_wait().await;
}

/// Another branch brought in, and the same one brought into another branch.
#[tokio::test(flavor = "multi_thread")]
async fn an_abort_pressed_on_a_merge_undoes_no_other_merge() {
    let shown: (&str, &[&str]) = ("main", &["merge", "side"]);
    for next in [
        ("main", &["merge", "other"] as &[&str]),
        ("topic", &["merge", "side"]),
    ] {
        an_abort_undoes_only_what_its_card_showed("merge", [shown, next]).await;
    }
}

/// The same branch onto another commit, another branch onto the same one,
/// and the apply backend, which keeps its state under a name of its own.
#[tokio::test(flavor = "multi_thread")]
async fn an_abort_pressed_on_a_rebase_undoes_no_other_rebase() {
    let shown: (&str, &[&str]) = ("side", &["rebase", "main"]);
    let applied: (&str, &[&str]) = ("side", &["rebase", "--apply", "main"]);
    for pair in [
        [shown, ("side", &["rebase", "other"])],
        [shown, ("topic", &["rebase", "main"])],
        [applied, ("side", &["rebase", "--apply", "other"])],
    ] {
        an_abort_undoes_only_what_its_card_showed("rebase", pair).await;
    }
}

/// The two writes a question over a standing operation sends, moving to
/// `landing` — a branch moved onto a start first, and one switched to —,
/// each as answered on `stop`. The second lands last.
fn leaving_for(landing: &str, stop: &StopSeen) -> [TreeWrite; 2] {
    [
        TreeWrite::CheckoutMovingBranch {
            local: landing.into(),
            start: landing.into(),
            leaving: Some(stop.clone()),
            agreed: None,
        },
        TreeWrite::CheckoutLeavingOperation {
            target: CheckoutTarget::Branch {
                name: landing.into(),
            },
            stop: stop.clone(),
        },
    ]
}

/// The question of a move shown over `repo` as it stands, `outside` done in
/// a terminal before its answer's turn: the move to `landing` is refused as
/// `refusal` and puts nothing down. Answered on what stands then, it lands.
async fn a_move_leaves_only_the_stop_it_was_asked_on(
    mut repo: TestRepo,
    landing: &str,
    outside: impl FnOnce(&mut TestRepo),
    refusal: Option<Said>,
) {
    let (sink, session) = opened(&repo).await;
    let shown = stop_shown(&sink, &session).await;
    outside(&mut repo);
    let stands = |repo: &mut TestRepo| {
        (
            rebase_step(repo),
            repo.git(&["status", "--porcelain=v2", "--branch"]),
        )
    };
    let before = stands(&mut repo);
    assert_ne!(before.0, "", "a rebase stands");
    for write in leaving_for(landing, &shown) {
        let id = session.submit(write).expect("accepted").id;
        assert_eq!(refused_as(&sink, id).await, refusal, "{shown:?}");
        assert_eq!(stands(&mut repo), before, "nothing was put down");
    }

    let shown = stop_shown(&sink, &session).await;
    let [_, switch] = leaving_for(landing, &shown);
    let id = session.submit(switch).expect("accepted").id;
    assert_eq!(write_answer(&sink, id).await, None);
    assert_eq!(repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]), landing);
    assert_eq!(rebase_step(&repo), "");
    session.close_and_wait().await;
}

/// Putting a rebase down aborts it: one begun since the question was shown,
/// over the operation it named, is not the question's to undo.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_aborts_no_rebase_its_question_did_not_show() {
    let rebase_topic = |repo: &mut TestRepo| {
        repo.git(&["switch", "-q", "topic"]);
        repo.git_expect_failure(&["rebase", "main"]);
    };
    let ended = |op| said(ReportKind::StopEnded(StopPress::Leave), "other", op);

    let mut picking = four_branches_over_one_line();
    picking.git_expect_failure(&["cherry-pick", "side"]);
    a_move_leaves_only_the_stop_it_was_asked_on(
        picking,
        "other",
        |repo| {
            repo.git(&["cherry-pick", "--abort"]);
            rebase_topic(repo);
        },
        ended("cherry-pick"),
    )
    .await;

    let mut rebasing = four_branches_over_one_line();
    rebasing.git(&["switch", "-q", "side"]);
    rebasing.git_expect_failure(&["rebase", "main"]);
    a_move_leaves_only_the_stop_it_was_asked_on(
        rebasing,
        "other",
        |repo| {
            repo.git(&["rebase", "--abort"]);
            rebase_topic(repo);
        },
        ended("rebase"),
    )
    .await;
}

/// A rebase carried on since the question was shown has made more than the
/// question said it would undo.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_aborts_no_rebase_gone_on_from_the_step_its_question_showed() {
    a_move_leaves_only_the_stop_it_was_asked_on(
        rebase_stopped_on_the_first_of_two(),
        "main",
        |repo| {
            repo.git_expect_failure(&["rebase", "--skip"]);
        },
        said(ReportKind::StopMoved(StopPress::Leave), "main", "rebase"),
    )
    .await;
}

/// Asked over unmerged paths alone, the move agreed to a stash: an operation
/// standing by its turn was never asked about.
#[tokio::test(flavor = "multi_thread")]
async fn a_move_asked_over_conflicts_alone_puts_no_operation_down() {
    let mut conflicted = four_branches_over_one_line();
    conflicted.git_expect_failure(&["cherry-pick", "side"]);
    conflicted.git(&["cherry-pick", "--quit"]);
    a_move_leaves_only_the_stop_it_was_asked_on(
        conflicted,
        "other",
        |repo| {
            repo.git(&["reset", "-q", "--hard"]);
            repo.git(&["switch", "-q", "topic"]);
            repo.git_expect_failure(&["rebase", "main"]);
        },
        said(
            ReportKind::WhileStanding(StopPress::Leave),
            "other",
            "rebase",
        ),
    )
    .await;
}

/// `f.txt`, left unmerged by the stop, settled and staged.
fn settle_the_conflict(repo: &mut TestRepo) {
    repo.write_file("f.txt", "settled\n");
    repo.git(&["add", "f.txt"]);
}

/// git finishes whichever merge stands with whatever message it is handed. A
/// commit pressed on one, with another merge — settled and staged — standing
/// by its turn, is refused and leaves that one to be finished; so is one
/// whose merge is gone with none in its place. Pressed on the merge that
/// stands, it finishes it.
#[tokio::test(flavor = "multi_thread")]
async fn a_commit_finishes_only_the_merge_its_box_showed() {
    let mut repo = four_branches_over_one_line();
    let tip = repo.git(&["rev-parse", "HEAD"]);
    repo.git_expect_failure(&["merge", "side"]);
    let (sink, session) = opened(&repo).await;
    let side = stop_shown(&sink, &session).await;
    let ended = said(ReportKind::StopEnded(StopPress::Commit), "", "merge");

    repo.git(&["merge", "--abort"]);
    repo.git_expect_failure(&["merge", "other"]);
    settle_the_conflict(&mut repo);
    let head = repo.head_seen();
    let id = session
        .submit(commit_under(&side, "take side in", false, head.clone()))
        .expect("accepted")
        .id;
    assert_eq!(refused_as(&sink, id).await, ended, "another merge stands");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), tip);
    let other = repo.git(&["rev-parse", "other"]);
    assert_eq!(repo.git(&["rev-parse", "MERGE_HEAD"]), other);

    let shown = stop_shown(&sink, &session).await;
    let id = session
        .submit(commit_under(&shown, "take other in", false, head.clone()))
        .expect("accepted")
        .id;
    assert_eq!(write_answer(&sink, id).await, None);
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s %P"]),
        format!("take other in {tip} {other}")
    );

    repo.write_file("c.txt", "c\n");
    repo.git(&["add", "c.txt"]);
    let finished = repo.git(&["rev-parse", "HEAD"]);
    let id = session
        .submit(commit_under(&shown, "take other in", false, head))
        .expect("accepted")
        .id;
    assert_eq!(refused_as(&sink, id).await, ended, "none stands");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), finished);
    session.close_and_wait().await;
}

/// A cherry-pick's stop is finished by a commit too, as `--continue` would.
#[tokio::test(flavor = "multi_thread")]
async fn a_commit_pressed_under_a_stopped_pick_finishes_it() {
    for (store, mut repo) in in_each_store(four_branches_over_one_line) {
        repo.git_expect_failure(&["cherry-pick", "side"]);
        let (sink, session) = opened(&repo).await;
        let shown = stop_shown(&sink, &session).await;
        assert_ne!(
            shown,
            StopSeen::default(),
            "{store}: the box shows the pick"
        );
        settle_the_conflict(&mut repo);
        let id = session
            .submit(commit_under(&shown, "picked", false, repo.head_seen()))
            .expect("accepted")
            .id;
        assert_eq!(write_answer(&sink, id).await, None, "{store}");
        assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "picked", "{store}");
        assert!(
            !repo.git_ok(&["rev-parse", "--verify", "CHERRY_PICK_HEAD"]),
            "{store}: nothing is left standing"
        );
        session.close_and_wait().await;
    }
}

/// A rebase carried on from where it stopped to the next conflict leaves HEAD
/// on the commit it stood on, so HEAD tells the two stops apart by nothing: a
/// commit or an amend pressed on the first is refused, not given the next
/// commit's changes.
#[tokio::test(flavor = "multi_thread")]
async fn a_commit_pressed_on_a_step_the_rebase_has_left_takes_no_other_steps_changes() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "base\n", "root");
    repo.git(&["switch", "-q", "-c", "side"]);
    repo.commit_file("a.txt", "a\n", "side a");
    repo.commit_file("f.txt", "side\n", "side f");
    repo.git(&["switch", "-q", "main"]);
    repo.commit_file("f.txt", "main\n", "main f");
    repo.git(&["switch", "-q", "side"]);
    // Stops behind the first commit, on the command that fails there.
    repo.git_expect_failure(&["rebase", "--exec", "false", "main"]);
    let (sink, session) = opened(&repo).await;
    let shown = stop_shown(&sink, &session).await;
    let head = repo.head_seen();

    repo.git_expect_failure(&["rebase", "--continue"]);
    settle_the_conflict(&mut repo);
    assert_eq!(repo.head_seen(), head, "HEAD stayed");
    let step = rebase_step(&repo);
    for (amend, press) in [(false, StopPress::Commit), (true, StopPress::Amend)] {
        let id = session
            .submit(commit_under(&shown, "side a", amend, head.clone()))
            .expect("accepted")
            .id;
        assert_eq!(
            refused_as(&sink, id).await,
            said(ReportKind::StopMoved(press), "", "rebase")
        );
        assert_eq!(repo.head_seen(), head);
        assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "f.txt");
        assert_eq!(rebase_step(&repo), step);
    }
    session.close_and_wait().await;
}

/// Each operation git stops in, begun on the commit HEAD is on and stopped
/// with HEAD still there.
const STOPS_WHERE_HEAD_IS: [(&str, &[&str]); 4] = [
    ("merge", &["merge", "side"]),
    ("cherry-pick", &["cherry-pick", "side"]),
    ("revert", &["revert", "--no-edit", "HEAD~1"]),
    ("rebase", &["rebase", "--exec", "false", "HEAD~1"]),
];

/// HEAD off every branch: a rebase takes it off the one it is on, and that
/// alone would refuse what was pressed there. Opened with nothing standing.
async fn opened_on_no_branch() -> (TestRepo, Arc<CaptureSink>, TestSession) {
    let mut repo = four_branches_over_one_line();
    repo.git(&["switch", "-q", "--detach"]);
    let (sink, session) = opened(&repo).await;
    assert_eq!(stop_shown(&sink, &session).await, StopSeen::default());
    (repo, sink, session)
}

/// What is pressed on a repository as it stands, with no operation on screen.
type Presses = fn(&mut TestRepo) -> Vec<(StopPress, TreeWrite)>;

/// Each of `presses`, made with no operation standing, with one begun since on
/// the commit HEAD was on, stopped and then `left`: refused by the name of what
/// stands, the commit, the index, the files and the operation as they were.
async fn none_pressed_with_none_standing_meets_one(presses: Presses, left: fn(&mut TestRepo)) {
    for (op, line) in STOPS_WHERE_HEAD_IS {
        let (mut repo, sink, session) = opened_on_no_branch().await;
        let pressed = presses(&mut repo);
        let head = repo.head_seen();
        repo.git_expect_failure(line);
        left(&mut repo);
        let tree = repo.git(&["status", "--porcelain=v2"]);
        let stop = stop_shown(&sink, &session).await;
        for (press, write) in pressed {
            let id = session.submit(write).expect("accepted").id;
            let refused = refused_as(&sink, id).await;
            let met = said(ReportKind::WhileStanding(press), "", op);
            assert_eq!(refused, met, "{op}, {press:?}");
            assert_eq!(repo.head_seen(), head, "{op}, {press:?}");
            let kept = repo.git(&["status", "--porcelain=v2"]);
            assert_eq!(kept, tree, "{op}, {press:?}");
            let stands = stop_shown(&sink, &session).await;
            assert_eq!(stands, stop, "{op}, {press:?}");
        }
        session.close_and_wait().await;
    }
}

/// A commit on HEAD, and an amend of it.
fn commits(repo: &mut TestRepo) -> Vec<(StopPress, TreeWrite)> {
    let head = repo.head_seen();
    vec![
        (StopPress::Commit, commit_of("mine", false, head.clone())),
        (StopPress::Amend, commit_of("mine", true, head)),
    ]
}

/// HEAD moved to its parent, each way the index and the files can go.
fn resets(repo: &mut TestRepo) -> Vec<(StopPress, TreeWrite)> {
    use platitude_core::branch::ResetMode;
    let at = oid(&repo.git(&["rev-parse", "HEAD~1"]));
    let head = repo.head_seen();
    [ResetMode::Soft, ResetMode::Mixed, ResetMode::Hard]
        .map(|mode| {
            let head = head.clone();
            (StopPress::Reset, TreeWrite::Reset { at, mode, head })
        })
        .into()
}

/// git finishes whichever merge, pick or revert stands under whatever message
/// it is handed, once its conflicts are settled, and lays a commit into the
/// rebase that stopped there: one typed with none standing is for a commit of
/// its own.
#[tokio::test(flavor = "multi_thread")]
async fn a_commit_pressed_with_none_standing_goes_into_no_operation() {
    none_pressed_with_none_standing_meets_one(commits, settle_the_conflict).await;
}

/// git's reset takes a merge, a pick or a revert down unsaid, the conflicts it
/// stopped on with it, and moves HEAD under a rebase.
#[tokio::test(flavor = "multi_thread")]
async fn a_reset_takes_down_no_operation_that_stands_by_its_turn() {
    none_pressed_with_none_standing_meets_one(resets, |_| {}).await;
}

/// A bisect changes nothing of what a commit or a reset does: one begun since
/// the press stands in the way of neither, and stands on.
#[tokio::test(flavor = "multi_thread")]
async fn a_bisect_begun_since_the_press_refuses_neither_a_commit_nor_a_reset() {
    let (mut repo, sink, session) = opened_on_no_branch().await;
    let bisecting = repo.path.join(".git/BISECT_LOG");
    let each: [(Presses, usize); 5] = [
        (commits, 0),
        (commits, 1),
        (resets, 0),
        (resets, 1),
        (resets, 2),
    ];
    for (round, (presses, nth)) in each.into_iter().enumerate() {
        // A parent to go back to, and something to commit.
        repo.commit_file("c.txt", &format!("{round}\n"), "c");
        repo.write_file("f.txt", &format!("{round}\n"));
        repo.git(&["add", "f.txt"]);
        let (press, write) = presses(&mut repo).swap_remove(nth);
        let head = repo.head_seen();
        repo.git(&["bisect", "start"]);
        assert_eq!(repo.head_seen(), head, "a bisect begun moves nothing");
        let id = session.submit(write).expect("accepted").id;
        assert_eq!(write_answer(&sink, id).await, None, "{press:?}");
        assert_ne!(repo.head_seen(), head, "{press:?}");
        assert!(bisecting.exists(), "{press:?}");
        repo.git(&["bisect", "reset", "HEAD"]);
    }
    session.close_and_wait().await;
}
