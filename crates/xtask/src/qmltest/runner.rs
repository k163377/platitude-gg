//! The runner's `-o` log holds what its cases said. What Qt said before
//! the first case started that log — the file's items built and first
//! bound — is on the runner's stderr alone, which is read off a pipe and
//! kept beside the log ([`runner`]).

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use super::whose::Whose;
use crate::subprocess::log_text;
use crate::verify::thrown;
use crate::wait::{Budget, LOOK_AGAIN, Wait};

/// Silence is a failure bound, never a success condition. Activity in a file's log renews it.
const QUIET: Duration = Duration::from_secs(120);

/// The whole of one run: the backstop for one that keeps writing and never
/// ends. Under the gate step's own silence ceiling
/// (`watched::QUIET_CEILING`), which hears nothing from this command until
/// a run is over, so this fires first and names the runner.
const WHOLE: Duration = Duration::from_secs(15 * 60);

/// What every `qmltestrunner` of one run is handed.
pub(super) struct Setup<'a> {
    pub(super) root: &'a Path,
    /// The staging directory, workspace-relative ([`super::staging::work_rel`]).
    pub(super) work: &'a str,
    pub(super) import: &'a Path,
    /// PATH as composed for the runner ([`crate::qt::path_with_qt`]).
    pub(super) path: &'a OsString,
    /// The runner, resolved on `path` ([`runner_on`]).
    pub(super) runner: &'a Path,
}

/// One `qmltestrunner` as it came out, for the manifest.
pub(super) struct Ran {
    pub(super) input: String,
    /// The log's file name inside the staging directory.
    pub(super) log: String,
    /// The exit status, or why there is none.
    pub(super) ended: String,
}

/// The runner the composed PATH resolves to, started by that path so a
/// manifest names the program that ran. Bare when the PATH holds none,
/// and the start says so.
pub(super) fn runner_on(path: &OsStr) -> PathBuf {
    let name = format!("qmltestrunner{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(path)
        .map(|dir| dir.join(&name))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| PathBuf::from("qmltestrunner"))
}

/// The place a run's runners are pointed at for compiled QML, inside its
/// staging directory (`work`, workspace-relative).
pub(super) fn compiled_qml_place(root: &Path, work: &str) -> PathBuf {
    crate::qt::compiled_qml_place(&root.join(work))
}

/// What every runner gets on top of what it inherits: the composed PATH,
/// Qt's messages on stderr, and the offscreen fonts. The manifest reads it
/// back off a command of its own ([`super::evidence`]).
pub(super) fn given(cmd: &mut Command, setup: &Setup) {
    cmd.env("PATH", setup.path);
    // A Windows Qt otherwise hands what it says before the log starts to
    // the debugger's channel, and the pipe ([`runner`]) reads nothing.
    cmd.env("QT_FORCE_STDERR_LOGGING", "1");
    // No compiled QML: the runner is not the app, so it is handed the
    // switch, and the staging tree's place for it is read once the run is
    // green ([`super::run`]).
    crate::qt::keep_no_compiled_qml(cmd, &compiled_qml_place(setup.root, setup.work), true);
    // The fonts the app's pictures are drawn in: a test that sets a mark
    // against letters reads the face the shots show.
    crate::qt::offscreen_fonts(cmd);
}

/// One `qmltestrunner` over one test file
/// under [`QUIET`] and [`WHOLE`], writing `log` in the staging directory and
/// answering with it; its stderr goes beside it ([`stderr_of`]). The
/// verdict is the exit code, the `FAIL!` lines — a logger that could not
/// be written leaves a green exit with nothing behind it — and what
/// [`judged`] reads past them: the binding and polish loops either holds,
/// the rows a menu had no part for, and what QML threw, laid at the test
/// that stands under it as `whose` tells. Whatever it comes to goes into
/// `runs`.
pub(super) fn runner(
    setup: &Setup,
    input: &str,
    log: &str,
    whose: &Whose,
    runs: &Mutex<Vec<Ran>>,
) -> Result<String, String> {
    let ended = |ran: Ran| {
        runs.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(ran)
    };
    let at = format!("{}/{log}", setup.work);
    let _ = std::fs::remove_file(setup.root.join(&at));
    // Relative paths from the workspace root: `-o <file>,txt` splits its
    // argument on a comma, and an absolute Windows path gives it more to
    // get wrong.
    let mut cmd = Command::new(setup.runner);
    cmd.args(["-platform", "offscreen"])
        .args(["-input", input])
        .arg("-import")
        .arg(setup.import)
        .args(["-o", &format!("{at},txt")])
        .current_dir(setup.root)
        .stdin(Stdio::null())
        // QtTest starts its log with the first case: what Qt says while
        // the file's items are built and first bound — where a binding
        // loop is said most — goes to stderr alone.
        .stderr(Stdio::piped());
    given(&mut cmd, setup);
    let mut ran = Ran {
        input: input.to_string(),
        log: log.to_string(),
        ended: String::new(),
    };
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            ran.ended = format!("never started: {e}");
            ended(ran);
            return Err(format!(
                "failed to run {} (it ships in Qt's bin): {e}",
                setup.runner.display()
            ));
        }
    };
    let stderr = child
        .stderr
        .take()
        .map(|pipe| crate::app_out::collect_marking(pipe, std::sync::Arc::default(), |_| false));
    // Beside the log, so a kept run holds it too; read once the pipe has closed.
    let err_at = format!("{}/{}", setup.work, stderr_of(log));
    let said = || {
        let lines = stderr
            .and_then(|reader| reader.join().ok())
            .unwrap_or_default()
            .lines;
        let _ = std::fs::write(setup.root.join(&err_at), lines.join("\n"));
        lines
    };
    let mut wait = Wait::new(
        format!("qmltestrunner on {input}"),
        Budget::of(QUIET, WHOLE),
        LOOK_AGAIN,
    );
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        let len = std::fs::metadata(setup.root.join(&at)).map_or(0, |m| m.len());
        wait.saw(format!("{len} bytes of log"));
        if let Err(expired) = wait.look_again("its exit") {
            let _ = child.kill();
            let _ = child.wait();
            let err = said();
            ran.ended = format!("killed — {expired}");
            ended(ran);
            return Err(format!(
                "killed — {expired} (a TestCase whose `when` never came true waits forever){}",
                tail_of(&err)
            ));
        }
    };
    let err = said();
    ran.ended = status.to_string();
    ended(ran);
    let text = log_text(&setup.root.join(&at));
    judged(input, whose, status, text, &err, &at, &err_at)
}

/// The stderr kept beside `log` ([`runner`]).
fn stderr_of(log: &str) -> String {
    format!("{}.stderr.txt", log.trim_suffix(".txt"))
}

/// How many of a red runner's last stderr lines its red says.
const STDERR_TAIL: usize = 20;

/// The last of what a runner said on stderr, as the end of its red: a
/// runner that died while its file was built (a plugin that would not
/// load, a crash) has nothing in its log, and the file beside it moves
/// with the evidence. Nothing for a runner that said nothing there.
fn tail_of(err: &[String]) -> String {
    if err.is_empty() {
        return String::new();
    }
    let from = err.len().saturating_sub(STDERR_TAIL);
    let mut tail = if from == 0 {
        format!("\nstderr ({} line(s)):", err.len())
    } else {
        format!("\nstderr (its last {STDERR_TAIL} of {} lines):", err.len())
    };
    for line in &err[from..] {
        tail.push_str("\n  ");
        tail.push_str(line);
    }
    tail
}

/// What a runner that exited `status` comes to, its log `text` (at `at`)
/// and its stderr `err` (at `err_at`) read: the log's own red when the
/// exit or a `FAIL!` line says one, else the loops either holds
/// (`verify::loops`), the rows a menu had no part for (`verify::gaps`)
/// and what QML threw (`verify::thrown`) — which no case's verdict
/// carries, and which a test that asked for one with `ignoreWarning` never
/// sees logged.
fn judged(
    input: &str,
    whose: &Whose,
    status: std::process::ExitStatus,
    text: String,
    err: &[String],
    at: &str,
    err_at: &str,
) -> Result<String, String> {
    if !status.success() || text.lines().any(|line| line.starts_with("FAIL!")) {
        let tail = tail_of(err);
        return Err(if text.is_empty() {
            format!("qmltestrunner wrote no log and exited {status} (log: {at}){tail}")
        } else {
            format!("qmltestrunner exited {status} (log: {at})\n{text}{tail}")
        });
    }
    let loops = crate::verify::loops::met(text.lines().chain(err.iter().map(String::as_str)));
    for met in loops.iter().filter(|met| met.allowed.is_some()) {
        println!("qmltest: loop in {input}: {met}");
    }
    let looped: Vec<String> = loops
        .iter()
        .filter(|met| met.allowed.is_none())
        .map(|met| format!("  loop: {met}\n    first said: {}", met.first))
        .collect();
    let gaps = crate::verify::gaps::met(text.lines().chain(err.iter().map(String::as_str)));
    let thrown = thrown::met(whose.of(&text, err));
    for met in thrown.iter().filter(|met| met.allowed.is_some()) {
        println!("qmltest: threw in {input}: {met}");
    }
    let thrown: Vec<_> = thrown
        .into_iter()
        .filter(|met| met.allowed.is_none())
        .collect();
    if looped.is_empty() && gaps.is_empty() && thrown.is_empty() {
        return Ok(text);
    }
    let mut why: Vec<String> = Vec::new();
    if !looped.is_empty() {
        why.push(format!(
            "{}\n  {}",
            looped.join("\n"),
            crate::verify::loops::MEANING
        ));
    }
    if !gaps.is_empty() {
        let named: Vec<String> = gaps
            .iter()
            .map(|rows| format!("  no part for: {rows}"))
            .collect();
        why.push(format!(
            "{}\n  {}",
            named.join("\n"),
            crate::verify::gaps::MEANING
        ));
    }
    if !thrown.is_empty() {
        let named: Vec<String> = thrown
            .iter()
            .map(|met| format!("  threw: {met}\n    first said: {}", met.first))
            .collect();
        why.push(format!("{}\n  {}", named.join("\n"), thrown::MEANING));
    }
    Err(format!("{} (log: {at}, stderr: {err_at})", why.join("\n")))
}

#[cfg(test)]
mod tests;
