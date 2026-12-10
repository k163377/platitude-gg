import QtQuick
import QtQuick.Controls.Fusion
import platitude
import platitude.ui

// What Qt Gui itself does with two presses — the double-click event it makes, the order a `MouseArea` is told
// things in, the modifiers a double-click and a `TapHandler`'s taps carry — and the graph's column boundaries
// (`GraphColumnDividers` over `GraphColumnMetrics`, wired as `GraphPane` wires them) under that double-click, through
// the window system's road (`presses`, which says how and why not QML's `TestCase`: its `mouseDoubleClickSequence`
// sends a double-click event of its own, whatever Qt Gui would make of the presses). A case's presses are dealt in one
// turn. Each case says what was heard, in order.
Window {
    id: root
    width: 840
    height: 520
    visible: true

    readonly property int interval: Application.styleHints.mouseDoubleClickInterval

    /// Steps: `[spot, at, opts]` a press made `at` into the case on `spot` and its release (`opts.held` later, 10 by
    /// default; `opts.mods` held; `opts.dx` the hand moved that far, past the press, before letting go).
    readonly property var cases: [
        { name: "area-double", steps: [["area", 0], ["area", 20]] },
        { name: "area-edge", steps: [["area", 0], ["area", root.interval]] },
        { name: "area-apart", steps: [["area", 0], ["area", root.interval + 1]] },
        { name: "area-ctrl-double", steps: [["area", 0, { mods: Qt.ControlModifier }],
                                             ["area", 20, { mods: Qt.ControlModifier }]] },
        { name: "area-first-held", steps: [["area", 0, { held: 300 }], ["area", 350]] },
        { name: "tap-ctrl", steps: [["tap", 0, { mods: Qt.ControlModifier }]] },
        { name: "tap-double", steps: [["tap", 0], ["tap", 20]] },
        { name: "tap-ctrl-double", steps: [["tap", 0, { mods: Qt.ControlModifier }],
                                            ["tap", 20, { mods: Qt.ControlModifier }]] },
        { name: "tap-second-held", steps: [["tap", 0], ["tap", 350, { held: 300 }]] },
        { name: "label-double", steps: [["label", 0], ["label", 20]] },
        { name: "label-apart", steps: [["label", 0], ["label", root.interval + 1]] },
        { name: "label-double-tremor", steps: [["label", 0], ["label", 20, { dx: 3 }]] },
        { name: "graph-double", steps: [["graph", 0], ["graph", 20]] },
        { name: "graph-edge", steps: [["graph", 0], ["graph", root.interval]] }
    ]

    property int at: -1
    property var heard: []
    property bool ran: false

    readonly property bool shown: root.active && root.contentItem.width > 0 && root.contentItem.height > 0

    function spot(name) {
        if (name === "area")
            return area.mapToItem(null, 40, 40)
        if (name === "tap")
            return tapSeat.mapToItem(null, 40, 40)
        const x = name === "label" ? dividers.labelX : dividers.graphDividerX
        return dividers.mapToItem(null, x + Theme.splitterWidth / 2, dividers.height / 2)
    }
    function runCase(c, start) {
        root.heard = []
        // Off where a double-click puts them, so a reset shows: the chips at their widest — the lanes then have no room
        // to move in — and, for the lanes' cases, the chips at a first launch's width with the lanes at their floor.
        columns.labelWManual = c.name.startsWith("graph") ? -1 : columns.labelColWMax
        columns.graphColWManual = columns.graphColWMin
        for (const step of c.steps) {
            const opts = step[2] === undefined ? {} : step[2]
            const p = root.spot(step[0])
            const x = Math.round(p.x)
            const y = Math.round(p.y)
            const made = start + step[1]
            const mods = opts.mods === undefined ? 0 : opts.mods
            hand.systemPress(x, y, made, Qt.LeftButton, mods)
            const dx = opts.dx === undefined ? 0 : opts.dx
            if (dx !== 0)
                hand.systemMove(x + dx, y, made + 5, mods)
            hand.systemRelease(x + dx, y, made + (opts.held === undefined ? 10 : opts.held), Qt.LeftButton, mods)
        }
        const movedLabels = c.name.startsWith("graph") ? columns.labelColW : columns.labelColWMax
        const widths = "labels[" + root.columnWidth(columns.labelW, movedLabels, columns.labelColW) + "] lanes["
                       + root.columnWidth(columns.graphColW, columns.graphColWMin,
                                    columns.lanesWidth(Metrics.graphDefaultLanes)) + "]"
        hand.say(c.name, root.heard.join(" ") + (c.name.startsWith("label") || c.name.startsWith("graph")
                                                   ? " " + widths : ""))
    }
    /// A column's width as laid out: where the case moved it off (`moved`), a first launch's (`launch`), else itself.
    function columnWidth(laid, movedTo, launch) {
        return laid === Math.round(movedTo) ? "moved" : laid === Math.round(launch) ? "launch" : String(laid)
    }
    function runAll() {
        root.ran = true
        try {
            // Far apart in the window system's clock: Qt Gui pairs presses by time alone.
            root.cases.forEach((c, i) => root.runCase(c, 100000 * (i + 1)))
        } catch (e) {
            hand.say("error", String(e))
        } finally {
            Qt.quit()
        }
    }

    onShownChanged: {
        if (root.shown && !root.ran)
            root.runAll()
    }

    PressHand {
        id: hand
    }

    // A window never shown, or a case that never ends, ends the child, which then says no case, rather than holding
    // the parent's run.
    // waits(ceiling): names a run that hangs, far past any run's length; no case reads it
    Timer {
        interval: 120000
        running: true
        onTriggered: {
            hand.say("error", "the run never ended")
            Qt.quit()
        }
    }

    // A row's press area, as far as Qt's telling goes.
    MouseArea {
        id: area
        width: 200
        height: 100
        onPressed: mouse => root.heard.push("press" + root.held(mouse.modifiers))
        onClicked: mouse => root.heard.push("click" + root.held(mouse.modifiers))
        onDoubleClicked: mouse => root.heard.push("double" + root.held(mouse.modifiers))
    }
    function held(modifiers) {
        return modifiers & Qt.ControlModifier ? "+ctrl" : ""
    }
    // A card row's taps, which read the modifiers off the handler's point.
    Item {
        id: tapSeat
        x: 220
        width: 200
        height: 100
        TapHandler {
            id: tap
            onSingleTapped: root.heard.push("single" + root.held(tap.point.modifiers))
            onDoubleTapped: root.heard.push("doubleTap" + root.held(tap.point.modifiers))
        }
    }

    // The graph's columns in a pane a maximised window's size, and the boundaries over them.
    GraphColumnMetrics {
        id: columns
        paneW: 800
        maxLanes: 12
    }
    GraphColumnDividers {
        id: dividers
        y: 160
        width: columns.paneW
        height: 300
        columns: columns
        blank: false
        // As `GraphPane`: the column left of the boundary laid out again, at a maximised window's share.
        onLabelDoubled: {
            root.heard.push("labelDoubled")
            columns.resetLabels(1)
        }
        onGraphDoubled: {
            root.heard.push("graphDoubled")
            columns.resetLanes(1)
        }
    }
}
