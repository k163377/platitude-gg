//! What one step of a gate is actually started from: the task runner it
//! begins at, the line it is begun as, and the log that start leaves.
//!
//! Kept out of [`super`] (what a branch owes main): where a runner copy
//! comes from, whom it may overwrite and what happens when there is none.

use std::path::Path;

use super::Ground;
use super::plan::Required;
use super::sides::rank;

/// The tests' switch: with it set no step runs at all (`execute_step`).
pub(super) const FAKE_LOG: &str = "PGGDEV_GATE_FAKE_LOG";

/// The tests' switch for a step another tree stamped while this one
/// waited for room ([`run_one`](super::step::run_one)).
pub(super) const FAKE_STAMP: &str = "PGGDEV_GATE_FAKE_STAMP";

/// Where a faked run records the steps it was handed `--no-build`
/// ([`super::sides::verbs`]). A file of its own: every test reads the
/// fake log as a set of ids.
fn no_build_log(fake: &str) -> String {
    format!("{fake}.no-build")
}

/// The tests' switch for a step still running when the run goes red
/// elsewhere: a faked step it names holds until the halt reaches it
/// ([`faked`]); faked steps otherwise end the instant they start.
pub(super) const FAKE_HOLD: &str = "PGGDEV_GATE_FAKE_HOLD";

/// A step `PGGDEV_GATE_FAKE_FAIL` names goes red only once the step this
/// names has started ([`faked`]): steps beside each other are threads of
/// their own, and the red could otherwise end the held step at its door.
pub(super) const FAKE_FAIL_AFTER: &str = "PGGDEV_GATE_FAKE_FAIL_AFTER";

/// The tests' switch for a tree edited under a running step:
/// `<step>=<path>`, and the faked step it names writes a line into that
/// file of the tree as it runs ([`faked`]).
pub(super) const FAKE_EDIT: &str = "PGGDEV_GATE_FAKE_EDIT";

/// How a step that was started came back, short of red.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Finished {
    Green,
    /// Ended by the run's halt before it could answer (`super::halt`).
    Halted,
}

/// One step, through the watched runner (`watched::run_step`), its xtask
/// launcher swapped for the runner copy ([`launched`]). With
/// `PGGDEV_GATE_FAKE_LOG` set the step is not run at all ([`faked`]).
pub(super) fn execute_step(
    ground: &Ground<'_>,
    id: &str,
    command: &[String],
    log: &Path,
    room: &crate::budget::Admitted,
) -> Result<Finished, String> {
    if let Ok(fake) = std::env::var(FAKE_LOG) {
        return faked(ground, id, command, &fake);
    }
    let inside = Inside::of(command, ground.container, ground.run, log);
    match crate::watched::run_step(
        ground.dir,
        &launched(command, ground.runner, ground.copy, &inside),
        log,
        room,
        &|| ground.halt.raised(),
    ) {
        Ok(crate::watched::Stepped::Exited(true)) => Ok(Finished::Green),
        // Ended out here for the run's halt, and then in its container.
        Ok(crate::watched::Stepped::Stopped) => {
            if let Some(said) = inside.stop(ground.logs) {
                println!("[{}] {id}: {said}", ground.name);
            }
            Ok(Finished::Halted)
        }
        Ok(crate::watched::Stepped::Exited(false)) => Err(format!(
            "exited non-zero (log: {})\n{}",
            log.display(),
            crate::watched::log_tail(log)
        )),
        // A ceiling out here, the same: both ends are one failure.
        Err(why) => Err(inside.ended_with(why, ground.logs)),
    }
}

/// What a step runs in a container, which its launcher's end leaves
/// running: whoever ends the launcher ends this after it ([`Inside::stop`]).
#[derive(Debug, PartialEq)]
enum Inside<'a> {
    /// Nothing: the step is its launcher's process tree.
    Nothing,
    /// A verb in the gate's container, by the mark its processes carry.
    TheGates { container: &'a str, mark: String },
    /// A container the line brings up for itself, by the mark it carries.
    ItsOwn { mark: String },
}

impl<'a> Inside<'a> {
    /// What `command` runs in there, `container` being the gate's where
    /// this side has one.
    fn of(command: &[String], container: Option<&'a str>, run: &str, log: &Path) -> Self {
        let Some(line) = linux_line(command) else {
            return Self::Nothing;
        };
        let mark = step_mark(run, log);
        match container.filter(|_| crate::linux::a_runner_verb(line)) {
            Some(container) => Self::TheGates { container, mark },
            None if crate::linux::brings_a_container_up(line) => Self::ItsOwn { mark },
            None => Self::Nothing,
        }
    }

    /// The options its `linux` line is started with, so that a stop finds
    /// what it runs in there.
    fn options(&self) -> Vec<String> {
        let words: &[&str] = match self {
            Self::Nothing => &[],
            Self::TheGates { container, mark } => &["--container", container, "--step", mark],
            Self::ItsOwn { mark } => &["--step", mark],
        };
        words.iter().map(|word| (*word).to_string()).collect()
    }

    /// Ends what it left running in there, and says what became of it —
    /// `None` where there was nothing to leave. The line either way: what
    /// it is said beside has the verdict already.
    fn stop(&self, logs: &Path) -> Option<String> {
        match self {
            Self::Nothing => None,
            Self::TheGates { container, mark } => Some(format!(
                "inside the container, {}",
                crate::linux::container::stop_step(container, mark, logs)
                    .unwrap_or_else(|line| line)
            )),
            Self::ItsOwn { mark } => Some(format!(
                "its own container: {}",
                crate::linux::own::stop(mark, logs).unwrap_or_else(|line| line)
            )),
        }
    }

    /// `why` the launcher did not run to its end, with the end of the rest.
    fn ended_with(&self, why: String, logs: &Path) -> String {
        match self.stop(logs) {
            Some(said) => format!("{why}; {said}"),
            None => why,
        }
    }
}

/// What a plan's step hands `linux`, where it is a `linux` line.
fn linux_line(command: &[String]) -> Option<&[String]> {
    command
        .iter()
        .position(|word| word == "linux")
        .map(|at| &command[at + 1..])
}

/// A step of the tests' faked runs ([`FAKE_LOG`]): its id appended to
/// that file, the tree edited where [`FAKE_EDIT`] names it, and then green
/// — or red where `PGGDEV_GATE_FAKE_FAIL` names it, held where
/// [`FAKE_HOLD`] does.
fn faked(
    ground: &Ground<'_>,
    id: &str,
    command: &[String],
    fake: &str,
) -> Result<Finished, String> {
    use std::io::Write;
    // Steps beside each other append from their own threads: one write
    // per line, under one lock, or the ids interleave mid-word. Let go
    // before a held step waits, which is for another step's red.
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    {
        let _turn = ONE_AT_A_TIME.lock().map_err(|e| e.to_string())?;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(fake)
            .map_err(|e| format!("{fake}: {e}"))?;
        file.write_all(format!("{id}\n").as_bytes())
            .map_err(|e| e.to_string())?;
        if command.iter().any(|word| word == "--no-build") {
            let mut told = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(no_build_log(fake))
                .map_err(|e| format!("{fake}: {e}"))?;
            told.write_all(format!("{id}\n").as_bytes())
                .map_err(|e| e.to_string())?;
        }
    }
    if let Ok(edit) = std::env::var(FAKE_EDIT)
        && let Some((_, path)) = edit.split_once('=').filter(|(step, _)| *step == id)
    {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(ground.dir.join(path))
            .and_then(|mut file| file.write_all(b"// edited under the step\n"))
            .map_err(|e| format!("{path}: {e}"))?;
    }
    let failing = std::env::var("PGGDEV_GATE_FAKE_FAIL").unwrap_or_default();
    if failing.split(',').any(|f| f == id) {
        if let Ok(after) = std::env::var(FAKE_FAIL_AFTER) {
            let mut wait = crate::wait::Wait::new(
                format!("{after} to start before {id} goes red"),
                crate::wait::Budget::whole(crate::watched::STEP_CEILING),
                crate::wait::LOOK_AGAIN,
            );
            while !std::fs::read_to_string(fake)
                .unwrap_or_default()
                .lines()
                .any(|started| started == after)
            {
                wait.look_again("the step to start")
                    .map_err(|expired| expired.to_string())?;
            }
        }
        return Err("failed on purpose (PGGDEV_GATE_FAKE_FAIL)".into());
    }
    if std::env::var(FAKE_HOLD).is_ok_and(|held| held == id) {
        let mut wait = crate::wait::Wait::new(
            format!("the held step {id}"),
            crate::wait::Budget::whole(crate::watched::STEP_CEILING),
            crate::wait::LOOK_AGAIN,
        );
        while !ground.halt.raised() {
            wait.look_again("the run's halt")
                .map_err(|expired| expired.to_string())?;
        }
        return Ok(Finished::Halted);
    }
    Ok(Finished::Green)
}

/// The mark of what a step runs in a container: this run's name and the
/// step's log name, which together name one step of one gate and are
/// letters, digits and dashes (`linux::runner::spelled`).
fn step_mark(run: &str, log: &Path) -> String {
    format!(
        "{run}-{}",
        log.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    )
}

/// The container the Linux side will have if its preparation
/// ([`linux_runner`]) goes through, on a host that is not Linux. Named
/// here and nowhere else: the side execs into it only once the
/// preparation came back green, and takes it down afterwards either way —
/// a start that failed half way may have left it.
pub(super) fn container_expected(ground: &Ground<'_>, steps: &[&Required]) -> Option<String> {
    if cfg!(target_os = "linux") || ground.runner.is_none() || !a_copy_is_wanted(steps) {
        return None;
    }
    Some(crate::linux::container::container_of(
        ground.dir, ground.run,
    ))
}

/// Takes the gate's container down once its side is over, and says
/// what became of it. Never a failure of the gate: a container that
/// would not go is said, and leaves on its own or with the next gate
/// (`linux::container::remove_container`).
pub(super) fn dismiss_container(ground: &Ground<'_>, name: &str) {
    println!(
        "[{}] the gate's container: {}",
        ground.name,
        crate::linux::container::remove_container(ground.dir, name)
    );
}

/// What a runner copy is called, beside the logs; the pid follows.
const RUNNER: &str = "xtask-runner-";

/// The task runner the steps start from: this program, built from the
/// tree once and copied beside the logs, so no `cargo run` launcher waits
/// on cargo's lock of `target/debug`: cargo holds it for a build, and the
/// launchers and the checks group's `cargo test` beside them would wait
/// on each other.
///
/// Built from the tree because under `land` the rebase has just brought
/// sources in; copied because the landing has renamed the slot away from
/// under this very process. What earlier gates left is taken away first;
/// a copy a process of theirs still holds stays, its name carrying their
/// pid.
pub(super) fn runner(
    dir: &Path,
    logs: &Path,
    jobs: usize,
    landing: bool,
) -> Result<std::path::PathBuf, String> {
    let binary = format!("xtask{}", std::env::consts::EXE_SUFFIX);
    // A compile out of the same budget as any other, or every gate would
    // start with an uncounted cargo.
    let pool = crate::budget::Pool::of(dir, jobs.max(crate::budget::default_jobs()))?;
    let room = pool.admit_once_the_machine_is_free(&crate::budget::Ask {
        weight: crate::budget::COMPILE,
        rank: rank(landing),
        seat: &crate::budget::seat_of(dir),
        what: "the task runner's build",
    })?;
    // Through `watched::run_step` for its ceiling: a build with none would
    // sit holding this tree's build lock and the gate's own, and the next
    // gate here would be refused by a live pid saying nothing.
    let build_log = logs.join(format!("{RUNNER}build-{}.log", std::process::id()));
    let build = ["cargo", "build", "--locked", "-p", "xtask"].map(String::from);
    match crate::watched::run_step(dir, &build, &build_log, &room, &|| false) {
        Ok(crate::watched::Stepped::Exited(true)) => {}
        // Nothing asks this build to stop: it comes before either side.
        Ok(crate::watched::Stepped::Exited(false) | crate::watched::Stepped::Stopped) => {
            return Err(format!(
                "the task runner did not build in {}:\n{}",
                dir.display(),
                crate::watched::log_tail(&build_log)
            ));
        }
        // A ceiling, a cargo already announced on this tree, or a spawn
        // that failed: the step's own words say which.
        Err(why) => {
            return Err(format!(
                "the task runner's build in {} did not run to its end: {why}",
                dir.display()
            ));
        }
    }
    if let Ok(entries) = std::fs::read_dir(logs) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(RUNNER) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let built = dir.join("target").join("debug").join(&binary);
    let copy = logs.join(format!(
        "{RUNNER}{}{}",
        std::process::id(),
        std::env::consts::EXE_SUFFIX
    ));
    std::fs::copy(&built, &copy).map_err(|e| {
        format!(
            "could not copy {} to {}: {e}",
            built.display(),
            copy.display()
        )
    })?;
    Ok(copy)
}

/// The Linux side's own copy of the task runner, prepared before the
/// side's first step and named after this run — or `None` when no step
/// would start from one ([`a_copy_is_wanted`]; the plan's look suffices,
/// as a queued step's second look can only take work away).
///
/// Without it every container verb resolves /work's manifests and lock
/// across the mount before it begins; with it they start from a binary,
/// as [`runner`] does out here.
///
/// A failure here is the side's failure, with no road back to
/// `cargo xtask` (`linux::runner`). A run that goes red elsewhere while
/// this waits for room or builds gets `None`.
pub(super) fn linux_runner(
    ground: &Ground<'_>,
    steps: &[&Required],
) -> Result<Option<String>, String> {
    // Under the tests' faked steps there is no runner and nothing runs.
    let Some(host) = ground.runner else {
        return Ok(None);
    };
    if !a_copy_is_wanted(steps) {
        return Ok(None);
    }
    let name = ground.run.to_string();
    // Out of the same budget as [`runner`]'s own build: a container's
    // cargo is this machine's cargo.
    let Some(room) = ground.pool.admit_unless(
        &crate::budget::Ask {
            weight: crate::budget::COMPILE,
            rank: ground.rank,
            seat: ground.seat,
            what: "the container's task runner",
        },
        &|| ground.halt.raised(),
    )?
    else {
        return Ok(None);
    };
    ground.waited.add(room.waited);
    // One name, written over by the next gate: a tree runs one gate at a
    // time (`lanes::sole`).
    let log = ground.logs.join("linux-runner.log");
    println!(
        "[linux] run    the container's task runner … (log: {})",
        log.display()
    );
    // This process's pid, the one in the tree's gate note (`lanes::sole`):
    // the step runs only if that live gate named it
    // (`linux::runner::owned_by_the_gate`), since this checkout's volume
    // and its one preparation container are not free to take beside a gate.
    let verb = [
        "linux".to_string(),
        "runner".to_string(),
        name.clone(),
        "--gate".to_string(),
        std::process::id().to_string(),
    ];
    let inside = Inside::of(&verb, None, ground.run, &log);
    let mut line = vec![host.display().to_string(), verb[0].clone()];
    line.extend(inside.options());
    line.extend_from_slice(&verb[1..]);
    match crate::watched::run_step(ground.dir, &line, &log, &room, &|| ground.halt.raised()) {
        Ok(crate::watched::Stepped::Exited(true)) => Ok(Some(name)),
        Ok(crate::watched::Stepped::Stopped) => {
            if let Some(said) = inside.stop(ground.logs) {
                println!("[linux] the container's task runner: {said}");
            }
            Ok(None)
        }
        Ok(crate::watched::Stepped::Exited(false)) => Err(format!(
            "the container's task runner did not build (log: {})\n{}",
            log.display(),
            crate::watched::log_tail(&log)
        )),
        Err(why) => Err(format!(
            "the container's task runner did not run to its end: {}",
            inside.ended_with(why, ground.logs)
        )),
    }
}

/// Whether any uncached step of this side is one of this program's own
/// verbs in the container. Pure, so asking for a container nobody needed
/// is a test and not a run.
fn a_copy_is_wanted(steps: &[&Required]) -> bool {
    steps
        .iter()
        .any(|r| !r.cached && linux_line(&r.step.command).is_some_and(crate::linux::a_runner_verb))
}

/// The command as it is started: `cargo run --locked -p xtask -- <verb>…`
/// (kept so in the plan, so a stamp's key names one line on every
/// machine) starts from the runner copy, any other step as spelled.
///
/// A `linux` line is also handed what finds it in there
/// ([`Inside::options`]) and, where it is a verb of this program's own,
/// the copy prepared in there ([`linux_runner`]). A `linux test` in there
/// stays cargo's.
fn launched(
    command: &[String],
    runner: Option<&Path>,
    copy: Option<&str>,
    inside: &Inside<'_>,
) -> Vec<String> {
    const THROUGH_CARGO: [&str; 6] = ["cargo", "run", "--locked", "-p", "xtask", "--"];
    let through_cargo = command.len() >= THROUGH_CARGO.len()
        && command
            .iter()
            .zip(THROUGH_CARGO)
            .all(|(word, spelled)| word == spelled);
    let Some(runner) = runner.filter(|_| through_cargo) else {
        return command.to_vec();
    };
    let verb = &command[THROUGH_CARGO.len()..];
    let mut line = vec![runner.display().to_string()];
    match verb.split_first() {
        Some((word, rest)) if word == "linux" => {
            line.push(word.clone());
            if let Some(name) = copy.filter(|_| crate::linux::a_runner_verb(rest)) {
                line.extend(["--runner".to_string(), name.to_string()]);
            }
            line.extend(inside.options());
            line.extend_from_slice(rest);
        }
        _ => line.extend_from_slice(verb),
    }
    line
}

/// Whether a red verb's log says the app itself did not build — cargo's
/// own line, or the runner's when it reports the build (`app_build::app_binary`).
pub(super) fn app_did_not_build(log: &Path) -> bool {
    let text = crate::subprocess::log_text(log);
    text.contains("could not compile") || text.contains("cargo build --release failed")
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::super::plan::{Keyed, Side, Step};
    use super::{Inside, Required, a_copy_is_wanted, app_did_not_build, launched};

    fn words(line: &[&str]) -> Vec<String> {
        line.iter().map(|w| (*w).to_string()).collect()
    }

    /// A plan's step as it is spelled there.
    fn step(line: &str) -> Vec<String> {
        words(&["cargo", "run", "--locked", "-p", "xtask", "--"])
            .into_iter()
            .chain(line.split_whitespace().map(String::from))
            .collect()
    }

    fn owed(line: &str, cached: bool) -> Required {
        Required {
            step: Step {
                id: line.to_string(),
                side: Side::Linux,
                always: false,
                builds_app: false,
                release: false,
                beside: false,
                command: step(line),
                inputs: std::collections::BTreeSet::new(),
                keyed: Keyed::Bytes,
                contract: String::new(),
                unkeyed: None,
            },
            key: "k".to_string(),
            cached,
        }
    }

    #[test]
    fn a_copy_is_asked_for_only_when_a_step_would_start_from_one() {
        let verb = owed("linux verify-ui wip", false);
        let stamped = owed("linux verify-ui wip", true);
        let cargo = owed("linux test -p platitude-core", false);
        let bare = owed("linux bare", false);
        assert!(a_copy_is_wanted(&[&verb]));
        assert!(a_copy_is_wanted(&[&cargo, &stamped, &verb]));
        assert!(
            !a_copy_is_wanted(&[&stamped]),
            "every verb answered by a stamp: nothing starts from a copy"
        );
        assert!(
            !a_copy_is_wanted(&[&cargo, &bare]),
            "cargo's own work in there needs no copy"
        );
        assert!(!a_copy_is_wanted(&[]));
    }

    #[test]
    fn an_xtask_step_starts_from_the_runner_and_a_cargo_step_as_spelled() {
        let runner = Path::new("C:/x/target/gate-logs/xtask-runner-7.exe");
        assert_eq!(
            launched(
                &words(&[
                    "cargo",
                    "run",
                    "--locked",
                    "-p",
                    "xtask",
                    "--",
                    "verify-ui",
                    "wip",
                    "--no-build"
                ]),
                Some(runner),
                None,
                &Inside::Nothing
            ),
            words(&[
                "C:/x/target/gate-logs/xtask-runner-7.exe",
                "verify-ui",
                "wip",
                "--no-build"
            ])
        );
        let test = words(&["cargo", "test", "--locked", "-p", "xtask", "--lib"]);
        assert_eq!(launched(&test, Some(runner), None, &Inside::Nothing), test);
        let verb = words(&["cargo", "run", "--locked", "-p", "xtask", "--", "structure"]);
        assert_eq!(
            launched(&verb, None, None, &Inside::Nothing),
            verb,
            "without a copy the plan's spelling stands"
        );
        // A spelling without `--locked` is not this runner's line.
        let unlocked = words(&["cargo", "run", "-p", "xtask", "--", "structure"]);
        assert_eq!(
            launched(&unlocked, Some(runner), None, &Inside::Nothing),
            unlocked
        );
    }

    #[test]
    fn a_container_verb_names_this_runs_copy_and_a_cargo_in_there_does_not() {
        let runner = Path::new("C:/x/target/gate-logs/xtask-runner-7.exe");
        let verb = words(&[
            "cargo",
            "run",
            "--locked",
            "-p",
            "xtask",
            "--",
            "linux",
            "verify-ui",
            "wip",
            "--no-build",
        ]);
        assert_eq!(
            launched(&verb, Some(runner), Some("1758-40"), &Inside::Nothing),
            words(&[
                "C:/x/target/gate-logs/xtask-runner-7.exe",
                "linux",
                "--runner",
                "1758-40",
                "verify-ui",
                "wip",
                "--no-build"
            ])
        );
        // No copy prepared: the line is what it always was.
        assert_eq!(
            launched(&verb, Some(runner), None, &Inside::Nothing),
            words(&[
                "C:/x/target/gate-logs/xtask-runner-7.exe",
                "linux",
                "verify-ui",
                "wip",
                "--no-build"
            ])
        );
        // A cargo command in there is cargo's work whatever is prepared.
        for line in [
            words(&[
                "cargo",
                "run",
                "--locked",
                "-p",
                "xtask",
                "--",
                "linux",
                "test",
                "-p",
                "platitude-core",
            ]),
            words(&[
                "cargo", "run", "--locked", "-p", "xtask", "--", "linux", "bare",
            ]),
        ] {
            let started = launched(&line, Some(runner), Some("1758-40"), &Inside::Nothing);
            assert!(
                !started.contains(&"--runner".to_string()),
                "{started:?} is cargo's line"
            );
        }
    }

    /// A step's launcher can be ended whatever the step is, so whatever a
    /// step runs in a container is there under a mark: a verb in the gate's
    /// own, and any other line on the container it brings up.
    #[test]
    fn what_a_step_runs_in_a_container_is_started_under_its_mark() {
        let runner = Path::new("C:/x/target/gate-logs/xtask-runner-7.exe");
        let gates = "pgg-linux-gate-c-1758-40";
        let log = Path::new("C:/x/target/gate-logs/linux-12.log");
        let started = |line: &str| {
            let command = step(line);
            let inside = Inside::of(&command, Some(gates), "1758-40", log);
            launched(&command, Some(runner), Some("1758-40"), &inside)[1..].join(" ")
        };
        assert_eq!(
            started("linux verify-ui wip --no-build"),
            format!(
                "linux --runner 1758-40 --container {gates} --step 1758-40-linux-12 verify-ui \
                 wip --no-build"
            )
        );
        assert_eq!(started("linux bare"), "linux --step 1758-40-linux-12 bare");
        // Where the line runs on a Linux host, its launcher's end is its own.
        #[cfg(not(target_os = "linux"))]
        assert_eq!(
            started("linux clippy -p xtask"),
            "linux --step 1758-40-linux-12 clippy -p xtask"
        );
        assert_eq!(started("verify-ui wip"), "verify-ui wip");
    }

    /// With no container of the gate's up, a verb brings one up like any
    /// other line.
    #[test]
    #[cfg(not(target_os = "linux"))]
    fn a_verb_with_no_container_to_go_into_is_in_one_of_its_own() {
        let command = step("linux verify-ui wip");
        assert_eq!(
            Inside::of(&command, None, "1758-40", Path::new("linux-12.log")),
            Inside::ItsOwn {
                mark: "1758-40-linux-12".to_string()
            }
        );
    }

    #[test]
    fn a_build_that_failed_is_read_off_the_verbs_log() {
        let dir = crate::yard::Yard::new("gate-build");
        let log = dir.join("host-08.log");
        std::fs::write(
            &log,
            "building (release, automation)…\nerror[E0425]: cannot find value\n\
             error: could not compile `platitude-app` (bin \"platitude-gg\") due to 1 previous error\n",
        )
        .expect("a log");
        assert!(app_did_not_build(&log));
        // A line in CP932 beside it, as PowerShell writes one on a Japanese
        // Windows.
        std::fs::write(
            &log,
            b"Get-Item : \x83\x70\x83\x58\nerror: could not compile `platitude-app`\n",
        )
        .expect("a log");
        assert!(app_did_not_build(&log));
        std::fs::write(
            &log,
            "building (release, automation)…\nFAIL: wip in 2.1s (exit 1)\n",
        )
        .expect("a log");
        assert!(
            !app_did_not_build(&log),
            "a verb red on its own account is not a build that failed"
        );
        assert!(
            !app_did_not_build(&dir.join("host-99.log")),
            "no log, no build to have failed"
        );
    }
}
