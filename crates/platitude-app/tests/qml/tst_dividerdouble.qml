import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui

// A double-click on a graph divider. The dividers are plain mouse areas, whose double-click the pane takes to lay a
// column out again (`GraphColumnDividers.labelDoubled` / `graphDoubled`): a first launch's width scaled by the pane's
// share of a maximised window's, the lanes no wider than the graph's, and held to its floor and ceiling as a drag is
// (`GraphColumnMetrics.resetLabels` / `resetLanes`). A split bar's double-click is counted by the presses' own times,
// which this runner's presses cannot be given (`SplitHandleBar`): the app's `presses::split` tests it. Nor do this
// runner's presses make a double-click of their own: it deals them to the window straight, past the platform's pairing,
// and stamps each one `500` ms past the release before it (`quicktestevent.cpp`) — a test's first press is no half of
// a double-click, and the double-click is the event `mouseDoubleClickSequence` sends.
Item {
    id: root
    width: 840
    height: 520

    /// A pane with room for a first launch's columns: the chips at their own width and the lanes' twelve.
    readonly property GraphColumnMetrics columns: GraphColumnMetrics {
        id: columns
        paneW: 800
        maxLanes: 12
    }
    readonly property GraphColumnMetrics few: GraphColumnMetrics {
        id: few
        paneW: 800
        maxLanes: 3
    }
    /// A pane that leaves the chips a little past their floor and short of their own width.
    readonly property GraphColumnMetrics narrow: GraphColumnMetrics {
        id: narrow
        paneW: columns.labelColWMin + columns.graphColWMin + Metrics.messageMinW + 20
        maxLanes: 12
    }
    // Under the split, out of its way.
    GraphColumnDividers {
        id: dividers
        y: 310
        width: columns.paneW
        height: 200
        columns: columns
        blank: false
    }
    SignalSpy {
        id: labelSpy
        target: dividers
        signalName: "labelDoubled"
    }
    SignalSpy {
        id: graphSpy
        target: dividers
        signalName: "graphDoubled"
    }
    // The double-click event on its own, so a move can come between it and the release: the platform sends it on the
    // second press, which `mouseDoubleClickSequence` lets go at once.
    TestEvent {
        id: doubleClickEvent
    }

    TestCase {
        name: "DividerDouble"
        when: windowShown

        function init() {
            labelSpy.clear()
            graphSpy.clear()
            columns.labelWManual = -1
            columns.graphColWManual = -1
        }

        function test_a_double_click_on_a_graph_divider_asks_for_its_column() {
            mouseDoubleClickSequence(dividers, columns.labelW, 100)
            compare(labelSpy.count, 1, "the chip column's divider")
            compare(graphSpy.count, 0)
            const graphX = columns.labelW + columns.graphColW + Theme.spaceSm + Theme.borderWidth
            mouseDoubleClickSequence(dividers, graphX, 100)
            compare(graphSpy.count, 1, "the lanes' divider")
            compare(labelSpy.count, 1)
        }

        /// The double-click's own press drags nothing: a tremor before letting go would put the column straight back
        /// under the pointer.
        function test_a_tremor_after_a_double_click_on_a_divider_drags_nothing() {
            const x = columns.labelW
            mouseClick(dividers, x, 100)
            mousePress(dividers, x, 100)
            doubleClickEvent.mouseDoubleClick(dividers, x, 100, Qt.LeftButton, Qt.NoModifier, -1)
            compare(labelSpy.count, 1, "the second press is the double-click")
            mouseMove(dividers, x + 3, 100, -1, Qt.LeftButton)
            mouseRelease(dividers, x + 3, 100)
            compare(columns.labelWManual, -1, "no drag wrote the column")
            // A press of its own: no double-click event comes with it.
            mousePress(dividers, x, 100)
            mouseMove(dividers, x + 3, 100, -1, Qt.LeftButton)
            mouseRelease(dividers, x + 3, 100)
            verify(columns.labelWManual >= 0, "a press of its own still drags")
        }

        function test_the_chip_column_takes_a_maximised_windows_width_scaled_down_to_its_floor() {
            columns.resetLabels(1)
            compare(columns.labelW, columns.labelColW, "a maximised window's pane: a first launch's width")
            columns.resetLabels(0.9)
            compare(columns.labelW, Math.round(Math.max(columns.labelColWMin, columns.labelColW * 0.9)))
            columns.resetLabels(0.5)
            compare(columns.labelW, Math.round(columns.labelColWMin), "never under its floor")
        }

        function test_the_chip_column_is_no_wider_than_the_pane_leaves_it() {
            narrow.resetLabels(1)
            verify(narrow.labelColWMax < narrow.labelColW, "the pane leaves the chips their own width")
            compare(narrow.labelW, Math.round(narrow.labelColWMax), "what the pane leaves")
        }

        function test_the_lanes_take_a_maximised_windows_width_scaled_down_to_their_floor() {
            columns.resetLanes(1)
            compare(columns.graphColW, columns.lanesWidth(Metrics.graphDefaultLanes))
            columns.resetLanes(0.5)
            compare(columns.graphColW, Math.round(columns.lanesWidth(Metrics.graphDefaultLanes) * 0.5))
            columns.resetLanes(0.05)
            compare(columns.graphColW, Math.round(columns.graphColWMin), "never under their floor")
        }

        function test_the_lanes_are_no_wider_than_the_graph_nor_than_the_pane_leaves() {
            few.resetLanes(1)
            compare(few.graphColW, few.lanesWidth(3), "the graph's three lanes")
            // The chips leave the lanes less than their default, more than their floor.
            columns.labelWManual = columns.paneW - Metrics.messageMinW - columns.lanesWidth(6)
            verify(!columns.graphColWFixed)
            columns.resetLanes(1)
            compare(columns.graphColW, columns.lanesWidth(6), "what the pane leaves")
        }
    }
}
