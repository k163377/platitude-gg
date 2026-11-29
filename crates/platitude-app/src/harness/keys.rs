//! A key put in as the window system puts one in (`qt_handleKeyEvent`):
//! delivered before the call returns, Qt's shortcuts and the focused item's
//! own handlers answering it as they answer a keyboard's, and no turn of the
//! event loop of its own. QtTest's `keyClick` turns one after every key
//! (`QTest::simulateEvent`), which runs a sampler's next beat inside the
//! press that put the key in (`AutoActKeyMenuVerbs`' `amp-key`).
//!
//! Qt Gui exports the function for QtTest and declares it in none of its
//! own headers, so `keys.h` does, as `qtestkeyboard.h` does.
//!
//! And the key Qt reads in a control's text (`mnemonic`), which QML cannot
//! ask: the window's census checks every control's with it.

#![expect(
    unsafe_code,
    reason = "the CXX bridge to Qt Gui's key delivery is unsafe code of its own"
)]

/// Presses and releases `key` with `modifiers` held (`Qt::KeyboardModifier`'s
/// bits) in the window holding the focus, `text` the character it types.
/// False where no window holds the focus.
pub(super) fn click(key: i32, modifiers: i32, text: &str) -> bool {
    ffi::click_key(key, modifiers, text)
}

/// The key Qt reads in `text` where a control holds it
/// (`QKeySequence::mnemonic`), in Qt's portable spelling (`Alt+D`); empty for
/// none — always, where Qt reads no `&` (macOS).
pub(super) fn mnemonic(text: &str) -> String {
    ffi::mnemonic_of(text)
}

#[cxx_qt::bridge]
mod ffi {
    #[namespace = "platitude::harness"]
    unsafe extern "C++" {
        include!("platitude-app/src/harness/keys.h");
        #[rust_name = "click_key"]
        fn clickKey(key: i32, modifiers: i32, text: &str) -> bool;
        #[rust_name = "mnemonic_of"]
        fn mnemonicOf(text: &str) -> String;
    }
}
