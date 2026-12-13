//! An entry's apply and pop with another git acting on the tree as it
//! runs: a lock taken, a stage made or settled, a file made, each at the
//! start or end of one of the apply's commands.

use super::pressing::{
    deleted_and_ignored_since, holding_untracked, listed, pressed, pressed_with, read, state,
};
use crate::support::TestRepo;
use platitude_core::report::ReportKind;

/// Another git holding the index's lock: the read of the index the apply
/// is judged against meets it first, and nothing is applied — git's apply
/// never runs —, turned down in git's own words.
#[tokio::test(flavor = "multi_thread")]
async fn an_index_another_git_holds_turns_the_apply_down_in_gits_words() {
    for pop in [false, true] {
        let mut repo = holding_untracked();
        let lock = repo.path.join(".git/index.lock");
        std::fs::write(&lock, "").expect("lock");

        let answer = pressed(&mut repo, pop).await;
        std::fs::remove_file(&lock).expect("unlock");

        assert!(
            !answer.ran("stash apply"),
            "pop {pop}: {:?}",
            answer.commands
        );
        assert!(
            answer
                .error
                .as_ref()
                .is_some_and(|e| e.contains("index.lock")),
            "pop {pop}"
        );
        assert_eq!(read(&repo, "a.txt").as_deref(), Some("base\n"), "pop {pop}");
        assert_eq!(read(&repo, "u.txt"), None, "pop {pop}");
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// `a.txt` of seven lines committed, an entry changing its first, and
/// unstaged work here on the line `mine` — the first conflicts, the last
/// merges cleanly — staged around the apply.
fn work_under(line: usize) -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n2\n3\n4\n5\n6\n7\n", "root");
    repo.write_file("a.txt", "1 stashed\n2\n3\n4\n5\n6\n7\n");
    repo.git(&["stash", "push", "-q"]);
    let mut lines: Vec<String> = (1..=7).map(|n| n.to_string()).collect();
    lines[line - 1] = format!("{line} mine");
    repo.write_file("a.txt", &format!("{}\n", lines.join("\n")));
    repo
}

/// Another git takes the index's lock as the first read of it begins and
/// gives it back as that read ends: what the entry adds over an ignored
/// file, and whether it conflicts, cannot be read, so nothing is applied —
/// the ignored file as it stood, the entry kept — where going on would
/// have git's apply, the lock gone, write over it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lock_over_the_first_read_of_the_index_applies_nothing() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "base\n", "root");
        repo.write_file("a.txt", "stashed\n");
        repo.write_file("n.txt", "from the stash\n");
        repo.git(&["add", "-A"]);
        repo.git(&["stash", "push", "-q"]);
        repo.write_file(".git/info/exclude", "n.txt\n");
        repo.write_file("n.txt", "mine, ignored\n");
        let before = state(&mut repo);
        let git_dir = repo.path.join(".git");

        let answer = pressed_with(&mut repo, pop, |sink| {
            sink.lock_index_over(git_dir, &[("git write-tree", 1)]);
        })
        .await;

        assert!(
            answer
                .error
                .as_ref()
                .is_some_and(|e| e.contains("index.lock")),
            "pop {pop}: git's words"
        );
        assert!(
            !answer.ran("stash apply"),
            "pop {pop}: {:?}",
            answer.commands
        );
        assert_eq!(
            read(&repo, "n.txt").as_deref(),
            Some("mine, ignored\n"),
            "pop {pop}"
        );
        assert_eq!(state(&mut repo), before, "pop {pop}: nothing written");
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// The lock taken over the read of the index once the work was staged for
/// the apply: the apply runs only on the index its reads were of, and that
/// cannot be read now, so the stage is taken back and nothing is applied.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lock_over_the_read_after_the_stage_takes_it_back_and_applies_nothing() {
    for pop in [false, true] {
        let mut repo = work_under(7);
        let before = state(&mut repo);
        let mine = read(&repo, "a.txt");
        let git_dir = repo.path.join(".git");

        let answer = pressed_with(&mut repo, pop, |sink| {
            sink.lock_index_over(git_dir, &[("git write-tree", 2)]);
        })
        .await;

        assert!(
            answer
                .error
                .as_ref()
                .is_some_and(|e| e.contains("index.lock")),
            "pop {pop}: git's words"
        );
        assert!(
            !answer.ran("stash apply"),
            "pop {pop}: {:?}",
            answer.commands
        );
        assert_eq!(read(&repo, "a.txt"), mine, "pop {pop}: the work alone");
        assert_eq!(state(&mut repo), before, "pop {pop}: unstaged again");
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// The lock over that read, and again over the write that takes the stage
/// back: nothing applied, the work left staged — told, with the files
/// ([`ReportKind::StashStagedUnapplied`]), the entry kept.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stage_git_will_not_take_back_before_the_apply_is_told() {
    for pop in [false, true] {
        let mut repo = work_under(7);
        let mine = read(&repo, "a.txt");
        let git_dir = repo.path.join(".git");

        let answer = pressed_with(&mut repo, pop, |sink| {
            sink.lock_index_over(git_dir, &[("git write-tree", 2), ("git update-index", 1)]);
        })
        .await;

        let report = answer.report.as_ref().map(|r| (r.kind, r.files.clone()));
        assert_eq!(
            report,
            Some((ReportKind::StashStagedUnapplied, vec!["a.txt".to_string()])),
            "pop {pop}"
        );
        assert!(
            !answer.ran("stash apply"),
            "pop {pop}: {:?}",
            answer.commands
        );
        assert_eq!(read(&repo, "a.txt"), mine, "pop {pop}: the work alone");
        assert_eq!(
            repo.git(&["status", "--porcelain=v1"]),
            "M  a.txt",
            "pop {pop}: staged"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// The lock over the write that takes the stage back once the entry landed
/// cleanly: the entry's
/// change and the work are both in the file, the work left staged and the
/// entry's change unstaged over it, as git's apply leaves the index — told
/// ([`ReportKind::StashLeftStaged`]), and a pop keeps the entry.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stage_git_will_not_take_back_after_a_landing_keeps_the_entry_and_is_told() {
    for pop in [false, true] {
        let mut repo = work_under(7);
        let git_dir = repo.path.join(".git");

        let answer = pressed_with(&mut repo, pop, |sink| {
            sink.lock_index_over(git_dir, &[("git update-index", 2)]);
        })
        .await;

        assert_eq!(answer.error, None, "pop {pop}: it landed");
        assert_eq!(
            answer.told(),
            Some((ReportKind::StashLeftStaged, vec!["a.txt".to_string()])),
            "pop {pop}"
        );
        assert_eq!(
            read(&repo, "a.txt").as_deref(),
            Some("1 stashed\n2\n3\n4\n5\n6\n7 mine\n"),
            "pop {pop}"
        );
        assert_eq!(
            repo.git(&["show", ":a.txt"]),
            "1\n2\n3\n4\n5\n6\n7 mine",
            "pop {pop}: the work staged"
        );
        assert_eq!(
            repo.git(&["status", "--porcelain=v1"]),
            "MM a.txt",
            "pop {pop}"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}: kept");
    }
}

/// A file made at an untracked file's path after its place was read, once
/// the tracked part has gone in — a clean filter `hash-object` runs over a
/// file of the same content stands in for another program: the untracked
/// files are turned down, the entry stays — a pop's too — and the report
/// says the entry went in only part of the way.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_made_after_the_read_leaves_the_entry_half_applied_and_says_so() {
    for pop in [false, true] {
        let mut repo = holding_untracked();
        repo.git(&["stash", "drop", "-q"]);
        repo.write_file("a.txt", "stashed\n");
        repo.write_file("u.txt", "from the stash\n");
        repo.write_file("same.txt", "same\n");
        repo.git(&["stash", "push", "--include-untracked"]);
        repo.write_file("same.txt", "same\n");
        repo.write_file(".git/info/attributes", "same.txt filter=meanwhile\n");
        repo.git(&[
            "config",
            "filter.meanwhile.clean",
            "printf 'made meanwhile\\n' > u.txt; cat",
        ]);

        let answer = pressed(&mut repo, pop).await;

        assert!(answer.ran("checkout-index"), "pop {pop}");
        let report = answer.report.map(|r| r.kind);
        assert_eq!(report, Some(ReportKind::StashHalfApplied), "pop {pop}");
        assert_eq!(
            read(&repo, "a.txt").as_deref(),
            Some("stashed\n"),
            "pop {pop}"
        );
        assert_eq!(
            read(&repo, "u.txt").as_deref(),
            Some("made meanwhile\n"),
            "pop {pop}: nothing written over it"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// A build makes an ignored `f` as git's apply is asked for, where nothing
/// stood when the apply was read: the change to `f` never goes through
/// git's merge, which would write over it, and is left out where the file
/// now stands, told; the rest lands and the entry keeps `f`.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_made_where_the_change_to_a_file_deleted_here_goes_is_not_written_over() {
    for pop in [false, true] {
        let mut repo = deleted_and_ignored_since();
        let made = repo.path.join("f");

        let answer = pressed_with(&mut repo, pop, |sink| {
            sink.around_write_command(
                &["git stash apply"],
                move || std::fs::write(made, "made by a build\n").unwrap(),
                || {},
            );
        })
        .await;

        assert_eq!(answer.error, None, "pop {pop}");
        assert_eq!(
            answer.told(),
            Some((ReportKind::StashLeftOut, vec!["f".to_string()])),
            "pop {pop}"
        );
        assert_eq!(
            read(&repo, "f").as_deref(),
            Some("made by a build\n"),
            "pop {pop}"
        );
        assert_eq!(
            read(&repo, "b.txt").as_deref(),
            Some("b stashed\n"),
            "pop {pop}"
        );
        assert_eq!(repo.git(&["ls-files", "-u"]), "", "pop {pop}");
        assert_eq!(listed(&mut repo), 1, "pop {pop}: the entry keeps f");
    }
}

/// Unmerged paths here as the apply is pressed, settled by another git
/// once the apply has read the status: turned down on what it read, before
/// git's apply runs — which would run over the settled index with no read
/// of what it writes, an entry's new file over an ignored one among it.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unmerged_paths_at_the_press_turn_the_apply_down_whatever_settles_them_after() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "base\n", "root");
        repo.write_file("config", "from the stash\n");
        repo.git(&["add", "config"]);
        repo.git(&["stash", "push", "-q"]);
        repo.git(&["switch", "-q", "-c", "other"]);
        repo.commit_file("a.txt", "theirs\n", "theirs");
        repo.git(&["switch", "-q", "main"]);
        repo.commit_file("a.txt", "ours\n", "ours");
        repo.write_file(".git/info/exclude", "config\n");
        repo.write_file("config", "mine, ignored\n");
        repo.git_expect_failure(&["merge", "other"]);
        let dir = repo.path.clone();

        let answer = pressed_with(&mut repo, pop, |sink| {
            sink.around_write_command(
                &["git status"],
                || {},
                move || {
                    crate::support::exec::beside(&dir, &["add", "a.txt"]);
                },
            );
        })
        .await;

        let report = answer.report.as_ref().map(|r| (r.kind, r.files.clone()));
        assert_eq!(
            report,
            Some((ReportKind::StashOverConflicts, vec!["a.txt".to_string()])),
            "pop {pop}"
        );
        assert!(
            !answer.ran("stash apply"),
            "pop {pop}: {:?}",
            answer.commands
        );
        assert_eq!(
            read(&repo, "config").as_deref(),
            Some("mine, ignored\n"),
            "pop {pop}"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// Another git holds the index's lock as the apply stages its work, and
/// stages `a.txt` itself once ours is turned down: the apply took no stage,
/// so it takes nothing back, and the other git's stays.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stage_another_git_makes_after_ours_is_turned_down_stays() {
    for pop in [false, true] {
        let mut repo = work_under(7);
        let dir = repo.path.clone();
        let lock = repo.path.join(".git/index.lock");
        let taken = lock.clone();

        let answer = pressed_with(&mut repo, pop, |sink| {
            sink.around_write_command(
                &["git add", "git update-index"],
                move || {
                    std::fs::write(&taken, "").unwrap();
                },
                move || {
                    std::fs::remove_file(&lock).unwrap();
                    crate::support::exec::beside(&dir, &["add", "a.txt"]);
                },
            );
        })
        .await;

        assert!(
            answer
                .error
                .as_ref()
                .is_some_and(|e| e.contains("index.lock")),
            "pop {pop}: {:?}",
            answer.error
        );
        assert!(
            !answer.ran("stash apply"),
            "pop {pop}: {:?}",
            answer.commands
        );
        assert_eq!(
            repo.git(&["show", ":a.txt"]),
            "1\n2\n3\n4\n5\n6\n7 mine",
            "pop {pop}: the other git's stage"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// Another git stages other content for `a.txt` the moment the apply's own
/// stage of it is done: the index is not what the apply read, so nothing is
/// applied, and the stage the apply takes back is its own alone — the other
/// git's stays ([`ReportKind::StashIndexChanged`]).
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stage_another_git_makes_over_ours_stays() {
    for pop in [false, true] {
        let mut repo = work_under(7);
        repo.write_file(".git/other-blob", "staged by another git\n");
        let blob = repo.git(&["hash-object", "-w", ".git/other-blob"]);
        let dir = repo.path.clone();
        let info = format!("100644,{blob},a.txt");

        let answer = pressed_with(&mut repo, pop, |sink| {
            sink.around_write_command(
                &["git add", "git update-index"],
                || {},
                move || {
                    crate::support::exec::beside(&dir, &["update-index", "--cacheinfo", &info]);
                },
            );
        })
        .await;

        assert_eq!(
            answer.report.as_ref().map(|r| r.kind),
            Some(ReportKind::StashIndexChanged),
            "pop {pop}: {:?}",
            answer.error
        );
        assert!(
            !answer.ran("stash apply"),
            "pop {pop}: {:?}",
            answer.commands
        );
        assert_eq!(
            repo.git(&["show", ":a.txt"]),
            "staged by another git",
            "pop {pop}: the other git's stage"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// git writes the entry's renamed file itself — its merge carries a change
/// made since — and another git stages other content for it the moment
/// git's apply is done: the file is taken out of the index only where its
/// entry is still the one git's apply left, so the other git's stays.
// `worker_threads = 2`: the hook parks a worker (`CaptureSink::hook_once`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_file_another_git_stages_after_gits_apply_stays_staged() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "1\n2\n3\n4\n5\n6\n7\n8\n", "root");
        repo.git(&["mv", "a.txt", "b.txt"]);
        repo.git(&["stash", "push", "-q"]);
        repo.commit_file("a.txt", "1 here\n2\n3\n4\n5\n6\n7\n8\n", "change");
        repo.write_file(".git/other-blob", "staged by another git\n");
        let blob = repo.git(&["hash-object", "-w", ".git/other-blob"]);
        let dir = repo.path.clone();
        let info = format!("100644,{blob},b.txt");

        let answer = pressed_with(&mut repo, pop, |sink| {
            sink.around_write_command(
                &["git stash apply"],
                || {},
                move || {
                    crate::support::exec::beside(&dir, &["update-index", "--cacheinfo", &info]);
                },
            );
        })
        .await;

        assert_eq!(answer.error, None, "pop {pop}");
        assert_eq!(
            repo.git(&["show", ":b.txt"]),
            "staged by another git",
            "pop {pop}: the other git's stage"
        );
    }
}
