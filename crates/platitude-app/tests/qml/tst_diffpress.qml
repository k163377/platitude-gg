import QtQuick
import QtTest
import platitude.ui
import "painted.js" as Painted

// What wakes and lights under a hand in the diff. A hand anywhere in a hunk — its heading, a line, an empty seat across
// from a line — wakes the heading's two words into their colours (`DiffRowDelegate.wordsAwake`). What a press takes
// lights only while the hand is on that press (`pressLit`): a heading's two words light their hunk's body (its lines
// and empty seats) and not the heading, a line's mark its one line (side by side, its column); a hand elsewhere is
// reading, and lights nothing. The wash lies under the mark, whose ink stays as it is. Which point is on a press is the
// row's (`overPress`); the pane asks it and hands the answer back to every row (`DiffPane.hoverPress`). Read off the
// grabbed rows and the painted words: a wash or a colour drawn nowhere passes a test of the property that drives it.
Item {
    id: root
    /// What the tools say where the file goes whole (`Words.wholeOnlyTip`).
    readonly property string why: "Whole file only · type changed"
    /// What they say while a write holds them (`Words.otherCommandRunning`).
    readonly property string waiting: "Wait for the running command"
    width: 600
    height: Theme.rowHeight * 4

    LineRuler {
        id: lineRuler
        textFormat: TextEdit.RichText
    }
    component DiffRow: DiffRowDelegate {
        old_no: -1
        new_no: -1
        text: ""
        index: 0
        rowsGen: 1
        emph: []
        marks: ({ own: { fence: false, noNewline: false, side: "", found: [], foundNow: [], opens: "", over: -1,
                         ruled: false, plus: "", minus: "" },
                  pair: { fence: false, noNewline: false, side: "", found: [], foundNow: [], opens: "", over: -1,
                          ruled: false, plus: "", minus: "" } })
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
        ruler: lineRuler
        seatW: Theme.iconMd + Theme.spaceXs
        partial: true
        refusedWhy: ""
        staged: false
        busy: false
        discardUnrecorded: false
        numberW: 24
        // The line numbers' frame as `DiffTextMetrics` lays it for these numbers; no row here opens a gap.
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
        marks: ({ own: { fence: false, noNewline: false, side: "", found: [], foundNow: [], opens: "", over: 0,
                         ruled: false, plus: "+1", minus: "-0" },
                  pair: null })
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
    /// Side by side, a removed line with an empty seat across from it.
    DiffRow {
        id: alone
        y: Theme.rowHeight * 3
        split: true
        kind: "del"
        old_no: 5
        text: "lone"
        line: 4
    }

    SignalSpy {
        id: lineStaged
        target: added
        signalName: "lineStageRequested"
    }
    SignalSpy {
        id: hunkStaged
        target: heading
        signalName: "stageHunkRequested"
    }

    TestCase {
        name: "DiffPress"
        when: windowShown

        readonly property var rows: [heading, added, paired, alone]

        function init() {
            heading.hunk = 0
            for (const row of rows) {
                row.hoverHunk = -1
                row.hoverLine = -1
                row.hoverPress = false
                row.busy = false
                row.refusedWhy = ""
                row.discardUnrecorded = false
            }
        }
        /// How far the reddest pixel of `button` in `row` stands red over its green and blue — the discard's hold mark
        /// in `danger` (`discardUnrecorded`).
        function reddestIn(row, button) {
            const shot = grabImage(row)
            const at = button.mapToItem(row, 0, 0)
            let most = 0
            for (let x = Math.max(0, Math.floor(at.x)); x < Math.min(row.width, at.x + button.width); x++) {
                for (let y = Math.max(0, Math.floor(at.y)); y < Math.min(row.height, at.y + button.height); y++) {
                    const c = shot.pixel(x, y)
                    most = Math.max(most, c.r - Math.max(c.g, c.b))
                }
            }
            return most
        }
        function aim(line, press) {
            handAt(0, line, press)
        }
        /// What the pane hands every row (`DiffPane.showLineTools`).
        function handAt(hunk, line, press) {
            for (const row of rows) {
                row.hoverHunk = hunk
                row.hoverLine = line
                row.hoverPress = press
            }
        }
        /// Whether the heading's two words wear their own colours rather than the resting grey.
        function awake() {
            const discard = Painted.shownInkOf(heading, "Discard hunk")
            const stage = Painted.shownInkOf(heading, "Stage hunk")
            verify(discard !== undefined && stage !== undefined, "both words are painted")
            const grey = [discard, stage].filter(ink => Qt.colorEqual(ink, Theme.textSecondary)).length
            if (grey === 1)
                fail("one word awake, the other asleep")
            if (grey === 0) {
                verify(Qt.colorEqual(discard, Theme.textPrimary), "Discard hunk in its own ink")
                verify(Qt.colorEqual(stage, Theme.plusFg), "Stage hunk in the + colour")
            }
            return grey === 0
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

        function test_words_wake_anywhere_in_their_hunk() {
            verify(!awake(), "at rest")
            aim(-1, false)
            verify(awake(), "on the heading")
            aim(1, false)
            verify(awake(), "on a line of the hunk")
            const seat = alone.pointedAt(rightLeft() + 100)
            compare(seat, [0, -1], "an empty seat names its hunk and no line")
            handAt(seat[0], seat[1], false)
            verify(awake(), "on an empty seat of the hunk")
            verify(!alone.markShown(0), "the seat's row keeps its line's mark in")
            handAt(1, 0, false)
            verify(!awake(), "on another hunk")
            handAt(-1, -1, false)
            verify(!awake(), "on no hunk")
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
            verify(!heading.overPress(Qt.point(2 * (Theme.spaceXs + heading.numberW) + heading.seatW + 8,
                                                Theme.rowHeight / 2)), "the heading's count")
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
            const rest = [groundAt(added, 400), groundAt(alone, rightLeft() + 200)]
            aim(-1, false)
            compare(groundAt(added, 400), rest[0], "a line of the hunk")
            compare(groundAt(alone, rightLeft() + 200), rest[1], "an empty seat of the hunk")
        }
        function test_heading_words_light_the_hunk_body() {
            const rest = [groundAt(heading, 200), groundAt(added, 400), groundAt(paired, 200),
                          groundAt(paired, rightLeft() + 200), groundAt(alone, rightLeft() + 200)]
            aim(-1, true)
            compare(groundAt(heading, 200), rest[0], "not the heading")
            verify(groundAt(added, 400) > rest[1], "a line of the hunk")
            verify(groundAt(paired, 200) > rest[2], "a split row's left column")
            verify(groundAt(paired, rightLeft() + 200) > rest[3], "a split row's right column")
            verify(groundAt(alone, rightLeft() + 200) > rest[4], "an empty seat across from a line")
        }
        function test_line_without_its_mark_lights_nothing() {
            const rest = groundAt(added, 400)
            aim(1, false)
            verify(added.markShown(0), "the mark is out")
            compare(groundAt(added, 400), rest)
        }
        function test_line_mark_lights_the_line_under_its_ink() {
            const rest = groundAt(added, 400)
            const other_rest = groundAt(alone, 200)
            aim(1, false)
            const ink = inkAt(added, markAt(added, 0))
            aim(1, true)
            verify(groundAt(added, 400) > rest, "the line")
            compare(groundAt(alone, 200), other_rest, "not the hunk's other lines")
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
            const rest = groundAt(added, 400)
            for (const row of rows)
                row.busy = true
            aim(1, true)
            compare(groundAt(added, 400), rest, "under the line's mark")
            aim(-1, true)
            compare(groundAt(added, 400), rest, "under the heading's words")
        }
        /// A file offered whole (`DiffPane.partsRefusedWhy`): the two words and the mark stand where they would, greyed,
        /// saying why in their tip, and a hand on them lights nothing.
        function test_refused_tools_stand_grey_and_light_nothing() {
            aim(1, false)
            const ink = inkAt(added, markAt(added, 0))
            const rest = groundAt(added, 400)
            for (const row of rows)
                row.refusedWhy = root.why
            aim(1, false)
            verify(added.markShown(0), "the mark still comes out under the hand")
            verify(inkAt(added, markAt(added, 0)) < ink, "in the grey, not the + colour")
            for (const word of ["Discard hunk", "Stage hunk"]) {
                const shown = Painted.shownInkOf(heading, word)
                verify(shown !== undefined, word + " is painted")
                verify(Qt.colorEqual(shown, Theme.textMuted), word + " in textMuted")
            }
            verify(!heading.discardButton.enabled, "Discard hunk takes no press")
            compare(heading.discardButton.tip, root.why, "and says why under the hand")
            aim(1, true)
            compare(groundAt(added, 400), rest, "under the line's mark")
            aim(-1, true)
            compare(groundAt(added, 400), rest, "under the heading's words")
        }
        /// The first part under `item`, its own included, that `wanted` answers for.
        function partOf(item, wanted) {
            if (wanted(item))
                return item
            for (let i = 0; i < item.children.length; i++) {
                const found = partOf(item.children[i], wanted)
                if (found !== null)
                    return found
            }
            return null
        }
        /// While a write runs, the two words and the mark stand grey and say why under the hand, as every tool a write
        /// holds does (§無効): the file's own reason where it has one — waiting would not help —, else the wait. The
        /// mark takes the hand meanwhile, so a hand arriving on it during the write raises its tip.
        function test_tools_a_write_holds_say_why() {
            aim(1, false)
            const at = markAt(added, 0)
            const ink = inkAt(added, at)
            for (const row of rows)
                row.busy = true
            verify(inkAt(added, at) < ink, "the mark in the grey, not the + colour")
            mouseMove(added, at.x, at.y)
            const mark = partOf(added, part => part.stageTip !== undefined)
            verify(mark !== null, "the line's mark")
            tryVerify(() => mark.stageTip.asked, undefined, "a hand arriving on the mark during the write")
            compare(mark.stageTip.words, root.waiting, "the mark says it waits")
            const stageHunk = partOf(heading, part => part.words === "Stage hunk" && part.tip !== undefined)
            verify(stageHunk !== null, "Stage hunk")
            compare(heading.discardButton.tip, root.waiting, "Discard hunk")
            compare(stageHunk.tip, root.waiting, "Stage hunk")
            for (const row of rows)
                row.refusedWhy = root.why
            compare(mark.stageTip.words, root.why, "the file's reason first: the mark")
            compare(heading.discardButton.tip, root.why, "Discard hunk")
            compare(stageHunk.tip, root.why, "Stage hunk")
            // Off the marks for the cases after: the hover goes with the hand.
            mouseMove(heading, heading.width - 2, 2)
            tryVerify(() => !mark.stageTip.asked)
        }
        /// A hand in the hunk wakes no colour on words that take no press: the discard's hold mark keeps its hue when
        /// off (§無効), so a woken one would light `danger` under the hand.
        function test_refused_words_do_not_wake() {
            heading.discardUnrecorded = true
            aim(-1, false)
            const awakeRed = reddestIn(heading, heading.discardButton)
            handAt(-1, -1, false)
            for (const row of rows)
                row.refusedWhy = root.why
            const restRed = reddestIn(heading, heading.discardButton)
            verify(awakeRed > restRed, "a pressable discard wakes into danger under the hand")
            aim(-1, false)
            compare(reddestIn(heading, heading.discardButton), restRed, "a refused one stays at rest")
            aim(1, false)
            compare(reddestIn(heading, heading.discardButton), restRed, "on a line of its hunk too")
        }
        /// A line's mark that takes no press sends nothing when clicked: the mark keeps hover for its tip, so the
        /// click reaches it, and it alone stands between the click and a part of the file's patch.
        function test_a_mark_that_takes_no_press_sends_none() {
            const at = markAt(added, 0)
            aim(1, false)
            lineStaged.clear()
            mouseClick(added, at.x, at.y)
            compare(lineStaged.count, 1, "a mark that takes a press sends it")
            for (const row of rows)
                row.busy = true
            lineStaged.clear()
            mouseClick(added, at.x, at.y)
            compare(lineStaged.count, 0, "one a write holds sends nothing")
            for (const row of rows) {
                row.busy = false
                row.refusedWhy = root.why
            }
            lineStaged.clear()
            mouseClick(added, at.x, at.y)
            compare(lineStaged.count, 0, "a refused one sends nothing")
        }
        /// The heading's word asks for its own hunk and no other's, once a click, and for none while it stands off —
        /// held by a write, or on a file that goes whole.
        function test_stage_hunk_sends_its_own_hunk() {
            const stageHunk = partOf(heading, part => part.words === "Stage hunk" && part.tip !== undefined)
            verify(stageHunk !== null, "Stage hunk")
            heading.hunk = 2
            handAt(2, -1, true)
            hunkStaged.clear()
            mouseClick(stageHunk)
            compare(hunkStaged.count, 1, "a click sends it")
            compare(hunkStaged.signalArguments[0][0], 2, "naming the heading's hunk")
            heading.busy = true
            mouseClick(stageHunk)
            compare(hunkStaged.count, 1, "held by a write, nothing")
            heading.busy = false
            heading.refusedWhy = root.why
            mouseClick(stageHunk)
            compare(hunkStaged.count, 1, "refused, nothing")
        }
    }
}
