//! The input event a window is being dealt, as the window system made it:
//! numbered as the events come, its stamp, its kind, the press it is or
//! belongs to and the hand's pointer press before that one, the press it
//! makes the hand's double-click with and the one it closes a double-click
//! with on the parts that answer one, and whether it lifts a finger — and
//! where each pointer's press went until it was let go, and how many keys
//! were pressed at the windows. A `MouseArea`'s press, a key in `Keys`, a
//! button's `pressed` carry no time of their own to QML, and when a press
//! was made is not when it is dealt — a frozen window deals presses made far
//! apart together, and one made inside a double-click's window late. The
//! app's QML reads the event from inside its own handler, and the count of
//! keys anywhere, through `InputTimes` (`platitude.ui.input`), which says
//! how.
//!
//! An application-wide event filter hears each input event as it is sent
//! to a window, before the window hands it to an item (`input_clock.h`,
//! which says what Qt reads and how long a record holds).

#![expect(
    unsafe_code,
    reason = "the CXX bridge to the C++ event filter is unsafe code of its own"
)]

use qtbridge::qobject;
use qtbridge::qtbridge_type_lib::QVariantMap;

use crate::encode::{Fields, Optional, Record, field, optional_field};
use crate::models::qml_register;

/// Puts the filter on the application, once; with the application up.
pub fn install() {
    ffi::install();
}

/// One input a window was dealt, as QML reads it (`InputTimes.dealt`). A
/// press is told by its number, and a number or a time there is none of is
/// a field left out.
#[derive(Debug, Clone, PartialEq)]
pub struct Dealt {
    /// The event's number, counting up as events come.
    serial: f64,
    /// When it was made, in the window system's 32 bits of milliseconds,
    /// one clock for every device; none for an event built with no stamp.
    stamp: Option<f64>,
    /// Its kind (`input_clock.h`'s `Kind`): 1 a pointer's press, 2 its
    /// release, 3 the double-click sent after a second press, 4 a key's
    /// press, 5 its release, 0 anything else.
    kind: i32,
    /// The press this input is, or its device's press it ends, follows or
    /// was made of (a release, the double-click event after a press, a
    /// mouse press made of a pen's).
    press: Option<f64>,
    /// The hand's latest press of a pointer — a mouse, a pen, a finger —
    /// made before that press. A key is none.
    prior: Option<f64>,
    /// The earlier press this press — or the press a double-click event
    /// follows — makes the hand's double-click with: a mouse's as Qt Gui
    /// pairs it, a finger's with the window's tap before it on any target
    /// (`input_clock.h`).
    partner: Option<f64>,
    /// The earlier press this press — or the press a double-click event
    /// follows — closes a double-click with on the parts that answer one:
    /// a mouse's as Qt Gui pairs it, a finger's with the tap a part took
    /// before it (`input_clock.h`).
    closes: Option<f64>,
    /// Whether it lifts a finger off a touch screen, which ends the hover
    /// the finger's contact made; `false` for a cancelled touch.
    lifts: bool,
}

impl Record for Dealt {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("serial", &self.serial)
            .put_some("stamp", self.stamp.as_ref())
            .put("kind", &self.kind)
            .put_some("press", self.press.as_ref())
            .put_some("prior", self.prior.as_ref())
            .put_some("partner", self.partner.as_ref())
            .put_some("closes", self.closes.as_ref())
            .put("lifts", &self.lifts)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            serial: field(map, "serial")?,
            stamp: optional_field(map, "stamp")?,
            kind: field(map, "kind")?,
            press: optional_field(map, "press")?,
            prior: optional_field(map, "prior")?,
            partner: optional_field(map, "partner")?,
            closes: optional_field(map, "closes")?,
            lifts: field(map, "lifts")?,
        })
    }
}

/// A number the C++ side answers: below 0 where there is none, as no
/// `Option` crosses from there.
pub(crate) fn known(number: f64) -> Option<f64> {
    (number >= 0.0).then_some(number)
}

/// What the window is being dealt, and what its presses came to, for QML.
#[derive(Default)]
pub struct InputClock;

#[qobject(ConvertToCamelCase, NoQmlElement)]
impl InputClock {
    /// The input being dealt; nothing outside a delivery.
    #[qslot]
    fn dealt(&self) -> Optional<Dealt> {
        Optional::new(known(ffi::dealt_serial()).map(|serial| Dealt {
            serial,
            stamp: known(ffi::dealt_stamp()),
            kind: ffi::dealt_kind(),
            press: known(ffi::dealt_press()),
            prior: known(ffi::dealt_prior()),
            partner: known(ffi::dealt_partner()),
            closes: known(ffi::dealt_closes()),
            lifts: ffi::dealt_lifts(),
        }))
    }

    /// Whether the pointer of the press numbered `press` went anywhere off
    /// the rectangle at `left`, `top` (the screen's coordinates) the size
    /// `width` by `height` between its press and now, as the window was
    /// dealt its moves — its right and bottom edges off it, as Qt Quick
    /// reads a part's (`input_clock.h`); `false` for a press with none
    /// kept (a key's, a run's, one long gone).
    #[qslot]
    fn strayed(&self, press: f64, left: f64, top: f64, width: f64, height: f64) -> bool {
        ffi::strayed(press, left, top, width, height)
    }

    /// Whether the pointer of the press numbered `press` went more than
    /// `threshold` from where it went down along either axis between its
    /// press and now, as a pointer handler reads a drag (`input_clock.h`);
    /// `false` for a press with none kept.
    #[qslot]
    fn dragged_past(&self, press: f64, threshold: f64) -> bool {
        ffi::dragged_past(press, threshold)
    }

    /// A part took the finger's press numbered `press`: it closes the tap
    /// a part took before it where it is that tap's second, else it is kept
    /// for the next tap to close where it `opens` one, and leaves none
    /// where not (`input_clock.h`'s `tapTaken`).
    #[qslot]
    fn tap_taken(&self, press: f64, opens: bool) {
        ffi::tap_taken(press, opens);
    }

    /// A part answering a double-click of its own took the mouse press
    /// numbered `press`: the press Qt Gui pairs it with next closes no
    /// double-click on the parts (`input_clock.h`'s `pairOwned`).
    #[qslot]
    fn pair_owned(&self, press: f64) {
        ffi::pair_owned(press);
    }

    /// How many keys have been pressed at the windows, a held key's repeats
    /// not counted and one a shortcut takes counted: one pressed between two
    /// reads moves it.
    #[qslot]
    fn keys_pressed(&self) -> f64 {
        ffi::keys_pressed()
    }
}

qml_register!(InputClock, "InputClock", singleton = true);

#[cxx_qt::bridge]
mod ffi {
    #[namespace = "platitude::input"]
    unsafe extern "C++" {
        include!("platitude-app/src/input_clock.h");
        fn install();
        #[rust_name = "dealt_serial"]
        fn dealtSerial() -> f64;
        #[rust_name = "dealt_stamp"]
        fn dealtStamp() -> f64;
        #[rust_name = "dealt_kind"]
        fn dealtKind() -> i32;
        #[rust_name = "dealt_press"]
        fn dealtPress() -> f64;
        #[rust_name = "dealt_prior"]
        fn dealtPrior() -> f64;
        #[rust_name = "dealt_partner"]
        fn dealtPartner() -> f64;
        #[rust_name = "dealt_closes"]
        fn dealtCloses() -> f64;
        #[rust_name = "tap_taken"]
        fn tapTaken(serial: f64, opens: bool);
        #[rust_name = "pair_owned"]
        fn pairOwned(serial: f64);
        #[rust_name = "keys_pressed"]
        fn keysPressed() -> f64;
        #[rust_name = "dealt_lifts"]
        fn dealtLifts() -> bool;
        fn strayed(press: f64, left: f64, top: f64, width: f64, height: f64) -> bool;
        #[rust_name = "dragged_past"]
        fn draggedPast(press: f64, threshold: f64) -> bool;
    }
}

#[cfg(test)]
mod tests {
    use super::{Dealt, known};
    use crate::encode::{Record, has_field};

    /// A number there is none of is a field left out, never one a reader
    /// could take for a press's.
    #[test]
    fn an_input_says_none_by_leaving_the_field_out() {
        let second = Dealt {
            serial: 4.0,
            stamp: known(20.0),
            kind: 1,
            press: known(4.0),
            prior: known(1.0),
            partner: known(1.0),
            closes: known(-1.0),
            lifts: false,
        };
        let said = second.to_map();
        assert!(has_field(&said, "partner"));
        assert!(!has_field(&said, "closes"));
        assert_eq!(Dealt::from_map(&said), Some(second));
    }
}
