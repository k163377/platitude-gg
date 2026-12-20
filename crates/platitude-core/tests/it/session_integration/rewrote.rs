//! What a landed rewrite says each commit it laid again became
//! (`SessionEvent::WriteRewrote`): the commits that came through as
//! themselves, under their new ids, and no other.

use crate::support::integrate::branch_row;
use crate::support::session::{CaptureSink, install_todo_editor, opened, write_result};
use crate::support::{TestRepo, oid};
use platitude_core::OperationKind;
use platitude_core::integrate::RebaseOptions;
use platitude_core::sequencer::{RebaseStep, TodoAction};
use platitude_core::session::{HistoryWrite, SessionEvent};
use std::collections::BTreeMap;

/// What the `nth` write to say so made of its commits: the new id under
/// the old one.
fn rewrote(sink: &CaptureSink, nth: usize) -> BTreeMap<String, String> {
    sink.events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| match event {
            SessionEvent::WriteRewrote { became, .. } => Some(became),
            _ => None,
        })
        .nth(nth)
        .into_iter()
        .flatten()
        .map(|(old, new)| (old.to_hex(), new.to_hex()))
        .collect()
}

/// The commits of `range` now, oldest first, each under the one of `old`
/// it stands for.
fn beside(repo: &mut TestRepo, old: &[&String], range: &str) -> BTreeMap<String, String> {
    let now = repo.git(&["rev-list", "--reverse", range]);
    let now: Vec<&str> = now.lines().collect();
    assert_eq!(now.len(), old.len(), "a commit each");
    old.iter()
        .zip(now)
        .map(|(old, new)| ((*old).clone(), new.to_string()))
        .collect()
}

/// A plan that moves, rewords, folds and drops: each commit that came
/// through is told under its new id wherever it went, the one left in its
/// place, the one folded away and the one dropped are not.
#[tokio::test(flavor = "multi_thread")]
async fn a_plan_says_what_each_commit_it_laid_again_became() {
    install_todo_editor();
    let mut repo = TestRepo::init();
    let root = repo.commit_file_id("root.txt", "r\n", "root");
    let [kept, one, two, three, folded, dropped] =
        ["kept", "one", "two", "three", "folded", "dropped"]
            .map(|name| repo.commit_file_id(&format!("{name}.txt"), "x\n", name));
    let step = |action, oid: &String, message: Option<&str>| RebaseStep {
        action,
        message: message.map(str::to_string),
        ..RebaseStep::pick(oid.clone(), "its subject")
    };

    let (sink, session) = opened(&repo).await;
    session
        .submit(HistoryWrite::RebaseInteractive {
            upstream: root,
            steps: vec![
                step(TodoAction::Pick, &kept, None),
                step(TodoAction::Pick, &three, None),
                step(TodoAction::Reword, &one, Some("one, reworded\n")),
                step(TodoAction::Squash, &folded, None),
                step(TodoAction::Drop, &dropped, None),
                step(TodoAction::Pick, &two, None),
            ],
            options: RebaseOptions::default(),
            expect_head: oid(&dropped),
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Rebase).await, None);

    assert_eq!(
        rewrote(&sink, 0),
        beside(&mut repo, &[&three, &one, &two], &format!("{kept}..HEAD"))
    );
    session.close_and_wait().await;
}

/// The one-commit edits are plans of their own, the replay of a reword's
/// included: what stood on top of the commit is told with it.
#[tokio::test(flavor = "multi_thread")]
async fn an_edit_of_one_commit_says_what_the_commits_on_top_became() {
    install_todo_editor();
    let mut repo = TestRepo::init();
    let root = repo.commit_file_id("root.txt", "r\n", "root");
    let [under, folded, top] = ["under", "folded", "top"]
        .map(|name| repo.commit_file_id(&format!("{name}.txt"), "x\n", name));
    let since_root = format!("{root}..HEAD");

    let (sink, session) = opened(&repo).await;
    session
        .submit(HistoryWrite::Squash {
            oid: oid(&folded),
            head: repo.head_seen(),
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Squash).await, None);
    let squashed = beside(&mut repo, &[&under, &top], &since_root);
    assert_eq!(rewrote(&sink, 0), squashed);

    let [under, top] = [&under, &top].map(|old| squashed[old].clone());
    session
        .submit(HistoryWrite::Reword {
            oid: oid(&under),
            message: "under, reworded\n".into(),
            head: repo.head_seen(),
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Reword).await, None);
    let reworded = beside(&mut repo, &[&under, &top], &since_root);
    assert_eq!(rewrote(&sink, 1), reworded);

    let [under, top] = [&under, &top].map(|old| reworded[old].clone());
    session
        .submit(HistoryWrite::Drop {
            oid: oid(&under),
            head: repo.head_seen(),
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Drop).await, None);
    assert_eq!(
        rewrote(&sink, 2),
        beside(&mut repo, &[&top], &since_root),
        "the commit dropped became nothing"
    );
    session.close_and_wait().await;
}

/// A rebase writes its own todo and leaves out what the new base already
/// has, so its commits are told apart by what it carries over of each.
#[tokio::test(flavor = "multi_thread")]
async fn a_rebase_onto_says_what_each_commit_it_laid_again_became() {
    let mut repo = TestRepo::init();
    repo.commit_file("root.txt", "r\n", "root");
    repo.git(&["switch", "-q", "-c", "topic"]);
    let [first, picked, last] = ["first", "picked", "last"]
        .map(|name| repo.commit_file_id(&format!("{name}.txt"), "x\n", name));
    repo.git(&["switch", "-q", "main"]);
    repo.commit_file("main.txt", "m\n", "main moved");
    repo.git(&["cherry-pick", &picked]);
    repo.git(&["switch", "-q", "topic"]);

    let (sink, session) = opened(&repo).await;
    session
        .submit(HistoryWrite::Rebase {
            onto: branch_row(&mut repo, "main"),
            options: RebaseOptions::default(),
            head: repo.head_seen(),
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Rebase).await, None);

    assert_eq!(
        rewrote(&sink, 0),
        beside(&mut repo, &[&first, &last], "main..HEAD"),
        "what main already had became nothing here"
    );
    session.close_and_wait().await;
}

/// With `rebase.rebaseMerges` set a rebase lays the branches merged in
/// again as well: a commit on one of them came through as itself like any
/// on the branch's own line.
#[tokio::test(flavor = "multi_thread")]
async fn a_rebase_that_keeps_merges_says_what_the_commits_merged_in_became() {
    let mut repo = TestRepo::init();
    repo.git(&["config", "rebase.rebaseMerges", "true"]);
    repo.commit_file("root.txt", "r\n", "root");
    repo.git(&["switch", "-q", "-c", "topic"]);
    repo.commit_file("one.txt", "x\n", "one");
    repo.git(&["switch", "-q", "-c", "side"]);
    repo.commit_file("merged.txt", "x\n", "merged in");
    repo.commit_file("after.txt", "x\n", "merged in after it");
    repo.git(&["switch", "-q", "topic"]);
    repo.commit_file("two.txt", "x\n", "two");
    repo.git(&["merge", "-q", "--no-ff", "-m", "the merge", "side"]);
    repo.commit_file("three.txt", "x\n", "three");
    repo.git(&["switch", "-q", "main"]);
    repo.commit_file("main.txt", "m\n", "main moved");
    repo.git(&["switch", "-q", "topic"]);
    let before = by_subject(&mut repo);
    assert_eq!(before.len(), 6, "{before:?}");

    let (sink, session) = opened(&repo).await;
    session
        .submit(HistoryWrite::Rebase {
            onto: branch_row(&mut repo, "main"),
            options: RebaseOptions::default(),
            head: repo.head_seen(),
        })
        .expect("accepted");
    assert_eq!(write_result(&sink, OperationKind::Rebase).await, None);

    let after = by_subject(&mut repo);
    let became: BTreeMap<String, String> = before
        .into_iter()
        .map(|(subject, old)| (old, after[&subject].clone()))
        .collect();
    assert_eq!(rewrote(&sink, 0), became);
    session.close_and_wait().await;
}

/// The commits HEAD has and `main` does not, by their subjects.
fn by_subject(repo: &mut TestRepo) -> BTreeMap<String, String> {
    repo.git(&["log", "--format=%H %s", "main..HEAD"])
        .lines()
        .filter_map(|line| line.split_once(' '))
        .map(|(oid, subject)| (subject.to_string(), oid.to_string()))
        .collect()
}
