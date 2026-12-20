import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui
import platitude.ui.input

// The first click does what a click does; a second one on the same target, once a double-click is ruled out, asks for
// the name (デザイン規約 §左メニューの所作「行き先はダブルクリック」) — **two clicks there in a row**: anything between them (`Hand.acted` — a
// press elsewhere, the history landing on a commit, the window left) makes the next click a first one (`broken`), and
// so does a double-click, which spends them (`drop`); and anything after the second before its wait for the name runs
// out ends the wait (`breakOff`), and a key pressed in it has it run out with no name asked for (`keysAtWait`), though
// a key between two clicks breaks nothing — the box coming up then would take the keyboard from wherever the hand went.
// One component for the sidebar's rows, the graph's rows and a chip's unstacked names, so there is one answer to "how
// long is a double-click".
//
// **Two clicks there in a row** is a user decision (ask before changing), and so is what keeps the name from being
// asked for in the wait after the second: whatever would have broken the two, and a key. What comes between: a press
// anywhere else — the window, a right-click, a modified click building the graph's choice, a card, a menu, a dialog, a
// tooltip —, a press that made no click (a drag over the name, a release off the row), the history moving to another
// commit (arrows, find, a menu), another application. A box springing up from "the row clicked last" plus one more
// click would meet a hand that went away and came back with no warning. The only clock is the system's double-click
// interval, a floor, press to press (`click`): a second click made sooner asks for no name — half of a double-click
// spends both clicks, and one Qt pairs with nothing (the hand carried past the distance between) is a click of its own
// all the same, which picks the target again and leaves the name be. The second click still does what a click does (the
// row's jump, again); the box comes up over that, and one opened unmeant goes with Escape or a click elsewhere. The
// surface marks the target last clicked (`bgSelected`, `NavItemDelegate`'s `chosenBox`), which nothing in between
// moves: without it the second click has nothing to aim at.
//
// **A double-click is the hand's** (`InputTimes`), not one timed as the window deals the presses: a frozen window deals
// two clicks made far apart together, and deals a double-click's second press late — read at dealing, the first pair
// would be dropped as a double and the second would select again and arm a name box. Qt Gui pairs a mouse press with
// the mouse press before it inside the interval, on the same button and window, with the hand not carried past the
// platform's distance between — there and back included —, and sends its double-click event after it; a finger's tap
// between them leaves the pair as it is, but on Windows, which makes a mouse press of it too and takes the pair there
// (`input_clock.h`). A pair whose first press a part answering a double-click of its own took — the column boundary, a
// split bar — is that part's: its second press drifted onto a row is a click of its own there (`InputTimes.pairOwned`;
// user decision — ask before changing). A finger's tap is read on every move the window was dealt (`input_clock.h`),
// and two ways: with the tap before it wherever that landed, for the rest of a gesture — a click's second, a hush's
// (`InputTimes.secondPress`) —; and, for the double-tap a target here answers, with the tap a target here took before
// it alone (`pressTaken`, `InputTimes.closesDouble`), as Qt Quick pairs only the taps it deals a part as a mouse: a
// tap on the bare ground, or on a part that takes the finger itself (a card's rows), opens no double-tap and spends
// none, and the tap after it on a row is a first one; a tap on a part answering a double-click of its own (the column
// boundary) spends the row's tap it pairs with and opens none (`InputTimes.tapTaken`).
//
// **The double-click is answered at its second press** (`doubles`), by the target that press lands on, as Qt's
// event after it would be — never at that event (`answersDouble`, which answers a run's alone). Qt Quick reads a
// finger's taps on the moves it dealt, which it merges between frames: a finger carried past the tap distance and back
// inside one frame pairs there, and the event the next two taps make goes unsent, as a frame falls. Answered at the
// press, one double-click moves once, on the pair the hand made, whatever Qt sent: its event on a pair the hand did
// not make goes nowhere, and a pair it sent no event for still moves. What a double-click's second press does besides
// is the click's to say (`click`): nothing on the target the first landed on; a click of its own where anything came
// between, or on another target. A press is half of the hand's double-click for the click whatever surface it lands
// on — the chip's card counts its double-tap release to release (`TapHandler`, `RefListPopup.tapLanded`), so where a
// hand holds one press longer than the other a second press dropped here can make no double-tap there, and the click
// does nothing (the safe side). The graph's rows answer at the press with the press's own reading; the left menu's
// take their double-click at the press and their click at the release, with the press the row kept since it took it
// (`NavItemDelegate.pressMade`). A press no window was dealt — a run's, made by calling a handler with nothing dealt —
// is timed by the window's timer (`doubleGuard`, which a headless run waits out before a second click of its own), and
// a run's double-click goes in at the double-click's own handler.
//
// **One of these per surface, never per row**: the graph pools its delegates, so a wait held by a row either dies
// with it or comes back on a recycled row naming another commit.
//
// What came between is decided per input (`heard` / `taken`), each known by the number the window dealt it under
// (`InputTimes.dealt().serial`): one input rings `Hand.acted` once or more, in an order that differs per way in — the
// window hears a press before the target answers it, a card after — and two inputs a frozen window deals in one turn
// are two all the same. An input heard and taken by no target here came between: read at the next click, for what
// was heard before it, and once the turn is through (`settle`), for what was heard after. An act with no input behind
// it — the arrows' landing read late (`GraphRowWalk.noteStep`), which may come after the next click; a run's — has
// no number (`undefined`) and is settled with the turn, as a run's click and the window's watcher it fires first
// (`caretHand.pressedAt`: automation's `leftClick` rings no `Hand`) are. The window left cannot be shot headless (no
// activate). Pinned by the app's `presses::reclick` (the real rows, presses stamped and dealt as a frozen window deals
// them), `tests/qml/tst_reclickaway.qml` (the real `AppCard` / `FocusRelease`, no times) and the verbs
// `graph-reclick-elsewhere` (presses, arrows) / `nav-reclick-elsewhere` (rows that answer at the release).
QtObject {
    id: gesture

    /// The target the last click landed on. Written only here: a surface that wrote it would set it before the next
    /// click could read it.
    property string activeKey: ""
    /// The target of the running wait and the caller's value for it, handed back untouched by `renameAsked`. Taken
    /// at the click: by the time the wait ends the row may show something else.
    property string armedKey: ""
    property var armedNames: null
    /// Something came between the last click and now (`resolve` / `settle`): the next click is a first one wherever
    /// it lands, the target last clicked included (what counts as between: the header). `activeKey` stays — the
    /// sidebar marks the row last clicked with it, and that mark does not move.
    property bool broken: false
    /// The inputs heard (`hear` — `Hand.acted`, or a release a target heard itself) and taken by a target here
    /// (`take`), by their numbers, since they were last settled.
    property var heard: []
    property var taken: []
    /// Keeps a wait for a name running past its window while set, for a picture of the wait — the mark a picture has
    /// to be taken inside a double-click's window for. False unless written from outside.
    property bool holdWait: false
    /// The keys pressed by the time the wait for a name began (`InputTimes.keysPressed`): one pressed in the wait —
    /// a find opened, a field typed into, Escape — has it run out with no name asked for. The count is read as the wait
    /// runs out, as the clock tells QML of no key as it comes: the wait, and the marks it puts up, stand until then.
    property real keysAtWait: 0
    /// The press that opened the double-click window (`InputTimes`).
    property var openedBy: InputTimes.unknown
    /// The press the target last clicked was clicked by — its click's, or the press on a line of it that made it that
    /// target (`land`): what a second click on it is spaced from (`click`).
    property var clickedBy: InputTimes.unknown
    /// The press on something over this surface that took it down (`hush`).
    property var hushedBy: InputTimes.unknown

    /// The wait ran out with no second half to the double-click: this target is being named.
    signal renameAsked(string key, var names)

    /// Whether the double-click window the last click opened is still running by its timer — the window a run's click
    /// is timed by (`inWindow`), and what a headless run waits out before a second click that is to be a click of its
    /// own. It is the surface's window though `click` drops only a second click on the same target.
    readonly property bool guarded: doubleGuard.running
    /// Whether any target is waiting. The surface opens and closes nothing while it runs: anything that changed under
    /// the wait would read as the answer to the click.
    readonly property bool armed: renameTimer.running
    function armedFor(key) {
        return renameTimer.running && gesture.armedKey === key
    }
    /// Whether `press` is the second press of a double-click begun by the click that opened the window: nothing came
    /// between (`broken`), and it pairs with that click's press as the hand's (`InputTimes.secondPress`) or it closes a
    /// double-click on the parts (`InputTimes.closesDouble`) — with nothing between, one whose first press is that
    /// click's or the press after it this dropped as its second (a card's row, then the row beside it). Either of them
    /// a run's, dealt by no window: while the window's timer runs (`guarded`) — a run's clicks in one turn are one
    /// double however long the turn takes, and a timer a busy machine fires late only holds a run's window open longer.
    function inWindow(press) {
        if (gesture.broken)
            return false
        if (InputTimes.heard(gesture.openedBy) && InputTimes.heard(press))
            return InputTimes.secondPress(gesture.openedBy, press) || InputTimes.closesDouble(press)
        return doubleGuard.running
    }

    /// A left click landed — at the press on most targets, at the release on the left menu's rows (which claimed the
    /// press with `take`). Answers whether it is a click of its own (the second press of a double-click is not), so
    /// the caller does what a click does only when this says true. `names` is what a second click here would name,
    /// or null where there is no name to change (a folder, a marker, a row with no ref). `press` is the press the
    /// click is made of (`InputTimes`): the one being dealt when not given — a row answering at the press —, the one it
    /// kept for one answering at the release.
    ///
    /// Both halves of a double-click arrive as presses — Qt withholds the second click (the app's `presses::double`) —
    /// so the guard below is what stops the second press selecting again and arming a name box. Arming is decided
    /// before the caller answers the press, since that answer is what makes this target the one already pressed.
    function click(key, names, press) {
        const made = press === undefined ? InputTimes.pressed() : press
        // The rest of a gesture that began on something standing over this surface (`hush`).
        if (gesture.hushes(made))
            return false
        gesture.take(made)
        gesture.take()
        gesture.resolve(made)
        // The second click of a double-click, dropped only on the first one's target: a guard for the whole surface
        // would swallow a quick click on a different row.
        if (gesture.inWindow(made) && key === gesture.activeKey)
            return false
        const window = Application.styleHints.mouseDoubleClickInterval
        // The name's floor, press to press on the hand's own times: a second click sooner than the interval that is no
        // double-click's — the hand carried past the distance between — does what a click does and asks for no name.
        // Where either press has no time (a run's), the rest decides alone.
        const since = InputTimes.apart(gesture.clickedBy, made)
        const again = key !== "" && key === gesture.activeKey && !gesture.broken
            && (since === undefined || since >= window)
        gesture.activeKey = key
        gesture.broken = false
        gesture.openedBy = made
        gesture.clickedBy = made
        doubleGuard.interval = window
        doubleGuard.restart()
        renameTimer.stop()
        if (again && names) {
            gesture.keysAtWait = InputTimes.keysPressed()
            gesture.armedKey = key
            gesture.armedNames = names
            // Qt measures a double-click press to press, so from this press the whole window is still to come.
            renameTimer.interval = window
            renameTimer.start()
        }
        return true
    }
    /// Whether `press` (the press being dealt when not given) is the second press of a double-click the hand made on
    /// the parts that answer one (`InputTimes.closesDouble`), and not the rest of a gesture a hush was made for
    /// (`hushes`): the target it lands on does what a double-click does, there and then — once, whatever Qt sends after
    /// it (`answersDouble`). A mouse's is Qt Gui's pair, read on the window whatever was pressed first but a part
    /// answering a double-click of its own (`InputTimes.pairOwned`); a finger's closes only a tap a part took
    /// (`pressTaken`). A run's press (nothing dealt) is none: a run's double-click goes in at the double-click's own
    /// handler.
    function doubles(press) {
        const made = press === undefined ? InputTimes.pressed() : press
        return InputTimes.heard(made) && InputTimes.closesDouble(made) && !gesture.hushes(made)
    }
    /// A left press a target here took, at the press (`press`, the press being dealt when not given) — a graph row's
    /// (the lane strip's with them), HEAD's stand-in's, a left menu row's and its open lines', whatever the press then
    /// does: a finger's tap is the one the next tap may close a double-tap with, unless it closed one or is the rest of
    /// a gesture a hush was made for (`InputTimes.tapTaken`). A tap on the bare ground, or on a part that takes the
    /// finger itself — a card's rows —, is told to no gesture, so it opens no double-tap and spends none. Answers
    /// `doubles`.
    function pressTaken(press) {
        const made = press === undefined ? InputTimes.pressed() : press
        InputTimes.tapTaken(made, !gesture.hushes(made))
        return gesture.doubles(made)
    }
    /// A press inside this target that was not its own click (a line the open row put out —
    /// `SidebarRowGestures.followLine`): it becomes the target last clicked and arms nothing, so the next click on
    /// the row itself counts as the second — spaced from `press`, the press the line's click is made of (`clickedBy`),
    /// as a second click is from the first; none, where the click has no press of a hand's kept, and the next click is
    /// timed as one with no time.
    function land(key, press) {
        gesture.take()
        renameTimer.stop()
        doubleGuard.stop()
        gesture.openedBy = InputTimes.unknown
        gesture.clickedBy = press === undefined ? InputTimes.unknown : press
        gesture.activeKey = key
        gesture.broken = false
    }
    /// The input under way — `input` where given, else the one being dealt — is a target's here. `click` and `land`
    /// take their own; **a target that answers at the release takes its press at the press and hears its release**
    /// (`NavItemDelegate.startPress` / `endPress`) — by its click the press is long settled, and a press that makes no
    /// click is something between two clicks. Without the `take` the rename never opens again (`nav-reclick`, which
    /// calls `leftClick` directly, stays green); without the `hear` a press that made no click — a drag over the name,
    /// a release off the row, a pick-up — comes between nothing.
    function take(input) {
        const serial = (input === undefined ? InputTimes.dealt() : input).serial
        if (gesture.taken.indexOf(serial) < 0)
            gesture.taken = gesture.taken.concat([serial])
        settleLater.restart()
    }
    /// An input happened (`Hand.acted`, or a release the target heard itself): unless a target here takes it, it came
    /// between this target's clicks.
    function hear() {
        const serial = InputTimes.dealt().serial
        if (gesture.heard.indexOf(serial) < 0)
            gesture.heard = gesture.heard.concat([serial])
        settleLater.restart()
    }
    /// At a click: what was heard before it that no target here took came between the last click and this one. The
    /// click's press and the input being dealt (the release a row answers at) are its own.
    function resolve(press) {
        const own = [press.serial, InputTimes.dealt().serial]
        if (gesture.heard.some(serial => own.indexOf(serial) < 0 && gesture.taken.indexOf(serial) < 0))
            gesture.breakOff()
        gesture.heard = []
    }
    /// Once the turn is through: what was heard and taken by no target here came between this target's clicks.
    function settle() {
        if (gesture.heard.some(serial => gesture.taken.indexOf(serial) < 0))
            gesture.breakOff()
        gesture.heard = []
        gesture.taken = []
    }
    function breakOff() {
        gesture.broken = true
        // Qt counts a double-click only between two presses in a row.
        doubleGuard.stop()
        // And a wait for a name ends: the hand went elsewhere before the box came up, and a box springing up now would
        // take the keyboard from where it went.
        renameTimer.stop()
    }
    /// A click on something standing over this surface took it down (`RefListPopup.followed`, `GraphPane.pinPressed`):
    /// the second press of that double-click falls on whatever is under the hand, and a double-click here moves the
    /// worktree. `press` is that click's (`InputTimes`) — the input being dealt when not given, its press or its
    /// release (the card's line answers at the click), which carries the press it ends. The surface asks `hushes` of
    /// its presses and of its double-click.
    function hush(press) {
        renameTimer.stop()
        gesture.hushedBy = press === undefined ? InputTimes.dealt() : press
        hushTimer.interval = Application.styleHints.mouseDoubleClickInterval
        hushTimer.restart()
    }
    /// Whether `input` (the one being dealt when not given) is the rest of the gesture a hush was made for: the press
    /// that is the second of the hand's double-click with the hushing one (`InputTimes.secondPress`), or that closes a
    /// double-click on the parts with it (`InputTimes.closesWith`) — the two part where the hushing tap was the hand's
    /// second after a tap no row takes (the column boundary, the bare ground) and the parts' first all the same —, and
    /// the double-click event Qt sends after it — however late either is dealt, the hush's timer long run out, a key
    /// pressed between them or not, whatever is held. A press paired with nothing — the hand carried past the distance,
    /// there and back, a press of its own device elsewhere first, a finger's tap between a mouse's two on Windows
    /// (`input_clock.h`), the press after a double's second — is a gesture of its own, however soon. Either of them a
    /// run's, dealt by no window: every press while the hush's timer runs — a turn a busy machine gives late only holds
    /// it longer, the safe side of a guard against a second press moving the worktree.
    function hushes(input) {
        const now = input === undefined ? InputTimes.dealt() : input
        if (InputTimes.heard(gesture.hushedBy) && InputTimes.heard(now))
            return InputTimes.secondPress(gesture.hushedBy, now) || InputTimes.closesWith(gesture.hushedBy, now)
        return hushTimer.running
    }
    /// The hush's timer runs: what a run with no times reads.
    readonly property bool hushed: hushTimer.running
    /// Whether the double-click event being dealt is one for a target here to answer: a run's alone — nothing dealt —,
    /// past a hush's running timer (`hushes`). The hand's double-click was answered at its second press (`doubles`),
    /// on the hand's own reading; the event Qt sends after a press is on Qt's, which can differ from it (the header),
    /// and answered too it would move twice.
    function answersDouble() {
        const now = InputTimes.dealt()
        return !InputTimes.heard(now) && !gesture.hushes(now)
    }
    /// A double-click (the second click came inside the window after all) or a click building a choice: no name box,
    /// and the two clicks are spent — the next one is a first one.
    function drop() {
        renameTimer.stop()
        gesture.broken = true
    }
    /// The gesture is spent (a peek closed, a name box came down): kept, the memory would make the next first click
    /// a second one.
    function forget() {
        renameTimer.stop()
        gesture.activeKey = ""
    }

    property Connections handWatch: Connections {
        target: Hand
        function onActed() {
            gesture.hear()
        }
    }
    // The system decides what counts as a double-click.
    property Timer doubleGuard: Timer {
        interval: Application.styleHints.mouseDoubleClickInterval
    }
    property Timer hushTimer: Timer {
        interval: Application.styleHints.mouseDoubleClickInterval
    }
    property Timer renameTimer: Timer {
        interval: Application.styleHints.mouseDoubleClickInterval
        repeat: gesture.holdWait
        onTriggered: {
            if (!gesture.holdWait && InputTimes.keysPressed() === gesture.keysAtWait)
                gesture.renameAsked(gesture.armedKey, gesture.armedNames)
        }
    }
    // Once the input is through (`take` / `hear`).
    readonly property TurnLater settleLater: TurnLater {
        id: settleLater
        onTriggered: gesture.settle()
    }
}
