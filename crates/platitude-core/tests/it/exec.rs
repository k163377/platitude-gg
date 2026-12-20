//! The execution layer against the real system git.
//!
//! These await the executor directly (no `CaptureSink`, so no `Patience`,
//! and the test executors' stock budget is only the overall backstop —
//! `support::exec::isolated`), so `bounded` is what names a wedged git.

use crate::support::TestRepo;
use crate::support::exec::{env, observed_env};
use crate::support::wait::bounded;
use platitude_core::process::Kept;
use platitude_core::{GitCommand, GitError, GitExecutor, repo, version};
use tokio_util::sync::CancellationToken;

/// Settings holds the empty path for "whichever git this machine
/// resolves", and the screen probes that git as the run found it.
#[tokio::test]
async fn probing_the_git_on_path_answers_its_version() {
    let cancel = CancellationToken::new();
    let probe = bounded(
        "probe PATH's git",
        version::probe(crate::support::exec::path_git(), &cancel),
    )
    .await;
    assert!(probe.answered(), "dev/CI machines must have git: {probe:?}");
    assert!(!probe.version().is_empty(), "{probe:?}");
}

/// Told apart from one that ran and said something else: a reader who
/// mistyped a path needs a different sentence.
#[tokio::test]
async fn probing_a_path_with_nothing_at_it_answers_missing() {
    let cancel = CancellationToken::new();
    let probe = bounded(
        "probe a missing binary",
        version::probe("definitely-not-a-real-git-binary", &cancel),
    )
    .await;
    assert_eq!(probe, version::Probe::Missing, "{probe:?}");
    assert!(!probe.answered());
    assert_eq!(probe.version(), "");
}

#[tokio::test]
async fn probing_something_that_is_not_git_carries_its_own_words() {
    let repo_dir = TestRepo::init();
    // A file that exists and is not a program: the spawn fails with the
    // OS's own reason on every platform this ships to.
    let not_git = repo_dir.path.join("not-git.txt");
    std::fs::write(&not_git, "I am not git\n").unwrap();

    let cancel = CancellationToken::new();
    let probe = bounded(
        "probe a file that is not git",
        version::probe(&not_git, &cancel),
    )
    .await;
    match probe {
        version::Probe::Failed { message } => assert!(!message.is_empty()),
        other => panic!("expected a failure carrying a reason, got {other:?}"),
    }
}

/// A wrong git directory that is still a directory fails none of the
/// scratch writes that go there (partial stage, commit message, rebase
/// plan) — this is where it is named.
#[tokio::test]
async fn opens_a_valid_repository() {
    let mut repo_dir = TestRepo::init();
    repo_dir.commit_file("a.txt", "hello\n", "initial");

    let (executor, cancel) = env();
    let info = bounded("repo open", repo::open(&executor, &repo_dir.path, &cancel))
        .await
        .unwrap();

    // git prints forward-slash paths; compare canonicalized forms.
    let expected = std::fs::canonicalize(&repo_dir.path).unwrap();
    let actual = std::fs::canonicalize(&info.workdir).unwrap();
    assert_eq!(actual, expected);
    assert!(
        std::fs::canonicalize(&info.git_dir)
            .unwrap()
            .ends_with(".git")
    );
}

#[tokio::test]
async fn open_rejects_a_non_repository() {
    let dir = crate::support::temp::dir();
    let missing = dir.path().join("nope");
    let (executor, cancel) = env();
    let err = bounded("repo open", repo::open(&executor, dir.path(), &cancel))
        .await
        .unwrap_err();
    assert!(
        matches!(err, GitError::NotARepository { bare: false, .. }),
        "{err:?}"
    );
    let err = bounded("repo open", repo::open(&executor, &missing, &cancel))
        .await
        .unwrap_err();
    assert!(matches!(err, GitError::NoSuchFolder { .. }), "{err:?}");
}

/// A folder holding a `.git` git will not take is a broken repository, a
/// kind of its own — never "not a repository", whatever git calls it: a
/// `gitdir:` naming a repository that is gone, one naming a repository a
/// crash left with an empty HEAD (a submodule's checkout,
/// `--separate-git-dir`), a `.git` file a crash emptied, a repository whose
/// own `.git` is in that state, a `.git` link to nothing.
#[tokio::test]
async fn open_names_a_dot_git_git_will_not_take_as_a_broken_repository() {
    let dir = crate::support::temp::dir();
    let gone = dir.path().join("gone");
    std::fs::create_dir(&gone).unwrap();
    let moved = dir.path().join("moved").join(".git");
    std::fs::write(gone.join(".git"), format!("gitdir: {}\n", moved.display())).unwrap();
    let emptied = TestRepo::init();
    std::fs::write(emptied.path.join(".git").join("HEAD"), "").unwrap();
    let separate = dir.path().join("separate");
    std::fs::create_dir(&separate).unwrap();
    std::fs::write(
        separate.join(".git"),
        format!("gitdir: {}\n", emptied.path.join(".git").display()),
    )
    .unwrap();
    let blank = dir.path().join("blank");
    std::fs::create_dir(&blank).unwrap();
    std::fs::write(blank.join(".git"), "").unwrap();
    #[cfg_attr(not(unix), expect(unused_mut))]
    let mut broken = vec![gone, separate, blank, emptied.path.clone()];
    // The entry is what holds: a link counts whatever it names.
    #[cfg(unix)]
    {
        let linked = dir.path().join("linked");
        std::fs::create_dir(&linked).unwrap();
        std::os::unix::fs::symlink(&moved, linked.join(".git")).unwrap();
        broken.push(linked);
    }

    let (executor, cancel) = env();
    let mut wrong = Vec::new();
    for path in &broken {
        let err = bounded("repo open", repo::open(&executor, path, &cancel))
            .await
            .unwrap_err();
        if !matches!(&err, GitError::BrokenRepository { stderr, .. } if !stderr.is_empty()) {
            wrong.push(format!("{}: {err:?}", path.display()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A worktree that is whole and still does not open, over a fault in a
/// configuration git reads on the way, is git's words to tell and no broken
/// repository: the account's, which git dies over before it looks at any
/// folder, the worktree's own, the repository's.
#[tokio::test]
async fn open_leaves_a_fault_in_a_configuration_to_gits_words() {
    let mut repo_dir = TestRepo::init();
    repo_dir.commit_file("a.txt", "hello\n", "initial");
    repo_dir.git(&["config", "extensions.worktreeConfig", "true"]);
    let linked = repo_dir.path.with_file_name("linked");
    repo_dir.git(&["worktree", "add", "-b", "topic", &linked.to_string_lossy()]);
    let fault = "[core\n";
    let account = repo_dir.path.with_file_name("account");
    std::fs::write(&account, fault).unwrap();
    let git_dir = repo_dir.path.join(".git");
    let worktrees_own = git_dir
        .join("worktrees")
        .join("linked")
        .join("config.worktree");

    let cancel = CancellationToken::new();
    let opened = async |scene: &str, executor: &GitExecutor| {
        let err = bounded("repo open", repo::open(executor, &linked, &cancel))
            .await
            .unwrap_err();
        assert!(
            matches!(&err, GitError::Failed { stderr, .. } if !stderr.is_empty()),
            "{scene}: {err:?}"
        );
    };
    let named = account.to_string_lossy();
    let its_account = crate::support::exec::isolated_with(&[("GIT_CONFIG_GLOBAL", &named)]);
    opened("the account's", &its_account).await;
    let (executor, _) = env();
    std::fs::write(&worktrees_own, fault).unwrap();
    opened("the worktree's", &executor).await;
    std::fs::remove_file(&worktrees_own).unwrap();
    std::fs::write(git_dir.join("config"), fault).unwrap();
    opened("the repository's", &executor).await;
}

/// A repository git will not open for its owner (`safe.directory`, made
/// here by git's own test switch) is a kind of its own, neither "not a
/// repository" nor a plain failure: the screen heads it, and git's words
/// — with the line that allows the folder — go underneath.
#[tokio::test]
async fn open_names_a_folder_git_will_not_trust_as_untrusted() {
    let repo = TestRepo::init();
    let executor = crate::support::exec::isolated_with(&[("GIT_TEST_ASSUME_DIFFERENT_OWNER", "1")]);
    let cancel = tokio_util::sync::CancellationToken::new();
    let err = bounded("repo open", repo::open(&executor, &repo.path, &cancel))
        .await
        .unwrap_err();
    match err {
        GitError::UntrustedOwner { path, stderr } => {
            assert_eq!(path, repo.path);
            assert!(stderr.contains("dubious ownership"), "{stderr}");
            assert!(
                stderr.contains("safe.directory"),
                "git's words carry the way out: {stderr}"
            );
        }
        other => panic!("the owner's refusal is its own kind: {other:?}"),
    }
}

/// The screen has a line of its own for a bare repository, and this flag
/// is the only thing it may read to choose it — also where the folder's
/// `.git` leads to one (a bare repository kept beside its worktrees,
/// `gitdir: ./.bare`): that folder holds a `.git` and is still bare.
#[tokio::test]
async fn open_rejects_a_bare_repository_as_bare() {
    let dir = crate::support::temp::dir();
    let init_bare = |at: &std::path::Path| {
        let status = std::process::Command::new("git")
            .args(["init", "--bare", "--quiet"])
            .arg(at)
            .status()
            .expect("git init --bare");
        assert!(status.success());
    };
    let bare = dir.path().join("origin.git");
    init_bare(&bare);
    let beside = dir.path().join("project");
    init_bare(&beside.join(".bare"));
    std::fs::write(beside.join(".git"), "gitdir: ./.bare\n").unwrap();

    let (executor, cancel) = env();
    for path in [&bare, &beside] {
        let err = bounded("repo open", repo::open(&executor, path, &cancel))
            .await
            .unwrap_err();
        assert!(
            matches!(err, GitError::NotARepository { bare: true, .. }),
            "{}: got {err:?}",
            path.display()
        );
    }
}

/// The two halves the strip needs to tell "another worktree of what is
/// already open" from "another repository" (デザイン規約 §タブの所作).
#[tokio::test]
async fn place_names_the_worktree_and_the_repository_it_hangs_off() {
    let mut repo_dir = TestRepo::init();
    repo_dir.commit_file("a.txt", "hello\n", "initial");
    let linked = repo_dir.path.with_file_name("linked");
    repo_dir.git(&["worktree", "add", "-b", "topic", &linked.to_string_lossy()]);

    let (executor, cancel) = env();
    let main = bounded(
        "place the worktree",
        repo::place(&executor, &repo_dir.path, &cancel),
    )
    .await
    .unwrap();
    let hung = bounded(
        "place the worktree",
        repo::place(&executor, &linked, &cancel),
    )
    .await
    .unwrap();

    let real = |path: &std::path::Path| std::fs::canonicalize(path).unwrap();
    assert_eq!(real(&main.info.workdir), real(&repo_dir.path));
    assert_eq!(real(&hung.info.workdir), real(&linked));
    assert_eq!(
        real(main.repo.as_deref().unwrap()),
        real(&repo_dir.path),
        "the repository's own worktree names it"
    );
    assert_eq!(
        real(hung.repo.as_deref().unwrap()),
        real(&repo_dir.path),
        "and the linked worktree answers with the same one"
    );
}

/// git lists a worktree whose folder is gone and one whose folder stands
/// without its `.git` in the same words; which it is is the listing's to say.
#[tokio::test]
async fn the_listing_tells_a_folder_gone_from_one_without_its_dot_git() {
    let mut repo_dir = TestRepo::init();
    repo_dir.commit_file("a.txt", "hello\n", "initial");
    for name in ["whole", "gone", "bared"] {
        let path = repo_dir.path.with_file_name(name);
        repo_dir.git(&["worktree", "add", "--detach", &path.to_string_lossy()]);
    }
    std::fs::remove_dir_all(repo_dir.path.with_file_name("gone")).unwrap();
    std::fs::remove_file(repo_dir.path.with_file_name("bared").join(".git")).unwrap();

    let (executor, cancel) = env();
    let listed = bounded(
        "the listing",
        platitude_core::worktrees::load(&executor, &repo_dir.path, &cancel),
    )
    .await
    .unwrap();
    let said = |name: &str| {
        let of = listed.iter().find(|entry| entry.path.ends_with(name));
        of.map(|entry| (entry.prunable, entry.folder_gone))
    };
    assert_eq!(said("/whole"), Some((false, false)));
    assert_eq!(said("/gone"), Some((true, true)));
    assert_eq!(said("/bared"), Some((true, false)));
}

/// A fatal 128 from the same command stays a plain exit, which keeps a
/// broken repository off an answered, ok-looking row.
#[tokio::test]
async fn answers_by_code_reports_only_zero_and_one_as_answers() {
    use crate::support::Ends;
    use platitude_core::process::CommandEnd;
    use std::sync::Arc;

    let mut repo_dir = TestRepo::init();
    let c1 = repo_dir.commit_file_id("a.txt", "1\n", "one");
    let c2 = repo_dir.commit_file_id("a.txt", "2\n", "two");

    let ends = Arc::new(Ends::default());
    let (executor, cancel) = observed_env(ends.clone(), Kept::Asked);
    let ancestor = |a: String, b: String| {
        GitCommand::new()
            .cwd(&repo_dir.path)
            .args(["merge-base", "--is-ancestor"])
            .arg(a)
            .arg(b)
            .answers_by_code(1)
    };

    for cmd in [
        ancestor(c1.clone(), c2.clone()), // yes → 0
        ancestor(c2, c1.clone()),         // no → 1
        ancestor("0".repeat(40), c1),     // fatal → 128
    ] {
        let _out = bounded("the ancestry answer", executor.run_unchecked(cmd, &cancel))
            .await
            .expect("spawn");
    }

    let seen = ends.0.lock().unwrap().clone();
    assert_eq!(
        seen,
        vec![
            CommandEnd::Answered(0),
            CommandEnd::Answered(1),
            CommandEnd::Exited(128),
        ]
    );
}

/// A code a command answers by is a failure after all where what git said
/// makes it one (`except_when` — `except_when_it_says` is the same mark,
/// handed a message of the product's table), and a failed row of a command
/// that keeps its stdout carries it ahead of stderr. A shell alias stands
/// in for git writing to both streams and exiting with the code.
#[tokio::test]
async fn named_words_and_kept_stdout_reach_the_row() {
    use crate::support::Said;
    use platitude_core::process::CommandEnd;
    use std::sync::Arc;

    let repo_dir = TestRepo::init();
    let said = Arc::new(Said::default());
    let (executor, cancel) = observed_env(said.clone(), Kept::Asked);
    let probe = || {
        GitCommand::new().cwd(&repo_dir.path).args([
            "-c",
            "alias.pggprobe=!echo on stdout; echo refused here >&2; exit 3",
            "pggprobe",
        ])
    };

    for cmd in [
        probe().answers_by_code(3),
        probe()
            .answers_by_code(3)
            .except_when(|said, _| said.contains("refused here")),
        probe().logs_stdout(),
        probe().answers_by_code(3).logs_stdout(),
    ] {
        let out = bounded("the probe", executor.run_unchecked(cmd, &cancel))
            .await
            .expect("spawn");
        assert_eq!(out.code, 3);
    }

    let seen = said.0.lock().unwrap().clone();
    assert_eq!(
        seen,
        vec![
            (CommandEnd::Answered(3), "refused here".to_string()),
            (CommandEnd::Exited(3), "refused here".to_string()),
            (CommandEnd::Exited(3), "on stdout\nrefused here".to_string()),
            (CommandEnd::Answered(3), "refused here".to_string(),),
        ],
        "an answer keeps its row quiet, stdout or none"
    );
}

/// What a counted handle's count was as the observer heard each command
/// asked for and ended — the end is heard after the reap, inside the run.
struct CountsAtEnds {
    live: std::sync::Arc<platitude_core::process::Live>,
    seen: std::sync::Mutex<Vec<(&'static str, usize)>>,
}

impl platitude_core::process::CommandObserver for CountsAtEnds {
    fn records(&self, _kept: Kept) -> bool {
        true
    }
    fn started(
        &self,
        _display: &str,
        _full: &str,
        _kept: Kept,
        _operation: Option<platitude_core::OperationId>,
    ) -> u64 {
        if let Ok(mut seen) = self.seen.lock() {
            seen.push(("asked", self.live.count()));
        }
        0
    }
    fn finished(
        &self,
        _id: u64,
        _end: platitude_core::process::CommandEnd,
        _waited: u64,
        _elapsed: u64,
        _message: &str,
    ) {
        if let Ok(mut seen) = self.seen.lock() {
            seen.push(("ended", self.live.count()));
        }
    }
}

/// A counted handle counts a git from the spawn to the reap: none when it is
/// asked for, one still as its end is heard (the child reaped), none once the
/// run has answered — and none at all for a command that never spawned. What
/// a session standing down waits out before its folder is renamed
/// (`RepoSession::stand_down`); the guard sits in the one function every
/// command runs through, so a cancelled one is counted by the same lines.
#[tokio::test]
async fn a_counted_git_runs_until_it_is_reaped_and_no_longer() {
    let live = std::sync::Arc::new(platitude_core::process::Live::default());
    let observer = std::sync::Arc::new(CountsAtEnds {
        live: std::sync::Arc::clone(&live),
        seen: std::sync::Mutex::new(Vec::new()),
    });
    let counted = |executor: GitExecutor| {
        executor
            .counted(std::sync::Arc::clone(&live))
            .observed(std::sync::Arc::clone(&observer) as _, Kept::Asked)
    };

    let ran = counted(crate::support::exec::isolated());
    bounded(
        "git version",
        ran.run(GitCommand::new().arg("version"), &CancellationToken::new()),
    )
    .await
    .expect("git answers");
    assert_eq!(live.count(), 0, "reaped and let go by the time it answers");

    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let err = bounded(
        "a cancelled ask",
        ran.run(GitCommand::new().arg("version"), &cancelled),
    )
    .await
    .expect_err("nothing runs");
    assert!(err.is_cancelled(), "{err:?}");

    let missing = counted(GitExecutor::new("pgg-no-such-program"));
    let err = bounded(
        "a program that is not there",
        missing.run(GitCommand::new().arg("version"), &CancellationToken::new()),
    )
    .await
    .expect_err("nothing spawns");
    assert!(matches!(err, GitError::GitNotFound { .. }), "{err:?}");

    assert_eq!(
        *observer.seen.lock().unwrap(),
        [
            ("asked", 0),
            ("ended", 1),
            ("asked", 0),
            ("ended", 0),
            ("asked", 0),
            ("ended", 0),
        ],
        "counted from the spawn to the reap, and only a spawn"
    );
    assert_eq!(live.count(), 0);
    bounded("idle", live.idle()).await.expect("every end told");
}

/// A shell loop that holds until `release` exists, started where git starts
/// an alias: the top of the tree. A spin, so nothing it needs is looked up
/// on the PATH git hands its shell.
#[cfg(windows)]
fn held_until(release: &std::path::Path) -> String {
    let release = release.to_string_lossy().replace('\\', "/");
    format!(
        "i=0; until [ -f \"{release}\" ]; do i=$((i+1)); [ \"$i\" -gt 200000000 ] && exit 1; done"
    )
}

/// A run held where Windows would refuse its folder: a `git commit` an
/// alias starts, waiting on its hook, standing in the tree's folder — as
/// `git lfs version` leaves `git-lfs` when it is killed. (A shell does not
/// hold its folder: MSYS opens it shared.) Counted, on a task of its own,
/// and handed over once the hook has spoken, so that git is provably
/// standing there.
#[cfg(windows)]
struct HeldOnItsHook {
    repo: TestRepo,
    live: std::sync::Arc<platitude_core::process::Live>,
    cancel: CancellationToken,
    run: tokio::task::JoinHandle<Result<platitude_core::process::GitOutput, GitError>>,
}

#[cfg(windows)]
#[expect(
    clippy::expect_used,
    reason = "test scaffolding; `allow-*-in-tests` only covers `#[test]` fns"
)]
impl HeldOnItsHook {
    async fn start() -> Self {
        let repo = TestRepo::init();
        repo.write_hook(
            "pre-commit",
            &format!(
                "printf 'started\\n'\n{}\n",
                held_until(&repo.path.join("never-released"))
            ),
        );
        // The hook's words reach stdout: git sends them to stderr.
        let held = GitCommand::new().cwd(&repo.path).args([
            "-c",
            "alias.held=!git commit --allow-empty -m held 2>&1",
            "held",
        ]);
        let live = std::sync::Arc::new(platitude_core::process::Live::default());
        let exec = crate::support::exec::isolated().counted(std::sync::Arc::clone(&live));
        let cancel = CancellationToken::new();
        let (word, spoken) = tokio::sync::oneshot::channel();
        let run = tokio::spawn({
            let cancel = cancel.clone();
            async move {
                let mut word = Some(word);
                let mut said = Vec::new();
                exec.run_streaming(held, &cancel, &mut |chunk| {
                    said.extend_from_slice(chunk);
                    if said.windows(7).any(|w| w == b"started")
                        && let Some(word) = word.take()
                    {
                        let _ = word.send(());
                    }
                })
                .await
            }
        });
        bounded("the hook's word", spoken)
            .await
            .expect("the hook speaks");
        assert_eq!(live.count(), 1, "counted while git waits on its hook");
        Self {
            repo,
            live,
            cancel,
            run,
        }
    }

    /// Waits for the count's end, then renames the folder straight away:
    /// nothing of the run may stand there by then. Judged off the count,
    /// not the run's answer — the count is what an owner standing down
    /// waits on (`RepoSession::stand_down`).
    async fn gone_with_the_count(&self) {
        bounded("the count's end", self.live.idle())
            .await
            .expect("every end told");
        let moved = self.repo.path.with_file_name("moved");
        std::fs::rename(&self.repo.path, &moved)
            .expect("nothing of the run stands in the tree's folder");
        std::fs::rename(&moved, &self.repo.path).expect("and back");
    }
}

/// A cancel ends what git started for the run, not git alone, and the
/// owner's count of running gits comes down only once that is gone too.
#[cfg(windows)]
#[tokio::test]
async fn a_cancel_ends_what_git_started_for_the_run_before_it_answers() {
    let held = HeldOnItsHook::start().await;
    held.cancel.cancel();
    held.gone_with_the_count().await;
    let ran = bounded("the run's answer", held.run)
        .await
        .expect("the run's task ends");
    assert!(ran.as_ref().is_err_and(GitError::is_cancelled), "{ran:?}");
}

/// A run dropped mid-way — its task gone, as a runtime going down takes it
/// — is ended whole all the same, and counted until it is gone.
#[cfg(windows)]
#[tokio::test]
async fn a_run_dropped_mid_way_ends_what_git_started_before_the_count_comes_down() {
    let held = HeldOnItsHook::start().await;
    held.run.abort();
    held.gone_with_the_count().await;
}

/// Whether this machine's git meets the minimum is about the machine, not
/// the code (the parse and boundary are `version::tests`), so the full gate
/// runs it (`-- --ignored ::periodic::`), not every change.
mod periodic {
    use super::*;

    #[tokio::test]
    #[ignore = "this machine's git version: not worth the pre-merge run"]
    async fn detects_a_supported_git_version() {
        let (executor, cancel) = env();
        let v = bounded("version detect", version::detect(&executor, &cancel))
            .await
            .unwrap();
        assert!(
            v.supported(),
            "dev/CI machines must have git >= {}",
            version::minimum_string()
        );
    }

    #[tokio::test]
    #[ignore = "git's --show-toplevel from a subfolder: not worth the pre-merge run"]
    async fn place_from_a_subdirectory_answers_for_the_worktree_around_it() {
        let mut repo_dir = TestRepo::init();
        repo_dir.commit_file("sub/dir/file.txt", "x\n", "nested");
        let linked = repo_dir.path.with_file_name("linked");
        repo_dir.git(&["worktree", "add", "-b", "topic", &linked.to_string_lossy()]);

        let (executor, cancel) = env();
        let deep = linked.join("sub").join("dir");
        let place = bounded("place the worktree", repo::place(&executor, &deep, &cancel))
            .await
            .unwrap();

        let real = |path: &std::path::Path| std::fs::canonicalize(path).unwrap();
        assert_eq!(real(&place.info.workdir), real(&linked));
        assert_eq!(real(&place.repo.unwrap()), real(&repo_dir.path));
    }

    /// Where the git directory is kept apart from the worktree (a submodule's),
    /// git lists the repository's own worktree by that directory. Asked about,
    /// it answers with the worktree, and with itself as the repository — what
    /// the strip lets through as the repository's own row
    /// (`strip::climbed_out_of`).
    #[tokio::test]
    #[ignore = "git's listing of a git directory kept apart: not worth the pre-merge run"]
    async fn place_answers_for_the_git_directory_the_listing_names() {
        let mut repo_dir = TestRepo::init();
        repo_dir.commit_file("a.txt", "hello\n", "initial");
        let kept = repo_dir.path.with_file_name("kept.git");
        std::fs::rename(repo_dir.path.join(".git"), &kept).unwrap();
        std::fs::write(
            repo_dir.path.join(".git"),
            format!("gitdir: {}\n", kept.display()),
        )
        .unwrap();
        let top = repo_dir.path.to_string_lossy().into_owned();
        repo_dir.git(&["config", "core.worktree", &top]);

        let (executor, cancel) = env();
        let listed = bounded(
            "the listing",
            platitude_core::worktrees::load(&executor, &repo_dir.path, &cancel),
        )
        .await
        .unwrap();
        let real = |path: &std::path::Path| std::fs::canonicalize(path).unwrap();
        let own = std::path::Path::new(&listed[0].path);
        assert_eq!(real(own), real(&kept));

        let place = bounded("place it", repo::place(&executor, own, &cancel))
            .await
            .unwrap();
        assert_eq!(real(&place.info.workdir), real(&repo_dir.path));
        assert_eq!(real(&place.repo.unwrap()), real(&kept));
    }

    /// A run that ends by itself ends nothing it started: the fsmonitor daemon
    /// git starts and leaves running on purpose runs on after the run that
    /// started it, and stops when it is told to. It never holds the tree's
    /// folder — it moves to `$HOME` and watches the tree shared for deletion
    /// (git's `fsmonitor--daemon.c`, `fsm-listen-win32.c`) — so `stop`'s
    /// answer is all the folder waits on.
    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "git's fsmonitor daemon running on and stopping when told: not worth the pre-merge run"]
    async fn a_run_that_ends_by_itself_leaves_the_daemon_it_started() {
        let repo = TestRepo::init();
        let (exec, cancel) = env();
        let daemon = |verb: &str| {
            GitCommand::new()
                .cwd(&repo.path)
                .args(["fsmonitor--daemon", verb])
        };
        bounded("the daemon's start", exec.run(daemon("start"), &cancel))
            .await
            .expect("the daemon starts");
        let running = bounded("the daemon's status", exec.run(daemon("status"), &cancel)).await;
        // Told to stop before anything is judged, so a red leaves no daemon.
        let stopped = bounded("the daemon's stop", exec.run(daemon("stop"), &cancel)).await;
        assert!(
            running.is_ok(),
            "the daemon the run left behind still runs: {running:?}"
        );
        stopped.expect("the daemon stops when told");
    }

    /// A read must leave `.git/index.lock` alone: a write dies where it cannot
    /// take it, and reads run beside writes (the queue orders only writes,
    /// `session::write`). A working-tree `git diff` refreshes the index under
    /// that lock unless the fixed arguments say not to; `--no-optional-locks`
    /// does not reach `diff`.
    #[tokio::test]
    #[ignore = "git's index refresh behind the fixed diff.autoRefreshIndex=false: not worth the pre-merge run"]
    async fn a_working_tree_read_leaves_the_index_untouched() {
        let mut repo_dir = TestRepo::init();
        repo_dir.commit_file("a.txt", "one\n", "add a");

        // Same bytes under a stat the index has not seen: the entry a refresh
        // would rewrite. Over a matching index a faulty read writes nothing.
        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(repo_dir.path.join("a.txt"))
            .expect("open the tracked file");
        // A fixed date differs from the recorded stat without reading a clock.
        file.set_times(std::fs::FileTimes::new().set_modified(std::time::SystemTime::UNIX_EPOCH))
            .expect("give it a stat the index has not seen");
        drop(file);

        let index = repo_dir.path.join(".git").join("index");
        let before = std::fs::read(&index).expect("the index the reader starts on");

        let (executor, cancel) = env();
        let out = bounded(
            "the working tree diff",
            executor.run(
                GitCommand::new()
                    .cwd(&repo_dir.path)
                    .args(["diff", "--no-ext-diff"]),
                &cancel,
            ),
        )
        .await
        .expect("the diff answers");

        assert_eq!(
            std::fs::read(&index).expect("the index the reader left"),
            before,
            "a read rewrote the index, so it held the lock a write dies on"
        );
        assert_eq!(out.stdout_utf8(), "", "a stat-only change is not a change");
    }
}

/// A blob of `size` bytes in `repo`, and its object id.
fn blob_of(repo: &mut TestRepo, size: usize) -> std::io::Result<(Vec<u8>, String)> {
    let bytes: Vec<u8> = (0..size).map(|i| (i % 251) as u8).collect();
    std::fs::write(repo.path.join("big.bin"), &bytes)?;
    let oid = repo.git(&["hash-object", "-w", "big.bin"]);
    Ok((bytes, oid))
}

/// A piped run hands its receiver every chunk, in order, through a channel
/// that holds one at a time: the read waits for room rather than dropping
/// what does not fit.
#[tokio::test(flavor = "multi_thread")]
async fn a_piped_run_hands_over_every_chunk_in_order() {
    let mut repo = TestRepo::init();
    let (bytes, oid) = blob_of(&mut repo, 2 * 1024 * 1024).expect("the blob");
    let (exec, cancel) = env();
    let (to, mut from) = tokio::sync::mpsc::channel::<Vec<u8>>(1);
    let cmd = GitCommand::new()
        .cwd(&repo.path)
        .args(["cat-file", "blob"])
        .arg(&oid);
    let gathered = tokio::spawn(async move {
        let mut gathered = Vec::new();
        while let Some(chunk) = from.recv().await {
            gathered.extend_from_slice(&chunk);
        }
        gathered
    });
    exec.run_piped(cmd, &cancel, &to)
        .await
        .expect("the piped run");
    drop(to);
    assert!(gathered.await.expect("the receiver") == bytes);
}

/// A receiver that takes one chunk and goes ends the run, failed, and git
/// with it: git, blocked on output nobody reads, still holds its stderr
/// open, and the read waits on neither.
#[tokio::test(flavor = "multi_thread")]
async fn a_piped_run_ends_with_git_when_its_receiver_goes() {
    let mut repo = TestRepo::init();
    let (_, oid) = blob_of(&mut repo, 32 * 1024 * 1024).expect("the blob");
    let (exec, cancel) = env();
    let (to, mut from) = tokio::sync::mpsc::channel::<Vec<u8>>(1);
    let cmd = GitCommand::new()
        .cwd(&repo.path)
        .args(["cat-file", "blob"])
        .arg(&oid);
    let receiver = async move {
        assert!(from.recv().await.is_some(), "a first chunk");
        drop(from);
    };
    let (ran, ()) = tokio::join!(exec.run_piped(cmd, &cancel, &to), receiver);
    assert!(
        matches!(ran, Err(GitError::Io { .. })),
        "the run ends as its receiver goes: {ran:?}"
    );
}
