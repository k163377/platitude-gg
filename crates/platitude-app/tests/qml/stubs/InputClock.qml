pragma Singleton

import QtQuick

// Stands in for the app's `InputClock` under `qmltestrunner`, which registers no Rust type: nothing here hears the
// window's events, so every input reads as none a window was dealt (`InputTimes.unknown` — not `heard`, as a run's
// press), and a gesture timed by its inputs' own stamps falls back to the clock at dealing and its own timers. What the
// stamps decide is tested where the app's own clock hears presses stamped at times of the test's own (the app's
// `presses` Qt children).
QtObject {
    function serial() {
        return -1
    }
    function stamp() {
        return -1
    }
    function kind() {
        return 0
    }
    function press() {
        return -1
    }
    function prior() {
        return -1
    }
    function partner() {
        return -1
    }
    function closes() {
        return -1
    }
    function tapTaken(press, opens) {
    }
    function pairOwned(press) {
    }
    function keysPressed() {
        return 0
    }
    function lifts() {
        return false
    }
    function strayed(press, left, top, width, height) {
        return false
    }
    function draggedPast(press, threshold) {
        return false
    }
}
