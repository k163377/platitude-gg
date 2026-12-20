//! Another worktree's uncommitted work applied here, landing as `git stash
//! apply` lands (デザイン規約 §別の worktree を読む): that worktree only read,
//! a refusal a report for the notice bar.

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::support::exec::env;
use crate::support::session::{CaptureSink, TestSession, opened, whatever_at, write_answer};
use crate::support::{TestRepo, barrier_hook};
use platitude_core::OperationId;
use platitude_core::commit::CommitOptions;
use platitude_core::discards;
use platitude_core::process::CommandEnd;
use platitude_core::report::{ReportKind, WriteReport};
use platitude_core::session::{ElsewhereWrite, TreeWrite};
use platitude_core::session::{RepoSession, RuleBook, SessionEvent};

/// `main` with one five-line file, and a linked worktree `side` on a branch
/// of its own at the same commit.
fn two_trees() -> (TestRepo, PathBuf) {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n2\n3\n4\n5\n", "c1");
    let side = repo.path.with_file_name("side");
    repo.git(&["worktree", "add", "-b", "side", &side.to_string_lossy()]);
    (repo, side)
}

fn write_in(dir: &Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create parent dirs");
    }
    std::fs::write(path, content).expect("write file");
}

fn read_in(dir: &Path, rel: &str) -> String {
    std::fs::read_to_string(dir.join(rel)).expect("read file")
}

fn status_in(repo: &mut TestRepo, dir: &Path) -> String {
    repo.git_in(dir, &["status", "--porcelain=v1", "-uall"])
}

/// What the write under `id` answered: git's error, and the report the
/// notice bar is written from.
async fn answered(
    sink: &crate::support::session::CaptureSink,
    id: OperationId,
) -> (Option<String>, Option<WriteReport>) {
    sink.wait_for("the apply's answer", |evs| {
        evs.iter().find_map(|e| match e {
            SessionEvent::WriteFinished {
                id: got,
                error,
                report,
                ..
            } if *got == id => Some((error.clone(), report.clone())),
            _ => None,
        })
    })
    .await
}

/// Applies `side`'s work to the main worktree through a session there.
async fn apply_side(repo: &TestRepo, side: &Path) -> (Option<String>, Option<WriteReport>) {
    let (sink, session) = opened(repo).await;
    let id = session
        .submit(ElsewhereWrite::ApplyCarried {
            there: side.to_string_lossy().into_owned(),
        })
        .map(|asked| asked.id)
        .expect("the apply is accepted");
    let answer = answered(&sink, id).await;
    session.close_and_wait().await;
    answer
}

/// Whether a row ended as a failure, whatever its code: `stash` turns an
/// apply down with exit 1 up to 2.55 and with 128 from 2.56, where 1 is a
/// conflict alone (`786fc39046 stash: reserve exit status 1 for conflicts`).
fn a_failed_row(end: &CommandEnd) -> bool {
    matches!(end, CommandEnd::Exited(code) if *code != 0)
}

/// [`apply_side`], with how the row in the log that begins with `row` ended
/// and what stands under it.
async fn apply_side_logged(
    repo: &TestRepo,
    side: &Path,
    row: &str,
) -> ((Option<String>, Option<WriteReport>), (CommandEnd, String)) {
    let (sink, session) = opened(repo).await;
    let id = session
        .submit(ElsewhereWrite::ApplyCarried {
            there: side.to_string_lossy().into_owned(),
        })
        .map(|asked| asked.id)
        .expect("the apply is accepted");
    let answer = answered(&sink, id).await;
    session.close_and_wait().await;
    let events = sink.events.lock().unwrap();
    let row = events
        .iter()
        .find_map(|e| match e {
            SessionEvent::CommandStarted { id, display, .. } if display.starts_with(row) => {
                Some(*id)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{row} ran"));
    let ended = events
        .iter()
        .find_map(|e| match e {
            SessionEvent::CommandFinished {
                id, end, message, ..
            } if *id == row => Some((*end, message.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{row} ended"));
    (answer, ended)
}

/// Every side a stash keeps — a staged edit, a staged new file, an
/// unstaged edit over a staged one, a delete, a rename, an untracked file
/// in a folder of its own — read into the same commit `git stash push
/// --include-untracked` makes of them, the worktree, its index and the
/// stash list untouched.
#[tokio::test]
async fn the_work_is_read_as_gits_own_stash_keeps_it() {
    let (mut repo, side) = two_trees();
    repo.git_in(&side, &["switch", "-c", "busy"]);
    write_in(&side, "gone.txt", "g\n");
    write_in(&side, "old.txt", "o\n");
    repo.git_in(&side, &["add", "gone.txt", "old.txt"]);
    repo.git_in(&side, &["commit", "-m", "more"]);
    write_in(&side, "a.txt", "1 staged\n2\n3\n4\n5\n");
    write_in(&side, "n.txt", "new\n");
    repo.git_in(&side, &["add", "a.txt", "n.txt"]);
    write_in(&side, "a.txt", "1 staged\n2\n3\n4\n5 unstaged\n");
    repo.git_in(&side, &["rm", "-q", "gone.txt"]);
    repo.git_in(&side, &["mv", "old.txt", "renamed.txt"]);
    write_in(&side, "loose/u.txt", "untracked\n");
    let before = status_in(&mut repo, &side);

    let (executor, cancel) = env();
    let git_dir = repo.git_in(&side, &["rev-parse", "--absolute-git-dir"]);
    let tracked = ["a.txt", "gone.txt", "n.txt", "old.txt", "renamed.txt"].map(String::from);
    let untracked = ["loose/u.txt".to_string()];
    let ours = discards::stash_of_work(
        &executor,
        &side,
        Path::new(&git_dir),
        &tracked,
        &untracked,
        &cancel,
    )
    .await
    .expect("the work is read")
    .expect("HEAD has a commit");
    assert!(ours.not_copied.is_empty());
    assert_eq!(
        status_in(&mut repo, &side),
        before,
        "the worktree as it was"
    );
    assert_eq!(repo.git_in(&side, &["stash", "list"]), "", "no entry made");

    assert_same_as_gits_stash(&mut repo, &side, &ours);
}

/// `ours` against the stash git itself makes of `side`'s work now: every
/// side of it, the untracked files being the tree git keeps in a third
/// parent.
fn assert_same_as_gits_stash(repo: &mut TestRepo, side: &Path, ours: &discards::WorkStash) {
    repo.git_in(side, &["stash", "push", "-u", "-m", "git's own"]);
    let commit = ours.commit.to_hex();
    for (part, what) in [
        ("^{tree}", "the working tree's side"),
        ("^1", "the commit it stands on"),
        ("^2^{tree}", "the index's side"),
        ("^2^1", "what the index's side stands on"),
    ] {
        assert_eq!(
            repo.git_in(side, &["rev-parse", &format!("{commit}{part}")]),
            repo.git_in(side, &["rev-parse", &format!("stash@{{0}}{part}")]),
            "{what}"
        );
    }
    assert_eq!(
        ours.untracked.map(|tree| tree.to_hex()).unwrap_or_default(),
        repo.git_in(side, &["rev-parse", "stash@{0}^3^{tree}"]),
        "the untracked files"
    );
}

/// A tracked path that is a folder on disk — a file a folder replaced —
/// keeps what the index holds, as git's own stash leaves it, and the files
/// in the folder go with the untracked ones.
#[tokio::test]
async fn a_tracked_path_that_is_a_folder_now_is_read_as_git_reads_it() {
    let (mut repo, side) = two_trees();
    std::fs::remove_file(side.join("a.txt")).expect("take the file away");
    write_in(&side, "a.txt/inside.txt", "a folder now\n");

    let (executor, cancel) = env();
    let git_dir = repo.git_in(&side, &["rev-parse", "--absolute-git-dir"]);
    let ours = discards::stash_of_work(
        &executor,
        &side,
        Path::new(&git_dir),
        &["a.txt".to_string()],
        &["a.txt/inside.txt".to_string()],
        &cancel,
    )
    .await
    .expect("the work is read")
    .expect("HEAD has a commit");

    assert_same_as_gits_stash(&mut repo, &side, &ours);
}

/// Work over more files than one command line names — changed, deleted and
/// untracked — is read as git's own stash keeps it.
#[tokio::test]
async fn work_past_one_command_line_is_read_as_gits_own_stash_keeps_it() {
    let (mut repo, side) = two_trees();
    let names = repo.long_paths(600);
    let (tracked, untracked) = names.split_at(400);
    for name in tracked {
        write_in(&side, name, "1\n");
    }
    repo.git_in(&side, &["add", "--all"]);
    repo.git_in(&side, &["commit", "-m", "deep"]);
    for name in &tracked[..200] {
        write_in(&side, name, "2\n");
    }
    for name in &tracked[200..] {
        std::fs::remove_file(side.join(name)).expect("take the file away");
    }
    for name in untracked {
        write_in(&side, name, "new\n");
    }

    let (executor, cancel) = env();
    let git_dir = repo.git_in(&side, &["rev-parse", "--absolute-git-dir"]);
    let ours = discards::stash_of_work(
        &executor,
        &side,
        Path::new(&git_dir),
        tracked,
        untracked,
        &cancel,
    )
    .await
    .expect("the work is read")
    .expect("HEAD has a commit");

    assert!(ours.not_copied.is_empty());
    assert_same_as_gits_stash(&mut repo, &side, &ours);
}

/// New files staged there, more than one command line names, land staged
/// here.
#[tokio::test(flavor = "multi_thread")]
async fn new_files_past_one_command_line_land_staged() {
    let (mut repo, side) = two_trees();
    let names = repo.long_paths(200);
    for name in &names {
        write_in(&side, name, "new\n");
    }
    repo.git_in(&side, &["add", "--all"]);

    assert_eq!(apply_side(&repo, &side).await, (None, None));

    let here = repo.path.clone();
    let landed: Vec<String> = names.iter().map(|name| format!("A  {name}")).collect();
    assert_eq!(status_in(&mut repo, &here), landed.join("\n"));
}

/// Over a HEAD that moved on, as an apply of a stash from there would land:
/// both sides' changes in the file, the new file still added, the
/// untracked one untracked — and the worktree it came from as it was.
#[tokio::test(flavor = "multi_thread")]
async fn the_work_lands_over_a_head_that_moved_on() {
    let (mut repo, side) = two_trees();
    repo.commit_file("a.txt", "1 here\n2\n3\n4\n5\n", "c2");
    write_in(&side, "a.txt", "1\n2\n3\n4\n5 side\n");
    write_in(&side, "n.txt", "new\n");
    repo.git_in(&side, &["add", "n.txt"]);
    write_in(&side, "u.txt", "untracked\n");
    let there = status_in(&mut repo, &side);

    assert_eq!(apply_side(&repo, &side).await, (None, None));

    let here = repo.path.clone();
    // The first line's leading blank goes with `git_in`'s trim.
    assert_eq!(status_in(&mut repo, &here), "M a.txt\nA  n.txt\n?? u.txt");
    assert_eq!(read_in(&repo.path, "a.txt"), "1 here\n2\n3\n4\n5 side\n");
    assert_eq!(status_in(&mut repo, &side), there, "only read there");
    assert_eq!(repo.git(&["stash", "list"]), "", "no entry made");
}

/// Both changed the same line: the conflict is where the apply lands, as
/// an apply's is — not a refusal — and the untracked files come in with it.
#[tokio::test(flavor = "multi_thread")]
async fn a_conflict_is_a_landing() {
    let (mut repo, side) = two_trees();
    repo.commit_file("a.txt", "1\n2\n3 here\n4\n5\n", "c2");
    write_in(&side, "a.txt", "1\n2\n3 side\n4\n5\n");
    write_in(&side, "u.txt", "untracked\n");

    assert_eq!(apply_side(&repo, &side).await, (None, None));

    let here = repo.path.clone();
    assert_eq!(status_in(&mut repo, &here), "UU a.txt\n?? u.txt");
}

/// …and the same where a recorded resolution settles the conflict
/// (`rerere.autoupdate`): git stages it and leaves nothing unmerged, yet
/// answers 1 — a landing all the same, the untracked files after it.
#[tokio::test(flavor = "multi_thread")]
async fn a_conflict_a_recorded_resolution_settles_is_a_landing() {
    let (mut repo, side) = two_trees();
    repo.git(&["config", "rerere.enabled", "true"]);
    repo.git(&["config", "rerere.autoupdate", "true"]);
    repo.commit_file("a.txt", "1\n2\n3 here\n4\n5\n", "c2");
    // The resolution, recorded off the same conflict a merge makes.
    repo.git(&["switch", "-q", "-c", "theirs", "HEAD~1"]);
    repo.commit_file("a.txt", "1\n2\n3 side\n4\n5\n", "theirs");
    repo.git(&["switch", "-q", "main"]);
    repo.git_expect_failure(&["merge", "theirs"]);
    repo.write_file("a.txt", "1\n2\n3 resolved\n4\n5\n");
    repo.git(&["rerere"]);
    repo.git(&["merge", "--abort"]);
    repo.git(&["branch", "-q", "-D", "theirs"]);
    write_in(&side, "a.txt", "1\n2\n3 side\n4\n5\n");
    write_in(&side, "u.txt", "untracked\n");

    assert_eq!(apply_side(&repo, &side).await, (None, None));

    assert_eq!(read_in(&repo.path, "a.txt"), "1\n2\n3 resolved\n4\n5\n");
    assert_eq!(read_in(&repo.path, "u.txt"), "untracked\n");
}

/// A conflict standing in this worktree as the apply is pressed: turned
/// down before git runs — git's apply would turn it down outright, but only
/// while the conflict stands, and what it writes is read from a settled
/// index alone ([`ReportKind::CarriedOverConflicts`]). Nothing is written.
#[tokio::test(flavor = "multi_thread")]
async fn a_conflict_standing_here_turns_the_apply_down_before_git() {
    let (mut repo, side) = two_trees();
    write_in(&side, "b.txt", "side\n");
    repo.git_in(&side, &["add", "b.txt"]);
    write_in(&side, "u.txt", "untracked\n");
    repo.git(&["switch", "-c", "other"]);
    repo.commit_file("a.txt", "1\n2\n3 other\n4\n5\n", "o");
    repo.git(&["switch", "main"]);
    repo.commit_file("a.txt", "1\n2\n3 main\n4\n5\n", "m");
    repo.git_expect_failure(&["merge", "other"]);

    let (sink, session) = opened(&repo).await;
    let id = session
        .submit(ElsewhereWrite::ApplyCarried {
            there: side.to_string_lossy().into_owned(),
        })
        .map(|asked| asked.id)
        .expect("the apply is accepted");
    let (error, report) = answered(&sink, id).await;
    session.close_and_wait().await;

    assert!(error.is_some());
    assert_eq!(
        report.map(|r| r.kind),
        Some(ReportKind::CarriedOverConflicts)
    );
    let ran = sink.commands_since(0);
    assert!(
        !ran.iter().any(|line| line.starts_with("git stash apply")),
        "{ran:?}"
    );
    let here = repo.path.clone();
    assert_eq!(status_in(&mut repo, &here), "UU a.txt");
}

/// Another git holding the index's lock: the read of the index's tree the
/// landing is judged against meets it first, and nothing is applied — the
/// apply never runs. The report names the lock only where git did — its
/// lock error names the file on every release — (the lock file on disk is
/// no word of git's), else it is the plain refusal.
#[tokio::test(flavor = "multi_thread")]
async fn an_index_another_git_holds_is_reported_as_locked_where_git_says_so() {
    let (repo, side) = two_trees();
    write_in(&side, "a.txt", "1\n2\n3\n4\n5 side\n");
    let lock = repo.path.join(".git/index.lock");
    std::fs::write(&lock, "").expect("lock");

    let ((error, report), (end, said)) = apply_side_logged(&repo, &side, "git write-tree").await;
    std::fs::remove_file(&lock).expect("unlock");

    assert!(error.is_some());
    let named = said.contains(".lock': File exists");
    assert_eq!(
        report.map(|r| r.kind),
        Some(match named {
            true => ReportKind::CarriedLocked,
            false => ReportKind::CarriedRefused,
        }),
        "{said}"
    );
    if !said.is_empty() {
        assert!(
            a_failed_row(&end),
            "git's words are a failed row's: {end:?}"
        );
    }
    assert_eq!(read_in(&repo.path, "a.txt"), "1\n2\n3\n4\n5\n");
}

/// Another git takes the index's lock as the read of the index the landing
/// is judged against begins, and gives it back as that read ends: nothing
/// is applied, the lock named — where going on would have the apply, the
/// lock gone, land on a conflict and read it as a refusal, the conflict
/// standing behind a report that nothing went in.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lock_over_the_read_of_the_index_applies_nothing() {
    let (mut repo, side) = two_trees();
    repo.commit_file("a.txt", "1\n2\n3 here\n4\n5\n", "c2");
    write_in(&side, "a.txt", "1\n2\n3 side\n4\n5\n");
    write_in(&side, "u.txt", "untracked\n");
    let git_dir = repo.path.join(".git");

    let (sink, session) = opened(&repo).await;
    sink.lock_index_over(git_dir, &[("git write-tree", 1)]);
    let id = session
        .submit(ElsewhereWrite::ApplyCarried {
            there: side.to_string_lossy().into_owned(),
        })
        .map(|asked| asked.id)
        .expect("the apply is accepted");
    let (error, report) = answered(&sink, id).await;
    session.close_and_wait().await;

    assert!(
        error.is_some_and(|e| e.contains("index.lock")),
        "git's words"
    );
    assert_eq!(report.map(|r| r.kind), Some(ReportKind::CarriedLocked));
    let here = repo.path.clone();
    assert_eq!(status_in(&mut repo, &here), "", "nothing applied");
    assert_eq!(read_in(&repo.path, "a.txt"), "1\n2\n3 here\n4\n5\n");
}

/// Another git holds the index's lock over git's own apply: git turns it
/// down — it cannot refresh and write the index first — and nothing is
/// applied. The report names the lock where git did, else it says only
/// that git turned it down, its words being the log's
/// (`report::carried_refused` on which versions name it).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lock_over_gits_apply_is_reported_as_gits_refusal() {
    let (mut repo, side) = two_trees();
    write_in(&side, "a.txt", "1\n2\n3\n4\n5 side\n");
    let git_dir = repo.path.join(".git");

    let (sink, session) = opened(&repo).await;
    sink.lock_index_over(git_dir, &[("git stash apply", 1)]);
    let id = session
        .submit(ElsewhereWrite::ApplyCarried {
            there: side.to_string_lossy().into_owned(),
        })
        .map(|asked| asked.id)
        .expect("the apply is accepted");
    let (error, report) = answered(&sink, id).await;
    let lines = sink.commands_since(0);
    session.close_and_wait().await;

    let error = error.expect("turned down");
    // git's words, past a code that moves with the version ([`a_failed_row`]).
    let said = error
        .split_once(" exited with code ")
        .and_then(|(_, ended)| ended.split_once(": "))
        .map(|(_, said)| said)
        .expect("a code, then git's words");
    // What `relied_messages::INDEX_UNWRITTEN` names this test the witness
    // of; nothing at all is 2.43.0's and 2.43.1's answer.
    assert!(
        said.is_empty() || said.contains("could not write index"),
        "{error}"
    );
    let named = said.contains(".lock': File exists");
    assert_eq!(
        report.map(|r| r.kind),
        Some(match named {
            true => ReportKind::CarriedLocked,
            false => ReportKind::CarriedRefused,
        }),
        "{error}"
    );
    assert!(
        lines.iter().any(|line| line.starts_with("git stash apply")),
        "{lines:?}"
    );
    let here = repo.path.clone();
    assert_eq!(status_in(&mut repo, &here), "", "nothing applied");
    assert_eq!(read_in(&repo.path, "a.txt"), "1\n2\n3\n4\n5\n");
}

/// A file added there — staged — where this worktree ignores the name and
/// keeps a file of its own: git's merge would write over it. Turned down
/// with nothing written, as a file in the way of their untracked ones is.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_added_there_where_an_ignored_one_stands_here_turns_the_apply_down() {
    let (mut repo, side) = two_trees();
    repo.write_file(".git/info/exclude", "config\n");
    write_in(&side, "config", "theirs\n");
    repo.git_in(&side, &["add", "-f", "config"]);
    write_in(&repo.path, "config", "mine, ignored\n");

    let (error, report) = apply_side(&repo, &side).await;

    assert!(error.is_some());
    assert_eq!(
        report.map(|r| r.kind),
        Some(ReportKind::CarriedFileInTheWay)
    );
    assert_eq!(read_in(&repo.path, "config"), "mine, ignored\n");
    let here = repo.path.clone();
    assert_eq!(status_in(&mut repo, &here), "", "nothing applied");
}

/// A change there to a file deleted here, unstaged: git's merge would write
/// the file back over the deletion without a word. Turned down as work in
/// the way, the deletion as it was.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_there_to_a_file_deleted_here_turns_the_apply_down() {
    let (mut repo, side) = two_trees();
    write_in(&side, "a.txt", "1 side\n2\n3\n4\n5\n");
    std::fs::remove_file(repo.path.join("a.txt")).unwrap();

    let (error, report) = apply_side(&repo, &side).await;

    assert!(error.is_some());
    assert_eq!(report.map(|r| r.kind), Some(ReportKind::CarriedInTheWay));
    assert!(!repo.path.join("a.txt").exists(), "still deleted");
    let here = repo.path.clone();
    assert_eq!(status_in(&mut repo, &here), "D a.txt");
}

/// `old/a.txt` committed under both trees, `side` adding `old/x.txt` —
/// staged — and this tree moving `old` to `new` since: git's merge puts the
/// new file in the moved folder.
fn added_in_a_folder_moved_here() -> (TestRepo, PathBuf) {
    let (mut repo, side) = two_trees();
    repo.commit_file("old/a.txt", "a\n", "old");
    repo.git_in(&side, &["reset", "-q", "--hard", "main"]);
    write_in(&side, "old/x.txt", "theirs\n");
    repo.git_in(&side, &["add", "old/x.txt"]);
    repo.git(&["mv", "old", "new"]);
    repo.git(&["commit", "-q", "-m", "move old"]);
    (repo, side)
}

/// Their new file in a folder moved here: git writes it where its merge
/// puts it, conflicted as to where it goes, as its own apply does.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_added_there_in_a_folder_moved_here_lands_as_gits_conflict() {
    let (mut repo, side) = added_in_a_folder_moved_here();

    let (error, report) = apply_side(&repo, &side).await;

    assert_eq!((error, report), (None, None));
    assert_eq!(read_in(&repo.path, "new/x.txt"), "theirs\n");
    assert!(!repo.git(&["ls-files", "-u", "--", "new/x.txt"]).is_empty());
}

/// The same, where an ignore rule here covers `new/x.txt`: git's merge
/// would write over an ignored file there, so nothing is applied
/// ([`ReportKind::CarriedOverIgnored`]).
#[tokio::test(flavor = "multi_thread")]
async fn a_file_git_would_put_where_an_ignore_rule_covers_here_turns_the_apply_down() {
    let (mut repo, side) = added_in_a_folder_moved_here();
    repo.write_file(".git/info/exclude", "x.txt\n");
    write_in(&repo.path, "new/x.txt", "mine, ignored\n");

    let (error, report) = apply_side(&repo, &side).await;

    assert!(error.is_some());
    assert_eq!(report.map(|r| r.kind), Some(ReportKind::CarriedOverIgnored));
    assert_eq!(read_in(&repo.path, "new/x.txt"), "mine, ignored\n");
    let here = repo.path.clone();
    assert_eq!(status_in(&mut repo, &here), "", "nothing applied");
}

/// `stash.index` (git 2.55) would apply what was staged there as staged
/// here; the apply lands it unstaged, as every apply here does.
#[tokio::test(flavor = "multi_thread")]
async fn what_was_staged_there_lands_unstaged_whatever_stash_index_says() {
    let (mut repo, side) = two_trees();
    write_in(&side, "a.txt", "1 staged\n2\n3\n4\n5\n");
    repo.git_in(&side, &["add", "a.txt"]);
    repo.git(&["config", "stash.index", "true"]);

    assert_eq!(apply_side(&repo, &side).await, (None, None));

    let here = repo.path.clone();
    // The first line's leading blank goes with `git_in`'s trim.
    assert_eq!(status_in(&mut repo, &here), "M a.txt");
    assert_eq!(repo.git(&["diff", "--cached", "--name-only"]), "");
}

/// A file changed here that the work changes too: git turns the apply
/// down and writes nothing — not even the untracked files it brings,
/// which git's own apply puts in after turning the rest down — and what is
/// said is a report, about that worktree, for the screen to word.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_here_in_the_way_is_reported_and_nothing_is_written() {
    let (mut repo, side) = two_trees();
    write_in(&side, "a.txt", "1\n2\n3\n4\n5 side\n");
    write_in(&side, "u.txt", "untracked\n");
    repo.write_file("a.txt", "1 here\n2\n3\n4\n5\n");

    let ((error, report), (end, said)) = apply_side_logged(&repo, &side, "git stash apply").await;

    assert!(error.is_some_and(|e| e.contains("would be overwritten")));
    assert!(a_failed_row(&end), "a refusal is a failed row: {end:?}");
    assert!(said.contains("would be overwritten"), "{said}");
    let report = report.expect("a report");
    assert_eq!(report.kind, ReportKind::CarriedInTheWay);
    assert_eq!(report.name, "side");
    assert!(report.fact.is_empty(), "the screen writes the reason");
    let here = repo.path.clone();
    assert_eq!(status_in(&mut repo, &here), "M a.txt");
    assert_eq!(read_in(&repo.path, "a.txt"), "1 here\n2\n3\n4\n5\n");
}

/// git applies the tracked changes before it finds a file standing where
/// an untracked one goes, and leaves them applied
/// (`git_leaves_the_tracked_half_applied`) — so that is refused here before
/// git runs, with nothing written.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_where_its_untracked_one_goes_is_refused_before_git() {
    let (mut repo, side) = two_trees();
    write_in(&side, "a.txt", "1\n2\n3\n4\n5 side\n");
    write_in(&side, "u.txt", "theirs\n");
    repo.write_file("u.txt", "mine\n");

    let (error, report) = apply_side(&repo, &side).await;

    assert!(error.is_some_and(|e| e.contains("u.txt")));
    assert_eq!(
        report.map(|r| r.kind),
        Some(ReportKind::CarriedFileInTheWay)
    );
    let here = repo.path.clone();
    assert_eq!(status_in(&mut repo, &here), "?? u.txt");
    assert_eq!(read_in(&repo.path, "a.txt"), "1\n2\n3\n4\n5\n");
    assert_eq!(read_in(&repo.path, "u.txt"), "mine\n");
}

/// A conflict standing there: there is no telling which side of it to
/// bring, so nothing is read or written.
#[tokio::test(flavor = "multi_thread")]
async fn a_conflict_there_is_refused_before_anything_is_read() {
    let (mut repo, side) = two_trees();
    repo.git_in(&side, &["switch", "-c", "other"]);
    write_in(&side, "a.txt", "1\n2\n3 other\n4\n5\n");
    repo.git_in(&side, &["commit", "-am", "o"]);
    repo.git_in(&side, &["switch", "side"]);
    write_in(&side, "a.txt", "1\n2\n3 side\n4\n5\n");
    repo.git_in(&side, &["commit", "-am", "s"]);
    let merged = repo.git_attempt(&side, &["merge", "other"]);
    assert!(!merged.status.success(), "the merge stops on the conflict");

    let (_, report) = apply_side(&repo, &side).await;

    assert_eq!(report.map(|r| r.kind), Some(ReportKind::CarriedUnread));
    let here = repo.path.clone();
    assert_eq!(status_in(&mut repo, &here), "");
}

/// Opens a session on `path` that tells `sink`, waiting for its `Opened` —
/// the `count`th the sink has heard, since two sessions share it.
async fn open_on(sink: &Arc<CaptureSink>, path: &Path, count: usize) -> TestSession {
    let session = RepoSession::open(
        crate::support::exec::isolated(),
        tokio::runtime::Handle::current(),
        whatever_at(path),
        sink.clone(),
        None,
        RuleBook::default(),
    );
    sink.wait_for("Opened", |evs| {
        (evs.iter()
            .filter(|e| matches!(e, SessionEvent::Opened { .. }))
            .count()
            >= count)
            .then_some(())
    })
    .await;
    TestSession::new(session)
}

/// A tab open on the worktree the work comes from has a commit running
/// there: the apply waits for it rather than read that tree half-written.
/// Both sessions tell one sink, so the order the two writes started and
/// ended in is the order heard; and what lands here witnesses it too —
/// read under the commit, the staged file it was taking would have come
/// across as work.
#[tokio::test(flavor = "multi_thread")]
async fn a_write_accepted_there_first_is_done_before_the_work_is_read() {
    let (mut repo, side) = two_trees();
    write_in(&side, "a.txt", "1\n2\n3\n4\n5 side\n");
    repo.git_in(&side, &["add", "a.txt"]);
    write_in(&side, "extra.txt", "e\n");
    let release = repo.path.with_file_name("hook-release");
    repo.write_hook("pre-commit", &barrier_hook(&release));
    let sink = CaptureSink::new();
    let there = open_on(&sink, &side, 1).await;
    let commit = there
        .submit(TreeWrite::Commit {
            head: crate::support::seen::head(&there),
            stop: platitude_core::integrate::StopSeen::default(),
            message: "held by the hook".into(),
            options: CommitOptions::default(),
        })
        .map(|asked| asked.id)
        .expect("the commit is accepted");
    sink.wait_for("the commit reached git", |evs| {
        evs.iter()
            .any(|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == commit))
            .then_some(())
    })
    .await;

    let here = open_on(&sink, &repo.path, 2).await;
    // As the row hands it over: git's spelling, the one the listing prints
    // and the session there was opened on — not the temp folder's, which
    // Windows may hand out in its short form.
    let there_path = repo.git_in(&side, &["rev-parse", "--show-toplevel"]);
    let apply = here
        .submit(ElsewhereWrite::ApplyCarried { there: there_path })
        .map(|asked| asked.id)
        .expect("the apply is accepted");
    std::fs::write(&release, b"go").expect("release the hook");

    assert_eq!(write_answer(&sink, commit).await, None);
    assert_eq!(answered(&sink, apply).await, (None, None));
    // Read with the lock let go before asserting: a panic under it poisons
    // the sink for the sessions still telling it.
    let (committed, applying) = {
        let heard = sink.events.lock().unwrap();
        let at = |wanted: &dyn Fn(&SessionEvent) -> bool| heard.iter().position(wanted);
        (
            at(&|e| matches!(e, SessionEvent::WriteFinished { id, .. } if *id == commit)),
            at(&|e| matches!(e, SessionEvent::WriteStarted { id, .. } if *id == apply)),
        )
    };
    assert!(
        committed.is_some() && committed < applying,
        "the apply started once the commit ended: {committed:?} / {applying:?}"
    );
    assert_eq!(
        read_in(&repo.path, "a.txt"),
        "1\n2\n3\n4\n5\n",
        "the commit went first, so nothing of a.txt was left to bring"
    );
    assert_eq!(read_in(&repo.path, "extra.txt"), "e\n");
    there.close_and_wait().await;
    here.close_and_wait().await;
}

/// What git itself does behind the fixed command lines the tests above
/// pass — left to the full gate (rules-refs/core.md `periodic`).
mod periodic {
    use super::*;

    /// Why the untracked files are looked at before git runs: `git stash
    /// apply` puts the tracked changes in first, then refuses the untracked
    /// file in the way and leaves the rest applied — exit 1 up to 2.55, 128
    /// from 2.56 ([`a_failed_row`]'s reason).
    #[test]
    #[ignore = "what git's stash apply leaves applied before an untracked file in the way: not worth the pre-merge run"]
    fn git_leaves_the_tracked_half_applied() {
        let (mut repo, side) = two_trees();
        write_in(&side, "a.txt", "1\n2\n3\n4\n5 side\n");
        write_in(&side, "u.txt", "theirs\n");
        repo.git_in(&side, &["stash", "push", "-u"]);
        let stash = repo.git_in(&side, &["rev-parse", "stash@{0}"]);
        repo.write_file("u.txt", "mine\n");

        let here = repo.path.clone();
        let out = repo.git_attempt(&here, &["stash", "apply", &stash]);

        assert!(!out.status.success(), "{:?}", out.status);
        assert!(String::from_utf8_lossy(&out.stderr).contains("could not restore untracked files"));
        assert_eq!(read_in(&repo.path, "a.txt"), "1\n2\n3\n4\n5 side\n");
    }
}
