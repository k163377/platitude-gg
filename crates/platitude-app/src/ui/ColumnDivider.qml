pragma ComponentBehavior: Bound

import QtQuick
import platitude.ui
import platitude.ui.input

// One draggable boundary between two of the graph's columns. The pane owns the widths — this only reports. A
// `MouseArea` even on a column with one width: without it nothing states the cursor there.
MouseArea {
    id: divider

    /// The pane whose columns this boundary sits between; drags are reported in its coordinates.
    required property Item frame
    /// The press in hand is a double-click's second, and stays the double-click's until it lets go: a hand's tremor
    /// before letting go would otherwise read as a drag and put the column straight back under the pointer.
    property bool doubling: false
    /// The press this boundary took last (`InputTimes`), and whether the press in hand is the hand's second with it:
    /// the one double-click the boundary answers (user decision — ask before changing). One begun elsewhere — a row's,
    /// its second press drifted onto the boundary — is the row's, though Qt sends the boundary its event.
    property var pressedLast: InputTimes.unknown
    property bool secondHere: false

    /// A double-click on the boundary: the pane lays its column out again (`GraphColumnDividers`).
    signal doubled()
    /// The pointer arrived on the boundary, or left it.
    signal pointedInto(bool inside)
    /// Where the pointer is, in scene coordinates — the page draws the refusal badge a frame up from the pane.
    signal pointedAt(point at)
    /// A drag asked for this much, in `frame`'s coordinates. Unclamped: only what the hand wanted tells a refusal from
    /// a rest.
    signal dragged(real x)

    width: Theme.splitterWidth
    height: parent.height
    z: 2
    hoverEnabled: true
    // The splitter cursor in both states; a column that will not move says so with the badge (`RefusalBadge`,
    // `GraphColumnMetrics.graphColWFixed`).
    cursorShape: Qt.SplitHCursor
    preventStealing: true
    onContainsMouseChanged: {
        divider.pointedInto(divider.containsMouse)
        // Entering does not always bring a move with it.
        if (divider.containsMouse)
            divider.pointedAt(divider.mapToItem(null, Qt.point(divider.mouseX, divider.mouseY)))
    }
    onPositionChanged: mouse => {
        divider.pointedAt(divider.mapToItem(null, Qt.point(mouse.x, mouse.y)))
        if (divider.pressed && !divider.doubling)
            divider.dragged(divider.mapToItem(divider.frame, Qt.point(mouse.x, 0)).x)
    }
    // A finger's tap here is one Qt Quick deals this area as a mouse and pairs with the tap before it, a row's
    // included, sending this area the double-click: it spends the tap a row kept for its double-tap, and is no row's
    // first (`InputTimes.tapTaken`) — else the row's tap would pair again with the next, past the double Qt made.
    // A mouse's press here is no row's first either (`InputTimes.pairOwned`; user decision — ask before changing): a
    // double-click begun here is this boundary's, and its second press drifted onto a row beside it is a click of its
    // own there.
    onPressed: {
        const made = InputTimes.pressed()
        divider.secondHere = InputTimes.secondPress(divider.pressedLast, made)
        divider.pressedLast = made
        InputTimes.tapTaken(made, false)
        InputTimes.pairOwned(made)
    }
    onDoubleClicked: {
        // A run's double-click, dealt by no window, goes in at this handler and is the boundary's.
        if (InputTimes.heard(InputTimes.dealt()) && !divider.secondHere)
            return
        divider.doubling = true
        divider.doubled()
    }
    onPressedChanged: {
        if (!divider.pressed)
            divider.doubling = false
    }
}
