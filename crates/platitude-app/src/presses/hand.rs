//! The hand a scene puts its input in with — the one device every scene
//! shares. Two roads for a mouse button: sent to the window stamped with
//! the time the scene names, as `TestEvent`'s presses go (`hand.h`'s
//! `put`) — for what the app times itself, the clock coming round, a press
//! and its release held for times of their own; no double-click event
//! follows a second press — and through the window system's road
//! (`systemPut`), where Qt Gui reads the presses as a hand's and sends its
//! own double-click event — for that event, the order a `MouseArea` tells
//! things in, and the hit test and wiring a hand's press goes through.
//! Keys are sent stamped as the first road's presses are, or through the
//! window system's road (`systemKey`), where Qt Gui tries the
//! application's shortcuts with a press first. A finger goes
//! down, moves and lifts through the window system's road, as `QTest`'s
//! touch does, stamped at the time the scene names. Every step is sent
//! the window before the call returns, and dealt there, as the app's are:
//! a finger's move Qt Quick holds until the next frame, or until the next
//! press or lift goes in, merged with the moves after it — a scene draws
//! a frame between two moves to have the first dealt alone. One dealt late
//! is one put in after the window was held still ([`PressHand`]'s `hold`),
//! its time still the one it was made at. The hand also tells how many
//! double-click events Qt Gui sent the window, and how many Qt Quick made
//! of a finger's taps and sent an item.

#![expect(
    unsafe_code,
    reason = "the CXX bridge to Qt Gui's input delivery is unsafe code of its own"
)]
#![expect(
    clippy::print_stdout,
    reason = "the QML side says each case on stdout, where the parent reads it"
)]

use std::time::Duration;

use qtbridge::qtbridge_type_lib::QVariantMap;
use qtbridge::{QmlElement, qobject};

use crate::encode::{Fields, Optional, Record, field, optional_field};
use crate::input_clock::known;

/// `Qt::LeftButton`, the button the bare steps press.
const LEFT: i32 = 1;

/// The press a step was dealt as, by the numbers the app's clock has for
/// it, read before the clock's record of it ends.
#[derive(Debug, Clone)]
pub struct Stepped {
    /// The press's own number, carried by the double-click event after it
    /// (`InputTimes.dealt`'s `press`).
    press: f64,
    /// The earlier press the clock paired it with as the hand's
    /// double-click (`InputTimes.secondPress`).
    partner: Option<f64>,
    /// The earlier press the clock has it close a double-click with on the
    /// parts that answer one (`InputTimes.closesDouble`).
    closes: Option<f64>,
}

impl Record for Stepped {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("press", &self.press)
            .put_some("partner", self.partner.as_ref())
            .put_some("closes", self.closes.as_ref())
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            press: field(map, "press")?,
            partner: optional_field(map, "partner")?,
            closes: optional_field(map, "closes")?,
        })
    }
}

/// The scene's hand. (`x`, `y`) is a point in the window's coordinates,
/// as the scene names it — a mouse's goes in as it is, a finger's at the
/// whole pixel nearest it (`hand.h`'s `touch`); `at` is when a step was
/// made, in milliseconds as an event's `timestamp`; `button` a
/// `Qt.MouseButton`, `mods` the `Qt.KeyboardModifier`s held. Each step
/// answers whether there was a window to put it in.
#[derive(Default)]
pub struct PressHand;

#[qobject(ConvertToCamelCase, NoQmlElement)]
impl PressHand {
    /// The left button, nothing held.
    #[qslot]
    fn press(&self, x: f64, y: f64, at: u32) -> bool {
        ffi::press_button(x, y, at, LEFT, 0)
    }

    /// The hand carried to (x, y), with whatever buttons it holds down —
    /// none between a release and the next press.
    #[qslot]
    fn move_to(&self, x: f64, y: f64, at: u32) -> bool {
        ffi::move_button(x, y, at, 0)
    }

    #[qslot]
    fn release(&self, x: f64, y: f64, at: u32) -> bool {
        ffi::release_button(x, y, at, LEFT, 0)
    }

    /// Any button, with modifiers held.
    #[qslot]
    fn press_with(&self, x: f64, y: f64, at: u32, button: i32, mods: i32) -> bool {
        ffi::press_button(x, y, at, button, mods)
    }

    #[qslot]
    fn release_with(&self, x: f64, y: f64, at: u32, button: i32, mods: i32) -> bool {
        ffi::release_button(x, y, at, button, mods)
    }

    /// Through the window system's road. `at` an `int`'s worth.
    #[qslot]
    fn system_press(&self, x: f64, y: f64, at: i32, button: i32, mods: i32) -> bool {
        ffi::system_press(x, y, at, button, mods)
    }

    #[qslot]
    fn system_move(&self, x: f64, y: f64, at: i32, mods: i32) -> bool {
        ffi::system_move(x, y, at, mods)
    }

    #[qslot]
    fn system_release(&self, x: f64, y: f64, at: i32, button: i32, mods: i32) -> bool {
        ffi::system_release(x, y, at, button, mods)
    }

    /// A key (`Qt.Key`) down or up; `text` the character it types, 0 for
    /// none; `repeat`, a held key repeating.
    #[qslot]
    fn key(&self, down: bool, key: i32, at: u32, mods: i32, text: i32, repeat: bool) -> bool {
        ffi::put_key(down, key, at, mods, text, repeat)
    }

    /// The same through the window system's road, which tries the
    /// application's shortcuts with a press before the window is sent it.
    #[qslot]
    fn system_key(
        &self,
        down: bool,
        key: i32,
        at: u32,
        mods: i32,
        text: i32,
        repeat: bool,
    ) -> bool {
        ffi::system_key(down, key, at, mods, text, repeat)
    }

    /// A finger put down at (x, y), or lifted there, at `at`: stamped on
    /// the clock the mouse and the keys are, as a platform stamps one.
    #[qslot]
    fn touch(&self, down: bool, x: f64, y: f64, at: u32) -> bool {
        ffi::touch(down, x, y, at)
    }

    /// The finger, down, carried to (x, y) at `at`.
    #[qslot]
    fn slide(&self, x: f64, y: f64, at: u32) -> bool {
        ffi::slide(x, y, at)
    }

    /// A frame drawn in this turn, Qt Quick dealing first what it held of a
    /// finger's moves (`hand.h`'s `drawFrame`).
    #[qslot]
    fn draw_frame(&self) -> bool {
        ffi::draw_frame()
    }

    /// How many double-click events Qt Gui has sent the window: whether Qt
    /// read two presses as a double, whatever the app made of them.
    #[qslot]
    fn doubles(&self) -> i32 {
        ffi::doubles_sent()
    }

    /// How many double-click events Qt Quick has made of a finger's taps
    /// and sent to an item — none of them is sent the window, so
    /// [`doubles`](Self::doubles) never counts them.
    #[qslot]
    fn finger_doubles(&self) -> i32 {
        ffi::finger_doubles_sent()
    }

    /// The press the latest step that pressed was dealt as; nothing before
    /// any.
    #[qslot]
    fn stepped(&self) -> Optional<Stepped> {
        Optional::new(known(ffi::step_press()).map(|press| Stepped {
            press,
            partner: known(ffi::step_partner()),
            closes: known(ffi::step_closes()),
        }))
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
        fn pressButton(x: f64, y: f64, at: u32, button: i32, mods: i32) -> bool;
        #[rust_name = "move_button"]
        fn moveButton(x: f64, y: f64, at: u32, mods: i32) -> bool;
        #[rust_name = "release_button"]
        fn releaseButton(x: f64, y: f64, at: u32, button: i32, mods: i32) -> bool;
        #[rust_name = "system_press"]
        fn systemPress(x: f64, y: f64, at: i32, button: i32, mods: i32) -> bool;
        #[rust_name = "system_move"]
        fn systemMove(x: f64, y: f64, at: i32, mods: i32) -> bool;
        #[rust_name = "system_release"]
        fn systemRelease(x: f64, y: f64, at: i32, button: i32, mods: i32) -> bool;
        #[rust_name = "put_key"]
        fn putKey(down: bool, key: i32, at: u32, mods: i32, text: i32, repeat: bool) -> bool;
        #[rust_name = "system_key"]
        fn systemKey(down: bool, key: i32, at: u32, mods: i32, text: i32, repeat: bool) -> bool;
        fn touch(down: bool, x: f64, y: f64, at: u32) -> bool;
        fn slide(x: f64, y: f64, at: u32) -> bool;
        #[rust_name = "draw_frame"]
        fn drawFrame() -> bool;
        #[rust_name = "doubles_sent"]
        fn doublesSent() -> i32;
        #[rust_name = "finger_doubles_sent"]
        fn fingerDoublesSent() -> i32;
        #[rust_name = "step_press"]
        fn stepPress() -> f64;
        #[rust_name = "step_partner"]
        fn stepPartner() -> f64;
        #[rust_name = "step_closes"]
        fn stepCloses() -> f64;
    }
}
