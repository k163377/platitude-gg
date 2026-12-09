import QtQuick
import platitude.ui

// Front-most over the page, drawing nothing but the badge. Its passive grab is the only thing that sees the pointer
// while SplitView has the drag, and being passive it leaves SplitView the drag. It hears a press before anything under
// it, a split bar's taking it included, so it also keeps the press's time for the bar's double-click (`pressWhen`).
Item {
    id: overlay

    /// Where the split bar's hand is, in scene coordinates, and whether it is refused. Held here because only this
    /// overlay sees the hand; pushed on every point (`SplitBarWatch.settleSplitRefusal`).
    property point at: Qt.point(0, 0)
    property bool refuses: false

    /// The press this overlay follows — when it was made, as the window system stamped it (`eventPoint.timestamp`), and
    /// where it went down, in scene coordinates — from that point's press until it is let go or taken away; -1 between
    /// presses. The handler follows one point and hears no other press while it does (a finger resting elsewhere keeps
    /// a mouse press unheard), so the press held here is the one a split bar was taken by only where it went down on
    /// that bar (`SplitBarWatch.pressOn`, which hands the bar its time — `SplitHandleBar.pressWhen`).
    property real pressWhen: -1
    property point pressAt: Qt.point(0, 0)

    /// Whichever boundary is refusing, or null — the page decides, since only it can see all four of them. A source
    /// raises only whether it refuses and where the hand is, in scene coordinates; the mapping is here alone
    /// (`pointFor`).
    required property var refusalSource

    /// What is drawn — the one badge's own `shown` (`RefusalBadge`, on why not its `visible`).
    readonly property alias shown: refusalBadge.shown

    /// The hand's scene point, every time it moves; `SplitBarWatch.settleSplitRefusal` settles what it means.
    signal pointMoved(point scenePoint)

    anchors.fill: parent
    z: 50

    /// Where the badge goes, given the refusing point: out of the scene and into this sheet (`RefusalBadge.at`).
    function pointFor(scene) {
        return scene === null ? Qt.point(0, 0) : overlay.mapFromItem(null, scene)
    }
    /// The passive grab comes only with a press — a mouse's holding the left button (`acceptedButtons`' default), or a
    /// finger's, which has no buttons — and every other transition the handler hears ends it.
    function follow(transition, eventPoint) {
        const pressed = transition === PointerDevice.GrabPassive
        overlay.pressWhen = pressed ? eventPoint.timestamp : -1
        if (pressed)
            overlay.pressAt = eventPoint.scenePosition
    }

    PointHandler {
        onPointChanged: overlay.pointMoved(point.scenePosition)
        onActiveChanged: if (!active) overlay.refuses = false
        onGrabChanged: (transition, eventPoint) => overlay.follow(transition, eventPoint)
    }

    // The one badge in the window, over the whole page: a refused drag has the hand outside the pane it was dragging,
    // where a badge parented to that pane is composited under the other panes. `mapFromItem` is a method and would not
    // re-run on its own, but its point changes on every move of the drag, the only time this is up
    // (rules/app-ui.md「メソッドはバインディングが依存を取らない」).
    RefusalBadge {
        id: refusalBadge
        at: overlay.pointFor(overlay.refusalSource)
        shown: overlay.refusalSource !== null
    }
}
