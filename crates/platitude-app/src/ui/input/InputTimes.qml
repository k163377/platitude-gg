// When the input a window is being dealt was made, which press it belongs to, what the hand pressed before that, and
// whether that press is the second of a double-click — for a gesture timed by the hand rather than by when the window
// gets round to it. A frozen window deals presses made far apart together, and deals one made inside a gesture's window
// late; neither the clock at dealing nor a timer closing the window, which runs in a turn a busy machine gives late,
// can tell those apart. The window system stamps each event as it is made, and the app hears every input event a window
// is sent before the window hands it on (`InputClock`, Rust's `input_clock`, whose header says what Qt reads and
// where).
//
// **Read inside the handler of the event it is about**, synchronously: a `MouseArea`'s press, a `TapHandler`'s
// `pressed`, `Keys`, a button's `pressed` all run inside the window's delivery of that one event. Read anywhere else —
// a timer, a later turn (`TurnLater`), code a press only set going — it answers nothing (`unknown`) once the event loop
// has turned. The count of keys pressed (`keysPressed`) is no event's, and reads the same anywhere. A run's press, made
// by calling a handler with no event behind it, is no input a window was dealt (`heard`), and whoever reads one times
// it by its own timers (`HoldDriver`, `ReclickGesture`); an input a window was dealt with no time (an event built
// without one) is a hand's all the same, whose time cannot be compared.
//
// **One clock for every device**: each platform's window system stamps all its devices' inputs on one, so a key's
// time and a click's compare. The stamps are 32 bits of milliseconds on Windows (`MSG.time`), X11 and Wayland and come
// round to 0 every 49.7 days; the time between two is their difference as an unsigned 32-bit count (`stampsApart`),
// which runs across that and is the same on a platform whose clock is wider for any two less than that apart.
//
// **A double-click is read two ways.** The hand's (`secondPress`): a mouse press Qt Gui sends as a double's second,
// with the mouse press it sent before; a finger's tap, with the tap before it on the window inside the interval and the
// tap distance, wherever either landed — what tells the rest of a gesture from one of its own. The one the parts
// answering double-clicks answer (`closesDouble`): a mouse's the same, but none where a part answering a double-click
// of its own took the first press (`pairOwned`); a finger's tap, with the tap a part took before it (`tapTaken`) alone
// — Qt Quick's own reading, which keeps a double-tap for the taps it deals a part as a mouse, so a tap on the bare
// ground or on a part that takes the finger itself opens none. Qt Gui's double-click event follows such a mouse press,
// carrying it.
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
                                      "partner": -1, "closes": -1, "lifts": false })

    /// The input being dealt: `serial`, numbering inputs as they come (one input is one number however many handlers
    /// hear it), `stamp` (-1 for no time), `kind`, the press it is or belongs to — `press`, that press's `serial`: its
    /// own device's latest for a release, a double-click event, a held key's repeat or a mouse press made of a pen's,
    /// its own finger's for a finger's move or lift —, `prior`, the `serial` of the hand's latest press of a pointer
    /// before that one (a key's is none), `partner`, the `serial` of the earlier press that press makes the hand's
    /// double-click with, -1 for none, `closes`, the `serial` of the earlier press it closes a double-click with on the
    /// parts that answer one (a finger's: the tap a part took, `tapTaken`), -1 for none, and `lifts`, whether it lifts
    /// a finger off a touch screen — the hover a finger's contact made ends inside that delivery (`input_clock.h`).
    /// `unknown` outside a delivery.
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
            "closes": InputClock.closes(),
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
    /// Whether `input` (one of `dealt`'s records) is a held key repeating: a key going down again on the press it began
    /// with, none of the hand's own.
    function repeats(input) {
        return input.kind === times.keyDown && input.press !== input.serial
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
    /// Whether `later` — a press, or the double-click event Qt Gui sends after one — is the second press of the hand's
    /// double-click whose first is the press `earlier` belongs to (a press, or a release or double-click event, which
    /// carry their press).
    function secondPress(earlier, later) {
        return later.partner >= 0 && later.partner === earlier.press
    }
    /// Whether `later` — a press, or the double-click event sent after one — closes a double-click on the parts that
    /// answer one whose first is the press `earlier` belongs to (`closesDouble`, that one press of the two).
    function closesWith(earlier, later) {
        return later.closes >= 0 && later.closes === earlier.press
    }
    /// Whether `input` — a press, or the double-click event sent after one — closes a double-click on the parts that
    /// answer one: a mouse's second press as Qt Gui pairs it, a finger's tap with the tap a part took before it
    /// (`tapTaken`), inside the interval and the tap distance and not dragged past it (`input_clock.h`).
    function closesDouble(input) {
        return input.closes >= 0
    }
    /// A part Qt Quick deals a finger's tap to as a mouse took the press `made` — a row's
    /// (`ReclickGesture.pressTaken`), or one answering a double-click of its own (`ColumnDivider`): a finger's tap
    /// closes the tap kept before it where it is that tap's second, which spends both, as Qt Quick spends a pair on
    /// whatever part answers it; else it is kept for the next tap to close where it `opens` a row's double-tap — a
    /// row's tap of its own, not the rest of a gesture a hush was made for, nor a tap on a part whose double-click is
    /// its own —, and else leaves none. A tap no such part took — on the bare ground, on a part that takes the finger
    /// itself — opens none and spends none, as Qt Quick keeps a double-tap for the taps it deals a part as a mouse. A
    /// mouse press is Qt Gui's to pair (`pairOwned`), and a press not heard nothing.
    function tapTaken(made, opens) {
        if (times.heard(made))
            InputClock.tapTaken(made.press, opens)
    }
    /// A part answering a double-click of its own — the column boundary (`ColumnDivider`), a split bar
    /// (`SplitHandleBar`) — took the press `made`: where it is a mouse's, the double-click Qt Gui makes of it with the
    /// press after it is that part's, and that press closes none on the parts (`closesDouble`) — drifted off the part
    /// onto a row, it is a click of its own there (user decision — ask before changing), as a finger's tap is after the
    /// boundary's (`tapTaken`). A finger's press, or one not heard: nothing.
    function pairOwned(made) {
        if (times.heard(made))
            InputClock.pairOwned(made.press)
    }
    /// How many keys have been pressed at the windows, a held key's repeats not counted and one a shortcut takes
    /// counted: a key pressed between two reads is the count moving.
    function keysPressed() {
        return InputClock.keysPressed()
    }
    /// Whether `input` ends or follows the press `made` (its release, its double-click event).
    function ofPress(input, made) {
        return input.press >= 0 && input.press === made.press
    }
}
