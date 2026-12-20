import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import "chips.js" as Chips

// The card a chip stack unfolds into is as wide as its widest row needs with its words on one line, rows it has not
// built included, no wider than the page — and where the page is short of a row's floor, as wide as that
// (`RefListPopup.recordsWidth`): measured over the rows its page seats as it opens, a list gives a row past the fold
// the width of the short names above it, and that row's measure takes its name's room past nothing — the name stands
// under the counts. The real stack and card, as the graph opens them (`RowHoverHost.openRefList`): 17 branches on one
// commit, 16 short ones and `z-release` last, its measure on its name's line or under it, one leg or two; scrolled to
// the last row, back and down again on rows the list reuses, and measured again with grown counts, as its owner
// seats it again. At a page too narrow for a row — a part's own edge, not a screen's: a commit's chips stand in a page
// far wider — each row is measured in the room it is shown in, the width first (`RefListPopup.layOutRows`), and
// stands as tall as it was counted. A row's floor is its widest character (`RefChip.wordFloorOf`), an emoji's
// included: no line of its words is wider than the room they are laid in.
// Twice the parts' reach each way: at a scale a grabbed picture holds the window's top-left share alone
// (rules-refs/app-ui.md「`grabImage(item)` は窓の絵を item の `x` / `y` で切るだけ」).
Control {
    id: root
    width: 1400
    height: 840
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd

    /// The record the last row draws and its mate, per case.
    property var lastRecord: Chips.chip("branch", "z-release")
    property var lastMate: null
    readonly property var records: {
        const all = []
        for (let i = 0; i < 16; i++)
            all.push(Chips.chip("branch", "fix-" + (100 + i)))
        all.push(root.lastRecord)
        return all
    }
    function matesWith(last) {
        const all = []
        for (let i = 0; i < 16; i++)
            all.push(null)
        all.push(last)
        return all
    }
    function counted(ahead, behind) {
        return { "ahead": ahead, "behind": behind, "level": ahead === 0 && behind === 0 }
    }

    RefChipStack {
        id: stack
        x: 20
        y: 20
        records: root.records
    }
    RefListPopup {
        id: card
        x: 20
        y: 20
    }
    HeadTrack {
        id: track
        y: 360
        counts: root.counted(0, 0)
    }
    PlainTextLabel {
        id: figures
        visible: false
        font.pixelSize: Theme.fontSm
    }
    // The rocket alone, as a chip's name draws it: its ink, to hold a row's rocket to.
    PlainTextLabel {
        id: rocket
        x: 600
        y: 380
        text: "\u{1F680}"
        font.pixelSize: Theme.fontChip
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
    function findAll(item, holds) {
        const found = []
        for (const child of item.children) {
            if (holds(child))
                found.push(child)
            found.push(...root.findAll(child, holds))
        }
        return found
    }
    function box(item) {
        const at = item.mapToItem(root, Qt.point(0, 0))
        return { left: at.x, right: at.x + item.width, top: at.y, bottom: at.y + item.height }
    }
    /// How wide the coloured ink inside `item`'s box is in the picture — an emoji's: a name's letters are grey —, in
    /// the root's units: `within` a box of the root's only (a chip's frame, inside its blue line, which a name's box
    /// reaches past by the face's leading — 2px on Ubuntu), `except` a box of the root's (a measure, orange, whose
    /// line the name's box reaches into).
    function colourIn(picture, item, within, except) {
        const s = root.Window.window.devicePixelRatio
        const at = item.mapToItem(root, Qt.point(0, 0))
        const skip = except ?? { left: 0, right: 0, top: 0, bottom: 0 }
        const top = Math.max(at.y, within.top)
        const bottom = Math.min(at.y + item.height, within.bottom)
        let left = Infinity
        let right = -Infinity
        for (let x = Math.floor(Math.max(at.x, within.left) * s); x < Math.ceil(Math.min(at.x + item.width,
                                                                                        within.right) * s); x++) {
            for (let y = Math.ceil(top * s); y < Math.floor(bottom * s); y++) {
                if (x >= (skip.left - 1) * s && x < (skip.right + 1) * s && y >= (skip.top - 1) * s
                        && y < (skip.bottom + 1) * s)
                    continue
                const r = picture.red(x, y)
                const g = picture.green(x, y)
                const b = picture.blue(x, y)
                if (Math.max(r, g, b) - Math.min(r, g, b) > 70) {
                    left = Math.min(left, x)
                    right = Math.max(right, x + 1)
                }
            }
        }
        return right > left ? (right - left) / s : 0
    }

    TestCase {
        name: "RefListRows"
        when: windowShown

        function cleanup() {
            card.close()
            tryCompare(card, "opened", false)
        }

        /// Opens the card over the stack, as the graph does, with the page `room` wide right of the chip.
        function openCard(room) {
            card.records = stack.records
            card.mates = root.matesWith(root.lastMate)
            card.coverWidth = stack.stackedWidth
            card.chipRoom = room
            card.listRoom = 290
            card.layOutRows()
            card.open()
            tryCompare(card, "opened", true)
        }
        /// The last row, scrolled to.
        function lastRow() {
            card.list.positionViewAtEnd()
            tryVerify(() => card.rowAt(16) !== null && card.rowAt(16).chip.width > 0, undefined, "the last row stands")
            return card.rowAt(16)
        }
        /// The words and the measure on the measure's line, as the row draws them.
        function lineOf(row) {
            const chip = row.chip
            const text = chip.trackOnName ? chip.recName : chip.mate.text
            return { chip: chip, text: text,
                     measure: root.find(chip, item => item.ahead !== undefined && item.visible),
                     words: root.find(chip, item => item.text === text && item.visible && item.wrapMode !== undefined) }
        }
        /// Whether the words on the measure's line stand clear of the measure with room for their widest character —
        /// no line of them laid out wider than their room —, and the measure inside the frame.
        function clear(line) {
            return line.measure !== null && line.words !== null
                && line.words.contentWidth <= line.words.width + 0.5
                && root.box(line.words).right <= root.box(line.measure).left - Theme.spaceSm + 0.5
                && root.box(line.measure).right <= root.box(line.chip).right - Theme.spaceXs + 0.5
        }
        /// The row once laid out (a reused row takes its counts a polish later) holds its words clear of its measure.
        function holdsItsWords(row, what) {
            tryVerify(() => clear(lineOf(row)), undefined, what + ": settles clear")
            const line = lineOf(row)
            verify(line.words.contentWidth <= line.words.width + 0.5, what + ": the words keep their widest "
                   + "character's room, " + line.words.contentWidth.toFixed(2) + " in " + line.words.width.toFixed(2))
            verify(root.box(line.words).right <= root.box(line.measure).left - Theme.spaceSm + 0.5, what
                   + ": the words end at " + root.box(line.words).right.toFixed(2) + ", short of the measure at "
                   + root.box(line.measure).left.toFixed(2))
        }

        function test_the_last_row_holds_its_words_beside_its_measure_data() {
            const local = { "mark": "branch", "markTint": Theme.accent, "text": "z-release",
                            "tone": Theme.textSecondary, "note": "", "to": null }
            const upstream = { "mark": "remote", "markTint": Theme.textSecondary, "text": "origin/z-release",
                               "tone": Theme.textSecondary, "note": "", "to": null }
            return [
                { tag: "on the name's line, both legs", record: Chips.chip("branch", "z-release"),
                  mate: Object.assign({ "counts": root.counted(123, 42) }, upstream), room: 600 },
                { tag: "on the name's line, ahead alone", record: Chips.chip("branch", "z-release"),
                  mate: Object.assign({ "counts": root.counted(123, 0) }, upstream), room: 600 },
                { tag: "on the name's line, behind alone", record: Chips.chip("branch", "z-release"),
                  mate: Object.assign({ "counts": root.counted(0, 42) }, upstream), room: 600 },
                { tag: "on the line under, both legs",
                  record: Chips.chip("remote", "origin/z-release", { "here": false }),
                  mate: Object.assign({ "counts": root.counted(123, 42) }, local), room: 600 },
                // The page short of the row's floor: the card takes it, and the name wraps to a character a line.
                { tag: "a page too narrow", record: Chips.chip("branch", "z-release"),
                  mate: Object.assign({ "counts": root.counted(123, 42) }, upstream), room: 40 },
            ]
        }
        function test_the_last_row_holds_its_words_beside_its_measure(data) {
            root.lastRecord = data.record
            root.lastMate = data.mate
            openCard(data.room)
            holdsItsWords(lastRow(), data.tag)
            // With the page's room, the row's words on a line each, as a row in view stands.
            if (data.room > 100) {
                const row = lastRow()
                const name = root.find(row.chip, item => item.text === row.chip.recName && item.wrapMode !== undefined)
                const words = root.find(row.chip, item => item.text === row.chip.mate.text && item.visible)
                // A reused row's measure takes its new legs a polish later (`HeadTrack`, a `GridLayout`).
                tryCompare(name, "lineCount", 1, undefined, data.tag + ": the name on one line")
                tryCompare(words, "lineCount", 1, undefined, data.tag + ": the words under it on one line")
            }
            // Back to the top and down again: the list builds the last row anew from a reused one.
            card.list.positionViewAtBeginning()
            tryVerify(() => card.rowAt(0) !== null)
            holdsItsWords(lastRow(), data.tag + ", scrolled back to")
            // Measured again with the counts grown, as the owner measures an open card it seats again — its names
            // changed under it, their mates handed over with them (`RowHoverHost.seatRefList`).
            card.mates = root.matesWith(Object.assign({}, data.mate,
                { "counts": root.counted(data.mate.counts.ahead > 0 ? 12345 : 0,
                                         data.mate.counts.behind > 0 ? 4242 : 0) }))
            card.layOutRows()
            holdsItsWords(lastRow(), data.tag + ", grown while open")
        }

        /// At a page too narrow for the first row, the rows stand as tall as they were measured, and the name's
        /// lines inside its room — the widest one as the label sets it, and a rocket's ink whole, as wide as the
        /// rocket drawn alone: the chip clips what its room does not hold.
        function test_a_narrow_page_shows_the_rows_it_measured_data() {
            const upstream = { "mark": "remote", "markTint": Theme.textSecondary, "text": "origin/z-release",
                               "tone": Theme.textSecondary, "note": "", "counts": root.counted(123, 42), "to": null }
            return [
                { tag: "z-release", name: "z-release", room: 40 },
                { tag: "feature/🚀-release", name: "feature/\u{1F680}-release", room: 40 },
                { tag: "z-release, a page that seats it", name: "z-release", room: 600 },
            ].map(c => Object.assign(c, { mate: Object.assign({}, upstream, { "text": "origin/" + c.name }) }))
        }
        function test_a_narrow_page_shows_the_rows_it_measured(data) {
            card.records = [Chips.chip("branch", data.name), Chips.chip("branch", "fix-100")]
            card.mates = [data.mate, null]
            card.coverWidth = stack.stackedWidth
            card.chipRoom = data.room
            card.listRoom = 2000
            card.layOutRows()
            const measured = card.cardHeight - 2 * card.padding
            card.open()
            tryCompare(card, "opened", true)
            tryVerify(() => card.rowAt(1) !== null && card.rowAt(0).chip.width > 0)
            verify(waitForItemPolished(card.list), "the list is laid out")
            const shown = card.rowAt(0).height + card.rowAt(1).height
            fuzzyCompare(shown, measured, 0.01, "the rows stand as tall as they were measured")
            const chip = card.rowAt(0).chip
            const name = root.find(chip, item => item.text === data.name && item.wrapMode !== undefined)
            verify(name.contentWidth <= name.width + 0.5, "the name's widest line, " + name.contentWidth.toFixed(2)
                   + ", in its room, " + name.width.toFixed(2))
            if (data.name.indexOf("\u{1F680}") < 0)
                return
            const picture = grabImage(root)
            const measure = root.find(chip, item => item.ahead !== undefined && item.visible)
            const frame = root.box(chip)
            const inner = { left: frame.left + Theme.borderWidth + 1, right: frame.right - Theme.borderWidth - 1,
                            top: frame.top + Theme.borderWidth + 1, bottom: frame.bottom - Theme.borderWidth - 1 }
            const drawn = root.colourIn(picture, name, inner, measure !== null ? root.box(measure) : undefined)
            const alone = root.colourIn(picture, rocket, root.box(rocket))
            verify(alone > 4, "the rocket alone has colour: " + alone)
            fuzzyCompare(drawn, alone, 1, "the row's rocket as wide as the rocket alone")
        }

        /// A name that does not fit beside its measure on one line runs on beside it, and the measure stacks its legs
        /// as the name breaks (`RefChip.trackStacked`, user decision): one under the other a chip's line apart,
        /// the arrows in one column, at the frame's right end in the middle of the name's lines, the name short of it,
        /// the line under the name after both — on a page that seats every name but a long one, and on one short of the
        /// first row's floor.
        function test_a_name_too_long_for_its_measure_stacks_its_legs_data() {
            return [
                { tag: "a long name on a page", name: "feature/a-branch-name-longer-than-the-page", room: 260 },
                { tag: "a page too narrow", name: "z-release", room: 40 },
            ]
        }
        function test_a_name_too_long_for_its_measure_stacks_its_legs(data) {
            const upstream = { "mark": "remote", "markTint": Theme.textSecondary, "text": "origin/" + data.name,
                               "tone": Theme.textSecondary, "note": "", "counts": root.counted(123, 42), "to": null }
            card.records = [Chips.chip("branch", data.name), Chips.chip("branch", "fix-100")]
            card.mates = [upstream, null]
            card.coverWidth = stack.stackedWidth
            card.chipRoom = data.room
            card.listRoom = 2000
            card.layOutRows()
            card.open()
            tryCompare(card, "opened", true)
            tryVerify(() => card.rowAt(0) !== null && card.rowAt(0).chip.width > 0)
            const chip = card.rowAt(0).chip
            const line = lineOf(card.rowAt(0))
            tryVerify(() => chip.trackStacked, undefined, "the legs stacked")
            verify(waitForItemPolished(line.measure), "the measure laid out")
            const legs = root.findAll(line.measure, item => item.turn !== undefined && item.count !== undefined
                                                            && item.visible).map(leg => root.box(leg))
            compare(legs.length, 2, "both legs")
            fuzzyCompare(legs[1].top - legs[0].top, Theme.fontChipLine, 0.5, "a chip's line apart")
            fuzzyCompare(legs[1].left, legs[0].left, 0.01, "the arrows in one column")
            const name = root.box(line.words)
            const measure = root.box(line.measure)
            const frame = root.box(chip)
            verify(line.words.lineCount > 1, "the name runs on: " + line.words.lineCount + " lines")
            fuzzyCompare(Math.max(legs[0].right, legs[1].right), frame.right - Theme.spaceXs, 0.5,
                         "the measure at the frame's right end")
            verify(name.right <= measure.left - Theme.spaceSm + 0.5, "the name short of the measure")
            fuzzyCompare((legs[0].top + legs[1].bottom) / 2, (name.top + name.bottom) / 2, 1,
                         "the measure in the middle of the name's lines")
            const mateWords = root.find(chip, item => item.text === upstream.text && item.visible)
            const mate = root.box(mateWords)
            verify((mate.top + mate.bottom) / 2 >= legs[1].bottom - 1, "the line under the name after the measure")
            verify(mate.bottom <= frame.bottom - Theme.borderWidth + 0.5, "inside the frame")
        }

        /// The measure answers for counts it has not drawn as it draws them (`HeadTrack.widthFor`).
        function test_a_measure_s_width_for_counts_is_the_width_it_draws_them_at_data() {
            return [{ tag: "one", counts: root.counted(1, 0) }, { tag: "two legs", counts: root.counted(123, 42) },
                    { tag: "behind", counts: root.counted(0, 9) }, { tag: "wide", counts: root.counted(12345, 4242) }]
        }
        function test_a_measure_s_width_for_counts_is_the_width_it_draws_them_at(data) {
            track.counts = data.counts
            verify(waitForItemPolished(track), "the measure is laid out")
            const said = track.widthFor(data.counts, text => {
                figures.text = text
                return figures.implicitWidth
            })
            fuzzyCompare(said, track.implicitWidth, 0.01, "said " + said + ", drawn " + track.implicitWidth)
        }
    }
}
