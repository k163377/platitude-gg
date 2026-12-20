//! Running another program and reading what it said — the shapes every
//! verb here uses, and the git one in particular.

use std::fs::File;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;

use crate::wait::{Budget, LOOK_AGAIN, Wait};

/// Runs a command to completion, capturing output; errors carry context.
pub(crate) fn run_captured(
    cmd: &mut std::process::Command,
) -> Result<std::process::Output, String> {
    let display = format!("{cmd:?}");
    cmd.output()
        .map_err(|e| format!("failed to spawn {display}: {e}"))
}

/// What the log at `path` holds, empty where nothing was left there. A
/// program writes in the encoding it likes, and a log takes several: on
/// Windows `cmd` and PowerShell write the console's code page between
/// cargo's lines of UTF-8. So the bytes that are no UTF-8 are replaced: one
/// such letter would have a strict read answer as if nothing were written.
pub(crate) fn log_text(path: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()).into_owned()
}

/// What a bounded diagnostic came back with.
#[derive(Debug)]
pub(crate) enum Answer {
    /// It ended on its own: how, and what it had written by then to the
    /// file it was given for stdout — nothing where it was given none.
    Ended { status: ExitStatus, stdout: String },
    /// It stood past its ceiling and was ended here, after this long —
    /// or could not be, which is said, with the pid that may then still
    /// be running.
    OutOfTime {
        pid: u32,
        after: Duration,
        ended: Result<(), String>,
    },
    /// It could not be started, or asked after.
    Unstarted(String),
}

/// Runs `command` to its end or to `ceiling`, whichever comes first, and
/// says which. A diagnostic past its ceiling is ended and waited for
/// before this answers, so whatever runs after it never runs beside a
/// diagnostic still holding what it was looking at.
///
/// **Stdout goes to a file, never a pipe**: a pipe ends only when every
/// write handle closes, so a child of the diagnostic that inherited its
/// stdout and outlives it would hold the answer for as long as it lives.
/// `said` is that file; `None` for a diagnostic whose words are not
/// wanted.
pub(crate) fn bounded(
    what: &str,
    command: Command,
    ceiling: Duration,
    said: Option<&Path>,
) -> Answer {
    bounded_work(what, command, ceiling, said, &|_| {})
}

/// [`bounded`], with the child's pid handed to `started` the moment it
/// stands: for a child that is the work of a ticket, which the ledger is
/// told of (`budget::child_started`), rather than a look at something.
pub(crate) fn bounded_work(
    what: &str,
    command: Command,
    ceiling: Duration,
    said: Option<&Path>,
    started: &dyn Fn(u32),
) -> Answer {
    run_bounded(
        what,
        command,
        ceiling,
        said,
        Stderr::Dropped,
        Stdin::Null,
        started,
    )
}

/// What a bounded command is given to read.
#[derive(Clone, Copy)]
pub(crate) enum Stdin {
    /// The null device: nothing here answers a prompt.
    Null,
    /// A pipe closed as soon as the command stands — an end of input, as
    /// `Command::output` gives one. For a program that relays its stdin
    /// and refuses the null device (`linux::engine::in_its_vm`).
    Closed,
}

/// Where a bounded command's stderr goes.
enum Stderr<'a> {
    Dropped,
    /// Into the file its stdout is written to.
    WithStdout,
    /// Into a file of its own.
    Apart(&'a Path),
}

/// [`bounded`], with the command's stderr kept in `refused`, apart from
/// the answer in `said` — for a listing that is parsed off its stdout
/// and whose refusal still has to be carried to whoever reads the
/// failure (`linux::engine`).
pub(crate) fn bounded_apart(
    what: &str,
    command: Command,
    ceiling: Duration,
    said: &Path,
    refused: &Path,
    stdin: Stdin,
) -> Answer {
    run_bounded(
        what,
        command,
        ceiling,
        Some(said),
        Stderr::Apart(refused),
        stdin,
        &|_| {},
    )
}

/// [`bounded`], with the diagnostic's stderr written into the same file
/// as its stdout — for a program whose refusal on stderr is the answer
/// (the container engine, `linux::container`). Not the default: a listing
/// parsed off the file (`verify::look`) must not have a warning
/// interleaved with its rows.
pub(crate) fn bounded_both_streams(
    what: &str,
    command: Command,
    ceiling: Duration,
    said: &Path,
) -> Answer {
    run_bounded(
        what,
        command,
        ceiling,
        Some(said),
        Stderr::WithStdout,
        Stdin::Null,
        &|_| {},
    )
}

fn run_bounded(
    what: &str,
    mut command: Command,
    ceiling: Duration,
    said: Option<&Path>,
    stderr: Stderr<'_>,
    stdin: Stdin,
    started: &dyn Fn(u32),
) -> Answer {
    let no_file = |error: std::io::Error| {
        Answer::Unstarted(format!(
            "{what} could not be given a file for what it says: {error}"
        ))
    };
    let mut stdout = Stdio::null();
    let mut errors = Stdio::null();
    if let Some(path) = said {
        let file = match File::create(path) {
            Ok(file) => file,
            Err(error) => return no_file(error),
        };
        if matches!(stderr, Stderr::WithStdout) {
            match file.try_clone() {
                Ok(twin) => errors = Stdio::from(twin),
                Err(error) => return no_file(error),
            }
        }
        stdout = Stdio::from(file);
    }
    if let Stderr::Apart(path) = stderr {
        match File::create(path) {
            Ok(file) => errors = Stdio::from(file),
            Err(error) => return no_file(error),
        }
    }
    command
        .stdin(match stdin {
            Stdin::Null => Stdio::null(),
            Stdin::Closed => Stdio::piped(),
        })
        .stdout(stdout)
        .stderr(errors);
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => return Answer::Unstarted(format!("{what} could not be started: {error}")),
    };
    started(child.id());
    // The writing end of [`Stdin::Closed`]'s pipe: held, it is an input
    // that never ends.
    drop(child.stdin.take());
    let mut wait = Wait::new(what, Budget::whole(ceiling), LOOK_AGAIN);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let stdout = said.map(log_text).unwrap_or_default();
                return Answer::Ended { status, stdout };
            }
            Ok(None) => {}
            Err(error) => {
                return Answer::Unstarted(format!("{what} could not be asked after: {error}"));
            }
        }
        if wait.look_again("its exit").is_err() {
            // `kill` only asks; the wait is what says the process is gone.
            let ended = child
                .kill()
                .and_then(|()| child.wait())
                .map(|_| ())
                .map_err(|error| error.to_string());
            return Answer::OutOfTime {
                pid: child.id(),
                after: wait.elapsed(),
                ended,
            };
        }
    }
}

/// Runs git in `dir`, answering its trimmed stdout with backslashes
/// forward, and None when it fails at all — callers treat a repository
/// that cannot answer as one they are not judging. A query beside a
/// commit, or beside another run's query of the same seat, takes no
/// optional lock on the index and waits for none (`GIT_OPTIONAL_LOCKS=0`).
pub(crate) fn git_query(dir: &str, arguments: &[&str]) -> Option<String> {
    if dir.is_empty() {
        return None;
    }
    let mut command = std::process::Command::new("git");
    command.arg("-C").arg(dir).args(arguments);
    command.env("GIT_OPTIONAL_LOCKS", "0");
    let output = run_captured(&mut command).ok()?;
    output.status.success().then(|| {
        String::from_utf8_lossy(&output.stdout)
            .trim()
            .replace('\\', "/")
    })
}

/// The git directory `dir` belongs to, shared by all of its worktrees.
pub(crate) fn common_git_dir(dir: &str) -> Option<String> {
    git_query(
        dir,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
}

/// Whether the process `pid` names still exists. A probe that could not
/// answer says "alive": every caller asks this to decide whether somebody
/// else's claim may be broken, and breaking a live one costs more than
/// leaving a dead one standing.
#[cfg(windows)]
pub(crate) fn process_exists(pid: u32) -> bool {
    !matches!(behind(pid), Behind::Nobody)
}

/// The same, where a signal-less kill is the question.
#[cfg(not(windows))]
pub(crate) fn process_exists(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .status()
        .map(|status| status.success())
        .unwrap_or(true)
}

/// What is behind a pid right now, in the three answers a probe can
/// honestly give. A pid is handed out again once its process is gone, so
/// a dead claim would otherwise stand for as long as whatever inherited
/// the number; the image name tells the two apart.
enum Behind {
    /// The program at that number, as this probe spells it.
    Named(String),
    /// The probe answered, and nobody is at that number.
    Nobody,
    /// The probe could not be asked at all.
    Unanswerable,
}

/// Who holds `pid`, asked of `tasklist`.
#[cfg(windows)]
fn behind(pid: u32) -> Behind {
    let Ok(out) = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
        .output()
    else {
        return Behind::Unanswerable;
    };
    listed_by_tasklist(
        out.status.success(),
        &String::from_utf8_lossy(&out.stdout),
        &String::from_utf8_lossy(&out.stderr),
        pid,
    )
}

/// What `tasklist` said, as one of the three answers.
///
/// **A probe that could not ask is not a process that is gone**: a
/// refused, missing or policy-restricted `tasklist` also matches nothing,
/// and reading that as nobody hands out a running process's claim. So a
/// non-zero exit, or anything on stderr, is `Unanswerable`.
#[cfg(windows)]
fn listed_by_tasklist(ok: bool, stdout: &str, stderr: &str, pid: u32) -> Behind {
    if !ok || !stderr.trim().is_empty() {
        return Behind::Unanswerable;
    }
    // `"xtask.exe","12345","Console","1","75,836 K"`: the image and the
    // pid are the first two fields, ahead of the one holding a comma.
    stdout
        .lines()
        .find_map(|line| {
            let mut fields = line.split(',').map(|field| field.trim().trim_matches('"'));
            let image = fields.next().unwrap_or_default().to_string();
            (fields.next().unwrap_or_default() == pid.to_string()).then_some(image)
        })
        .map_or(Behind::Nobody, Behind::Named)
}

/// The same, asking `ps` for the state and the command name — one `-o`
/// per field: POSIX reads all of an argument after its `=` as the
/// heading, so `stat=,comm=` is one column on a `ps` that holds to it
/// (FreeBSD's). The name is the rest of the line: macOS answers with the
/// program's path, which may hold spaces.
///
/// **A zombie is nobody**: it holds nothing, and one can stay listed for
/// a container's whole run (`reap::processes`) — read as alive, it would
/// hold a machine claim for as long as the container lived.
#[cfg(not(windows))]
fn behind(pid: u32) -> Behind {
    let Ok(out) = std::process::Command::new("ps")
        .args(["-o", "stat=", "-o", "comm=", "-p", &pid.to_string()])
        .output()
    else {
        return Behind::Unanswerable;
    };
    // A pid nobody has answers with nothing and a non-zero exit.
    let answer = String::from_utf8_lossy(&out.stdout);
    let answer = answer.trim();
    if !out.status.success() || answer.is_empty() {
        return Behind::Nobody;
    }
    let (state, name) = answer
        .split_once(char::is_whitespace)
        .map_or((answer, ""), |(state, name)| (state, name.trim()));
    if state.starts_with('Z') || name.is_empty() {
        return Behind::Nobody;
    }
    Behind::Named(name.to_string())
}

/// Whether the process `pid` names still exists and is a program
/// `is_wanted` accepts. Answers "alive" when it could not ask, as
/// [`process_exists`] does.
fn image_matches(pid: u32, is_wanted: impl Fn(&str) -> bool) -> bool {
    match behind(pid) {
        Behind::Named(image) => is_wanted(&image),
        Behind::Nobody => false,
        Behind::Unanswerable => true,
    }
}

/// The program behind `pid`, for the tests only: the probes ask after a
/// name they already have ([`image_still_at`]) or after this very program
/// ([`task_runner_exists`]), never for a name to record.
#[cfg(test)]
pub(crate) fn image_of(pid: u32) -> Option<String> {
    match behind(pid) {
        Behind::Named(image) => Some(image),
        Behind::Nobody | Behind::Unanswerable => None,
    }
}

/// Whether `program` is still what runs at `pid` — for a test asking
/// whether a child of its own is gone. The number alone will not say
/// ([`NO_SUCH_PID`]), and a probe that could not be asked has seen no one.
#[cfg(test)]
pub(crate) fn still_runs(program: &str, pid: u32) -> bool {
    image_of(pid).is_some_and(|image| same_image(&image, program))
}

/// Whether anything is still *running* at `pid` — for a claim with no
/// name to compare against (`budget::Pool::leftover`). Stricter than
/// [`process_exists`]: a process that has exited and not been waited on
/// holds nothing, and [`behind`] reads it as nobody.
pub(crate) fn running_at(pid: u32) -> bool {
    image_matches(pid, |_| true)
}

/// Whether `pid` still names this task runner — for the claims nothing
/// but the runner ever writes. The runner is the one program this may
/// name outright: it is asking after itself.
pub(crate) fn task_runner_exists(pid: u32) -> bool {
    image_matches(pid, is_task_runner)
}

/// Whether the program a claim recorded is still the one at `pid` — for
/// claims about somebody else's process (the budget's tickets), whose
/// name this has no business knowing; it only compares.
pub(crate) fn image_still_at(pid: u32, recorded: &str) -> bool {
    image_matches(pid, |image| same_image(image, recorded))
}

/// Whether two spellings name one program. The tolerance is a path, case
/// and the executable suffix ([`stem`]), and on a system whose probe cuts
/// names at a length this does not know, the cut ([`cut_from`]) — never a
/// guess at what any particular program is called.
fn same_image(image: &str, recorded: &str) -> bool {
    let (image, recorded) = (stem(image), stem(recorded));
    !recorded.is_empty()
        && (image.eq_ignore_ascii_case(recorded)
            || (matches!(SPELLED, Spelled::CutUnknown) && cut_from(image, recorded)))
}

/// Whether `image` is `recorded` cut short: its start, and no shorter than
/// the shortest cut a probe is known to make ([`LINUX_COMM`]).
fn cut_from(image: &str, recorded: &str) -> bool {
    image.len() >= LINUX_COMM
        && recorded.len() > image.len()
        && recorded
            .get(..image.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(image))
}

/// Whether an image name is this runner's, however it is spelled: cargo's
/// `xtask` or `xtask.exe`, a test binary's `xtask-<hash>`, a landing's
/// `xtask-inflight-<pid>` (`land::slot::step_out_of_the_build_slot`).
fn is_task_runner(image: &str) -> bool {
    basename(image)
        .get(..5)
        .is_some_and(|head| head.eq_ignore_ascii_case("xtask"))
}

/// An image name with whatever path a probe put in front of it taken off.
fn basename(image: &str) -> &str {
    image.rsplit(['/', '\\']).next().unwrap_or(image)
}

/// The same, with the executable suffix off as well: a claim that records
/// what a launcher spelled has `cargo` where Windows hands back
/// `cargo.exe` (`budget::Pool::leftover`). A name that is nothing but a
/// suffix is left whole: two dotfiles are not one program.
fn stem(image: &str) -> &str {
    let base = basename(image);
    match base.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => base,
    }
}

/// How the probe on this system ([`behind`]) spells a program's name.
enum Spelled {
    /// Whole: Windows and macOS.
    Whole,
    /// Its first so many bytes.
    Cut(usize),
    /// Cut at a length this does not know (FreeBSD's `MAXCOMLEN` is
    /// nineteen bytes), so a name recorded whole is matched by its start.
    CutUnknown,
}

/// The bytes Linux keeps of a name: `TASK_COMM_LEN` less its terminator.
/// No system known to cut keeps fewer.
const LINUX_COMM: usize = 15;

const SPELLED: Spelled = if cfg!(target_os = "linux") {
    Spelled::Cut(LINUX_COMM)
} else if cfg!(any(windows, target_os = "macos")) {
    Spelled::Whole
} else {
    Spelled::CutUnknown
};

/// A program a caller spelled itself, written in the vocabulary a probe
/// on this machine answers in — for a claim that has to record a name
/// without paying a process to ask.
///
/// **Where the probe cuts a name, it is recorded cut** ([`Spelled`]):
/// recorded whole, a runner copy `xtask-runner-12345` never matches the
/// `xtask-runner-1` that `ps` answers on Linux, and reads as a stranger's
/// on every step.
pub(crate) fn as_probed(program: &str) -> String {
    let stem = stem(program);
    let Spelled::Cut(keep) = SPELLED else {
        return stem.to_string();
    };
    stem[..stem.floor_char_boundary(keep)].to_string()
}

/// A pid no process on this machine can carry — for the tests that need a
/// claim whose process is gone. A reaped child's pid will not do: the
/// kernel hands it out again, and under a suite forking git it is a live
/// stranger's before the assertion runs (a test that ended a child itself
/// asks after the program, [`still_runs`]). Windows hands out multiples of
/// four only, and Linux's `pid_max` is 2^22 at the most: odd, and above
/// both.
#[cfg(test)]
pub(crate) const NO_SUCH_PID: u32 = 0x7FFF_FFFD;

#[cfg(test)]
mod tests {
    use super::{
        NO_SUCH_PID, SPELLED, Spelled, cut_from, image_of, image_still_at, is_task_runner,
        process_exists, same_image, still_runs, task_runner_exists,
    };

    #[test]
    #[cfg(windows)]
    fn a_refused_listing_is_not_a_process_that_is_gone() {
        use super::{Behind, listed_by_tasklist};
        let named = |seen: Behind| matches!(seen, Behind::Named(_));
        assert!(
            named(listed_by_tasklist(
                true,
                "\"xtask.exe\",\"1234\",\"Console\",\"1\",\"75,836 K\"\n",
                "",
                1234
            )),
            "the ordinary answer"
        );
        assert!(
            matches!(
                listed_by_tasklist(
                    true,
                    "INFO: No tasks are running which match the specified criteria.\n",
                    "",
                    1234
                ),
                Behind::Nobody
            ),
            "a pid nobody has is answered, and the answer is nobody"
        );
        for (ok, stdout, stderr) in [
            (false, "", "ERROR: Access is denied.\n"),
            (false, "", ""),
            (true, "", "ERROR: The RPC server is unavailable.\n"),
        ] {
            assert!(
                matches!(
                    listed_by_tasklist(ok, stdout, stderr, 1234),
                    Behind::Unanswerable
                ),
                "a refused listing read as a process that is gone ({ok}, {stderr:?})"
            );
        }
    }

    #[test]
    fn the_runner_is_known_by_its_image_name_however_cargo_spelled_it() {
        for image in [
            "xtask.exe",
            "XTASK.EXE",
            "xtask",
            "xtask-4aadee3d869c602a.exe",
            "xtask-inflight-31336.exe",
            "C:\\x\\target\\debug\\xtask.exe",
            "/x/target/debug/xtask",
        ] {
            assert!(is_task_runner(image), "{image}");
        }
        for image in [
            "git.exe",
            "ping.exe",
            "cargo.exe",
            "",
            "xtas",
            "notxtask.exe",
        ] {
            assert!(!is_task_runner(image), "{image}");
        }
    }

    /// An empty recording matches nothing, so a claim that recorded
    /// nothing cannot be read as naming what it met.
    #[test]
    fn one_program_is_known_by_the_name_the_claim_recorded() {
        for (image, recorded) in [
            ("claude.exe", "claude.exe"),
            ("CLAUDE.EXE", "claude.exe"),
            ("node", "node"),
            ("node.exe", "C:\\Program Files\\nodejs\\node.exe"),
            ("/usr/local/bin/claude", "claude"),
            // What a launcher spelled against what the loader ran.
            ("cargo.exe", "cargo"),
            ("docker.exe", "docker"),
        ] {
            assert!(same_image(image, recorded), "{image} vs {recorded}");
        }
        for (image, recorded) in [
            ("node.exe", "claude.exe"),
            ("git.exe", "claude.exe"),
            ("claude.exe", ""),
            ("", ""),
            ("claude.exe", "claude-code.exe"),
            // Nothing but a suffix.
            (".bashrc", ".profile"),
        ] {
            assert!(!same_image(image, recorded), "{image} vs {recorded}");
        }
    }

    /// A probe that cuts at a length unknown here answers the start of
    /// the name; a short name that merely starts the same is another
    /// program.
    #[test]
    fn a_name_cut_short_is_known_by_its_start() {
        for (image, recorded) in [
            ("xtask-runner-12", "xtask-runner-12345"),
            ("xtask-559934b92141a", "xtask-559934b92141a568"),
            ("XTASK-RUNNER-12", "xtask-runner-12345"),
        ] {
            assert!(cut_from(image, recorded), "{image} vs {recorded}");
        }
        for (image, recorded) in [
            ("xtask-runner-1", "xtask-runner-12345"),
            ("claude", "claude-code"),
            ("xtask-runner-12345", "xtask-runner-12345"),
            ("xtask-runner-99", "xtask-runner-12345"),
        ] {
            assert!(!cut_from(image, recorded), "{image} vs {recorded}");
        }
        // Only where the probe's cut is not known: where it is, a name
        // answered short of the record is another program's.
        assert_eq!(
            same_image("xtask-runner-12", "xtask-runner-12345"),
            matches!(SPELLED, Spelled::CutUnknown)
        );
    }

    /// A live number is not by itself an answer: the runner reads as the
    /// runner and not as whatever else a claim recorded.
    #[test]
    fn this_process_is_alive_and_the_pid_nobody_can_have_is_not() {
        let me = std::process::id();
        let mine = image_of(me).expect("this process is behind its own pid");
        assert!(is_task_runner(&mine), "{mine}");
        assert!(process_exists(me));
        assert!(task_runner_exists(me));
        assert!(image_still_at(me, &mine));
        assert!(!image_still_at(me, "claude.exe"));
        assert!(still_runs(&mine, me));
        assert!(!still_runs("ping", me), "a stranger's number is no child's");
        assert!(!still_runs(&mine, NO_SUCH_PID));
        assert!(!process_exists(NO_SUCH_PID));
        assert!(!task_runner_exists(NO_SUCH_PID));
        assert!(!image_still_at(NO_SUCH_PID, &mine));
        assert_eq!(image_of(NO_SUCH_PID), None);
    }

    /// A shell's one line, as each system spells it.
    fn a_shell_saying(windows: &str, unix: &str) -> std::process::Command {
        let (shell, flag, line) = if cfg!(windows) {
            ("cmd", "/c", windows)
        } else {
            ("sh", "-c", unix)
        };
        let mut command = std::process::Command::new(shell);
        command.args([flag, line]);
        command
    }

    /// The answer is parsed off the one file, so the refusal must not be
    /// in it — and must be somewhere.
    #[test]
    fn what_a_command_says_on_stderr_is_kept_apart_from_its_answer() {
        use super::{Answer, Stdin, bounded_apart};

        let yard = crate::yard::Yard::new("apart");
        let (said, refused) = (yard.join("said.txt"), yard.join("refused.txt"));

        let answer = bounded_apart(
            "a command with two things to say",
            a_shell_saying("echo one& echo two 1>&2", "echo one; echo two >&2"),
            std::time::Duration::from_secs(60),
            &said,
            &refused,
            Stdin::Null,
        );

        let Answer::Ended { status, stdout } = answer else {
            panic!("it did not end: {answer:?}");
        };
        assert!(status.success(), "{status}");
        assert_eq!(stdout.trim(), "one");
        assert_eq!(
            std::fs::read_to_string(&refused)
                .expect("what it said on stderr, on the disk")
                .trim(),
            "two"
        );
    }

    /// A child that says what its stdin is and then reads it to the end:
    /// `pipe` or `other`, then `read`. It ends only if a pipe it was
    /// handed was closed behind it.
    #[cfg(windows)]
    fn a_reader_naming_its_stdin() -> std::process::Command {
        // GetFileType of the standard input handle: 3 is a pipe, and the
        // null device is a character device.
        let script = "Add-Type -Namespace Pgg -Name Std -MemberDefinition '\
            [DllImport(\"kernel32.dll\")] public static extern IntPtr GetStdHandle(int which); \
            [DllImport(\"kernel32.dll\")] public static extern int GetFileType(IntPtr handle);'
if ([Pgg.Std]::GetFileType([Pgg.Std]::GetStdHandle(-10)) -eq 3) { 'pipe' } else { 'other' }
[Console]::In.ReadToEnd() | Out-Null
'read'";
        let mut command = std::process::Command::new("powershell");
        command.args(["-NoProfile", "-NonInteractive", "-Command", script]);
        command
    }

    #[cfg(not(windows))]
    fn a_reader_naming_its_stdin() -> std::process::Command {
        let mut command = std::process::Command::new("sh");
        command.args([
            "-c",
            "if test -p /dev/stdin; then echo pipe; else echo other; fi; cat >/dev/null; echo read",
        ]);
        command
    }

    /// The command that refuses the null device is handed a pipe, and one
    /// closed behind it: an input that has ended, not one that never
    /// does. The other kind is still the null device.
    #[test]
    fn a_closed_pipe_is_a_pipe_and_an_input_that_has_ended() {
        use super::{Answer, Stdin, bounded_apart};

        let yard = crate::yard::Yard::new("closed-pipe");
        let said_to = |stdin: Stdin| {
            let answer = bounded_apart(
                "a reader of its whole input",
                a_reader_naming_its_stdin(),
                std::time::Duration::from_secs(60),
                &yard.join("said.txt"),
                &yard.join("refused.txt"),
                stdin,
            );
            let Answer::Ended { status, stdout } = answer else {
                panic!("the reader was left waiting on its input: {answer:?}");
            };
            assert!(status.success(), "{status}");
            stdout.split_whitespace().collect::<Vec<_>>().join(" ")
        };

        assert_eq!(said_to(Stdin::Closed), "pipe read");
        assert_eq!(said_to(Stdin::Null), "other read");
    }
}
