import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import platitude.ui.hover
import platitude.ui.nav
import "turn.js" as Turn

// A row with its lines open is one row, lines included: a hand walking down into them has not left it, so the row
// stays lit and the lines stay out (デザイン規約 §左メニューの所作, 規約 §hover のツールチップ「hover が出した字は選べて、コピーできる」).
//
// The real row, in a panel that keeps the hand the way the sidebar does (`SidebarPane.hand` → `HandWatch` →
// `NavItemDelegate.syncHand`), on the real open row (`OpenRowSeat`). The lines take hover of their own (`CardText`
// among them), and stacked as a sibling over the row's handler they take the pointer off it (rules-refs/app-ui.md
// 「奪うのは覆う `MouseArea` の子孫でない hover 持ちだけ」) — so the row has to read its lines' hover as its own.
Item {
    id: root
    width: 320
    height: 240

    /// Empty leaves the line going nowhere; a commit makes it a target (`NavFacts.place`), which lays a band over it.
    property string readingAt: ""
    /// The page's menu, cut down: raised at the hand by the row's ask (`RepoPage.openRefMenu`) unless nothing is on
    /// offer (`refuse`, as `AppMenu.offer` with an empty menu), keyed by the row it was raised on while it stands
    /// (`RepoPage.menuDoor`, read as `OpenRowSeat.menuOnRow` reads it).
    property bool refuse: false
    property string menuKey: ""
    /// The row a name box is open on, as the panel says it (`SidebarRowGestures.editKey`).
    property string editKey: ""
    Popup {
        id: menu
        width: 160
        height: Theme.rowHeight * 6
        onClosed: root.menuKey = ""
    }
    /// The panel's open row, the real one (`OpenRowSeat`, as `SidebarRowGestures.openRow` holds it): the row asks it
    /// and reads it back, and the page's menu door is the menu above.
    readonly property OpenRowSeat openRow: OpenRowSeat {
        id: openRow
        hand: hand
        menuDoor: menu.visible && root.menuKey !== "" ? { "area": "sidebar", "key": root.menuKey } : null
        editKey: root.editKey
        host: root
    }
    /// Where the open row's lines are, as the panel answers it (`NavSections.openFactsItem`).
    function openFactsItem() {
        return testCase.row !== null ? testCase.row.factsItem : null
    }

    // Stand-ins that give the row one line to walk into; the table itself is read in `tst_navfacts.qml`.
    readonly property QtObject sections: QtObject {
        id: sections
        function readingOf(name) {
            return { "upstream": "origin/feature/topic-a", "gone": false, "upstreamHere": false,
                     "upstreamOid": root.readingAt }
        }
        function trackedBy(full) { return "" }
        function tagRemotes(name, against) { return [] }
    }
    readonly property QtObject branches: QtObject {
        id: branches
        function readingOf(name) { return undefined }
        function countsOf(name) { return { "ahead": 0, "behind": 0, "level": true } }
        function oidOfName(name) { return "" }
    }
    readonly property QtObject worktrees: QtObject {
        id: worktrees
        function worktreeHolding(name) { return "" }
        function headOfWorktree(path) { return "" }
    }

    Item {
        id: panel
        anchors.fill: parent
        // The panel's hand, as the sidebar keeps it (`SidebarPane`): the row reads its light off it.
        HandWatch {
            id: hand
        }
    }
    // The window's tooltip, as `Main` keeps it.
    TipSeat {
        host: root
        hand: hand
    }

    Component {
        id: rowMaker
        NavItemDelegate {
            id: row
            index: 0
            name: "feature/topic-a"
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
            depth: 0
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            graph_eye: ""
            wont_open: ""
            kindHint: "branch"
            rowKey: "branch:feature/topic-a"
            listWidth: panel.width
            opensFacts: true
            sectionModel: sections
            branchesModel: branches
            worktreesModel: worktrees
            // The panel's hand, as the sidebar's lists hand it down (`NavList`).
            paneHand: hand
            // As the panel's lists hand the row's asks on (`NavList` → `SidebarRowGestures.openFacts` / `closeFacts`).
            onFactsAsked: (open, at, now) => {
                if (open)
                    openRow.openFacts(row.rowKey, at, row, now)
                else
                    openRow.closeFacts(row.rowKey, now)
            }
            openKey: openRow.openKey
            menuOnOpenRow: openRow.menuOnRow
            onRefMenuRequested: {
                if (root.refuse)
                    return
                root.menuKey = row.rowKey
                const at = panel.mapFromItem(null, hand.at)
                menu.x = at.x
                menu.y = at.y
                menu.open()
            }
        }
    }

    TestCase {
        id: testCase
        name: "OpenRowHoldsTheHand"
        when: windowShown

        /// Built per case and taken down however the case ended — a leftover row is what the next case's hand would
        /// land on, and a leftover menu takes the hand off every row under it.
        property Item row: null
        function init() {
            root.readingAt = ""
            root.refuse = false
            testCase.row = rowMaker.createObject(panel)
        }
        function cleanup() {
            menu.close()
            root.menuKey = ""
            root.editKey = ""
            openRow.seat.hold("reread", false)
            openRow.seat.takeDown("cleanup", false)
            openRow.seat.latchedKey = ""
            // Off the rows: the next case's first move onto them is a move, wherever this one left the hand.
            mouseMove(root, root.width - 2, root.height - 2)
            testCase.row.destroy()
            testCase.row = null
        }

        // A turn after the hand moved (`Turn.passed`): the row reads the hand on the delivery itself
        // (`NavItemDelegate.syncHand`), and a call queued after the move runs after everything the move reached.
        // Not a frame: a still offscreen scene need not draw one, and `waitForRendering` then returns false.

        function test_the_hand_walking_into_the_lines_is_still_on_the_row() {
            const row = testCase.row
            // The row opens after the usual rest (`Metrics.tipDelayMs`).
            mouseMove(panel, panel.width / 2, Theme.rowHeight / 2)
            tryCompare(row, "pointed", true, undefined, "the row is under the hand")
            tryCompare(row, "factsOpen", true, undefined, "and opens its lines under itself")
            tryVerify(() => row.factsItem !== null && row.factsItem.height > 0, undefined,
                      "the lines are built and stand under the row's own line")

            // Down onto the words. Two witnesses outside the row's own answer: the panel heard the move (so the row
            // was asked to read again), and the lines saw the hand arrive.
            const heard = hand.moves
            mouseMove(panel, panel.width / 2, Theme.rowHeight + row.factsItem.height / 2)
            verify(hand.moves > heard, "the panel hears the hand move into the lines")
            verify(row.factsItem.pointed, "and the lines see the hand on them")
            Turn.passed(testCase)
            compare(row.pointed, true, "the hand on the lines is the hand on the row")
            compare(row.factsOpen, true, "so the lines stay out under it")

            // What holds the row open is the hand, not the test.
            mouseMove(panel, panel.width / 2, row.height + Theme.rowHeight)
            tryCompare(row, "factsOpen", false, undefined, "the row closes once the hand is off it")
        }

        /// Onto a line that goes somewhere (`NavRowFacts.aimRow`): its band lights from the line alone, never from the
        /// row's own line above, and the hand on it is still on the row.
        function test_the_hand_walking_onto_a_line_that_goes_lights_that_line_alone() {
            root.readingAt = "abc"
            const row = testCase.row
            mouseMove(panel, panel.width / 2, Theme.rowHeight / 2)
            tryCompare(row, "factsOpen", true, undefined, "the row opens under the hand")
            tryVerify(() => row.factsItem !== null && row.factsItem.height > 0, undefined, "and its lines stand")
            compare(row.factsLines[0].to.oid, "abc", "the line goes somewhere")
            // Every height of the row's own line, its foot included — the band must not reach up into it.
            for (let y = 1; y < Theme.rowHeight; y += 2) {
                mouseMove(panel, panel.width / 2, y)
                Turn.passed(testCase)
                verify(row.factsItem !== null, "the row is still open with the hand on its own line (y " + y + ")")
                verify(!row.factsItem.lineAimed(0), "the line is not lit from the row's own line (y " + y + ")")
            }
            mouseMove(panel, panel.width / 2, Theme.rowHeight + row.factsItem.height / 2)
            Turn.passed(testCase)
            verify(row.factsItem.lineAimed(0), "on the line, the line is lit")
            compare(row.pointed, true, "and the hand on it is the hand on the row")
            compare(row.factsOpen, true, "so the lines stay out under it")
        }

        /// A menu raised on the open row is about it (デザイン規約 §左メニューの所作): the hand going into the menu and
        /// down it, past the row's foot, has not left the row while the menu stands. Once the menu goes, the hand
        /// decides again — here it is off the row, which closes.
        function test_a_menu_raised_on_the_open_row_holds_it_while_it_stands() {
            const row = testCase.row
            row.oid_hex = "0de"
            const x = panel.width / 2
            mouseMove(panel, x, Theme.rowHeight / 2)
            tryCompare(row, "factsOpen", true, undefined, "the row opens under the hand")
            tryVerify(() => row.factsItem !== null && row.factsItem.height > 0, undefined, "and its lines stand")

            mouseClick(panel, x, Theme.rowHeight / 2, Qt.RightButton)
            verify(menu.visible, "the right-click on the row's own line raised its menu")
            const heard = hand.moves
            mouseMove(panel, x + Theme.spaceSm, Theme.rowHeight / 2 + Theme.spaceSm)
            mouseMove(panel, x + Theme.spaceSm, row.height + Theme.rowHeight)
            // The hand off the row is told to its seat at once (`NavItemDelegate.stillPointed`), and the open row's
            // seat keeps no beat (`SidebarRowGestures.openSeat`, `graceMs: 0`): a close would land within the turn.
            Turn.passed(testCase)
            compare(row.factsOpen, true, "the row the menu is about stays open under it")
            verify(hand.moves > heard, "with the panel hearing the hand move, so the row was asked again")

            menu.close()
            tryCompare(row, "factsOpen", false, undefined, "once the menu goes, the hand off the row closes it")
        }

        /// A name box opened on the open row folds it under a hand that never left — the lines opening and closing move
        /// the rows, and the box with them — and the row keeps the light. Nothing opens while the box stands, the hand
        /// moving on the row or not; the hand's move after it has gone opens the row again.
        function test_a_name_box_opened_on_the_open_row_folds_it_under_the_hand() {
            const row = testCase.row
            const x = panel.width / 2
            mouseMove(panel, x, Theme.rowHeight / 2)
            tryCompare(row, "factsOpen", true, undefined, "the row opens under the hand")

            root.editKey = row.rowKey
            compare(row.factsOpen, false, "the box folds it at once")
            verify(row.washLit, "the hand is on the row all the same")
            mouseMove(panel, x + Theme.spaceSm, Theme.rowHeight / 2)
            compare(Turn.deciding(testCase, Hovers), [], "nothing hover puts out is on its way")
            compare(row.factsOpen, false, "and the row stays shut under the box")

            root.editKey = ""
            mouseMove(panel, x, Theme.rowHeight / 2)
            tryCompare(row, "factsOpen", true, undefined, "the box gone, the hand's move opens it")
        }

        /// The box on the open row's eye is the row's own, as one on its lines: the hand reading it is off the row,
        /// which stays open under it — closing, it would move the rows and take the box along.
        function test_the_hand_in_the_box_on_its_eye_holds_the_open_row() {
            const row = testCase.row
            row.y = 80
            row.graph_eye = "shown"
            row.leadRoom = NavColumns.eyeLead
            mouseMove(row, panel.width / 2, Theme.rowHeight / 2)
            tryCompare(row, "factsOpen", true, undefined, "the row opens under the hand")
            mouseMove(row, NavColumns.eyeMiddle, Theme.rowHeight / 2)
            const box = Tips.box
            tryVerify(() => box.visible && box.text === "Hide feature/topic-a", undefined, "on the eye")
            tryVerify(() => box.width === box.implicitWidth, undefined, "the box takes its words' size")
            const words = box.contentItem
            const into = words.mapToItem(panel, words.width / 2, words.height / 2)
            mouseMove(panel, into.x, into.y)
            tryVerify(() => words.pointed, undefined, "the hand is on the words")
            compare(Turn.deciding(testCase, Hovers), [], "nothing hover puts out is on its way")
            verify(box.visible)
            compare(row.factsOpen, true, "the row stays open")
            mouseMove(panel, panel.width - 2, panel.height - 2)
            tryVerify(() => !box.visible && !row.factsOpen, undefined, "and closes once the hand is out of it")
        }

        /// A read that moved the open row from under the still hand further than the list could take back
        /// (`HandWatch.rowsMoved(true)`, as `RowKeep` tells it) leaves it open where the read put it — its lines were
        /// what the hand was reading (デザイン規約 §hover のツールチップ「外乱では閉じない」) — until the hand moves;
        /// then the hand decides again.
        function test_a_read_that_moves_the_open_row_from_under_the_hand_leaves_it_open_until_the_hand_moves() {
            const row = testCase.row
            const x = panel.width / 2
            mouseMove(panel, x, Theme.rowHeight / 2)
            tryCompare(row, "factsOpen", true, undefined, "the row opens under the hand")
            // The read wrote rows in above it: it stands lower, past the still hand.
            row.y = row.height + Theme.rowHeight
            hand.rowsMoved(true)
            Turn.passed(testCase)
            compare(row.factsOpen, true, "the row stays open where the read put it")
            verify(hand.stillHeld, "and the hand is held")
            // The hand's own move, off the row.
            mouseMove(panel, x + 2, Theme.rowHeight / 2)
            tryCompare(row, "factsOpen", false, undefined, "the row closes as the hand moves elsewhere")
        }
        /// …where the reader's own scroll takes it down at once: the row slid from under a hand that did not go there.
        function test_a_scroll_that_moves_the_open_row_from_under_the_hand_closes_it() {
            const row = testCase.row
            mouseMove(panel, panel.width / 2, Theme.rowHeight / 2)
            tryCompare(row, "factsOpen", true, undefined, "the row opens under the hand")
            row.y = row.height + Theme.rowHeight
            hand.rowsMoved()
            tryCompare(row, "factsOpen", false, undefined, "the row that slid away closes at once")
        }

        /// A menu asked for on the open row that does not open (nothing on offer) holds nothing: the next menu, raised
        /// elsewhere, holds nothing open either, and the hand leaving the row closes it as usual.
        function test_a_refused_menu_leaves_nothing_holding_the_row() {
            const row = testCase.row
            row.oid_hex = "0de"
            const x = panel.width / 2
            mouseMove(panel, x, Theme.rowHeight / 2)
            tryCompare(row, "factsOpen", true, undefined, "the row opens under the hand")

            root.refuse = true
            mouseClick(panel, x, Theme.rowHeight / 2, Qt.RightButton)
            verify(!menu.visible, "nothing was on offer, so no menu stands")
            compare(row.menuOnOpenRow, false, "and nothing says a menu is on the row")

            // A menu raised elsewhere, away from the row; the hand goes there.
            menu.x = Theme.spaceSm
            menu.y = row.height + Theme.rowHeight
            menu.open()
            mouseMove(panel, x, row.height + Theme.rowHeight * 2)
            tryCompare(row, "factsOpen", false, undefined, "the row closes as the hand leaves it")
        }
    }
}
