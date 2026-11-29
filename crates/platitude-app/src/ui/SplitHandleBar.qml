import QtQuick
import QtQuick.Controls
import platitude.ui
import platitude.ui.pixel

// The bar between two panes: the line itself, plus word to the page about when it has the hand. Nothing here can see
// the drag (rules-refs/app-ui.md「`SplitView` のドラッグは QML から一切覗けない」); the front-most watcher
// (`SplitBarWatch`) can, and has to be told which boundary is moving.
Rectangle {
    id: bar

    /// Raised when this bar takes the hand or gives it up, and once on creation so the page can collect its bars.
    /// Carries itself: one `handle:` Component builds every bar of its SplitView.
    signal handChanged(Item which, bool held)

    readonly property bool sideways: bar.height > bar.width

    readonly property bool held: SplitHandle.pressed
    onHeldChanged: bar.handChanged(bar, bar.held)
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
