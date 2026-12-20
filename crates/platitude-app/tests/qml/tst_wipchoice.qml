import QtQuick
import QtTest
import platitude
import platitude.ui

// The WIP pane's choice and what reaches across it (`WipPane`): what a row's `+` takes from the choice and which marks
// come out with it (`stageTargets` / `stagePeerOf`), where the menu key opens over the choice (`menuFromKeys`), and
// what a click asks of the lists to make the choice (`applyClick`). The real pane — its rows clicked by a real pointer,
// their marks through the rows' own signals, the menu key pressed — over three bucket lists standing in for
// `NavSectionModel` and as much of the tab and the tree as the pane reads: the rules behind those answers are Rust's
// (`models::nav`), tested there.
Item {
    id: root
    width: 420
    height: 720

    /// The lists asked where a file is (`rowOfFileIn`), counted: what making a choice costs.
    property int searches: 0

    /// A bucket's rows as `NavSectionModel` hands them to its list, and what the pane asks of it.
    component BucketRows: ListModel {
        id: bucketRows
        /// The whole tree's count (`NavSectionModel.total`), the same in every bucket's model.
        property int total: 0
        readonly property int shownRows: bucketRows.count
        readonly property int runFiles: bucketRows.count
        property bool treeView: false
        property string pointedEolPath: ""
        property string pointedEolKind: ""
        property string pointedEolFrom: ""
        property string pointedEolTo: ""
        property int pointedEolLines: 0
        property string pointedEolScope: ""
        property string pointedEolExt: ""
        signal changed()
        signal rowsArriving()
        signal rowsArrived()
        function fileKeyAt(at) {
            if (at < 0 || at >= bucketRows.count || bucketRows.get(at).folder)
                return ""
            return bucketRows.get(at).bucket + ":" + bucketRows.get(at).full
        }
        function rowOfFileIn(bucket, path) {
            root.searches++
            for (let at = 0; at < bucketRows.count; at++) {
                if (bucketRows.get(at).bucket === bucket && bucketRows.get(at).full === path)
                    return at
            }
            return -1
        }
        function eolMarked(path) {
            return false
        }
        function pointEol(path) {}
        function toggleFolder(key) {}
    }

    BucketRows {
        id: conflicts
    }
    BucketRows {
        id: unstaged
    }
    BucketRows {
        id: staged
    }

    /// The tab: what the pane and its parts read, and the writes asked of it, in order.
    readonly property QtObject tab: QtObject {
        id: tab
        property string busyOp: ""
        property bool stagingAllOut: false
        property var stagingMovingPaths: []
        property bool amendEmpties: false
        property int authorAvatar: -1
        property string authorAvatarUrl: ""
        property bool commitWaits: false
        property bool committerMissing: false
        property bool headAuthorAnother: false
        property int headAuthorAvatar: -1
        property string headAuthorAvatarUrl: ""
        property bool headAuthorDiffers: false
        property string headAuthorEmail: ""
        property string headAuthorName: ""
        property bool identityMissing: false
        property bool identityRead: true
        property bool identityUnread: false
        property string signingFormat: ""
        property bool signsCommits: false
        property bool stagingUnseen: false
        property var said: []
        property var paths: []
        function beginPaths() {
            tab.paths = []
        }
        function addPath(path) {
            tab.paths.push(path)
        }
        function stagePath(path) {
            tab.said.push("stage " + path)
        }
        function unstagePath(path) {
            tab.said.push("unstage " + path)
        }
        function stagePaths() {
            tab.said.push("stage " + tab.paths.join(" "))
        }
        function unstagePaths() {
            tab.said.push("unstage " + tab.paths.join(" "))
        }
        function stageAll() {
            tab.said.push("stage all")
        }
        function unstageAll() {
            tab.said.push("unstage all")
        }
        function stageConflicted() {
            tab.said.push("mark all resolved")
        }
    }
    /// The tree: a merge stopped on one conflict.
    readonly property QtObject tree: QtObject {
        id: tree
        property string headCalled: "main"
        property string headOid: "a1a1a1a1"
        property bool detached: false
        property bool opMerging: true
        property bool opStanding: false
        property bool opStepping: false
        property bool opEditing: false
        property string opCommand: ""
        property string opSubject: ""
        property string opBody: ""
        property int conflictCount: 1
        property int stagedCount: 1
        property int eolStagedCount: 0
        property var notCopied: []
        property var unstageStuck: []
        property bool conflictsStuck: false
        property string mergeTool: "meld"
        property string sideOurs: "main"
        property string sideTheirs: "side"
    }

    WipPane {
        id: wipPane
        anchors.fill: parent
        repoTab: tab
        worktree: tree
        unstagedModel: unstaged
        conflictsModel: conflicts
        stagedModel: staged
    }

    SignalSpy {
        id: menuAsked
        target: wipPane
        signalName: "fileMenuRequested"
    }

    TestCase {
        id: testCase
        name: "WipChoice"
        when: windowShown

        function fileRow(bucket, path) {
            return { "name": path, "full": path, "oid_hex": "", "change": bucket === "conflicts" ? "U" : "M",
                     "bucket": bucket, "orig_path": "", "orig_name": "", "is_head": false, "has_remote": false,
                     "only_remote": false, "has_pr": false, "depth": 0, "folder": false, "eol_mark": false,
                     "counts": { "ahead": 0, "behind": 0, "level": true }, "graph_eye": "",
                     "wont_open": "" }
        }
        /// Every bucket's model says the whole tree's count, as each `NavSectionModel` does.
        function recount() {
            const total = conflicts.count + unstaged.count + staged.count
            conflicts.total = total
            unstaged.total = total
            staged.total = total
        }
        function init() {
            mouseMove(root, root.width - 1, root.height - 1)
            conflicts.clear()
            unstaged.clear()
            staged.clear()
            conflicts.append(testCase.fileRow("conflicts", "clash.txt"))
            for (const path of ["a.txt", "b.txt", "c.txt"])
                unstaged.append(testCase.fileRow("unstaged", path))
            staged.append(testCase.fileRow("staged", "s.txt"))
            testCase.recount()
            tab.busyOp = ""
            tab.said = []
            wipPane.clearChoice()
            menuAsked.clear()
            root.searches = 0
        }

        /// A click on a file row's name, as a hand makes it — on the row as its list has built it, which a list does
        /// a layout after its model moves.
        function press(path, modifiers) {
            tryVerify(() => wipPane.rowFor(path) !== null, undefined, path + " has a row")
            const row = wipPane.rowFor(path)
            mouseClick(row, Theme.spaceLg * 3, row.height / 2, Qt.LeftButton, modifiers)
        }
        function chosen() {
            return Object.keys(wipPane.chosenKeys).sort()
        }
        /// The rows a menu was asked for on, in order, keyed as the pane keys them.
        function menus() {
            const out = []
            for (let i = 0; i < menuAsked.count; i++)
                out.push(GitFacts.fileKey(menuAsked.signalArguments[i][0], menuAsked.signalArguments[i][1]))
            return out
        }

        // ---- a row's `+` over a choice reaching a conflict the merge tool is holding ----

        /// A conflict, and two files to stage, chosen; then the merge tool takes the queue.
        function chooseOverTheTool() {
            testCase.press("clash.txt", Qt.NoModifier)
            testCase.press("b.txt", Qt.ControlModifier)
            testCase.press("c.txt", Qt.ControlModifier)
            compare(testCase.chosen(), ["conflicts:clash.txt", "unstaged:b.txt", "unstaged:c.txt"])
            tab.busyOp = "mergetool"
            verify(!wipPane.rowFor("clash.txt").stageOpen, "the conflicted row's own mark waits")
        }

        /// The merge tool holds the queue: a `+` pressed on another chosen row leaves the waiting conflict out — the
        /// rows that can go, go, in one git command.
        function test_a_conflict_the_merge_tool_holds_stays_out_of_another_rows_press() {
            testCase.chooseOverTheTool()
            wipPane.rowFor("b.txt").stageClicked("unstaged", "b.txt")
            compare(tab.said, ["stage b.txt c.txt"])
        }

        /// What comes out with the mark under the hand is what its press takes.
        function test_a_conflict_the_merge_tool_holds_puts_no_mark_out_with_another_rows() {
            testCase.chooseOverTheTool()
            wipPane.rowFor("b.txt").stageHovered("unstaged", "b.txt", true)
            verify(wipPane.rowFor("c.txt").stagePeer, "the other chosen file comes out with it")
            verify(!wipPane.rowFor("clash.txt").stagePeer, "the waiting conflict does not")
        }

        /// With no tool open the same choice goes whole: a conflict's `+` is `git add` too.
        function test_with_no_tool_open_the_conflict_goes_with_the_press() {
            testCase.press("clash.txt", Qt.NoModifier)
            testCase.press("b.txt", Qt.ControlModifier)
            const b = wipPane.rowFor("b.txt")
            b.stageHovered("unstaged", "b.txt", true)
            verify(wipPane.rowFor("clash.txt").stagePeer)
            b.stageClicked("unstaged", "b.txt")
            compare(tab.said, ["stage clash.txt b.txt"])
        }

        /// `Stage all` is `git add --all` — everything, the conflicts included — and stays live while the tool holds
        /// the queue; only the conflicts' heading gives its button's seat to the wait.
        function test_stage_all_stays_while_the_tool_holds() {
            tab.busyOp = "mergetool"
            verify(!wipPane.moveBucket("conflicts"), "`Mark all resolved` waits")
            verify(wipPane.moveBucket("unstaged"), "`Stage all` takes a press")
            compare(tab.said, ["stage all"])
        }

        // ---- the menu key over a choice whose last pressed row has gone ----

        function test_the_menu_key_opens_on_the_last_pressed_row() {
            testCase.press("a.txt", Qt.NoModifier)
            testCase.press("c.txt", Qt.ControlModifier)
            keyClick(Qt.Key_Menu)
            compare(testCase.menus(), ["unstaged:c.txt"])
        }

        /// The row last pressed leaves the lists with the rest of the choice still there (a file deleted elsewhere,
        /// read in by the next status): the menu opens on the first chosen row left.
        function test_the_menu_key_opens_on_the_first_chosen_row_left_when_the_last_pressed_one_has_gone() {
            testCase.press("a.txt", Qt.NoModifier)
            testCase.press("c.txt", Qt.ControlModifier)
            unstaged.remove(2)
            testCase.recount()
            keyClick(Qt.Key_Menu)
            compare(testCase.menus(), ["unstaged:a.txt"])
        }

        function test_the_menu_key_opens_nothing_when_every_chosen_row_has_gone() {
            testCase.press("a.txt", Qt.NoModifier)
            testCase.press("c.txt", Qt.ControlModifier)
            unstaged.remove(2)
            unstaged.remove(0)
            testCase.recount()
            keyClick(Qt.Key_Menu)
            compare(testCase.menus(), [])
        }

        // ---- what a click asks of the lists ----

        /// A plain click, a Ctrl one and the choice following a step of the arrows (`chooseOnly`) know their file
        /// already: none of them asks a list where a file stands.
        function test_only_a_shift_click_asks_where_files_stand() {
            testCase.press("a.txt", Qt.NoModifier)
            testCase.press("c.txt", Qt.ControlModifier)
            wipPane.chooseOnly("unstaged", "b.txt")
            compare(testCase.chosen(), ["unstaged:b.txt"])
            compare(root.searches, 0)
            testCase.press("s.txt", Qt.ShiftModifier)
            compare(testCase.chosen(), ["staged:s.txt", "unstaged:b.txt", "unstaged:c.txt"])
            verify(root.searches > 0)
        }

        /// The reach sets off from the last pressed file where it stands now, not from the place it stood at the press:
        /// a row arriving above it moves it down a place.
        function test_a_shift_click_reaches_from_the_last_pressed_file_where_it_stands_now() {
            testCase.press("b.txt", Qt.NoModifier)
            unstaged.insert(0, testCase.fileRow("unstaged", "new.txt"))
            testCase.recount()
            testCase.press("c.txt", Qt.ShiftModifier)
            compare(testCase.chosen(), ["unstaged:b.txt", "unstaged:c.txt"])
        }

        /// That file gone from the lists, a Shift-click chooses its own row alone.
        function test_a_shift_click_with_the_last_pressed_file_gone_chooses_its_own_row() {
            testCase.press("a.txt", Qt.NoModifier)
            unstaged.remove(0)
            testCase.recount()
            testCase.press("c.txt", Qt.ShiftModifier)
            compare(testCase.chosen(), ["unstaged:c.txt"])
        }
    }
}
