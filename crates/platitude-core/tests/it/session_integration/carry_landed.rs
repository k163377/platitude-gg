//! A carried command that landed and then failed on the rest of its write —
//! the work that did not all come back out of the stash, a post-checkout
//! hook's status — still does what a landing owes (`build::Landed`): the
//! upstream of a branch the move made, the discard record's entry of the
//! branches a rebase moved together, and what the page is told of the
//! landing. The answer is the failure all the same, said to have come behind
//! a landing ([`SessionEvent::WriteFailedBehind`]) — as no refusal is.

use crate::support::exec::env;
use crate::support::integrate::branch_row;
use crate::support::remote::origin_and_clone;
use crate::support::session::{
    CaptureSink, failed_behind, install_todo_editor, opened, rewrote, rows_ended, write_answer,
};
use crate::support::{TestRepo, oid};
use platitude_core::CommandEnd;
use platitude_core::branch::CheckoutTarget;
use platitude_core::discards::{self, Restore};
use platitude_core::integrate::{MergeOptions, RebaseOptions};
use platitude_core::refs::RefNamespace;
use platitude_core::remote::TrackingRef;
use platitude_core::sequencer::{RebaseStep, TodoAction};
use platitude_core::session::{HistoryWrite, MoveSeen, RemoteWrite, SessionEvent, TreeWrite};
use platitude_core::worktrees::WorktreeOn;

/// What fails behind a landing that puts a tracked `theirs.txt` down.
#[derive(Debug, Clone, Copy)]
enum Fails {
    /// The carried work's own `theirs.txt`, untracked, has nowhere to go.
    Restore,
    /// The hook git runs once HEAD has moved. `switch` ends in 1 whatever
    /// the hook ended in.
    Hook,
    /// The hook over the landing, and then the work behind it.
    Both,
}

impl Fails {
    const EACH: [Self; 3] = [Self::Restore, Self::Hook, Self::Both];

    /// Last in the setup: the hook runs for the test's own moves too.
    fn arm(self, repo: &TestRepo) {
        if matches!(self, Self::Restore | Self::Both) {
            repo.write_file("theirs.txt", "mine, uncommitted\n");
        }
        if matches!(self, Self::Hook | Self::Both) {
            repo.write_hook("post-checkout", "echo \"the hook says no\" >&2\nexit 2\n");
        }
    }

    /// The stash entries left standing: the carry's own, for what did not
    /// come back.
    fn entries_left(self) -> usize {
        match self {
            Self::Restore | Self::Both => 1,
            Self::Hook => 0,
        }
    }

    /// A failure is the `answer`, and work left in the stash is the one said:
    /// git names the file that had nowhere to go, where a hook's no names
    /// none.
    fn answers(self, answer: Option<&str>, case: &str) {
        let said = answer.unwrap_or_else(|| panic!("{case}: the failure is the answer"));
        assert_eq!(
            said.contains("theirs.txt"),
            self.entries_left() > 0,
            "{case}: {said}"
        );
    }
}

/// How many stash entries stand.
fn entries(repo: &mut TestRepo) -> usize {
    repo.git(&["stash", "list"]).lines().count()
}

/// The branch HEAD is on.
fn on(repo: &mut TestRepo) -> String {
    repo.git(&["rev-parse", "--abbrev-ref", "HEAD"])
}

/// `main` on a root, and `origin`'s `x` a commit on that adds `theirs.txt`,
/// as a fetch leaves it. Answers where `x` is.
fn with_a_reading() -> (TestRepo, platitude_core::Oid) {
    let mut repo = TestRepo::init();
    repo.commit_file("seed.txt", "seed\n", "root");
    repo.git(&["config", "remote.origin.url", "../nowhere"]);
    repo.git(&[
        "config",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    repo.git(&["switch", "-q", "-c", "tmp"]);
    let at = repo.commit_file_id("theirs.txt", "only over there\n", "over there");
    repo.git(&["update-ref", "refs/remotes/origin/x", &at]);
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["branch", "-q", "-D", "tmp"]);
    (repo, oid(&at))
}

/// The upstream `branch` is set to, as its two keys spell it.
fn upstream(repo: &mut TestRepo, branch: &str) -> Option<(String, String)> {
    let [remote, merge] = ["remote", "merge"].map(|key| format!("branch.{branch}.{key}"));
    (repo.git_ok(&["config", &remote]) && repo.git_ok(&["config", &merge])).then(|| {
        (
            repo.git(&["config", &remote]),
            repo.git(&["config", &merge]),
        )
    })
}

/// A remote branch's local one is made, landed on and set to track it,
/// whatever fails behind the move.
#[tokio::test(flavor = "multi_thread")]
async fn a_branch_made_off_a_remote_one_tracks_it_whatever_fails_behind_the_move() {
    for fails in Fails::EACH {
        let (mut repo, at) = with_a_reading();
        fails.arm(&repo);
        let (sink, session) = opened(&repo).await;

        let asked = session
            .submit(TreeWrite::Checkout {
                target: CheckoutTarget::Create {
                    local: "x".into(),
                    at,
                    reading: TrackingRef::listed("origin/x"),
                },
            })
            .expect("accepted")
            .id;

        let error = write_answer(&sink, asked).await;
        fails.answers(error.as_deref(), &format!("{fails:?}"));
        assert!(failed_behind(&sink, asked), "{fails:?}");
        assert_eq!(on(&mut repo), "x", "{fails:?}");
        assert_eq!(entries(&mut repo), fails.entries_left(), "{fails:?}");
        let origin = ("origin".to_string(), "refs/heads/x".to_string());
        assert_eq!(upstream(&mut repo, "x"), Some(origin), "{fails:?}");
        session.close_and_wait().await;
    }
}

/// A hook's no is a failed row of the log, its words under it: the notice
/// sends the reader there. A refusal the carry goes round is git's answer, and
/// raises nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_hooks_no_is_a_failed_row_and_a_refusal_gone_round_is_not() {
    for fails in Fails::EACH {
        let (repo, at) = with_a_reading();
        fails.arm(&repo);
        let (sink, session) = opened(&repo).await;

        let asked = session
            .submit(TreeWrite::Checkout {
                target: CheckoutTarget::Create {
                    local: "x".into(),
                    at,
                    reading: TrackingRef::listed("origin/x"),
                },
            })
            .expect("accepted")
            .id;
        assert!(write_answer(&sink, asked).await.is_some(), "{fails:?}");

        let rows = rows_ended(&sink, "git switch");
        let ended_in = |code| rows.iter().filter(move |(end, _)| *end == code);
        let gone_round = ended_in(CommandEnd::Answered(1)).count();
        let failed = ended_in(CommandEnd::Exited(1)).count();
        let expected = match fails {
            Fails::Restore => (1, 0),
            Fails::Hook => (0, 1),
            Fails::Both => (1, 1),
        };
        assert_eq!((gone_round, failed), expected, "{fails:?}: {rows:?}");
        assert!(
            ended_in(CommandEnd::Exited(1)).all(|(_, said)| said.contains("the hook says no")),
            "{fails:?}: {rows:?}"
        );
        session.close_and_wait().await;
    }
}

/// The branch made off a remote one for a new worktree is set to track it, over
/// the no of a hook git runs there: git keeps the worktree.
#[tokio::test(flavor = "multi_thread")]
async fn a_worktrees_branch_made_off_a_remote_one_tracks_it_over_its_hooks_no() {
    let (mut repo, at) = with_a_reading();
    Fails::Hook.arm(&repo);
    let path = repo.path.with_file_name("x-tree");
    let (sink, session) = opened(&repo).await;

    let asked = session
        .submit(TreeWrite::AddWorktree {
            path: path.to_string_lossy().into_owned(),
            on: WorktreeOn::Tracking {
                local: "x".into(),
                at,
                reading: TrackingRef::listed("origin/x"),
            },
            name: "x-tree".into(),
        })
        .expect("accepted")
        .id;

    let error = write_answer(&sink, asked).await;
    assert!(error.is_some(), "the hook's no is the answer");
    assert!(path.join("theirs.txt").is_file(), "git kept the worktree");
    let origin = ("origin".to_string(), "refs/heads/x".to_string());
    assert_eq!(upstream(&mut repo, "x"), Some(origin));
    session.close_and_wait().await;
}

/// A branch of the name there already, HEAD on it at the very commit the
/// remote one shows: git refuses to make it, and that is no landing — the
/// upstream it has stays.
#[tokio::test(flavor = "multi_thread")]
async fn a_name_taken_by_the_branch_head_is_on_is_no_landing() {
    let (mut repo, _) = with_a_reading();
    let at = repo.git(&["rev-parse", "main"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", &at]);
    repo.git(&["branch", "-q", "--set-upstream-to=origin/x", "main"]);
    let (sink, session) = opened(&repo).await;

    let asked = session
        .submit(TreeWrite::Checkout {
            target: CheckoutTarget::Create {
                local: "main".into(),
                at: oid(&at),
                reading: TrackingRef::listed("origin/main"),
            },
        })
        .expect("accepted")
        .id;

    assert!(write_answer(&sink, asked).await.is_some(), "git refuses");
    assert!(!failed_behind(&sink, asked));
    let standing = ("origin".to_string(), "refs/heads/x".to_string());
    assert_eq!(upstream(&mut repo, "main"), Some(standing));
    session.close_and_wait().await;
}

/// What git turns the move of HEAD's own branch down over.
#[derive(Debug, Clone, Copy)]
enum TurnedDown {
    /// Another git's lock on the index: 128.
    Lock,
    /// Unmerged paths, no operation standing: 1, as over a hook's no.
    Unmerged,
}

/// HEAD on its branch is no landing where git turned down moving that branch
/// from under it: level with where it was to go, or past it. Nothing is said
/// to be written over — where it was to go is an amended commit, so the
/// reflog has one it replaced —, and the lock's refusal, which its code tells
/// apart, is the last git asked.
#[tokio::test(flavor = "multi_thread")]
async fn a_refused_move_of_the_branch_head_is_on_is_no_landing() {
    for (over, level) in [TurnedDown::Lock, TurnedDown::Unmerged]
        .into_iter()
        .flat_map(|over| [true, false].map(|level| (over, level)))
    {
        let case = format!("{over:?}, level {level}");
        let mut repo = TestRepo::init();
        repo.commit_file("seed.txt", "seed\n", "root");
        if matches!(over, TurnedDown::Unmerged) {
            repo.write_file("seed.txt", "mine\n");
            repo.git(&["stash", "push", "-q"]);
        }
        repo.commit_file("seed.txt", "theirs\n", "a");
        repo.git(&["commit", "-q", "--amend", "-m", "a, amended"]);
        let onto = oid(&repo.git(&["rev-parse", "HEAD"]));
        repo.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
        if !level {
            repo.commit_file("later.txt", "l\n", "past it");
        }
        let tip = oid(&repo.git(&["rev-parse", "HEAD"]));
        if matches!(over, TurnedDown::Unmerged) {
            assert!(!repo.git_ok(&["stash", "pop"]), "{case}: it conflicts");
        }
        let (sink, session) = opened(&repo).await;
        if matches!(over, TurnedDown::Lock) {
            repo.write_file(".git/index.lock", "");
        }

        let asked = session
            .submit(TreeWrite::CheckoutMovingBranch {
                local: "main".into(),
                start: "origin/main".into(),
                leaving: None,
                agreed: Some(MoveSeen { tip, onto }),
            })
            .expect("accepted")
            .id;

        let error = write_answer(&sink, asked).await;
        assert!(error.is_some(), "{case}: git's refusal is the answer");
        assert!(!failed_behind(&sink, asked), "{case}");
        assert_eq!(repo.git(&["rev-parse", "main"]), tip.to_hex(), "{case}");
        assert_eq!(
            sink.count(|e| matches!(e, SessionEvent::MoveRanOver { .. })),
            0,
            "{case}: nothing was written over"
        );
        assert!(!seat_lit(&sink), "{case}: nothing is gone");
        if matches!(over, TurnedDown::Lock) {
            let last = last_asked_of_git(&sink);
            assert!(last.starts_with("git switch"), "{case}: {last}");
        }
        session.close_and_wait().await;
    }
}

/// The last command a write asked of git.
fn last_asked_of_git(sink: &CaptureSink) -> String {
    let events = sink.events.lock().unwrap();
    let asked = events.iter().rev().find_map(|e| match e {
        SessionEvent::CommandStarted {
            display,
            asked: true,
            ..
        } => Some(display.clone()),
        _ => None,
    });
    asked.expect("the write ran git")
}

/// Work carried over a move whose hook then says no comes back as it does
/// over one whose hook says nothing: the staged half staged.
#[tokio::test(flavor = "multi_thread")]
async fn work_carried_over_a_hooks_no_comes_back_split_as_it_was() {
    let mut repo = TestRepo::init();
    repo.commit_file("both.txt", "l1\nl2\nl3\nl4\nl5\n", "root");
    repo.commit_file("seed.txt", "seed\n", "seed");
    repo.git(&["switch", "-q", "-c", "other"]);
    repo.commit_file("both.txt", "l1-THEIRS\nl2\nl3\nl4\nl5\n", "other");
    repo.git(&["switch", "-q", "main"]);
    repo.write_file("both.txt", "l1\nl2\nl3\nl4\nl5-MINE\n");
    repo.write_file("seed.txt", "seed\nstaged\n");
    repo.git(&["add", "seed.txt"]);
    Fails::Hook.arm(&repo);
    let (sink, session) = opened(&repo).await;

    let asked = session
        .submit(TreeWrite::Checkout {
            target: CheckoutTarget::Branch {
                name: "other".into(),
            },
        })
        .expect("accepted")
        .id;

    let error = write_answer(&sink, asked).await;
    assert!(error.is_some(), "the hook's no is the answer");
    assert!(failed_behind(&sink, asked));
    assert_eq!(on(&mut repo), "other");
    assert_eq!(entries(&mut repo), 0, "nothing left in the stash");
    assert_eq!(
        std::fs::read_to_string(repo.path.join("both.txt")).unwrap(),
        "l1-THEIRS\nl2\nl3\nl4\nl5-MINE\n"
    );
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "seed.txt");
    assert_eq!(repo.git(&["diff", "--name-only"]), "both.txt");
    session.close_and_wait().await;
}

/// Whether the discard log's seat was told of something gone.
fn seat_lit(sink: &CaptureSink) -> bool {
    sink.count(|e| matches!(e, SessionEvent::DiscardsChanged { .. })) > 0
}

/// `Move other to main` agreed to, `other` given a commit and `main` moved on
/// from outside while the question stood: the move lands on the commit the
/// question showed, and what it took, the commit from outside and the start
/// that stands elsewhere are said whatever fails behind it — from another
/// branch, and from `other` itself, which one switch moves from under HEAD.
#[tokio::test(flavor = "multi_thread")]
async fn a_branch_moved_and_landed_on_says_what_it_took_whatever_fails_behind_it() {
    for (from, fails) in ["here", "other"]
        .into_iter()
        .flat_map(|from| Fails::EACH.map(|fails| (from, fails)))
    {
        let mut repo = TestRepo::init();
        repo.commit_file("seed.txt", "seed\n", "root");
        repo.git(&["branch", "here"]);
        repo.git(&["switch", "-q", "-c", "other"]);
        let tip = oid(&repo.commit_file_id("other.txt", "o\n", "only on other"));
        repo.commit_file("outside.txt", "o\n", "written from outside");
        repo.git(&["switch", "-q", "main"]);
        let onto = oid(&repo.commit_file_id("theirs.txt", "only on main\n", "main"));
        repo.commit_file("later.txt", "l\n", "main, moved on");
        repo.git(&["switch", "-q", from]);
        fails.arm(&repo);
        let (sink, session) = opened(&repo).await;

        let asked = session
            .submit(TreeWrite::CheckoutMovingBranch {
                local: "other".into(),
                start: "main".into(),
                leaving: None,
                agreed: Some(MoveSeen { tip, onto }),
            })
            .expect("accepted")
            .id;

        let case = format!("from {from}, {fails:?}");
        let error = write_answer(&sink, asked).await;
        fails.answers(error.as_deref(), &case);
        assert!(failed_behind(&sink, asked), "{case}");
        assert_eq!(on(&mut repo), "other", "{case}");
        assert_eq!(repo.git(&["rev-parse", "other"]), onto.to_hex(), "{case}");
        assert_eq!(
            repo.git(&["status", "--porcelain"]),
            "",
            "{case}: the files and the index are the ones it landed with"
        );
        assert!(seat_lit(&sink), "{case}: the commits it took are listed");
        assert_eq!(
            sink.count(
                |e| matches!(e, SessionEvent::MoveRanOver { local, count: 1 } if local == "other")
            ),
            1,
            "{case}: the commit written from outside is said"
        );
        assert_eq!(
            sink.count(|e| matches!(e, SessionEvent::MoveNeedsAsk { follow: true, .. })),
            1,
            "{case}: the start stands elsewhere"
        );
        session.close_and_wait().await;
    }
}

/// The names of the branches each entry of the discard log brings back, the
/// carry's entry dropped first: made on the tip the write moved off, it
/// holds those commits, and the log lists what nothing holds.
async fn brought_back(repo: &mut TestRepo) -> Vec<Vec<String>> {
    repo.git(&["stash", "drop", "-q"]);
    let (executor, cancel) = env();
    discards::read_repo(&executor, &repo.path, None, &cancel)
        .await
        .expect("read the discard log")
        .iter()
        .map(|entry| {
            let parts = entry.parts.iter();
            parts
                .filter_map(|part| match &part.restore {
                    Restore::Branch { name, .. } => Some(name.clone()),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

/// What the page was told of the row a write went onto: a rebase or not,
/// the ref's kind and name.
fn row_told(sink: &CaptureSink) -> Option<(bool, RefNamespace, String)> {
    let events = sink.events.lock().unwrap();
    events.iter().find_map(|e| match e {
        SessionEvent::RowRefMoved {
            rebase,
            space,
            name,
            ..
        } => Some((*rebase, *space, name.clone())),
        _ => None,
    })
}

/// A branch `topic` with a tracked edit in the way of a rebase and the
/// untracked `theirs.txt`, which `main` — moved on since its row was
/// pressed — tracks; `alias` stands on `topic`'s tip, and the two move
/// together (the person's own `rebase.updateRefs`).
fn a_landing_that_takes_the_files_place() -> (TestRepo, platitude_core::integrate::Pressed) {
    let mut repo = TestRepo::init();
    repo.commit_file("seed.txt", "seed\n", "root");
    repo.git(&["switch", "-q", "-c", "topic"]);
    repo.commit_file("topic.txt", "t\n", "topic");
    repo.git(&["branch", "alias"]);
    repo.git(&["switch", "-q", "main"]);
    repo.commit_file("theirs.txt", "only on main\n", "main");
    let pressed = branch_row(&mut repo, "main");
    repo.commit_file("later.txt", "l\n", "main, moved on");
    repo.git(&["switch", "-q", "topic"]);
    repo.git(&["config", "rebase.updateRefs", "true"]);
    repo.write_file("seed.txt", "seed\nand an edit\n");
    Fails::Restore.arm(&repo);
    (repo, pressed)
}

/// A rebase that landed with part of the work left in the stash: the two
/// branches it moved are one entry, the seat is lit, and that the row's
/// branch stands elsewhere is told.
#[tokio::test(flavor = "multi_thread")]
async fn a_rebase_that_left_work_in_the_stash_records_and_tells_its_landing() {
    let (mut repo, onto) = a_landing_that_takes_the_files_place();
    let head = repo.head_seen();
    let topic = oid(&repo.git(&["rev-parse", "topic"]));
    let (sink, session) = opened(&repo).await;

    let asked = session
        .submit(HistoryWrite::Rebase {
            onto,
            options: RebaseOptions::default(),
            head,
        })
        .expect("accepted")
        .id;

    let error = write_answer(&sink, asked).await;
    assert!(error.is_some(), "the restore's failure is the answer");
    assert!(failed_behind(&sink, asked));
    assert_eq!(entries(&mut repo), 1, "theirs.txt is in the stash");
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s", "topic~1"]),
        "main",
        "the rebase landed"
    );
    assert_eq!(
        brought_back(&mut repo).await,
        [["alias-pgg-restored", "topic-pgg-restored"]],
        "one entry for both"
    );
    assert!(seat_lit(&sink));
    let main = (true, RefNamespace::LocalBranch, "main".to_string());
    assert_eq!(row_told(&sink), Some(main));
    let now = oid(&repo.git(&["rev-parse", "topic"]));
    assert_eq!(rewrote(&sink, 0), [(topic, now)]);
    session.close_and_wait().await;
}

/// So does a merge tell of its row.
#[tokio::test(flavor = "multi_thread")]
async fn a_merge_that_left_work_in_the_stash_tells_its_landing() {
    let (mut repo, on) = a_landing_that_takes_the_files_place();
    let (head, merged) = (repo.head_seen(), on.oid);
    let (sink, session) = opened(&repo).await;

    let asked = session
        .submit(HistoryWrite::Merge {
            on,
            options: MergeOptions::default(),
            head,
        })
        .expect("accepted")
        .id;

    let error = write_answer(&sink, asked).await;
    assert!(error.is_some(), "the restore's failure is the answer");
    assert!(failed_behind(&sink, asked));
    assert_eq!(entries(&mut repo), 1, "theirs.txt is in the stash");
    assert_eq!(repo.git(&["rev-parse", "HEAD^2"]), merged.to_hex());
    let main = (false, RefNamespace::LocalBranch, "main".to_string());
    assert_eq!(row_told(&sink), Some(main));
    session.close_and_wait().await;
}

/// And a pull of its fast-forward.
#[tokio::test(flavor = "multi_thread")]
async fn a_pull_that_left_work_in_the_stash_tells_its_landing() {
    let (bare, mut work) = origin_and_clone();
    work.git(&["push", "origin", "main"]);
    work.git(&["branch", "--set-upstream-to=origin/main", "main"]);
    let theirs = work.commit_file_id("theirs.txt", "only over there\n", "over there");
    work.git(&["push", "origin", "main"]);
    work.git(&["reset", "-q", "--hard", "HEAD^"]);
    Fails::Restore.arm(&work);
    let (sink, session) = opened(&work).await;

    let asked = session
        .submit(RemoteWrite::Pull {
            head: work.head_seen(),
        })
        .expect("accepted")
        .id;

    Fails::Restore.answers(write_answer(&sink, asked).await.as_deref(), "a pull");
    assert!(failed_behind(&sink, asked));
    assert_eq!(entries(&mut work), 1, "theirs.txt is in the stash");
    assert_eq!(work.git(&["rev-parse", "HEAD"]), theirs);
    session.close_and_wait().await;
    drop(bare);
}

/// And a replayed plan — a one-commit edit (`replay_edit`) and the rebase
/// screen's own — records what it moved: without the commit that took
/// `theirs.txt` away, the file is back where the carried one goes.
#[tokio::test(flavor = "multi_thread")]
async fn a_plan_that_left_work_in_the_stash_records_its_landing() {
    install_todo_editor();
    for screens_own in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("seed.txt", "seed\n", "root");
        let adds = repo.commit_file_id("theirs.txt", "tracked\n", "adds it");
        repo.git(&["rm", "-q", "theirs.txt"]);
        repo.git(&["commit", "-q", "-m", "takes it away"]);
        let dropped = oid(&repo.git(&["rev-parse", "HEAD"]));
        let last = repo.commit_file_id("last.txt", "l\n", "last");
        repo.git(&["branch", "alias"]);
        repo.git(&["config", "rebase.updateRefs", "true"]);
        repo.write_file("seed.txt", "seed\nand an edit\n");
        Fails::Restore.arm(&repo);
        let write = if screens_own {
            HistoryWrite::RebaseInteractive {
                upstream: adds,
                steps: vec![
                    RebaseStep {
                        action: TodoAction::Drop,
                        ..RebaseStep::pick(dropped.to_hex(), "takes it away")
                    },
                    RebaseStep::pick(last.clone(), "last"),
                ],
                options: RebaseOptions::default(),
                expect_head: oid(&last),
                head: repo.head_seen(),
            }
        } else {
            HistoryWrite::Drop {
                oid: dropped,
                head: repo.head_seen(),
            }
        };
        let (sink, session) = opened(&repo).await;

        let asked = session.submit(write).expect("accepted").id;

        let case = format!("the screen's own {screens_own}");
        let error = write_answer(&sink, asked).await;
        assert!(
            error.is_some(),
            "{case}: the restore's failure is the answer"
        );
        assert!(failed_behind(&sink, asked), "{case}");
        assert_eq!(entries(&mut repo), 1, "{case}: theirs.txt is in the stash");
        assert_eq!(
            repo.git(&["log", "--format=%s"])
                .lines()
                .collect::<Vec<_>>(),
            ["last", "adds it", "root"],
            "{case}: the plan landed"
        );
        assert_eq!(
            brought_back(&mut repo).await,
            [["alias-pgg-restored", "main-pgg-restored"]],
            "{case}: one entry for both"
        );
        assert!(seat_lit(&sink), "{case}");
        let now = oid(&repo.git(&["rev-parse", "HEAD"]));
        assert_eq!(rewrote(&sink, 0), [(oid(&last), now)], "{case}");
        session.close_and_wait().await;
    }
}
