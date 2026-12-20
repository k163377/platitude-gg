import QtQuick
import QtQuick.Controls
import platitude.ui
import platitude.ui.input
import platitude.ui.pixel

// The bar between two panes: the line itself, plus word to the page about when it has the hand. Nothing here can see
// the drag (rules-refs/app-ui.md「`SplitView` のドラッグは QML から一切覗けない」); the front-most watcher
// (`SplitBarWatch`) can, and has to be told which boundary is moving.
//
// A double-click is read off that same hand (`SplitHandle.pressed`), the one thing of a press a bar can see: a second
// press no later than the platform's double-click interval after the first, counted press to press and the interval
// itself included (user decision — Qt Gui's own double-click event leaves it out), with the bar no further from where
// the first press found it, on the second press and on letting go, than the platform lets a double-click's presses
// part (`mouseDoubleClickDistance`) — the split moves the bar with any tremor of the hand, and past that the press was
// a drag. Where the pointer went along the bar is not seen: the bar standing still is the only distance there is to
// read.
//
// The time is when the hand made each press, as the window system stamped it (`pressWhen`), not when the press is
// dealt: a frozen window deals two presses made far apart together, and deals a double's second press late. Neither the
// clock at dealing nor a timer closing the window, which runs in a turn a busy machine gives late, can tell those from
// a double. A press no time was handed in for is half of no double. The time between two presses is counted on the
// window system's 32-bit clock as the app's other gestures count it (`InputTimes.stampsApart`, which says how it runs
// across the clock coming round). QML's `TestCase` stamps a press more than half a second after the release before it,
// past the offscreen platform's window, so the gesture is tested where presses go in at times of the test's own (the
// app's `presses::split`).
Rectangle {
    id: bar

    readonly property bool sideways: bar.height > bar.width

    readonly property bool held: SplitHandle.pressed

    /// Where the bar stood, in the window, at the press that opened the double-click window.
    property point firstAt: Qt.point(0, 0)
    /// When that press was made (`pressWhen`'s); -1 with no window open — before any press, after a press with no
    /// time, and once a double has spent it.
    property real firstWhen: -1
    /// When the press that has the bar in hand was made, as the window system stamped it: handed in by the page as the
    /// bar says it is held (`handChanged` → `SplitBarWatch.pressOn`) and spent by that press; -1 where none was handed
    /// in.
    property real pressWhen: -1
    /// The press in hand is the second of a double-click.
    property bool secondPress: false

    /// Raised when this bar takes the hand or gives it up, and once on creation so the page can collect its bars.
    /// Carries itself: one `handle:` Component builds every bar of its SplitView. Taking it, the page hands in the
    /// press's time (`pressWhen`) before the bar reads it.
    signal handChanged(Item which, bool held)
    /// A double-click on this bar, raised as its second press lets go and after `handChanged`, so the page has let go
    /// of the bar first: the page lays the pane it moves out again (`PageLayout.resetSplitBar`).
    signal doubled(Item which)

    function standsAt() {
        return bar.mapToItem(null, 0, 0)
    }
    function stillAt(at) {
        const now = bar.standsAt()
        return Math.hypot(now.x - at.x, now.y - at.y) <= Application.styleHints.mouseDoubleClickDistance
    }
    function noteHand() {
        if (bar.held) {
            const when = bar.pressWhen
            bar.pressWhen = -1
            const open = when >= 0 && bar.firstWhen >= 0
                && InputTimes.stampsApart(bar.firstWhen, when) <= Application.styleHints.mouseDoubleClickInterval
            bar.secondPress = open && bar.stillAt(bar.firstAt)
            bar.firstWhen = bar.secondPress ? -1 : when
            if (!bar.secondPress)
                bar.firstAt = bar.standsAt()
            return
        }
        const doubled = bar.secondPress && bar.stillAt(bar.firstAt)
        bar.secondPress = false
        if (doubled)
            bar.doubled(bar)
    }

    // A mouse's press taking the bar is no row's first (`InputTimes.pairOwned`; user decision — ask before changing):
    // a double-click begun here is the bar's, and its second press drifted onto a row beside it is a click of its own
    // there. A finger's touch the split takes itself (`QQuickSplitView::childMouseEventFilter`), never dealt as a
    // mouse, so Qt Quick's double-tap reading never sees it: a finger's tap here opens no row's double-tap and spends
    // none, and is told to nothing.
    onHeldChanged: {
        if (bar.held)
            InputTimes.pairOwned(InputTimes.pressed())
        bar.handChanged(bar, bar.held)
        bar.noteHand()
    }
    Component.onCompleted: bar.handChanged(bar, false)

    implicitWidth: Theme.splitterWidth
    implicitHeight: Theme.splitterWidth
    color: Theme.borderSubtle
    // Under the panes: SplitView parents a handle to itself and the panes to its contentItem, so otherwise a pane
    // drawing past its edge (the left menu's `NavNameBox`) is cut by this bar whatever its `z`. The hand still finds
    // the uncovered strip.
    z: -1

    // A bar standing between panes runs to the window's foot, or to the bar over the command log, and either lays its
    // own foot out: drawn on down to its foot hung from the frame's (`WindowPixels.hungFoot`), as the window's foot
    // line and the command log's bar hang, or a row of the window's ground opens between them at some heights.
    Rectangle {
        visible: bar.sideways
        width: bar.width
        height: WindowPixels.hungFoot(bar)
        color: bar.color
    }
}
