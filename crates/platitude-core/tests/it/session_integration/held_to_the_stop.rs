//! A write that acts on whatever operation stands holds to the stop its press
//! was made on, or to none (`integrate::StopSeen`), as `held_to_the_press` has
//! it of a name and of HEAD: refused before git runs anything where another
//! stands by its turn. A press on a stopped cherry-pick or revert goes on and
//! acts on the one standing by then where that one is a sequence, which the
//! one shown may have gone on to.

use super::held_to_the_press::{Said, commit_of, commit_under, refused_as, said};
use crate::support::integrate::conflicting_branches;
use crate::support::remote::{moved_over_there, origin_and_clone};
use crate::support::session::{CaptureSink, TestSession, opened, write_answer};
use crate::support::wait::bounded;
use crate::support::{TestRepo, in_each_store, oid};
use platitude_core::branch::CheckoutTarget;
use platitude_core::integrate::{Continuation, InProgress, StopSeen};
use platitude_core::report::{ReportKind, StopPress};
use platitude_core::session::{
    HeadSeen, HistoryWrite, RemoteWrite, SessionEvent, StashWrite, TreeWrite, Write,
};
use platitude_core::stash::{PushOptions, Untracked};
use std::sync::{Arc, Mutex};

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

/// A sequence of picks or reverts gone on to its last commit has not ended: a
/// press on the stop before is never told that it has, and goes through on the
/// stop standing by then.
#[tokio::test(flavor = "multi_thread")]
async fn an_abort_pressed_on_a_sequence_gone_on_is_not_told_it_ended() {
    for (op, marker) in [
        ("cherry-pick", "CHERRY_PICK_HEAD"),
        ("revert", "REVERT_HEAD"),
    ] {
        for (store, mut repo) in in_each_store(four_branches_over_one_line) {
            repo.git_expect_failure(&[op, "side", "other"]);
            let (sink, session) = opened(&repo).await;
            let seen = stop_shown(&sink, &session).await;
            repo.git_expect_failure(&[op, "--skip"]);
            assert!(repo.git_ok(&["rev-parse", "--verify", marker]));
            let id = session
                .submit(HistoryWrite::Resolve {
                    continuation: Continuation::Abort,
                    seen,
                })
                .expect("accepted")
                .id;
            assert_eq!(write_answer(&sink, id).await, None, "{op} in {store}");
            assert!(
                !repo.git_ok(&["rev-parse", "--verify", marker]),
                "the {op} is undone, refs in {store}"
            );
            session.close_and_wait().await;
        }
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
/// Pressed on the second, it undoes it. `repo` is
/// [`four_branches_over_one_line`]'s, with its refs kept in `store`.
async fn an_abort_undoes_only_what_its_card_showed(
    (store, mut repo): (&str, TestRepo),
    op: &str,
    begun: [(&str, &[&str]); 2],
) {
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
        "{line:?} on {branch}, then {next_line:?} on {next_branch}, refs in {store}"
    );
    assert_eq!(
        repo.git(&["status", "--porcelain"]),
        "UU f.txt",
        "{next_line:?} on {next_branch} still stands, refs in {store}"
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
        let repo = ("files", four_branches_over_one_line());
        an_abort_undoes_only_what_its_card_showed(repo, "merge", [shown, next]).await;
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
        let repo = ("files", four_branches_over_one_line());
        an_abort_undoes_only_what_its_card_showed(repo, "rebase", pair).await;
    }
}

/// A pick or a revert of one commit is no step of a sequence: with another
/// one standing, what the card showed — of one commit or of several — has
/// ended.
#[tokio::test(flavor = "multi_thread")]
async fn an_abort_pressed_on_a_pick_or_a_revert_undoes_no_other_of_one_commit() {
    for op in ["cherry-pick", "revert"] {
        let next: (&str, &[&str]) = ("main", &[op, "topic"]);
        for shown in [&[op, "side"] as &[&str], &[op, "side", "other"]] {
            for repo in in_each_store(four_branches_over_one_line) {
                let begun = [("main", shown), next];
                an_abort_undoes_only_what_its_card_showed(repo, op, begun).await;
            }
        }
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
/// commit, an amend or HEAD's message saved on the first is refused, not given
/// the next commit's changes.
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
    let saves: [(StopPress, Write); 3] = [
        (
            StopPress::Commit,
            commit_under(&shown, "side a", false, head.clone()).into(),
        ),
        (
            StopPress::Amend,
            commit_under(&shown, "side a", true, head.clone()).into(),
        ),
        (
            StopPress::Reword,
            reword_under(&shown, &mut repo, head.clone()),
        ),
    ];
    for (press, write) in saves {
        let id = session.submit(write).expect("accepted").id;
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

/// HEAD's message saved from the details pane, made on `stop`.
fn reword_under(stop: &StopSeen, repo: &mut TestRepo, head: HeadSeen) -> Write {
    let oid = oid(&repo.git(&["rev-parse", "HEAD"]));
    HistoryWrite::Reword {
        oid,
        message: "said again\n".into(),
        head,
        stop: stop.clone(),
    }
    .into()
}

/// A rebase put down where it stands leaves HEAD on the commit it stopped on:
/// an amend typed for that stop, by the commit box or by the message HEAD's
/// commit is shown with, is refused there, and saved where the stop stands.
#[tokio::test(flavor = "multi_thread")]
async fn an_amend_pressed_on_a_rebases_stop_is_saved_only_while_it_stands() {
    for (press, reword) in [(StopPress::Amend, false), (StopPress::Reword, true)] {
        let mut repo = four_branches_over_one_line();
        repo.git_expect_failure(&["rebase", "--exec", "false", "HEAD~1"]);
        let (sink, session) = opened(&repo).await;
        let shown = stop_shown(&sink, &session).await;
        let save = |repo: &mut TestRepo| {
            let head = repo.head_seen();
            if reword {
                reword_under(&shown, repo, head)
            } else {
                commit_under(&shown, "said again", true, head).into()
            }
        };

        let id = session.submit(save(&mut repo)).expect("accepted").id;
        assert_eq!(write_answer(&sink, id).await, None, "{press:?}");
        assert_eq!(repo.git(&["log", "-1", "--format=%s"]), "said again");
        assert_eq!(stop_shown(&sink, &session).await, shown, "{press:?}");

        repo.git(&["rebase", "--quit"]);
        let head = repo.head_seen();
        let id = session.submit(save(&mut repo)).expect("accepted").id;
        assert_eq!(
            refused_as(&sink, id).await,
            said(ReportKind::StopEnded(press), "", "rebase")
        );
        assert_eq!(repo.head_seen(), head, "{press:?}");
        session.close_and_wait().await;
    }
}

/// git takes a stopped merge down with everything it empties out of the index
/// or sets aside. An unstage of everything or a stash pressed on one, with
/// another merge — settled and staged — standing by its turn, is refused and
/// leaves that one to be finished, the index not written. Pressed on the merge
/// that stands, it goes.
#[tokio::test(flavor = "multi_thread")]
async fn an_unstage_of_everything_and_a_stash_put_down_only_the_merge_on_screen() {
    for press in [StopPress::Unstage, StopPress::Stash] {
        let mut repo = four_branches_over_one_line();
        repo.write_file("new.txt", "mine\n");
        repo.git_expect_failure(&["merge", "side"]);
        let (sink, session) = opened(&repo).await;
        let side = stop_shown(&sink, &session).await;
        repo.git(&["merge", "--abort"]);
        repo.git_expect_failure(&["merge", "other"]);
        settle_the_conflict(&mut repo);
        let tree = repo.git(&["status", "--porcelain=v2"]);
        let other = repo.git(&["rev-parse", "other"]);

        let id = session
            .submit(putting_down(press, &side))
            .expect("accepted")
            .id;
        assert_eq!(
            refused_as(&sink, id).await,
            said(ReportKind::StopEnded(press), "", "merge")
        );
        assert_eq!(repo.git(&["rev-parse", "MERGE_HEAD"]), other, "{press:?}");
        assert_eq!(repo.git(&["status", "--porcelain=v2"]), tree, "{press:?}");
        assert_eq!(repo.git(&["stash", "list"]), "", "{press:?}");
        let lines = sink.commands_since(0);
        let wrote = lines.iter().any(|line| line.contains("update-index"));
        assert!(!wrote, "{press:?}: {lines:?}");

        let shown = stop_shown(&sink, &session).await;
        let id = session
            .submit(putting_down(press, &shown))
            .expect("accepted")
            .id;
        assert_eq!(write_answer(&sink, id).await, None, "{press:?}");
        assert!(!repo.git_ok(&["rev-parse", "--verify", "MERGE_HEAD"]));
        session.close_and_wait().await;
    }
}

/// The unstage of everything, or the stash of it, `press` is, made on `stop`.
fn putting_down(press: StopPress, stop: &StopSeen) -> Write {
    let stop = stop.clone();
    if press == StopPress::Unstage {
        return TreeWrite::UnstageAll { stop }.into();
    }
    // As the app sends it (`RepoTab::stash_write`).
    let options = PushOptions {
        untracked: Untracked::Added,
        ..PushOptions::default()
    };
    StashWrite::Push {
        message: "set aside".into(),
        options,
        paths: Vec::new(),
        stop,
    }
    .into()
}

/// A stage of everything and a press that marks every conflict resolved name no
/// file, so they would take the next step's conflicts in as they stand, the
/// markers with them. Pressed on a step the rebase has left, either is refused
/// and leaves the conflict; pressed on the one that stands, it settles it.
#[tokio::test(flavor = "multi_thread")]
async fn a_press_that_names_no_file_stages_only_the_conflicts_on_screen() {
    for resolves in [false, true] {
        let mut repo = rebase_stopped_on_the_first_of_two();
        let (sink, session) = opened(&repo).await;
        let first = stop_shown(&sink, &session).await;
        repo.git_expect_failure(&["rebase", "--skip"]);
        let tree = repo.git(&["status", "--porcelain=v2"]);
        assert!(tree.contains("u UU"), "the second conflict stands: {tree}");

        let id = session
            .submit(staging_whole(resolves, &first))
            .expect("accepted")
            .id;
        assert_eq!(
            refused_as(&sink, id).await,
            said(ReportKind::StopMoved(StopPress::Stage), "", "rebase"),
            "resolves {resolves}"
        );
        assert_eq!(repo.git(&["status", "--porcelain=v2"]), tree);

        let second = stop_shown(&sink, &session).await;
        let id = session
            .submit(staging_whole(resolves, &second))
            .expect("accepted")
            .id;
        assert_eq!(write_answer(&sink, id).await, None, "resolves {resolves}");
        assert_eq!(repo.git(&["ls-files", "--unmerged"]), "");
        session.close_and_wait().await;
    }
}

/// Everything staged, or with `resolves` every conflict marked resolved,
/// pressed on `stop`.
fn staging_whole(resolves: bool, stop: &StopSeen) -> TreeWrite {
    let stop = stop.clone();
    if resolves {
        TreeWrite::StageConflicted { stop }
    } else {
        TreeWrite::StageAll { stop }
    }
}

/// Each operation git stops in, begun on the commit HEAD is on and stopped
/// with HEAD still there.
const STOPS_WHERE_HEAD_IS: [(&str, &[&str]); 4] = [
    ("merge", &["merge", "side"]),
    ("cherry-pick", &["cherry-pick", "side"]),
    ("revert", &["revert", "--no-edit", "HEAD~1"]),
    ("rebase", &["rebase", "--exec", "false", "HEAD~1"]),
];

/// A write held to what stands asks it behind everything it reads for itself —
/// the untracked files a stash takes in, whether HEAD is a commit or an empty
/// one, where the conflicts are —, as a revert can be begun while it reads:
/// refused, and the revert, the index and the files as they were left.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_stands_is_weighed_after_everything_the_write_reads_for_itself() {
    use StopPress::{Amend, Reword, Stage, Stash, Unstage};
    for (press, step) in [
        (Stash, "ls-files"),
        (Stash, "update-index --add"),
        (Unstage, "rev-parse --verify"),
        (Amend, "diff-tree"),
        (Reword, "diff-tree"),
        (Stage, "git status"),
    ] {
        let mut repo = four_branches_over_one_line();
        repo.write_file("new.txt", "mine\n");
        let (sink, session) = opened(&repo).await;
        let none = StopSeen::default();
        assert_eq!(stop_shown(&sink, &session).await, none);
        let head = repo.head_seen();
        let write = match press {
            Amend => commit_of("mine", true, head.clone()).into(),
            Reword => reword_under(&none, &mut repo, head.clone()),
            Stage => staging_whole(true, &none).into(),
            _ => putting_down(press, &none),
        };
        let repo = Arc::new(Mutex::new(repo));
        let left = Arc::new(Mutex::new(String::new()));
        let (beside, seen) = (Arc::clone(&repo), Arc::clone(&left));
        sink.hook_once(
            move |e| {
                matches!(e, SessionEvent::CommandStarted { display, operation: Some(_), .. }
                    if display.contains(step))
            },
            move || {
                let mut repo = beside.lock().unwrap();
                repo.git_expect_failure(&["revert", "--no-edit", "HEAD~1"]);
                if press != Stage {
                    settle_the_conflict(&mut repo);
                }
                *seen.lock().unwrap() = repo.git(&["status", "--porcelain=v2"]);
            },
        );
        let id = session.submit(write).expect("accepted").id;
        assert_eq!(
            refused_as(&sink, id).await,
            said(ReportKind::WhileStanding(press), "", "revert"),
            "{press:?}, {step}"
        );
        session.close_and_wait().await;
        let mut repo = repo.lock().unwrap();
        assert_eq!(repo.head_seen(), head, "{press:?}, {step}");
        assert!(repo.git_ok(&["rev-parse", "--verify", "REVERT_HEAD"]));
        assert_eq!(
            repo.git(&["status", "--porcelain=v2"]),
            *left.lock().unwrap(),
            "{press:?}, {step}"
        );
    }
}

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
type Presses = fn(&mut TestRepo) -> Vec<(StopPress, Write)>;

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

/// A commit on HEAD, an amend of it, and its message saved.
fn commits(repo: &mut TestRepo) -> Vec<(StopPress, Write)> {
    let head = repo.head_seen();
    vec![
        (
            StopPress::Commit,
            commit_of("mine", false, head.clone()).into(),
        ),
        (
            StopPress::Amend,
            commit_of("mine", true, head.clone()).into(),
        ),
        (
            StopPress::Reword,
            reword_under(&StopSeen::default(), repo, head),
        ),
    ]
}

/// Everything staged, and every conflict marked resolved.
fn both_staging(_: &mut TestRepo) -> Vec<(StopPress, Write)> {
    [false, true]
        .map(|resolves| {
            let write = staging_whole(resolves, &StopSeen::default());
            (StopPress::Stage, write.into())
        })
        .into()
}

/// Everything staged taken out of the index, and everything set aside.
fn both_put_down(_: &mut TestRepo) -> Vec<(StopPress, Write)> {
    [StopPress::Unstage, StopPress::Stash]
        .map(|press| (press, putting_down(press, &StopSeen::default())))
        .into()
}

/// `topic` merged in, its commit picked, and HEAD's reverted.
fn brought_in(repo: &mut TestRepo) -> Vec<(StopPress, Write)> {
    use platitude_core::integrate::{MergeOptions, Pressed};
    let topic = oid(&repo.git(&["rev-parse", "topic"]));
    let tip = oid(&repo.git(&["rev-parse", "HEAD"]));
    let head = repo.head_seen();
    let merge = HistoryWrite::Merge {
        on: Pressed {
            oid: topic,
            name: Some("refs/heads/topic".into()),
        },
        options: MergeOptions::default(),
        head: head.clone(),
    };
    let pick = HistoryWrite::CherryPick {
        oid: topic,
        head: head.clone(),
    };
    let revert = HistoryWrite::Revert { oid: tip, head };
    vec![
        (StopPress::Merge, merge.into()),
        (StopPress::CherryPick, pick.into()),
        (StopPress::Revert, revert.into()),
    ]
}

/// HEAD replayed onto `topic`, its commit folded into the one under it, and
/// left out.
fn rewrites(repo: &mut TestRepo) -> Vec<(StopPress, Write)> {
    use platitude_core::integrate::{Pressed, RebaseOptions};
    let topic = oid(&repo.git(&["rev-parse", "topic"]));
    let tip = oid(&repo.git(&["rev-parse", "HEAD"]));
    let head = repo.head_seen();
    let rebase = HistoryWrite::Rebase {
        onto: Pressed {
            oid: topic,
            name: None,
        },
        options: RebaseOptions::default(),
        head: head.clone(),
    };
    let squash = HistoryWrite::Squash {
        oid: tip,
        head: head.clone(),
    };
    let drop = HistoryWrite::Drop { oid: tip, head };
    vec![
        (StopPress::Rebase, rebase.into()),
        (StopPress::Squash, squash.into()),
        (StopPress::Drop, drop.into()),
    ]
}

/// The conflict of a stop settled to what HEAD has: nothing is staged, so git
/// finds nothing in a rewrite's way but the operation's own marker.
fn settle_to_heads_side(repo: &mut TestRepo) {
    repo.git(&["checkout", "-q", "HEAD", "--", "."]);
}

/// HEAD moved to its parent, each way the index and the files can go.
fn resets(repo: &mut TestRepo) -> Vec<(StopPress, Write)> {
    use platitude_core::branch::ResetMode;
    let at = oid(&repo.git(&["rev-parse", "HEAD~1"]));
    let head = repo.head_seen();
    [ResetMode::Soft, ResetMode::Mixed, ResetMode::Hard]
        .map(|mode| {
            let head = head.clone();
            let reset = TreeWrite::Reset { at, mode, head };
            (StopPress::Reset, reset.into())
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

/// `git add --all` takes conflicts in as resolved, whoever stopped on them:
/// pressed with none on screen, neither press that names no file does.
#[tokio::test(flavor = "multi_thread")]
async fn a_press_that_names_no_file_resolves_no_conflict_that_stands_by_its_turn() {
    none_pressed_with_none_standing_meets_one(both_staging, |_| {}).await;
}

/// git's `reset` with no paths and its `stash push` take a merge, a pick or a
/// revert down unsaid: pressed with none on screen, neither does.
#[tokio::test(flavor = "multi_thread")]
async fn an_unstage_and_a_stash_take_down_no_operation_that_stands_by_their_turn() {
    none_pressed_with_none_standing_meets_one(both_put_down, settle_the_conflict).await;
}

/// git merges over a settled revert, taking its marker down on the way, and
/// lays a merge, a pick or a revert into a rebase stopped with nothing staged.
/// The rest it turns down in words of its own.
#[tokio::test(flavor = "multi_thread")]
async fn a_merge_a_pick_and_a_revert_are_laid_into_no_operation() {
    none_pressed_with_none_standing_meets_one(brought_in, settle_the_conflict).await;
}

/// git replays over a merge, a pick or a revert settled to nothing, ending it
/// unsaid or leaving it under a rebase of its own; with anything staged it
/// turns a rewrite down in the words of a dirty tree.
#[tokio::test(flavor = "multi_thread")]
async fn a_rebase_a_squash_and_a_drop_go_over_no_operation_that_stands_by_their_turn() {
    crate::support::session::install_todo_editor();
    for left in [settle_to_heads_side, settle_the_conflict] {
        none_pressed_with_none_standing_meets_one(rewrites, left).await;
    }
}

/// git's fast-forward takes a settled revert's message with it and leaves the
/// revert standing, which then has nothing to commit under. A merge and a pick
/// git turns down in words of its own.
#[tokio::test(flavor = "multi_thread")]
async fn a_pull_is_made_under_no_operation_that_stands_by_its_turn() {
    for (op, line) in STOPS_WHERE_HEAD_IS {
        // On its branch throughout: a rebase takes HEAD off it.
        if op == "rebase" {
            continue;
        }
        let (bare, mut repo) = origin_and_clone();
        for (text, subject) in [("1\n", "f1"), ("22\n", "f2"), ("333\n", "f3")] {
            repo.commit_file("f.txt", text, subject);
        }
        repo.git(&["push", "-q", "-u", "origin", "main"]);
        repo.git(&["switch", "-q", "-c", "side", "HEAD~1"]);
        repo.commit_file("f.txt", "side\n", "side change");
        repo.git(&["switch", "-q", "main"]);
        moved_over_there(&bare, "main", "q.txt", "far");
        let (sink, session) = opened(&repo).await;
        assert_eq!(stop_shown(&sink, &session).await, StopSeen::default());
        let head = repo.head_seen();

        repo.git_expect_failure(line);
        settle_the_conflict(&mut repo);
        let standing = stop_shown(&sink, &session).await;
        let id = session
            .submit(RemoteWrite::Pull { head: head.clone() })
            .expect("accepted")
            .id;
        assert_eq!(
            refused_as(&sink, id).await,
            said(ReportKind::WhileStanding(StopPress::Pull), "", op)
        );
        assert_eq!(repo.head_seen(), head, "{op}");
        assert_eq!(stop_shown(&sink, &session).await, standing, "{op}");

        let id = session
            .submit(HistoryWrite::Resolve {
                continuation: Continuation::Continue,
                seen: standing,
            })
            .expect("accepted")
            .id;
        assert_eq!(write_answer(&sink, id).await, None, "{op} goes on");
        assert_ne!(repo.head_seen(), head, "{op}");
        session.close_and_wait().await;
    }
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
