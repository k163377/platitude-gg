import QtQuick
import QtTest
import platitude.ui
import platitude.ui.hover
import platitude.ui.nav
import "turn.js" as Turn

// A read moving the left panel's rows while the hand reads the box on an open row's eye (デザイン規約 §hover のツールチップ
// 「外乱では閉じない」): pushed past its view's cache, the row is another delegate from then on (`RowKeep`), and stands
// open where it was all the same, the box its eye's again (`TipSeat.takeBack`).
//
// The real list and rows, on the panel's own parts: its hand, its open row and its keeper through a read
// (`SidebarPane`).
Item {
    id: root
    width: 560
    height: Theme.rowHeight * 8

    /// The section's model, cut down (`NavSectionModel`).
    component Rows: ListModel {
        /// The names in order, changed in place: a binding does not hear them move, as it does not the section's own
        /// answer (`rowOfName`, a slot).
        readonly property var names: []
        function put(at, name, eye) {
            names.splice(at, 0, name)
            insert(at, {
                "name": name, "full": name, "oid_hex": "", "change": "", "bucket": "", "orig_path": "",
                "orig_name": "", "is_head": false, "has_remote": false, "only_remote": false, "has_pr": false,
                "depth": 0, "folder": false, "eol_mark": false,
                "counts": { "ahead": 0, "behind": 0, "level": true }, "graph_eye": eye,
                "wont_open": ""
            })
        }
        function rowOfName(name) {
            return names.indexOf(name)
        }
        function readingOf(name) {
            return { "upstream": "origin/" + name, "gone": false, "upstreamHere": false, "upstreamOid": "" }
        }
        function countsOf(name) {
            return { "ahead": 0, "behind": 0, "level": true }
        }
        function oidOfName(name) {
            return ""
        }
    }

    /// `SidebarRowGestures`, cut down to what the rows read off it, around the real open row.
    readonly property QtObject gestures: QtObject {
        id: gestures
        property string activeKey: ""
        property string editKey: ""
        property string hereOid: ""
        property bool menuOpen: false
        property string editMode: ""
        property string editKind: ""
        property string editText: ""
        property bool editRefused: false
        property string editRefusedWhy: ""
        property string editRefusedMark: ""
        property var reclick: null
        readonly property OpenRowSeat openRow: OpenRowSeat {
            id: openRowSeat
            hand: panelHand
            host: panel
        }
        readonly property alias openKey: openRowSeat.openKey
        readonly property alias openSeat: openRowSeat.seat
        readonly property alias menuOnOpenRow: openRowSeat.menuOnRow
        function openFacts(key, at, row, now, model, name) {
            openRowSeat.openFacts(key, at, row, now, model, name)
        }
        function closeFacts(key, now) {
            openRowSeat.closeFacts(key, now)
        }
    }

    // The window's tooltip, as `Main` keeps it.
    HandWatch { id: windowHand }
    TipSeat {
        host: root
        hand: windowHand
    }

    Item {
        id: panel
        anchors.fill: parent
        function openFactsItem() {
            return testCase.list !== null ? testCase.list.openFactsItem() : null
        }
        HandWatch { id: panelHand }
    }
    readonly property RowKeep keep: RowKeep {
        id: keep
        hand: panelHand
        views: [testCase.list]
    }

    Component {
        id: listMaker
        NavList {
            id: list
            readonly property Rows rows: Rows {}
            width: 260
            height: Theme.rowHeight * 5
            sectionModel: list.rows
            gestures: root.gestures
            paneHand: panelHand
            offersFacts: true
            kindHint: "branch"
        }
    }

    TestCase {
        id: testCase
        name: "ReadUnderBox"
        when: windowShown

        /// Built per case: a view handed its rows again would keep delegates on the names of the case before.
        property Item list: null
        function cleanup() {
            mouseMove(root, root.width - 1, root.height - 1)
            tryVerify(() => !Tips.box.visible && gestures.openKey === "", undefined, "nothing left out")
            testCase.list.destroy()
            testCase.list = null
        }

        function test_the_open_row_stays_open_and_has_its_box_back_data() {
            return [{ "tag": "shown" }, { "tag": "hidden" }]
        }
        /// A shown row's eye is out only while the row is read, with the hand in its box as much as on it.
        function test_the_open_row_stays_open_and_has_its_box_back(data) {
            testCase.list = listMaker.createObject(panel)
            const list = testCase.list
            for (let i = 0; i < 10; ++i)
                list.rows.put(i, "b" + i, data.tag)
            list.forceLayout()
            const at = 3
            const handY = Theme.rowHeight * (at + 0.5)
            mouseMove(panel, list.width / 2, handY)
            tryVerify(() => list.openRow() !== null, undefined, "the row opens under the hand")
            const pushed = list.openRow()
            const key = gestures.openKey
            mouseMove(panel, NavColumns.eyeMiddle, handY)
            const box = Tips.box
            tryVerify(() => box.visible && box.parent === pushed.graphEye && box.width === box.implicitWidth)
            const said = box.text
            const words = box.contentItem
            const into = words.mapToItem(panel, words.width / 2, words.height / 2)
            mouseMove(panel, into.x, into.y)
            tryVerify(() => words.pointed, undefined, "the hand is on the words")

            keep.arriving()
            for (let i = 0; i < Math.ceil(list.cacheBuffer / Theme.rowHeight) + 10; ++i)
                list.rows.put(1, "read" + i, data.tag)
            keep.arrived()
            list.forceLayout()
            verify(pushed.pooled, "the row went past the cache")
            tryVerify(() => !keep.busy, undefined, "the read is weighed")
            compare(Turn.deciding(testCase, Hovers), [], "nothing hover puts out is on its way")
            compare([box.visible, box.text], [true, said], "the box stays")
            compare(gestures.openKey, key, "and the row stays open")
            const row = list.openRow()
            verify(row !== null && row.graphEye !== null, "its eye out")
            verify(Tips.current.target === row.graphEye && row.graphEye.tipShown, "the box that eye's again")
            fuzzyCompare(row.mapToItem(panel, 0, 0).y, Theme.rowHeight * at, 1, "where it stood")
        }
    }
}
