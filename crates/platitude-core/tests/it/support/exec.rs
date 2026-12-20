//! What a test runs git with: an executor, a token, and the observer that
//! watches what went out.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use platitude_core::OperationId;
use platitude_core::process::{CommandEnd, CommandObserver, GitExecutor, Kept};
use tokio_util::sync::CancellationToken;

/// No fsync (the repositories are throwaway), no auto-gc mid-test.
const KNOBS: [(&str, &str); 2] = [("core.fsync", "none"), ("gc.auto", "0")];

/// Where the shared executor's `--global` file and XDG folder are: a folder
/// nobody makes, so git reads nothing there and a `--global` write through
/// it fails (a test that writes one has its own — [`isolated_global`]).
fn nowhere() -> PathBuf {
    super::temp::root().join(".no-config")
}

/// The gpg home a signature read starts its gpg in: none at all, so the
/// verdict is the commit's alone (`E` for a key no keyring holds, read in
/// the same time as with a home) and no keyring, agent or keyboxd of the
/// machine's own — which can hang on a socket left behind — is reached.
pub fn no_gpg_home() -> (OsString, OsString) {
    (
        OsString::from("GNUPGHOME"),
        nowhere().join("gnupg").into_os_string(),
    )
}

/// Configuration from no file outside the repository: [`KNOBS`] travel in
/// the environment (`GIT_CONFIG_COUNT`, git 2.31), since a file needs a
/// folder, and one shared by the suite would be a static never dropped —
/// left under `target/tmp` by every run. Also for a git a test runs by
/// hand, outside any executor.
pub fn isolated_env() -> Vec<(OsString, OsString)> {
    let mut env = vec![
        (
            OsString::from("GIT_CONFIG_GLOBAL"),
            nowhere().join("global-config").into_os_string(),
        ),
        (OsString::from("GIT_CONFIG_NOSYSTEM"), OsString::from("1")),
        (
            OsString::from("XDG_CONFIG_HOME"),
            nowhere().into_os_string(),
        ),
        no_gpg_home(),
        super::temp::ceiling(),
        (
            OsString::from("GIT_CONFIG_COUNT"),
            OsString::from(KNOBS.len().to_string()),
        ),
    ];
    for (i, (key, value)) in KNOBS.iter().enumerate() {
        env.push((
            OsString::from(format!("GIT_CONFIG_KEY_{i}")),
            OsString::from(key),
        ));
        env.push((
            OsString::from(format!("GIT_CONFIG_VALUE_{i}")),
            OsString::from(value),
        ));
    }
    env
}

/// The git a bare `git` names on this machine (`process::path_git`), walked
/// once for the suite as the application walks it once for a run: what
/// every executor here spawns.
pub fn path_git() -> OsString {
    static FOUND: std::sync::OnceLock<OsString> = std::sync::OnceLock::new();
    FOUND.get_or_init(platitude_core::process::path_git).clone()
}

/// The git binary itself, for probes that measure its own process: PATH's
/// git asked where its programs live (`git --exec-path` — git's install
/// puts a copy of itself there), so a launcher first on PATH (Git for
/// Windows' `cmd\git.exe`) is not what gets measured. [`path_git`] where
/// that names no file.
pub fn body_git() -> OsString {
    static FOUND: std::sync::OnceLock<OsString> = std::sync::OnceLock::new();
    FOUND
        .get_or_init(|| {
            let asked = path_git();
            let file = if cfg!(windows) { "git.exe" } else { "git" };
            std::process::Command::new(&asked)
                .arg("--exec-path")
                .output()
                .ok()
                .filter(|out| out.status.success())
                .map(|out| PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()).join(file))
                .filter(|body| body.is_file())
                .map_or(asked, PathBuf::into_os_string)
        })
        .clone()
}

/// An executor on [`path_git`] with nothing else set: what the ones here
/// are built on.
fn raw() -> GitExecutor {
    GitExecutor::new(path_git())
}

/// What a command that asks its caller last of all before git
/// (`commit::commit`'s `held`) is handed by a test that holds it to nothing.
pub fn unheld() -> std::future::Ready<Result<(), platitude_core::error::GitError>> {
    std::future::ready(Ok(()))
}

/// git run in `dir` by another program than the session's — another git
/// beside it, run as a test runs its own ([`isolated_env`]), committing as
/// `Other Program`; its output, trimmed.
pub fn beside(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .envs(isolated_env())
        .env("GIT_AUTHOR_NAME", "Other Program")
        .env("GIT_AUTHOR_EMAIL", "other@example.com")
        .env("GIT_COMMITTER_NAME", "Other Program")
        .env("GIT_COMMITTER_EMAIL", "other@example.com")
        .output()
        .expect("spawn git");
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Git executor for integration tests. One on [`path_git`] alone reads the
/// host's configuration, for a test that means to.
/// Without the isolation the host's config leaks in: a permission warning
/// about `~/.config/git/ignore` lands on stderr, and a nothing-to-commit or
/// an empty revert reads red.
///
/// The stock budget is raised to the suite's overall backstop: the
/// everyday cap would decide by load (`wait.rs`), and a wedged git must
/// still fail a test that awaits the executor directly, with no `Patience`.
/// `OVERALL_BUDGET` is a floor no load breaks — only a livelock reaches it.
/// A command's own cap (`GitCommand::timeout`) still binds it; the stock
/// one is what every command that names none runs on, `repo::open`'s probe
/// included. The write queue's local lane is outside this lift: it drops
/// the stock budget altogether, so a test waiting on a write is named red
/// by `Patience` / `bounded`.
pub fn isolated() -> GitExecutor {
    raw()
        .with_stock_timeout(super::wait::OVERALL_BUDGET)
        .with_env(isolated_env())
}

/// An executor and a token nothing ever cancels.
pub fn env() -> (GitExecutor, CancellationToken) {
    (isolated(), CancellationToken::new())
}

/// [`isolated`] with `extra` set besides — `GitExecutor::with_env` replaces
/// the whole set, so an executor that adds one goes through here.
pub fn isolated_with(extra: &[(&str, &str)]) -> GitExecutor {
    let mut env = isolated_env();
    env.extend(
        extra
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value))),
    );
    raw()
        .with_stock_timeout(super::wait::OVERALL_BUDGET)
        .with_env(env)
}

/// [`isolated`] with every commit and reflog line it writes dated `stamp`
/// (`GIT_AUTHOR_DATE` / `GIT_COMMITTER_DATE`): writes made in one second on
/// purpose, where a second boundary would decide the answer.
pub fn dated(stamp: &str) -> GitExecutor {
    isolated_with(&[("GIT_AUTHOR_DATE", stamp), ("GIT_COMMITTER_DATE", stamp)])
}

/// [`isolated`] with git's progress shown at once (`GIT_PROGRESS_DELAY=0`)
/// rather than after two seconds: a slow command's progress, on any
/// machine.
pub fn progress_at_once() -> GitExecutor {
    isolated_with(&[("GIT_PROGRESS_DELAY", "0")])
}

/// The same pair, reporting every invocation to `observer`.
///
/// `kept` is the caller's to say: a test of the command log wants
/// `Kept::Asked`, a test that a background read stays out of the log wants
/// another. `records()` is asked against it.
pub fn observed_env(
    observer: Arc<dyn CommandObserver>,
    kept: Kept,
) -> (GitExecutor, CancellationToken) {
    (
        isolated().observed(observer, kept),
        CancellationToken::new(),
    )
}

/// Every command the executor reported: the display line and how it
/// ended, in the order the commands ran. For tests that pin how specific
/// reads land in the command log.
#[derive(Default)]
pub struct Log(pub Mutex<Vec<(String, Option<CommandEnd>)>>);

impl Log {
    /// Every row's display, in the order they ran.
    pub fn displays(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .map(|(display, _)| display.clone())
            .collect()
    }

    /// The ends of the rows whose display carries every one of `needles`.
    pub fn ends_of(&self, needles: &[&str]) -> Vec<CommandEnd> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter(|(display, _)| needles.iter().all(|n| display.contains(n)))
            .filter_map(|(_, end)| *end)
            .collect()
    }
}

impl CommandObserver for Log {
    fn records(&self, _kept: Kept) -> bool {
        true
    }
    fn started(
        &self,
        display: &str,
        _full: &str,
        _kept: Kept,
        _operation: Option<OperationId>,
    ) -> u64 {
        let mut rows = self.0.lock().unwrap();
        rows.push((display.to_string(), None));
        rows.len() as u64 - 1
    }
    fn finished(
        &self,
        id: u64,
        end: CommandEnd,
        _waited_ms: u64,
        _elapsed_ms: u64,
        _message: &str,
    ) {
        let mut rows = self.0.lock().unwrap();
        if let Some(row) = rows.get_mut(id as usize) {
            row.1 = Some(end);
        }
    }
}

/// [`observed_env`] watched by a fresh [`Log`], with `Kept::Asked`.
pub fn logged() -> (GitExecutor, Arc<Log>, CancellationToken) {
    let log = Arc::new(Log::default());
    let (exec, cancel) = observed_env(log.clone(), Kept::Asked);
    (exec, log, cancel)
}

/// [`isolated`] with `--global` pointed at a file of the caller's own
/// (`TestRepo::global_config`), for reads and writes that reach outside a
/// repository: [`isolated`] names no file there.
pub fn isolated_global(global_config: &Path) -> GitExecutor {
    raw()
        .with_stock_timeout(super::wait::OVERALL_BUDGET)
        .with_env(vec![
            (
                OsString::from("GIT_CONFIG_GLOBAL"),
                global_config.to_path_buf().into_os_string(),
            ),
            (OsString::from("GIT_CONFIG_NOSYSTEM"), OsString::from("1")),
            (
                OsString::from("XDG_CONFIG_HOME"),
                nowhere().into_os_string(),
            ),
            no_gpg_home(),
            super::temp::ceiling(),
        ])
}

/// [`isolated_global`] watched by a fresh [`Log`], with `Kept::Asked`.
pub fn logged_global(global_config: &Path) -> (GitExecutor, Arc<Log>, CancellationToken) {
    let log = Arc::new(Log::default());
    let exec = isolated_global(global_config).observed(log.clone(), Kept::Asked);
    (exec, log, CancellationToken::new())
}

/// For the reads whose exit code depends on what the machine happens to
/// have configured: whichever way they answered, they answered.
#[track_caller]
pub fn assert_answered(reads: &[CommandEnd], what: &str) {
    assert!(!reads.is_empty(), "{what}: nothing was read at all");
    assert!(
        reads.iter().all(|e| matches!(e, CommandEnd::Answered(_))),
        "{what}: the log raises itself over an answer: {reads:?}"
    );
}

/// Collects every [`CommandEnd`] the executor reports, for tests that read
/// exit codes off the command-log path (`GitExecutor::observed`).
#[derive(Default)]
pub struct Ends(pub Mutex<Vec<CommandEnd>>);

impl CommandObserver for Ends {
    fn records(&self, _kept: Kept) -> bool {
        true
    }
    fn started(
        &self,
        _display: &str,
        _full: &str,
        _kept: Kept,
        _operation: Option<OperationId>,
    ) -> u64 {
        0
    }
    fn finished(
        &self,
        _id: u64,
        end: CommandEnd,
        _waited_ms: u64,
        _elapsed_ms: u64,
        _message: &str,
    ) {
        self.0.lock().unwrap().push(end);
    }
}

/// The same, keeping what git *said* with each end.
///
/// A stop that is an answer comes back as a landing, so the command log is
/// the only place its words reach (デザイン規約 §git が言ったことを読む場所).
#[derive(Default)]
pub struct Said(pub Mutex<Vec<(CommandEnd, String)>>);

impl Said {
    /// The message of the first row that ended this way, if any.
    pub fn message_of(&self, end: CommandEnd) -> Option<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .find(|(seen, _)| *seen == end)
            .map(|(_, said)| said.clone())
    }
}

impl CommandObserver for Said {
    fn records(&self, _kept: Kept) -> bool {
        true
    }
    fn started(
        &self,
        _display: &str,
        _full: &str,
        _kept: Kept,
        _operation: Option<OperationId>,
    ) -> u64 {
        0
    }
    fn finished(
        &self,
        _id: u64,
        end: CommandEnd,
        _waited_ms: u64,
        _elapsed_ms: u64,
        message: &str,
    ) {
        self.0.lock().unwrap().push((end, message.to_string()));
    }
}
