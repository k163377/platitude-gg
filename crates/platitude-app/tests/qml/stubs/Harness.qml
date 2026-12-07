pragma Singleton

import QtQuick

// Stands in for the app's `Harness` under `qmltestrunner`, which registers no Rust type (`cargo xtask qmltest` stages
// it into the `platitude` module): only what the harness's own machinery reads (`auto/Awaited.qml`,
// `auto/CompletionRoute.qml`, `auto/WindowCensus.qml`, `auto/WriteContract.qml`) — the run's name, the verb's, no held
// act, the key Qt reads in a control's text — and the lines it says, kept in order for a test to read back. A test that
// leans on anything else here is testing this stand-in, not the app.
QtObject {
    property string shotDir: "pictures/stages-run"
    property string autoAct: "stages"
    property bool faultHoldAct: false
    /// Every line said, in the order said.
    property var said: []

    function report(line) {
        said = said.concat([line])
    }
    /// `harness::keys::mnemonic`'s reading, done as `QKeySequence::mnemonic` does it: the first lone `&` marks the
    /// character after it, `&&` is the character itself.
    function mnemonicOf(text) {
        for (let at = text.indexOf("&"); at >= 0 && at + 1 < text.length; at = text.indexOf("&", at + 2)) {
            if (text[at + 1] !== "&")
                return "Alt+" + text[at + 1].toUpperCase()
        }
        return ""
    }
}
