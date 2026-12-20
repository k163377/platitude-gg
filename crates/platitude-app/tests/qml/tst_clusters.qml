import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import platitude.ui.face
import "chips.js" as Chips
import "inked.js" as Inked

// A name is measured at its first and last character and cut only between characters as a reader counts them — a
// cluster (`Clusters`), never a UTF-16 code unit: a letter with its accent, composed or not, a kana with its own voiced
// mark, a character past the 16 bits, an emoji, a variation selector, a joined emoji, a flag. Read off the parts that
// draw names, at every width a pixel apart round where they cut, and off what they draw — never by the boundaries'
// own code: the checks below say, character by character, what may not stand on either side of a cut.
// Twice the parts' reach each way: at a scale a grabbed picture holds the window's top-left share alone
// (rules-refs/app-ui.md「`grabImage(item)` は窓の絵を item の `x` / `y` で切るだけ」).
Control {
    id: root
    width: 1800
    height: 1400
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd
    // Dark, as the window's grounds are: the ink is read off the picture against it.
    background: Rectangle {
        color: Theme.bgBase
    }

    /// Names that hold each kind of cluster, round where a box cuts them.
    readonly property var names: ["feature/\u{1F680}-ready/release", "dir/café/café-café-x",
        "notes/がぎぐ/プァイル.txt",
        "family-\u{1F468}‍\u{1F469}‍\u{1F467}-name", "葛\u{E0100}飾/☺️/☺️-x",
        "\u{2000B}\u{29E3D}/supplementary-kanji", "flags-\u{1F1EF}\u{1F1F5}\u{1F1FA}\u{1F1F8}-pair",
        "éclair/café-composed"]

    SlimField {
        id: slim
        x: 8
        y: 8
        width: 300
        leadMark: "branch"
    }
    AppCombo {
        id: combo
        x: 8
        y: 48
        width: 300
        leadMark: "branch"
        model: []
    }
    CutName {
        id: middleCut
        x: 8
        y: 88
        width: 300
        height: 20
        pixelSize: Theme.fontSm
    }
    CutName {
        id: endCut
        x: 8
        y: 112
        width: 300
        height: 20
        cutAt: "end"
        pixelSize: Theme.fontSm
    }
    // The same name composed and not, behind its mark: a chip, and a sentence's name.
    Column {
        x: 8
        y: 160
        spacing: 12
        CodeChip {
            id: composedChip
            spells: "name"
            word: "dir/café"
            mark: "branch"
        }
        CodeChip {
            id: combinedChip
            spells: "name"
            word: "dir/café"
            mark: "branch"
        }
        CardText {
            id: composedLine
            width: 400
            text: "Remove dir/café here?"
            marks: [[7, "file", undefined, 8]]
        }
        CardText {
            id: combinedLine
            width: 400
            text: "Remove dir/café here?"
            marks: [[7, "file", undefined, 9]]
        }
    }

    // A graph chip whose name is cut at its end before its emoji, its cloud after it.
    RefChip {
        id: rocketChip
        x: 500
        y: 8
        maxWidth: 150
        records: [Chips.chip("branch", "feature/release-candidate-\u{1F680}", { "hasRemote": true })]
    }

    // A name of emoji in a sentence, cut by its wraps between two of them.
    CardText {
        id: wrapLine
        x: 8
        y: 420
        width: 200
        text: "Open feature/release-\u{1F680}\u{1F680}\u{1F680}\u{1F680}\u{1F680}\u{1F680}\u{1F680}\u{1F680} now"
        marks: [[5, "branch", undefined, 32]]
    }

    // A character's width in the card's code face: the rocket the wrapped line ends on, as wide as the face's fallback
    // draws it.
    TextMetrics {
        id: rocket
        font.family: Theme.monoFamily
        font.pixelSize: wrapLine.pixelSize
        text: "\u{1F680}"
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
    /// The code ground under `item`.
    function groundOf(item) {
        return root.find(item, child => child.reach !== undefined && child.footAir !== undefined && child.visible)
    }
    /// Why the code unit at `i` of `text` may not stand first after a cut, or "" — what joins it to the one before:
    /// the back half of a surrogate pair, an accent, a voiced mark, a variation selector, a skin tone, a joiner or what
    /// it joins, a flag's second letter.
    function joinsBack(text, i) {
        const unit = text.charCodeAt(i)
        const point = text.codePointAt(i)
        const before = i > 0 ? text.codePointAt(i - 1) : -1
        if (unit >= 0xDC00 && unit <= 0xDFFF)
            return "half a surrogate pair"
        if (point >= 0x0300 && point <= 0x036F)
            return "an accent"
        if (point === 0x3099 || point === 0x309A)
            return "a voiced mark"
        if ((point >= 0xFE00 && point <= 0xFE0F) || (point >= 0xE0100 && point <= 0xE01EF))
            return "a variation selector"
        if (point >= 0x1F3FB && point <= 0x1F3FF)
            return "a skin tone"
        if (point === 0x200D || before === 0x200D)
            return "a joiner's"
        if (point >= 0x1F1E6 && point <= 0x1F1FF && i >= 2) {
            let run = 0
            for (let j = i - 2; j >= 0 && text.codePointAt(j) >= 0x1F1E6 && text.codePointAt(j) <= 0x1F1FF; j -= 2)
                run++
            if (run % 2 === 1)
                return "a flag's second letter"
        }
        return ""
    }
    /// What is wrong with `shown`, a cut of `whole` around the cut mark's `…`, or "": a piece that is not the whole's
    /// own head or tail, or that a cut parts from a character it belongs to.
    function badCut(whole, shown) {
        const at = shown.indexOf("…")
        if (at < 0)
            return shown === whole ? "" : "not the whole and no cut: " + JSON.stringify(shown)
        const head = shown.substring(0, at)
        const tail = shown.substring(at + 1)
        if (!whole.startsWith(head) || !whole.endsWith(tail))
            return "pieces not the whole's own: " + JSON.stringify(shown)
        const afterHead = head.length < whole.length ? root.joinsBack(whole, head.length) : ""
        if (afterHead !== "")
            return "the head ends before " + afterHead + ": " + JSON.stringify(shown)
        const tailFrom = whole.length - tail.length
        const atTail = tail.length > 0 ? root.joinsBack(whole, tailFrom) : ""
        return atTail !== "" ? "the tail opens on " + atTail + ": " + JSON.stringify(shown) : ""
    }

    /// Every code ground under `item`, visible, top to bottom.
    function groundsOf(item) {
        const all = []
        const walk = at => {
            for (const child of at.children) {
                if (child.reach !== undefined && child.footAir !== undefined && child.visible)
                    all.push(child)
                walk(child)
            }
        }
        walk(item)
        return all.sort((a, b) => a.y - b.y)
    }
    /// Where the ink over `ground` ends, in the root's x, read from past the ground's end (`Inked.endOver`): ink past
    /// it is ink the ground left out.
    function lastInk(picture, ground) {
        const at = ground.mapToItem(root, Qt.point(0, 0))
        return Inked.endOver(picture, root.Window.window.devicePixelRatio,
                           { left: at.x, top: at.y, right: at.x + ground.width, bottom: at.y + ground.height },
                           ground.color, Theme.bgBase)
    }

    // The text field whose cursor stops say where Qt's own text engine puts the clusters
    // (`test_the_table_holds_to_qts_own_cursor_stops`).
    TextInput {
        id: stepper
        x: 8
        y: 670
        width: 400
        font.pixelSize: Theme.fontMd
    }

    TestCase {
        name: "Clusters"
        when: windowShown

        /// Where a cluster ends, by the cases the parts below cut and measure.
        function test_a_cluster_is_a_character_as_a_reader_counts_it_data() {
            return [
                { tag: "composed é", text: "é", bounds: [0, 1] },
                { tag: "e and U+0301", text: "é", bounds: [0, 2] },
                { tag: "kana and its voiced mark", text: "がき", bounds: [0, 2, 3] },
                { tag: "a supplementary kanji", text: "\u{2000B}a", bounds: [0, 2, 3] },
                { tag: "an emoji", text: "a\u{1F680}b", bounds: [0, 1, 3, 4] },
                { tag: "a variation selector", text: "☺️葛\u{E0100}", bounds: [0, 2, 5] },
                { tag: "a joined emoji", text: "\u{1F468}‍\u{1F469}‍\u{1F467}!", bounds: [0, 8, 9] },
                { tag: "a skin tone", text: "\u{1F44B}\u{1F3FD}", bounds: [0, 4] },
                { tag: "two flags", text: "\u{1F1EF}\u{1F1F5}\u{1F1FA}\u{1F1F8}", bounds: [0, 4, 8] },
                { tag: "Hangul jamo", text: "한한", bounds: [0, 3, 4] },
                { tag: "CR LF", text: "a\r\nb", bounds: [0, 1, 3, 4] },
                { tag: "a name ending on an accent", text: "cafe\u0301", bounds: [0, 1, 2, 3, 5] },
                { tag: "a name ending on a joined letter", text: "ab\u200Dc", bounds: [0, 1, 3, 4] },
                { tag: "a name", text: "main", bounds: [0, 1, 2, 3, 4] },
                { tag: "empty", text: "", bounds: [0] },
                { tag: "a joiner after a letter", text: "a\u200D\u{1F680}", bounds: [0, 2, 4] },
                { tag: "a prepended sign on a digit", text: "\u06001", bounds: [0, 2] },
                { tag: "a spacing vowel sign", text: "\u0915\u093E", bounds: [0, 2] },
                { tag: "three regional letters", text: "\u{1F1EF}\u{1F1F5}\u{1F1FA}", bounds: [0, 4, 6] },
            ]
        }
        /// …and its first and last clusters are the ones its bounds give, read no further than they need.
        function test_a_cluster_is_a_character_as_a_reader_counts_it(data) {
            compare(Clusters.bounds(data.text), data.bounds)
            const ends = data.bounds
            compare(Clusters.first(data.text), data.text.substring(0, ends.length > 1 ? ends[1] : 0), "the first")
            compare(Clusters.last(data.text), data.text.substring(ends.length > 1 ? ends[ends.length - 2] : 0),
                    "the last")
        }

        /// A name a box cuts keeps every character whole, at every width a pixel apart from where nothing is kept to
        /// where nothing is cut — the slim field's and the combo's cut (`WordFace.cutToFit`), at the end and in the
        /// middle, and the cut name's (`CutName`).
        function test_a_cut_never_parts_a_character() {
            const bad = []
            for (const name of root.names) {
                slim.text = name
                combo.wanted = name
                middleCut.text = name
                endCut.text = name
                for (let width = 60; width <= 300; width++) {
                    slim.width = width
                    combo.width = width
                    middleCut.width = width
                    endCut.width = width
                    for (const [what, shown] of [["slim field", slim.idleCut ? slim.cutText : name],
                                                 ["combo", combo.idleCut ? combo.cutValue : name],
                                                 ["cut name", middleCut.cutting ? middleCut.headText + "…"
                                                                                  + middleCut.tailText : name],
                                                 ["end cut", endCut.cutting ? endCut.headText + "…" : name]]) {
                        const why = root.badCut(name, shown)
                        if (why !== "")
                            bad.push(what + " at " + width + "px: " + why)
                    }
                }
            }
            compare(bad.slice(0, 8), [])
        }

        /// The widths where a cut counting code units parts the rocket's surrogate pair, keeping its front half: the
        /// slim field at 162px and the combo at 166px.
        function test_the_rocket_stays_whole_where_it_was_halved() {
            const name = "feature/\u{1F680}-ready/release"
            slim.text = name
            slim.width = 162
            combo.wanted = name
            combo.width = 166
            for (const [what, shown] of [["slim field", slim.cutText], ["combo", combo.cutValue]]) {
                verify(shown.indexOf("…") >= 0, what + " cut the name: " + JSON.stringify(shown))
                compare(root.badCut(name, shown), "", what)
            }
        }

        /// A cut name draws only the emoji its cut keeps: the whole name the field or the chip keeps under the cut —
        /// unseen, for the widths read off it — draws none. Drawn in a clear colour it drew them all the same, an
        /// emoji keeping its own colours whatever the text's: a second rocket a piece off the cut's, over the name's
        /// letters, and the rocket a chip cut off, over its cloud. Read off the picture: the rocket's warm ink — its
        /// flame and its fins, a few columns apart — in runs of columns no two warm columns of which stand further
        /// apart than half an em.
        function test_a_cut_name_draws_its_emoji_once() {
            slim.text = "feature/\u{1F680}-ready/release"
            slim.width = 162
            combo.wanted = "feature/\u{1F680}-ready/release"
            combo.width = 166
            tryVerify(() => slim.cutText.indexOf("\u2026") >= 0 && combo.cutValue.indexOf("\u2026") >= 0
                            && rocketChip.width > 0)
            const picture = grabImage(root)
            const s = root.Window.window.devicePixelRatio
            for (const [item, what, kept] of [[slim, "the slim field", 1], [combo, "the combo", 1],
                                              [rocketChip, "the chip", 0]]) {
                const at = item.mapToItem(root, Qt.point(0, 0))
                let runs = 0
                let last = -10
                for (let x = Math.ceil(at.x * s); x < Math.floor((at.x + item.width) * s); x++) {
                    let warm = false
                    for (let y = Math.ceil(at.y * s); y < Math.floor((at.y + item.height) * s) && !warm; y++)
                        warm = picture.red(x, y) > 150 && picture.red(x, y) - picture.blue(x, y) > 60
                    if (warm) {
                        if (x - last > Theme.fontMd / 2 * s)
                            runs++
                        last = x
                    }
                }
                compare(runs, kept, what + ": the rockets the cut keeps")
            }
        }

        /// A cut value stands in for the whole up to the frame: the whole, drawn clear under the pieces, keeps its
        /// emoji's colours, and the box clips it at its own edge, past the room. Read in the padding after the room,
        /// inside the border (a line two of the picture's pixels wide is drawn half a pixel into the box) and a pixel
        /// past the room's edge, where the cut's own last letter may lay its edge: nothing there but the box's wash.
        /// Swept a few pixels at a time, so an emoji of the whole would stand in that padding at some width.
        function test_a_cut_value_hides_the_whole_up_to_the_frame() {
            const value = "feature/" + "\u{1F680}".repeat(12) + "-ready"
            slim.text = value
            combo.wanted = value
            let swept = 0
            for (let width = 120; width <= 200; width += 3) {
                slim.width = width
                combo.width = width
                tryVerify(() => slim.cutText.indexOf("\u2026") >= 0 && combo.cutValue.indexOf("\u2026") >= 0)
                const picture = grabImage(root)
                const s = root.Window.window.devicePixelRatio
                for (const [box, what] of [[slim, "the slim field"], [combo, "the combo"]]) {
                    const cut = box.idleLabel
                    const holder = cut.parent
                    const wash = cut.ground
                    verify(wash.a > 0.99, what + ": a wash under the cut")
                    const line = Theme.borderWidth
                    const from = Math.ceil(cut.mapToItem(root, Qt.point(cut.width + 1, 0)).x * s)
                    const to = Math.floor(holder.mapToItem(root, Qt.point(holder.width - line, 0)).x * s)
                             - (Math.round(line * s) > 1 ? 1 : 0)
                    const top = Math.ceil(holder.mapToItem(root, Qt.point(0, line)).y * s)
                    const bottom = Math.floor(holder.mapToItem(root, Qt.point(0, holder.height - line)).y * s)
                    let off = null
                    for (let x = from; x < to && off === null; x++) {
                        for (let y = top; y < bottom && off === null; y++) {
                            const lift = Math.max(Math.abs(picture.red(x, y) - 255 * wash.r),
                                                  Math.abs(picture.green(x, y) - 255 * wash.g),
                                                  Math.abs(picture.blue(x, y) - 255 * wash.b))
                            if (lift > 24)
                                off = x + "," + y
                        }
                    }
                    verify(to > from, what + ": padding after the room")
                    verify(off === null, what + " " + width + " wide: ink of the whole at " + off
                                         + ", in the padding from " + from + " to " + to)
                }
                swept++
            }
            verify(swept > 10, "the widths swept")
        }

        /// A wrapped name's ground ends its line half a gap past the character the line ends on, whole: an emoji, as
        /// wide as the field draws it, at every width a pixel apart, and no ink past it. Past the ink by less than half
        /// a character more — what a character leaves after its ink, and short of a character it did not draw.
        function test_a_wrapped_name_s_line_ends_on_the_whole_character_it_wraps_after() {
            let wrapped = 0
            for (let width = 120; width <= 260; width += 7) {
                wrapLine.width = width
                tryVerify(() => wrapLine.codeGrounds.length > 0)
                const grounds = root.groundsOf(wrapLine)
                if (grounds.length < 2)
                    continue
                wrapped++
                const picture = grabImage(root)
                const first = grounds[0]
                const end = first.mapToItem(root, Qt.point(first.width, 0)).x
                const ink = root.lastInk(picture, first)
                verify(ink > 0 && ink <= end, "at " + width + "px the first line's ink ends at " + ink.toFixed(2)
                       + ", past its ground's end at " + end.toFixed(2))
                verify(end - ink <= Theme.spaceXs / 2 + rocket.advanceWidth / 2, "at " + width
                       + "px the first line's ground ends at "
                       + end.toFixed(2) + ", a character's width past its ink at " + ink.toFixed(2))
            }
            verify(wrapped > 3, "the name wrapped at " + wrapped + " widths")
        }

        /// A name behind its mark ends its ground half a gap past its last character's ink, whichever way that
        /// character is spelled: `é` composed, and `e` with U+0301, end at one place, in a chip and in a sentence,
        /// clear of the word after it.
        function test_a_name_ends_where_its_last_character_inks_however_it_is_spelled() {
            tryVerify(() => root.groundOf(composedLine) !== null && root.groundOf(combinedLine) !== null
                            && composedChip.width > 0 && combinedChip.width > 0)
            const end = ground => ground.mapToItem(root, Qt.point(ground.width, 0)).x
            const chips = [root.groundOf(composedChip), root.groundOf(combinedChip)]
            fuzzyCompare(end(chips[1]) - chips[1].mapToItem(root, Qt.point(0, 0)).x,
                         end(chips[0]) - chips[0].mapToItem(root, Qt.point(0, 0)).x, 0.5,
                         "a chip's ground as long for either spelling")
            for (const line of [composedLine, combinedLine]) {
                const ground = root.groundOf(line)
                const next = line.mapToItem(root, Qt.point(line.charRect(line.nameSpans[0][1] + 1).x, 0)).x
                verify(end(ground) <= next, JSON.stringify(line.text) + ": the ground ends at " + end(ground).toFixed(2)
                       + ", short of the next word at " + next.toFixed(2))
            }
            fuzzyCompare(end(root.groundOf(combinedLine)), end(root.groundOf(composedLine)), 0.5,
                         "a sentence's ground ends at one place for either spelling")
        }

        /// Where Qt puts a text field's cursor stops in `text`, stepping right from its start: the clusters as Qt's own
        /// text engine counts them.
        function qtStops(text) {
            stepper.text = text
            stepper.forceActiveFocus()
            stepper.cursorPosition = 0
            const stops = [0]
            while (stepper.cursorPosition < text.length) {
                const was = stepper.cursorPosition
                keyClick(Qt.Key_Right)
                if (stepper.cursorPosition === was)
                    break
                stops.push(stepper.cursorPosition)
            }
            return stops
        }
        /// The texts a code point of `kind` is read in: between two letters, and in the company its class joins.
        function samplesOf(point, kind) {
            const x = String.fromCodePoint(point)
            const texts = ["a" + x + "b"]
            if (kind === Clusters.l)
                texts.push(x + x + "\u1161")
            if (kind === Clusters.v)
                texts.push("\u1100" + x + x)
            if (kind === Clusters.t)
                texts.push("\uAC00" + x + x)
            if (kind === Clusters.regional)
                texts.push(x + x + x)
            if (kind === Clusters.pictographic)
                texts.push(x + "\u200D" + x)
            return texts
        }
        /// The table holds to Qt's own boundaries: each run's first and last code point, and the code points either side
        /// of it, read between letters and in their class's company, part where a text field's cursor stops — so a
        /// table read off another Unicode version than Qt's, or a Qt on a newer one, turns this red. Not the lone
        /// surrogates: a text field takes a lone half of a pair as no character to stop at.
        function test_the_table_holds_to_qts_own_cursor_stops() {
            const table = Clusters.table
            const misses = []
            for (let i = 0; i < table.length; i += 3) {
                for (const point of [table[i] - 1, table[i], table[i + 1], table[i + 1] + 1]) {
                    if (point < 0 || (point >= 0xD800 && point <= 0xDFFF))
                        continue
                    for (const text of samplesOf(point, Clusters.classOf(point))) {
                        const ours = Clusters.bounds(text)
                        const qts = qtStops(text)
                        if (ours.join() !== qts.join())
                            misses.push("U+" + point.toString(16).toUpperCase() + ": " + ours.join() + " / Qt "
                                        + qts.join())
                    }
                }
            }
            compare(misses, [], misses.length + " code points part where Qt does not")
        }
    }
}
