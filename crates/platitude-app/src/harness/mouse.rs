//! A left double-click put in as the window system puts one in
//! (`qt_handleMouseEvent`): delivered before the call returns, its presses
//! stamped inside the platform's double-click window, so Qt sends the
//! double-click event on the second as it does for a hand's, and a split
//! bar, which counts a double by its presses' stamps (`SplitHandleBar`),
//! reads one. QtTest's `mouseDoubleClickSequence` stamps its second press
//! more than half a second after its first, past the offscreen platform's
//! window.
//!
//! Qt Gui exports the function for QtTest and declares it in none of its
//! own headers, so `mouse.h` does, as `qtestmouse.h` does.

#![expect(
    unsafe_code,
    reason = "the CXX bridge to Qt Gui's mouse delivery is unsafe code of its own"
)]

/// A left double-click at (x, y), in window coordinates, in the window
/// holding the focus. False where no window holds the focus.
pub(super) fn double_click(x: i32, y: i32) -> bool {
    ffi::double_click_left(x, y)
}

#[cxx_qt::bridge]
mod ffi {
    #[namespace = "platitude::harness"]
    unsafe extern "C++" {
        include!("platitude-app/src/harness/mouse.h");
        #[rust_name = "double_click_left"]
        fn doubleClickLeft(x: i32, y: i32) -> bool;
    }
}
