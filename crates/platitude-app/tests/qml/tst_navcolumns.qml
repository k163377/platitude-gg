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
            wont_open: ""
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
            wont_open: ""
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
            wont_open: ""
            kindHint: "tag"
            rowKey: "tag:v1.0"
            listWidth: 300
            height: Theme.rowHeight
        }
        // A remote branch two folds down — its remote, then `feature` — whose rename holds the name without the remote.
        NavItemDelegate {
            id: remoteRow
            index: 3
            name: "topic-a"
            full: "origin/feature/topic-a"
            oid_hex: ""
            change: ""
            bucket: ""
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: true
            has_pr: false
            depth: 2
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            graph_eye: ""
            wont_open: ""
            kindHint: "remote"
            rowKey: "remote:origin/feature/topic-a"
            listWidth: 300
            height: Theme.rowHeight
        }
        // A branch two folders down (`team/web/landing`), and the same name on a remote, three folds down.
        NavItemDelegate {
            id: deepRow
            index: 4
            name: "landing"
            full: "team/web/landing"
            oid_hex: ""
            change: ""
            bucket: ""
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: false
            has_pr: false
            depth: 2
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            graph_eye: ""
            wont_open: ""
            kindHint: "branch"
            rowKey: "branch:team/web/landing"
            listWidth: 300
            height: Theme.rowHeight
        }
        NavItemDelegate {
            id: deepRemoteRow
            index: 5
            name: "landing"
            full: "origin/team/web/landing"
            oid_hex: ""
            change: ""
            bucket: ""
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: true
            has_pr: false
            depth: 3
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            graph_eye: ""
            wont_open: ""
            kindHint: "remote"
            rowKey: "remote:origin/team/web/landing"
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
            wont_open: ""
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
    readonly property QtObject pinGestures: QtObject {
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
            for (const row of [topRow, insideRow, ledRow, tagRow, remoteRow, deepRow, deepRemoteRow]) {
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

        /// A row typed into in a list that folds opens its rename box from one place, in a folder or not and however
        /// deep the row stands: the mark seat at the list's head (the top folds' chevrons) — a branch's and a remote
        /// branch's alike, at the top or three folds down, with a lead column or none, in the row and in a layer over
        /// the list. A list that does not fold opens it where the row's name begins (a tag's, with no mark seat). A
        /// short name's box reaches the end of the name's column all the same. The gap after the name moves none of
        /// it: that gap parts only what follows the name (`NavColumns.trailGap`). The box keeps its own inner padding.
        function test_a_rows_rename_box_opens_from_its_lists_head() {
            const seatLeft = row => {
                const cell = root.find(row, item => item.seatSize !== undefined)
                return root.across(cell.children.find(item => item.visible && item.width === cell.seatSize)).left
            }
            const led = seatLeft(ledRow)
            const tag = nameLeft(tagRow, "v1.0")
            const topSeat = seatLeft(topRow)
            const downSeat = seatLeft(insideRow)
            verify(downSeat > topSeat && seatLeft(remoteRow) > downSeat && seatLeft(deepRow) > downSeat
                   && seatLeft(deepRemoteRow) > seatLeft(remoteRow), "the folds step the rows in")
            for (const [row, typed, layer, head, what] of [
                     [topRow, "main", null, topSeat, "a row in no folder"],
                     [insideRow, "feature/topic-a", null, topSeat, "a branch a folder down"],
                     [remoteRow, "feature/topic-a", null, topSeat, "a remote branch two folds down"],
                     [deepRow, "team/web/landing", null, topSeat, "a branch two folders down"],
                     [deepRemoteRow, "team/web/landing", null, topSeat, "a remote branch three folds down"],
                     [ledRow, "main", null, led, "a row behind a lead column"],
                     [tagRow, "v1.0", null, tag, "a row with no mark seat"],
                     [topRow, "main", boxLayer, topSeat, "a row's box in the layer"],
                     [insideRow, "feature/topic-a", boxLayer, topSeat, "a folded branch's box in the layer"],
                     [remoteRow, "feature/topic-a", boxLayer, topSeat, "a folded remote branch's box in the layer"],
                     [deepRow, "team/web/landing", boxLayer, topSeat, "a twice folded branch's box in the layer"],
                     [deepRemoteRow, "team/web/landing", boxLayer, topSeat,
                      "a thrice folded remote branch's box in the layer"],
                     [ledRow, "main", boxLayer, led, "a lead column's row's box in the layer"],
                     [tagRow, "v1.0", boxLayer, tag, "an unseated row's box in the layer"]]) {
                row.boxLayer = layer
                if (layer !== null) {
                    row.boxRowsAt = row.parent.mapToItem(layer, Qt.point(0, 0))
                    row.boxRowsHeight = root.height
                }
                if (row.rowKey === "")
                    row.rowKey = "branch:" + row.full
                // What the second click hands the box (`SidebarRowGestures.typedName`).
                row.editText = typed
                row.editMode = "rename"
                row.editKey = row.rowKey
                const box = () => root.find(layer !== null ? layer : row,
                                            item => item.namesKind !== undefined && item.carried !== undefined)
                // The seat laid out, not the box's own width: a box from the head is wider than its seat before that.
                tryVerify(() => box() !== null && box().visible && box().seat.width > 0, undefined,
                          what + ": the box opens")
                compare(root.across(box()).left, head, what + ": where it opens")
                fuzzyCompare(root.across(box()).right, root.across(box().seat).right, 0.5,
                             what + ": to the end of the name's column")
                verify(box().leftPadding >= Theme.spaceXs, what + ": the box keeps its own inner padding")
                const body = root.find(row, item => item.boxSeat !== undefined)
                body.spacing = NavColumns.trailGap + 3
                verify(waitForItemPolished(body), what + ": the row laid out again")
                compare(root.across(box()).left, head, what + ": the gap after the name moves none of it")
                body.spacing = Qt.binding(() => NavColumns.trailGap)
                row.editKey = ""
                row.editText = ""
                row.boxLayer = null
                tryVerify(() => box() === null, undefined, what + ": the box goes")
            }
        }

        /// A branch another worktree holds wears the tree in its seat; a rename's box from the list's head stands over
        /// that seat — a folder down or in none — so the tree goes out to the column of eyes: one tree, ahead of the
        /// box, where a WORKTREES row wears its state; and back to the seat with the box gone. Behind the left menu's
        /// eyes, as the row stands there.
        function test_a_held_branchs_mark_goes_out_to_the_eyes_under_a_rename_box_data() {
            return [{ tag: "a folder down", row: insideRow }, { tag: "in no folder", row: topRow }]
        }
        function test_a_held_branchs_mark_goes_out_to_the_eyes_under_a_rename_box(data) {
            const row = data.row
            const trees = (item = row) => {
                let out = []
                for (const child of item.children) {
                    if (child.set !== undefined && child.kind === "tree" && child.visible)
                        out.push(child)
                    out = out.concat(trees(child))
                }
                return out
            }
            const middle = mark => root.across(mark).left + mark.width / 2
            const seat = () => {
                const cell = root.find(row, item => item.seatSize !== undefined)
                return cell.children.find(item => item.visible && item.width === cell.seatSize)
            }
            if (row.rowKey === "")
                row.rowKey = "branch:" + row.full
            row.leadRoom = NavColumns.eyeLead
            row.change = "HELD"
            try {
                tryVerify(() => trees().length === 1, undefined, "the held branch wears the tree")
                fuzzyCompare(middle(trees()[0]), middle(seat()), 0.5, "in its seat")
                row.editText = row.full
                row.editMode = "rename"
                row.editKey = row.rowKey
                const box = () => root.find(row, item => item.namesKind !== undefined && item.carried !== undefined)
                tryVerify(() => box() !== null && box().visible && box().seat.width > 0, undefined, "the box opens")
                verify(box().headBack > 0, "the box stands over the seat")
                tryVerify(() => trees().length === 1, undefined, "one tree while the box stands")
                fuzzyCompare(middle(trees()[0]), NavColumns.eyeMiddle, 0.5, "out in the column of eyes")
                verify(root.across(trees()[0]).right <= root.across(box()).left, "ahead of the box")
                row.editKey = ""
                tryVerify(() => box() === null, undefined, "the box goes")
                tryVerify(() => trees().length === 1 && Math.abs(middle(trees()[0]) - middle(seat())) <= 0.5,
                          undefined, "the tree comes back to its seat")
            } finally {
                row.change = ""
                row.leadRoom = 0
            }
        }

        /// …and off the graph, the tree shares the column with the row's eye, parted by a `/` (`NavStateMark`): the eye
        /// in its own row's colour, a branch's, as it stands there with no box (`NavEye`) — not a worktree's.
        function test_a_hidden_held_branchs_eye_keeps_its_colour_beside_the_tree_under_a_rename_box() {
            const row = insideRow
            const marks = (kind, item = row) => {
                let out = []
                for (const child of item.children) {
                    if (child.set !== undefined && child.kind === kind && child.visible)
                        out.push(child)
                    out = out.concat(marks(kind, child))
                }
                return out
            }
            row.leadRoom = NavColumns.eyeLead
            row.change = "HELD"
            row.graph_eye = "hidden"
            try {
                row.editText = row.full
                row.editMode = "rename"
                row.editKey = row.rowKey
                const box = () => root.find(row, item => item.namesKind !== undefined && item.carried !== undefined)
                tryVerify(() => box() !== null && box().visible && box().seat.width > 0, undefined, "the box opens")
                tryVerify(() => marks("tree").length === 1 && marks("eye-off").length === 1, undefined,
                          "the tree and the eye share the column")
                verify(Qt.colorEqual(marks("eye-off")[0].tint, NavKinds.of("branch").tint),
                       "the eye in a branch's colour")
                for (const mark of [marks("tree")[0], marks("eye-off")[0]])
                    verify(root.across(mark).right <= root.across(box()).left, mark.kind + " ahead of the box")
            } finally {
                row.editKey = ""
                row.graph_eye = ""
                row.change = ""
                row.leadRoom = 0
            }
        }

        /// A new name's box is not a rename: it holds no name of the row's, and stands in the row's name, a folder
        /// down too.
        function test_a_new_names_box_on_a_folded_row_stands_in_the_rows_name() {
            const left = nameLeft(insideRow, "topic-a")
            insideRow.editMode = "branch"
            insideRow.editKey = insideRow.rowKey
            const box = () => root.find(insideRow, item => item.namesKind !== undefined && item.carried !== undefined)
            tryVerify(() => box() !== null && box().visible && box().width > 0, undefined, "the box opens")
            compare(root.across(box()).left, left, "where the row's name began")
            insideRow.editKey = ""
            tryVerify(() => box() === null, undefined, "the box goes")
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
