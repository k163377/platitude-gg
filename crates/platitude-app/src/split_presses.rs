//! The split bar's double-click (`SplitHandleBar`) under real presses, each
//! made at a time of the test's own. When a press was made and when it is
//! dealt are two things a frozen window parts, and QML's `TestCase` cannot
//! part them: it stamps each press more than half a second after the
//! release before it (`quicktestevent.cpp`), past the offscreen platform's
//! double-click window, so no two presses of its own make a double.
//!
//! The presses go in as `TestEvent`'s go in, sent to the window and dealt
//! before the call returns, each stamped with the 32-bit time the scene
//! names (`split_presses.h`); one dealt late is one put in after the window
//! was held still past the double-click window ([`PressHand`]'s `hold`),
//! its time still the one it was made at. A finger goes down and up through
//! the window system's road, as `QTest`'s touch does.
//!
//! The QML runs offscreen in a copy of this binary started for it
//! (`qt_child`), on [`SCENE`] — a real `SplitView` of `SplitHandleBar`s
//! under the `SplitBarWatch` that hands a bar the time of the press that
//! took it — with the product's `ui` module staged under `platitude/ui`,
//! as `cargo xtask qmltest` stages it: the import path finds a module by
//! its directory's name.

#![expect(
    unsafe_code,
    reason = "the CXX bridge to Qt Gui's input delivery is unsafe code of its own"
)]
#![expect(
    clippy::print_stdout,
    reason = "the QML side says each case on stdout, where the parent reads it"
)]

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Output;
use std::sync::OnceLock;
use std::time::Duration;

use qtbridge::qtbridge_type_lib::{QGuiApplication, QQmlApplicationEngine};
use qtbridge::{QmlElement, qobject};

/// The scene the child runs, from the crate.
const SCENE: &str = "tests/presses/SplitPresses.qml";
/// The product's module, from the crate, and where under the import path
/// it is staged.
const UI: &str = "src/ui";
const MODULE: &str = "platitude/ui";
/// The child's mark: the scene's path.
const SCENE_VAR: &str = "SPLIT_PRESSES_SCENE";

/// The scene's hand: the left button at a point of the window, made at the
/// time the scene names (milliseconds, as an event's `timestamp`), and a
/// finger. Each step answers whether there was a window to put it in.
#[derive(Default)]
pub struct PressHand;

#[qobject(ConvertToCamelCase, NoQmlElement)]
impl PressHand {
    #[qslot]
    fn press(&self, x: i32, y: i32, at: u32) -> bool {
        ffi::press_left(x, y, at)
    }

    #[qslot]
    fn drag(&self, x: i32, y: i32, at: u32) -> bool {
        ffi::move_left(x, y, at)
    }

    #[qslot]
    fn release(&self, x: i32, y: i32, at: u32) -> bool {
        ffi::release_left(x, y, at)
    }

    /// A finger put down at (x, y), or lifted there.
    #[qslot]
    fn touch(&self, down: bool, x: i32, y: i32) -> bool {
        ffi::touch(down, x, y)
    }

    /// Holds the window still for `ms`, as a busy machine holds it: what is
    /// put in next is dealt that much later than it was made.
    #[qslot]
    fn hold(&self, ms: i32) {
        // waits(timed): the window frozen past the platform's double-click window, a floor no load can break — a
        // late turn only holds it longer
        std::thread::sleep(Duration::from_millis(u64::try_from(ms).unwrap_or(0)));
    }

    /// One case, as the scene saw it.
    #[qslot]
    fn say(&self, case: String, trace: String) {
        println!("SPLIT\t{case}\t{trace}");
    }
}

/// In `platitude`, the module the app's own types are registered in, which
/// the staged `ui` files import whether or not they reach into it.
impl QmlElement for PressHand {
    const URI: &str = "platitude";
    const ELEMENT_NAME: &str = "PressHand";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = false;
}

#[cxx_qt::bridge]
mod ffi {
    #[namespace = "platitude::presses"]
    unsafe extern "C++" {
        include!("platitude-app/src/split_presses.h");
        #[rust_name = "press_left"]
        fn pressLeft(x: i32, y: i32, at: u32) -> bool;
        #[rust_name = "move_left"]
        fn moveLeft(x: i32, y: i32, at: u32) -> bool;
        #[rust_name = "release_left"]
        fn releaseLeft(x: i32, y: i32, at: u32) -> bool;
        fn touch(down: bool, x: i32, y: i32) -> bool;
    }
}

/// The child: a Qt application running the scene. Nothing without the
/// parent's mark, so a run of every ignored test does not start one in a
/// process the other tests share.
#[test]
#[ignore = "started by the tests below, offscreen, as a process of its own"]
fn qml_side() {
    let Some(scene) = std::env::var_os(SCENE_VAR) else {
        return;
    };
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    crate::qml_engine::arm(engine.pin_mut());
    PressHand::register();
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
struct Said {
    traces: Result<BTreeMap<String, String>, String>,
    output: String,
}

/// The child's run, once for every test here.
fn said() -> &'static Said {
    static SAID: OnceLock<Said> = OnceLock::new();
    SAID.get_or_init(run_scene)
}

fn run_scene() -> Said {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = crate::temp::root().join(format!("pgg-split-presses-{}", std::process::id()));
    let import = dir.join("import");
    copy_module(&crate_dir.join(UI), &import.join(MODULE));
    let out = crate::qt_child::command("split_presses::qml_side")
        .env(SCENE_VAR, crate_dir.join(SCENE))
        .env("QML_IMPORT_PATH", &import)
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
            .filter_map(|line| line.split_once("SPLIT\t"))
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

/// What the bar raised at each step of `case`, and whether the bar ended
/// where it began.
fn trace_in<'a>(said: &'a Said, case: &str) -> Result<&'a str, String> {
    let traces = said.traces.as_ref().map_err(Clone::clone)?;
    traces
        .get(case)
        .map(String::as_str)
        .ok_or_else(|| format!("the scene said nothing of {case}:\n{}", said.output))
}

fn trace(case: &str) -> &'static str {
    trace_in(said(), case).unwrap_or_else(|why| panic!("{why}"))
}

/// Two presses, each let go, on one bar.
const TWO: &str = "press[held] release[let go] press[held] release[let go]";
/// The same, a double: raised once, as the second press lets go and after
/// the bar says it is let go.
const DOUBLE: &str = "press[held] release[let go] press[held] release[let go doubled]";

#[test]
fn one_press_is_no_double() {
    assert_eq!(trace("one"), "press[held] release[let go] still");
}

#[test]
fn two_presses_made_inside_the_window_are_a_double_once_the_second_lets_go() {
    assert_eq!(trace("near"), format!("{DOUBLE} still"));
}

/// A frozen window deals two presses together however far apart they were
/// made: the time read is the one they were made at.
#[test]
fn presses_made_apart_but_dealt_together_are_no_double() {
    assert_eq!(trace("far"), format!("{TWO} still"));
}

/// A second press dealt past the window, made inside it, is still the
/// second of a double.
#[test]
fn a_second_press_dealt_late_is_still_a_double() {
    assert_eq!(
        trace("late"),
        "press[held] release[let go] hold[] press[held] release[let go doubled] still"
    );
}

/// Press to press, the platform's interval itself included.
#[test]
fn the_window_runs_its_whole_length_and_no_further() {
    assert_eq!(trace("edge"), format!("{DOUBLE} still"));
    assert_eq!(trace("past"), format!("{TWO} still"));
}

/// The window system's clock is 32 bits of milliseconds on Windows and X11,
/// and comes round to 0: the time between two presses runs across it.
#[test]
fn the_window_runs_across_the_clock_coming_round() {
    assert_eq!(trace("round-near"), format!("{DOUBLE} still"));
    assert_eq!(trace("round-far"), format!("{TWO} still"));
}

/// A finger held down elsewhere is the point the window's watcher follows,
/// and it hears no mouse press while it does: a press whose time was not
/// heard is half of no double, however far apart the presses were made —
/// as close as a double's, too.
#[test]
fn presses_whose_time_went_unheard_are_no_double() {
    assert_eq!(trace("finger"), format!("touch[] {TWO} lift[] still"));
    assert_eq!(trace("finger-near"), format!("touch[] {TWO} lift[] still"));
}

/// The split moves the bar with any tremor of the hand; past the platform's
/// double-click distance, on either press, the press was a drag.
#[test]
fn a_drag_on_either_press_is_no_double_and_a_tremor_is() {
    assert_eq!(
        trace("drag-first"),
        "press[held] drag[] release[let go] press[held] release[let go] moved"
    );
    assert_eq!(
        trace("drag-second"),
        "press[held] release[let go] press[held] drag[] release[let go] moved"
    );
    assert_eq!(
        trace("tremor-first"),
        "press[held] drag[] release[let go] press[held] release[let go doubled] moved"
    );
    assert_eq!(
        trace("tremor-second"),
        "press[held] release[let go] press[held] drag[] release[let go doubled] moved"
    );
}

/// A child that said every case and then went down is not taken at its
/// word.
#[test]
fn a_child_that_did_not_exit_cleanly_passes_no_case() {
    let out = Output {
        status: failed(),
        stdout: format!("SPLIT\tnear\t{DOUBLE} still\n").into_bytes(),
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
