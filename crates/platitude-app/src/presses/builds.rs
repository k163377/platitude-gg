//! The engine's background builds, run as a scene says (`builds.h`): an
//! `incubateObject(…, Qt.Asynchronous)` — a list's row past its edge, as
//! the window builds it a slice of wall clock at a go — builds only in
//! `run`, and stops where a build of the scene's calls `stop` from a
//! binding. Where a slice ends is then the scene's to say, not the
//! machine's speed, and what Qt does in the gap — a queued call run, or
//! none — is what the scene lets happen (`settle`). The window's picture is
//! read back here too: the scene has no `TestCase` to grab it.
//!
//! The controller stands in for the window's only where the scene's test
//! asked for it before the scene loaded (`child::run_scene_building`).

#![expect(
    unsafe_code,
    reason = "the CXX bridge to Qt QML's incubation controller is unsafe code of its own"
)]

use std::pin::Pin;

use cxx_qt_lib::QQmlEngine;
use qtbridge::{QmlElement, qobject};

use crate::encode::Optional;

#[derive(Default)]
pub struct SteppedBuilds;

#[qobject(ConvertToCamelCase, NoQmlElement)]
impl SteppedBuilds {
    /// Builds until a build stops them or none is left; answers how many
    /// are left — nothing where the scene's test did not ask for stepped
    /// builds.
    #[qslot]
    fn run(&self) -> Optional<i32> {
        counted(ffi::run_builds())
    }

    /// The build under way stops at the next point the builder checks: its
    /// next binding, part or completion.
    #[qslot]
    fn stop(&self) {
        ffi::stop_builds();
    }

    /// What was posted dealt, and what that posted, until nothing is left:
    /// the gap between two slices, or the turn after the last.
    #[qslot]
    fn settle(&self) {
        ffi::settle();
    }

    /// The window's picture at (x, y), drawn now: `#rrggbb`, empty off it.
    #[qslot]
    fn ink(&self, x: i32, y: i32) -> String {
        ffi::ink_at(x, y).to_string()
    }

    /// How many pixels of the `w` × `h` block at (ax, ay) differ from the
    /// block at (bx, by), in one picture of the window; nothing off it.
    #[qslot]
    fn apart(&self, ax: i32, ay: i32, bx: i32, by: i32, w: i32, h: i32) -> Optional<i32> {
        counted(ffi::pixels_apart(ax, ay, bx, by, w, h))
    }
}

/// A count the C++ side answers: below 0 where there is none, as no
/// `Option` crosses from there.
fn counted(count: i32) -> Optional<i32> {
    Optional::new((count >= 0).then_some(count))
}

impl QmlElement for SteppedBuilds {
    const URI: &str = "platitude";
    const ELEMENT_NAME: &str = "SteppedBuilds";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = false;
}

/// The stepped controller, on `engine`, before the scene loads.
pub fn take(engine: Pin<&mut QQmlEngine>) {
    ffi::take_builds(engine);
}

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qqmlengine.h");
        type QQmlEngine = cxx_qt_lib::QQmlEngine;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[namespace = "platitude::presses"]
    unsafe extern "C++" {
        include!("platitude-app/src/presses/builds.h");
        #[rust_name = "take_builds"]
        fn takeBuilds(engine: Pin<&mut QQmlEngine>);
        #[rust_name = "run_builds"]
        fn runBuilds() -> i32;
        #[rust_name = "stop_builds"]
        fn stopBuilds();
        fn settle();
        #[rust_name = "ink_at"]
        fn inkAt(x: i32, y: i32) -> QString;
        #[rust_name = "pixels_apart"]
        fn pixelsApart(ax: i32, ay: i32, bx: i32, by: i32, w: i32, h: i32) -> i32;
    }
}
