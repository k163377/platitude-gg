//! A scene run in a copy of this binary started for it (`qt_child`), with
//! the product's `ui` module staged under `platitude/ui`, as
//! `cargo xtask qmltest` stages it: the import path finds a module by its
//! directory's name. What the scene said comes back case by case.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use cxx_qt::casting::Upcast;
use qtbridge::QmlElement;
use qtbridge::qtbridge_type_lib::{QGuiApplication, QQmlApplicationEngine};

use super::builds::SteppedBuilds;
use super::clock::SteppedClock;
use super::hand::PressHand;

/// The product's module, from the crate, and where under the import path
/// it is staged.
const UI: &str = "src/ui";
const MODULE: &str = "platitude/ui";
/// The scenes, from the crate.
const SCENES: &str = "tests/presses";
/// The child's mark: the scene's path.
const SCENE_VAR: &str = "PRESSES_SCENE";
/// Set where the scene's background builds run as it says (`builds`).
const BUILDS_VAR: &str = "PRESSES_STEPPED_BUILDS";
/// How long the child may say nothing before it is taken for hung — renewed
/// by every line it says (a case, Qt's own), so a slow machine slows each
/// case and fails none: far past a case's longest silent stretch (a count
/// lapsing on the product's idle timer, the window held still past it) and
/// a Qt start.
const SILENCE: Duration = Duration::from_secs(300);
/// The whole run's ceiling, for a child that talks on and never ends.
const WHOLE: Duration = Duration::from_secs(1800);

/// The child: a Qt application running the scene. Nothing without the
/// parent's mark, so a run of every ignored test does not start one in a
/// process the other tests share.
#[test]
#[ignore = "started by the scenes' tests, offscreen, as a process of its own"]
fn qml_side() {
    let Some(scene) = std::env::var_os(SCENE_VAR) else {
        return;
    };
    let mut app = QGuiApplication::new();
    // As the app's `main` does: the scene's presses are heard with their times.
    crate::input_clock::install();
    let mut engine = QQmlApplicationEngine::new();
    crate::qml_engine::arm(engine.pin_mut());
    // Before the scene loads: its window gives the engine a controller of its own only where it has none.
    if std::env::var_os(BUILDS_VAR).is_some() {
        super::builds::take(engine.pin_mut().upcast_pin());
    }
    PressHand::register();
    SteppedClock::register();
    SteppedBuilds::register();
    // The app's own singletons the staged `ui` files read: the clock that
    // times their gestures and the rules they ask by value.
    crate::input_clock::InputClock::register();
    crate::models::GitFacts::register();
    crate::qml_engine::load(
        engine.pin_mut(),
        &crate::urlpath::file_url(Path::new(&scene)),
    )
    .expect("the scene loads");
    app.pin_mut().exec();
    drop(engine);
    qtbridge::collect_garbage();
    drop(app);
}

/// What the child said: each case's trace — none at all where the child
/// did not end cleanly, whatever it said before — and the whole of its
/// output, for a case it did not say.
pub(super) struct Said {
    traces: Result<BTreeMap<String, String>, String>,
    output: String,
}

/// Runs `scene` (a file under `tests/presses`) in a child.
pub(super) fn run_scene(scene: &str) -> Said {
    run(scene, false)
}

/// Runs `scene` in a child whose background builds run as the scene says
/// (`builds::SteppedBuilds`).
pub(super) fn run_scene_building(scene: &str) -> Said {
    run(scene, true)
}

fn run(scene: &str, stepped_builds: bool) -> Said {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let stem = scene.trim_end_matches(".qml");
    let dir = crate::temp::root().join(format!("pgg-presses-{stem}-{}", std::process::id()));
    let import = dir.join("import");
    copy_module(&crate_dir.join(UI), &import.join(MODULE));
    let mut child = crate::qt_child::command("presses::child::qml_side");
    if stepped_builds {
        child.env(BUILDS_VAR, "1");
    }
    let started = child
        .env(SCENE_VAR, crate_dir.join(SCENES).join(scene))
        .env("QML_IMPORT_PATH", &import)
        // Qt's own lines — why a scene did not load, a warning from a part —
        // to the pipe the parent reads, not to a debugger: on Windows Qt
        // writes where no console is attached to `OutputDebugString`.
        .env("QT_FORCE_STDERR_LOGGING", "1")
        // Delivered as the app's are: Qt Quick merges a finger's moves the
        // window is dealt between two frames into one
        // (`QQuickDeliveryAgentPrivate::compressTouchEvent`), which is what a
        // part sees of them — turned off (`QML_NO_TOUCH_COMPRESSION`), a
        // scene would see moves no app sees. A scene that wants a move dealt
        // before the next has a frame drawn between them (`frame` steps).
        .env_remove("QML_NO_TOUCH_COMPRESSION")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the child starts");
    let heard = hear(started, SILENCE, WHOLE);
    std::fs::remove_dir_all(&dir).expect("the staged module, with the child gone");
    said_by(&heard)
}

/// What came of the child: how it ended, what it said on each stream, and
/// why it was given up on, if it was.
struct Heard {
    status: ExitStatus,
    stdout: String,
    stderr: String,
    given_up: Option<String>,
}

/// The child's lines, read as they come: given up on — killed, and said
/// so — once it has said nothing for `silence` or run for `whole`.
fn hear(mut child: Child, silence: Duration, whole: Duration) -> Heard {
    let (lines, said) = mpsc::channel::<(bool, String)>();
    let readers = [
        read_lines(child.stdout.take().expect("piped"), true, lines.clone()),
        read_lines(child.stderr.take().expect("piped"), false, lines),
    ];
    // waits(ceiling): names a hung child; every line renews the silence, and no case reads it
    let began = Instant::now();
    let (mut stdout, mut stderr) = (String::new(), String::new());
    let mut given_up = None;
    loop {
        let left = whole.saturating_sub(began.elapsed());
        match said.recv_timeout(silence.min(left)) {
            Ok((out, line)) => {
                let to = if out { &mut stdout } else { &mut stderr };
                to.push_str(&line);
                to.push('\n');
            }
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                given_up = Some(format!(
                    "the child was killed: silent for {silence:?} or running for {whole:?}"
                ));
                child.kill().expect("the hung child is killed");
                break;
            }
        }
    }
    let status = child.wait().expect("the child is reaped");
    for reader in readers {
        reader
            .join()
            .expect("a stream's reader ends with its stream");
    }
    // Lines said between the last read and the streams closing.
    while let Ok((out, line)) = said.try_recv() {
        let to = if out { &mut stdout } else { &mut stderr };
        to.push_str(&line);
        to.push('\n');
    }
    Heard {
        status,
        stdout,
        stderr,
        given_up,
    }
}

/// Sends each line of `stream` as it comes, marked as the child's standard
/// output (`out`) or its error stream.
fn read_lines(
    stream: impl Read + Send + 'static,
    out: bool,
    lines: mpsc::Sender<(bool, String)>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut line = Vec::new();
        while reader.read_until(b'\n', &mut line).unwrap_or(0) > 0 {
            let text = String::from_utf8_lossy(&line)
                .trim_end_matches(['\r', '\n'])
                .to_owned();
            if lines.send((out, text)).is_err() {
                return;
            }
            line.clear();
        }
    })
}

/// The child's output read: its traces only where it exited cleanly — a
/// child that said every case and then went down tearing the engine down
/// has not passed them, and one given up on has passed nothing.
fn said_by(heard: &Heard) -> Said {
    let output = format!(
        "exit {}{}\n{}\n{}",
        heard.status,
        heard
            .given_up
            .as_deref()
            .map(|why| format!(" ({why})"))
            .unwrap_or_default(),
        heard.stdout,
        heard.stderr
    );
    let traces = if heard.status.success() && heard.given_up.is_none() {
        Ok(heard
            .stdout
            .lines()
            .filter_map(|line| line.split_once("CASE\t"))
            .filter_map(|(_, rest)| rest.split_once('\t'))
            .map(|(case, trace)| (case.to_owned(), trace.to_owned()))
            .collect())
    } else {
        Err(format!("the child did not exit cleanly:\n{output}"))
    };
    Said { traces, output }
}

/// The QML and the qmldir of `from` into `to`, and each directory under it
/// as itself: the product's modules of singletons stand in `ui/<name>/`.
fn copy_module(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a directory for the staged module");
    for entry in std::fs::read_dir(from).expect("the product's module") {
        let path = entry.expect("an entry of the module").path();
        let Some(name) = path.file_name() else {
            continue;
        };
        if path.is_dir() {
            copy_module(&path, &to.join(name));
        } else if name == "qmldir" || path.extension().is_some_and(|e| e == "qml") {
            std::fs::copy(&path, to.join(name)).expect("a file of the module");
        }
    }
}

/// What the scene said of `case`.
pub(super) fn trace_in<'a>(said: &'a Said, case: &str) -> Result<&'a str, String> {
    let traces = said.traces.as_ref().map_err(Clone::clone)?;
    traces
        .get(case)
        .map(String::as_str)
        .ok_or_else(|| format!("the scene said nothing of {case}:\n{}", said.output))
}

/// A child that said every case and then went down is not taken at its
/// word.
#[test]
fn a_child_that_did_not_exit_cleanly_passes_no_case() {
    let heard = Heard {
        status: failed(),
        stdout: "CASE\tnear\tpress[held] still\n".to_owned(),
        stderr: "the engine went down".to_owned(),
        given_up: None,
    };
    let said = said_by(&heard);
    let why = trace_in(&said, "near").expect_err("a case of a child that went down");
    assert!(
        why.contains("the engine went down"),
        "the child's own words come with it: {why}"
    );
}

/// The mark of [`silent_side`]'s child.
const SILENT_VAR: &str = "PRESSES_SILENT_CHILD";

/// A child that says nothing and waits on input that never comes — a scene
/// hung. Nothing without the parent's mark.
#[test]
#[ignore = "started by a_silent_child_is_given_up_on, as a process of its own"]
fn silent_side() {
    if std::env::var_os(SILENT_VAR).is_none() {
        return;
    }
    let mut line = String::new();
    std::io::stdin()
        .read_line(&mut line)
        .expect("the parent's pipe");
}

/// A child that stops saying anything is killed once its silence runs out,
/// and passes nothing, whatever it said before.
#[test]
fn a_silent_child_is_given_up_on() {
    let mut command = crate::qt_child::command("presses::child::silent_side");
    let child = command
        .env(SILENT_VAR, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the child starts");
    // The child never speaks again: the silence runs out however slow the machine is.
    let heard = hear(child, Duration::from_millis(500), WHOLE);
    assert!(heard.given_up.is_some(), "a silent child is given up on");
    assert!(!heard.status.success(), "and killed");
    let said = said_by(&heard);
    let why = trace_in(&said, "any").expect_err("no case of a child given up on");
    assert!(why.contains("killed"), "the reason comes with it: {why}");
}

/// An exit status that is not success, as a process that went down leaves.
fn failed() -> std::process::ExitStatus {
    #[cfg(windows)]
    {
        use std::os::windows::process::ExitStatusExt;
        std::process::ExitStatus::from_raw(0xC000_0005)
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        std::process::ExitStatus::from_raw(11)
    }
}
