import QtQuick
import QtTest
import platitude.ui
import "chips.js" as Chips

// What a Flickable takes from a list row that lets go of the drag — a fact the graph's rows answer their presses on
// (デザイン規約 §グラフ行のダブルクリック) — and the parts a list holds that answer a press of their own, each keeping a
// click the hand shook (.claude/rules-refs/app-ui.md「行は渡されたドラッグを手放さない」). What Qt Gui hands a row for
// the two presses of a double-click is the app's `presses::double`'s: this runner's double-click is an event of its
// own, not the one Qt Gui makes of two presses.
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

    /// What the parts below were answered by, in order.
    property var answered: []
    function answer(what) {
        root.answered = root.answered.concat([what])
    }
    Component {
        id: footerPart
        GraphTailFooter {
            readonly property Item hit: this
            width: 300
            graphModel: QtObject {
                signal statsChanged()
                property var tailGeometry: []
                property bool truncated: true
                property int walkedTotal: 100
                property int windowStep: 50
                property bool growing: false
                property bool provisionalOn: false
                property bool tailMatched: true
                function growWindow() {
                    root.answer("more")
                }
            }
            labelWidth: 20
            graphColWidth: 60
            graphXOffset: 0
            graphFullWidth: 60
            findOn: false
        }
    }
    Component {
        id: matePart
        RefChip {
            id: chip
            readonly property Item hit: {
                for (const child of chip.children)
                    if (child.item && child.item.cursorShape === Qt.PointingHandCursor)
                        return child.item
                return null
            }
            wrapped: true
            maxWidth: 280
            records: [Chips.chip("remote", "origin/main", { "here": false })]
            mate: ({ "mark": "branch", "markTint": Theme.accent, "text": "main", "tone": Theme.textSecondary,
                     "note": "", "to": { "key": "branch:main", "oid": "abc" } })
            onMateFollowed: to => root.answer(to.key)
        }
    }
    Component {
        id: markPart
        DiffStageMark {
            readonly property Item hit: this
            shown: true
            staged: false
            offWhy: ""
            onPressed: root.answer("stage")
        }
    }
    Flickable {
        id: partList
        anchors.fill: parent
        contentHeight: 3000
        visible: false
        Loader {
            id: part
            y: 200
        }
    }
    ListView {
        id: planList
        anchors.fill: parent
        visible: false
        model: 40
        readonly property string selectedOid: ""
        readonly property bool rooted: false
        readonly property real laneX: 100
        readonly property real verbColW: 60
        function verbMenuRequested(index) {
            root.answer("verb")
        }
        delegate: RebasePlanRow {
            oid_hex: "abc"
            author: "Ann"
            author_email: "ann@example.com"
            avatar: 0
            avatar_url: ""
            shown: "abc1234"
            action: "pick"
            subject: "words"
            msg_subject: "words"
            msg_body: ""
        }
    }

    TestCase {
        name: "PartPressOrder"
        when: windowShown

        function init() {
            root.answered = []
            flick.visible = false
        }
        function cleanup() {
            part.sourceComponent = undefined
            partList.visible = false
            planList.visible = false
            flick.visible = true
        }

        /// Pressed, carried well past the platform's drag distance, and let go back on the part. Answers how far the
        /// list had slid under the hand by then.
        function shake(view, item) {
            const far = 3 * Application.styleHints.startDragDistance
            const x = item.width / 2
            const top = view.contentY
            mousePress(item, x, 2, Qt.LeftButton)
            for (let i = 1; i <= far; ++i)
                mouseMove(item, x, 2 + i)
            const slid = view.contentY - top
            mouseMove(item, x, 2)
            mouseRelease(item, x, 2, Qt.LeftButton)
            return slid
        }

        function test_a_part_in_a_list_keeps_a_shaken_press_data() {
            return [
                { tag: "the graph's end", part: footerPart, answer: "more" },
                { tag: "a chip's counterpart", part: matePart, answer: "branch:main" },
                { tag: "a line's stage mark", part: markPart, answer: "stage" },
            ]
        }
        function test_a_part_in_a_list_keeps_a_shaken_press(data) {
            partList.visible = true
            partList.contentY = 100
            part.sourceComponent = data.part
            tryVerify(() => part.item.hit !== null && part.item.hit.width > 0, undefined, "the part")
            const slid = shake(partList, part.item.hit)
            compare(root.answered, [data.answer], "the press is the part's")
            compare(slid, 0, "and the list stays where the reader left it")
        }

        function test_a_plan_rows_verb_keeps_a_shaken_press() {
            planList.visible = true
            planList.positionViewAtIndex(10, ListView.Beginning)
            tryVerify(() => planList.itemAtIndex(12) !== null, undefined, "the rows are built")
            const verb = verbOf(planList.itemAtIndex(12))
            tryCompare(verb, "width", planList.verbColW)
            const slid = shake(planList, verb)
            compare(root.answered, ["verb"], "the press is the chip's")
            compare(slid, 0, "and the list stays where the reader left it")
        }
        function verbOf(item) {
            for (const child of item.children) {
                if (child.Accessible.role === Accessible.Button)
                    return child
                const found = verbOf(child)
                if (found !== null)
                    return found
            }
            return null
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
