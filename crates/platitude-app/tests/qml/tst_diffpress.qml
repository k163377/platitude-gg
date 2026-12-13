import QtQuick
import QtTest
import platitude.ui

// What lights under a hand in the diff (`DiffRowDelegate.pressLit`): what a press takes, only while the hand is on that
// press — a heading's two words light their whole hunk, a line's mark its one line (side by side, its column). A hand
// on the heading or the line elsewhere is reading, and lights nothing. The wash lies under the mark, whose ink stays as
// it is. Which point is on a press is the row's (`overPress`); the pane asks it and hands the answer back to every row
// (`DiffPane.hoverPress`). Read off the grabbed rows: a wash drawn nowhere passes a test of the property that drives it.
Item {
    id: root
    width: 600
    height: Theme.rowHeight * 3

    LineRuler {
        id: ruler
        textFormat: TextEdit.RichText
    }
    component DiffRow: DiffRowDelegate {
        old_no: -1
        new_no: -1
        text: ""
        index: 0
        rowsGen: 1
        emph: []
        marks: ({ own: { fence: false, noNewline: false, side: "", found: [], foundNow: [] },
                  pair: { fence: false, noNewline: false, side: "", found: [], foundNow: [] } })
        sel: undefined
        hunk: 0
        line: -1
        pair_kind: ""
        pair_text: ""
        pair_emph: []
        pair_line: -1
        pair_sel: undefined
        rowWidth: root.width
        codeX: 0
        charW: 8
        ruler: ruler
        seatW: Theme.iconMd + Theme.spaceXs
        partial: true
        staged: false
        busy: false
        discardUnrecorded: false
        numberW: 24
        sidesTold: false
        oursColor: "red"
        theirsColor: "blue"
        hoverHunk: -1
        hoverLine: -1
        hoverPress: false
        split: false
        halfW: root.width / 2
    }
    DiffRow {
        id: heading
        kind: "hunk"
        text: "@@ -1,3 +1,4 @@"
    }
    DiffRow {
        id: added
        y: Theme.rowHeight
        kind: "add"
        new_no: 2
        text: "added"
        line: 1
    }
    /// Side by side: the removed line left, the added one right.
    DiffRow {
        id: paired
        y: Theme.rowHeight * 2
        split: true
        kind: "del"
        old_no: 3
        text: "gone"
        line: 2
        pair_kind: "add"
        new_no: 3
        pair_text: "come"
        pair_line: 3
    }

    TestCase {
        name: "DiffPress"
        when: windowShown

        readonly property var rows: [heading, added, paired]

        function init() {
            for (const row of rows) {
                row.hoverHunk = -1
                row.hoverLine = -1
                row.hoverPress = false
                row.busy = false
            }
        }
        function aim(line, press) {
            for (const row of rows) {
                row.hoverHunk = 0
                row.hoverLine = line
                row.hoverPress = press
            }
        }
        /// The middle of a mark in a column starting at `left`: it stands after that column's first number.
        function markAt(row, left) {
            return Qt.point(left + Theme.spaceXs + row.numberW + Theme.borderWidth + Theme.iconMd / 2,
                            Theme.rowHeight / 2)
        }
        /// Where the right column of a split row starts.
        function rightLeft() {
            return paired.halfW + Theme.borderWidth
        }
        /// How bright the ground is at `x` in `row`, above the line's words.
        function groundAt(row, x) {
            const c = grabImage(row).pixel(x, 2)
            return c.r + c.g + c.b
        }
        /// The brightest pixel inside the mark at `at` — the ink of the `+`.
        function inkAt(row, at) {
            const shot = grabImage(row)
            let best = 0
            for (let x = at.x - Theme.iconMd / 2; x < at.x + Theme.iconMd / 2; x++) {
                for (let y = at.y - Theme.iconMd / 2; y < at.y + Theme.iconMd / 2; y++) {
                    const c = shot.pixel(x, y)
                    best = Math.max(best, c.r + c.g + c.b)
                }
            }
            return best
        }

        function test_heading_press_is_its_two_words() {
            const discard = heading.discardButton
            verify(discard !== null)
            const onDiscard = discard.mapToItem(heading, discard.width / 2, discard.height / 2)
            verify(heading.overPress(onDiscard), "Discard hunk")
            // The stage word stands one `spaceXs` after the discard.
            const right = discard.mapToItem(heading, discard.width, discard.height / 2)
            verify(heading.overPress(Qt.point(right.x + Theme.spaceXs + 4, right.y)), "Stage hunk")
            verify(!heading.overPress(Qt.point(right.x + Theme.spaceXs / 2, right.y)), "the gap between the words")
            verify(!heading.overPress(Qt.point(20, Theme.rowHeight / 2)), "git's @@ line")
        }
        function test_line_press_is_its_mark() {
            verify(added.overPress(markAt(added, 0)), "the mark")
            verify(!added.overPress(Qt.point(200, Theme.rowHeight / 2)), "the code")
            verify(!added.overPress(Qt.point(2, Theme.rowHeight / 2)), "the old number's column")
        }
        function test_split_press_is_each_column_mark() {
            verify(paired.overPress(markAt(paired, 0)), "the left mark")
            verify(paired.overPress(markAt(paired, rightLeft())), "the right mark")
            verify(!paired.overPress(Qt.point(200, Theme.rowHeight / 2)), "the left code")
            verify(!paired.overPress(Qt.point(rightLeft() + 200, Theme.rowHeight / 2)), "the right code")
        }
        function test_heading_without_its_words_lights_nothing() {
            const rest = [groundAt(heading, 200), groundAt(added, 400)]
            aim(-1, false)
            compare(groundAt(heading, 200), rest[0], "the heading")
            compare(groundAt(added, 400), rest[1], "a line of the hunk")
        }
        function test_heading_words_light_the_hunk() {
            const rest = [groundAt(heading, 200), groundAt(added, 400), groundAt(paired, 200),
                          groundAt(paired, rightLeft() + 200)]
            aim(-1, true)
            verify(groundAt(heading, 200) > rest[0], "the heading")
            verify(groundAt(added, 400) > rest[1], "a line of the hunk")
            verify(groundAt(paired, 200) > rest[2], "a split row's left column")
            verify(groundAt(paired, rightLeft() + 200) > rest[3], "a split row's right column")
        }
        function test_line_without_its_mark_lights_nothing() {
            const rest = groundAt(added, 400)
            aim(1, false)
            verify(added.markShown(0), "the mark is out")
            compare(groundAt(added, 400), rest)
        }
        function test_line_mark_lights_the_line_under_its_ink() {
            const rest = groundAt(added, 400)
            const heading_rest = groundAt(heading, 200)
            aim(1, false)
            const ink = inkAt(added, markAt(added, 0))
            aim(1, true)
            verify(groundAt(added, 400) > rest, "the line")
            compare(groundAt(heading, 200), heading_rest, "not the hunk")
            compare(inkAt(added, markAt(added, 0)), ink, "the mark's ink over the wash")
        }
        function test_split_mark_lights_its_column() {
            const left = groundAt(paired, 200)
            const right = groundAt(paired, rightLeft() + 200)
            aim(3, true)
            verify(groundAt(paired, rightLeft() + 200) > right, "the right column")
            compare(groundAt(paired, 200), left, "not the left")
            aim(2, true)
            verify(groundAt(paired, 200) > left, "the left column")
            compare(groundAt(paired, rightLeft() + 200), right, "not the right")
        }
        function test_nothing_lights_while_a_write_runs() {
            const rest = [groundAt(added, 400), groundAt(heading, 200)]
            for (const row of rows)
                row.busy = true
            aim(1, true)
            compare(groundAt(added, 400), rest[0])
            aim(-1, true)
            compare(groundAt(heading, 200), rest[1])
        }
    }
}
