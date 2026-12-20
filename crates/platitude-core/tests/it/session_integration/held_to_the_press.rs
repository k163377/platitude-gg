//! A write holds to what its press showed: the commit a name's row stood on
//! (`writes::held`), where HEAD was (`HeadSeen`), and what operation stood
//! (`held_to_the_stop`). What changed between the press and the write's turn —
//! from outside the window, or by a write queued ahead — has the write refused
//! before git runs anything, never act on what the name holds by then. A pull
//! goes on instead: it follows the branch it was pressed on, which git can be
//! handed wherever HEAD has gone.

use crate::support::exec::{beside, env};
use crate::support::remote::{
    a_branch_over_there, far_tag, moved_over_there, origin_and_clone, row,
};
use crate::support::session::{CaptureSink, TestSession, opened, write_answer};
use crate::support::{TestRepo, oid};
use platitude_core::commit::CommitOptions;
use platitude_core::integrate::StopSeen;
use platitude_core::report::ReportKind;
use platitude_core::sequencer::{RebaseStep, TodoAction};
use platitude_core::session::{
    FarTagWrite, HeadSeen, HistoryWrite, NameWrite, RemoteWrite, SessionEvent, TreeWrite, Write,
};
use platitude_core::{Oid, OperationId};
use std::sync::Arc;

/// What a refusal says, for the screen to write both lines from: its kind,
/// the name it is about and the one fact beside it (`WriteReport`).
pub(super) type Said = (ReportKind, String, String);

pub(super) fn said(kind: ReportKind, name: &str, fact: &str) -> Option<Said> {
    Some((kind, name.to_string(), fact.to_string()))
}

/// What the write accepted under `id` was refused with; `None` where it
/// went in.
pub(super) async fn refused_as(sink: &CaptureSink, id: OperationId) -> Option<Said> {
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

pub(super) fn commit_of(message: &str, amend: bool, head: HeadSeen) -> TreeWrite {
    commit_under(&StopSeen::default(), message, amend, head)
}

/// [`commit_of`], pressed on a box that showed `stop` standing.
pub(super) fn commit_under(
    stop: &StopSeen,
    message: &str,
    amend: bool,
    head: HeadSeen,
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

/// A write held to HEAD, with the one of its own commands another git gets in
/// ahead of.
struct Reading {
    /// The word its refusal carries.
    word: &'static str,
    press: Box<dyn Fn(HeadSeen) -> Write>,
    /// What the command's log line holds.
    step: &'static str,
    /// What the other git does there.
    meanwhile: &'static [&'static str],
    refused: ReportKind,
}

/// The rebase screen's plan over the one commit `tip`, on top of `below`, its
/// message said again.
fn plan_saying_again(below: Oid, tip: Oid, head: HeadSeen) -> HistoryWrite {
    HistoryWrite::RebaseInteractive {
        upstream: below.to_hex(),
        steps: vec![RebaseStep {
            action: TodoAction::Reword,
            message: Some("said again\n".into()),
            ..RebaseStep::pick(tip.to_hex(), "its subject")
        }],
        options: platitude_core::integrate::RebaseOptions::default(),
        expect_head: tip,
        head,
    }
}

/// Every write that reads for itself before git, on a [`side_and_a_loose_commit`]
/// with `topic` on the `loose` commit and one commit more on `main`, `two`, so
/// that `one` is below its tip. The ones about `two` as the tip are first: the
/// ones after them land more.
fn writes_that_read(root: Oid, one: Oid, two: Oid, loose: Oid) -> Vec<Reading> {
    use platitude_core::branch::ResetMode;
    use platitude_core::integrate::{MergeOptions, Pressed, RebaseOptions};
    const LANDS: &[&str] = &["commit", "-q", "--allow-empty", "-m", "from a terminal"];
    const LEAVES: &[&str] = &["switch", "-q", "-C", "aside"];

    let reset = |mode| {
        move |head| {
            Write::from(TreeWrite::Reset {
                at: root,
                mode,
                head,
            })
        }
    };
    let merge = |name: &'static str| {
        move |head| {
            Write::from(HistoryWrite::Merge {
                on: Pressed {
                    oid: loose,
                    name: Some(name.into()),
                },
                options: MergeOptions::default(),
                head,
            })
        }
    };
    let rebase = move |head| {
        Write::from(HistoryWrite::Rebase {
            onto: Pressed {
                oid: loose,
                name: None,
            },
            options: RebaseOptions::default(),
            head,
        })
    };
    let plan = move |head| plan_saying_again(one, two, head).into();
    let amend = |head| commit_of("reworded", true, head).into();
    let squash = move |head| HistoryWrite::Squash { oid: one, head }.into();
    let drop = move |head| HistoryWrite::Drop { oid: one, head }.into();
    let reword = |oid| {
        move |head| {
            Write::from(HistoryWrite::Reword {
                oid,
                message: "said again\n".into(),
                head,
                stop: StopSeen::default(),
            })
        }
    };
    let lands = |word, press, step| Reading {
        word,
        press,
        step,
        meanwhile: LANDS,
        refused: ReportKind::HeadMoved,
    };
    let leaves = |word, press, step| Reading {
        word,
        press,
        step,
        meanwhile: LEAVES,
        refused: ReportKind::HeadLeft,
    };
    vec![
        leaves("rebase", Box::new(plan), "HEAD^{commit}"),
        leaves("rebase", Box::new(plan), "stash push"),
        // Of the tip, which is amended: no replay's reads come before it.
        leaves("reword", Box::new(reword(two)), "diff-tree"),
        lands("reset", Box::new(reset(ResetMode::Hard)), "write-tree"),
        lands("reset", Box::new(reset(ResetMode::Soft)), "HEAD^{commit}"),
        lands("amend", Box::new(amend), "HEAD^{commit}"),
        lands("amend", Box::new(amend), "diff-tree"),
        leaves("merge", Box::new(merge("refs/heads/topic")), "for-each-ref"),
        // Its ref off the row's commit, which is merged under the ref's name.
        leaves("merge", Box::new(merge("refs/heads/side")), "fmt-merge-msg"),
        leaves("rebase", Box::new(rebase), "HEAD^{commit}"),
        // Between the two attempts of one that carries the work across.
        leaves("rebase", Box::new(rebase), "stash push"),
        leaves("squash", Box::new(squash), "~1^{commit}"),
        leaves("squash", Box::new(squash), "HEAD^{commit}"),
        leaves("squash", Box::new(squash), "stash push"),
        leaves("drop", Box::new(drop), "~1^{commit}"),
        leaves("reword", Box::new(reword(one)), "~1^{commit}"),
    ]
}

/// What a write held to HEAD reads for itself — a hard reset's copy of the
/// work, the commit it moves off, every branch's tip before a rebase, the
/// commits a one-commit rewrite replays, the name a merge is titled by — can
/// take a while, and where HEAD went meanwhile is nothing the press showed:
/// refused, a commit that landed, the branch gone to and the work left alone,
/// and nothing on the discard record.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn head_is_weighed_after_everything_the_write_reads_for_itself() {
    crate::support::session::install_todo_editor();
    let (mut repo, root, loose) = side_and_a_loose_commit();
    repo.git(&["branch", "topic", &loose.to_hex()]);
    let one = oid(&repo.git(&["rev-parse", "HEAD"]));
    let two = oid(&repo.commit_file_id("c.txt", "2\n", "two"));
    let (sink, session) = opened(&repo).await;
    for read in writes_that_read(root, one, two, loose) {
        let Reading {
            word,
            press,
            step,
            meanwhile,
            refused,
        } = read;
        repo.git(&["switch", "-q", "main"]);
        repo.write_file("b.txt", "mine\n");
        let dir = repo.path.clone();
        sink.hook_once(
            move |e| {
                matches!(e, SessionEvent::CommandStarted { display, operation: Some(_), .. }
                    if display.contains(step))
            },
            move || {
                beside(&dir, meanwhile);
                beside(&dir, &["update-ref", "refs/seen/head", "HEAD"]);
            },
        );
        let id = session
            .submit(press(repo.head_seen()))
            .expect("accepted")
            .id;
        assert_eq!(
            refused_as(&sink, id).await,
            said(refused, "main", word),
            "{word}, {step}"
        );
        let head = repo.git(&["rev-parse", "HEAD"]);
        assert_eq!(
            repo.git(&["rev-parse", "refs/seen/head"]),
            head,
            "{word}, {step}"
        );
        let kept = std::fs::read_to_string(repo.path.join("b.txt")).expect("read");
        assert_eq!(kept, "mine\n", "{word}, {step}");
        assert_eq!(repo.git(&["stash", "list"]), "", "{word}, {step}");
    }
    let (executor, cancel) = env();
    let listed = platitude_core::discards::read_repo(&executor, &repo.path, None, &cancel)
        .await
        .expect("read the discard log");
    assert_eq!(listed, [], "nothing was thrown away");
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

    crate::support::session::install_todo_editor();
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
        (plan_saying_again(tip, tip, head()).into(), "rebase"),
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
                stop: platitude_core::integrate::StopSeen::default(),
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

/// Asked again where the pull is run a second time, behind the stash that took
/// the work out of its way: HEAD switched to another branch as that stash was
/// made, the branch pressed on is fetched into by its name. The branch HEAD is
/// on by then, behind the same upstream, stays; the work is back in the files.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_pull_run_again_behind_a_stash_finds_its_branch_again() {
    let (bare, mut work, sink, session) = tracking_main_beside_side().await;
    work.git(&["branch", "--set-upstream-to=origin/main", "side"]);
    let theirs = moved_over_there(&bare, "main", "theirs.txt", "pushed since our fetch");
    let side = work.git(&["rev-parse", "side"]);
    work.write_file("theirs.txt", "mine\n");
    let dir = work.path.clone();
    sink.hook_once(
        |e| matches!(e, SessionEvent::CommandStarted { display, .. } if display.contains("stash push")),
        move || {
            beside(&dir, &["switch", "-q", "side"]);
        },
    );

    let id = session
        .submit(RemoteWrite::Pull {
            head: work.head_seen(),
        })
        .expect("accepted")
        .id;
    let answer = write_answer(&sink, id).await;
    assert_eq!(work.git(&["symbolic-ref", "--short", "HEAD"]), "side");
    assert_eq!(work.git(&["rev-parse", "side"]), side, "side stayed");
    assert_eq!(work.git(&["rev-parse", "main"]), theirs, "main came up");
    assert_eq!(answer, None);
    assert!(went_aside(&sink, id));
    let kept = std::fs::read_to_string(work.path.join("theirs.txt")).expect("read");
    assert_eq!(kept, "mine\n", "the work came back");
    assert_eq!(work.git(&["stash", "list"]), "");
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
            head: HeadSeen::on("", Some(tip)),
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
