//! A held Escape is one press (デザイン規約 §hover のツールチップ「Esc が
//! 下ろすのは一番上の下ろせるもの」): an application-wide event filter
//! takes its repeats, so what the press took down is all that goes, and
//! what it uncovers — the report behind, the screen's question, the box
//! under its menu, the page — waits for a press of its own. Nothing in the
//! app answers a repeated Escape, so what takes one — a key handler, a
//! `Shortcut`, a popup's `CloseOnEscape` — asks nothing of the event.

#![expect(
    unsafe_code,
    reason = "the CXX bridge to the C++ event filter is unsafe code of its own"
)]

/// Puts the filter on the application, once; with the application up.
pub fn install() {
    ffi::install();
}

#[cxx_qt::bridge]
mod ffi {
    #[namespace = "platitude::escape"]
    unsafe extern "C++" {
        include!("platitude-app/src/held_escape.h");
        fn install();
    }
}
