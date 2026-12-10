import QtQuick
import QtTest

// What a Flickable takes from a list row that lets go of the drag — a fact the graph's rows answer their presses on
// (デザイン規約 §グラフ行のダブルクリック). What Qt Gui hands a row for the two presses of a double-click is the app's
// `presses::double`'s: this runner's double-click is an event of its own, not the one Qt Gui makes of two presses.
Item {
    id: root
    width: 300
    height: 300

    property var log: []
    property bool rowHolds: false

    Flickable {
        id: flick
        anchors.fill: parent
        contentHeight: 3000
        Item {
            width: 300
            height: 3000
            MouseArea {
                id: row
                anchors.fill: parent
                preventStealing: root.rowHolds
                onPressed: root.log.push("press")
                onClicked: root.log.push("click")
                onCanceled: root.log.push("cancel")
            }
        }
    }

    TestCase {
        name: "RowPressOrder"
        when: windowShown

        function init() {
            root.log = []
            flick.contentY = 0
        }

        function test_a_drag_past_the_threshold_takes_the_click_off_a_row_that_lets_go() {
            root.rowHolds = false
            mousePress(row, 40, 40, Qt.LeftButton)
            for (let i = 1; i <= 12; ++i)
                mouseMove(row, 40, 40 + i * 3)
            mouseRelease(row, 40, 76, Qt.LeftButton)
            compare(JSON.stringify(root.log), JSON.stringify(["press", "cancel"]),
                    "the view takes the grab at the platform's drag distance and the row is told it lost it")
            verify(flick.contentY !== 0, "and the list moved under the hand instead")
        }

        function test_a_row_that_holds_keeps_both_its_click_and_its_ground() {
            root.rowHolds = true
            mousePress(row, 40, 40, Qt.LeftButton)
            for (let i = 1; i <= 12; ++i)
                mouseMove(row, 40, 40 + i * 3)
            mouseRelease(row, 40, 76, Qt.LeftButton)
            compare(JSON.stringify(root.log), JSON.stringify(["press", "click"]),
                    "the row keeps the drag it was handed")
            compare(flick.contentY, 0, "and the list stays where the reader left it")
        }
    }
}
