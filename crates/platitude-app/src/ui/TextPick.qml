pragma ComponentBehavior: Bound

import QtQuick
import platitude.ui

// What a hand laid over a list's rows to pick their text holds whichever list it stands over (`CommandsTextSelect`,
// `DiffTextSelect`): which row a point is over, the ground under a short list's last row, whether a drag has taken
// text yet, the left button's hand and the edge that sends the rows after a drag. Where in a row a point lands and what
// the selection holds stay each hand's — its model says — through the functions each writes again (`takeAt`,
// `byteUnder`, `dragText`, `releaseText`, `wordAt`), which a call from here reaches as well.
//
// **Laid over the list**, not in the rows: a `Flickable` takes the grab from its children past the drag threshold, and
// `reuseItems` rebuilds a scrolled-away row, so a drag held by a row loses its grip. A plain `MouseArea`, so the rows
// underneath keep their own hover (a `HoverHandler` here would take all of it —
// rules-refs/app-ui.md「行に重ねる面の `HoverHandler` は祖先が持つ」).
//
// Every place in the frame is a start, the ground under the last row included (`rowAt`;
// 規約 §右のペインの字は掴める).
Item {
    id: frame

    /// The rows, for the frame the hand stands over and for asking which row a point is on.
    required property var view

    /// Whether a drag sends the text sideways too, from the frame's left and right belts: the diff's code scrolls
    /// sideways, the log's does not.
    property bool sideways: false
    /// How far across a sweep from the ground runs: the frame, or the first column's code side by side.
    property real sweepTo: frame.width

    /// Whether a drag is running: from the press that started one (`pressedAt`) until the hand lets go.
    property bool dragging: false
    /// Where the hand was last seen, in this item's coordinates (the hand's edge ticker re-reads it).
    property point handPosition: Qt.point(0, 0)
    /// Whether the drag has taken text yet — left the place it was pressed at, which the two below hold. Only then
    /// does the hand's edge send: a browser starts its selection's autoscroll the same way, so a click on the last row
    /// in sight, most of which is the edge's belt, leaves the rows where they are.
    property bool selecting: false
    property int fromRow: -1
    property int fromAt: 0
    /// Where the ground rows shorter than the frame leave under the last one begins, in this item's coordinates, and
    /// whether there is any — a sweep against rows that fill the frame proves nothing, so it says so (verify-ui
    /// `commands-sweep`, `diff-sweep`).
    readonly property real groundTop: Math.max(0, frame.view.originY + frame.view.contentHeight
                                                  - frame.view.contentY)
    readonly property bool hasGround: frame.groundTop < frame.height - 2
    /// How far the hand is past a belt inside each edge of the frame, on each axis (`Metrics.selectPast`), which the
    /// browser's selection autoscroll sends the rows and the text by — a frame against the screen's edge, which the
    /// hand cannot get past, still sends. Zero between the belts, which stops the edge's stepping (below).
    readonly property real pastY: Metrics.selectPast(frame.handPosition.y, frame.height)
    readonly property real pastX: frame.sideways ? Metrics.selectPast(frame.handPosition.x, frame.width) : 0

    /// A drag has reached an edge's belt and wants the rows (and, `sideways`, the text) sent after it, by this many
    /// pixels on each axis (the edge, below).
    signal scrollWanted(point by)

    // ---- what the hand does: each hand's own -------------------------------------------------------------------
    /// A press at a point of this item: true where the text took it, false where it goes down to what is under this.
    /// **The `MouseArea` below and a run enter here** (verify-ui §壊れない動詞の実装と反復).
    function takeAt(position, button) {
        return false
    }
    /// Which byte of row `row` a point of this item lands on.
    function byteUnder(row, position) {
        return 0
    }
    /// The drag has reached that place of that row.
    function dragText(row, at) {
        frame.draggedTo(row, at)
    }
    /// The button is up.
    function releaseText() {
        frame.dragging = false
    }
    /// A double-click at a point of this item.
    function wordAt(position) {
    }

    // ---- the drag --------------------------------------------------------------------------------------------------
    /// A press has started a drag at that place of that row; it holds nothing until the hand moves.
    function pressedAt(row, at) {
        frame.selecting = false
        frame.fromRow = row
        frame.fromAt = at
        frame.dragging = true
    }
    /// The drag has reached that place: text is taken once it is not the one pressed.
    function draggedTo(row, at) {
        if (row !== frame.fromRow || at !== frame.fromAt)
            frame.selecting = true
    }
    /// The hand is at a point of this item. A drag that has left the rows keeps the one it can still see (`rowAt`).
    function followAt(position) {
        frame.handPosition = position
        if (!frame.dragging)
            return
        const row = frame.rowAt(position.y)
        if (row >= 0)
            frame.dragText(row, frame.byteUnder(row, position))
    }

    // ---- pixels to rows ----------------------------------------------------------------------------------------
    /// Which row a point of this item is over, or -1 where the list has no rows. **Clamped twice**: to the frame, so a
    /// drag past either edge keeps naming the row it can still see while the edge scrolls, and onto the rows
    /// (`onRows`), so the ground under the last row belongs to that row.
    function rowAt(y) {
        const inside = Math.max(0, Math.min(y, frame.height - 1))
        // One pixel in from the left: rows are as wide as the list, so any x inside it finds the same row.
        return frame.view.indexAt(1, frame.onRows(frame.view.contentY + inside))
    }
    /// A content y brought onto the band the rows stand on, from `originY`, which a list of rows of differing heights
    /// moves once it is sent to its end (`AppListView.clampY`). An empty list has no band: `indexAt` finds nothing and
    /// the press goes down to the list.
    function onRows(y) {
        const first = frame.view.originY
        const last = first + frame.view.contentHeight - 1
        return Math.max(first, Math.min(y, last))
    }

    // ---- the ground under the last row (`groundTop`) -------------------------------------------------------------
    /// Automation: a press on the ground under a short list's last row and a drag up into the text, through the
    /// functions the `MouseArea` calls. `fraction` is where on the ground it starts, across `[0, sweepTo)` and down.
    function sweepFromGround(fraction) {
        const start = frame.groundPoint(fraction)
        if (!start || !frame.takeAt(start, Qt.LeftButton))
            return false
        frame.followAt(frame.firstRowPoint(start.x))
        frame.releaseText()
        return true
    }
    /// Automation: where a sweep starts — a point on that ground, by `fraction` across `[0, sweepTo)` and down it — or
    /// null with no ground. It **starts in the ground**: begun on a row, it would go green with the ground rule taken
    /// back out (`SweepRoom`).
    function groundPoint(fraction) {
        if (!frame.hasGround)
            return null
        const to = frame.sweepTo
        const x = Math.max(1, Math.min(to - 1, to * fraction.x))
        return Qt.point(x, frame.groundTop + 1 + (frame.height - frame.groundTop - 2) * fraction.y)
    }
    /// Automation: where the sweep goes, the first row's middle at the x it started from — straight up, since a
    /// sideways jump would let a run pass while the real gesture fails.
    function firstRowPoint(x) {
        const top = frame.view.itemAtIndex(0)
        return Qt.point(x, top ? top.y - frame.view.contentY + top.height / 2 : 1)
    }

    // ---- the hand ----------------------------------------------------------------------------------------------
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton
        cursorShape: Qt.IBeamCursor
        onPressed: mouse => { mouse.accepted = frame.takeAt(Qt.point(mouse.x, mouse.y), mouse.button) }
        onPositionChanged: mouse => frame.followAt(Qt.point(mouse.x, mouse.y))
        onReleased: frame.releaseText()
        onCanceled: frame.releaseText()
        onDoubleClicked: mouse => frame.wordAt(Qt.point(mouse.x, mouse.y))
    }

    // ---- the edge ----------------------------------------------------------------------------------------------
    // A drag that has taken text carries the rows after it while the hand is in a belt, re-reading the row on every
    // step: the rows move under a pointer standing still, without any mouse event. A step each animation frame
    // (rules-refs/app-ui.md「押さえた手の送りはフレームで進める」).
    FrameAnimation {
        id: edge
        running: frame.dragging && frame.selecting && (frame.pastY !== 0 || frame.pastX !== 0)
        onTriggered: {
            const ms = edge.frameTime * 1000
            frame.scrollWanted(Qt.point(Metrics.selectSent(frame.pastX, ms), Metrics.selectSent(frame.pastY, ms)))
            frame.followAt(frame.handPosition)
        }
    }
}
