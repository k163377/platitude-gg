//! What an entry's apply and pop write, and what they turn down before
//! writing — read off a tree that stays still.

use super::pressing::{deleted_and_ignored_since, holding_untracked, listed, pressed, read, state};
use crate::support::TestRepo;
use platitude_core::report::ReportKind;

/// Work on a file the entry changes, staged in part — on other lines than
/// the entry's, so no conflict turns it down first: no staging it around
/// the apply without losing what the index holds, so git turns the tracked
/// part down — and with the untracked files apart nothing of the entry is
/// written, where git's own apply would write `u.txt` all the same
/// (`periodic::git_writes_the_untracked_files_of_an_apply_it_turned_down`).
/// The file is named off the status, the index left as it was.
#[tokio::test(flavor = "multi_thread")]
async fn work_staged_in_part_turns_the_apply_down_and_writes_none_of_the_entry() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "1\n2\n3\n4\n5\n6\n7\n", "root");
        repo.write_file("a.txt", "1 stashed\n2\n3\n4\n5\n6\n7\n");
        repo.write_file("u.txt", "from the stash\n");
        repo.git(&["stash", "push", "--include-untracked", "-m", "held"]);
        repo.write_file("a.txt", "1\n2\n3\n4\n5\n6\n7 staged\n");
        repo.git(&["add", "a.txt"]);
        repo.write_file("a.txt", "1\n2\n3\n4\n5\n6\n7 staged, then more\n");
        let before = state(&mut repo);

        let answer = pressed(&mut repo, pop).await;

        assert!(
            answer
                .error
                .is_some_and(|e| e.contains("would be overwritten")),
            "pop {pop}: git's reason"
        );
        let report = answer.report.expect("a report");
        assert_eq!(report.kind, ReportKind::StashWorkInTheWay, "pop {pop}");
        assert_eq!(report.files, ["a.txt"], "pop {pop}");
        assert_eq!(state(&mut repo), before, "pop {pop}: nothing written");
        assert_eq!(read(&repo, "u.txt"), None, "pop {pop}: no untracked file");
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// A file added with intent anywhere (`git add -N`): git turns any apply
/// down over it (`merge-ort-wrappers.c` `unclean`), naming it on one line
/// with the others, joined by spaces a name may hold. It is not staged
/// around the apply — its mark would not come back — and the files named
/// are the status's, each whole.
#[tokio::test(flavor = "multi_thread")]
async fn files_added_with_intent_turn_the_apply_down_each_named() {
    for pop in [false, true] {
        let mut repo = holding_untracked();
        repo.write_file("my notes.txt", "notes\n");
        repo.write_file("plan.txt", "plan\n");
        repo.git(&["add", "-N", "my notes.txt", "plan.txt"]);
        let before = state(&mut repo);

        let answer = pressed(&mut repo, pop).await;

        let report = answer.report.expect("a report");
        assert_eq!(report.kind, ReportKind::StashWorkInTheWay, "pop {pop}");
        assert_eq!(report.files, ["my notes.txt", "plan.txt"], "pop {pop}");
        assert_eq!(state(&mut repo), before, "pop {pop}: the marks kept");
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// The files an entry adds — staged when it was made, or untracked ones the
/// push added — go in untracked, as its untracked files do: and where one
/// finds a file standing, ignored or not, it is left out and the rest
/// lands, told. git's own apply would turn the whole entry down over the
/// one, and write over the other
/// (`stash_integration::an_entrys_added_file_meets_what_stands_at_its_path`).
#[tokio::test(flavor = "multi_thread")]
async fn the_files_an_entry_adds_go_in_untracked_and_are_left_out_where_one_stands() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "base\n", "root");
        repo.write_file("a.txt", "stashed\n");
        for name in ["free.txt", "m.txt", "n.txt"] {
            repo.write_file(name, "from the stash\n");
        }
        repo.git(&["add", "-A"]);
        repo.git(&["stash", "push", "-m", "adds three"]);
        repo.write_file(".git/info/exclude", "m.txt\n");
        repo.write_file("m.txt", "mine, ignored\n");
        repo.write_file("n.txt", "mine\n");

        let answer = pressed(&mut repo, pop).await;

        assert_eq!(answer.error, None, "pop {pop}: it landed");
        assert_eq!(
            answer.told(),
            Some((
                ReportKind::StashLeftOut,
                vec!["m.txt".to_string(), "n.txt".to_string()]
            )),
            "pop {pop}"
        );
        assert_eq!(
            read(&repo, "m.txt").as_deref(),
            Some("mine, ignored\n"),
            "pop {pop}"
        );
        assert_eq!(read(&repo, "n.txt").as_deref(), Some("mine\n"), "pop {pop}");
        assert_eq!(
            read(&repo, "free.txt").as_deref(),
            Some("from the stash\n"),
            "pop {pop}"
        );
        assert_eq!(
            repo.git(&["diff", "--cached", "--name-only"]),
            "",
            "pop {pop}"
        );
        assert_eq!(
            repo.git(&["ls-files", "--others", "--exclude-standard"]),
            "free.txt\nn.txt",
            "pop {pop}: untracked"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}: the entry still holds two");
    }
}

/// A file the entry adds where the index here holds one is git's to merge:
/// two adds of one path, conflicted where they differ.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_the_entry_adds_over_one_the_index_holds_is_merged() {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "base\n", "root");
    repo.write_file("n.txt", "from the stash\n");
    repo.git(&["add", "n.txt"]);
    repo.git(&["stash", "push", "-m", "adds n.txt"]);
    repo.commit_file("n.txt", "committed since\n", "adds n.txt too");

    let answer = pressed(&mut repo, false).await;

    assert_eq!((answer.error, answer.told), (None, None));
    assert!(
        repo.git(&["status", "--porcelain=v2"]).contains("u AA"),
        "both added"
    );
}

/// A file of other content where one of its untracked files goes: left as
/// it is, and the rest lands — the tracked part, the other untracked files.
/// Told, the entry kept for the file it still holds, a pop's too; git's own
/// apply would turn every untracked file down after putting the tracked
/// part in (`periodic::git_leaves_the_tracked_part_in_before_an_untracked_file_in_the_way`).
#[tokio::test(flavor = "multi_thread")]
async fn a_file_where_an_untracked_one_goes_is_left_out_and_the_rest_lands() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "base\n", "root");
        repo.write_file("a.txt", "stashed\n");
        repo.write_file("u.txt", "from the stash\n");
        repo.write_file("v.txt", "also from the stash\n");
        repo.git(&["stash", "push", "--include-untracked"]);
        repo.write_file("u.txt", "mine\n");

        let answer = pressed(&mut repo, pop).await;

        assert_eq!(answer.error, None, "pop {pop}: it landed");
        assert_eq!(
            answer.told(),
            Some((ReportKind::StashLeftOut, vec!["u.txt".to_string()])),
            "pop {pop}"
        );
        assert_eq!(read(&repo, "u.txt").as_deref(), Some("mine\n"), "pop {pop}");
        assert_eq!(
            read(&repo, "v.txt").as_deref(),
            Some("also from the stash\n"),
            "pop {pop}"
        );
        assert_eq!(
            read(&repo, "a.txt").as_deref(),
            Some("stashed\n"),
            "pop {pop}"
        );
        assert_eq!(
            listed(&mut repo),
            1,
            "pop {pop}: the entry still holds u.txt"
        );
    }
}

/// A file of the same content where one of its untracked files goes: in
/// place already — nothing written over it, nothing told, and a pop takes
/// the entry.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_of_the_same_content_is_in_place_already() {
    for pop in [false, true] {
        let mut repo = holding_untracked();
        repo.write_file("u.txt", "from the stash\n");

        let answer = pressed(&mut repo, pop).await;

        assert_eq!((answer.error, answer.told), (None, None), "pop {pop}");
        assert_eq!(
            read(&repo, "a.txt").as_deref(),
            Some("stashed\n"),
            "pop {pop}"
        );
        assert_eq!(listed(&mut repo), usize::from(!pop), "pop {pop}");
    }
}

/// Work the user's own `git add` turns down — under `core.safecrlf=true`,
/// a file of mixed line endings `core.autocrlf` would make one —: the apply
/// stages it around itself only as that add would, so it is turned down
/// with nothing written.
#[tokio::test(flavor = "multi_thread")]
async fn work_the_users_add_turns_down_is_not_staged_for_the_apply() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.git(&["config", "core.autocrlf", "true"]);
        repo.commit_file("a.txt", "1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7\r\n", "root");
        repo.write_file("a.txt", "1 stashed\r\n2\r\n3\r\n4\r\n5\r\n6\r\n7\r\n");
        repo.git(&["stash", "push", "-q"]);
        repo.git(&["config", "core.safecrlf", "true"]);
        let mine = "1\r\n2\n3\n4\n5\n6\n7 mine\n";
        repo.write_file("a.txt", mine);
        let before = state(&mut repo);

        let answer = pressed(&mut repo, pop).await;

        assert!(answer.error.is_some(), "pop {pop}");
        assert!(
            !answer.ran("stash apply"),
            "pop {pop}: {:?}",
            answer.commands
        );
        assert_eq!(state(&mut repo), before, "pop {pop}: nothing written");
        assert_eq!(read(&repo, "a.txt").as_deref(), Some(mine), "pop {pop}");
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// An entry holding a rename — `a.txt` moved to `b.txt` — of a file a commit
/// since changed: git's merge writes `b.txt` with both, which is no file the
/// entry holds, so it cannot go in apart; nothing stands there and no ignore
/// rule covers it, so git writes it, and it lands as the entry's other new
/// files do — untracked —, `a.txt` gone.
#[tokio::test(flavor = "multi_thread")]
async fn a_rename_in_the_entry_of_a_file_changed_since_lands_as_gits_apply() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "1\n2\n3\n4\n5\n6\n7\n8\n", "root");
        repo.git(&["mv", "a.txt", "b.txt"]);
        repo.git(&["stash", "push", "-q"]);
        repo.commit_file("a.txt", "1 here\n2\n3\n4\n5\n6\n7\n8\n", "change");

        let answer = pressed(&mut repo, pop).await;

        assert_eq!((answer.error, answer.told), (None, None), "pop {pop}");
        assert_eq!(
            read(&repo, "b.txt").as_deref(),
            Some("1 here\n2\n3\n4\n5\n6\n7\n8\n"),
            "pop {pop}"
        );
        assert_eq!(read(&repo, "a.txt"), None, "pop {pop}");
        assert_eq!(
            repo.git(&["diff", "--cached", "--name-only"]),
            "",
            "pop {pop}: nothing staged"
        );
        assert_eq!(
            repo.git(&["diff", "--name-status"]),
            "D\ta.txt",
            "pop {pop}"
        );
        assert_eq!(
            repo.git(&["ls-files", "--others"]),
            "b.txt",
            "pop {pop}: untracked"
        );
        assert_eq!(listed(&mut repo), usize::from(!pop), "pop {pop}");
    }
}

/// `old/a.txt` committed, an entry adding `old/x.txt`, and a commit since
/// moving `old` to `new`: git's merge puts the new file in the moved folder,
/// `new/x.txt`, conflicted as to where it goes (`CONFLICT (file location)`).
fn folder_moved_since() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("old/a.txt", "a\n", "root");
    repo.write_file("old/x.txt", "from the stash\n");
    repo.git(&["add", "old/x.txt"]);
    repo.git(&["stash", "push", "-q"]);
    repo.git(&["mv", "old", "new"]);
    repo.git(&["commit", "-q", "-m", "move old"]);
    repo
}

/// The entry's new file in a folder moved since: git writes it where its
/// merge puts it, in the moved folder, and leaves it conflicted there, as
/// its own apply does; a pop keeps the entry and tells it.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_the_entry_adds_in_a_folder_moved_since_lands_as_gits_conflict() {
    for pop in [false, true] {
        let mut repo = folder_moved_since();

        let answer = pressed(&mut repo, pop).await;

        assert_eq!(answer.error, None, "pop {pop}");
        let told = pop.then(|| (ReportKind::StashKept, vec!["new/x.txt".to_string()]));
        assert_eq!(answer.told(), told, "pop {pop}");
        assert_eq!(
            read(&repo, "new/x.txt").as_deref(),
            Some("from the stash\n"),
            "pop {pop}"
        );
        assert_eq!(read(&repo, "old/x.txt"), None, "pop {pop}");
        assert!(
            !repo.git(&["ls-files", "-u", "--", "new/x.txt"]).is_empty(),
            "pop {pop}: left unmerged"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// The same, where an ignore rule here covers `new/x.txt`: git's merge
/// writes over an ignored file — one standing there, or one a build makes
/// before git runs — so the apply is turned down with nothing written,
/// the path named ([`ReportKind::StashOverIgnored`]).
#[tokio::test(flavor = "multi_thread")]
async fn a_file_git_would_put_where_an_ignore_rule_covers_turns_the_apply_down() {
    for standing in [false, true] {
        for pop in [false, true] {
            let at = format!("standing {standing}, pop {pop}");
            let mut repo = folder_moved_since();
            repo.write_file(".git/info/exclude", "x.txt\n");
            if standing {
                repo.write_file("new/x.txt", "mine, ignored\n");
            }
            let before = state(&mut repo);

            let answer = pressed(&mut repo, pop).await;

            let report = answer.report.as_ref().map(|r| (r.kind, r.files.clone()));
            assert_eq!(
                report,
                Some((ReportKind::StashOverIgnored, vec!["new/x.txt".to_string()])),
                "{at}"
            );
            assert!(!answer.ran("stash apply"), "{at}: {:?}", answer.commands);
            assert_eq!(state(&mut repo), before, "{at}: nothing written");
            let mine = standing.then(|| "mine, ignored\n".to_string());
            assert_eq!(read(&repo, "new/x.txt"), mine, "{at}");
            assert_eq!(listed(&mut repo), 1, "{at}");
        }
    }
}

/// The same with an untracked file standing at `new/x.txt`: git would turn
/// the whole apply down over it, so it is turned down first, the file named
/// as work in the way.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_standing_where_git_would_put_one_turns_the_apply_down() {
    for pop in [false, true] {
        let mut repo = folder_moved_since();
        repo.write_file("new/x.txt", "mine\n");
        let before = state(&mut repo);

        let answer = pressed(&mut repo, pop).await;

        let report = answer.report.as_ref().map(|r| (r.kind, r.files.clone()));
        assert_eq!(
            report,
            Some((ReportKind::StashWorkInTheWay, vec!["new/x.txt".to_string()])),
            "pop {pop}"
        );
        assert!(
            !answer.ran("stash apply"),
            "pop {pop}: {:?}",
            answer.commands
        );
        assert_eq!(state(&mut repo), before, "pop {pop}: nothing written");
        assert_eq!(
            read(&repo, "new/x.txt").as_deref(),
            Some("mine\n"),
            "pop {pop}"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// `cfg` is renamed to `desired` here and `desired` deleted unstaged, and
/// the entry holds an untracked `desired` beside its change to `cfg`: the
/// change follows the rename onto the deletion, so the apply is turned down
/// and none of the entry — its untracked files neither — is written.
#[tokio::test(flavor = "multi_thread")]
async fn a_rename_followed_onto_a_deletion_writes_none_of_the_entry() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("cfg", "one\n", "root");
        repo.write_file("cfg", "one\ntwo\n");
        repo.write_file("desired", "from the stash\n");
        repo.write_file("other.txt", "other\n");
        repo.git(&["stash", "push", "--include-untracked"]);
        repo.git(&["mv", "cfg", "desired"]);
        repo.git(&["commit", "-qm", "rename"]);
        std::fs::remove_file(repo.path.join("desired")).unwrap();
        let before = state(&mut repo);

        let answer = pressed(&mut repo, pop).await;

        let report = answer.report.as_ref().map(|r| (r.kind, r.files.clone()));
        assert_eq!(
            report,
            Some((ReportKind::StashWorkInTheWay, vec!["desired".to_string()])),
            "pop {pop}"
        );
        assert_eq!(state(&mut repo), before, "pop {pop}: nothing written");
        assert_eq!(read(&repo, "desired"), None, "pop {pop}");
        assert_eq!(read(&repo, "other.txt"), None, "pop {pop}");
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// The entry removed the tracked `config` for an untracked `config/option`:
/// the file standing at `config` now is the one its tracked part takes away,
/// so nothing is in the way — git's own apply goes through, and so does
/// this one.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_the_tracked_part_takes_away_stands_in_nobodys_way() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("config", "settings\n", "root");
        repo.git(&["rm", "-q", "--", "config"]);
        repo.write_file("config/option", "an option\n");
        repo.git(&["stash", "push", "--include-untracked"]);

        let answer = pressed(&mut repo, pop).await;

        assert_eq!(answer.error, None, "pop {pop}");
        assert_eq!(
            read(&repo, "config/option").as_deref(),
            Some("an option\n"),
            "pop {pop}"
        );
        // ` D config` as git's own apply leaves it, its first blank trimmed.
        assert_eq!(
            repo.git(&["status", "--porcelain=v1", "-uall"]),
            "D config\n?? config/option",
            "pop {pop}"
        );
        assert_eq!(listed(&mut repo), usize::from(!pop), "pop {pop}");
    }
}

/// The entry removed `d/x`, the only file of the folder `d`, for an
/// untracked file `d`: git takes the folder away with its last file, and the
/// file goes in where it stood.
#[tokio::test(flavor = "multi_thread")]
async fn a_folder_the_tracked_part_empties_makes_room_for_an_untracked_file() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("d/x", "x\n", "root");
        repo.git(&["rm", "-q", "--", "d/x"]);
        repo.write_file("d", "from the stash\n");
        repo.git(&["stash", "push", "--include-untracked"]);

        let answer = pressed(&mut repo, pop).await;

        assert_eq!((answer.error, answer.told), (None, None), "pop {pop}");
        assert_eq!(
            read(&repo, "d").as_deref(),
            Some("from the stash\n"),
            "pop {pop}"
        );
        assert_eq!(listed(&mut repo), usize::from(!pop), "pop {pop}");
    }
}

/// A conflict a recorded resolution settles (`rerere.autoupdate`): git
/// stages it and leaves no unmerged path, yet answers 1. Still a landing —
/// the untracked files go in after it, and a pop keeps the entry, as for
/// any conflict, and tells so with no file to name.
#[tokio::test(flavor = "multi_thread")]
async fn a_conflict_a_recorded_resolution_settles_is_a_landing() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.git(&["config", "rerere.enabled", "true"]);
        repo.git(&["config", "rerere.autoupdate", "true"]);
        repo.commit_file("f.txt", "base\n", "root");
        repo.commit_file("g.txt", "g\n", "second");
        repo.write_file("f.txt", "stashed\n");
        repo.write_file("g.txt", "g, stashed\n");
        repo.write_file("u.txt", "from the stash\n");
        repo.git(&["stash", "push", "--include-untracked"]);
        repo.commit_file("f.txt", "committed\n", "moved on");
        // The resolution recorded by hand, then the tree put back.
        let here = repo.path.clone();
        repo.git_attempt(&here, &["stash", "apply", "stash@{0}"]);
        repo.write_file("f.txt", "resolved\n");
        repo.git(&["rerere"]);
        repo.git(&["reset", "-q", "--hard"]);
        repo.git(&["clean", "-qfd"]);

        let answer = pressed(&mut repo, pop).await;

        assert_eq!(answer.error, None, "pop {pop}: a conflict is a landing");
        let told = pop.then(|| (ReportKind::StashKept, Vec::new()));
        assert_eq!(answer.told(), told, "pop {pop}");
        assert_eq!(
            read(&repo, "f.txt").as_deref(),
            Some("resolved\n"),
            "pop {pop}"
        );
        assert_eq!(
            read(&repo, "g.txt").as_deref(),
            Some("g, stashed\n"),
            "pop {pop}"
        );
        assert_eq!(
            read(&repo, "u.txt").as_deref(),
            Some("from the stash\n"),
            "pop {pop}: the untracked file after the landing"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// A name that is no UTF-8: the file standing under it is found by its
/// bytes, not a lossy reading of them that names no file — left as it is,
/// and the rest lands.
///
/// Linux only: it keeps a file's bytes as they are, where macOS's file
/// system takes no such name (`EILSEQ`) and no file stands under one.
#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn a_file_whose_name_is_no_utf8_is_found_in_the_way() {
    use std::os::unix::ffi::OsStrExt;
    let name = std::ffi::OsStr::from_bytes(b"name-\xff");
    for pop in [false, true] {
        let mut repo = holding_untracked();
        repo.git(&["stash", "drop", "-q"]);
        repo.write_file("a.txt", "stashed\n");
        std::fs::write(repo.path.join(name), "from the stash\n").unwrap();
        repo.write_file("other.txt", "other\n");
        repo.git(&["stash", "push", "--include-untracked"]);
        std::fs::write(repo.path.join(name), "mine\n").unwrap();

        let answer = pressed(&mut repo, pop).await;

        assert_eq!(
            answer.told().map(|(kind, files)| (kind, files.len())),
            Some((ReportKind::StashLeftOut, 1)),
            "pop {pop}"
        );
        assert_eq!(
            read(&repo, "other.txt").as_deref(),
            Some("other\n"),
            "pop {pop}"
        );
        assert_eq!(
            std::fs::read_to_string(repo.path.join(name)).unwrap(),
            "mine\n",
            "pop {pop}"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// …and the same name added to the entry, as the push the app makes takes
/// an untracked file in (`stash::Untracked::Added`): it goes in apart all
/// the same — free, it lands untracked, where git's own apply would stage
/// it; taken, it is left out and told, and the rest lands. Linux only, as
/// the one above.
#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn a_new_file_whose_name_is_no_utf8_goes_in_apart() {
    use std::os::unix::ffi::OsStrExt;
    let name = std::ffi::OsStr::from_bytes(b"name-\xff");
    for (pop, taken) in [(false, false), (true, false), (false, true), (true, true)] {
        let case = format!("pop {pop}, taken {taken}");
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "base\n", "root");
        repo.write_file("a.txt", "stashed\n");
        std::fs::write(repo.path.join(name), "from the stash\n").unwrap();
        repo.git(&["add", "-A"]);
        repo.git(&["stash", "push", "-q"]);
        if taken {
            std::fs::write(repo.path.join(name), "mine\n").unwrap();
        }

        let answer = pressed(&mut repo, pop).await;

        let told = answer.told().map(|(kind, files)| (kind, files.len()));
        assert_eq!(answer.error, None, "{case}");
        assert_eq!(
            told,
            taken.then_some((ReportKind::StashLeftOut, 1)),
            "{case}"
        );
        assert_eq!(read(&repo, "a.txt").as_deref(), Some("stashed\n"), "{case}");
        let lies = std::fs::read_to_string(repo.path.join(name)).unwrap();
        let want = if taken { "mine\n" } else { "from the stash\n" };
        assert_eq!(lies, want, "{case}");
        assert_eq!(
            repo.git(&["diff", "--cached", "--name-only"]),
            "",
            "{case}: nothing staged"
        );
        assert_eq!(listed(&mut repo), usize::from(taken || !pop), "{case}");
    }
}

/// The entry changes `f`, deleted here since, and a file stands at `f` —
/// untracked, or ignored, which git's merge of the modify/delete would
/// write over, the content standing kept by no stage: `f` goes in apart as
/// a new file does, left out and told, and the rest lands; the entry keeps
/// `f`, a pop's too. One of the same content is in place already, and a
/// pop then takes the entry off the list.
#[tokio::test(flavor = "multi_thread")]
async fn a_file_standing_where_the_entry_changes_one_deleted_here_is_left_out() {
    for ignored in [false, true] {
        for (mine, left) in [("mine, here only\n", true), ("stashed\n", false)] {
            for pop in [false, true] {
                let at = format!("ignored {ignored}, left {left}, pop {pop}");
                let mut repo = TestRepo::init();
                repo.commit_file("f", "base\n", "root");
                repo.commit_file("b.txt", "b\n", "b");
                repo.write_file("f", "stashed\n");
                repo.write_file("b.txt", "b stashed\n");
                repo.git(&["stash", "push", "-q"]);
                repo.git(&["rm", "-q", "f"]);
                if ignored {
                    repo.write_file(".gitignore", "f\n");
                    repo.git(&["add", ".gitignore"]);
                }
                repo.git(&["commit", "-q", "-m", "drop f"]);
                repo.write_file("f", mine);
                let entry = repo.git(&["rev-parse", "stash@{0}"]);

                let answer = pressed(&mut repo, pop).await;

                assert_eq!(answer.error, None, "{at}: it landed");
                let told = left.then(|| (ReportKind::StashLeftOut, vec!["f".to_string()]));
                assert_eq!(answer.told(), told, "{at}");
                assert_eq!(
                    read(&repo, "f").as_deref(),
                    Some(mine),
                    "{at}: f as it stood"
                );
                assert_eq!(read(&repo, "b.txt").as_deref(), Some("b stashed\n"), "{at}");
                assert_eq!(repo.git(&["ls-files", "-u"]), "", "{at}: nothing unmerged");
                assert_eq!(
                    repo.git(&["diff", "--cached", "--name-only"]),
                    "",
                    "{at}: nothing staged"
                );
                let kept = !pop || left;
                let list = repo.git(&["stash", "list", "--format=%H"]);
                assert_eq!(
                    list,
                    if kept { entry.clone() } else { String::new() },
                    "{at}"
                );
            }
        }
    }
}

/// A file deleted here, unstaged, that the entry brings back otherwise than
/// the index holds it — a file it adds over one committed here, or a change
/// to one — turns the apply down with nothing written: git's merge would
/// write the entry's over the deletion without a word. Named as work in the
/// way; the deletion, the index and the entry stay.
#[tokio::test(flavor = "multi_thread")]
async fn a_deletion_here_the_entry_would_write_over_turns_the_apply_down() {
    for adds in [true, false] {
        for pop in [false, true] {
            let at = format!("adds {adds}, pop {pop}");
            let mut repo = TestRepo::init();
            repo.commit_file("a.txt", "base\n", "root");
            if adds {
                repo.write_file("new", "from the stash\n");
                repo.git(&["add", "new"]);
                repo.git(&["stash", "push", "-q"]);
                repo.commit_file("new", "committed here\n", "new here");
            } else {
                repo.commit_file("new", "committed here\n", "new here");
                repo.write_file("new", "from the stash\n");
                repo.git(&["stash", "push", "-q"]);
            }
            std::fs::remove_file(repo.path.join("new")).unwrap();
            let before = state(&mut repo);
            let entry = repo.git(&["rev-parse", "stash@{0}"]);

            let answer = pressed(&mut repo, pop).await;

            let report = answer.report.map(|r| (r.kind, r.files));
            assert_eq!(
                report,
                Some((ReportKind::StashWorkInTheWay, vec!["new".to_string()])),
                "{at}"
            );
            assert_eq!(state(&mut repo), before, "{at}: nothing written");
            assert_eq!(read(&repo, "new"), None, "{at}: still deleted");
            assert_eq!(repo.git(&["status", "--porcelain=v1"]), "D new", "{at}");
            assert_eq!(repo.git(&["stash", "list", "--format=%H"]), entry, "{at}");
        }
    }
}

/// A deletion here the entry leaves be: where it holds the file as the
/// index does — the merge leaves it as the index has it — and where it
/// deletes the file too, staged around the apply and unstaged again. The
/// deletion stands, nothing staged, and a pop takes the entry off.
#[tokio::test(flavor = "multi_thread")]
async fn a_deletion_here_the_entry_holds_alike_or_deletes_too_stands() {
    for deletes in [false, true] {
        for pop in [false, true] {
            let at = format!("deletes {deletes}, pop {pop}");
            let mut repo = TestRepo::init();
            repo.commit_file("a.txt", "base\n", "root");
            if deletes {
                repo.commit_file("new", "committed here\n", "new here");
                std::fs::remove_file(repo.path.join("new")).unwrap();
                repo.write_file("a.txt", "stashed\n");
                repo.git(&["stash", "push", "-q"]);
            } else {
                repo.write_file("new", "the same\n");
                repo.write_file("a.txt", "stashed\n");
                repo.git(&["add", "new"]);
                repo.git(&["stash", "push", "-q"]);
                repo.commit_file("new", "the same\n", "new here");
            }
            std::fs::remove_file(repo.path.join("new")).unwrap();

            let answer = pressed(&mut repo, pop).await;

            assert_eq!((answer.error, answer.told), (None, None), "{at}");
            assert_eq!(read(&repo, "new"), None, "{at}: still deleted");
            assert_eq!(read(&repo, "a.txt").as_deref(), Some("stashed\n"), "{at}");
            assert_eq!(
                repo.git(&["status", "--porcelain=v1"]),
                "M a.txt\n D new",
                "{at}: nothing staged"
            );
            assert_eq!(listed(&mut repo), usize::from(!pop), "{at}");
        }
    }
}

/// `a.txt` of five lines committed, an entry changing its first, and a
/// commit since renaming `a.txt` to `b.txt`: git's merge carries the change
/// over to `b.txt`.
fn renamed_since() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.commit_file("a.txt", "1\n2\n3\n4\n5\n", "root");
    repo.write_file("a.txt", "1 stashed\n2\n3\n4\n5\n");
    repo.git(&["stash", "push", "-q"]);
    repo.git(&["mv", "a.txt", "b.txt"]);
    repo.git(&["commit", "-q", "-m", "rename a.txt"]);
    repo
}

/// The entry changes `a.txt`, renamed to `b.txt` since, and `b.txt` is
/// deleted here unstaged: git's merge follows the rename and would write
/// the change over the deletion — read off what the merge writes, not off
/// the paths the entry names. Turned down with nothing written.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_git_carries_onto_a_renamed_file_deleted_here_turns_the_apply_down() {
    for pop in [false, true] {
        let mut repo = renamed_since();
        std::fs::remove_file(repo.path.join("b.txt")).unwrap();
        let before = state(&mut repo);
        let entry = repo.git(&["rev-parse", "stash@{0}"]);

        let answer = pressed(&mut repo, pop).await;

        let report = answer.report.as_ref().map(|r| (r.kind, r.files.clone()));
        assert_eq!(
            report,
            Some((ReportKind::StashWorkInTheWay, vec!["b.txt".to_string()])),
            "pop {pop}"
        );
        assert!(
            !answer.ran("stash apply"),
            "pop {pop}: {:?}",
            answer.commands
        );
        assert_eq!(state(&mut repo), before, "pop {pop}: nothing written");
        assert_eq!(
            (read(&repo, "a.txt"), read(&repo, "b.txt")),
            (None, None),
            "pop {pop}"
        );
        assert_eq!(repo.git(&["ls-files", "-u"]), "", "pop {pop}");
        assert_eq!(
            repo.git(&["stash", "list", "--format=%H"]),
            entry,
            "pop {pop}"
        );
    }
}

/// The same rename, and a file of its own standing at the old name — an
/// ignored one or an untracked one: the change lands on `b.txt` as git's
/// own apply puts it, the file at `a.txt` stays as it is, nothing conflicts,
/// and a pop takes the entry off.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_git_carries_onto_a_renamed_file_lands_there_whatever_stands_at_the_old_name() {
    for ignored in [true, false] {
        for pop in [false, true] {
            let at = format!("ignored {ignored}, pop {pop}");
            let mut repo = renamed_since();
            if ignored {
                repo.write_file(".git/info/exclude", "a.txt\n");
            }
            repo.write_file("a.txt", "mine, at the old name\n");

            let answer = pressed(&mut repo, pop).await;

            assert_eq!((answer.error, answer.told), (None, None), "{at}");
            assert_eq!(
                read(&repo, "b.txt").as_deref(),
                Some("1 stashed\n2\n3\n4\n5\n"),
                "{at}"
            );
            assert_eq!(
                read(&repo, "a.txt").as_deref(),
                Some("mine, at the old name\n"),
                "{at}"
            );
            assert_eq!(repo.git(&["ls-files", "-u"]), "", "{at}: nothing unmerged");
            assert_eq!(
                repo.git(&["diff", "--cached", "--name-only"]),
                "",
                "{at}: nothing staged"
            );
            assert_eq!(listed(&mut repo), usize::from(!pop), "{at}");
        }
    }
}

/// Nothing at `f`: the change to it lands as git's merge leaves a change to
/// a file deleted here — `f` written as the entry has it, conflicted
/// between the base and the entry — and the rest lands; a pop keeps the
/// entry and tells the conflict.
#[tokio::test(flavor = "multi_thread")]
async fn a_change_to_a_file_deleted_here_lands_as_gits_conflict() {
    for pop in [false, true] {
        let mut repo = deleted_and_ignored_since();

        let answer = pressed(&mut repo, pop).await;

        assert_eq!(answer.error, None, "pop {pop}");
        let told = pop.then(|| (ReportKind::StashKept, vec!["f".to_string()]));
        assert_eq!(answer.told(), told, "pop {pop}");
        assert_eq!(read(&repo, "f").as_deref(), Some("stashed\n"), "pop {pop}");
        assert_eq!(
            read(&repo, "b.txt").as_deref(),
            Some("b stashed\n"),
            "pop {pop}"
        );
        let stages: Vec<String> = repo
            .git(&["ls-files", "-u", "--", "f"])
            .lines()
            .map(|line| line.split_whitespace().nth(2).unwrap().to_string())
            .collect();
        assert_eq!(
            stages,
            ["1", "3"],
            "pop {pop}: deleted here, changed in the entry"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// Nothing in the way: the whole entry lands, the untracked file untracked,
/// and a pop takes the entry off the list.
#[tokio::test(flavor = "multi_thread")]
async fn the_whole_entry_lands_where_nothing_is_in_the_way() {
    for pop in [false, true] {
        let mut repo = holding_untracked();

        let answer = pressed(&mut repo, pop).await;

        assert_eq!((answer.error, answer.told), (None, None), "pop {pop}");
        assert_eq!(
            read(&repo, "a.txt").as_deref(),
            Some("stashed\n"),
            "pop {pop}"
        );
        assert_eq!(
            read(&repo, "u.txt").as_deref(),
            Some("from the stash\n"),
            "pop {pop}"
        );
        assert_eq!(
            repo.git(&["diff", "--cached", "--name-only"]),
            "",
            "pop {pop}: nothing staged"
        );
        assert!(
            repo.git(&["status", "--porcelain=v1", "-uall"])
                .contains("?? u.txt"),
            "pop {pop}: the untracked file untracked"
        );
        assert_eq!(listed(&mut repo), usize::from(!pop), "pop {pop}");
    }
}

/// An entry adding `n.txt` and changing `a.txt`, which a commit since
/// changed on the same line: with a file of its own standing at `n.txt`
/// here, `n.txt` is left out and the rest lands — `a.txt` conflicted, as
/// git's merge leaves it. A conflict elsewhere in the entry does not make
/// its new files any less its own to write apart.
#[tokio::test(flavor = "multi_thread")]
async fn a_new_file_in_the_way_is_left_out_beside_a_conflict_elsewhere() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "base\n", "root");
        repo.write_file("a.txt", "stashed\n");
        repo.write_file("n.txt", "from the stash\n");
        repo.git(&["add", "n.txt"]);
        repo.git(&["stash", "push", "-q"]);
        repo.commit_file("a.txt", "theirs\n", "theirs");
        repo.write_file("n.txt", "mine\n");

        let answer = pressed(&mut repo, pop).await;

        assert_eq!(answer.error, None, "pop {pop}");
        assert_eq!(
            answer.told(),
            Some((ReportKind::StashLeftOut, vec!["n.txt".to_string()])),
            "pop {pop}"
        );
        assert_eq!(read(&repo, "n.txt").as_deref(), Some("mine\n"), "pop {pop}");
        assert!(
            !repo.git(&["ls-files", "-u", "--", "a.txt"]).is_empty(),
            "pop {pop}"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// Unstaged work on `a.txt`, which the entry changes elsewhere in it, and
/// the entry conflicting in `b.txt` with a commit since: the apply lands on
/// that conflict, and git leaves its merge of `a.txt` staged — the work
/// with the entry's change. The stage is taken back all the same, as on a
/// clean landing: `a.txt` holds both changes, nothing of it staged.
#[tokio::test(flavor = "multi_thread")]
async fn work_under_a_landing_on_a_conflict_elsewhere_is_unstaged_again() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "1\n2\n3\n4\n5\n6\n7\n", "root");
        repo.commit_file("b.txt", "base\n", "b");
        repo.write_file("a.txt", "1 stashed\n2\n3\n4\n5\n6\n7\n");
        repo.write_file("b.txt", "stashed\n");
        repo.git(&["stash", "push", "-q"]);
        repo.commit_file("b.txt", "theirs\n", "theirs");
        repo.write_file("a.txt", "1\n2\n3\n4\n5\n6\n7 mine\n");

        let answer = pressed(&mut repo, pop).await;

        assert_eq!(answer.error, None, "pop {pop}");
        assert_eq!(
            read(&repo, "a.txt").as_deref(),
            Some("1 stashed\n2\n3\n4\n5\n6\n7 mine\n"),
            "pop {pop}"
        );
        assert_eq!(
            repo.git(&["show", ":a.txt"]),
            "1\n2\n3\n4\n5\n6\n7",
            "pop {pop}: unstaged"
        );
        assert!(
            !repo.git(&["ls-files", "-u", "--", "b.txt"]).is_empty(),
            "pop {pop}"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// Unstaged work on a file the entry changes elsewhere in it: staged for
/// the apply, which merges the two, and unstaged again once it landed —
/// both changes in the file, nothing staged.
#[tokio::test(flavor = "multi_thread")]
async fn work_under_a_clean_landing_is_unstaged_again() {
    for pop in [false, true] {
        let mut repo = TestRepo::init();
        repo.commit_file("a.txt", "1\n2\n3\n4\n5\n6\n7\n", "root");
        repo.write_file("a.txt", "1 stashed\n2\n3\n4\n5\n6\n7\n");
        repo.git(&["stash", "push", "-m", "the first line"]);
        repo.write_file("a.txt", "1\n2\n3\n4\n5\n6\n7 mine\n");

        let answer = pressed(&mut repo, pop).await;

        assert_eq!(answer.error, None, "pop {pop}");
        assert_eq!(
            read(&repo, "a.txt").as_deref(),
            Some("1 stashed\n2\n3\n4\n5\n6\n7 mine\n"),
            "pop {pop}"
        );
        assert_eq!(
            repo.git(&["status", "--porcelain=v1"]),
            "M a.txt",
            "pop {pop}: unstaged, its first blank trimmed"
        );
        assert_eq!(listed(&mut repo), usize::from(!pop), "pop {pop}");
    }
}

/// A conflicted landing on a file with no work here writes the untracked
/// files too, as git's own apply does; a pop keeps the entry for it and
/// tells so, naming the conflict.
#[tokio::test(flavor = "multi_thread")]
async fn a_conflicted_landing_writes_the_untracked_files_and_keeps_the_entry() {
    for pop in [false, true] {
        let mut repo = holding_untracked();
        repo.commit_file("a.txt", "committed\n", "moved on");

        let answer = pressed(&mut repo, pop).await;

        let told = pop.then(|| (ReportKind::StashKept, vec!["a.txt".to_string()]));
        assert_eq!(answer.told(), told, "pop {pop}");
        assert_eq!(answer.error, None, "pop {pop}: a conflict is a landing");
        assert!(
            repo.git(&["status", "--porcelain=v1"]).contains("UU a.txt"),
            "pop {pop}"
        );
        assert_eq!(
            read(&repo, "u.txt").as_deref(),
            Some("from the stash\n"),
            "pop {pop}"
        );
        assert_eq!(listed(&mut repo), 1, "pop {pop}");
    }
}

/// What git itself does behind the fixed command lines the tests above
/// pass — left to the full gate (rules-refs/core.md `periodic`).
mod periodic {
    use super::*;

    /// Why the untracked files go in apart: `git stash apply` of the whole
    /// entry turns the tracked part down over work here and writes the
    /// untracked files all the same.
    #[test]
    #[ignore = "what git's stash apply writes after turning the rest down: not worth the pre-merge run"]
    fn git_writes_the_untracked_files_of_an_apply_it_turned_down() {
        let mut repo = holding_untracked();
        repo.write_file("a.txt", "mine\n");

        let here = repo.path.clone();
        let out = repo.git_attempt(&here, &["stash", "apply", "stash@{0}"]);

        assert!(!out.status.success(), "{:?}", out.status);
        assert_eq!(read(&repo, "a.txt").as_deref(), Some("mine\n"));
        assert_eq!(read(&repo, "u.txt").as_deref(), Some("from the stash\n"));
    }

    /// Why an untracked file in the way is read apart: git's own apply puts
    /// the tracked part in first, then turns the untracked files down and
    /// answers as if nothing went in.
    #[test]
    #[ignore = "what git's stash apply leaves applied before an untracked file in the way: not worth the pre-merge run"]
    fn git_leaves_the_tracked_part_in_before_an_untracked_file_in_the_way() {
        let mut repo = holding_untracked();
        repo.write_file("u.txt", "mine\n");

        let here = repo.path.clone();
        let out = repo.git_attempt(&here, &["stash", "apply", "stash@{0}"]);

        assert!(!out.status.success(), "{:?}", out.status);
        assert!(String::from_utf8_lossy(&out.stderr).contains("could not restore untracked files"));
        assert_eq!(read(&repo, "a.txt").as_deref(), Some("stashed\n"));
        assert_eq!(read(&repo, "u.txt").as_deref(), Some("mine\n"));
    }
}
