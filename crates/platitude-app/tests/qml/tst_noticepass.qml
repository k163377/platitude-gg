import QtQuick
import QtQuick.Layouts
import QtTest
import platitude.ui

// One report takes another's place on a standing bar (`NoticeBar.wear`): the one that stood goes up as the next comes
// down in front of it, and the rows under the bar stay where they are on the screen but by what scrolling cannot make
// up (`RowsStill`). Laid out as the page's middle is (`RepoPage.centreColumn`).
Item {
    id: root
    width: 600
    height: 400

    readonly property var pull: ({ "label": "Pulling failed", "detail": "See the log", "tone": "danger" })
    readonly property var push: ({ "label": "Pushing failed", "detail": "See the log", "tone": "danger" })
    readonly property var long: ({ "label": "Pushing failed", "detail": "word ".repeat(80), "tone": "danger" })
    property int read: 0

    ColumnLayout {
        anchors.fill: parent
        spacing: 0
        NoticeBar {
            id: bar
            Layout.fillWidth: true
            onAcknowledged: root.read++
        }
        Item {
            id: pane
            Layout.fillWidth: true
            Layout.fillHeight: true
            ListView {
                id: list
                anchors.fill: parent
                model: 100
                delegate: Item {
                    width: list.width
                    height: 20
                }
                function clampY(y) {
                    return Math.max(list.originY, Math.min(y, Math.max(list.originY, list.originY + list.contentHeight
                                                                                     - list.height)))
                }
            }
        }
    }
    readonly property RowsStill rowsStill: RowsStill {
        view: list
        bar: bar
    }

    TestCase {
        id: paths
        name: "NoticePass"
        when: windowShown

        /// Where the first row stands on the screen at each frame drawn while `seen` is set: what a reader sees move.
        property var seen: null
        readonly property Connections frameWatch: Connections {
            target: paths.seen !== null ? root.Window.window : null
            function onAfterAnimating() {
                paths.seen.push(paths.rowsAt())
            }
        }
        /// The bar at rest and drawn there: its height is given it by the polish after its travel's last step.
        function rested() {
            return (bar.settled || bar.shut) && bar.height === bar.openHeight && !root.rowsStill.following
        }
        function rowsAt() {
            return list.mapToItem(root, 0, list.originY - list.contentY).y
        }
        /// The lowest and the highest the rows stood, from here to when `bar` has settled.
        function span(act) {
            paths.seen = [paths.rowsAt()]
            act()
            tryVerify(() => paths.rested(), undefined, "the bar came to rest")
            const seen = paths.seen
            paths.seen = null
            return [Math.min(...seen), Math.max(...seen)]
        }

        function init() {
            bar.open = false
            tryVerify(() => paths.rested())
            list.model = 100
            list.contentY = 0
            root.read = 0
            stand(root.push)
        }
        function stand(notice) {
            bar.wear(notice, 0)
            bar.open = true
            tryVerify(() => paths.rested() && list.height === root.height - bar.height)
        }

        /// The sheet that stood is seen going up, the next coming down in front of it, word for word alike or not.
        function test_the_one_that_stood_goes_up_as_the_next_comes_down() {
            bar.wear(root.push, 1)
            verify(bar.trading && !bar.settled)
            const going = bar.children.find(child => child.item && child.item.behind === 0)
            const coming = bar.children.find(child => child.item && child.item.behind === 1)
            verify(bar.children.indexOf(coming) > bar.children.indexOf(going), "in front")
            tryVerify(() => bar.traded > 0.2 && bar.trading)
            verify(going.y < 0 && coming.y < 0, "the one up and off, the other not down yet")
            tryVerify(() => bar.settled)
            verify(!going.visible && coming.y === 0)
        }

        function test_reports_of_one_height_move_no_row() {
            const at = paths.rowsAt()
            compare(paths.span(() => bar.wear(root.pull, 1)), [at, at])
        }

        /// A long history is scrolled by what the bar pushes, so its rows stay; back at the first height it stands
        /// where it did.
        function test_a_taller_one_over_a_long_history_moves_no_row() {
            const first = bar.height
            const at = paths.rowsAt()
            compare(paths.span(() => bar.wear(root.long, 1)), [at, at], "the taller one")
            verify(bar.height > first + 10)
            compare(list.contentY, bar.height - first)
            compare(paths.span(() => bar.wear(root.push, 0)), [at, at], "and back")
            compare(list.contentY, 0)
        }

        /// A history that fits the view has nowhere to scroll: it goes the difference, straight there.
        function test_a_short_history_moves_by_the_difference_alone() {
            list.model = 3
            const first = bar.height
            tryVerify(() => list.contentHeight === 60)
            const at = paths.rowsAt()
            const taller = paths.span(() => bar.wear(root.long, 1))
            compare(taller, [at, at + bar.height - first])
            compare(paths.rowsAt(), at + bar.height - first)
            compare(paths.span(() => bar.wear(root.push, 0)), [at, at + taller[1] - at])
            compare(paths.rowsAt(), at)
        }

        /// At its first row under a bar that gets shorter there is nothing above to bring in: the rows go up with it,
        /// and come back down to the same place with the taller one.
        function test_a_shorter_one_at_the_top_takes_the_rows_up_and_back() {
            bar.wear(root.long, 0)
            tryVerify(() => paths.rested())
            bar.open = false
            tryVerify(() => paths.rested())
            list.contentY = 0
            stand(root.long)
            const at = paths.rowsAt()
            bar.wear(root.push, 1)
            tryVerify(() => paths.rested())
            compare(paths.rowsAt(), bar.height)
            bar.wear(root.long, 0)
            tryVerify(() => paths.rested())
            compare([paths.rowsAt(), list.contentY], [at, 0])
        }

        /// What was scrolled for the bar's sake is given back as it goes up: the rows end where they stood before it.
        function test_the_rows_end_where_they_stood_before_the_first_report() {
            list.contentY = 400
            bar.wear(root.long, 1)
            tryVerify(() => paths.rested())
            verify(list.contentY > 410)
            bar.open = false
            tryVerify(() => paths.rested())
            compare(list.contentY, 400)
        }

        /// A view on the move as the bar goes up is left to it, and what it was scrolled by stays with it: the next
        /// report's comings and goings move no row for it.
        function test_what_a_moving_view_kept_is_not_given_back_to_the_next_bar() {
            list.contentY = 400
            bar.wear(root.long, 1)
            tryVerify(() => paths.rested())
            root.rowsStill.resting = false
            bar.open = false
            tryVerify(() => paths.rested())
            root.rowsStill.resting = true
            const kept = list.contentY
            verify(kept > 410)
            stand(root.push)
            bar.open = false
            tryVerify(() => paths.rested())
            compare(list.contentY, kept)
        }

        /// A press made before the next one stands does not read it: a double click's second, one meant for the report
        /// it came in over.
        function test_a_press_while_they_trade_places_reads_nothing() {
            bar.wear(root.pull, 1)
            bar.dismiss()
            compare(root.read, 0)
            tryVerify(() => bar.settled)
            bar.dismiss()
            compare(root.read, 1)
        }

        /// Nothing is sent off a bar that is out of sight: it comes down with the newest words on.
        function test_a_bar_not_down_yet_comes_down_with_the_newest() {
            bar.open = false
            tryVerify(() => paths.rested())
            bar.wear(root.push, 0)
            bar.open = true
            bar.wear(root.pull, 1)
            verify(!bar.trading)
            tryVerify(() => bar.settled)
            compare([bar.label, bar.behind], ["Pulling failed", 1])
        }
    }
}
