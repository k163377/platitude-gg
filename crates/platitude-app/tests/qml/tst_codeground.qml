import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import platitude.ui.face
import "inked.js" as Inked

// A code ground holds the ink of the word it is under, over and under (デザイン規約 §git 用語のコード表記): the code
// face's tallest letters and `/` and its deepest descenders stand clear of the ground's top and foot — wherever a
// ground is laid (a chip, a chip a reader can drag over, a worktree's run, a menu's command and the name in a menu's
// sentence, a line of words, a toolbar button, a stopped operation's way out) and at each size and weight a word is set
// in there. Every one of them is a `CodeGround`; in a text of several lines it leaves half a gap to the next line's,
// and under a button's word and a name's run it keeps a quarter of a gap — air under the descenders all the same.
// Twice the parts' reach each way: at a scale a grabbed picture holds the window's top-left share alone
// (rules-refs/app-ui.md「`grabImage(item)` は窓の絵を item の `x` / `y` で切るだけ」).
Control {
    id: root
    width: 1520
    height: 1000
    // Dark, as the window's grounds are: the ink is read off the picture against it.
    background: Rectangle {
        color: Theme.bgBase
    }

    /// A name reaching the code face's extremes on each OS: `f` and `/` the tallest, `y`, `g` and `j` the deepest.
    readonly property string name: "fly/jog"
    /// A name ending on letters written right to left: drawn in a left-to-right line, the run's first word stands at
    /// its right, its last letter at its left.
    readonly property string rightToLeftName: "feature/تطوير/إضافة-مرحلة/أخرى"
    /// How far the ink stands clear of the ground's top and foot at least, in pixels: an edge row the ink covers half
    /// of or more reads as ink on the edge. Half a pixel of slack because offscreen hinting draws the mono letters at a
    /// name's size taller than their outline (Noto Sans Mono CJK JP 12px: letters and `/` outlined at 12.4px come out
    /// 12.9px; at 14px the whole glyph stands about 0.5px higher) — the ground itself is placed off the outline
    /// (`WordFace.codeGroundReach`), never off a picture.
    readonly property real clear: 0.5

    Column {
        x: 20
        y: 20
        spacing: Theme.spaceMd
        Repeater {
            id: chips
            model: [[Theme.fontMd, Font.Normal], [Theme.fontSm, Font.Normal], [Theme.fontMd, Theme.fontWeightStrong]]
            CodeChip {
                spells: "name"
                required property var modelData
                word: root.name
                mark: "branch"
                size: modelData[0]
                weight: modelData[1]
            }
        }
        // The version git printed, in the settings: a field a reader can drag over.
        CodeChip {
            id: grabbedChip
            spells: "command"
            word: "git 2.30.0"
            grabbable: true
        }
        // A tab's worktree run, and the panel's repository line.
        NameRun {
            id: tabRun
            name: root.name
            pixelSize: Theme.fontSm
        }
        NameRun {
            id: homeRun
            name: root.name
            kind: "home"
            weight: Theme.fontWeightStrong
        }
    }
    // A notice's detail: names that fall on three lines, one under another.
    CardText {
        id: smallLines
        x: 20
        y: 250
        width: 200
        holdsNames: true
        pixelSize: Theme.fontSm
        text: "Replace origin/feature/jolly-gypsy-fly with fly/jog and keep gypsy/jig?"
        marks: [[8, "remote", undefined, 30], [44, "branch", undefined, 7], [61, "branch", undefined, 9]]
    }
    AppMenuItem {
        id: commandRow
        x: 320
        y: 20
        width: 400
        code: "apply"
    }
    AppMenuItem {
        id: sentenceRow
        x: 320
        y: 60
        width: 400
        refSentence: "%1 here"
        refName: root.name
        refTint: Theme.textPrimary
        refMark: "branch"
    }
    CardText {
        id: line
        x: 320
        y: 110
        width: 400
        holdsNames: true
        text: "Open " + root.name + " here?"
        marks: [[5, "branch", undefined, root.name.length]]
    }
    ActionButton {
        id: pushButton
        x: 320
        y: 160
        words: "push"
        code: true
    }
    // The commit button's phrase: its command and its branch are chips on a button.
    ActionButton {
        id: phraseButton
        x: 410
        y: 160
        width: 320
        words: "files to"
        phraseHead: "commit"
        phraseCount: "2"
        phraseTail: root.name
        phraseTailMark: "branch"
    }
    // A stash's message in a discard log row opened in place (`RecoverPane`): a name and nothing else, wrapping on
    // lines of its own — set in the code face alone, at spaces the lines end on.
    CardText {
        id: nameLines
        x: 320
        y: 260
        width: 120
        text: "On main: try the OAuth callback again"
        marks: [[0, "", undefined, 37]]
    }
    // Lines 16 apart, as Yu Gothic UI sets them at 12px: the offscreen database does not load that face, so the band
    // such lines leave it is given — a quarter of a gap off the middle of the gaps between the grounds of lines that
    // close, as they stand (`CardText.bandAt`).
    CodeGround {
        id: tightLine
        readonly property real pitch: 16
        wordStart: 602
        wordEnd: 638
        size: Theme.fontSm
        wordBaseline: 300
        bandTop: (WordFace.codeGroundFoot(tightLine.wordBaseline - tightLine.pitch, tightLine.size, Theme.spaceXs / 2)
                  + WordFace.codeGroundTop(tightLine.wordBaseline, tightLine.size)) / 2 + Theme.spaceXs / 4
        bandBottom: (WordFace.codeGroundFoot(tightLine.wordBaseline, tightLine.size, Theme.spaceXs / 2)
                     + WordFace.codeGroundTop(tightLine.wordBaseline + tightLine.pitch, tightLine.size)) / 2
                    - Theme.spaceXs / 4
    }
    // The name ending right to left behind its mark: a button's phrase whole and cut, and a sentence.
    ActionButton {
        id: rightToLeftPhrase
        x: 20
        y: 350
        width: 420
        words: "files to"
        phraseHead: "commit"
        phraseCount: "2"
        phraseTail: root.rightToLeftName
        phraseTailMark: "branch"
    }
    ActionButton {
        id: rightToLeftCut
        x: 460
        y: 350
        width: 280
        words: "files to"
        phraseHead: "commit"
        phraseCount: "2"
        phraseTail: root.rightToLeftName
        phraseTailMark: "branch"
    }
    CardText {
        id: rightToLeftLine
        x: 20
        y: 420
        width: 500
        text: "Remove origin/" + root.rightToLeftName.substring(8) + " here?"
        marks: [[7, "remote", undefined, root.rightToLeftName.length - 1]]
    }
    // A name ending on a figure after letters written right to left: the figure is drawn inside that run, at its
    // left (Unicode's rules W7 and N1), and the run's first word at the right.
    CardText {
        id: rightToLeftFigure
        x: 20
        y: 460
        width: 500
        text: "Remove origin/\u05D2\u05E8\u05E1\u05D4-2 here?"
        marks: [[7, "remote", undefined, 13]]
    }
    // A row of a stopped operation's card.
    OpExitRow {
        id: exitRow
        x: 320
        y: 220
        width: 400
        code: "cherry-pick --skip"
        text: "Leave this commit out"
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
    /// What paints a code ground under `item`, `CodeGround` or not: rounded, in the ground's wash.
    function isGround(item) {
        return item.radius === Theme.radiusSm && Qt.colorEqual(item.color, Theme.bgHover) && item.visible
    }
    function groundOf(item) {
        return root.find(item, root.isGround)
    }
    function groundsOf(item) {
        const found = []
        for (const child of item.children) {
            if (root.isGround(child))
                found.push(child)
            found.push(...root.groundsOf(child))
        }
        return found
    }
    /// How far the ink over `ground` stands clear of its top (`over`) and its foot (`under`), in pixels. The ground's
    /// edges are read off its geometry — offscreen draws a rectangle out to whole pixels
    /// (`QSGSoftwareInternalRectangleNode::setRect`) — and the ink off `picture`: a row's ink is how far its
    /// brightest pixel over the ground's columns stands over its darkest, against the most any row has; the first and
    /// the last rows with ink count by how much of them it covers. Off the rounded corners; a row past either edge, for
    /// ink hanging out, and no further: the next line of a text stands there.
    function clearance(picture, ground) {
        // The picture's pixels per the item's: the window's scale (`QT_SCALE_FACTOR`, a screen at 150%). The picture
        // answers its width in the item's and its pixels in its own, and holds only as much of the window as the
        // item's own box takes in its pixels (QtTest copies that box out of the scaled window).
        const s = root.Window.window.devicePixelRatio
        const at = ground.mapToItem(root, Qt.point(0, 0))
        const left = Math.ceil((at.x + Theme.radiusSm) * s)
        const right = Math.floor((at.x + ground.width - Theme.radiusSm) * s)
        const rows = []
        for (let y = Math.floor((at.y - 1) * s); y < Math.ceil((at.y + ground.height + 1) * s); y++) {
            let darkest = 255
            let brightest = 0
            for (let x = left; x < right; x++) {
                const value = Math.max(picture.red(x, y), picture.green(x, y), picture.blue(x, y))
                darkest = Math.min(darkest, value)
                brightest = Math.max(brightest, value)
            }
            rows.push({ y: y, lift: brightest - darkest })
        }
        const full = Math.max(...rows.map(row => row.lift))
        const inked = rows.filter(row => row.lift > full / 10)
        const first = inked[0]
        const last = inked[inked.length - 1]
        return { over: (first.y + 1 - first.lift / full) / s - at.y,
                 under: at.y + ground.height - (last.y + last.lift / full) / s }
    }
    /// The ground of the name behind its mark under `item`, or null.
    function markedGround(item) {
        for (const child of item.children) {
            if (child.reach !== undefined && child.marked === true && child.visible)
                return child
            const found = root.markedGround(child)
            if (found !== null)
                return found
        }
        return null
    }
    /// How far `ground` reaches past the ink over it, read from past its end (`Inked.endOver`): below 0, ink past it.
    function pastInk(picture, ground) {
        const at = ground.mapToItem(root, Qt.point(0, 0))
        const box = { left: at.x, top: at.y, right: at.x + ground.width, bottom: at.y + ground.height }
        return box.right - Inked.endOver(picture, root.Window.window.devicePixelRatio, box, ground.color, Theme.bgBase)
    }

    TestCase {
        name: "CodeGround"
        when: windowShown

        function test_the_ground_holds_the_ink_over_and_under() {
            tryVerify(() => chips.count === 3 && chips.itemAt(2).width > 0 && grabbedChip.grabbed
                            && line.codeGrounds.length > 0 && smallLines.codeGrounds.length > 0
                            && pushButton.width > 0 && phraseButton.width > 0 && exitRow.width > 0)
            const picture = grabImage(root)
            const places = [[chips.itemAt(0), "a chip"], [chips.itemAt(1), "a small chip"],
                            [chips.itemAt(2), "a strong chip"], [grabbedChip, "a chip as a field"],
                            [tabRun, "a tab's run"], [homeRun, "a strong run"], [commandRow, "a menu's command"],
                            [sentenceRow, "a name in a menu's sentence"], [line, "a name in a line of words"],
                            [smallLines, "a name in small lines of words"], [pushButton, "a toolbar button"],
                            [phraseButton, "a button's phrase"], [exitRow, "a stopped operation's way out"]]
            for (const [place, what] of places) {
                const ground = root.groundOf(place)
                verify(ground.wordBaseline !== undefined, what + ": a CodeGround")
                const air = root.clearance(picture, ground)
                verify(air.over >= root.clear, what + ": clear of the ground's top, " + air.over.toFixed(2))
                verify(air.under >= root.clear,
                       what + ": clear of the ground's foot, " + air.under.toFixed(2))
            }
        }

        /// A name on lines of its own stands each line's ground on that line's ink: the line is the code face's
        /// alone, whose ascent sets its baseline (`CardText.baselineAt`), and a line a wrap ends stops its ground at
        /// the last glyph, not past the space it broke at. Each line keeps a ground and half a gap
        /// (`CardText.namedMarkup`), so each ground is a chip's, as clear of the ink as a chip's.
        function test_a_name_on_lines_of_its_own_keeps_each_ground_on_its_ink() {
            tryVerify(() => nameLines.codeGrounds.length > 2)
            const picture = grabImage(root)
            const grounds = root.groundsOf(nameLines).sort((a, b) => a.y - b.y)
            verify(grounds.length > 2, "the name on three lines")
            const airs = grounds.map(ground => root.clearance(picture, ground))
            const said = airs.map(air => air.over.toFixed(2) + "/" + air.under.toFixed(2)).join(", ")
            verify(airs.every(air => air.over >= root.clear && air.under >= root.clear),
                   "each line's ink inside its ground, top/foot: " + said)
            for (const ground of grounds.slice(0, -1)) {
                const past = root.pastInk(picture, ground)
                verify(past >= 0 && past <= Theme.spaceXs,
                       "a wrapped line's ground " + past.toFixed(2) + " past its last glyph")
            }
            // The text reserves each line a ground and half a gap (`CardText.namedMarkup`): every line's ground as tall
            // as a chip's at its size, uncut, half a gap off the next.
            const whole = root.groundOf(chips.itemAt(0))
            compare(nameLines.pixelSize, whole.size, "the chip at the name's size")
            for (let i = 0; i < grounds.length; i++) {
                compare(grounds[i].height, whole.height, "line " + i + "'s ground whole")
                if (i > 0) {
                    const gap = grounds[i].mapToItem(root, 0, 0).y
                              - grounds[i - 1].mapToItem(root, 0, grounds[i - 1].height).y
                    verify(gap >= Theme.spaceXs / 2 - 0.01, "line " + i + "'s ground " + gap + " off the one over it")
                }
            }
        }

        /// A name behind its mark ends its ground half a gap past the ink drawn at its right (`WordFace.inkEnd`): one
        /// written left to right at its last letter, one ending on letters written right to left at the first word of
        /// that run (`WordFace.drawnLast`) — read off its last letter, it ended at the run's left end, a pixel short of
        /// the ink at its right. In a button's phrase, whole and cut, and in a sentence.
        function test_a_name_ends_its_ground_half_a_gap_past_the_ink_at_its_right() {
            const places = [[phraseButton, "a button's phrase"], [line, "a name in a line of words"],
                            [rightToLeftPhrase, "a phrase's name ending right to left"],
                            [rightToLeftCut, "a phrase's name ending right to left, cut"],
                            [rightToLeftLine, "a sentence's name ending right to left"],
                            [rightToLeftFigure, "a sentence's name ending on a figure after letters right to left"]]
            tryVerify(() => places.every(([place]) => place.width > 0 && root.markedGround(place) !== null))
            const picture = grabImage(root)
            for (const [place, what] of places) {
                const past = root.pastInk(picture, root.markedGround(place))
                verify(Math.abs(past - Theme.spaceXs / 2) <= Inked.stray(root.Window.window.devicePixelRatio, 0.5),
                       what + ": the ground ends " + past.toFixed(2) + " past the ink at its right")
            }
        }

        /// What a name draws at its right end, by Unicode's bidirectional rules in a line written left to right: its
        /// last character, or the first letter of the run written right to left it ends on, joined to its word —
        /// figures ending that run drawn inside it, a sign after them on the line's side.
        function test_what_a_name_draws_at_its_right_end() {
            compare(WordFace.drawnLast("fix/\u65E5\u672C\u8A9E"), "\u8A9E", "Japanese: its last character")
            compare(WordFace.drawnLast("origin/abc-2"), "2", "a figure after Latin")
            compare(WordFace.drawnLast("origin/\u05D2\u05E8\u05E1\u05D4"), "\u05D2\u200D",
                    "Hebrew: the run's first letter, its word going on")
            compare(WordFace.drawnLast("origin/\u05D2\u05E8\u05E1\u05D4-2"), "\u05D2\u200D",
                    "a figure after Hebrew: drawn at the run's left")
            compare(WordFace.drawnLast("origin/\u05D2\u05E8\u05E1\u05D4-2026-12-15"), "\u05D2\u200D",
                    "a date after Hebrew: the same")
            compare(WordFace.drawnLast("origin/\u05D2\u05E8\u05E1\u05D4."), ".", "a sign after Hebrew: the line's side")
            compare(WordFace.drawnLast("fix/\u05D2"), "\u05D2", "a word of one letter: the letter alone")
        }
        /// …and what it draws at its left end: its first character, or what the run written right to left it opens
        /// on draws at its left — its last letter, joined to its word, or the figures closing it, their first digit.
        function test_what_a_name_draws_at_its_left_end() {
            compare(WordFace.drawnFirst("fix/\u65E5\u672C\u8A9E"), "f", "Latin: its first character")
            compare(WordFace.drawnFirst("\u062A\u0637\u0648\u064A\u0631/x"), "\u200D\u0631",
                    "Arabic: the run's last letter, joined to its word")
            compare(WordFace.drawnFirst("\u05D0\u05D1 \u05D2\u05D3/x"), "\u200D\u05D3",
                    "two Hebrew words: the last word's last letter")
            compare(WordFace.drawnFirst("\u05D2\u05E8\u05E1\u05D4-2/x"), "2",
                    "a figure closing the run: drawn at its left")
            compare(WordFace.drawnFirst("\u05D2\u05E8\u05E1\u05D4 12 x"), "1", "a number closing it: its first digit")
            compare(WordFace.drawnFirst("\u05D2/x"), "\u05D2", "a word of one letter: the letter alone")
            compare(WordFace.drawnFirst("-\u05D2\u05E8\u05E1\u05D4"), "-", "a sign ahead of the run: the line's side")
        }

        /// A button's word and a name on a line of its own stand on a ground whose top is a chip's and whose foot
        /// stands a quarter of a gap higher (`CodeGround.use` "button" / "alone") — the button's own word, the chips of
        /// its phrase and a name's run alike. Read against the word's baseline, at one size.
        function test_a_short_foot_keeps_a_quarter_gap_under_its_word() {
            tryVerify(() => pushButton.width > 0 && phraseButton.width > 0 && chips.count === 3
                            && chips.itemAt(0).width > 0 && homeRun.width > 0)
            const reach = ground => {
                const baseline = ground.parent.mapToItem(root, Qt.point(0, ground.wordBaseline)).y
                const top = ground.mapToItem(root, Qt.point(0, 0)).y
                return { over: baseline - top, under: top + ground.height - baseline }
            }
            const chip = root.groundOf(chips.itemAt(0))
            for (const [button, what] of [[pushButton, "a button's word"], [phraseButton, "a button's phrase"],
                                          [homeRun, "a name's run"]]) {
                const ground = root.groundOf(button)
                compare(ground.size, chip.size, what + ": one size")
                fuzzyCompare(reach(ground).over, reach(chip).over, 0.5, what + ": the top over the baseline")
                fuzzyCompare(reach(ground).under, reach(chip).under - Theme.spaceXs / 4, 0.5,
                             what + ": the foot under the baseline")
            }
        }

        /// Names that fall on lines one under another keep their grounds apart: none taller than the lines' pitch less
        /// half a gap, so half a gap stands between one line's ground and the next's — and where the lines stand as
        /// close as Yu Gothic UI sets them, too.
        function test_a_texts_lines_keep_their_grounds_apart() {
            tryVerify(() => smallLines.codeGrounds.length > 2 && smallLines.laidLines.length > 2)
            const grounds = root.groundsOf(smallLines).sort((a, b) => a.y - b.y)
            verify(grounds.length > 2, "names on three lines")
            // The lines' pitch as the field lays them out: where it answers each line's first character.
            const lines = smallLines.laidLines
            let pitch = Infinity
            for (let i = 1; i < lines.length; i++)
                pitch = Math.min(pitch, lines[i].charTop - lines[i - 1].charTop)
            for (const ground of grounds) {
                verify(ground.height <= pitch - Theme.spaceXs / 2,
                       "a ground " + ground.height + " tall in lines " + pitch.toFixed(2) + " apart")
            }
            for (let i = 1; i < grounds.length; i++) {
                const above = grounds[i - 1]
                if (grounds[i].y - above.y < 1)
                    continue
                const gap = grounds[i].y - (above.y + above.height)
                verify(gap >= Theme.spaceXs / 2, "a line's ground " + gap.toFixed(2) + " from the one above")
            }
            verify(tightLine.height > 0 && tightLine.height <= tightLine.pitch - Theme.spaceXs / 2,
                   "a ground " + tightLine.height + " tall in lines " + tightLine.pitch + " apart")
        }
    }
}
