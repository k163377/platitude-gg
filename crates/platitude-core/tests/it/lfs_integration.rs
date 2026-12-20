//! Git LFS against real git: which paths git's attributes give
//! `filter=lfs`, what `git lfs version` answers on this machine, and the
//! count a session's status carries for the band's `NO LFS`.
//!
//! Whether LFS runs is mocked in the session tests (`lfs::mock_runs`): a
//! desk has it and the container does not, and the count has to be seen
//! both ways on each. mry keeps a free function's mock per thread and
//! wants `#[mry::lock(lfs::runs)]` to set one, so a session that is to see
//! it runs on the test's own thread (`#[tokio::test]`, not `multi_thread`:
//! a worker thread calls the real one).

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use platitude_core::GitError;
use platitude_core::branch::ResetMode;
use platitude_core::lfs;
use platitude_core::process::CommandEnd;
use platitude_core::report::ReportKind;
use platitude_core::session::{Recording, RepoSession, SessionEvent, TreeWrite};

use crate::support::exec::{env, unheld};
use crate::support::session::{CaptureSink, TestSession, command_words, opened, poll_landed};
use crate::support::{TestRepo, oid};

const LFS_LINE: &str = "filter=lfs diff=lfs merge=lfs -text";

async fn filtered(repo: &TestRepo, paths: &[String]) -> Vec<String> {
    let (executor, cancel) = env();
    lfs::filtered(&executor, &repo.path, paths, &cancel)
        .await
        .expect("read the filter attribute")
}

async fn required(repo: &TestRepo) -> bool {
    let (executor, cancel) = env();
    lfs::required(&executor, &repo.path, &cancel)
        .await
        .expect("read filter.lfs.required")
}

// ------------------------------------------------------------- attributes

/// Every place git reads attributes from counts, and only the `lfs`
/// filter does. The paths need not exist: attributes are about names.
#[tokio::test]
async fn every_attribute_source_that_gives_the_lfs_filter_counts() {
    let mut repo = TestRepo::init();
    repo.write_file(
        ".gitattributes",
        &format!("*.psd {LFS_LINE}\n*.txt filter=other\n"),
    );
    repo.write_file("art/.gitattributes", "*.bin filter=lfs\n");
    std::fs::write(repo.path.join(".git/info/attributes"), "*.mp4 filter=lfs\n")
        .expect("write info/attributes");
    repo.commit_file("README.md", "readme\n", "root");

    let paths = [
        "cover.psd",
        "art/cover.psd",
        "art/sheet.bin",
        "sheet.bin",
        "intro.mp4",
        "notes.txt",
        "README.md",
    ]
    .map(String::from);
    // `sheet.bin` is outside the directory whose file names it.
    assert_eq!(
        filtered(&repo, &paths).await,
        ["cover.psd", "art/cover.psd", "art/sheet.bin", "intro.mp4"].map(String::from)
    );
}

/// A path handed in twice is found once — beside itself, and again past
/// one command line, where the second naming goes in a later batch.
#[tokio::test]
async fn a_path_named_twice_is_found_once() {
    let mut repo = TestRepo::init();
    repo.write_file(".gitattributes", &format!("*.psd {LFS_LINE}\n"));
    repo.commit_file("README.md", "readme\n", "root");
    let deep = "layers/".repeat(30);
    let mut paths = ["a.psd", "b.txt", "a.psd"].map(String::from).to_vec();
    paths.extend((0..200).map(|i| format!("{deep}layer-{i}.txt")));
    paths.push("a.psd".to_string());
    assert!(paths.iter().map(|p| p.len() + 1).sum::<usize>() > 32_767);

    assert_eq!(filtered(&repo, &paths).await, ["a.psd".to_string()]);
}

/// Paths long enough that one command line cannot hold them all — several
/// times Windows' 32767 characters — are all counted: each batch stays
/// under the line, where one past it would not start at all.
#[tokio::test]
async fn paths_past_one_command_line_are_all_counted() {
    let mut repo = TestRepo::init();
    repo.write_file(".gitattributes", &format!("*.psd {LFS_LINE}\n"));
    repo.commit_file("README.md", "readme\n", "root");
    let deep = "layers/".repeat(30);
    let paths: Vec<String> = (0..600).map(|i| format!("{deep}layer-{i}.psd")).collect();
    assert!(paths.iter().map(|p| p.len() + 1).sum::<usize>() > 3 * 32_767);

    assert_eq!(filtered(&repo, &paths).await.len(), 600);
}

// ---------------------------------------------------------------- session

/// The count the last status carried.
fn last_count(events: &[SessionEvent]) -> Option<usize> {
    events.iter().rev().find_map(|e| match e {
        SessionEvent::StatusLoaded { lfs_needed, .. } => Some(*lfs_needed),
        _ => None,
    })
}

async fn counted(sink: &CaptureSink, what: &str, count: usize) {
    sink.wait_for(what, |evs| (last_count(evs) == Some(count)).then_some(()))
        .await;
}

/// Writes a file the tree did not have and ticks until a status names it —
/// a status only a tick that saw the tree move can send.
async fn new_file_read(
    repo: &TestRepo,
    sink: &CaptureSink,
    session: &Arc<RepoSession>,
    name: &str,
) {
    repo.write_file(name, "later\n");
    poll_landed(session).await;
    sink.wait_for(&format!("the status with {name}"), |evs| {
        evs.iter()
            .rev()
            .find_map(|e| match e {
                SessionEvent::StatusLoaded { status, .. } => Some(status),
                _ => None,
            })
            .filter(|status| status.items.iter().any(|item| item.path() == name))
            .map(|_| ())
    })
    .await;
}

/// How many times the pending diffs were read, off the command log with
/// the background kept (`Recording::WithBackground`): only a tick that
/// counts again reads them (the line-ending marks share its beat).
fn counts_taken(sink: &CaptureSink) -> usize {
    sink.count(|e| {
        matches!(e, SessionEvent::CommandStarted { display, .. }
                 if display.contains("diff --cached --no-ext-diff"))
    })
}

/// A repository tracking `*.psd` through LFS, with pending changes of
/// every kind: two the working tree still has to stage (`kept.psd`
/// changed, `new.psd` new), and four it does not — a removal
/// (`gone.psd`), a change already staged (`staged.psd`), a rename
/// (`moved.psd`) and a text file LFS has nothing to do with.
fn lfs_repo() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file(
        ".gitattributes",
        &format!("*.psd {LFS_LINE}\n"),
        "track psd",
    );
    for name in ["kept.psd", "gone.psd", "staged.psd", "moved.psd"] {
        repo.commit_file(name, "layers\n", name);
    }
    repo.commit_file("notes.txt", "notes\n", "notes");
    repo.write_file("kept.psd", "more layers\n");
    repo.write_file("new.psd", "layers\n");
    repo.write_file("staged.psd", "more layers\n");
    repo.git(&["add", "--", "staged.psd"]);
    repo.git(&["mv", "moved.psd", "renamed.psd"]);
    repo.write_file("notes.txt", "more notes\n");
    std::fs::remove_file(repo.path.join("gone.psd")).expect("remove gone.psd");
    repo
}

/// Where git cannot run LFS, the files the filter has still to clean are
/// counted — not the removal, the staged change or the rename, which are
/// past it.
#[tokio::test]
#[mry::lock(lfs::runs)]
async fn the_status_counts_what_needs_lfs_where_git_cannot_run_it() {
    lfs::mock_runs().returns_with(|| Ok(false));
    let repo = lfs_repo();
    let (sink, session) = opened(&repo).await;

    counted(&sink, "the two files counted", 2).await;
    session.close_and_wait().await;
}

/// The paths a discard could not copy, and every path git fails a press
/// on, as the last status carried them, each sorted.
fn last_lists(events: &[SessionEvent]) -> Option<(Vec<String>, Vec<String>)> {
    events.iter().rev().find_map(|e| match e {
        SessionEvent::StatusLoaded {
            not_copied,
            lfs_stuck,
            ..
        } => {
            let sorted = |paths: &Vec<String>| {
                let mut paths = paths.clone();
                paths.sort();
                paths
            };
            Some((sorted(not_copied), sorted(lfs_stuck)))
        }
        _ => None,
    })
}

/// Where the filter is required — what `git lfs install` writes — the
/// files it would have to clean are the ones a discard cannot copy: `git
/// add` refuses them (`discards_integration::recording`). Every path a
/// press fails on is named beside them: the removal, the staged change and
/// the rename by both its names, which a restore puts content back onto.
///
/// The filter here runs (`cat`) and only `lfs::runs` says it does not: a
/// required filter that really fails stops `git status` itself wherever git
/// has to clean a file to read the tree (a rename, a racy entry —
/// `fatal: <path>: clean filter 'lfs' failed`), and this repository has
/// both.
#[tokio::test]
#[mry::lock(lfs::runs)]
async fn a_required_filter_names_the_files_a_discard_cannot_copy_and_every_one_stuck() {
    lfs::mock_runs().returns_with(|| Ok(false));
    let mut repo = lfs_repo();
    repo.git(&["config", "filter.lfs.clean", "cat"]);
    repo.git(&["config", "filter.lfs.required", "true"]);
    let (sink, session) = opened(&repo).await;

    counted(&sink, "the two files counted", 2).await;
    assert_eq!(
        last_lists(&sink.events.lock().unwrap()),
        Some((
            vec!["kept.psd".to_string(), "new.psd".to_string()],
            [
                "gone.psd",
                "kept.psd",
                "moved.psd",
                "new.psd",
                "renamed.psd",
                "staged.psd"
            ]
            .map(str::to_string)
            .to_vec()
        ))
    );
    session.close_and_wait().await;
}

/// Where the filter is not required, the same files are counted for the
/// badge and none is named: git takes a file its filter cannot clean whole,
/// so a discard copies it.
#[tokio::test]
#[mry::lock(lfs::runs)]
async fn a_filter_that_is_not_required_names_nothing_a_discard_cannot_copy() {
    lfs::mock_runs().returns_with(|| Ok(false));
    let repo = lfs_repo();
    let (sink, session) = opened(&repo).await;

    counted(&sink, "the two files counted", 2).await;
    assert_eq!(
        last_lists(&sink.events.lock().unwrap()),
        Some((Vec::new(), Vec::new()))
    );
    session.close_and_wait().await;
}

/// Where git runs LFS nothing is counted, and LFS is asked once however
/// often the tree moves after.
#[tokio::test]
#[mry::lock(lfs::runs)]
async fn where_git_runs_lfs_it_is_asked_once_and_nothing_is_counted() {
    lfs::mock_runs().returns_with(|| Ok(true));
    let repo = lfs_repo();
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;

    for name in ["later.psd", "later.txt"] {
        new_file_read(&repo, &sink, &session, name).await;
    }

    lfs::mock_runs().assert_called(1);
    assert_eq!(
        sink.count(
            |e| matches!(e, SessionEvent::StatusLoaded { lfs_needed, .. } if *lfs_needed > 0)
        ),
        0,
        "a status counted files that LFS was there for"
    );
    session.close_and_wait().await;
}

/// LFS installed while the count stands clears it on the next tick,
/// though nothing in the tree moved: that tick counts nothing again, it
/// only asks after LFS.
#[tokio::test]
#[mry::lock(lfs::runs)]
async fn lfs_arriving_clears_the_count_on_the_next_tick() {
    let installed = Arc::new(AtomicBool::new(false));
    let answer = Arc::clone(&installed);
    lfs::mock_runs().returns_with(move || Ok(answer.load(Ordering::SeqCst)));
    let repo = lfs_repo();
    let (sink, session) = opened(&repo).await;
    session.set_recording(Recording::WithBackground);
    counted(&sink, "the two files counted", 2).await;
    sink.opening_settled(&session).await;
    // A tick that counts — a new file moves the status, which only this
    // tick can report — so the witness is seen to see one; it also takes
    // whatever the opening left marked stale off the tick under test.
    new_file_read(&repo, &sink, &session, "later.txt").await;
    assert_eq!(last_count(&sink.events.lock().unwrap()), Some(2));
    let before = counts_taken(&sink);
    assert!(before > 0, "the witness saw no counting tick at all");

    installed.store(true, Ordering::SeqCst);
    poll_landed(&session).await;
    counted(&sink, "the count cleared", 0).await;
    assert_eq!(counts_taken(&sink), before, "the tick counted again");
    session.close_and_wait().await;
}

/// A count that could not be had is tried again on the next tick, with
/// nothing in the tree moving: waiting for the tree would leave the files
/// uncounted until then. The asking fails for as long as the opening
/// lasts, however many times it counts.
#[tokio::test]
#[mry::lock(lfs::runs)]
async fn a_count_that_could_not_be_had_is_tried_on_the_next_tick() {
    let failing = Arc::new(AtomicBool::new(true));
    let asked = Arc::new(AtomicUsize::new(0));
    let (fails, seen) = (Arc::clone(&failing), Arc::clone(&asked));
    lfs::mock_runs().returns_with(move || {
        seen.fetch_add(1, Ordering::SeqCst);
        if fails.load(Ordering::SeqCst) {
            Err(GitError::Failed {
                command: "git lfs version".to_string(),
                code: 128,
                stderr: "fatal: not now".to_string(),
            })
        } else {
            Ok(false)
        }
    });
    let repo = lfs_repo();
    let (sink, session) = opened(&repo).await;
    sink.opening_settled(&session).await;
    assert!(asked.load(Ordering::SeqCst) >= 1, "LFS was asked");
    assert_eq!(
        last_count(&sink.events.lock().unwrap()),
        Some(0),
        "nothing could be counted"
    );
    // A tick still failing, which takes whatever the opening left marked
    // stale: the tick under test is then one that only the retry counts on.
    poll_landed(&session).await;

    failing.store(false, Ordering::SeqCst);
    poll_landed(&session).await;
    counted(&sink, "the two files counted after all", 2).await;
    session.close_and_wait().await;
}

// --------------------------------------------------------- a required filter

/// Dates every file at the top of `repo`'s tree an hour back and reads the
/// index again, before a filter that cannot run goes in: an entry no older
/// than the index is racily clean, and git cleans it again to read the
/// tree, which would fail the status itself.
fn stale_index_read(repo: &mut TestRepo) {
    // waits(measured): a date stamped on the files, nothing waited on.
    let back = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    for entry in std::fs::read_dir(&repo.path).expect("list the tree") {
        let path = entry.expect("an entry").path();
        if path.is_file() {
            std::fs::File::options()
                .write(true)
                .open(&path)
                .and_then(|file| file.set_modified(back))
                .expect("date the file back");
        }
    }
    let dir = repo.path.clone();
    repo.git_attempt(&dir, &["update-index", "-q", "--refresh"]);
}

/// An `lfs` filter that is required and cannot run: what a clone made with
/// Git LFS meets on a git without it — `lfs::runs` says so in the session
/// tests (`mock_runs`).
fn lfs_lost(repo: &mut TestRepo) {
    for (key, value) in [
        ("filter.lfs.process", "pgg-missing-lfs-filter"),
        ("filter.lfs.clean", "pgg-missing-lfs-filter"),
        ("filter.lfs.smudge", "pgg-missing-lfs-filter"),
        ("filter.lfs.required", "true"),
    ] {
        repo.git(&["config", key, value]);
    }
}

/// `*.psd` tracked through LFS, `a.psd` made in `with_a` and not in the
/// commit before it (`without_a`, the commit a reset goes to), HEAD on
/// `with_a` or past it — what `pending` then leaves, under a required
/// filter that cannot run ([`stale_index_read`], [`lfs_lost`]).
struct ResetScene {
    repo: TestRepo,
    without_a: String,
    with_a: String,
}

fn reset_scene(a_stays: bool, pending: fn(&mut TestRepo)) -> ResetScene {
    let mut repo = TestRepo::init();
    repo.commit_file(
        ".gitattributes",
        &format!("*.psd {LFS_LINE}\n"),
        "track psd",
    );
    let without_a = repo.git(&["rev-parse", "HEAD"]);
    repo.commit_file("a.psd", "layers\n", "a");
    let with_a = repo.git(&["rev-parse", "HEAD"]);
    if !a_stays {
        repo.git(&["rm", "--quiet", "a.psd"]);
        repo.git(&["commit", "--quiet", "-m", "a gone"]);
    }
    repo.commit_file("other.txt", "notes\n", "other");
    pending(&mut repo);
    stale_index_read(&mut repo);
    lfs_lost(&mut repo);
    ResetScene {
        repo,
        without_a,
        with_a,
    }
}

/// Sends `reset --hard` onto `onto` through `session`, answering what it
/// was refused with — its report's kind and what was asked — `None`
/// where it went in, and the error git turned it down with where git did.
async fn hard_reset(
    sink: &CaptureSink,
    session: &TestSession,
    repo: &mut TestRepo,
    onto: &str,
) -> (Option<(ReportKind, String)>, Option<String>) {
    let id = session
        .submit(TreeWrite::Reset {
            head: repo.head_seen(),
            at: oid(onto),
            mode: ResetMode::Hard,
        })
        .expect("the reset is accepted")
        .id;
    sink.wait_for("the reset's answer", |events| {
        events.iter().find_map(|event| match event {
            SessionEvent::WriteFinished {
                id: got,
                report,
                error,
                ..
            } if *got == id => Some((
                report
                    .as_ref()
                    .map(|report| (report.kind, report.fact.clone())),
                error.clone(),
            )),
            _ => None,
        })
    })
    .await
}

/// A reset turned down over a file needing Git LFS (`ReportKind::NeedsLfs`).
fn said() -> Option<(ReportKind, String)> {
    Some((ReportKind::NeedsLfs, "reset".to_string()))
}

/// The session has read the status the scene left, its paths needing Git
/// LFS among it.
async fn stuck_read(sink: &CaptureSink, stuck: &[&str]) {
    let stuck: Vec<String> = stuck.iter().map(|path| (*path).to_string()).collect();
    sink.wait_for("the stuck paths read", |events| {
        last_lists(events)
            .filter(|(_, held)| *held == stuck)
            .map(drop)
    })
    .await;
}

/// The reviewer's case: a file a past commit holds and HEAD does not,
/// added again, staged, and changed again (`AM`). The copy cannot take
/// the change (`git add` refuses it), and the commit would put its own
/// content back where git cannot: the reset is turned down before git
/// runs, the change, the index and HEAD where they were.
#[tokio::test]
#[mry::lock(lfs::runs)]
async fn a_hard_reset_that_would_throw_away_a_change_it_cannot_copy_is_turned_down() {
    lfs::mock_runs().returns_with(|| Ok(false));
    let mut scene = reset_scene(false, |repo| {
        repo.write_file("a.psd", "new layers\n");
        repo.git(&["add", "a.psd"]);
        repo.write_file("a.psd", "newer layers\n");
    });
    let head = scene.repo.git(&["rev-parse", "HEAD"]);
    let (sink, session) = opened(&scene.repo).await;
    stuck_read(&sink, &["a.psd"]).await;

    let (refused, _) = hard_reset(&sink, &session, &mut scene.repo, &scene.with_a).await;
    assert_eq!(refused, said());
    assert_eq!(
        std::fs::read_to_string(scene.repo.path.join("a.psd")).expect("a.psd"),
        "newer layers\n"
    );
    assert_eq!(scene.repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(
        scene.repo.git(&["status", "--porcelain=v1", "-uno"]),
        "AM a.psd"
    );
    session.close_and_wait().await;
}

/// A removal staged (`D.`): nothing of it to copy. Onto a commit that has
/// the file, which git could not put back, the reset is turned down,
/// nothing moved; onto one that never had it the reset only leaves it gone,
/// and goes through.
#[tokio::test]
#[mry::lock(lfs::runs)]
async fn a_hard_reset_goes_through_unless_its_commit_puts_back_a_file_needing_lfs() {
    lfs::mock_runs().returns_with(|| Ok(false));
    let mut scene = reset_scene(true, |repo| {
        repo.git(&["rm", "--quiet", "a.psd"]);
    });
    let head = scene.repo.git(&["rev-parse", "HEAD"]);
    let (sink, session) = opened(&scene.repo).await;
    stuck_read(&sink, &["a.psd"]).await;

    let (refused, _) = hard_reset(&sink, &session, &mut scene.repo, &scene.with_a).await;
    assert_eq!(refused, said());
    assert_eq!(scene.repo.git(&["rev-parse", "HEAD"]), head);
    assert_eq!(
        scene.repo.git(&["status", "--porcelain=v1", "-uno"]),
        "D  a.psd"
    );

    let (refused, failed) = hard_reset(&sink, &session, &mut scene.repo, &scene.without_a).await;
    assert_eq!((refused, failed), (None, None));
    assert_eq!(scene.repo.git(&["rev-parse", "HEAD"]), scene.without_a);
    assert_eq!(scene.repo.git(&["status", "--porcelain=v1"]), "");
    session.close_and_wait().await;
}

/// A reset turned down over a change the copy could not take, for a reason
/// not known to be Git LFS's (`ReportKind::CopyRefused`).
fn uncopied() -> Option<(ReportKind, String)> {
    Some((ReportKind::CopyRefused, "reset".to_string()))
}

/// The copy's `git add`s the command log shows as failures, each with
/// git's words under it: the rows the report sends the reader to.
fn failed_adds(sink: &CaptureSink) -> Vec<(String, String)> {
    let events = sink.events.lock().unwrap();
    let added = |of: u64| {
        events.iter().find_map(|event| match event {
            SessionEvent::CommandStarted {
                id,
                display,
                operation: Some(_),
                ..
            } if *id == of && command_words(display).starts_with("add ") => Some(display.clone()),
            _ => None,
        })
    };
    events
        .iter()
        .filter_map(|event| match event {
            SessionEvent::CommandFinished {
                id,
                end: CommandEnd::Exited(code),
                message,
                ..
            } if *code != 0 => Some((added(*id)?, message.clone())),
            _ => None,
        })
        .collect()
}

/// One `git add` failed in the log: the one of `path` alone, git's words
/// naming it.
#[track_caller]
fn failed_over(sink: &CaptureSink, path: &str) {
    let failed = failed_adds(sink);
    let [(display, said)] = &failed[..] else {
        panic!("one failed add, not {failed:?}");
    };
    assert!(
        display.ends_with(&format!(":(literal){path}'")),
        "{display}"
    );
    assert!(said.contains(path), "{said}");
}

/// The status as git prints it, each line's leading blank kept.
fn status_lines(repo: &mut TestRepo) -> String {
    String::from_utf8(repo.git_raw(&["status", "--porcelain=v1"])).expect("a UTF-8 status")
}

/// Nothing a reset turned down could have moved has moved: HEAD as
/// `head`, `a.psd` holding `a` and the status reading `status`.
fn left_as_it_was(repo: &mut TestRepo, head: &str, a: &str, status: &str) {
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
    let held = std::fs::read_to_string(repo.path.join("a.psd")).expect("a.psd");
    assert_eq!(held, a);
    assert_eq!(status_lines(repo), status);
}

/// A change made after the session last read the status — nothing was
/// pending then, so nothing was held stuck — that the copy cannot take:
/// the press reads the copy itself, and turns the reset down onto a commit
/// holding the file, which git would fail part-way putting back, and onto
/// one without it, which would delete the change unrecorded.
#[tokio::test]
#[mry::lock(lfs::runs)]
async fn a_change_the_session_has_not_read_yet_is_judged_by_the_copy() {
    lfs::mock_runs().returns_with(|| Ok(false));
    for holds_a in [true, false] {
        let mut scene = reset_scene(true, |_| {});
        let onto = if holds_a {
            scene.with_a.clone()
        } else {
            scene.without_a.clone()
        };
        let head = scene.repo.git(&["rev-parse", "HEAD"]);
        let (sink, session) = opened(&scene.repo).await;
        // The opening's own status read, before the change: no tick reads
        // again until the reset's.
        stuck_read(&sink, &[]).await;
        scene.repo.write_file("a.psd", "newer layers\n");

        let (refused, _) = hard_reset(&sink, &session, &mut scene.repo, &onto).await;
        assert_eq!(refused, said(), "onto a commit holding a.psd: {holds_a}");
        left_as_it_was(&mut scene.repo, &head, "newer layers\n", " M a.psd\n");
        session.close_and_wait().await;
    }
}

/// Where `git lfs version` answers and the filter fails all the same, the
/// copy cannot take the change either: the reset is turned down onto
/// either commit, in words that lay it at no one's door — the log has
/// git's own.
#[tokio::test]
#[mry::lock(lfs::runs)]
async fn a_change_the_copy_cannot_take_turns_the_reset_down_whatever_the_cause() {
    lfs::mock_runs().returns_with(|| Ok(true));
    for holds_a in [true, false] {
        let mut scene = reset_scene(false, |repo| {
            repo.write_file("a.psd", "new layers\n");
            repo.git(&["add", "a.psd"]);
            repo.write_file("a.psd", "newer layers\n");
        });
        let onto = if holds_a {
            scene.with_a.clone()
        } else {
            scene.without_a.clone()
        };
        let head = scene.repo.git(&["rev-parse", "HEAD"]);
        let (sink, session) = opened(&scene.repo).await;

        let (refused, _) = hard_reset(&sink, &session, &mut scene.repo, &onto).await;
        assert_eq!(
            refused,
            uncopied(),
            "onto a commit holding a.psd: {holds_a}"
        );
        failed_over(&sink, "a.psd");
        left_as_it_was(&mut scene.repo, &head, "newer layers\n", "AM a.psd\n");
        session.close_and_wait().await;
    }
}

/// Nothing to do with Git LFS: a change git cannot convert out of its
/// `working-tree-encoding` (`git add` dies, 128), which a reset would
/// overwrite with the commit's — git goes through it. The press is turned
/// down all the same, the file as it was, and the log's one failed row is
/// the copy of that file: not the runs it was found by, nor the files
/// beside it.
#[tokio::test]
async fn a_change_git_cannot_encode_turns_the_reset_down_too() {
    let mut repo = TestRepo::init();
    repo.write_file(".gitattributes", "*.txt working-tree-encoding=UTF-16LE\n");
    std::fs::write(repo.path.join("w.txt"), b"h\0i\0\n\0").expect("write w.txt");
    repo.git(&["add", "--", ".gitattributes", "w.txt"]);
    repo.git(&["commit", "-m", "utf-16"]);
    let onto = repo.git(&["rev-parse", "HEAD"]);
    repo.commit_file("other.md", "notes\n", "other");
    let head = repo.git(&["rev-parse", "HEAD"]);
    let unpaired: &[u8] = b"h\0i\0\0\xd8\n";
    std::fs::write(repo.path.join("w.txt"), unpaired).expect("write w.txt");
    repo.write_file("other.md", "more notes\n");
    let (sink, session) = opened(&repo).await;

    let (refused, _) = hard_reset(&sink, &session, &mut repo, &onto).await;
    assert_eq!(refused, uncopied());
    failed_over(&sink, "w.txt");
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head);
    let held = std::fs::read(repo.path.join("w.txt")).expect("w.txt");
    assert_eq!(held, unpaired);
    session.close_and_wait().await;
}

/// A change staged as the commit holds the file, the working tree the
/// same: git writes nothing there, needs no filter and goes through — so
/// does the press, though the file is stuck for every press that would.
#[tokio::test]
#[mry::lock(lfs::runs)]
async fn a_file_the_reset_leaves_as_it_stands_does_not_turn_it_down() {
    lfs::mock_runs().returns_with(|| Ok(false));
    let mut scene = reset_scene(true, |repo| {
        repo.commit_file("a.psd", "more layers\n", "more");
        repo.write_file("a.psd", "layers\n");
        repo.git(&["add", "a.psd"]);
    });
    let (sink, session) = opened(&scene.repo).await;
    stuck_read(&sink, &["a.psd"]).await;

    let (refused, failed) = hard_reset(&sink, &session, &mut scene.repo, &scene.with_a).await;
    assert_eq!((refused, failed), (None, None));
    assert_eq!(scene.repo.git(&["rev-parse", "HEAD"]), scene.with_a);
    left_as_it_was(&mut scene.repo, &scene.with_a, "layers\n", "");
    session.close_and_wait().await;
}

/// Nothing pending at all, and the commit holds the file as HEAD does not:
/// git would put the commit's content back through the filter, failing
/// part-way — the file deleted, the ones before it written. The press is
/// turned down, nothing moved; onto a commit without the file it only
/// goes, and the reset goes through.
#[tokio::test]
#[mry::lock(lfs::runs)]
async fn a_file_the_commit_puts_back_turns_the_reset_down_with_nothing_pending() {
    lfs::mock_runs().returns_with(|| Ok(false));
    let mut scene = reset_scene(true, |repo| {
        repo.commit_file("a.psd", "more layers\n", "more");
    });
    let head = scene.repo.git(&["rev-parse", "HEAD"]);
    let (sink, session) = opened(&scene.repo).await;

    let (refused, _) = hard_reset(&sink, &session, &mut scene.repo, &scene.with_a).await;
    assert_eq!(refused, said());
    left_as_it_was(&mut scene.repo, &head, "more layers\n", "");

    let (refused, failed) = hard_reset(&sink, &session, &mut scene.repo, &scene.without_a).await;
    assert_eq!((refused, failed), (None, None));
    assert_eq!(scene.repo.git(&["rev-parse", "HEAD"]), scene.without_a);
    assert!(!scene.repo.path.join("a.psd").exists());
    session.close_and_wait().await;
}

/// An untracked file the copy cannot take stays the copy's alone: onto a
/// commit without its path the reset goes through and leaves it. Onto one
/// holding that path through the filter, git would delete it and fail
/// putting the commit's file there: the press is turned down, nothing
/// moved.
#[tokio::test]
#[mry::lock(lfs::runs)]
async fn an_untracked_file_the_copy_cannot_take_is_turned_down_only_where_the_commit_writes_it() {
    lfs::mock_runs().returns_with(|| Ok(false));
    let mut scene = reset_scene(false, |repo| repo.write_file("a.psd", "my layers\n"));
    let head = scene.repo.git(&["rev-parse", "HEAD"]);
    let (sink, session) = opened(&scene.repo).await;
    stuck_read(&sink, &["a.psd"]).await;

    let (refused, _) = hard_reset(&sink, &session, &mut scene.repo, &scene.with_a).await;
    assert_eq!(refused, said());
    left_as_it_was(&mut scene.repo, &head, "my layers\n", "?? a.psd\n");

    let (refused, failed) = hard_reset(&sink, &session, &mut scene.repo, &scene.without_a).await;
    assert_eq!((refused, failed), (None, None));
    left_as_it_was(
        &mut scene.repo,
        &scene.without_a,
        "my layers\n",
        "?? a.psd\n",
    );
    session.close_and_wait().await;
}

/// `*.psd` tracked through LFS from here on, the commit made.
fn track_psd(repo: &mut TestRepo) -> String {
    repo.commit_file_id(
        ".gitattributes",
        &format!("*.psd {LFS_LINE}\n"),
        "track psd",
    )
}

/// The files a reset writes through the filter, as the app reads them.
async fn smudged(repo: &TestRepo, onto: &str) -> Vec<String> {
    let (executor, cancel) = env();
    lfs::smudged_by_reset(&executor, &repo.path, onto, &cancel)
        .await
        .expect("read what the reset writes")
}

/// A file the commit holds otherwise than the index or the working tree
/// does is one the reset writes, through the filter the commit's own
/// attributes give it: none from before the files went to LFS. A file the
/// index and the tree hold as the commit does is written by no one.
#[tokio::test]
async fn the_files_a_reset_writes_through_the_filter_go_by_the_commits_attributes() {
    let mut repo = TestRepo::init();
    let before = repo.commit_file_id("a.psd", "plain\n", "before lfs");
    track_psd(&mut repo);
    let tracked = repo.commit_file_id("a.psd", "layers\n", "a");
    repo.commit_file("a.psd", "more layers\n", "more");
    let head = repo.git(&["rev-parse", "HEAD"]);

    assert_eq!(smudged(&repo, &tracked).await, ["a.psd"]);
    assert!(smudged(&repo, &before).await.is_empty(), "written whole");
    assert!(smudged(&repo, &head).await.is_empty(), "nothing differs");

    repo.write_file("a.psd", "layers\n");
    repo.git(&["add", "a.psd"]);
    assert!(
        smudged(&repo, &tracked).await.is_empty(),
        "staged as it holds"
    );
    repo.write_file("a.psd", "other layers\n");
    assert_eq!(smudged(&repo, &tracked).await, ["a.psd"], "the tree's own");
}

/// What git itself does behind the fixed command lines the tests above
/// pass — left to the full gate (rules-refs/core.md `periodic`).
mod periodic {
    use super::*;
    use platitude_core::discards::{self, CopyOf, CopyOperation};
    use platitude_core::lfs::Press;
    use platitude_core::stage::{self, DiscardSide};
    use platitude_core::stash::{self, PushOptions, Untracked};
    use platitude_core::status::{self, StatusItem, parse_status};

    /// `filter.lfs.required` read as git reads a boolean: unset is not
    /// required, and so is a false spelled any way git accepts.
    #[tokio::test]
    #[ignore = "what git's --type=bool makes of each spelling of false: not worth the pre-merge run"]
    async fn whether_the_lfs_filter_is_required_is_the_config_read_as_a_boolean() {
        let mut repo = TestRepo::init();
        assert!(!required(&repo).await, "unset");
        repo.git(&["config", "filter.lfs.required", "yes"]);
        assert!(required(&repo).await, "a true spelled `yes`");
        repo.git(&["config", "filter.lfs.required", "off"]);
        assert!(!required(&repo).await, "a false spelled `off`");
    }

    /// What `git lfs version` says on this machine, read by hand beside the
    /// app's reading: a desk with LFS and a container without it take the two
    /// ways through the exit code. No mock is set on this thread, so the real
    /// one answers.
    #[tokio::test]
    #[ignore = "this machine's git-lfs: not worth the pre-merge run"]
    async fn whether_lfs_runs_is_what_git_lfs_version_says() {
        let repo = TestRepo::init();
        let witness = std::process::Command::new("git")
            .args(["lfs", "version"])
            .current_dir(&repo.path)
            .output()
            .expect("run git lfs version")
            .status
            .success();

        let (executor, cancel) = env();
        let runs = lfs::runs(&executor, &repo.path, &cancel)
            .await
            .expect("an answer either way");
        assert_eq!(runs, witness);
    }

    /// One pending change of `a.psd` (or the file it names), made while no
    /// `lfs` filter is defined, and the file it leaves in the status.
    struct Pending {
        name: &'static str,
        path: &'static str,
        make: fn(&mut TestRepo),
    }

    const PENDING: [Pending; 10] = [
        Pending {
            name: ".M",
            path: "a.psd",
            make: |repo| repo.write_file("a.psd", "more layers\n"),
        },
        Pending {
            name: ".D",
            path: "a.psd",
            make: |repo| std::fs::remove_file(repo.path.join("a.psd")).expect("remove a.psd"),
        },
        Pending {
            name: "M.",
            path: "a.psd",
            make: |repo| {
                repo.write_file("a.psd", "more layers\n");
                repo.git(&["add", "a.psd"]);
            },
        },
        Pending {
            name: "MM",
            path: "a.psd",
            make: |repo| {
                repo.write_file("a.psd", "more layers\n");
                repo.git(&["add", "a.psd"]);
                repo.write_file("a.psd", "even more layers\n");
            },
        },
        Pending {
            name: "MD",
            path: "a.psd",
            make: |repo| {
                repo.write_file("a.psd", "more layers\n");
                repo.git(&["add", "a.psd"]);
                std::fs::remove_file(repo.path.join("a.psd")).expect("remove a.psd");
            },
        },
        Pending {
            name: "A.",
            path: "n.psd",
            make: |repo| {
                repo.write_file("n.psd", "new layers\n");
                repo.git(&["add", "n.psd"]);
            },
        },
        Pending {
            name: "AM",
            path: "n.psd",
            make: |repo| {
                repo.write_file("n.psd", "new layers\n");
                repo.git(&["add", "n.psd"]);
                repo.write_file("n.psd", "newer layers\n");
            },
        },
        Pending {
            name: "D.",
            path: "a.psd",
            make: |repo| {
                repo.git(&["rm", "--quiet", "a.psd"]);
            },
        },
        Pending {
            name: "R.",
            path: "r.psd",
            make: |repo| {
                repo.git(&["mv", "a.psd", "r.psd"]);
            },
        },
        Pending {
            name: "??",
            path: "u.psd",
            make: |repo| repo.write_file("u.psd", "untracked layers\n"),
        },
    ];

    /// A repository tracking `*.psd` through LFS with `pending` made in it,
    /// and then an `lfs` filter that is required and cannot run — what a
    /// clone made with Git LFS meets on a git without it
    /// ([`stale_index_read`], [`lfs_lost`]).
    fn stuck(pending: &Pending) -> (TestRepo, StatusItem) {
        let mut repo = TestRepo::init();
        repo.commit_file(
            ".gitattributes",
            &format!("*.psd {LFS_LINE}\n"),
            "track psd",
        );
        repo.commit_file("a.psd", "layers\n", "a");
        repo.commit_file("other.txt", "notes\n", "other");
        (pending.make)(&mut repo);
        stale_index_read(&mut repo);
        let status = repo.git_raw(&["status", "--porcelain=v2", "-z", "--branch", "-uall"]);
        let item = parse_status(&status)
            .expect("a status")
            .items
            .into_iter()
            .find(|item| item.path() == pending.path)
            .unwrap_or_else(|| panic!("{} names no {}", pending.name, pending.path));
        lfs_lost(&mut repo);
        (repo, item)
    }

    /// Runs `press` on `item` as the app's press runs it, answering whether
    /// git failed — for an unstage, whether the status read after it fails;
    /// for a hard reset, whether the copy made before it, whatever the
    /// commit, left the tracked file out, which turns the press down
    /// (`RepoSession::hold_reset`; what the commit puts back is
    /// `reset_writes_*`'s).
    async fn fails(repo: &TestRepo, press: Press, item: &StatusItem) -> bool {
        let (executor, cancel) = env();
        let (exec, dir) = (&executor, repo.path.as_path());
        let path = vec![item.path().to_string()];
        let ran = match press {
            Press::Stage => stage::stage_paths(exec, dir, &path, &cancel).await,
            Press::Unstage => match stage::unstage_paths(exec, dir, &path, &cancel).await {
                Ok(()) => status::load(exec, dir, &cancel).await.map(drop),
                failed => failed,
            },
            Press::DiscardUnstaged => {
                let rows = [(item.path().to_string(), DiscardSide::Unstaged)];
                stage::discard_chosen(exec, dir, &rows, &cancel).await
            }
            Press::DiscardStaged => {
                let rows = [(item.path().to_string(), DiscardSide::Staged)];
                stage::discard_chosen(exec, dir, &rows, &cancel).await
            }
            Press::HardReset => {
                let tracked = match item {
                    StatusItem::Untracked { .. } => Vec::new(),
                    _ => path,
                };
                let of = CopyOf {
                    workdir: dir,
                    git_dir: &dir.join(".git"),
                    tracked: &tracked,
                    untracked: &[],
                    operation: CopyOperation::ResetHard,
                    touches_index: true,
                    moved: None,
                };
                return discards::copy_work(exec, &of, &cancel)
                    .await
                    .expect("a copy")
                    .is_some_and(|copied| copied.tracked_left_out().next().is_some());
            }
            // The whole tree, as the toolbar's: a rename's old name goes
            // with it, which a pathspec of the new name alone leaves.
            Press::Stash => {
                let options = PushOptions {
                    untracked: Untracked::Added,
                    ..PushOptions::default()
                };
                stash::push(exec, dir, "", options, &[], unheld(), &cancel).await
            }
        };
        ran.is_err()
    }

    /// Every press fails on a file needing Git LFS where git cannot run it
    /// exactly where `lfs::runs_on` says it puts the file through the
    /// filter — on each side the press reaches, each kind of change.
    #[tokio::test]
    #[ignore = "what git does with each kind of change under a filter that cannot run: not worth the pre-merge run"]
    async fn a_press_fails_on_a_stuck_file_exactly_where_it_runs_the_filter() {
        for pending in &PENDING {
            for press in [
                Press::Stage,
                Press::Unstage,
                Press::DiscardUnstaged,
                Press::DiscardStaged,
                Press::HardReset,
                Press::Stash,
            ] {
                let (repo, item) = stuck(pending);
                let reached = match (&item, press) {
                    (
                        StatusItem::Tracked { unstaged, .. },
                        Press::Stage | Press::DiscardUnstaged,
                    ) => *unstaged != '.',
                    (StatusItem::Tracked { staged, .. }, Press::Unstage | Press::DiscardStaged) => {
                        *staged != '.'
                    }
                    (StatusItem::Untracked { .. }, Press::Stage) => true,
                    (StatusItem::Untracked { .. }, _) => {
                        matches!(press, Press::HardReset | Press::Stash)
                    }
                    (_, Press::HardReset | Press::Stash) => true,
                    _ => false,
                };
                if !reached {
                    continue;
                }
                assert_eq!(
                    fails(&repo, press, &item).await,
                    lfs::runs_on(press, &item).next().is_some(),
                    "{press:?} on {} ({item:?})",
                    pending.name
                );
            }
        }
    }

    /// A working tree as it stands against the commit a hard reset goes
    /// to, which `make` builds and answers — nothing the copy before it
    /// could not take.
    struct Onto {
        name: &'static str,
        make: fn(&mut TestRepo) -> String,
    }

    const ONTO: [Onto; 7] = [
        Onto {
            name: "the commit's file differs, nothing pending",
            make: |repo| {
                track_psd(repo);
                let onto = repo.commit_file_id("a.psd", "layers\n", "a");
                repo.commit_file("a.psd", "more layers\n", "more");
                onto
            },
        },
        Onto {
            name: "staged as the commit holds it",
            make: |repo| {
                track_psd(repo);
                let onto = repo.commit_file_id("a.psd", "layers\n", "a");
                repo.commit_file("a.psd", "more layers\n", "more");
                repo.write_file("a.psd", "layers\n");
                repo.git(&["add", "a.psd"]);
                onto
            },
        },
        Onto {
            name: "a commit from before the files went to LFS",
            make: |repo| {
                let onto = repo.commit_file_id("a.psd", "plain\n", "before lfs");
                track_psd(repo);
                repo.commit_file("a.psd", "layers\n", "a");
                onto
            },
        },
        Onto {
            name: "a commit after the files went to LFS, HEAD before",
            make: |repo| {
                let before = repo.commit_file_id("a.psd", "plain\n", "before lfs");
                track_psd(repo);
                let onto = repo.commit_file_id("a.psd", "layers\n", "a");
                repo.git(&["reset", "--hard", "--quiet", &before]);
                onto
            },
        },
        Onto {
            name: "an untracked file where the commit holds one",
            make: |repo| {
                track_psd(repo);
                let onto = repo.commit_file_id("a.psd", "layers\n", "a");
                repo.git(&["rm", "--quiet", "a.psd"]);
                repo.git(&["commit", "--quiet", "-m", "a gone"]);
                repo.write_file("a.psd", "my layers\n");
                onto
            },
        },
        Onto {
            name: "a removal staged, the commit holding the file",
            make: |repo| {
                track_psd(repo);
                let onto = repo.commit_file_id("a.psd", "layers\n", "a");
                repo.commit_file("other.txt", "notes\n", "other");
                repo.git(&["rm", "--quiet", "a.psd"]);
                onto
            },
        },
        Onto {
            name: "a removal staged, the commit without the file",
            make: |repo| {
                let onto = track_psd(repo);
                repo.commit_file("a.psd", "layers\n", "a");
                repo.git(&["rm", "--quiet", "a.psd"]);
                onto
            },
        },
    ];

    /// A hard reset fails under a required filter that cannot run exactly
    /// where `lfs::smudged_by_reset` names a file — the one git deletes and
    /// stops at, HEAD left where it was — and goes through where it names
    /// none: git writes through the filter what differs from the commit,
    /// by the commit's attributes.
    #[tokio::test]
    #[ignore = "what git's reset writes through a filter that cannot run: not worth the pre-merge run"]
    async fn reset_writes_through_the_filter_exactly_where_git_fails() {
        for onto in &ONTO {
            let mut repo = TestRepo::init();
            let rev = (onto.make)(&mut repo);
            let head = repo.git(&["rev-parse", "HEAD"]);
            stale_index_read(&mut repo);
            lfs_lost(&mut repo);
            let smudged = smudged(&repo, &rev).await;

            let dir = repo.path.clone();
            let went = repo
                .git_attempt(&dir, &["reset", "--hard", "--quiet", &rev])
                .status
                .success();
            assert_eq!(went, smudged.is_empty(), "{}: {smudged:?}", onto.name);
            let moved_to = repo.git(&["rev-parse", "HEAD"]);
            assert_eq!(&moved_to, if went { &rev } else { &head }, "{}", onto.name);
            for path in &smudged {
                assert!(!repo.path.join(path).exists(), "{}: {path}", onto.name);
            }
        }
    }
}
