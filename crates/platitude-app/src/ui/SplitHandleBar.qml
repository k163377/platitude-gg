import QtQuick
import QtQuick.Controls
import platitude.ui
import platitude.ui.pixel

// The bar between two panes: the line itself, plus word to the page about when it has the hand. Nothing here can see
// the drag (rules-refs/app-ui.md「`SplitView` のドラッグは QML から一切覗けない」); the front-most watcher
// (`SplitBarWatch`) can, and has to be told which boundary is moving.
//
// A double-click is read off that same hand (`SplitHandle.pressed`), the one thing of a press a bar can see: a second
// press inside the platform's double-click window, counted press to press as the platform counts it, with the bar no
// further from where the first press found it, on the second press and on letting go, than the platform lets a
// double-click's presses part (`mouseDoubleClickDistance`) — the split moves the bar with any tremor of the hand, and
// past that the press was a drag. Where the pointer went along the bar is not seen: the bar standing still is the only
// distance there is to read.
Rectangle {
    id: bar

    readonly property bool sideways: bar.height > bar.width

    readonly property bool held: SplitHandle.pressed

    /// Where the bar stood, in the window, at the press that opened the double-click window.
    property point firstAt: Qt.point(0, 0)
    /// The press in hand is the second of a double-click.
    property bool secondPress: false

    /// Raised when this bar takes the hand or gives it up, and once on creation so the page can collect its bars.
    /// Carries itself: one `handle:` Component builds every bar of its SplitView.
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
            bar.secondPress = clickWindow.running && bar.stillAt(bar.firstAt)
            clickWindow.stop()
            if (!bar.secondPress) {
                bar.firstAt = bar.standsAt()
                clickWindow.start()
            }
            return
        }
        const doubled = bar.secondPress && bar.stillAt(bar.firstAt)
        bar.secondPress = false
        if (doubled)
            bar.doubled(bar)
    }

    onHeldChanged: {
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

    Timer {
        id: clickWindow
        interval: Application.styleHints.mouseDoubleClickInterval
    }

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
