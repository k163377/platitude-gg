//! HEAD as one record: every read reports into it, the consumer hears
//! about it when it moves — and once more after a write, moved or not —
//! and the walk answers whether a remote already has the commit it is on
//! (`session::standing`).

use crate::support::TestRepo;
use crate::support::exec::env;
use crate::support::integrate::conflicting_branches;
use crate::support::remote::origin_and_clone;
use crate::support::session::{CaptureSink, open_unawaited, opened, poll_landed, write_result};
use crate::support::wait::bounded;
use platitude_core::session::TreeWrite;
use platitude_core::session::{RefreshOutcome, SessionEvent};
use platitude_core::worktrees::Keeper;
use platitude_core::{OperationKind, commit};

/// Every `HeadObserved` the session has sent, as `(oid, seq)`.
fn heads_of(events: &[SessionEvent]) -> Vec<(Option<String>, u64)> {
    events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::HeadObserved { head, seq } => Some((head.oid.map(|o| o.to_hex()), *seq)),
            _ => None,
        })
        .collect()
}

/// The number the write's answer named as the first a report after it
/// can carry.
fn owed_by(events: &[SessionEvent], kind: OperationKind) -> Option<u64> {
    events.iter().rev().find_map(|e| match e {
        SessionEvent::WriteFinished {
            kind: got,
            head_seq,
            ..
        } if *got == kind => Some(*head_seq),
        _ => None,
    })
}

/// The last `HeadPublished` about `oid`, if one has been sent.
fn published_of(events: &[SessionEvent], oid: &str) -> Option<bool> {
    events.iter().rev().find_map(|e| match e {
        SessionEvent::HeadPublished {
            oid: about,
            published,
        } if about.map(|o| o.to_hex()).as_deref() == Some(oid) => Some(*published),
        _ => None,
    })
}

/// The refs read and the status read both see HEAD, and the consumer hears
/// about it once — at opening, and again after a terminal commit moves it.
/// The walk answers from its own rows whether a remote has it.
#[tokio::test(flavor = "multi_thread")]
async fn head_is_reported_once_and_the_walk_says_whether_a_remote_has_it() {
    let (_bare, mut work) = origin_and_clone();
    let root = work.git(&["rev-parse", "HEAD"]);
    let (sink, session) = open_unawaited(&work);
    // The opening's passes must be over first: a tag-inclusive pass still
    // running would draw the commit, leaving the tick below nothing to change.
    sink.opened_graph(&session, 1).await;

    let heads = heads_of(&sink.events.lock().unwrap());
    assert_eq!(
        heads.iter().map(|(oid, _)| oid.clone()).collect::<Vec<_>>(),
        vec![Some(root.clone())],
        "two reads reported the same HEAD, and the consumer heard it once"
    );
    let published = sink
        .wait_for("the walk's answer about HEAD", |evs| {
            published_of(evs, &root)
        })
        .await;
    assert!(published, "the opening commit is on origin/main");

    // A terminal moves HEAD; the poll's two reads both see it.
    let local = work.commit_file_id("b.txt", "two\n", "local");
    let outcome = bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;
    assert_eq!(
        outcome,
        RefreshOutcome::Changed,
        "a moved ref walks again: {:?}",
        sink.events.lock().unwrap()
    );
    sink.wait_for("HEAD to move", |evs| {
        heads_of(evs)
            .into_iter()
            .find(|(oid, _)| oid.as_deref() == Some(local.as_str()))
    })
    .await;
    assert_eq!(
        heads_of(&sink.events.lock().unwrap()).len(),
        2,
        "the second read of the same tick found HEAD already there"
    );
    let published = sink
        .wait_for("the walk's answer about the new HEAD", |evs| {
            published_of(evs, &local)
        })
        .await;
    assert!(!published, "the local commit is on no remote");
    session.close_and_wait().await;
}

/// The first read after a write reports HEAD even unmoved, under a number
/// at or above the one the write's answer named — what a consumer waiting
/// for "the repository as the write left it" waits on — with the status
/// read beside it.
#[tokio::test(flavor = "multi_thread")]
async fn the_read_after_a_write_reports_head_even_where_it_stayed() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "root");
    repo.write_file("f.txt", "1\n");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    let before = heads_of(&sink.events.lock().unwrap())
        .last()
        .map(|(_, seq)| *seq)
        .expect("the opening reported HEAD");

    // Staging reads the tree and nothing else behind it (`AfterWrite::Tree`).
    session
        .submit(TreeWrite::StagePaths {
            paths: vec!["f.txt".to_string()],
        })
        .expect("accepted");
    let error = write_result(&sink, OperationKind::Stage).await;
    assert_eq!(error, None);
    let owed =
        owed_by(&sink.events.lock().unwrap(), OperationKind::Stage).expect("the write answered");
    assert!(
        owed > before,
        "the answer names a number above every report before the write"
    );
    let settled = sink
        .wait_for("the read behind the write to report", |evs| {
            heads_of(evs).into_iter().find(|(_, seq)| *seq > before)
        })
        .await;
    assert!(
        settled.1 >= owed,
        "the report after the write carries the number its answer named, or one above it"
    );
    let beside = sink
        .wait_for("the status read behind the write", |evs| {
            evs.iter().rev().find_map(|e| match e {
                SessionEvent::StatusLoaded { head_seq, .. } if *head_seq >= owed => Some(*head_seq),
                _ => None,
            })
        })
        .await;
    assert_eq!(beside, settled.1, "the status stands beside that report");
    session.close_and_wait().await;
}

/// A file named `HEAD` at the top of the worktree is not HEAD: git reads a
/// rev no `--` follows as a path too, and stops a name that is both as
/// ambiguous — here the walk that starts at HEAD and the amend check that
/// diffs it.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_named_head_is_not_taken_for_it() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "root");
    repo.commit_file("f.txt", "1\n", "second");
    repo.write_file("HEAD", "a file\n");

    let (executor, cancel) = env();
    let empties = commit::amend_would_empty(&executor, &repo.path, &cancel).await;
    assert!(
        matches!(empties, Ok(false)),
        "the amend check reads HEAD's own change: {empties:?}"
    );
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    let outcome = bounded(
        "the tracked graph read",
        session.refresh_log_tracked().outcome(),
    )
    .await;
    assert!(outcome.landed(), "the graph walks from HEAD: {outcome:?}");
    session.close_and_wait().await;
}

/// While HEAD is on no branch, the record names the branch an operation
/// keeps to the worktree: a rebase stopped on a conflict holds the branch
/// it rewrites, as `git branch` lists it (`(no branch, rebasing main)`).
/// `rebase --quit` from a terminal leaves HEAD where it stands and takes
/// the branch away — a change the consumer hears as a move, though no
/// commit moved.
#[tokio::test(flavor = "multi_thread")]
async fn a_head_on_no_branch_names_the_branch_its_rebase_holds() {
    let mut repo = conflicting_branches();
    repo.git_expect_failure(&["rebase", "side"]);
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    let held = |evs: &[SessionEvent]| {
        evs.iter().rev().find_map(|e| match e {
            SessionEvent::HeadObserved { head, .. } => Some((
                head.detached,
                head.kept
                    .as_ref()
                    .map(|held| (held.branch.clone(), held.by)),
            )),
            _ => None,
        })
    };
    assert_eq!(
        held(&sink.events.lock().unwrap()),
        Some((true, Some(("main".to_string(), Keeper::Rebase)))),
        "the stopped rebase holds main"
    );

    repo.git(&["rebase", "--quit"]);
    poll_landed(&session).await;
    let after = sink
        .wait_for("HEAD reported holding nothing", |evs| {
            held(evs).filter(|(_, branch)| branch.is_none())
        })
        .await;
    assert_eq!(
        after,
        (true, None),
        "HEAD stayed detached, holding no branch"
    );
    session.close_and_wait().await;
}

/// A consumer woken for an unchanged record would be woken for nothing.
#[tokio::test(flavor = "multi_thread")]
async fn a_quiet_tick_reports_nothing_of_head() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "root");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    let before = heads_of(&sink.events.lock().unwrap()).len();

    let outcome = bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;
    assert_eq!(outcome, RefreshOutcome::Unchanged);
    assert_eq!(
        heads_of(&sink.events.lock().unwrap()).len(),
        before,
        "nothing moved, nothing said"
    );
    session.close_and_wait().await;
}

/// The `nth` answer about the refs around a plan onto `upstream`: the
/// count a remote has, and the branch on the base.
async fn plan_refs(sink: &CaptureSink, upstream: &str, nth: usize) -> (u32, String) {
    sink.wait_for("the plan's refs", |evs| {
        evs.iter()
            .filter_map(|e| match e {
                SessionEvent::PlanRefsChecked {
                    upstream: about,
                    published,
                    onto_ref,
                } if about == upstream => Some((*published, onto_ref.clone())),
                _ => None,
            })
            .nth(nth)
    })
    .await
}

/// Read beside the plan's rows, and again on request as the refs then
/// stand, echoing the base it is about.
#[tokio::test(flavor = "multi_thread")]
async fn a_plan_hears_what_the_refs_around_it_say_again() {
    let (_bare, mut work) = origin_and_clone();
    work.git(&["branch", "base"]);
    let first = work.commit_file_id("b.txt", "two\n", "local one");
    work.commit_file("c.txt", "three\n", "local two");
    work.git(&["push", "origin", "main"]);
    work.commit_file("d.txt", "four\n", "local three");
    let (sink, session) = opened(&work).await;
    sink.opening_settled(&session).await;

    session.ask_rebase_plan(first.clone());
    let preview = sink
        .wait_for("the plan", |evs| {
            evs.iter().find_map(|e| match e {
                SessionEvent::RebasePlanLoaded { preview, .. } if preview.from == first => {
                    Some(preview.clone())
                }
                _ => None,
            })
        })
        .await;
    assert_eq!(preview.rows.len(), 3);
    assert_eq!(
        (preview.published, preview.onto_ref.as_str()),
        (2, "base"),
        "two of the three were pushed before the last commit"
    );

    work.git(&["branch", "-m", "base", "renamed"]);
    work.git(&["push", "origin", "main"]);
    session.check_plan_refs(preview.upstream.clone());
    assert_eq!(
        plan_refs(&sink, &preview.upstream, 0).await,
        (3, "renamed".to_string())
    );

    work.git(&["branch", "-f", "renamed", "HEAD"]);
    session.check_plan_refs(preview.upstream.clone());
    assert_eq!(
        plan_refs(&sink, &preview.upstream, 1).await,
        (3, String::new()),
        "no branch stands on the base, so its id is what the header names"
    );
    session.close_and_wait().await;
}

/// A plan down to the first commit has no base to name a branch on, and
/// its range is the whole history.
#[tokio::test(flavor = "multi_thread")]
async fn a_plan_with_no_base_hears_the_count_alone() {
    let (_bare, mut work) = origin_and_clone();
    work.commit_file("b.txt", "two\n", "local one");
    let (sink, session) = opened(&work).await;
    sink.opening_settled(&session).await;

    session.check_plan_refs(String::new());
    assert_eq!(
        plan_refs(&sink, "", 0).await,
        (1, String::new()),
        "the remote has the first of the two commits"
    );
    session.close_and_wait().await;
}

/// A HEAD the status read brings is on the chips at once — the branch it
/// moved to bold and first on its commit — not a refs read later: the
/// rows say the HEAD the rest of the window already does
/// (`LabelIndex::marked_by`).
#[tokio::test(flavor = "multi_thread")]
async fn a_head_the_status_read_brings_is_on_the_chips_before_the_refs_read() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "0\n", "root");
    repo.git(&["branch", "zz-two"]);
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;

    repo.git(&["switch", "-q", "zz-two"]);
    session.refresh_status();
    let (at, chips) = sink
        .wait_for("the chips to say the branch HEAD moved to", |evs| {
            evs.iter().enumerate().find_map(|(at, e)| match e {
                SessionEvent::LabelsChanged { rows, .. } => rows.iter().find_map(|(_, labels)| {
                    labels
                        .first()
                        .is_some_and(|first| first.is_head && first.text.as_str() == "zz-two")
                        .then(|| (at, labels.clone()))
                }),
                _ => None,
            })
        })
        .await;
    let drawn: Vec<String> = chips
        .iter()
        .map(|label| format!("{}{}", if label.is_head { "*" } else { "" }, label.text))
        .collect();
    assert_eq!(drawn, ["*zz-two", "main"]);
    let listed_on_two = sink.events.lock().unwrap()[..at].iter().any(|e| match e {
        SessionEvent::RefsLoaded { snapshot, .. } => snapshot
            .locals
            .iter()
            .any(|branch| branch.is_head && branch.short == "zz-two"),
        _ => false,
    });
    assert!(
        !listed_on_two,
        "no refs read had listed the branch as HEAD's: the status read's HEAD put it there"
    );
    session.close_and_wait().await;
}
