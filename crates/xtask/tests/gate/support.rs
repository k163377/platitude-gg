//! The throwaway repository every test gates in: a miniature of the
//! workspace, its seat, and the runner run against it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::wait::{Budget, LOOK_AGAIN, Wait};

pub const XTASK: &str = env!("CARGO_BIN_EXE_xtask");
static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// `xtask`'s `yard::BASE`, spelled again because an integration binary
/// cannot read the runner's modules (`yard::tests` holds the two equal).
/// The day-old sweep looks only under it, so a sandbox whose removal
/// failed is still taken away.
const YARD: &str = "pgg-tests";

/// `xtask`'s `temp::place()`, spelled again for the same reason, with
/// `tree::primary_root`'s walk: the primary checkout's `target/tmp`, found
/// from the tree this suite was built in, or the container's own temp
/// folder (`linux::environment::IN_CONTAINER`).
fn temp_root() -> PathBuf {
    if std::env::var_os("PGGDEV_IN_CONTAINER").is_some() {
        return std::env::temp_dir();
    }
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the suite sits two folders under the workspace");
    let primary = primary_of(workspace).unwrap_or_else(|| workspace.to_path_buf());
    let root = primary.join("target").join("tmp");
    std::path::absolute(&root).unwrap_or(root)
}

/// The checkout whose `.git` is a directory, at `from` or above it; a
/// linked worktree's `.git` file names it.
fn primary_of(from: &Path) -> Option<PathBuf> {
    let mut at = from;
    loop {
        let dot_git = at.join(".git");
        if dot_git.is_dir() {
            return Some(at.to_path_buf());
        }
        if dot_git.is_file() {
            let text = std::fs::read_to_string(&dot_git).ok()?;
            let named = text
                .lines()
                .find_map(|line| line.trim().strip_prefix("gitdir:"))?;
            let root = Path::new(named.trim()).ancestors().nth(3)?.to_path_buf();
            return root.join(".git").is_dir().then_some(root);
        }
        at = at.parent()?;
    }
}

/// The steps every gate runs regardless of the diff.
pub const ALWAYS: [&str; 8] = [
    "structure",
    "waits",
    "versions",
    "docs",
    "wrap",
    "relied-messages",
    "verbs",
    "fmt",
];

/// Runs a command, retrying while the kernel answers that somebody still
/// holds its image open for writing (`ETXTBSY`).
///
/// A neighbour test forking mid-copy holds a published runner's write
/// description until its child's `execve`: `tests/gate/landing.rs` puts the
/// runner into the seat's build slot with `fs::copy`, and
/// `land_steps_out_of_the_build_slot_the_gate_builds_into` went red by turns
/// on `Text file busy`. Every exec of such a runner comes through here
/// (`Sandbox::gate` / `land_from`). Every attempt is the real run; the
/// retries run under the suite's budget, and an image still busy at the end
/// reaches the caller as a failure. Net (Linux only):
/// `a_runner_held_open_for_writing_is_run_once_the_handle_goes`.
pub fn output_past_a_busy_image(
    command: &mut Command,
    on_busy: impl FnOnce(),
) -> std::io::Result<std::process::Output> {
    let mut wait = Wait::new("the runner's image", Budget::SUITE, LOOK_AGAIN);
    let mut on_busy = Some(on_busy);
    loop {
        let answer = command.output();
        let busy = match &answer {
            Err(error) if error.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                error.to_string()
            }
            _ => return answer,
        };
        if let Some(notify) = on_busy.take() {
            notify();
        }
        wait.saw(busy);
        if let Err(expired) = wait.look_again("the image to come free") {
            return Err(std::io::Error::new(
                std::io::ErrorKind::ExecutableFileBusy,
                expired.to_string(),
            ));
        }
    }
}

pub struct Sandbox {
    pub root: PathBuf,
    gitconfig: PathBuf,
    fake_log: PathBuf,
    /// The primary checkout, on main.
    pub repo: PathBuf,
    /// A worktree on `worktree-a`, the seat under test.
    pub seat: PathBuf,
}

impl Sandbox {
    pub fn new(name: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root = temp_root()
            .join(YARD)
            .join(format!("gate-{name}-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&root).expect("temp root");
        let gitconfig = root.join("gitconfig");
        std::fs::write(
            &gitconfig,
            // No maintenance of git's own after a commit: a process more
            // for each, packing refs when it likes (what a pack does to the
            // hook's record is `hook.rs`'s to ask, by its own `pack-refs`).
            "[user]\n\tname = Gate Test\n\temail = gate@example.com\n\
             [init]\n\tdefaultBranch = main\n[commit]\n\tgpgsign = false\n\
             [core]\n\tautocrlf = false\n[maintenance]\n\tauto = false\n",
        )
        .expect("gitconfig");
        let sandbox = Self {
            repo: root.join("repo"),
            seat: root.join("seat-a"),
            fake_log: root.join("ran.txt"),
            root,
            gitconfig,
        };
        sandbox.seed();
        sandbox
    }

    pub fn env(&self, command: &mut Command) {
        command
            .env("GIT_CONFIG_GLOBAL", &self.gitconfig)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            // The sandbox stands inside the primary checkout: git in a
            // folder of it that holds no repository must not find main.
            .env("GIT_CEILING_DIRECTORIES", temp_root())
            .env("LC_ALL", "C")
            .env("PGGDEV_GATE_FAKE_LOG", &self.fake_log)
            .env_remove("PGGDEV_GATE_FAKE_FAIL")
            .env_remove("PGGDEV_GATE_FAKE_FAIL_AFTER")
            .env_remove("PGGDEV_GATE_FAKE_HOLD")
            .env_remove("PGGDEV_GATE_FAKE_EDIT")
            .env_remove("PGGDEV_GATE_SKIP")
            // A gate running this suite marks its children as under its
            // ticket; the runners here must not inherit that. Spelled out
            // (this crate cannot read the runner's modules); `budget::tests`
            // holds the spellings equal.
            .env_remove("PGGDEV_BUDGET_HELD")
            // The gate answers only for a session's git, so the sandbox is
            // a session's whether or not the run that started it is.
            .env("CLAUDECODE", "1")
            // Which session a sandbox's git is, a test says: the hook writes
            // down whose a branch is, and the session running this suite
            // would lend its own id to every branch made here. Codex's id
            // is a session's mark besides, which a git a test runs as the
            // user's must not carry.
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CODEX_THREAD_ID")
            // The desktop app's session settles a claim as surely as the
            // session id (`seats::claim`): left in, it would make every
            // session a test names one conversation.
            .env_remove("CLAUDE_CODE_HOST_SESSION_ID")
            // Where a landing looks for a session's transcript: the
            // sandbox's own, never the user's.
            .env("CLAUDE_CONFIG_DIR", self.claude_config());
    }

    /// The sandbox's stand-in for Claude Code's config directory.
    pub fn claude_config(&self) -> PathBuf {
        self.root.join("claude-config")
    }

    pub fn git(&self, dir: &Path, args: &[&str], extra: &[(&str, &str)]) -> Result<String, String> {
        let mut command = Command::new("git");
        command.arg("-C").arg(dir).args(args);
        self.env(&mut command);
        for (key, value) in extra {
            command.env(key, value);
        }
        let output = command.output().expect("spawn git");
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if output.status.success() {
            Ok(stdout)
        } else {
            Err(format!("{stdout}\n{stderr}"))
        }
    }

    pub fn git_ok(&self, dir: &Path, args: &[&str]) -> String {
        self.git(dir, args, &[])
            .unwrap_or_else(|e| panic!("git {} in {}: {e}", args.join(" "), dir.display()))
    }

    /// Runs `cargo xtask gate …` against `dir`; answers (success, output).
    pub fn gate(&self, dir: &Path, args: &[&str], extra: &[(&str, &str)]) -> (bool, String) {
        let mut command = Command::new(XTASK);
        command.arg("gate").args(args).arg("--dir").arg(dir);
        self.env(&mut command);
        for (key, value) in extra {
            command.env(key, value);
        }
        let output = output_past_a_busy_image(&mut command, || {}).expect("spawn xtask");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        (output.status.success(), text)
    }

    pub fn gate_ok(&self, dir: &Path, args: &[&str]) -> String {
        let (ok, text) = self.gate(dir, args, &[]);
        assert!(ok, "gate {} failed:\n{text}", args.join(" "));
        text
    }

    /// `cargo xtask land <branch>` run from the primary; answers
    /// (success, output).
    pub fn land(&self, branch: &str) -> (bool, String) {
        self.land_from(Path::new(XTASK), branch)
    }

    /// The same landing under `session`'s mark (whose claim the seat is
    /// decides whether it is handed back). Set explicitly, or a session
    /// running this suite would lend its own id.
    pub fn land_as(&self, branch: &str, session: &str) -> (bool, String) {
        self.landing(Path::new(XTASK), branch, Some(session), &[])
    }

    /// The same, with `extra` in the landing's environment — the gate's
    /// fakes (`PGGDEV_GATE_FAKE_FAIL`), for a landing that has to go red.
    pub fn land_as_with(
        &self,
        branch: &str,
        session: &str,
        extra: &[(&str, &str)],
    ) -> (bool, String) {
        self.landing(Path::new(XTASK), branch, Some(session), extra)
    }

    /// The same landing run from a given binary — a copy in a tree's own
    /// build slot, for the landing that has to write that slot.
    pub fn land_from(&self, binary: &Path, branch: &str) -> (bool, String) {
        self.landing(binary, branch, None, &[])
    }

    fn landing(
        &self,
        binary: &Path,
        branch: &str,
        session: Option<&str>,
        extra: &[(&str, &str)],
    ) -> (bool, String) {
        let mut command = Command::new(binary);
        command
            .args(["land", branch, "--dir"])
            .arg(&self.repo)
            .current_dir(&self.repo);
        self.env(&mut command);
        if let Some(session) = session {
            command.env("CLAUDE_CODE_SESSION_ID", session);
            command.env_remove("CLAUDE_PID");
        }
        for (key, value) in extra {
            command.env(key, value);
        }
        let output = output_past_a_busy_image(&mut command, || {}).expect("spawn xtask");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        (output.status.success(), text)
    }

    /// The steps run since the last look, and the look empties the log.
    pub fn ran(&self) -> BTreeSet<String> {
        let text = std::fs::read_to_string(&self.fake_log).unwrap_or_default();
        let _ = std::fs::remove_file(&self.fake_log);
        text.lines().map(str::to_string).collect()
    }

    /// The ledger the newest gate run left in this tree, as `(side, id,
    /// outcome)` (`gate::record::ledger`).
    pub fn ledger(&self, dir: &Path) -> Vec<(String, String, String)> {
        Self::newest_ledger(dir)
            .into_iter()
            .map(|row| (row[0].clone(), row[1].clone(), row[2].clone()))
            .collect()
    }

    /// When the step `id` started and how long it ran, in the whole
    /// milliseconds that ledger keeps.
    pub fn ledger_times(&self, dir: &Path, id: &str) -> (u64, u64) {
        let rows = Self::newest_ledger(dir);
        let row = rows
            .iter()
            .find(|row| row[1] == id)
            .unwrap_or_else(|| panic!("no row for {id}: {rows:?}"));
        let ms = |column: usize| row[column].parse().expect("whole milliseconds");
        (ms(5), ms(6))
    }

    /// The rows of the newest ledger, by its columns.
    ///
    /// Newest by mtime, not by name: runs are filed `<epoch>-<pid>`, two
    /// gates of one test share a second, and pids sort as text (`10236`
    /// before `9999`).
    fn newest_ledger(dir: &Path) -> Vec<Vec<String>> {
        let runs = dir.join("target").join("gate-runs");
        let mut names: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&runs)
            .unwrap_or_else(|e| panic!("{}: {e}", runs.display()))
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.to_string_lossy().ends_with(".units.tsv"))
            .map(|path| {
                let wrote = path
                    .metadata()
                    .and_then(|meta| meta.modified())
                    .unwrap_or(std::time::UNIX_EPOCH);
                (wrote, path)
            })
            .collect();
        names.sort();
        let (_, newest) = names.last().expect("a ledger beside the record");
        std::fs::read_to_string(newest)
            .expect("the ledger")
            .lines()
            .skip(1)
            .map(|line| line.split('\t').map(str::to_string).collect())
            .collect()
    }

    /// The steps handed `--no-build` since the last look, from the
    /// runner's own file beside the fake log (`gate::runner`).
    pub fn told_not_to_build(&self) -> BTreeSet<String> {
        let path = PathBuf::from(format!("{}.no-build", self.fake_log.display()));
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let _ = std::fs::remove_file(&path);
        text.lines().map(str::to_string).collect()
    }

    /// What a hook prints for `payload`, through the binary the harness
    /// runs. Empty is a hook's way of saying it has no objection.
    pub fn hook(&self, event: &str, payload: &str) -> String {
        self.hook_with(event, payload, &[])
    }

    /// The same, with `extra` set in the hook's environment — as Claude
    /// Code hands a hook its own (the desktop app's session, say).
    pub fn hook_with(&self, event: &str, payload: &str, extra: &[(&str, &str)]) -> String {
        let file = self.root.join(format!(
            "{event}-{}.json",
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::write(&file, payload).expect("payload");
        let mut command = Command::new(XTASK);
        command
            .args(["hook", event])
            .stdin(std::process::Stdio::from(
                std::fs::File::open(&file).expect("payload open"),
            ));
        command.current_dir(&self.repo);
        self.env(&mut command);
        // The session id is the payload's, not that of a session running this suite.
        command.env_remove("CLAUDE_CODE_SESSION_ID");
        command.env_remove("CLAUDE_PID");
        command.envs(extra.iter().copied());
        let output = output_past_a_busy_image(&mut command, || {}).expect("spawn xtask");
        assert!(
            output.status.success(),
            "hook {event} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// The SessionEnd hook of `session`, sitting in `dir`: what a session
    /// ended for good is handed, and every open one as the machine sleeps.
    pub fn session_end(&self, dir: &Path, session: &str) -> String {
        self.hook(
            "session-end",
            &format!(
                "{{\"session_id\":\"{session}\",\"cwd\":\"{}\",\
                 \"hook_event_name\":\"SessionEnd\",\"reason\":\"other\"}}",
                dir.display().to_string().replace('\\', "/")
            ),
        )
    }

    pub fn write(&self, dir: &Path, relative: &str, text: &str) {
        let path = dir.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("parent");
        }
        std::fs::write(&path, text).expect("write");
    }

    /// The core's leaf module `refs` rewritten with a unit test of its
    /// own: the smallest change that owes the core's unit tests and
    /// nothing beside them. A distinct `n` per test keeps two tests'
    /// commits from being one object.
    pub fn write_refs(&self, dir: &Path, n: u32) {
        self.write(
            dir,
            "crates/platitude-core/src/refs.rs",
            &format!(
                "pub fn refs() {{ let _ = {n}; }}\n#[cfg(test)]\nmod tests {{\n    #[test]\n    \
                 fn t() {{}}\n}}\n"
            ),
        );
    }

    /// The pane every line shows (`Main` composes it), rewritten `n` wide:
    /// a QML change that owes the registered line.
    pub fn write_pane(&self, dir: &Path, n: u32) {
        self.write(
            dir,
            "crates/platitude-app/src/ui/StashPane.qml",
            &format!("Item {{\n    width: {n}\n    property var model: StashModel\n}}\n"),
        );
    }

    pub fn commit_all(&self, dir: &Path, message: &str, extra: &[(&str, &str)]) -> String {
        self.git_ok(dir, &["add", "-A"]);
        self.git(dir, &["commit", "-q", "-m", message], extra)
            .unwrap_or_else(|e| panic!("commit {message:?}: {e}"));
        self.git_ok(dir, &["rev-parse", "HEAD"])
    }

    pub fn head(&self, dir: &Path) -> String {
        self.git_ok(dir, &["rev-parse", "HEAD"])
    }

    /// A run on the board under `seat`, put up `at` milliseconds since
    /// the epoch, as verify-ui leaves one; answers the run's file.
    pub fn put_up(&self, seat: &str, label: &str, at: u128) -> PathBuf {
        let board = self.repo.join(".shots");
        for dir in ["img", "runs"] {
            std::fs::create_dir_all(board.join(dir)).expect("the board");
        }
        let stem = format!("{at}-{seat}-shot");
        let png = format!("img/{stem}-0-app.png");
        std::fs::write(board.join(&png), b"png").expect("the picture");
        let run = board.join("runs").join(format!("{stem}.tsv"));
        std::fs::write(
            &run,
            format!(
                "label\t{label}\nverb\tv\nseat\t{seat}\nat\t{at}\nshot\t{png}\tapp.png\t1\t1\t\n"
            ),
        )
        .expect("the run");
        run
    }

    /// A worktree under the roster's directory (`.claude/worktrees/<name>`)
    /// on a new `branch` at main's tip — a seat when `name` is a roster
    /// letter, a tree beside the seats otherwise.
    pub fn roster_tree(&self, name: &str, branch: &str) -> PathBuf {
        let path = self.repo.join(".claude/worktrees").join(name);
        let spelled = path.display().to_string().replace('\\', "/");
        self.git_ok(
            &self.repo,
            &["worktree", "add", "-q", "-b", branch, &spelled, "main"],
        );
        path
    }

    pub fn main_sha(&self) -> String {
        self.git_ok(&self.repo, &["rev-parse", "main"])
    }

    /// A miniature of the workspace, committed once on main.
    fn seed(&self) {
        std::fs::create_dir_all(&self.repo).expect("repo dir");
        self.git_ok(&self.repo, &["init", "-q", "-b", "main"]);
        // As in the checkout the sandbox stands for: the trees under the
        // roster's directory are nobody's change to main.
        let exclude = self.repo.join(".git").join("info").join("exclude");
        std::fs::create_dir_all(exclude.parent().expect("info")).expect("info dir");
        std::fs::write(&exclude, ".claude/worktrees/\n").expect("exclude");
        for (path, text) in SEED {
            self.write(&self.repo, path, text);
        }
        self.write(
            &self.repo,
            ".githooks/reference-transaction",
            &checked_in_hook(),
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                self.repo.join(".githooks/reference-transaction"),
                std::fs::Permissions::from_mode(0o755),
            )
            .expect("chmod");
        }
        self.commit_all(&self.repo, "seed", &[("PGGDEV_GATE_SKIP", "1")]);
        self.install_and_seat();
    }

    /// The hook on the primary checkout and the seat worktree beside it —
    /// the shape every test starts from.
    ///
    /// The seat is made past the hook: git runs it for every state of every
    /// transaction the new worktree takes, each a shell of its own, and for
    /// a branch a git with no session makes it writes nothing down — the
    /// state every test starts from is the same either way, and through the
    /// hook those shells are most of what a sandbox costs to stand up. What
    /// the hook does when a branch is made is `hook.rs`'s to ask.
    fn install_and_seat(&self) {
        let (ok, text) = self.gate(&self.repo, &["install"], &[]);
        assert!(ok, "install: {text}");
        let seat = self.seat.display().to_string().replace('\\', "/");
        let unhooked = format!(
            "core.hooksPath={}",
            self.root
                .join("no-hooks")
                .display()
                .to_string()
                .replace('\\', "/")
        );
        self.git_ok(
            &self.repo,
            &[
                "-c",
                &unhooked,
                "worktree",
                "add",
                "-q",
                "-b",
                "worktree-a",
                &seat,
                "main",
            ],
        );
        let _ = self.ran();
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = self.git(
            &self.repo,
            &["worktree", "remove", "--force", "seat-a"],
            &[],
        );
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The miniature's files, as `Sandbox::seed` commits them on main.
const SEED: &[(&str, &str)] = &[
    ("Cargo.toml", "[workspace]\n"),
    ("Cargo.lock", "# lock\n"),
    // A landing steps out of the build slot under here; what it
    // leaves is nobody's uncommitted change.
    (".gitignore", "/target\n"),
    ("deny.toml", "[bans]\n"),
    ("rust-toolchain.toml", "[toolchain]\nchannel = \"stable\"\n"),
    ("ci/linux/Dockerfile", "FROM ubuntu\n"),
    (".qt-version", "6.10.3\n"),
    (
        "crates/platitude-core/src/lib.rs",
        "pub mod refs;\npub mod stash;\npub mod version;\n",
    ),
    (
        "crates/platitude-core/src/version.rs",
        "/// The oldest git.\npub const MINIMUM_GIT: (u32, u32) = (1, 2);\n",
    ),
    (
        "crates/platitude-core/src/stash.rs",
        "pub fn stash() {}\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn t() { stash() }\n}\n",
    ),
    (
        "crates/platitude-core/src/refs.rs",
        "pub fn refs() {}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n",
    ),
    (
        "crates/platitude-core/tests/it/main.rs",
        "mod support;\nmod refs_integration;\nmod stash_integration;\n",
    ),
    (
        "crates/platitude-core/tests/it/support/mod.rs",
        "pub fn repo() {}\n",
    ),
    (
        "crates/platitude-core/tests/it/stash_integration.rs",
        "use crate::support;\nuse platitude_core::stash;\n#[test]\nfn s() { support::repo(); stash::stash() }\n",
    ),
    (
        "crates/platitude-core/tests/it/refs_integration.rs",
        "use crate::support;\nuse platitude_core::refs;\n#[test]\nfn r() { support::repo(); refs::refs() }\n",
    ),
    (
        "crates/platitude-app/src/main.rs",
        "mod models;\nfn main() {}\n",
    ),
    (
        "crates/platitude-app/src/models.rs",
        "use platitude_core::stash;\npub struct StashModel;\n#[qobject]\nimpl StashModel {}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn m() {}\n}\n",
    ),
    (
        // Reads the singleton, as product components do: no run
        // names a singleton, so only a reader puts it in reach.
        "crates/platitude-app/src/ui/Main.qml",
        "Item {\n    spacing: Theme.gap\n    StashPane {}\n}\n",
    ),
    (
        "crates/platitude-app/src/ui/StashPane.qml",
        "Item {\n    property var model: StashModel\n}\n",
    ),
    (
        "crates/platitude-app/src/ui/Theme.qml",
        "pragma Singleton\nQtObject {}\n",
    ),
    (
        "crates/platitude-app/src/ui/qmldir",
        "module platitude.ui\nsingleton Theme 1.0 Theme.qml\nMain 1.0 Main.qml\n",
    ),
    ("crates/platitude-app/src/auto/Driver.qml", "Item {}\n"),
    (
        "crates/xtask/src/main.rs",
        "mod demo;\nmod qmltest;\nmod seats;\nmod verify;\nfn main() {}\n",
    ),
    (
        "crates/xtask/src/seats.rs",
        "#[cfg(test)]\nmod tests {\n    #[test]\n    fn x() {}\n}\n",
    ),
    ("crates/xtask/src/qmltest/mod.rs", "pub fn run() {}\n"),
    // The harness's Rust half: the fixtures a run stands on and the
    // judgment it is held to, which every verify step reads.
    ("crates/xtask/src/demo/mod.rs", "pub fn build() {}\n"),
    ("crates/xtask/src/verify/mod.rs", "pub fn judge() {}\n"),
    // The one registered line promises the pane every line stands up
    // (the `*` row): a change to the pane is one some line is evidence of.
    (
        "crates/xtask/verb-lines.txt",
        "# lines\n*\tStashPane\nstash --preset basic\t-\n",
    ),
    // The line runs on the container too, so every test sees both
    // sides' verb blocks.
    (
        "crates/xtask/verb-tiers.txt",
        "fonts\tstash --preset basic\t-\tthe sandbox's line on both sides\n",
    ),
    ("internal-docs/notes.md", "# notes\n"),
];

/// The checked-in hook with its verdict line pointed at this binary, so
/// the script's own structure is what runs in the sandbox.
fn checked_in_hook() -> String {
    let checked_in = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join(".githooks")
        .join("reference-transaction");
    let xtask = XTASK.replace('\\', "/");
    let script = std::fs::read_to_string(&checked_in)
        .unwrap_or_else(|e| panic!("{}: {e}", checked_in.display()))
        .replace(
            "exec cargo run --quiet -p xtask --profile hooks -- gate verdict",
            &format!("exec \"{xtask}\" gate verdict"),
        );
    assert!(
        script.contains(&format!("exec \"{xtask}\"")),
        "the checked-in hook no longer spells the line the tests replace"
    );
    script
}

pub fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

/// A sandbox with one line of each tier the whole gate adds, the tables
/// stamped and on main: a row added to the registry is itself a line the
/// gate owes, and not what the tests on this sandbox measure.
pub fn tiered(name: &str) -> Sandbox {
    let sb = Sandbox::new(name);
    // A popup nothing composes, promised by the pre-merge line (a whole
    // line alone promising it would be its only witness, owed before a
    // merge): a part another row can come to promise.
    sb.write(
        &sb.seat,
        "crates/platitude-app/src/ui/Peek.qml",
        "Popup {}\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/verb-lines.txt",
        "*\tStashPane\nstash --preset basic\tPeek\n\
         stash-menu --preset basic\t-\n\
         stash-open --preset basic\t-\n",
    );
    sb.write(
        &sb.seat,
        "crates/xtask/verb-tiers.txt",
        "fonts\tstash --preset basic\t-\tboth sides\n\
         whole\tstash-menu --preset basic\tstash --preset basic\tpicture: the menu standing\n",
    );
    sb.commit_all(&sb.seat, "chore: tiers", &[]);
    sb.gate_ok(&sb.seat, &[]);
    let _ = sb.ran();
    sb.git_ok(&sb.repo, &["merge", "--ff-only", "worktree-a"]);
    sb
}

pub fn without_always(ran: &BTreeSet<String>) -> BTreeSet<String> {
    ran.iter()
        .filter(|id| !ALWAYS.contains(&id.as_str()))
        .cloned()
        .collect()
}

/// Which steps a run's ids hold and lack; a miss names the id and the
/// whole set.
pub trait Ran {
    fn holds(&self, ids: &[&str]);
    fn lacks(&self, ids: &[&str]);
}

impl Ran for BTreeSet<String> {
    #[track_caller]
    fn holds(&self, ids: &[&str]) {
        for id in ids {
            assert!(self.contains(*id), "{id} not run; ran: {self:?}");
        }
    }

    #[track_caller]
    fn lacks(&self, ids: &[&str]) {
        for id in ids {
            assert!(!self.contains(*id), "{id} ran; ran: {self:?}");
        }
    }
}
