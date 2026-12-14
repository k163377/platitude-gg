import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui

// A name's ground where its letters are drawn, whichever way they are written (`CardText.drawnSpan`): Arabic and
// Hebrew runs inside a name stand right to left, a name of them wraps, and a sentence opening with one is still the
// window's English, set left to right (`CardText.namedMarkup`). Read off the picture: every ground has the name's ink
// on it and none across either end — a ground cut short through the letters has ink at its edge — and each mark
// stands in its room ahead of its name. Each name has a word space after it: a sign set against a name (`name?`)
// stands under the half gap its ground hangs past the name's ink, as it does after any name. A wrapped name's second
// line is the hard case: its first character in the text is drawn at the line's right, its letters from the left.
Control {
    id: root
    width: 520
    height: 560
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd
    background: Rectangle {
        color: Theme.bgBase
    }

    readonly property string arabicName: "origin/تطوير/إضافة-مرحلة/أخرى"
    readonly property string hebrewName: "origin/ענף-חדש"
    readonly property string longName: "feature/تطوير-الواجهة/إضافة-مرحلة-جديدة/أخرى-طويلة"
    /// The sentences: their words, their marks `[at, kind, colour, length]`, and the width each is set at.
    readonly property var cases: [
        { tag: "an Arabic run in a name, wrapped", width: 168, text: "Remove " + root.arabicName + " here?",
          marks: [[7, "remote", undefined, root.arabicName.length]] },
        { tag: "an Arabic run in a name, on one line", width: 420, text: "Remove " + root.arabicName + " here?",
          marks: [[7, "remote", undefined, root.arabicName.length]] },
        { tag: "a name opening with Arabic", width: 420, text: "Remove تطوير/x here?",
          marks: [[7, "branch", undefined, 7]] },
        { tag: "a sentence opening with the name", width: 420, text: "تطوير/x has no commits yet",
          marks: [[0, "branch", undefined, 7]] },
        { tag: "a Hebrew name beside a Latin one", width: 420, text: "Move " + root.hebrewName + " onto main",
          marks: [[5, "remote", undefined, root.hebrewName.length], [11 + root.hebrewName.length, "branch",
                                                                      undefined, 4]] },
        { tag: "a long Arabic name over three lines", width: 150, text: "Delete " + root.longName + " now?",
          marks: [[7, "branch", undefined, root.longName.length]] },
    ]

    Column {
        x: 10
        y: 10
        spacing: 16
        Repeater {
            id: cards
            model: root.cases
            CardText {
                required property var modelData
                width: modelData.width
                text: modelData.text
                marks: modelData.marks
            }
        }
    }

    /// Every item under `item` the test holds true of, in the tree's order.
    function findAll(item, holds) {
        const found = []
        for (const child of item.children) {
            if (holds(child))
                found.push(child)
            found.push(...root.findAll(child, holds))
        }
        return found
    }
    /// `item`'s box in the root's coordinates.
    function box(item) {
        const at = item.mapToItem(root, Qt.point(0, 0))
        return { left: at.x, top: at.y, right: at.x + item.width, bottom: at.y + item.height }
    }
    /// How many pixels of ink — text or a mark, brighter than any ground — stand in `area` of the picture, in the
    /// root's coordinates.
    function inkIn(picture, area) {
        const s = root.Window.window.devicePixelRatio
        let inked = 0
        for (let x = Math.ceil(area.left * s); x < Math.floor(area.right * s); x++) {
            for (let y = Math.ceil(area.top * s); y < Math.floor(area.bottom * s); y++) {
                if (Math.max(picture.red(x, y), picture.green(x, y), picture.blue(x, y)) > 120)
                    inked++
            }
        }
        return inked
    }

    TestCase {
        name: "CardBidi"
        when: windowShown

        function initTestCase() {
            tryVerify(() => cards.count === root.cases.length
                            && cards.itemAt(cards.count - 1).codeGrounds.length > 2)
        }

        /// Each ground holds its piece of the name: ink on it, none across its ends; a piece per line the name takes.
        function test_each_ground_holds_its_letters_data() {
            return root.cases.map((c, i) => ({ tag: c.tag, at: i }))
        }
        function test_each_ground_holds_its_letters(data) {
            const card = cards.itemAt(data.at)
            const picture = grabImage(root)
            const grounds = root.findAll(card, item => item.wordBaseline !== undefined && item.visible)
            compare(grounds.length, card.codeGrounds.length, "a ground per piece of a name")
            for (const ground of grounds) {
                const b = root.box(ground)
                const where = "the ground at " + b.left.toFixed(1) + "–" + b.right.toFixed(1) + ", " + b.top
                verify(b.right - b.left > Theme.fontMd, where + ": wider than a letter")
                verify(root.inkIn(picture, b) > 20, where + ": the name's letters on it")
                compare(root.inkIn(picture, { left: b.left, right: b.left + 1.5, top: b.top, bottom: b.bottom }), 0,
                        where + ": no ink across its head")
                compare(root.inkIn(picture, { left: b.right - 1.5, right: b.right, top: b.top, bottom: b.bottom }), 0,
                        where + ": no ink across its end")
            }
        }

        /// Each mark stands in its room ahead of its name, read off the picture: with the mark taken away its box holds
        /// no letter, and with it drawn the name's letters follow it within a gap.
        function test_each_mark_stands_in_its_room_data() {
            return root.cases.map((c, i) => ({ tag: c.tag, at: i }))
        }
        function test_each_mark_stands_in_its_room(data) {
            const card = cards.itemAt(data.at)
            const marks = root.findAll(card, item => item.set === "sign" && item.kind !== undefined && item.visible)
            compare(marks.length, root.cases[data.at].marks.length, "a mark per name")
            const drawn = grabImage(root)
            for (const mark of marks)
                mark.visible = false
            const bare = grabImage(root)
            for (const mark of marks)
                mark.visible = true
            for (let i = 0; i < marks.length; i++) {
                const b = root.box(marks[i])
                verify(root.inkIn(drawn, b) > 0, "mark " + i + " drawn")
                compare(root.inkIn(bare, b), 0, "mark " + i + ": no letter under it")
                const after = { left: b.right, right: b.right + Theme.spaceSm, top: b.top, bottom: b.bottom }
                verify(root.inkIn(bare, after) > 0, "mark " + i + ": its name's letters right after it")
            }
        }

        /// A sentence opening with a name written right to left stays the window's English: the name whole at the
        /// line's head, the words after it to its right.
        function test_a_sentence_opening_with_a_name_reads_left_to_right() {
            const card = cards.itemAt(3)
            compare(card.codeGrounds.length, 1, "the name in one piece")
            const name = card.codeGrounds[0]
            const has = card.charRect(card.seatRoom.length + 7 + 1)
            verify(has.x > name.end, "`has` at " + has.x + " right of the name ending at " + name.end)
            verify(name.seat < 1, "the name's room at the line's head: " + name.seat)
        }
    }
}
