import QtQuick
import QtQuick.Window
import QtTest
import platitude.ui

// The command log keeps its end in view while the reader has not scrolled away (`CommandsPane`): the words git says
// under a failed row come in after the row itself, and they are what the failure's notice sends the reader for. And a
// notice's link brings the row of its own failure on screen, whatever came in after it (`goToSent`).
Item {
    id: root
    width: 800
    height: 280

    readonly property string words: "fatal: no such repository\nfatal: Could not read from remote repository.\n\n"
                                    + "Please make sure you have the correct access rights\nand the repository exists."

    readonly property QtObject page: QtObject {
        id: page
        property var pageCommands: null
        property bool commandsWrong: false
        property bool commandsOpen: true
        property bool commandsLit: false
        function toggleCommands() {
        }
    }
    ListModel {
        id: log
        property bool backgroundReads: false
        property int selectionRevision: 0
        property int sentRow: -1
        signal failure()
        function setZoneMinutes(minutes) {
        }
        function selectionText() {
            return ""
        }
    }
    CommandsPane {
        id: pane
        anchors.fill: parent
        commandsModel: log
        curPage: page
    }
    // A panel the link itself raises (`RepoPage.raiseCommands`): built with the reader already on their way.
    Component {
        id: sentPane
        CommandsPane {
            anchors.fill: parent
            commandsModel: log
            curPage: page
            attention: true
        }
    }

    /// The first thing under `item` that has a property called `name`.
    function holding(item, name) {
        for (const child of item.children) {
            if (child[name] !== undefined)
                return child
            const under = root.holding(child, name)
            if (under !== null)
                return under
        }
        return null
    }

    TestCase {
        id: paths
        name: "CommandsTail"
        when: windowShown

        function runs(args) {
            log.append({ "clock": "00:00:00", "args": args, "full": args, "status": "running", "result": "",
                         "duration": "", "output": "", "sel": {} })
        }
        function ends(failed) {
            const at = log.count - 1
            log.set(at, { "status": failed ? "failed" : "ok", "result": failed ? "exit 1" : "", "duration": "5 ms",
                          "output": failed ? root.words : "" })
            if (failed)
                log.failure()
        }
        /// Whether the newest row stands in view to its foot. Off the row itself: the list's own end is the rows' as
        /// it last laid them out.
        function newestShows() {
            const list = root.holding(pane, "follow")
            const row = list.itemAtIndex(list.count - 1)
            return row !== null && row.y + row.height <= list.contentY + list.height
        }

        /// Seven failures, git's words under each: more than the panel shows at once.
        function fillLog() {
            log.clear()
            log.sentRow = -1
            pane.attention = false
            for (let i = 0; i < 7; i++) {
                runs("push --porcelain " + i)
                ends(true)
            }
            tryVerify(() => paths.newestShows(), undefined, "the log stands at its end")
        }
        function test_a_link_brings_its_own_row_on_screen_data() {
            return [{ tag: "first", row: 0 }, { tag: "middle", row: 3 }, { tag: "newest", row: 6 }]
        }
        function test_a_link_brings_its_own_row_on_screen(data) {
            fillLog()
            log.sentRow = data.row
            pane.attention = true
            verify(pane.goToSent())
            tryVerify(() => pane.sentRowShows(), undefined, "in the panel already up")
            // A failure after it is news of its own, and takes the reader on; one that went through does not.
            runs("status")
            ends(false)
            verify(pane.sentRowShows() || data.row === 6, "a row that came in leaves it where it is")
            pane.attention = false

            const raised = createTemporaryObject(sentPane, root)
            tryVerify(() => raised.sentRowShows(), undefined, "and in one the link raised")
        }
        /// With no row to go to — cleared, or fallen off the end — the panel says where the reader is as a whole.
        function test_a_link_with_no_row_leaves_the_log_at_its_end() {
            fillLog()
            pane.attention = true
            verify(!pane.goToSent())
            compare(pane.sentRow, -1)
            verify(paths.newestShows())
        }

        function test_each_failure_ends_with_its_words_in_view() {
            log.clear()
            pane.attention = false
            runs("fetch --prune --all")
            ends(true)
            runs("push --porcelain")
            ends(true)
            for (let i = 0; i < 4; i++) {
                tryVerify(() => paths.newestShows(), undefined, "the rows before failure " + i)
                runs("symbolic-ref -q HEAD")
                ends(false)
                runs("pull --ff-only")
                // Laid out as it runs, so git's words come in under a row the list holds already.
                waitForPolish(root.Window.window)
                ends(true)
                tryVerify(() => paths.newestShows(), undefined, "failure " + i)
            }
        }
    }
}
