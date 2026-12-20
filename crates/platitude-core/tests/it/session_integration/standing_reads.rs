//! What a status read spends on the operation a worktree has stopped: file
//! reads under the worktree's own git directory, which the opening resolved
//! (`RepoInfo::git_dir`) — git is asked neither where that is nor what stands
//! there, but for the two markers a reftable keeps in itself —, and in a
//! linked worktree its own directory, not the main worktree's.

use platitude_core::session::{Recording, RepoSession, SessionEvent};
use platitude_core::worktrees::WorktreeEntry;
use std::sync::Arc;

use crate::support::session::{CaptureSink, opened, opened_at};
use crate::support::wait::bounded;
use crate::support::{TestRepo, in_each_store};

/// What the newest status reading said about the stopped operation:
/// merging, rebasing, the step count, the commits that tell it from another
/// of its kind, the incoming side's name and the message waiting to be
/// recorded.
#[derive(Debug)]
struct Standing {
    merging: bool,
    rebasing: bool,
    progress: Option<(u32, u32)>,
    op_commits: String,
    theirs: String,
    op_message: String,
}

fn last_standing(sink: &CaptureSink) -> Standing {
    sink.events
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match e {
            SessionEvent::StatusLoaded {
                op_state,
                progress,
                op_commits,
                sides,
                op_message,
                ..
            } => Some(Standing {
                merging: op_state.merging,
                rebasing: op_state.rebasing,
                progress: progress.map(|p| (p.current, p.total)),
                op_commits: op_commits.clone(),
                theirs: sides.theirs.clone(),
                op_message: op_message.clone(),
            }),
            _ => None,
        })
        .expect("a status was read")
}

/// One status read, every command it spawned counted from the ask — the
/// read itself among them, or a count of what is missing proves nothing.
async fn read_status(sink: &CaptureSink, session: &Arc<RepoSession>) -> Vec<String> {
    session.set_recording(Recording::WithBackground);
    let from = sink.events.lock().unwrap().len();
    session.refresh_status();
    bounded("the status read", session.wait_for_snapshot_reads()).await;
    let ran = sink.commands_since(from);
    assert_eq!(
        ran.iter()
            .filter(|c| c.contains("status --porcelain"))
            .count(),
        1,
        "the status was read and recorded: {ran:#?}"
    );
    ran
}

/// How many of the commands `ran` ask git about a stopped operation: where its
/// files are, or which commit its marker holds.
fn asked_of_the_stop(ran: &[String]) -> usize {
    let asks = ["--git-path", "--absolute-git-dir", "cat-file"];
    ran.iter()
        .filter(|command| asks.iter().any(|ask| command.contains(ask)))
        .count()
}

/// main and side both change the same line of `f.txt`.
fn conflicting_branches() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "base\n", "root");
    repo.git(&["checkout", "-b", "side"]);
    repo.commit_file("f.txt", "side\n", "side change");
    repo.git(&["checkout", "main"]);
    repo.commit_file("f.txt", "main\n", "main change");
    repo
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_merge_is_read_without_asking_git_where_its_files_are() {
    let mut repo = conflicting_branches();
    repo.git_expect_failure(&["merge", "side"]);
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;

    let ran = read_status(&sink, &session).await;

    assert_eq!(asked_of_the_stop(&ran), 0, "{ran:#?}");
    let standing = last_standing(&sink);
    assert!(standing.merging, "{standing:?}");
    assert_eq!(standing.theirs, "side", "{standing:?}");
    assert!(
        standing.op_message.contains("Merge branch 'side'"),
        "{standing:?}"
    );
    session.close_and_wait().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_rebase_is_read_without_asking_git_where_its_files_are() {
    let mut repo = conflicting_branches();
    repo.git_expect_failure(&["rebase", "side"]);
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;

    let ran = read_status(&sink, &session).await;

    assert_eq!(asked_of_the_stop(&ran), 0, "{ran:#?}");
    let standing = last_standing(&sink);
    assert!(standing.rebasing, "{standing:?}");
    assert_eq!(standing.progress, Some((1, 1)), "{standing:?}");
    session.close_and_wait().await;
}

/// A cherry-pick or a revert of several commits is told by the one its stop
/// is on, in full: a commit no branch reaches is one git has no name for, and
/// a `--skip` typed in a terminal moves nothing else a status says. A
/// reftable shows its marker in no file, and is read all the same.
#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_pick_or_revert_is_told_by_the_commit_it_is_on() {
    let beside_two = || {
        let mut repo = TestRepo::init();
        for (said, text) in [("root", "base\n"), ("one", "one\n"), ("two", "two\n")] {
            repo.commit_file("f.txt", text, said);
        }
        repo.git(&["checkout", "-q", "-B", "main", "main~2"]);
        repo.commit_file("f.txt", "here\n", "here");
        repo
    };
    for (store, mut repo) in in_each_store(beside_two) {
        let [one, two] = ["main@{2}~1", "main@{2}"].map(|rev| repo.git(&["rev-parse", rev]));
        let (sink, session) = opened(&repo).await;
        sink.opening_settled(&session).await;

        for op in ["cherry-pick", "revert"] {
            repo.git_expect_failure(&[op, &one, &two]);
            let ran = read_status(&sink, &session).await;
            let asks = usize::from(store == "reftable");
            assert_eq!(asked_of_the_stop(&ran), asks, "{store}: {op}: {ran:#?}");
            let first = last_standing(&sink);
            assert_eq!(
                (first.op_commits, first.theirs),
                (one.clone(), String::new()),
                "{store}: {op}"
            );

            repo.git_expect_failure(&[op, "--skip"]);
            read_status(&sink, &session).await;
            let next = last_standing(&sink);
            assert_eq!(
                (next.op_commits, next.theirs),
                (two.clone(), String::new()),
                "{store}: {op}"
            );
            repo.git(&[op, "--abort"]);
        }
        session.close_and_wait().await;
    }
}

/// Each worktree stands for itself: the main worktree stopped mid-rebase, the
/// linked one mid-merge, and neither tab says the other's.
#[tokio::test(flavor = "multi_thread")]
async fn each_worktree_reads_its_own_stopped_operation() {
    let mut repo = conflicting_branches();
    let linked = repo.path.with_file_name("linked");
    let linked_arg = linked.to_string_lossy().into_owned();
    repo.git(&["worktree", "add", "-b", "topic", &linked_arg, "main"]);
    repo.git(&[
        "-C",
        &linked_arg,
        "commit",
        "--allow-empty",
        "-q",
        "-m",
        "topic's own",
    ]);
    assert!(
        !repo.git_ok(&["-C", &linked_arg, "merge", "side"]),
        "the linked worktree's merge stops on the conflict"
    );
    repo.git_expect_failure(&["rebase", "side"]);
    let [main_tip, topic_tip, side_tip] =
        ["main", "topic", "side"].map(|branch| repo.git(&["rev-parse", branch]));

    let (main_sink, main) = opened(&repo).await;
    main_sink.opening_settled(&main).await;
    let (linked_sink, worktree) = opened_at(&linked).await;
    linked_sink.opening_settled(&worktree).await;

    let here = last_standing(&main_sink);
    assert!(here.rebasing && !here.merging, "main worktree: {here:?}");
    assert_eq!(here.progress, Some((1, 1)), "main worktree: {here:?}");
    assert_eq!(
        here.op_commits,
        format!("{main_tip}\n{side_tip}"),
        "the tip replayed and the commit it goes onto"
    );
    assert!(here.op_message.is_empty(), "main worktree: {here:?}");

    let there = last_standing(&linked_sink);
    assert!(
        there.merging && !there.rebasing,
        "linked worktree: {there:?}"
    );
    assert_eq!(there.progress, None, "linked worktree: {there:?}");
    assert_eq!(
        there.op_commits,
        format!("{topic_tip}\n{side_tip}"),
        "the commit merged into and the one brought in"
    );
    assert_eq!(there.theirs, "side", "linked worktree: {there:?}");
    assert!(
        there.op_message.contains("Merge branch 'side'"),
        "linked worktree: {there:?}"
    );
    main.close_and_wait().await;
    worktree.close_and_wait().await;
}

/// A worktree on no branch with a pick stopped in it is published as stopped to
/// the tab of another (`WorktreeEntry::stopped`), whichever store keeps the
/// marker.
#[tokio::test(flavor = "multi_thread")]
async fn another_worktrees_stopped_pick_is_published_in_either_store() {
    for (store, mut repo) in in_each_store(conflicting_branches) {
        let linked = repo.path.with_file_name("linked");
        let linked_arg = linked.to_string_lossy().into_owned();
        repo.git(&["worktree", "add", "--detach", &linked_arg, "main"]);
        repo.git_expect_failure(&["-C", &linked_arg, "cherry-pick", "side"]);

        let (sink, session) = opened(&repo).await;
        sink.opening_settled(&session).await;

        let published = sink.events.lock().unwrap().iter().rev().find_map(|e| {
            let SessionEvent::WorktreesLoaded { worktrees, .. } = e else {
                return None;
            };
            let of = |entry: &WorktreeEntry| (entry.detached, entry.stopped);
            Some(worktrees.iter().map(of).collect::<Vec<_>>())
        });
        assert_eq!(
            published.as_deref(),
            Some(&[(false, false), (true, true)][..]),
            "{store}"
        );
        session.close_and_wait().await;
    }
}
