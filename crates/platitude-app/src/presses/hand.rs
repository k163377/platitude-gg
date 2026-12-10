//! The hand a scene puts its input in with — the one device every scene
//! shares. Two roads for a mouse button: sent to the window stamped with
//! the time the scene names, as `TestEvent`'s presses go (`hand.h`'s
//! `put`) — for what the app times itself, a `TapHandler`'s taps, the
//! clock coming round, a press and its release held for times of their
//! own — and through the window system's road (`systemPut`), where Qt Gui
//! reads the presses as a hand's and sends its own double-click event —
//! for that event, the order a `MouseArea` tells things in, and the hit
//! test and wiring a hand's press goes through. Keys are sent stamped as
//! the first road's presses are. Every step is dealt before the call
//! returns; one dealt late is one put in after the window was held still
//! ([`PressHand`]'s `hold`), its time still the one it was made at. A
//! finger goes down and up through the window system's road, as
//! `QTest`'s touch does.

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

/// `Qt::LeftButton`, the button the bare steps press.
const LEFT: i32 = 1;

/// The scene's hand. `at` is when a step was made, in milliseconds as an
/// event's `timestamp`; `button` a `Qt.MouseButton`, `mods` the
/// `Qt.KeyboardModifier`s held. Each step answers whether there was a
/// window to put it in.
#[derive(Default)]
pub struct PressHand;

#[qobject(ConvertToCamelCase, NoQmlElement)]
impl PressHand {
    /// The left button, nothing held.
    #[qslot]
    fn press(&self, x: i32, y: i32, at: u32) -> bool {
        ffi::press_button(x, y, at, LEFT, 0)
    }

    #[qslot]
    fn drag(&self, x: i32, y: i32, at: u32) -> bool {
        ffi::move_button(x, y, at, 0)
    }

    #[qslot]
    fn release(&self, x: i32, y: i32, at: u32) -> bool {
        ffi::release_button(x, y, at, LEFT, 0)
    }

    /// Any button, with modifiers held.
    #[qslot]
    fn press_with(&self, x: i32, y: i32, at: u32, button: i32, mods: i32) -> bool {
        ffi::press_button(x, y, at, button, mods)
    }

    #[qslot]
    fn release_with(&self, x: i32, y: i32, at: u32, button: i32, mods: i32) -> bool {
        ffi::release_button(x, y, at, button, mods)
    }

    /// Through the window system's road. `at` an `int`'s worth.
    #[qslot]
    fn system_press(&self, x: i32, y: i32, at: i32, button: i32, mods: i32) -> bool {
        ffi::system_press(x, y, at, button, mods)
    }

    #[qslot]
    fn system_move(&self, x: i32, y: i32, at: i32, mods: i32) -> bool {
        ffi::system_move(x, y, at, mods)
    }

    #[qslot]
    fn system_release(&self, x: i32, y: i32, at: i32, button: i32, mods: i32) -> bool {
        ffi::system_release(x, y, at, button, mods)
    }

    /// A key (`Qt.Key`) down or up; `text` the character it types, 0 for
    /// none; `repeat`, a held key repeating.
    #[qslot]
    fn key(&self, down: bool, key: i32, at: u32, mods: i32, text: i32, repeat: bool) -> bool {
        ffi::put_key(down, key, at, mods, text, repeat)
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
        // waits(timed): the window frozen past the window a case is timed by, a floor no load can break — a late turn
        // only holds it longer
        std::thread::sleep(Duration::from_millis(u64::try_from(ms).unwrap_or(0)));
    }

    /// One case, as the scene saw it.
    #[qslot]
    fn say(&self, case: String, trace: String) {
        println!("CASE\t{case}\t{trace}");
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
        #[rust_name = "press_button"]
        fn pressButton(x: i32, y: i32, at: u32, button: i32, mods: i32) -> bool;
        #[rust_name = "move_button"]
        fn moveButton(x: i32, y: i32, at: u32, mods: i32) -> bool;
        #[rust_name = "release_button"]
        fn releaseButton(x: i32, y: i32, at: u32, button: i32, mods: i32) -> bool;
        #[rust_name = "system_press"]
        fn systemPress(x: i32, y: i32, at: i32, button: i32, mods: i32) -> bool;
        #[rust_name = "system_move"]
        fn systemMove(x: i32, y: i32, at: i32, mods: i32) -> bool;
        #[rust_name = "system_release"]
        fn systemRelease(x: i32, y: i32, at: i32, button: i32, mods: i32) -> bool;
        #[rust_name = "put_key"]
        fn putKey(down: bool, key: i32, at: u32, mods: i32, text: i32, repeat: bool) -> bool;
        fn touch(down: bool, x: i32, y: i32) -> bool;
    }
}
