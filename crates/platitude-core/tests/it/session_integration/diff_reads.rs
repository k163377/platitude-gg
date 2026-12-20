//! The pane's diff reads against each other: a click stops the git of the
//! read it passes, a re-read never passes a click made while it read, and
//! re-reads asked while one is out share the one after it
//! (`session::diff_reads`). And what a re-read sends: nothing for a file
//! nobody touched, the file again when it was typed over outside, nothing
//! for the older of two reads, and another worktree's file of the same name
//! as a file of its own.

use std::collections::HashMap;

use crate::support::TestRepo;
use crate::support::session::{CaptureSink, opened};
use crate::support::wait::{bounded, poll_once};
use platitude_core::details::DiffTarget;
use platitude_core::patch::HunkSelect;
use platitude_core::process::CommandEnd;
use platitude_core::session::{DiffReadOutcome, Recording, SessionEvent};
use platitude_core::stage;

/// Every command started, as the log shows it, with how it ended.
fn commands(sink: &CaptureSink) -> Vec<(String, Option<CommandEnd>)> {
    let events = sink.events.lock().unwrap();
    let ends: HashMap<u64, CommandEnd> = events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::CommandFinished { id, end, .. } => Some((*id, *end)),
            _ => None,
        })
        .collect();
    events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::CommandStarted { id, display, .. } => {
                Some((display.clone(), ends.get(id).copied()))
            }
            _ => None,
        })
        .collect()
}

fn unstaged(path: &str) -> DiffTarget {
    DiffTarget::Unstaged {
        path: path.to_string(),
    }
}

/// Waits until a diff of `path` has gone out `count` times.
async fn diffs_reach(sink: &CaptureSink, path: &str, count: usize) {
    sink.wait_for("the diff", |events| {
        (fingerprints_in(events, path).len() >= count).then_some(())
    })
    .await;
}

/// One command, placed against an event mark ([`ran_around`]).
#[derive(Debug)]
struct AroundMark {
    /// It began at or after the mark.
    began_after: bool,
    /// How it ended, if it has.
    end: Option<CommandEnd>,
    /// It ended before the mark.
    ended_before: bool,
}

/// The commands whose display holds every one of `needles`, each placed
/// against the event `mark`.
fn ran_around(sink: &CaptureSink, mark: usize, needles: &[&str]) -> Vec<AroundMark> {
    let events = sink.events.lock().unwrap();
    let ends: HashMap<u64, (usize, CommandEnd)> = events
        .iter()
        .enumerate()
        .filter_map(|(at, e)| match e {
            SessionEvent::CommandFinished { id, end, .. } => Some((*id, (at, *end))),
            _ => None,
        })
        .collect();
    events
        .iter()
        .enumerate()
        .filter_map(|(at, e)| match e {
            SessionEvent::CommandStarted { id, display, .. }
                if needles.iter().all(|needle| display.contains(needle)) =>
            {
                let end = ends.get(id);
                Some(AroundMark {
                    began_after: at >= mark,
                    end: end.map(|(_, end)| *end),
                    ended_before: end.is_some_and(|(ended, _)| *ended < mark),
                })
            }
            _ => None,
        })
        .collect()
}

/// A walk down a file list leaves nothing of the rows it passed running:
/// the passed read's source is not read once the click is made. The click
/// stops the read on its own turn (`query`'s claim cancels the token at the
/// call), so what is held to is the click's moment: no such git begins
/// after it, and one running at it is stopped. A git that has already
/// ended when the read is first polled lets one poll carry the read past
/// its probe and through its `cat-file` — a poller held up under load —
/// and a read whose source was read before the click has nothing left to
/// stop: such a run holds the first half alone.
#[tokio::test(flavor = "multi_thread")]
async fn a_click_stops_the_git_of_the_read_it_passes() {
    let mut repo = TestRepo::init();
    repo.commit_file("src/a.rs", "fn a() -> u32 {\n    1\n}\n", "add a");
    repo.commit_file("src/b.rs", "fn b() -> u32 {\n    1\n}\n", "add b");
    repo.write_file("src/a.rs", "fn a() -> u32 {\n    2\n}\n");
    repo.git(&["add", "--", "src/a.rs"]);
    repo.write_file("src/b.rs", "fn b() -> u32 {\n    2\n}\n");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    session.set_recording(Recording::WithBackground);

    // Staged: its new side is a blob, read by a probe and then a
    // `cat-file` — the second is the one a stopped read must not run.
    let mut first = Box::pin(session.read_diff_asked(
        DiffTarget::Staged {
            path: "src/a.rs".to_string(),
            orig_path: None,
        },
        0,
    ));
    assert!(
        poll_once(&mut first).is_pending(),
        "the first read is waiting on its own git"
    );
    let clicked = sink.events.lock().unwrap().len();
    session.load_diff_asked(unstaged("src/b.rs"), 0);
    assert_eq!(
        bounded("the read the reader left", first).await,
        DiffReadOutcome::Overtaken
    );
    diffs_reach(&sink, "src/b.rs", 1).await;

    let ran = ran_around(&sink, clicked, &["cat-file", "src/a.rs"]);
    assert!(
        ran.iter()
            .all(|git| !git.began_after
                && (git.ended_before || git.end == Some(CommandEnd::Cancelled))),
        "the passed read's source was read past the click: {ran:#?}"
    );
    session.close_and_wait().await;
}

/// The re-read a tick or a focus asks for, out when the reader clicks
/// another file, finds its own file moved: it must not take the pane from
/// the click, whose read would then hand over nothing and leave the pane
/// waiting for rows that never come.
#[tokio::test(flavor = "multi_thread")]
async fn a_re_read_does_not_pass_a_click_made_while_it_read() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "a1\n", "add a");
    repo.commit_file("b.txt", "b1\n", "add b");
    repo.write_file("a.txt", "a2\n");
    repo.write_file("b.txt", "b2\n");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    session.load_diff_asked(unstaged("a.txt"), 0);
    diffs_reach(&sink, "a.txt", 1).await;

    // Moved since the pane read it, so the re-read has something to send.
    repo.write_file("a.txt", "a3\n");
    let mut tick = Box::pin(session.refresh_diff_tracked(unstaged("a.txt")));
    assert!(
        poll_once(&mut tick).is_pending(),
        "the re-read is waiting on its own git"
    );
    let click = session.read_diff_asked(unstaged("b.txt"), 0);

    assert_eq!(
        bounded("the re-read", tick).await,
        DiffReadOutcome::Overtaken,
        "the click is the newer ask"
    );
    assert_eq!(
        bounded("the click", click).await,
        DiffReadOutcome::Sent,
        "the file the reader moved to reached the pane"
    );
    session.close_and_wait().await;
}

/// A tick and a focus over one file: asks made while a re-read is out
/// share the one after it — not the one out, which may have read the file
/// before their reason — so three asks cost two raw diffs, not three.
#[tokio::test(flavor = "multi_thread")]
async fn asks_while_a_re_read_is_out_share_the_one_after_it() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "1\n", "root");
    repo.write_file("f.txt", "2\n");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    session.load_diff_asked(unstaged("f.txt"), 0);
    diffs_reach(&sink, "f.txt", 1).await;

    repo.write_file("f.txt", "3\n");
    session.set_recording(Recording::WithBackground);
    let from = commands(&sink).len();
    let mut lead = Box::pin(session.refresh_diff_tracked(unstaged("f.txt")));
    assert!(
        poll_once(&mut lead).is_pending(),
        "the first re-read is waiting on its own git"
    );
    let second = session.refresh_diff_tracked(unstaged("f.txt"));
    let third = session.refresh_diff_tracked(unstaged("f.txt"));

    let (lead, second, third) = tokio::join!(
        bounded("the first re-read", lead),
        bounded("the second ask", second),
        bounded("the third ask", third),
    );
    assert_eq!(lead, DiffReadOutcome::Sent, "the file had moved");
    assert_eq!(
        (second, third),
        (DiffReadOutcome::Unchanged, DiffReadOutcome::Unchanged),
        "one re-read answered both, and found the file as the first left it"
    );
    let raw: Vec<String> = commands(&sink)[from..]
        .iter()
        .map(|(display, _)| display.clone())
        .filter(|display| display.contains(" diff ") && display.contains("f.txt"))
        .collect();
    assert_eq!(raw.len(), 2, "{raw:#?}");
    session.close_and_wait().await;
}

/// A re-read asked and dropped before it ever ran lets its file go: held,
/// every later ask of that file would wait on a lead that never reads.
#[tokio::test(flavor = "multi_thread")]
async fn a_re_read_dropped_unread_holds_nothing_up() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "1\n", "root");
    repo.write_file("f.txt", "2\n");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    session.load_diff_asked(unstaged("f.txt"), 0);
    diffs_reach(&sink, "f.txt", 1).await;

    drop(session.refresh_diff_tracked(unstaged("f.txt")));
    assert_eq!(
        bounded(
            "a re-read after the dropped one",
            session.refresh_diff_tracked(unstaged("f.txt"))
        )
        .await,
        DiffReadOutcome::Unchanged
    );
    session.close_and_wait().await;
}

/// A diff git cannot produce — a textconv that always fails — still
/// answers the pane (`SessionEvent::DiffUnread`, a latest read's failure:
/// `session::asks`), beside the failure and its row in the log, so the pane
/// stops waiting for rows that are not coming.
#[tokio::test(flavor = "multi_thread")]
async fn a_diff_git_cannot_read_still_answers_the_pane() {
    // The comparison of a file git does not know answers by its exit code, so
    // its failure is made apart from the rest: the same row all the same.
    for untracked in [false, true] {
        a_diff_git_cannot_read(untracked).await;
    }
}

async fn a_diff_git_cannot_read(untracked: bool) {
    let target_of = || {
        if untracked {
            DiffTarget::Untracked {
                path: "f.txt".to_string(),
            }
        } else {
            unstaged("f.txt")
        }
    };
    let mut repo = TestRepo::init();
    let first = if untracked { "other.txt" } else { "f.txt" };
    repo.commit_file(first, "1\n", "root");
    repo.write_file("f.txt", "2\n");
    repo.write_file(".git/info/attributes", "f.txt diff=boom\n");
    repo.git(&["config", "diff.boom.textconv", "false"]);
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;

    session.load_diff_asked(target_of(), 0);
    let (target, command) = sink
        .wait_for("the unread answer", |evs| {
            evs.iter().find_map(|e| match e {
                SessionEvent::DiffUnread { target, command } => {
                    Some((target.clone(), command.clone()))
                }
                _ => None,
            })
        })
        .await;
    assert_eq!(target, target_of());
    let (failed, rows, loaded) = {
        let events = sink.events.lock().unwrap();
        (
            events
                .iter()
                .any(|e| matches!(e, SessionEvent::OpFailed { op: "diff", .. })),
            events
                .iter()
                .filter_map(|e| match e {
                    SessionEvent::CommandStarted { display, .. } => Some(display.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            events
                .iter()
                .any(|e| matches!(e, SessionEvent::DiffLoaded { .. })),
        )
    };
    assert!(failed, "the failure was told");
    assert!(
        command.is_some_and(|command| rows.contains(&command)),
        "and names its own row of the log: {rows:?}"
    );
    assert!(!loaded, "and no rows came");
    // Asked for, so each ask's failure leaves its row: the pane sends the
    // reader to the log for git's words.
    // The page's tick reads it again, and fails the same way over a pane that
    // says so already: nothing is told, and no row is kept.
    assert_eq!(
        session.refresh_diff_tracked(target_of()).await,
        DiffReadOutcome::Failed
    );
    assert_eq!(
        sink.count(|e| matches!(e, SessionEvent::OpFailed { op: "reread", .. })),
        0
    );
    session.load_diff_asked(target_of(), 0);
    sink.wait_for("a row for each failed ask", |evs| {
        let rows = evs.iter().filter(|e| {
            matches!(e, SessionEvent::CommandStarted { display, .. } if display.contains(" diff "))
        });
        (rows.count() == 2).then_some(())
    })
    .await;
    session.close_and_wait().await;
}

/// The fingerprints of every published unstaged diff of `path`, in order.
/// Over the events, not the sink: `wait_for` runs its predicate holding the
/// lock, and taking it again would wedge the test.
fn fingerprints_in(events: &[SessionEvent], path: &str) -> Vec<u64> {
    events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::DiffLoaded {
                target: DiffTarget::Unstaged { path: seen },
                fingerprint,
                ..
            } if seen == path => Some(*fingerprint),
            _ => None,
        })
        .collect()
}

fn fingerprints_of(sink: &CaptureSink, path: &str) -> Vec<u64> {
    fingerprints_in(&sink.events.lock().unwrap(), path)
}

/// The diff tick runs on every poll, so for an untouched file it has to say
/// nothing: republished rows would swap the list, and the reader's place.
#[tokio::test(flavor = "multi_thread")]
async fn a_re_read_of_a_file_nobody_touched_says_nothing() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "one\n", "root");
    repo.write_file("f.txt", "two\n");
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;

    let target = unstaged("f.txt");
    session.load_diff_asked(target.clone(), 0);
    diffs_reach(&sink, "f.txt", 1).await;
    let published = fingerprints_of(&sink, "f.txt");

    // Once the outcome has answered, nothing from this read is on its way.
    assert_eq!(
        bounded(
            "the tracked diff refresh",
            session.refresh_diff_tracked(target)
        )
        .await,
        DiffReadOutcome::Unchanged
    );
    assert_eq!(
        fingerprints_of(&sink, "f.txt"),
        published,
        "the re-read published a diff of a file nobody had touched"
    );
    session.close_and_wait().await;
}

/// A conflict resolved in another window, as a merge tool leaves one: the
/// markers are gone and git has not been told. Status reads the same before
/// and after (the path is unmerged either way), so only the file answers.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_typed_over_outside_the_window_is_re_read() {
    let mut repo = crate::support::integrate::conflicting_branches();
    repo.git_expect_failure(&["merge", "side"]);
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;

    let target = unstaged("f.txt");
    session.load_diff_asked(target.clone(), 0);
    diffs_reach(&sink, "f.txt", 1).await;
    let published = fingerprints_of(&sink, "f.txt");

    let before = repo.git(&["status", "--porcelain", "--", "f.txt"]);
    repo.write_file("f.txt", "settled\n");
    let after = repo.git(&["status", "--porcelain", "--", "f.txt"]);
    assert_eq!(
        before, after,
        "the whole of this case is that status says the same thing"
    );

    assert_eq!(
        bounded(
            "the tracked diff refresh",
            session.refresh_diff_tracked(target)
        )
        .await,
        DiffReadOutcome::Sent
    );
    diffs_reach(&sink, "f.txt", published.len() + 1).await;
    assert_ne!(
        fingerprints_of(&sink, "f.txt").last(),
        published.last(),
        "the file the pane is holding was read again as the file it now is"
    );
    session.close_and_wait().await;
}

/// Two reads of the same file, the older landing last: the pane keeps the
/// newer one, and can still stage against it.
///
/// One partial stage asks for the file twice (the write's answer, the
/// status behind it), and the reads need not finish in order. Publishing
/// the older would leave the pane holding a fingerprint of bytes no longer
/// there, and the next partial stage is refused against it
/// (`stage::refusal::verify_fingerprint`).
#[tokio::test(flavor = "multi_thread")]
async fn the_older_of_two_reads_of_one_file_publishes_nothing() {
    let mut repo = TestRepo::init();
    let base: String = (1..=20).map(|n| format!("line {n}\n")).collect();
    repo.commit_file("notes.txt", &base, "root");
    // Two well-separated edits, so the stage below can take one of them
    // and leave the other unstaged.
    repo.write_file(
        "notes.txt",
        &base
            .replace("line 2\n", "line 2 EDITED\n")
            .replace("line 18\n", "line 18 EDITED\n"),
    );
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;

    let target = unstaged("notes.txt");
    session.load_diff_asked(target.clone(), 0);
    diffs_reach(&sink, "notes.txt", 1).await;
    let held = fingerprints_of(&sink, "notes.txt")[0];

    // The older read, polled to where it waits on its git and left there.
    let mut older = Box::pin(session.read_diff_asked(target.clone(), 0));
    assert!(
        poll_once(&mut older).is_pending(),
        "the older read is waiting on its own git"
    );

    // The stage takes the second hunk, so the file is no longer the one the
    // older read holds; then the second ask, as the status behind it raises.
    let (exec, cancel) = crate::support::exec::env();
    let repo_info = crate::support::info(&repo).await;
    stage::apply_partial(
        &exec,
        &repo_info,
        &target,
        &[HunkSelect::whole(1)],
        held,
        &cancel,
    )
    .await
    .expect("the stage the two reads are about");
    session.load_diff_asked(target.clone(), 0);
    diffs_reach(&sink, "notes.txt", 2).await;
    let published = fingerprints_of(&sink, "notes.txt");
    assert_ne!(
        published[0], published[1],
        "the stage moved the file between the two reads"
    );

    // Only now does the older one carry on: it finds itself passed and ends.
    assert_eq!(
        bounded("the older read", older).await,
        DiffReadOutcome::Overtaken
    );
    assert_eq!(
        fingerprints_of(&sink, "notes.txt"),
        published,
        "the older read published rows of its own"
    );

    // The pane holds the file's own fingerprint, so the next stage is not refused.
    stage::apply_partial(
        &exec,
        &repo_info,
        &target,
        &[HunkSelect::whole(0)],
        published[1],
        &cancel,
    )
    .await
    .expect("the stage after the pair is not refused as stale");
    session.close_and_wait().await;
}

/// A read nobody is waiting for any more hands over nothing — not even its
/// rows, which carry the fingerprint the next partial stage is refused
/// against (`RepoSession::diff_epoch`): an abandoned read landing last
/// would hand the pane one from a file it has left.
#[tokio::test(flavor = "multi_thread")]
async fn a_read_the_reader_has_left_hands_over_nothing() {
    let mut repo = TestRepo::init();
    repo.commit_file("src/a.rs", "fn a() -> u32 {\n    1\n}\n", "add a");
    repo.commit_file("src/b.rs", "fn b() -> u32 {\n    1\n}\n", "add b");
    repo.write_file("src/a.rs", "fn a() -> u32 {\n    2\n}\n");
    repo.write_file("src/b.rs", "fn b() -> u32 {\n    2\n}\n");

    let (sink, session) = opened(&repo).await;

    // The first click, polled once so it stops waiting on its own git; the
    // second is asked for while the first is provably in flight.
    let mut first = Box::pin(session.read_diff_asked(
        DiffTarget::Unstaged {
            path: "src/a.rs".to_string(),
        },
        0,
    ));
    assert!(
        crate::support::wait::poll_once(&mut first).is_pending(),
        "the first read is waiting on its own git"
    );
    session.load_diff_asked(
        DiffTarget::Unstaged {
            path: "src/b.rs".to_string(),
        },
        0,
    );

    // Resumed, it finds itself passed and ends: the completion boundary
    // the counts below are read against.
    assert_eq!(
        crate::support::wait::bounded("the read the reader left", first).await,
        DiffReadOutcome::Overtaken
    );
    sink.wait_for("DiffColoured for b", |evs| {
        evs.iter()
            .any(|e| match e {
                SessionEvent::DiffColoured { target, .. } => {
                    matches!(target, DiffTarget::Unstaged { path } if path == "src/b.rs")
                }
                _ => false,
            })
            .then_some(())
    })
    .await;

    let about_a = sink.count(|e| {
        let target = match e {
            SessionEvent::DiffLoaded { target, .. } | SessionEvent::DiffColoured { target, .. } => {
                target
            }
            _ => return false,
        };
        matches!(target, DiffTarget::Unstaged { path } if path == "src/a.rs")
    });
    assert_eq!(
        about_a, 0,
        "the abandoned read should have published neither rows nor colours"
    );

    session.close_and_wait().await;
}

/// The pane reads other worktrees' files under the same paths, so a
/// read's file is keyed by the worktree as well as the path.
#[tokio::test(flavor = "multi_thread")]
async fn a_worktrees_file_is_not_the_same_file_as_ours_of_that_name() {
    let mut repo = TestRepo::init();
    repo.commit_file("f.txt", "one\n", "root");
    repo.write_file("f.txt", "ours\n");
    let other = repo.path.parent().expect("a parent").join("other-worktree");
    repo.git(&["worktree", "add", "--detach", &other.to_string_lossy()]);
    std::fs::write(other.join("f.txt"), "theirs\n").expect("write the worktree's file");

    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    let target = unstaged("f.txt");

    // Ours, then the worktree's: a reader stepping onto another worktree's row.
    session.load_diff_asked(target.clone(), 0);
    diffs_reach(&sink, "f.txt", 1).await;
    session.load_carried_diff(other.to_string_lossy().to_string(), target.clone());
    diffs_reach(&sink, "f.txt", 2).await;
    let published = fingerprints_of(&sink, "f.txt");
    assert_ne!(
        published[0], published[1],
        "the two worktrees hold different bytes under that name"
    );

    // Ours is typed over into the worktree's bytes. Keyed by the path alone, the
    // re-read below would match the worktree's record and call our file
    // unmoved, leaving the worktree's rows on the pane.
    repo.write_file("f.txt", "theirs\n");
    assert_eq!(
        bounded(
            "the tracked diff refresh",
            session.refresh_diff_tracked(target)
        )
        .await,
        DiffReadOutcome::Sent,
        "the re-read of our file was answered against the worktree's fingerprint"
    );
    assert_eq!(
        fingerprints_of(&sink, "f.txt").len(),
        3,
        "the re-read published nothing for the reader to be handed"
    );
    session.close_and_wait().await;
}
