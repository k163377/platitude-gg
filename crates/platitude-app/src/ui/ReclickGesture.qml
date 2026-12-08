import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui
import platitude.ui.input

// The first click does what a click does; a second one on the same target, once a double-click is ruled out, asks
// for the name (デザイン規約 §左メニューの所作「行き先はダブルクリック」) — **two clicks there in a row**: anything
// between them (`Hand.acted` — a press elsewhere, the history landing on a commit, the window left) makes the next
// click a first one (`broken`), and so does a double-click, which spends them (`drop`). One component for the
// sidebar's rows, the graph's rows and a chip's unstacked names, so there is one answer to "how long is a
// double-click".
//
// **Two clicks there in a row** is a user decision (ask before changing). What comes between: a press anywhere else —
// the window, a right-click, a modified click building the graph's choice, a card, a menu, a dialog, a tooltip —, a
// press that made no click (a drag over the name, a release off the row), the history moving to another commit
// (arrows, find, a menu), another application. A box springing up from "the row clicked last" plus one more click
// would meet a hand that went away and came back with no warning. The only clock is the system's double-click
// interval, a floor: a second click inside it is half of a double-click, and the double-click spends both clicks.
// That interval is the time between the two clicks, read off the clock at the second (`inWindow`): a timer closing it
// runs in a turn a busy machine gives late, and would swallow a second click further apart than the platform's.
// The second click still does what a click does (the row's jump, again); the box comes up over that, and one opened
// unmeant goes with Escape or a click elsewhere. The surface marks the target last clicked (`bgSelected`,
// `NavItemDelegate`'s `chosenBox`), which nothing in between moves: without it the second click has nothing to aim at.
//
// **One of these per surface, never per row**: the graph pools its delegates, so a wait held by a row either dies
// with it or comes back on a recycled row naming another commit.
//
// Decided per turn of the event loop, never by counting (how often and in what order `Hand.acted` rings differs per
// way in): a UI frozen long enough for two presses to be dealt in one turn lets a target's `take` cover a press
// elsewhere (known limit). The window is timed as clicks are dealt, not when the hand made them (known limit, as
// `SplitHandleBar`'s, whose header says why not by the events' own time): two clicks it deals together read as a
// double however far apart they were made, and a double's second press dealt late is a click of its own, the double
// then dropping what it armed. The arrows' landing is read late (`GraphRowWalk.noteStep`), so it may come after the
// next click — the gesture starts over from that click. Automation's `leftClick` rings no `Hand`, so the verbs fire the
// window's watcher (`caretHand.pressedAt`) first; the window left cannot be shot headless (no activate). Pinned by
// `tests/qml/tst_reclickaway.qml` (the real `AppCard` / `FocusRelease`) and the verbs `graph-reclick-elsewhere`
// (presses, arrows) / `nav-reclick-elsewhere` (rows that answer at the release).
QtObject {
    id: gesture

    /// The target the last click landed on. Written only here: a surface that wrote it would set it before the next
    /// click could read it.
    property string activeKey: ""
    /// The target of the running wait and the caller's value for it, handed back untouched by `renameAsked`. Taken
    /// at the click: by the time the wait ends the row may show something else.
    property string armedKey: ""
    property var armedNames: null
    /// Something came between the last click and now (`settle`): the next click is a first one wherever it lands, the
    /// target last clicked included (what counts as between: the header). `activeKey` stays — the sidebar marks the
    /// row last clicked with it, and that mark does not move.
    property bool broken: false
    /// The input under way (`Hand.acted`) and whether a target here took it (`take`). Read once it is through
    /// (`settle`): the window hears a press before the target answers it, a card after.
    property bool heard: false
    property bool taken: false
    /// Keeps a wait for a name running past its window while set, for a picture of the wait — the mark a picture has
    /// to be taken inside a double-click's window for. False unless written from outside.
    property bool holdWait: false
    /// When the click that opened the double-click window came (`Date.now()`).
    property real guardSince: 0

    /// The wait ran out with no second half to the double-click: this target is being named.
    signal renameAsked(string key, var names)

    /// Whether the double-click window a click opened is still running: what a headless run waits out before its
    /// second click. It is the surface's window though `click` drops only a second click on the same target, and its
    /// timer's turn may come after the window by the clock (`inWindow`), so a run waits a little longer than it has to
    /// (the safe side).
    readonly property bool guarded: doubleGuard.running
    /// Whether any target is waiting. The surface opens and closes nothing while it runs: anything that changed under
    /// the wait would read as the answer to the click.
    readonly property bool armed: renameTimer.running
    function armedFor(key) {
        return renameTimer.running && gesture.armedKey === key
    }
    /// Whether the click in hand falls inside the double-click window the last click opened: no further from that
    /// click by the clock than the platform's interval, and not closed by anything since (`doubleGuard` stopped).
    function inWindow() {
        const since = Date.now() - gesture.guardSince
        return doubleGuard.running && since <= Application.styleHints.mouseDoubleClickInterval
    }

    /// A left click landed — at the press on most targets, at the release on the left menu's rows (which claimed the
    /// press with `take`). Answers whether it is a click of its own (the second press of a double-click is not), so
    /// the caller does what a click does only when this says true. `names` is what a second click here would name,
    /// or null where there is no name to change (a folder, a marker, a row with no ref).
    ///
    /// Both halves of a double-click arrive as presses — Qt withholds the second click (`tst_pressorder`) — so the
    /// guard below is what stops the second press selecting again and arming a name box. Arming is decided before
    /// the caller answers the press, since that answer is what makes this target the one already pressed.
    function click(key, names) {
        // The rest of a gesture that began on something standing over this surface (`hush`).
        if (hushTimer.running)
            return false
        gesture.take()
        // The second click of a double-click, dropped only on the first one's target: a guard for the whole surface
        // would swallow a quick click on a different row.
        if (gesture.inWindow() && key === gesture.activeKey)
            return false
        const window = Application.styleHints.mouseDoubleClickInterval
        const again = key !== "" && key === gesture.activeKey && !gesture.broken
        gesture.activeKey = key
        gesture.broken = false
        gesture.guardSince = Date.now()
        doubleGuard.interval = window
        doubleGuard.restart()
        renameTimer.stop()
        if (again && names) {
            gesture.armedKey = key
            gesture.armedNames = names
            // Qt measures a double-click press to press, so from this press the whole window is still to come.
            renameTimer.interval = window
            renameTimer.start()
        }
        return true
    }
    /// A press inside this target that was not its own click (a line the open row put out —
    /// `SidebarRowGestures.followLine`): it becomes the target last clicked and arms nothing, so the next click on
    /// the row itself counts as the second.
    function land(key) {
        gesture.take()
        renameTimer.stop()
        doubleGuard.stop()
        gesture.activeKey = key
        gesture.broken = false
    }
    /// The input under way is a target's here. `click` and `land` take their own; **a target that answers at the
    /// release takes its press at the press and hears its release** (`NavItemDelegate.takePress` / `endPress`) — by
    /// its click the press is long settled, and a press that makes no click is something between two clicks. Without
    /// the `take` the rename never opens again (`nav-reclick`, which calls `leftClick` directly, stays green); without
    /// the `hear` a press that made no click — a drag over the name, a release off the row, a pick-up — comes between
    /// nothing.
    function take() {
        gesture.taken = true
        settleLater.restart()
    }
    /// An input happened (`Hand.acted`, or a release the target heard itself): unless a target here takes it before it
    /// is through, it came between this target's clicks.
    function hear() {
        gesture.heard = true
        settleLater.restart()
    }
    /// Once the input is through: one that no target here took came between this target's clicks.
    function settle() {
        if (gesture.heard && !gesture.taken) {
            gesture.broken = true
            // Qt counts a double-click only between two presses in a row.
            doubleGuard.stop()
        }
        gesture.heard = false
        gesture.taken = false
    }
    /// A click on something standing over this surface took it down (`RefListPopup.followed`): the second press of
    /// that double-click would fall on whatever is under the hand, and a double-click here moves the worktree.
    /// For one double-click window every press here is ignored (`hushed`, which the surface's double-click reads too).
    /// Held by its timer, not the clock: a turn a busy machine gives late only holds the hush longer, the safe side of
    /// a guard against a second press dealt late moving the worktree.
    function hush() {
        renameTimer.stop()
        hushTimer.interval = Application.styleHints.mouseDoubleClickInterval
        hushTimer.restart()
    }
    readonly property bool hushed: hushTimer.running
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
            if (!gesture.holdWait)
                gesture.renameAsked(gesture.armedKey, gesture.armedNames)
        }
    }
    // Once the input is through (`take` / `hear`).
    readonly property TurnLater settleLater: TurnLater {
        id: settleLater
        onTriggered: gesture.settle()
    }
}
