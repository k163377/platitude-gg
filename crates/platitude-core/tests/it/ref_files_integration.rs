//! The system's own rules for a ref's name where the refs are files
//! (`platitude_core::ref_files`), held to the git and the disk this runs on.

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use crate::support::TestRepo;
use crate::support::repo::info;
use platitude_core::ref_files::{System, fault};
use platitude_core::repo::RefStore;

/// Names git's own rules take, each of which some system turns down or
/// lets through at its edge — none a folder of another.
fn probes() -> Vec<String> {
    let mut names: Vec<String> = [
        "a<b",
        "a>b",
        "a\"b",
        "a|b",
        "x./y",
        "q./r/s",
        "x.y/z",
        "con",
        "nul.x",
        "p/aux",
        "conin$",
        "t/CONOUT$.x",
        "com0",
        "console",
        "a$b",
    ]
    .map(String::from)
    .to_vec();
    names.push("b".repeat(250));
    names.push("c".repeat(251));
    names.push(format!("{}/x", "d".repeat(255)));
    names.push(format!("{}/x", "e".repeat(256)));
    names.push("\u{3042}".repeat(83));
    names.push("\u{3044}".repeat(84));
    names.push("\u{3046}".repeat(250));
    names.push("\u{3048}".repeat(251));
    names
}

/// A repository whose refs are files, with a root commit. Git for Windows
/// turns down a whole path over 260 characters unless `core.longpaths` is
/// set — a limit of the repository's place and setting, not of a name, and
/// not the rules': set, so the parts are what is held.
fn files_repo() -> TestRepo {
    let mut repo = TestRepo::init();
    repo.git(&["config", "core.longpaths", "true"]);
    repo.commit_file("a.txt", "a\n", "root");
    repo
}

/// `git <args>` in `repo`, and whether it made what it was asked to.
fn made(repo: &mut TestRepo, args: &[&str]) -> bool {
    let top = repo.path.clone();
    repo.git_attempt(&top, args).status.success()
}

/// Whether what git did answers what the rules said: made where they found
/// nothing, failed where they found something — both ways on Windows and
/// Linux, where the rules were measured; on the Mac, where they were not,
/// only the second, the side the rules err on (`System::length`).
fn agrees(made: bool, found: bool) -> bool {
    if found {
        !made
    } else {
        made || System::HERE == System::Mac
    }
}

/// A branch, its last part a file written with `.lock` after it.
#[tokio::test]
async fn a_branch_is_made_where_the_systems_rules_find_nothing() {
    let mut repo = files_repo();
    assert_eq!(info(&repo).await.ref_store, RefStore::Files);
    for name in probes() {
        let made = made(&mut repo, &["branch", &name]);
        let found = fault(&name, System::HERE, true);
        assert!(
            agrees(made, found.is_some()),
            "{name:?}: made {made}, the rules said {found:?}"
        );
    }
}

/// A remote's name, every part a folder its tracking branches go under: a
/// fetch writes `refs/remotes/<name>/main`, which `update-ref` stands for.
#[tokio::test]
async fn a_remotes_tracking_branch_is_written_where_the_systems_rules_find_nothing() {
    let mut repo = files_repo();
    let mut names = probes();
    names.push("y.".into());
    for name in names {
        let made = made(
            &mut repo,
            &["update-ref", &format!("refs/remotes/{name}/main"), "HEAD"],
        );
        let found = fault(&name, System::HERE, false);
        assert!(
            agrees(made, found.is_some()),
            "{name:?}: made {made}, the rules said {found:?}"
        );
    }
}

/// A reftable keeps every one of them, on every system: the rules are not
/// asked there.
#[tokio::test]
async fn a_reftable_keeps_every_name_git_takes() {
    let Some(mut repo) = TestRepo::init_reftable() else {
        return;
    };
    repo.commit_file("a.txt", "a\n", "root");
    assert_eq!(info(&repo).await.ref_store, RefStore::Reftable);
    for name in probes() {
        assert!(made(&mut repo, &["branch", &name]), "{name:?}");
    }
}

/// Git for Windows' whole path, `core.longpaths` off: each kind of ref is
/// made at the longest name [`path_too_long`] lets through and not one
/// character past it — a branch, one in a folder, a tag, a remote and a
/// remote's tracking branch, the reflog on and off — counted from the common folder
/// the product reads (`RepoInfo::config_path`).
#[cfg(windows)]
#[tokio::test]
async fn git_for_windows_draws_the_whole_path_where_the_rule_does() {
    use platitude_core::ref_files::{Logged, PathLimit, Under, path_too_long};
    let mut repo = TestRepo::init();
    repo.git(&["config", "core.longpaths", "false"]);
    repo.commit_file("a.txt", "a\n", "root");
    let common = info(&repo)
        .await
        .config_path
        .parent()
        .expect("the common folder")
        .to_string_lossy()
        .encode_utf16()
        .count();
    for (logged, letters) in [(Logged::Branches, "bftsk"), (Logged::Nothing, "cgurq")] {
        if logged == Logged::Nothing {
            repo.git(&["config", "core.logAllRefUpdates", "false"]);
        }
        let limit = PathLimit { common, logged };
        // A branch, one in a folder, a tag, a remote, a tracking branch: a
        // letter each, so no name of one case is a folder of another's.
        let kinds = [
            Under::Heads,
            Under::Heads,
            Under::Tags,
            Under::Remotes,
            Under::Tracking,
        ];
        for (at, (under, letter)) in kinds.iter().zip(letters.chars()).enumerate() {
            let name = |n: usize| {
                let stem = letter.to_string().repeat(n);
                match at {
                    1 => format!("{stem}/x"),
                    4 => format!("o/{stem}"),
                    _ => stem,
                }
            };
            let longest = (1..300)
                .take_while(|n| !path_too_long(&name(*n), *under, limit))
                .last()
                .expect("room for a name");
            for (n, kept) in [(longest, true), (longest + 1, false)] {
                let name = name(n);
                let args: Vec<String> = match under {
                    Under::Heads => vec!["branch".into(), name.clone()],
                    Under::Tags => vec!["tag".into(), name.clone()],
                    Under::Remotes => {
                        vec![
                            "update-ref".into(),
                            format!("refs/remotes/{name}/main"),
                            "HEAD".into(),
                        ]
                    }
                    Under::Tracking => {
                        vec![
                            "update-ref".into(),
                            format!("refs/remotes/{name}"),
                            "HEAD".into(),
                        ]
                    }
                };
                let args: Vec<&str> = args.iter().map(String::as_str).collect();
                assert_eq!(made(&mut repo, &args), kept, "{under:?} {logged:?} at {n}");
            }
        }
    }
}
