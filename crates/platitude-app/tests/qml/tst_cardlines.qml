import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui

// The lines of one sentence stand apart by their own faces (`CardText.laidLines`): a line of a name's Japanese is set
// in the face the code face falls back to, taller than a line of its Latin, and a line of words beside a name taller
// again (Noto Sans JP and Cascadia Mono, 14px on Windows: 20, 19, 16, 20; Ubuntu's Noto Sans Mono CJK JP sets them
// all alike). A name's ground stands on its own line's baseline (`CardText.lineBaselines`) and holds that line's ink —
// read off the picture, over and under the ground and in the rows past it as far as halfway to the next line's
// ground, where ink that crossed the ground's edge stands on the card. Read as one height shared out among the lines,
// the ground on a line of Japanese stands two pixels over its ink, and the ink crosses its foot; read with the space a
// line breaks at, a name's last line before the words it broke from stands on the words' ascent, a pixel or more
// under its own (`CardText.lineRuns`).
// Twice the parts' reach each way: at a scale a grabbed picture holds the window's top-left share alone
// (rules-refs/app-ui.md「`grabImage(item)` は窓の絵を item の `x` / `y` で切るだけ」).
Control {
    id: root
    width: 1400
    height: 2200
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd
    // Dark, as the window's grounds are: the ink is read off the picture against it.
    background: Rectangle {
        color: Theme.bgBase
    }

    readonly property string name: "dir/directory/alpha/日本語のパスにファイル/dir/anotherdir/anotherdir/longword/file.txt"
    /// The sentences, each with the name in it: the width, the step and the weight it is set at.
    readonly property var cases: [
        { width: 218, size: Theme.fontMd, weight: Font.Normal },
        { width: 180, size: Theme.fontMd, weight: Font.Normal },
        { width: 218, size: Theme.fontMd, weight: Theme.fontWeightStrong },
        { width: 200, size: Theme.fontSm, weight: Font.Normal },
        { width: 260, size: Theme.fontLg, weight: Font.Normal },
        // The name's last line ends on the space before `here?`, which the next line takes.
        { width: 150, size: Theme.fontMd, weight: Font.Normal },
        { width: 120, size: Theme.fontSm, weight: Font.Normal },
    ]

    Column {
        x: 10
        y: 10
        spacing: 12
        Repeater {
            id: cards
            model: root.cases
            CardText {
                required property var modelData
                width: modelData.width
                pixelSize: modelData.size
                weight: modelData.weight
                text: "Remove " + root.name + " here?"
                marks: [[7, "file", undefined, root.name.length]]
            }
        }
    }

    function groundsOf(item) {
        const found = []
        const walk = node => {
            for (const child of node.children) {
                if (child.wordBaseline !== undefined && child.visible)
                    found.push(child)
                walk(child)
            }
        }
        walk(item)
        return found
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
    /// The brightest channel of a pixel.
    function value(picture, x, y) {
        return Math.max(picture.red(x, y), picture.green(x, y), picture.blue(x, y))
    }
    /// How far the ink over `ground` stands inside its top and its foot (negative: past it), read across the ground's
    /// straight run and the rows past it — half a gap, or halfway to a ground of the next line standing closer:
    /// further, the ink is that line's — counting a row inked where its brightest pixel rises a tenth of the way to
    /// the ink's full brightness over the row's darkest.
    function reachOf(picture, ground, grounds) {
        // The picture's pixels per the item's: the window's scale (`QT_SCALE_FACTOR`, a screen at 150%). The picture
        // answers its width in the item's and its pixels in its own, and holds only as much of the window as the
        // item's own box takes in its pixels (QtTest copies that box out of the scaled window).
        const s = root.Window.window.devicePixelRatio
        const at = ground.mapToItem(root, Qt.point(0, 0))
        const left = Math.ceil((at.x + Theme.radiusSm) * s)
        const right = Math.floor((at.x + ground.width - Theme.radiusSm) * s)
        const top = Math.round(at.y)
        const bottom = Math.round(at.y + ground.height)
        let over = Theme.spaceXs / 2
        let under = Theme.spaceXs / 2
        for (const other of grounds) {
            const them = other.mapToItem(root, Qt.point(0, 0))
            if (them.x >= at.x + ground.width || them.x + other.width <= at.x)
                continue
            if (Math.round(them.y + other.height) <= top)
                over = Math.min(over, Math.floor((top - Math.round(them.y + other.height)) / 2))
            if (Math.round(them.y) >= bottom)
                under = Math.min(under, Math.floor((Math.round(them.y) - bottom) / 2))
        }
        const rows = []
        for (let y = Math.floor((top - over) * s); y < Math.ceil((bottom + under) * s); y++) {
            let darkest = 255
            let brightest = 0
            for (let x = left; x < right; x++) {
                darkest = Math.min(darkest, root.value(picture, x, y))
                brightest = Math.max(brightest, root.value(picture, x, y))
            }
            rows.push({ y: y, lift: brightest - darkest })
        }
        const full = Math.max(...rows.map(row => row.lift))
        const inked = rows.filter(row => row.lift > full / 10)
        const first = inked[0]
        const last = inked[inked.length - 1]
        return { over: (first.y + 1 - first.lift / full) / s - at.y,
                 under: at.y + ground.height - (last.y + last.lift / full) / s, rows: inked.length }
    }

    TestCase {
        name: "CardLines"
        when: windowShown

        function initTestCase() {
            tryVerify(() => cards.count === root.cases.length
                            && cards.itemAt(cards.count - 1).codeGrounds.length > 1)
        }

        /// The laid lines are the field's: as many as it counts, one after another over the whole text, every
        /// character of a line standing on it where the field puts it — and they run down the card one under another,
        /// each from its top to the next one's, the first from the field's top, the room kept over each line for a
        /// name's ground inside its own (`CardText.setsName`: each line a name's ground and half a gap tall at least).
        /// The card holds the foot of the ground under its last line (`CardText.nameFootRoom`), and its baseline is
        /// its first line's.
        function test_the_lines_run_down_the_card() {
            for (let i = 0; i < cards.count; i++) {
                const card = cards.itemAt(i)
                const lines = card.laidLines
                const said = JSON.stringify(card.modelData) + " " + JSON.stringify(lines)
                verify(lines.length > 2, said + ": the sentence wraps")
                compare(lines.length, card.lineCount, said + ": a laid line per line the field counts")
                const field = root.find(card, item => item.positionToRectangle !== undefined && item.length > 0)
                compare(lines[0].top, 0, said + ": the first line from the field's top, its room over it inside it")
                fuzzyCompare(card.baselineOffset, card.lineBaselines[0], 0.5, said + ": the first line's baseline")
                let top = lines[0].top
                let from = 0
                for (const line of lines) {
                    compare(line.from, from, said + ": each line from where the last one ended")
                    compare(line.top, top, said + ": each line under the last")
                    verify(line.height > 0, said + ": a line has a height")
                    for (let at = line.from; at < line.to; at++) {
                        const y = field.positionToRectangle(at).y
                        verify(y >= line.top - 0.5 && y < line.top + line.height - 0.5,
                               said + ": the character at " + at + " stands at " + y + ", on its line")
                    }
                    top += line.height
                    from = line.to
                }
                compare(from, field.length, said + ": the lines hold the whole text")
                const feet = root.groundsOf(card).map(ground => ground.mapToItem(card, 0, ground.height).y)
                verify(Math.max(...feet) <= card.height + 0.01, said + ": the card holds its grounds' feet, "
                       + Math.max(...feet) + " in " + card.height)
            }
        }

        /// A press on a line takes the characters under it, in the room the line keeps over its words for a name's
        /// ground too (`CardText.setsName`): the field places a point by a line's words alone, and took a press in
        /// the room for the line's start. So does a sweep come in from over the card and from under it
        /// (`anchorFrom`, `extendFrom`): the first line's room, and past the last line.
        function test_a_press_over_a_lines_words_takes_them() {
            const card = cards.itemAt(0)
            const field = root.find(card, item => item.positionToRectangle !== undefined && item.length > 0)
            const lines = card.laidLines
            const xOf = at => field.positionToRectangle(at).x + 1
            let roomed = 0
            for (const line of lines) {
                if (line.to - line.from < 3)
                    continue
                const said = JSON.stringify(line)
                if (line.charTop - line.top >= 2)
                    roomed++
                const y = line.top + 1
                mousePress(card, xOf(line.from + 1), y)
                mouseMove(card, xOf(line.to - 1), y)
                mouseRelease(card, xOf(line.to - 1), y)
                compare(card.selected, field.getText(line.from + 1, line.to - 1), said + ": pressed at the line's top")
            }
            verify(roomed > 0, "a line keeps room over its words")
            // A double press there takes the word the field takes for a press on it, and Shift extends a selection
            // from where it was anchored.
            const named = lines[1]
            const middle = Math.floor((named.from + named.to) / 2)
            field.cursorPosition = middle
            field.selectWord()
            const word = field.selectedText
            field.deselect()
            verify(word !== "", "a word in the line")
            mouseDoubleClickSequence(card, xOf(middle), named.top + 1)
            compare(card.selected, word, "double pressed at the line's top")
            mousePress(card, xOf(named.from + 1), named.top + 1)
            mouseRelease(card, xOf(named.from + 1), named.top + 1)
            mousePress(card, xOf(named.to - 1), named.top + 1, Qt.LeftButton, Qt.ShiftModifier)
            mouseRelease(card, xOf(named.to - 1), named.top + 1, Qt.LeftButton, Qt.ShiftModifier)
            compare(card.selected, field.getText(named.from + 1, named.to - 1), "extended with Shift at the line's top")
            for (const [line, y, what] of [[lines[0], -4, "over the card"],
                                           [lines[lines.length - 1], card.height + 4, "under the card"]]) {
                card.anchorFrom(card, Qt.point(xOf(line.from + 1), y))
                card.extendFrom(card, Qt.point(xOf(line.to - 1), y))
                compare(card.selected, field.getText(line.from + 1, line.to - 1), "swept from " + what)
            }
            // The selection's own colours would read as ink to the cases after.
            field.deselect()
        }

        /// Every line's ground holds that line's ink, over and under, and no ink stands in the rows past it.
        function test_every_lines_ground_holds_its_ink() {
            const picture = grabImage(root)
            for (let i = 0; i < cards.count; i++) {
                const card = cards.itemAt(i)
                const said = JSON.stringify(card.modelData)
                const grounds = root.groundsOf(card)
                compare(grounds.length, card.codeGrounds.length, said + ": a ground per line of the name")
                for (const ground of grounds) {
                    const reach = root.reachOf(picture, ground, grounds.filter(other => other !== ground))
                    const where = said + ", the ground at " + ground.y + " (" + ground.height + " tall)"
                    verify(reach.rows > 0, where + ": ink over it")
                    verify(reach.over >= 0, where + ": the ink inside its top, " + reach.over.toFixed(2))
                    verify(reach.under >= 0, where + ": the ink inside its foot, " + reach.under.toFixed(2))
                }
            }
        }
    }
}
