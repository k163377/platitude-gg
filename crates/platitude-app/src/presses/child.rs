//! A scene run in a copy of this binary started for it (`qt_child`), with
//! the product's `ui` module staged under `platitude/ui`, as
//! `cargo xtask qmltest` stages it: the import path finds a module by its
//! directory's name. What the scene said comes back case by case.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Output;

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
    let out = child
        .env(SCENE_VAR, crate_dir.join(SCENES).join(scene))
        .env("QML_IMPORT_PATH", &import)
        // Qt's own lines — why a scene did not load, a warning from a part —
        // to the pipe the parent reads, not to a debugger: on Windows Qt
        // writes where no console is attached to `OutputDebugString`.
        .env("QT_FORCE_STDERR_LOGGING", "1")
        .output()
        .expect("the child starts");
    std::fs::remove_dir_all(&dir).expect("the staged module, with the child gone");
    said_by(&out)
}

/// The child's output read: its traces only where it exited cleanly — a
/// child that said every case and then went down tearing the engine down
/// has not passed them.
fn said_by(out: &Output) -> Said {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let output = format!(
        "exit {}\n{stdout}\n{}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let traces = if out.status.success() {
        Ok(stdout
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
    let out = Output {
        status: failed(),
        stdout: b"CASE\tnear\tpress[held] still\n".to_vec(),
        stderr: b"the engine went down".to_vec(),
    };
    let said = said_by(&out);
    let why = trace_in(&said, "near").expect_err("a case of a child that went down");
    assert!(
        why.contains("the engine went down"),
        "the child's own words come with it: {why}"
    );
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
