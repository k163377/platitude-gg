//! The hand a scene puts its presses in with. The presses go in as
//! `TestEvent`'s go in, sent to the window and dealt before the call
//! returns, each stamped with the 32-bit time the scene names (`hand.h`);
//! one dealt late is one put in after the window was held still past the
//! double-click window ([`PressHand`]'s `hold`), its time still the one it
//! was made at. A finger goes down and up through the window system's
//! road, as `QTest`'s touch does.

#![expect(
    unsafe_code,
    reason = "the CXX bridge to Qt Gui's input delivery is unsafe code of its own"
)]
#![expect(
    clippy::print_stdout,
    reason = "the QML side says each case on stdout, where the parent reads it"
)]

use std::time::Duration;

use qtbridge::{QmlElement, qobject};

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
        include!("platitude-app/src/presses/hand.h");
        #[rust_name = "press_left"]
        fn pressLeft(x: i32, y: i32, at: u32) -> bool;
        #[rust_name = "move_left"]
        fn moveLeft(x: i32, y: i32, at: u32) -> bool;
        #[rust_name = "release_left"]
        fn releaseLeft(x: i32, y: i32, at: u32) -> bool;
        fn touch(down: bool, x: i32, y: i32) -> bool;
    }
}
