//! What an amend would make of the index, asked again while one is in view
//! (`RepoSession::watch_amend`): on the status that shows the index or HEAD
//! moved, whoever moved it — the counts alone stay put when another git
//! stages other bytes of a file already staged.

use std::sync::Arc;

use crate::support::TestRepo;
use crate::support::barrier_hook;
use crate::support::session::{CaptureSink, opened, write_answer, write_settled};
use crate::support::wait::bounded;
use platitude_core::commit::CommitOptions;
use platitude_core::session::TreeWrite;
use platitude_core::session::{Recording, RepoSession, SessionEvent};

/// The answers so far, in the order they came.
fn answers(events: &[SessionEvent]) -> Vec<bool> {
    events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::AmendChecked { empties } => Some(*empties),
            _ => None,
        })
        .collect()
}

/// HEAD changes `a.txt`, and what is staged takes that back: amending would
/// leave HEAD changing nothing.
fn undone() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "one\n", "root");
    repo.commit_file("a.txt", "two\n", "head");
    repo.write_file("a.txt", "one\n");
    repo.git(&["add", "a.txt"]);
    repo
}

#[tokio::test]
async fn an_index_another_git_changes_under_the_same_counts_is_asked_about_again() {
    let mut repo = undone();
    let (sink, session) = opened(&repo).await;

    session.watch_amend(true);
    sink.wait_for("the first answer", |evs| {
        answers(evs).first().copied().filter(|empties| *empties)
    })
    .await;

    // Another git stages other bytes of the one file staged: one file staged
    // before and after.
    repo.write_file("a.txt", "three\n");
    repo.git(&["add", "a.txt"]);
    bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;
    sink.wait_for("the answer about the index now", |evs| {
        (answers(evs).last() == Some(&false)).then_some(())
    })
    .await;
    session.close_and_wait().await;
}

/// A status with nothing staged answers that an amend empties nothing — an
/// amend of the message alone never empties a commit. Whether a status asks
/// at all (out of view, an index as last asked) is `session::author`'s
/// own test.
#[tokio::test]
async fn an_index_with_nothing_staged_is_answered_as_no_empty_amend() {
    let mut repo = undone();
    let (sink, session) = opened(&repo).await;

    session.watch_amend(true);
    sink.wait_for("the first answer", |evs| {
        answers(evs).first().copied().filter(|empties| *empties)
    })
    .await;
    repo.git(&["reset", "-q"]);
    bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;
    sink.wait_for("the answer with nothing staged", |evs| {
        (answers(evs).last() == Some(&false)).then_some(())
    })
    .await;
    session.close_and_wait().await;
}

/// HEAD's authors read so far, in the order they came.
fn head_authors(events: &[SessionEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            SessionEvent::HeadAuthorLoaded { author } => Some(author.name.clone()),
            _ => None,
        })
        .collect()
}

/// The commit an amend would replace is who the commit button names: its
/// author is read as an amend comes into view — an amend restored with a
/// worktree's draft asks for no message — and again on the status that shows
/// HEAD moved under it, whoever moved it.
#[tokio::test]
async fn heads_author_is_read_as_an_amend_comes_into_view_and_as_head_moves() {
    let mut repo = undone();
    let (sink, session) = opened(&repo).await;

    session.watch_amend(true);
    sink.wait_for("HEAD's author as the amend came into view", |evs| {
        (head_authors(evs).first().map(String::as_str) == Some("Test User")).then_some(())
    })
    .await;
    // A status before the move, so the one after it shows HEAD moved rather
    // than being the first.
    bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;

    // `--author`: the harness pins the author through the environment.
    repo.git(&[
        "commit",
        "--author=Other Person <other@example.com>",
        "-m",
        "written by someone else",
    ]);
    bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;
    sink.wait_for("the author of the HEAD another git made", |evs| {
        (head_authors(evs).last().map(String::as_str) == Some("Other Person")).then_some(())
    })
    .await;
    session.close_and_wait().await;
}

/// How many of HEAD's authors have come so far.
async fn authors_so_far(sink: &Arc<CaptureSink>) -> usize {
    sink.wait_for("the authors so far", |evs| Some(head_authors(evs).len()))
        .await
}

/// An author read off a HEAD that moved while no amend was in view is let go
/// of as one comes into view, ahead of the read — the commit button names
/// nobody rather than a commit gone — and one still HEAD's stands until the
/// read answers.
#[tokio::test]
async fn an_author_off_a_head_gone_is_let_go_of_as_an_amend_comes_into_view() {
    let mut repo = undone();
    let (sink, session) = opened(&repo).await;
    session.watch_amend(true);
    sink.wait_for("HEAD's author as the amend came into view", |evs| {
        (head_authors(evs).first().map(String::as_str) == Some("Test User")).then_some(())
    })
    .await;
    bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;

    session.watch_amend(false);
    let from = authors_so_far(&sink).await;
    session.watch_amend(true);
    let again = sink
        .wait_for("HEAD's author read again", |evs| {
            let authors = head_authors(evs);
            (authors.len() > from).then(|| authors[from..].to_vec())
        })
        .await;
    assert_eq!(again[0], "Test User", "still HEAD's: nothing let go of");

    session.watch_amend(false);
    // `--author`: the harness pins the author through the environment.
    repo.git(&[
        "commit",
        "--author=Other Person <other@example.com>",
        "-m",
        "written by someone else",
    ]);
    bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;
    let from = authors_so_far(&sink).await;
    session.watch_amend(true);
    let after = sink
        .wait_for("the author of the HEAD there is now", |evs| {
            let authors = head_authors(evs);
            (authors.last().map(String::as_str) == Some("Other Person"))
                .then(|| authors[from..].to_vec())
        })
        .await;
    assert_eq!(
        after,
        ["", "Other Person"],
        "the old author let go of first"
    );
    session.close_and_wait().await;
}

fn is_status_spawn(event: &SessionEvent) -> bool {
    matches!(event, SessionEvent::CommandStarted { display, .. } if display.starts_with("git status"))
}

/// A status read asked for once the opening's are over, parked at its
/// spawn: it keeps the status flight, so the read behind the next write
/// waits behind it. Answers the release.
async fn status_held(
    sink: &Arc<CaptureSink>,
    session: &Arc<RepoSession>,
) -> std::sync::mpsc::Sender<()> {
    sink.opening_settled(session).await;
    bounded("the opening's reads", session.wait_for_snapshot_reads()).await;
    session.set_recording(Recording::WithBackground);
    let release = sink.park_once("the parked status", is_status_spawn);
    session.refresh_status();
    sink.wait_for("the status reached its spawn", |evs| {
        evs.iter().any(is_status_spawn).then_some(())
    })
    .await;
    release
}

/// A commit tells the status it left as git answers (`session::foretold`),
/// and the amend in view is asked about that index there — not once the
/// read behind the commit lands, which is held off here: with nothing left
/// staged, it is answered at once.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_index_a_commit_leaves_is_asked_about_at_its_answer() {
    let repo = undone();
    let (sink, session) = opened(&repo).await;
    session.watch_amend(true);
    sink.wait_for("the first answer", |evs| {
        answers(evs).first().copied().filter(|empties| *empties)
    })
    .await;

    let release = status_held(&sink, &session).await;
    let id = session
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&session),
            message: "one again".into(),
            options: CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit was accepted");
    assert_eq!(write_answer(&sink, id).await, None);
    let from = sink
        .events
        .lock()
        .unwrap()
        .iter()
        .position(|e| matches!(e, SessionEvent::WriteFinished { id: got, .. } if *got == id))
        .expect("the commit answered");
    sink.wait_for("the answer about the index the commit left", move |evs| {
        (answers(&evs[from..]).first() == Some(&false)).then_some(())
    })
    .await;
    release.send(()).expect("the parked status is waiting");
    assert_eq!(write_settled(&sink, id).await, [], "every read landed");
    session.close_and_wait().await;
}

/// How many times the session told a failure of `op`.
fn told(events: &[SessionEvent], op: &str) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, SessionEvent::OpFailed { op: got, .. } if *got == op))
        .count()
}

/// An index git cannot read: what an amend would make of it fails to come.
fn unreadable_index(repo: &TestRepo) -> Vec<u8> {
    let index = repo.path.join(".git").join("index");
    let kept = std::fs::read(&index).expect("the index");
    std::fs::write(&index, b"not an index").expect("the index spoilt");
    kept
}

/// A read the session makes on its own that fails while its own write is
/// out saw the repository mid-write — a branch renamed is briefly no ref —
/// and is not told: the reads behind the write ask again. Here the index is
/// what fails, under a rename parked at its spawn.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_read_failing_under_the_sessions_own_write_is_not_told() {
    let mut repo = undone();
    repo.git(&["branch", "topic"]);
    let (sink, session) = opened(&repo).await;
    session.watch_amend(true);
    sink.wait_for("the first answer", |evs| {
        answers(evs).first().copied().filter(|empties| *empties)
    })
    .await;

    let release = sink.park_once("the parked rename", |e| {
        matches!(e, SessionEvent::CommandStarted { display, .. } if display.starts_with("git branch -m"))
    });
    let id = session
        .submit(platitude_core::session::NameWrite::RenameBranch {
            from: "topic".into(),
            to: "t2".into(),
            force: false,
        })
        .map(|asked| asked.id)
        .expect("the rename was accepted");
    sink.wait_for("the rename reached its spawn", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::CommandStarted { display, .. } if display.starts_with("git branch -m")))
            .then_some(())
    })
    .await;
    let kept = unreadable_index(&repo);
    let from = sink.events.lock().unwrap().len();
    session.watch_amend(true);
    sink.wait_for("the failed read's answer", move |evs| {
        (answers(&evs[from..]).first() == Some(&false)).then_some(())
    })
    .await;
    std::fs::write(repo.path.join(".git").join("index"), kept).expect("the index put back");
    release.send(()).expect("the parked rename is waiting");
    assert_eq!(write_answer(&sink, id).await, None, "the rename landed");
    write_settled(&sink, id).await;
    assert_eq!(told(&sink.events.lock().unwrap(), "amend-empties"), 0);
    session.close_and_wait().await;
}

/// A `git branch -m` of the branch HEAD is on, held where HEAD is on no ref:
/// the `reference-transaction` hook's `committed` of the old name taken
/// away — the new name is written outside any transaction, and HEAD is
/// pointed at it by the next one (measured on 2.55: `rev-parse --verify
/// --quiet` of `HEAD` and of `HEAD~1` exit 1 there). The hook says it has
/// arrived with a file and holds git until it is let go
/// ([`barrier_hook`]); dropping the hold lets it go, a test that failed
/// before its end too.
struct RenameHeld {
    arrived: std::path::PathBuf,
    release: std::path::PathBuf,
}

impl RenameHeld {
    fn install(repo: &TestRepo, branch: &str) -> Self {
        let arrived = repo.path.with_file_name("rename-arrived");
        let release = repo.path.with_file_name("rename-release");
        let said = arrived.to_string_lossy().replace('\\', "/");
        repo.write_hook(
            "reference-transaction",
            &format!(
                "if [ \"$1\" = committed ] && grep -q ' refs/heads/{branch}$'; then\n\
                 : > \"{said}\"\n{}fi\n",
                barrier_hook(&release)
            ),
        );
        Self { arrived, release }
    }

    /// Waits for git to reach the hold.
    async fn reached(self) -> Self {
        bounded("the rename reached HEAD on no ref", async {
            while !self.arrived.exists() {
                // waits(paced): the hook's file is its arrival and ends the loop; the sleep only spaces the looks
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await;
        self
    }
}

impl Drop for RenameHeld {
    fn drop(&mut self) {
        // Not a second panic in a test unwinding: the hook leaves at its own
        // cap where this did not land.
        drop(std::fs::write(&self.release, b"go"));
    }
}

/// HEAD's author is the name of the last of `HeadAuthorLoaded`, and the
/// amend's answer the last `AmendChecked`, in `events`.
fn last_answers(events: &[SessionEvent]) -> (Option<String>, Option<bool>) {
    (head_authors(events).pop(), answers(events).pop())
}

/// The session's rename of the branch HEAD is on, `main` to `renamed`, run
/// to the hold ([`RenameHeld`]). Answers the write's id and the hold.
async fn rename_held(
    repo: &TestRepo,
    session: &Arc<RepoSession>,
) -> (platitude_core::OperationId, RenameHeld) {
    let held = RenameHeld::install(repo, "main");
    let id = session
        .submit(platitude_core::session::NameWrite::RenameBranch {
            from: "main".into(),
            to: "renamed".into(),
            force: false,
        })
        .map(|asked| asked.id)
        .expect("the rename was accepted");
    (id, held.reached().await)
}

/// Neither read behind an amend told a failure.
fn no_failure_told(sink: &CaptureSink) {
    let events = sink.events.lock().unwrap();
    assert_eq!(
        told(&events, "head-author") + told(&events, "amend-empties"),
        0
    );
}

/// Reads made while the branch HEAD is on is renamed answer as for an
/// unborn branch — no author, nothing an amend would empty — and tell no
/// failure (the branch HEAD is on, where the test above renames another).
/// Here an amend comes into view then. The status behind the rename shows
/// the same HEAD under another name, and asks HEAD's author again: the
/// commit button names it once more.
// `worker_threads = 2`: the reads run while the rename waits in its hook.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn heads_author_read_while_its_branch_is_renamed_is_read_again_behind_it() {
    let repo = undone();
    let (sink, session) = opened(&repo).await;
    session.watch_amend(true);
    sink.wait_for("the first answers", |evs| {
        (last_answers(evs) == (Some("Test User".into()), Some(true))).then_some(())
    })
    .await;
    // A status before the rename, so the one behind it shows HEAD where it
    // was rather than being the first.
    bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;

    let (id, hold) = rename_held(&repo, &session).await;
    let from = sink.events.lock().unwrap().len();
    session.watch_amend(true);
    sink.wait_for("the answers made on no ref", move |evs| {
        (last_answers(&evs[from..]) == (Some(String::new()), Some(false))).then_some(())
    })
    .await;
    drop(hold);
    assert_eq!(write_answer(&sink, id).await, None, "the rename landed");
    write_settled(&sink, id).await;
    sink.wait_for("HEAD's author read again behind the rename", move |evs| {
        (last_answers(&evs[from..]) == (Some("Test User".into()), Some(true))).then_some(())
    })
    .await;
    no_failure_told(&sink);
    session.close_and_wait().await;
}

/// The same for the amend's answer a status asks for: the index staged
/// from outside shows on a status, whose ask runs its git once the rename
/// holds HEAD on no ref (parked at its spawn until then). The status behind
/// the rename shows that index on the same HEAD — what the ask was about —
/// and asks again: the commit button refuses the empty amend once more.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_amend_asked_about_while_heads_branch_is_renamed_is_asked_again_behind_it() {
    let mut repo = undone();
    repo.git(&["reset", "-q"]);
    let (sink, session) = opened(&repo).await;
    session.watch_amend(true);
    bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;
    sink.wait_for("the answer with nothing staged", |evs| {
        (answers(evs).last() == Some(&false)).then_some(())
    })
    .await;

    session.set_recording(Recording::WithBackground);
    let is_amend_spawn = |e: &SessionEvent| {
        matches!(e, SessionEvent::CommandStarted { display, .. }
            if display == "git rev-parse --verify --quiet 'HEAD~1'")
    };
    let asked = sink.park_once("the parked amend ask", is_amend_spawn);
    repo.git(&["add", "a.txt"]);
    bounded("the tracked poll", session.refresh_poll_tracked().outcome()).await;
    sink.wait_for("the amend ask reached its spawn", move |evs| {
        evs.iter().any(is_amend_spawn).then_some(())
    })
    .await;
    let (id, hold) = rename_held(&repo, &session).await;
    let from = sink.events.lock().unwrap().len();
    asked.send(()).expect("the parked ask is waiting");
    sink.wait_for("the answer made on no ref", move |evs| {
        (answers(&evs[from..]).first() == Some(&false)).then_some(())
    })
    .await;
    drop(hold);
    assert_eq!(write_answer(&sink, id).await, None, "the rename landed");
    write_settled(&sink, id).await;
    sink.wait_for(
        "the amend asked about again behind the rename",
        move |evs| (answers(&evs[from..]).last() == Some(&true)).then_some(()),
    )
    .await;
    no_failure_told(&sink);
    session.close_and_wait().await;
}

/// The same failure with no write out is the repository's, and is told.
#[tokio::test]
async fn a_read_failing_with_no_write_out_is_told() {
    let repo = undone();
    let (sink, session) = opened(&repo).await;
    session.watch_amend(true);
    sink.wait_for("the first answer", |evs| {
        answers(evs).first().copied().filter(|empties| *empties)
    })
    .await;
    let kept = unreadable_index(&repo);
    session.watch_amend(true);
    sink.wait_for("the failure told", |evs| {
        (told(evs, "amend-empties") > 0).then_some(())
    })
    .await;
    std::fs::write(repo.path.join(".git").join("index"), kept).expect("the index put back");
    session.close_and_wait().await;
}
