import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui

// A double-click on a boundary. A split bar reads one off the hand the split reports (`SplitHandleBar.doubled`): real
// presses on a real `SplitView`, since the split is the only thing that can see them. The graph's dividers are plain
// mouse areas, whose double-click the pane takes to lay a column out again (`GraphColumnDividers.labelDoubled` /
// `graphDoubled`): a first launch's width scaled by the pane's share of a maximised window's, the lanes no wider than
// the graph's, and held to its floor and ceiling as a drag is (`GraphColumnMetrics.resetLabels` / `resetLanes`).
Item {
    id: root
    width: 840
    height: 520

    /// The split's bars, as they announce themselves, and what was heard from them, in order.
    property var bars: []
    property var heard: []

    SplitView {
        id: split
        width: parent.width
        height: 300
        orientation: Qt.Horizontal
        handle: SplitHandleBar {
            onHandChanged: (which, held) => {
                if (root.bars.indexOf(which) < 0)
                    root.bars.push(which)
                root.heard.push(held ? "held" : "let go")
            }
            onDoubled: which => root.heard.push("doubled")
        }
        Rectangle {
            id: left
            SplitView.preferredWidth: 200
            SplitView.minimumWidth: 100
            color: "grey"
        }
        Rectangle {
            SplitView.fillWidth: true
            color: "black"
        }
    }

    /// A pane with room for a first launch's columns: the chips at their own width and the lanes' twelve.
    GraphColumnMetrics {
        id: columns
        paneW: 800
        maxLanes: 12
    }
    GraphColumnMetrics {
        id: few
        paneW: 800
        maxLanes: 3
    }
    /// A pane that leaves the chips a little past their floor and short of their own width.
    GraphColumnMetrics {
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

        function bar() {
            return root.bars.find(b => b.visible)
        }
        function click(at) {
            mousePress(split, at.x, at.y)
            mouseRelease(split, at.x, at.y)
        }
        function middle() {
            const b = bar()
            return b.mapToItem(split, b.width / 2, b.height / 2)
        }

        function init() {
            // Spaced from the test before: inside the window the first press would be half a double-click.
            // waits(timed): the platform's double-click window, a floor no load can break — a late turn only spaces
            // the presses further apart
            wait(Qt.styleHints.mouseDoubleClickInterval + 50)
            left.SplitView.preferredWidth = 200
            tryVerify(() => left.width === 200, undefined, "the bar back where each test starts it")
            root.heard = []
            labelSpy.clear()
            graphSpy.clear()
            columns.labelWManual = -1
            columns.graphColWManual = -1
        }

        function test_two_presses_on_a_bar_are_a_double_once_it_is_let_go() {
            const at = middle()
            click(at)
            mousePress(split, at.x, at.y)
            compare(root.heard, ["held", "let go", "held"], "nothing said on the second press")
            mouseRelease(split, at.x, at.y)
            compare(root.heard, ["held", "let go", "held", "let go", "doubled"],
                    "the double comes after the bar is let go, so the page has let go of it first")
        }

        function test_one_press_is_no_double() {
            click(middle())
            compare(root.heard, ["held", "let go"])
        }

        function test_a_drag_and_then_a_press_is_no_double() {
            const at = middle()
            mousePress(split, at.x, at.y)
            mouseMove(split, at.x + 40, at.y, -1, Qt.LeftButton)
            mouseRelease(split, at.x + 40, at.y)
            verify(left.width > 200, "the first press carried the bar")
            click(middle())
            verify(root.heard.indexOf("doubled") < 0, "a press that carried the bar was a drag")
        }

        function test_a_press_then_a_drag_is_no_double() {
            const at = middle()
            click(at)
            mousePress(split, at.x, at.y)
            mouseMove(split, at.x + 40, at.y, -1, Qt.LeftButton)
            mouseRelease(split, at.x + 40, at.y)
            verify(left.width > 200, "the second press carried the bar")
            verify(root.heard.indexOf("doubled") < 0, "a second press that carries the bar is a drag")
        }

        /// The split moves the bar with any tremor of the hand; one inside the platform's double-click distance is
        /// still a double.
        function test_a_tremor_on_the_second_press_is_still_a_double() {
            const at = middle()
            const tremor = Math.max(1, Math.floor(Qt.styleHints.mouseDoubleClickDistance / 2))
            click(at)
            mousePress(split, at.x, at.y)
            mouseMove(split, at.x + tremor, at.y, -1, Qt.LeftButton)
            mouseRelease(split, at.x + tremor, at.y)
            verify(left.width > 200, "the tremor moved the bar")
            verify(root.heard.indexOf("doubled") >= 0)
        }

        function test_two_presses_further_apart_than_the_window_are_no_double() {
            const at = middle()
            click(at)
            // waits(timed): the platform's double-click window, a floor no load can break — a late turn only spaces
            // the presses further apart
            wait(Qt.styleHints.mouseDoubleClickInterval + 50)
            click(at)
            compare(root.heard, ["held", "let go", "held", "let go"])
        }
        /// The window is the time between the presses, not a turn that closes it: on a busy machine that turn comes
        /// late, and a second press further apart than the window is still a press of its own.
        function test_presses_further_apart_than_the_window_stay_apart_when_its_turn_comes_late() {
            const at = middle()
            click(at)
            // The event loop held past the window, as a loaded machine holds it: nothing in the window's time runs.
            const until = Date.now() + Qt.styleHints.mouseDoubleClickInterval + 50
            while (Date.now() < until) {
            }
            click(at)
            compare(root.heard, ["held", "let go", "held", "let go"])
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
            // waits(timed): the platform's double-click window, a floor no load can break — the press after it is a
            // press of its own
            wait(Qt.styleHints.mouseDoubleClickInterval + 50)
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
