//! The clock a scene runs the animation timer on: QML's `Timer` and every
//! animation move only when the scene steps it (`clock.h`), so a deadline
//! comes when the scene says the time has passed — never sooner, and never
//! later because the machine was busy. Only for a scene with no window: a
//! shown window's render loop drives the animation timer itself.

#![expect(
    unsafe_code,
    reason = "the CXX bridge to Qt Core's animation driver is unsafe code of its own"
)]

use qtbridge::{QmlElement, qobject};

#[derive(Default)]
pub struct SteppedClock;

#[qobject(ConvertToCamelCase, NoQmlElement)]
impl SteppedClock {
    /// Stands the stepped clock in for the animation timer's own, once.
    #[qslot]
    fn take(&self) {
        ffi::take_clock();
    }

    /// `ms` passes, frame by frame.
    #[qslot]
    fn step(&self, ms: i32) {
        ffi::step_clock(ms);
    }
}

impl QmlElement for SteppedClock {
    const URI: &str = "platitude";
    const ELEMENT_NAME: &str = "SteppedClock";
    const MAJOR_VERSION: u8 = 1;
    const MINOR_VERSION: u8 = 0;
    const IS_SINGLETON: bool = false;
}

#[cxx_qt::bridge]
mod ffi {
    #[namespace = "platitude::presses"]
    unsafe extern "C++" {
        include!("platitude-app/src/presses/clock.h");
        #[rust_name = "take_clock"]
        fn takeClock();
        #[rust_name = "step_clock"]
        fn stepClock(ms: i32);
    }
}
