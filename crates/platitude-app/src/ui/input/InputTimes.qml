// When the input a window is being dealt was made, which press it belongs to, what the hand pressed before that, and
// whether that press is the second of a double-click as Qt reads one — for a gesture timed by the hand rather than by
// when the window gets round to it. A frozen window deals presses made far apart together, and deals one made inside a
// gesture's window late; neither the clock at dealing nor a timer closing the window, which runs in a turn a busy
// machine gives late, can tell those apart. The window system stamps each event as it is made, and the app hears every
// input event a window is sent before the window hands it on (`InputClock`, Rust's `input_clock`, whose header says
// what Qt reads and where).
//
// **Read inside the handler of the event it is about**, synchronously: a `MouseArea`'s press, a `TapHandler`'s
// `pressed`, `Keys`, a button's `pressed` all run inside the window's delivery of that one event. Read anywhere else —
// a timer, a later turn (`TurnLater`), code a press only set going — it answers nothing (`unknown`) once the event loop
// has turned. A run's press, made by calling a handler with no event behind it, is no input a window was dealt
// (`heard`), and whoever reads one times it by its own timers (`HoldDriver`, `ReclickGesture`); an input a window was
// dealt with no time (an event built without one) is a hand's all the same, whose time cannot be compared.
//
// **One clock for every device**: each platform's window system stamps all its devices' inputs on one, so a key's
// time and a click's compare. The stamps are 32 bits of milliseconds on Windows (`MSG.time`), X11 and Wayland and come
// round to 0 every 49.7 days; the time between two is their difference as an unsigned 32-bit count (`stampsApart`),
// which runs across that and is the same on a platform whose clock is wider for any two less than that apart.
//
// **A double-click is Qt's own reading** (`secondPress`): a mouse press Qt Gui sends as a double's second, with the
// mouse press it sent before; a finger's tap, with the tap before it on the window as Qt Quick measures one. Qt Gui's
// double-click event follows such a press, carrying it.
pragma Singleton

import QtQuick
import platitude

QtObject {
    id: times

    /// The kinds an input is dealt as (`input_clock.h`'s `Kind`).
    readonly property int press: 1
    readonly property int release: 2
    /// The double-click Qt Gui sends right after a second press, with that press's stamp: no press of its own.
    readonly property int double: 3
    readonly property int keyDown: 4
    readonly property int keyUp: 5

    /// Nothing heard: no input, or a read outside a delivery.
    readonly property var unknown: ({ "serial": -1, "stamp": -1, "kind": 0, "press": -1, "prior": -1,
                                      "partner": -1, "lifts": false })

    /// The input being dealt: `serial`, numbering inputs as they come (one input is one number however many handlers
    /// hear it), `stamp` (-1 for no time), `kind`, the press it is or belongs to — `press`, that press's `serial`: its
    /// own device's latest for a release, a double-click event, a held key's repeat or a mouse press made of a pen's,
    /// its own finger's for a finger's move or lift —, `prior`, the `serial` of the hand's latest press of a pointer
    /// before that one (a key's is none), `partner`, the `serial` of the earlier
    /// press that press makes a double-click with as Qt reads one, -1 for none, and `lifts`, whether it lifts a finger
    /// off a touch screen — the hover a finger's contact made ends inside that delivery (`input_clock.h`). `unknown`
    /// outside a delivery.
    function dealt() {
        const serial = InputClock.serial()
        if (serial < 0)
            return times.unknown
        return {
            "serial": serial,
            "stamp": InputClock.stamp(),
            "kind": InputClock.kind(),
            "press": InputClock.press(),
            "prior": InputClock.prior(),
            "partner": InputClock.partner(),
            "lifts": InputClock.lifts()
        }
    }
    /// The press being dealt — a pointer's press or a key's — else `unknown`: a release, a double-click's own event
    /// and a move are no press.
    function pressed() {
        const now = times.dealt()
        return now.kind === times.press || now.kind === times.keyDown ? now : times.unknown
    }
    /// Whether `input` (one of `dealt`'s records) is an input a window was dealt — a hand's, timed or not —, not a
    /// run's press with nothing dealt or a read outside a delivery.
    function heard(input) {
        return input.serial >= 0
    }
    /// From `earlier` to `later` (two of `dealt`'s records), in milliseconds, as the window system's 32-bit clock
    /// counts it; -1 where either has no time.
    function apart(earlier, later) {
        if (earlier.stamp < 0 || later.stamp < 0)
            return -1
        return times.stampsApart(earlier.stamp, later.stamp)
    }
    /// The same for two bare stamps, both known.
    function stampsApart(earlier, later) {
        return (later - earlier) >>> 0
    }
    /// Whether the hand pressed a pointer — a mouse, a pen, a finger — anywhere between the press `earlier` belongs to
    /// and the press `later` is (two of `dealt`'s records, both heard). A key pressed between them is none
    /// (`input_clock.h`).
    function pressedBetween(earlier, later) {
        return later.prior > earlier.press
    }
    /// Where `item` stands now: its top left corner in the screen's coordinates — the coordinates a pointer's way is
    /// kept in, whatever window it was dealt to — and its size. What a press on it is measured against (`strayed`).
    function standing(item) {
        const from = item.mapToGlobal(0, 0)
        return { "left": from.x, "top": from.y, "width": item.width, "height": item.height }
    }
    /// Whether the pointer of the press `made` (one of `dealt`'s records) went off `on` (`standing`'s) on its way, as
    /// the window was dealt its moves — every one of them, which Qt Quick may have merged into one before any part saw
    /// them —, off it as Qt Quick reads a point off a part: its right and bottom edges off it (`input_clock.h`). False
    /// for a press with no way: a key's, a run's, one not heard.
    function strayed(made, on) {
        if (!times.heard(made))
            return false
        return InputClock.strayed(made.press, on.left, on.top, on.width, on.height)
    }
    /// Whether the pointer of the press `made` went more than `threshold` from where it went down along either axis,
    /// on every move the window was dealt, as a pointer handler reads a drag past its threshold (`input_clock.h`).
    /// False for a press with no way.
    function draggedPast(made, threshold) {
        if (!times.heard(made))
            return false
        return InputClock.draggedPast(made.press, threshold)
    }
    /// Whether `later` — a press, or the double-click event Qt Gui sends after one — is the second press of a
    /// double-click Qt reads, whose first is the press `earlier` belongs to (a press, or a release or double-click
    /// event, which carry their press).
    function secondPress(earlier, later) {
        return later.partner >= 0 && later.partner === earlier.press
    }
    /// Whether `input` — a press, or the double-click event sent after one — is the second press of any double-click
    /// as Qt reads one from the hand's own presses (`input_clock.h`): what a double-click event a part was dealt has
    /// to be to stand for one the hand made.
    function paired(input) {
        return input.partner >= 0
    }
    /// Whether `input` ends or follows the press `made` (its release, its double-click event).
    function ofPress(input, made) {
        return input.press >= 0 && input.press === made.press
    }
}
