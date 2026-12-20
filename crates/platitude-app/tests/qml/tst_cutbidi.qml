import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui

// A name holding letters written right to left, cut: drawn as the line it was cut from is — its letters in the order
// Unicode's bidirectional algorithm gives them round the `…`, none drawn twice and none left out of what the cut kept —
// with the cut mark in the `…`'s place (`Bidi.turnedLine`). Read off the picture, a pixel of width at a time,
// beside a label Qt lays the same cut out in by itself, its `…` in red: the letters either side of that `…` are the
// letters either side of the mark. Pieces laid side by side from the left would put a name opening in Hebrew in the
// wrong order, its head where its tail belongs; held against the far edge, a field would show the head twice and hide
// the tail.
// A value cut at its end is the whole line hidden from the edge it ends at, as a browser cuts one: every letter drawn
// stands where it stands on the whole line, up to the mark at that edge.
// And a name of two faces, cut between them, stands on one baseline.
// Twice the parts' reach each way: at a scale a grabbed picture holds the window's top-left share alone
// (rules-refs/app-ui.md「`grabImage(item)` は窓の絵を item の `x` / `y` で切るだけ」).
Control {
    id: root
    width: 1400
    height: 840
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd
    background: Rectangle {
        color: "black"
    }

    readonly property string hebrewTree: "תיקון-הממשק-הראשי/feature-login-page-redesign"
    readonly property string hebrewPath: "תיקייה/מסמכים/עיצוב-ממשק/crates/app/readme.md"
    readonly property string hebrewInside: "docs/תיקייה-ארוכה-מאוד-כאן/readme.md"
    readonly property string hebrewFigures: "fix/תיקון-הממשק-הראשי-2026-12-15"
    readonly property string arabicInside: "feature/تطوير/إضافة-مرحلة/أخرى"
    readonly property string hebrewOnly: "תיקון-הממשק-הראשי-של-המערכת-החדשה"
    // Sentences: one way of writing, a name of the other in it, and more words past that name. The Arabic one holds
    // letters drawn two as one (a lam and its alef).
    readonly property string hebrewSentence: "תיקון הממשק הראשי, כולל feature/login-page-redesign ועוד מילים"
    readonly property string englishSentence: "Rename the branch תיקון-הממשק-הראשי-של-המערכת and two more"
    readonly property string figuresSentence: "Fix תיקון 12 הממשק 2026 הראשי and more"
    readonly property string arabicSentence: "Read الإضافة الأخيرة لأعمال التطوير again"

    CutName {
        id: column
        height: 24
        color: "white"
        mono: true
    }
    CutName {
        id: closed
        y: 30
        height: 24
        color: "white"
        closed: true
    }
    LineText {
        id: field
        y: 60
        color: "white"
        ground: "black"
        mono: true
        cutAt: "middle"
    }
    LineText {
        id: uncut
        y: 220
        width: uncut.implicitWidth
        color: "white"
        ground: "black"
        mono: true
    }
    CodeChip {
        id: chip
        y: 90
        spells: "name"
        tint: "white"
    }
    TabTreeMark {
        id: tree
        y: 120
        height: 24
        gap: 0
        name: root.hebrewTree
    }
    DiffPaneHeader {
        id: header
        y: 150
        title: root.hebrewPath
        tallyPlus: "+3"
        tallyMinus: "-1"
        tallyPlusCut: "+3"
        tallyMinusCut: "-1"
        fromWorktree: false
        staged: false
        writable: false
        worktreeName: ""
        conflicted: false
        busy: false
        split: false
    }
    // Where a name is cut at a field's width, in its face: what the field is held to.
    CutName {
        id: split
        y: 190
        closed: true
        inked: false
        mono: true
    }
    // The same cut as Qt lays it out, its `…` in red.
    Text {
        id: laid
        y: 250
        color: "white"
        textFormat: Text.RichText
    }
    TextEdit {
        id: sink
        y: 300
        width: 600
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
    /// The columns `from` to `to` of `picture` over `item`'s rows, in the root's coordinates, as the ink of letters
    /// each holds — green, so none of the red `…`'s —, the blank ones either end left off. Ink is what stands over the
    /// brightest pixel of the emptiest column up to `end`, where the item's words do: the ground the letters are on,
    /// where there is one. `count` keeps that many of them, from the left, or negative from the right.
    function letters(picture, item, from, to, end, count) {
        const s = root.Window.window.devicePixelRatio
        const at = item.mapToItem(root, Qt.point(0, 0))
        const rows = []
        for (let y = Math.floor(at.y * s); y < Math.ceil((at.y + item.height) * s); y++)
            rows.push(y)
        let ground = 255
        for (let x = Math.ceil(at.x * s); x < Math.floor((at.x + end) * s); x++)
            ground = Math.min(ground, Math.max(...rows.map(y => picture.green(x, y))))
        const columns = []
        for (let x = Math.ceil((at.x + from) * s - 0.01); x < Math.floor((at.x + to) * s + 0.01); x++)
            columns.push(rows.reduce((ink, y) => ink + Math.max(0, picture.green(x, y) - ground - 2), 0))
        const blank = Math.max(...columns, 0) / 20
        while (columns.length > 0 && columns[0] <= blank)
            columns.shift()
        while (columns.length > 0 && columns[columns.length - 1] <= blank)
            columns.pop()
        if (count > 0)
            columns.splice(count)
        else if (count < 0)
            columns.splice(0, columns.length + count)
        // In shares of the ink there is: a name in a grey is the same letters.
        const whole = columns.reduce((sum, ink) => sum + ink, 0)
        return columns.map(ink => ink / whole)
    }
    /// How far two runs of columns are apart, a pixel's shift between them forgiven and the ink spread a pixel either
    /// way (a face of fractional advances lands the two on different parts of a pixel): the difference over the ink
    /// there is, 0 for the same letters.
    function apart(one, other) {
        const spread = columns => Array.from({ length: columns.length + 2 }, (_, k) =>
            ((columns[k - 2] ?? 0) + 2 * (columns[k - 1] ?? 0) + (columns[k] ?? 0)) / 4)
        const a = spread(one)
        const b = spread(other)
        let best = Infinity
        for (let shift = -1; shift <= 1; shift++) {
            let off = 0
            let ink = 0
            for (let k = -1; k <= Math.max(a.length, b.length); k++) {
                const here = a[k] ?? 0
                const there = b[k + shift] ?? 0
                off += Math.abs(here - there)
                ink += here + there
            }
            best = Math.min(best, ink > 0 ? off / ink : 0)
        }
        return best
    }
    function escaped(text) {
        return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
    }

    TestCase {
        id: testCase
        name: "CutBidi"
        when: windowShown

        /// Lays `head…tail` out as Qt does, on a line read the way `whole` is, in `font`: what stands either side of
        /// its `…`. An Arabic letter keeps the form it has inside the word at the cut, as an elide spells it.
        function layOut(whole, head, tail, font) {
            const arabic = /[؀-ۿ]/
            const joins = (a, b) => arabic.test(a) && arabic.test(b) ? "‍" : ""
            const opens = /^[֐-ࣿ]/.test(whole) ? "rtl" : "ltr"
            laid.font = font
            laid.text = "<div dir=\"" + opens + "\" align=\"left\">" + root.escaped(head)
                + joins(whole.charAt(head.length - 1), whole.charAt(head.length))
                + "<span style=\"color:#ff0000\">…</span>"
                + joins(whole.charAt(whole.length - tail.length - 1), whole.charAt(whole.length - tail.length))
                + root.escaped(tail) + "</div>"
        }
        /// The x of the red `…`'s ink on that line.
        function dotsOf(picture) {
            const s = root.Window.window.devicePixelRatio
            const reds = []
            for (let x = 0; x < (laid.x + laid.width) * s; x++) {
                for (let y = Math.floor(laid.y * s); y < (laid.y + laid.height) * s; y++) {
                    if (picture.red(x, y) > 100 && picture.green(x, y) < 40) {
                        reds.push(x)
                        break
                    }
                }
            }
            return { left: Math.min(...reds) / s - laid.x, right: (Math.max(...reds) + 1) / s - laid.x }
        }
        /// `item` draws `head`, `tail` and the mark between them as that line stands them. At a scale that is no whole
        /// number each letter falls on a part of a pixel of its own, and the same letters read further apart.
        function checkCut(item, whole, head, tail, font, said) {
            const s = root.Window.window.devicePixelRatio
            layOut(whole, head, tail, font)
            const mark = root.find(item, part => part instanceof CutMark && part.visible)
            verify(mark !== null, said + ": the cut mark drawn")
            // Without its dots, which a small face's reach a pixel past their room (`WordFace.cutDotX`).
            mark.opacity = 0
            const picture = grabImage(root)
            mark.opacity = 1
            const dots = dotsOf(picture)
            const at = mark.mapToItem(item, Qt.point(0, 0)).x
            const end = item.wordsEnd ?? item.width
            for (const [side, drawn, meant] of [
                    ["left", root.letters(picture, item, 0, at, end),
                     root.letters(picture, laid, 0, dots.left, laid.width)],
                    ["right", root.letters(picture, item, at + mark.implicitWidth, end, end),
                     root.letters(picture, laid, dots.right, laid.width, laid.width)]]) {
                verify(Math.abs(drawn.length - meant.length) <= 2 * s,
                       said + ": " + side + " of the mark, " + drawn.length + " columns of letters for " + meant.length
                       + " (" + head + " … " + tail + ")")
                const off = root.apart(drawn, meant)
                verify(off < (Number.isInteger(s) ? 0.2 : 0.25),
                       said + ": " + side + " of the mark, other letters than the line's: " + off.toFixed(2)
                       + " apart (" + head + " … " + tail + ")")
            }
        }

        /// The widths a cut is walked over, a pixel at a time: enough for several letters to go, from where both its
        /// ends still hold some.
        function widthsOf(whole, share) {
            const from = Math.ceil(whole * share)
            return Array.from({ length: 24 }, (_, k) => from + k)
        }

        function test_a_name_in_a_column_data() {
            return [{ tag: "opening in Hebrew", text: root.hebrewTree, cutAt: "middle" },
                    { tag: "a path opening in Hebrew", text: root.hebrewPath, cutAt: "middle" },
                    { tag: "Hebrew inside", text: root.hebrewInside, cutAt: "middle" },
                    { tag: "Hebrew and figures", text: root.hebrewFigures, cutAt: "middle" },
                    { tag: "Hebrew alone", text: root.hebrewOnly, cutAt: "middle" },
                    { tag: "Arabic inside", text: root.arabicInside, cutAt: "middle" },
                    { tag: "opening in Hebrew, its start cut", text: root.hebrewPath, cutAt: "start" }]
        }
        function test_a_name_in_a_column(data) {
            for (const cut of [column, closed]) {
                cut.text = data.text
                cut.cutAt = data.cutAt
                for (const width of widthsOf(cut.implicitWidth, cut === closed ? 0.6 : 0.4)) {
                    cut.width = width
                    verify(cut.cutting, "cut at " + width)
                    const said = (cut === closed ? "closed up, " : "") + "at " + width
                    checkCut(cut, cut.text, cut.headText, cut.tailText, cut.font, said)
                    verify(cut.inkWidth <= width + 0.5, said + ": its ink ends at " + cut.inkWidth)
                }
            }
        }

        /// `item` draws `whole`, in `font`, as a label laying it out alone does, from the edge that line starts at up
        /// to the mark at the edge it ends at: its letters where they stand there, as many as fit whole but `short`.
        function checkHidden(item, whole, font, short, said) {
            const onward = !/^[\u0590-\u08ff]/.test(whole)
            laid.font = font
            laid.text = "<div dir=\"" + (onward ? "ltr" : "rtl") + "\" align=\"left\">" + root.escaped(whole) + "</div>"
            const mark = root.find(item, part => part instanceof CutMark && part.visible)
            verify(mark !== null, said + ": the cut mark drawn")
            mark.opacity = 0
            const picture = grabImage(root)
            mark.opacity = 1
            const at = mark.mapToItem(item, Qt.point(0, 0)).x
            const end = onward ? at : item.width
            const from = onward ? 0 : at + mark.implicitWidth
            const drawn = root.letters(picture, item, from, end, item.width)
            verify(drawn.length > 20, said + ": letters drawn, " + drawn.length + " columns")
            // The next letter of the whole line, past the gap after what is drawn, would not have fitted: its ink ends
            // nearer the room's end than the air of the line's first letter and its own come to.
            const s = root.Window.window.devicePixelRatio
            const line = root.letters(picture, laid, 0, laid.width, laid.width)
            const rest = onward ? line.slice(drawn.length) : line.slice(0, line.length - drawn.length).reverse()
            const blank = Math.max(...line) / 20
            const gap = rest.findIndex(ink => ink <= blank)
            const opens = rest.findIndex((ink, k) => k > gap && ink > blank)
            const closes = rest.findIndex((ink, k) => k > opens && ink <= blank)
            const room = item.width - mark.implicitWidth
            verify(closes < 0 || (drawn.length + closes) / s > room - 6 - short * font.pixelSize,
                   said + ": a letter more ends at " + (drawn.length + closes) / s + " of " + room)
            // The whole line's, one column past what is drawn: a gap between two letters, not the rest of one.
            const meant = root.letters(picture, laid, 0, laid.width, laid.width,
                                       onward ? drawn.length + 1 : -drawn.length - 1)
            const next = onward ? meant.pop() : meant.shift()
            verify(next < 0.7 * Math.max(...meant), said + ": a letter cut down its middle")
            // A few letters at a time, the last of them at the mark: a wrong word there is little of a long line.
            const span = 40
            for (let at = 0; at < drawn.length; at += span) {
                const start = Math.max(0, Math.min(at, drawn.length - span))
                const part = columns => onward ? columns.slice(start, start + span)
                    : columns.slice(Math.max(0, columns.length - start - span), columns.length - start)
                const off = root.apart(part(drawn), part(meant))
                verify(off < 0.3, said + ": other letters than the whole line's, " + start + " columns from its "
                       + (onward ? "left" : "right") + " end: " + off.toFixed(2) + " apart")
            }
            // Closed up, the mark stands straight after the letters: no space between, which in this face is as wide
            // as any letter.
            if (item === closed) {
                const air = onward ? at - drawn.length / s : item.inkWidth - from - drawn.length / s
                verify(air < 5, said + ": " + air + " of air between the letters and the mark")
            }
            return drawn.length
        }
        function test_the_end_of_a_line_is_hidden_data() {
            return [{ tag: "opening in Hebrew", text: root.hebrewTree },
                    { tag: "Hebrew inside", text: root.hebrewInside },
                    { tag: "a Hebrew sentence", text: root.hebrewSentence },
                    { tag: "an English sentence", text: root.englishSentence },
                    { tag: "Arabic inside", text: root.arabicSentence },
                    // Its figures end inside the Hebrew run, where the layout answers no place (`Bidi.hiddenEnd`).
                    { tag: "Hebrew and figures", text: root.hebrewFigures, short: 1 },
                    { tag: "figures between Hebrew words", text: root.figuresSentence },
                    { tag: "Hebrew alone", text: root.hebrewOnly }]
        }
        function test_the_end_of_a_line_is_hidden(data) {
            closed.mono = true
            for (const cut of [column, closed, field]) {
                cut.text = data.text
                cut.cutAt = "end"
                const named = cut === column ? "a column" : cut === closed ? "closed up" : "a field"
                const font = cut === field ? root.find(field, part => part.readOnly === true).font : cut.font
                // A column from a third of the line to all but its last letters; the other two, which hide as it does,
                // past the middle.
                const from = Math.ceil(cut.implicitWidth * (cut === column ? 1 / 3 : 0.55))
                const to = cut === column ? cut.implicitWidth - 4 : from + 48
                const lengths = new Set()
                for (let width = from; width < to; width++) {
                    cut.width = width
                    lengths.add(checkHidden(cut, data.text, font, data.short ?? 0, named + " at " + width))
                }
                verify(lengths.size < (to - from) / 3, named + ": " + lengths.size + " lengths drawn over "
                       + (to - from) + " widths: grown by the letter, not by the pixel")
            }
            closed.mono = false
        }

        /// A field reads a picture as a letter written left to right (`Bidi.fieldLeftToRight`): a value opening on one
        /// is hidden at the edge the field's own line ends at, as the same field holds it whole.
        function test_a_field_opening_on_a_picture() {
            uncut.text = "\ud83d\udc1b " + root.hebrewSentence
            field.text = uncut.text
            field.cutAt = "end"
            const mark = root.find(field, part => part instanceof CutMark)
            for (const width of widthsOf(field.implicitWidth, 0.5)) {
                field.width = width
                mark.opacity = 0
                const picture = grabImage(root)
                mark.opacity = 1
                const at = mark.mapToItem(field, Qt.point(0, 0)).x
                verify(at > width / 2, "at " + width + ": the mark at " + at)
                const drawn = root.letters(picture, field, 0, at, at)
                const meant = root.letters(picture, uncut, 0, at, uncut.width, drawn.length)
                verify(root.apart(drawn, meant) < 0.2, "at " + width + ": the letters the whole field opens with")
            }
        }
        /// A field with no width draws nothing of its value.
        function test_a_field_with_no_room() {
            field.text = root.hebrewPath
            for (const cutAt of ["middle", "end", "start"]) {
                field.cutAt = cutAt
                field.width = 0
                verify(field.clipped && field.clip, cutAt + ": cut")
                verify(field.wordsEnd <= 0.5 || cutAt === "end", cutAt + ": its words end at " + field.wordsEnd)
            }
        }

        /// A column keeps both its edges: what stands left of the mark starts at the left one, what stands right of it
        /// ends at the right one — a sentence read from the right ends on its mark at the left edge.
        function test_the_column_keeps_its_edges() {
            column.text = root.hebrewOnly
            column.cutAt = "end"
            column.width = column.implicitWidth * 0.6
            const mark = root.find(column, part => part instanceof CutMark)
            compare(mark.x, 0, "the mark at the edge the sentence ends at")
            column.width = mark.implicitWidth + 2
            compare(mark.x, 0, "and with room for no letter")
            column.text = root.hebrewInside
            column.width = column.implicitWidth * 0.6
            fuzzyCompare(mark.x + mark.implicitWidth, column.width, 0.01, "at the right one for a line read from it")
        }

        /// A name of two faces cut between them stands on one baseline, head, mark and tail.
        function test_the_pieces_stand_on_one_baseline_data() {
            return [{ tag: "Japanese ahead of Latin", text: "日本語の名前のとても長い枝/feature-login-page" },
                    { tag: "Latin ahead of Japanese", text: "feature-login-page/日本語の名前のとても長い枝" }]
        }
        function test_the_pieces_stand_on_one_baseline(data) {
            column.text = data.text
            column.cutAt = "middle"
            for (const size of [Theme.fontSm, Theme.fontMd, Theme.fontLg]) {
                column.pixelSize = size
                for (const height of [20, 23, 24]) {
                    column.height = height
                    for (let width = 80; width < column.implicitWidth; width += 9) {
                        column.width = width
                        const bases = []
                        for (const child of column.children) {
                            if (child.visible && child.baselineOffset !== undefined && child.width > 0)
                                bases.push(child.y + child.baselineOffset)
                        }
                        verify(bases.length === 3, "head, mark and tail: " + bases.length)
                        for (const base of bases)
                            fuzzyCompare(base, bases[0], 0.01, size + "px in " + height + " at " + width)
                    }
                }
            }
            column.pixelSize = Theme.fontMd
            column.height = 24
        }

        /// The halves `line`, a field, has to show at its width.
        function splitOf(line) {
            split.text = line.text
            split.cutAt = line.cutAt
            split.pixelSize = line.pixelSize
            split.weight = line.weight
            split.width = line.width
            verify(split.cutting, "cut at " + line.width)
            return split
        }

        function test_a_field_data() {
            return [{ tag: "opening in Hebrew", text: root.hebrewTree }, { tag: "a path", text: root.hebrewPath },
                    { tag: "Hebrew inside", text: root.hebrewInside },
                    { tag: "Hebrew and figures", text: root.hebrewFigures },
                    { tag: "Arabic inside", text: root.arabicInside }]
        }
        /// A field's cut is the column's, and what is taken out of it is the value: the whole of it, or the letters
        /// under the hand — across the mark, what the cut left out with them.
        function test_a_field(data) {
            field.text = data.text
            for (const cutAt of ["middle", "end", "start"]) {
                field.cutAt = cutAt
                for (const width of widthsOf(field.implicitWidth, 0.45)) {
                    field.width = width
                    verify(field.clipped, "cut at " + width)
                    // What an end cut draws: `test_the_end_of_a_line_is_hidden`.
                    if (cutAt !== "end") {
                        const cut = splitOf(field)
                        checkCut(field, data.text, cut.headText, cut.tailText, cut.font, cutAt + " at " + width)
                    }
                }
                field.selectAll()
                compare(field.selected, data.text, "the whole value")
                sink.text = ""
                keySequence(StandardKey.Copy)
                sink.paste()
                compare(sink.text, data.text, "on the clipboard")
                // From a letter of the head to one of the tail: the value's own letters between them.
                const cut = splitOf(field)
                const edit = root.find(field, part => part.readOnly === true)
                if (cutAt === "end") {
                    edit.select(2, data.text.length - 1)
                    compare(field.selected, data.text.substring(2, data.text.length - 1), "under the mark")
                } else if (cut.headText.length > 3 && cut.tailText.length > 3) {
                    edit.select(1 + 2, edit.length - 1 - 1)
                    compare(field.selected, data.text.substring(2, data.text.length - 1), "across the mark")
                }
                field.deselect()
            }
            field.width = field.implicitWidth
            verify(!field.clipped, "whole at its own width")
            field.selectAll()
            compare(field.selected, data.text)
            field.deselect()
        }

        /// A chip's, cut by a cap, and the order it stands in is the whole chip's.
        function test_a_chip_data() {
            return [{ tag: "opening in Hebrew", text: root.hebrewTree },
                    { tag: "Hebrew inside", text: root.hebrewInside },
                    { tag: "Hebrew and figures", text: root.hebrewFigures },
                    { tag: "Arabic inside", text: root.arabicInside },
                    { tag: "Hebrew inside, its end cut", text: "origin/" + root.hebrewOnly, mark: "remote" }]
        }
        function test_a_chip(data) {
            chip.mark = data.mark ?? ""
            chip.word = data.text
            for (const cap of widthsOf(chip.wantWidth, 0.5)) {
                chip.cap = cap
                verify(chip.cut, "cut at " + cap)
                const pieces = root.find(chip, part => part instanceof CutPieces)
                const found = chip.cutFound
                checkCut(pieces, data.text, data.text.substring(0, found.head),
                         data.text.substring(data.text.length - found.tail), pieces.font, "at " + cap)
            }
            chip.cap = 0
        }

        /// The tab's run and the diff band's path: a long name opening in Hebrew, its end kept.
        function test_where_they_stand() {
            for (const width of widthsOf(120, 1)) {
                tree.width = width
                const cut = root.find(tree, part => part.headText !== undefined)
                verify(cut.cutting, "cut at " + width)
                checkCut(cut, root.hebrewTree, cut.headText, cut.tailText, cut.font, "the tab's run at " + width)
            }
            for (const width of widthsOf(390, 1)) {
                header.width = width
                const line = root.find(header, part => part instanceof LineText && part.text === root.hebrewPath)
                verify(line.clipped, "the path cut at " + width)
                const cut = splitOf(line)
                verify(cut.tailText.length > 2 && root.hebrewPath.endsWith(cut.tailText), "its end kept")
                checkCut(line, root.hebrewPath, cut.headText, cut.tailText, cut.font, "the band's path at " + width)
            }
        }

        /// A chip behind a seat as a sentence lays it out stands its word between pixels (`CodeChip.markCell`): the cut
        /// mark's last dot stands on a whole pixel of the chip, half a gap before its ground's end.
        function test_a_grounds_end_is_the_last_dots() {
            chip.mark = "remote"
            chip.word = "origin/a-name-long-enough-to-be-cut-at-its-end"
            for (let part = 0; part < 10; part++) {
                chip.markCell = 17 + part / 10
                for (let cap = 100; cap < 110; cap++) {
                    chip.cap = cap
                    const pieces = root.find(chip, item => item instanceof CutPieces)
                    const mark = root.find(pieces, item => item instanceof CutMark)
                    const dot = mark.children[mark.children.length - 1]
                    const left = dot.mapToItem(chip, Qt.point(0, 0)).x
                    const said = "a seat of " + chip.markCell + " at " + cap
                    fuzzyCompare(left, Math.round(left), 0.001, said + ": the dot on a whole pixel")
                    const ground = root.find(chip, item => item.wordBaseline !== undefined)
                    fuzzyCompare(ground.x + ground.width, left + dot.width + Theme.spaceXs / 2, 0.001,
                                 said + ": the ground's end")
                }
            }
            chip.cap = 0
        }
    }
}
