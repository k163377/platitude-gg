import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import platitude.ui.nav

// Where the left menu's columns come out, read off what is laid out (`NavColumns`): a row's seat ends where the
// section heading's does, and its name begins where the heading's mark does; and the parts that stand in those
// columns from files of their own — a commit's file rows, the pinned current branch, the lines a row opens — begin
// their words in the column of the row's name at their depth. Each reads the columns from one place: a part that
// wrote one of them again would stand apart from the rest here. And a list that sets a column of its own ahead of
// them (`NavColumns.leadOf`) moves its heading and rows together by it, its gap paid once, and no other list.
Control {
    id: root
    width: 320
    height: 640
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd

    // Stand-ins the rows and the pinned row read (`tst_openrowholdshand.qml`): a branch with one line to open.
    readonly property QtObject sections: QtObject {
        function readingOf(name) {
            return { "upstream": "origin/feature/topic-a", "gone": false, "upstreamHere": false, "upstreamOid": "" }
        }
        function trackedBy(full) { return "" }
        function tagRemotes(name, against) { return [] }
    }
    readonly property QtObject branches: QtObject {
        /// The pinned row's current branch (`HeadPinRow`), seated over the rows at this depth.
        property int headDepth: 0
        readonly property string headName: "feature/topic-a"
        readonly property string headShownName: branches.headDepth > 0 ? "topic-a" : "feature/topic-a"
        readonly property int headRow: -1
        readonly property int headUnderRow: -1
        readonly property string headUpstreamGone: ""
        readonly property string headOid: ""
        readonly property var headCounts: ({ "ahead": 0, "behind": 0, "level": true })
        readonly property bool headHasRemote: false
        readonly property bool headHasPr: false
        // The pinned row reads its branch's upstream off this model, its rows off the section's.
        function readingOf(name) { return root.sections.readingOf(name) }
        function countsOf(name) { return { "ahead": 0, "behind": 0, "level": true } }
        function oidOfName(name) { return "" }
    }
    readonly property QtObject worktrees: QtObject {
        function worktreeHolding(name) { return "" }
        function headOfWorktree(path) { return "" }
    }
    HandWatch {
        id: hand
    }
    /// The panel's open row (`OpenRowSeat`), which the row asks to open its lines.
    readonly property OpenRowSeat openRow: OpenRowSeat {
        hand: hand
        menuDoor: null
        host: root
    }

    Column {
        width: 300
        NavHeader {
            id: heading
            width: 300
            height: Theme.rowHeight
            kind: "branch"
            caption: "BRANCHES"
            // A list with no column of its own, as the rows under it here.
            leadRoom: 0
        }
        NavItemDelegate {
            id: topRow
            index: 0
            name: "main"
            full: "main"
            oid_hex: ""
            change: ""
            bucket: ""
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: false
            has_pr: false
            depth: 0
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            graph_eye: ""
            kindHint: "branch"
            listWidth: 300
            height: Theme.rowHeight
        }
        NavItemDelegate {
            id: insideRow
            index: 1
            name: "topic-a"
            full: "feature/topic-a"
            oid_hex: ""
            change: ""
            bucket: ""
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: false
            has_pr: false
            depth: 1
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            graph_eye: ""
            kindHint: "branch"
            rowKey: "branch:feature/topic-a"
            listWidth: 300
            opensFacts: true
            sectionModel: root.sections
            branchesModel: root.branches
            worktreesModel: root.worktrees
            paneHand: hand
            openKey: root.openRow.openKey
        }
        // A tag, whose list keeps no mark seat (`NavRowBody.seated`).
        NavItemDelegate {
            id: tagRow
            index: 2
            name: "v1.0"
            full: "v1.0"
            oid_hex: ""
            change: ""
            bucket: ""
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: false
            has_pr: false
            depth: 0
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            graph_eye: ""
            kindHint: "tag"
            rowKey: "tag:v1.0"
            listWidth: 300
            height: Theme.rowHeight
        }
    }
    // A commit's changed files (`DetailsPane.fileList`): a file at the top, a file one folder down.
    ListModel {
        id: changed
        ListElement { path: "b.rs"; name: "b.rs"; change: "M"; folder: false; collapsed: false; depth: 0 }
        ListElement { path: "src/a.rs"; name: "a.rs"; change: "M"; folder: false; collapsed: false; depth: 1 }
    }
    AppListView {
        id: changedList
        y: 300
        width: 300
        height: 60
        model: changed
        verticalBar: PaneScrollBar {}
        delegate: FileRowDelegate {
            listWidth: changedList.width
        }
    }
    // A list with a press column of its own ahead of the columns (`NavColumns.leadOf`): the column at the pane's
    // inset, a mark in it keeping `leadAir` inside its box on the far side.
    readonly property real leadAir: 1
    readonly property real lead: NavColumns.leadOf(Theme.iconSm, root.leadAir)
    Item {
        id: pressColumn
        x: NavColumns.headAt
        y: 460
        width: Theme.iconSm
        height: Theme.rowHeight
    }
    Column {
        y: 460
        width: 300
        NavHeader {
            id: ledHeading
            width: 300
            height: Theme.rowHeight
            caption: "BRANCHES"
            leadRoom: root.lead
        }
        NavItemDelegate {
            id: ledRow
            index: 0
            name: "main"
            full: "main"
            oid_hex: ""
            change: ""
            bucket: ""
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: false
            has_pr: false
            depth: 0
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            graph_eye: ""
            kindHint: "branch"
            listWidth: 300
            height: Theme.rowHeight
            leadRoom: root.lead
            rowKey: "branch:main"
            opensFacts: true
            sectionModel: root.sections
            branchesModel: root.branches
            worktreesModel: root.worktrees
            paneHand: hand
            openKey: root.openRow.openKey
        }
    }
    SignalSpy {
        id: ledRowLeads
        target: ledRow
        signalName: "activateRequested"
    }
    // The layer the folded rail's peek draws its rename boxes in: its popup stands a rail's width in from the window's
    // left (`SectionPeekPopup`).
    Item {
        id: peekLayer
        x: Theme.railWidth
        width: root.width - Theme.railWidth
        height: root.height
        z: 1
    }
    // The layer a panel draws its rename boxes in, over the lists (`NavList.boxLayer`).
    Item {
        id: boxLayer
        anchors.fill: parent
        z: 1
    }
    HeadPinRow {
        id: pin
        y: 380
        width: 300
        branchesModel: root.branches
        worktreesModel: root.worktrees
        paneHand: hand
        contentY: 0
        viewHeight: 200
    }
    // What the pinned row opens its lines through, cut down to what it reads (`SidebarRowGestures`) around the panel's
    // open row: handed over only while a check opens them.
    QtObject {
        id: pinGestures
        property string activeKey: ""
        property string editKey: ""
        property bool menuOpen: false
        readonly property string openKey: root.openRow.openKey
        function openFacts(key, at, row, now, model, name) {
            root.openRow.openFacts(key, at, row, now, model, name)
        }
        function closeFacts(key, now) {
            root.openRow.closeFacts(key, now)
        }
        function followLine(key, to) {
        }
    }

    /// The first item under `item` the test holds true of, or null.
    function find(item, holds) {
        for (const child of item.children) {
            if (holds(child))
                return child
            const found = root.find(child, holds)
            if (found !== null)
                return found
        }
        return null
    }
    /// `item`'s left and right edges in the root's x.
    function across(item) {
        const at = item.mapToItem(root, Qt.point(0, 0))
        return { left: at.x, right: at.x + item.width }
    }

    TestCase {
        name: "NavColumns"
        when: windowShown

        /// Where the name a part draws begins: the first item down it holding that text.
        function nameLeft(part, text) {
            const name = root.find(part, item => item.text === text && item.visible && item.width > 0)
            verify(name !== null, "the part draws " + text)
            return root.across(name).left
        }

        /// A check that fails half way leaves no row typed into, nor its gap widened, for the next.
        function cleanup() {
            for (const row of [topRow, insideRow, ledRow, tagRow]) {
                row.editKey = ""
                row.editText = ""
                row.boxLayer = null
                const body = root.find(row, item => item.boxSeat !== undefined)
                if (body !== null)
                    body.spacing = Qt.binding(() => NavColumns.trailGap)
            }
        }

        function initTestCase() {
            tryVerify(() => changedList.itemAtIndex(1) !== null && topRow.width > 0, undefined, "the rows are built")
        }

        /// A row's seat ends where the heading's chevron seat does, and the row's name begins where the heading's own
        /// mark does: the names stand in the column the heading opens with its mark.
        function test_a_rows_seat_and_name_stand_in_the_headings_columns() {
            const chevron = root.find(heading, item => item.kind === "chevron" && item.visible)
            const mark = root.find(heading, item => item.kind === NavKinds.of(heading.kind).icon && item.visible)
            verify(chevron !== null && mark !== null, "the heading draws its chevron and its mark")
            const cell = root.find(topRow, item => item.seatSize !== undefined)
            const seat = cell.children.find(item => item.visible && item.width === cell.seatSize)
            verify(seat !== undefined, "the row holds its seat open")
            compare(root.across(seat).right, root.across(chevron.parent).right,
                    "the row's seat ends where the heading's does")
            compare(nameLeft(topRow, "main"), root.across(mark).left,
                    "the row's name begins where the heading's mark does")
        }

        /// A list with a column of its own ahead of the columns moves its heading and its rows by that column and a
        /// seat gap, the air its mark keeps counted toward the gap: the heading's mark seat a seat gap past the
        /// column's ink, its rows still in its columns — and the lists with none stand where they stood.
        function test_a_lists_own_lead_column_moves_that_list_alone_its_gap_paid_once() {
            const chevron = ledHeading => root.find(ledHeading, item => item.kind === "chevron" && item.visible)
            const seatOf = row => {
                const cell = root.find(row, item => item.seatSize !== undefined)
                return cell.children.find(item => item.visible && item.width === cell.seatSize)
            }
            const inkEnd = root.across(pressColumn).right - root.leadAir
            compare(root.across(chevron(ledHeading).parent).left - inkEnd, NavColumns.seatGap,
                    "the heading's mark seat a seat gap past the column's ink")
            compare(root.across(chevron(ledHeading).parent).left - root.across(chevron(heading).parent).left, root.lead,
                    "the heading moved by the lead")
            compare(root.across(seatOf(ledRow)).right, root.across(chevron(ledHeading).parent).right,
                    "its row's seat ends where its heading's does")
            compare(nameLeft(ledRow, "main") - nameLeft(topRow, "main"), root.lead, "its row moved by the lead")
            compare(root.across(chevron(heading).parent).left, NavColumns.headAt,
                    "a list with none: its heading stands")
            compare(root.across(seatOf(topRow)).left, NavColumns.inset, "and its rows")
        }

        /// A row of a list that leads with a column of its own still goes where it leads on a double-click: the room
        /// its list leads with (`leadRoom`) is no `lead()` of the row's.
        function test_a_row_behind_a_lead_column_still_leads_on_a_double_click() {
            ledRowLeads.clear()
            const at = ledRow.mapFromItem(root, nameLeft(ledRow, "main") + Theme.spaceSm, 0)
            mouseDoubleClickSequence(ledRow, at.x, ledRow.height / 2)
            compare(ledRowLeads.count, 1, "the double-click led")
        }

        /// A commit's file rows stand their names in the column a branch's name stands in, at either depth, and behind
        /// a lead column of its list's own.
        function test_a_file_rows_name_begins_in_the_branch_names_column() {
            const file = changedList.itemAtIndex(0)
            compare(nameLeft(file, "b.rs"), nameLeft(topRow, "main"), "at the top")
            compare(nameLeft(changedList.itemAtIndex(1), "a.rs"), nameLeft(insideRow, "topic-a"),
                    "one folder down")
            try {
                file.leadRoom = root.lead
                compare(nameLeft(file, "b.rs"), nameLeft(ledRow, "main"), "behind a lead column")
            } finally {
                file.leadRoom = 0
            }
        }

        /// The pinned current branch stands its name in its row's column, at whatever depth the row stands.
        function test_the_pinned_row_stands_its_name_in_its_rows_column() {
            tryVerify(() => pin.visible && pin.width > 0, undefined, "the pinned row stands")
            root.branches.headDepth = 0
            compare(nameLeft(pin, "feature/topic-a"), nameLeft(topRow, "main"), "at the top")
            root.branches.headDepth = 1
            compare(nameLeft(pin, "topic-a"), nameLeft(insideRow, "topic-a"), "one folder down")
        }
        /// …and behind a lead column of its list's own, its name where its rows' names stand behind it, and the lines
        /// it opens beginning their words there.
        function test_the_pinned_row_behind_a_lead_column_stands_its_name_and_lines_in_its_rows_column() {
            tryVerify(() => pin.visible && pin.width > 0, undefined, "the pinned row stands")
            root.branches.headDepth = 0
            try {
                pin.leadRoom = root.lead
                compare(nameLeft(pin, "feature/topic-a"), nameLeft(ledRow, "main"), "its name behind the lead")
                pin.gestures = pinGestures
                pin.opensFacts = true
                pin.askFacts(0, true)
                tryVerify(() => pin.openFactsItem() !== null && pin.openFactsItem().height > 0, undefined,
                          "the pinned row's lines stand")
                const line = root.find(pin.openFactsItem(), item => item.wordsMiddle !== undefined && item.visible)
                verify(line !== null, "the pinned row opens a line")
                fuzzyCompare(line.wordsMiddle(root).x - line.wordsWidth / 2, nameLeft(pin, "feature/topic-a"), 0.01,
                             "its lines' words begin where its name does")
            } finally {
                pin.dropFacts()
                pin.opensFacts = false
                pin.gestures = null
                pin.leadRoom = 0
            }
        }

        /// A row typed into opens its rename box where its name begins — with a lead column or none, at a depth, with
        /// no mark seat, in the row and in a layer over the list — and the gap after the name moves none of it: that
        /// gap parts only what follows the name (`NavColumns.trailGap`). The box keeps its own inner padding.
        function test_a_rows_rename_box_opens_where_its_name_begins() {
            for (const [row, layer, what] of [[topRow, null, "a row"], [insideRow, null, "a row a folder down"],
                                              [ledRow, null, "a row behind a lead column"],
                                              [tagRow, null, "a row with no mark seat"],
                                              [topRow, boxLayer, "a row's box in the layer"],
                                              [ledRow, boxLayer, "a lead column's row's box in the layer"],
                                              [tagRow, boxLayer, "an unseated row's box in the layer"]]) {
                const left = nameLeft(row, row.name)
                row.boxLayer = layer
                if (layer !== null) {
                    row.boxRowsAt = row.parent.mapToItem(layer, Qt.point(0, 0))
                    row.boxRowsHeight = root.height
                }
                if (row.rowKey === "")
                    row.rowKey = "branch:" + row.full
                row.editMode = "rename"
                row.editKey = row.rowKey
                const box = () => root.find(layer !== null ? layer : row,
                                            item => item.namesKind !== undefined && item.carried !== undefined)
                tryVerify(() => box() !== null && box().visible && box().width > 0, undefined, what + ": the box opens")
                compare(root.across(box()).left, left, what + ": where the name began")
                verify(box().leftPadding >= Theme.spaceXs, what + ": the box keeps its own inner padding")
                const body = root.find(row, item => item.boxSeat !== undefined)
                body.spacing = NavColumns.trailGap + 3
                verify(waitForItemPolished(body), what + ": the row laid out again")
                compare(root.across(box()).left, left, what + ": the gap after the name moves none of it")
                body.spacing = Qt.binding(() => NavColumns.trailGap)
                row.editKey = ""
                row.boxLayer = null
                tryVerify(() => box() === null, undefined, what + ": the box goes")
            }
        }

        /// A box drawn out in a layer that stands in from the window's left — the folded rail's peek — stops short of
        /// the window's right edge by the cards' cap, as one drawn in the left menu does.
        function test_a_rename_box_in_a_layer_standing_in_stops_short_of_the_windows_edge() {
            topRow.editText = "a-branch-name-long-enough-to-run-past-the-right-edge-of-the-window-the-test-is-drawn-in"
            topRow.boxLayer = peekLayer
            topRow.boxRowsAt = topRow.parent.mapToItem(peekLayer, Qt.point(0, 0))
            topRow.boxRowsHeight = root.height
            if (topRow.rowKey === "")
                topRow.rowKey = "branch:" + topRow.full
            topRow.editMode = "rename"
            topRow.editKey = topRow.rowKey
            const box = () => root.find(peekLayer, item => item.namesKind !== undefined && item.carried !== undefined)
            tryVerify(() => box() !== null && box().visible && box().width > 0, undefined, "the box opens")
            verify(box().wantWidth > root.width, "the name wants more than the window: " + box().wantWidth)
            fuzzyCompare(root.across(box()).right, root.width - Theme.spaceXxl, 0.5,
                         "the box stops the cards' cap short of the window's right edge")
            topRow.editKey = ""
            topRow.boxLayer = null
            tryVerify(() => box() === null, undefined, "the box goes")
        }

        /// The lines a row opens begin their words where the row's name begins, their mark in the row's seat — a folder
        /// down, and behind a lead column of its list's own.
        function test_the_lines_a_row_opens_begin_their_words_in_its_names_column_data() {
            return [{ tag: "a row a folder down", row: insideRow, name: "topic-a" },
                    { tag: "a row behind a lead column", row: ledRow, name: "main" }]
        }
        function test_the_lines_a_row_opens_begin_their_words_in_its_names_column(data) {
            root.openRow.openFacts(data.row.rowKey, 0, data.row, true)
            tryVerify(() => data.row.factsItem !== null && data.row.factsItem.height > 0, undefined,
                      "the row's lines stand")
            const line = root.find(data.row.factsItem, item => item.wordsMiddle !== undefined && item.visible)
            verify(line !== null, "the row opens a line")
            fuzzyCompare(line.wordsMiddle(root).x - line.wordsWidth / 2, nameLeft(data.row, data.name), 0.01,
                         "the line's words begin where the row's name does")
        }
    }
}
