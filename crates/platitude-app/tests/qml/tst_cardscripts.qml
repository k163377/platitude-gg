import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui

// A card's lines whatever the words are written in (`CardText.laidLines`): Latin, Japanese, Arabic, Hebrew and the
// two directions mixed, wrapped by the width, broken by newlines, with an empty line between and after. The lines are
// the field's — as many as it counts, one after another over the whole text, every character on the line the field
// stands it on, the card as tall as they are — and the cap keeps whole lines of them, by count (`capRows`) or by room
// (`capHeight`), on the commit card as the graph opens it (`CommitHoverCard`: the body 255px wide, four lines). A
// right-to-left paragraph stands its lines on the right with their ends at the left edge: read off the left edge, the
// end of one line was taken for the start of the next and every other line went uncounted, a body wrapped to seven
// lines shown whole under its cut mark (140px for 80). The lines a cap keeps are read off the field position by
// position, apart from the card's own search.
Control {
    id: root
    width: 900
    height: 1500
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd
    background: Rectangle {
        color: Theme.bgBase
    }

    readonly property string latin: "A paragraph of plain words long enough to wrap over several lines of the card, "
                                    + "set at the width the commit card gives its body."
    readonly property string japanese: "これは日本語の文章で、カードの幅で何行かに折り返されることを確かめるための例です。"
    readonly property string arabic: "هذا نص تجريبي باللغة العربية يمتد على عدة أسطر داخل البطاقة حتى نرى كيف تتراص"
    readonly property string hebrew: "זהו טקסט ניסיון בעברית שנמשך על פני כמה שורות בתוך הכרטיס כדי לראות איך הן נערמות"
    /// A body of seven lines, each its own paragraph, the two right-to-left scripts in turn.
    readonly property string seven: ["السطر الأول من الرسالة", "השורה השנייה של ההודעה", "السطر الثالث من الرسالة",
                                     "השורה הרביעית של ההודעה", "السطر الخامس من الرسالة", "השורה השישית של ההודעה",
                                     "السطر السابع من الرسالة"].join("\n")
    /// One paragraph of the two right-to-left scripts, wrapped to seven lines and more at the body's width.
    readonly property string wrapped: [root.arabic, root.hebrew, root.arabic, root.hebrew].join(" ")
    readonly property string arabicName: "origin/تطوير/إضافة-مرحلة/أخرى"
    /// The sentences, each at a width: the words, and the marks of the names in them where they set any.
    readonly property var cases: [
        { tag: "Latin, wrapped", width: 255, text: root.latin },
        { tag: "Japanese, wrapped", width: 255, text: root.japanese },
        { tag: "Arabic, wrapped", width: 255, text: root.arabic },
        { tag: "Hebrew, wrapped", width: 255, text: root.hebrew },
        { tag: "Latin with Arabic in it", width: 255,
          text: "Merge the " + "تحديث الواجهة الرئيسية" + " branch into main before the release of version 2.4" },
        { tag: "Arabic with Latin in it", width: 255,
          text: "دمج فرع feature/login في main قبل إصدار النسخة 2.4 من التطبيق ثم اختبار كل شيء" },
        { tag: "newlines, an empty line and a closing newline", width: 400,
          text: "first line\nsecond line\n\nfourth line, after an empty one\n" },
        { tag: "an opening newline", width: 400, text: "\nthe words start on the second line" },
        { tag: "right-to-left paragraphs, an empty one and a closing newline", width: 255,
          text: root.seven.replace("\nהשורה הרביעית", "\n\nהשורה הרביעית") + "\n" },
        { tag: "a name in Arabic among words", width: 168, text: "Remove " + root.arabicName + " here?",
          marks: [[7, "remote", undefined, root.arabicName.length]] },
        { tag: "a named sentence broken by newlines", width: 220,
          text: "Remove dir/a.txt\nand " + "دليل/ملف.txt" + " too\n",
          marks: [[7, "file", undefined, 9], [21, "file", undefined, 12]] },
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
                text: modelData.text
                marks: modelData.marks !== undefined ? modelData.marks : []
            }
        }
        // The cap over the seven paragraphs and over the wrapped one: by count, by room, and a count more than the
        // lines.
        Repeater {
            id: capped
            model: [root.seven, root.wrapped]
            Column {
                required property string modelData
                readonly property alias byRows: byRows
                readonly property alias byRoom: byRoom
                readonly property alias shortOfRows: shortOfRows
                spacing: 12
                CardText {
                    id: byRows
                    width: 255
                    text: modelData
                    capRows: 4
                }
                CardText {
                    id: byRoom
                    width: 255
                    text: modelData
                }
                CardText {
                    id: shortOfRows
                    width: 255
                    text: modelData
                    capRows: 20
                }
            }
        }
    }

    CommitHoverCard {
        id: commitCard
        x: 400
        y: 10
        textWidth: 255
        subject: "Translate the welcome page"
        body: root.wrapped
        author: "Someone"
        authorTime: 1790751420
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
    function fieldOf(card) {
        return root.find(card, item => item.positionToRectangle !== undefined && item.getText !== undefined)
    }
    /// The tops of the lines `field` lays its text out in, read position by position: one per line, top to bottom.
    function topsOf(field) {
        const tops = []
        for (let at = 0; at <= field.length; at++) {
            const y = field.positionToRectangle(at).y
            if (tops.length === 0 || y > tops[tops.length - 1] + 0.5)
                tops.push(y)
        }
        return tops
    }

    TestCase {
        name: "CardScripts"
        when: windowShown

        function initTestCase() {
            tryVerify(() => cards.count === root.cases.length && capped.count === 2
                            && capped.itemAt(1).byRows.height > 0)
        }

        /// The laid lines are the field's: as many as it counts, one after another over the whole text, every
        /// character of a line standing on it where the field puts it, and the card as tall as they are.
        function test_the_lines_are_the_fields_data() {
            return root.cases.map((c, i) => ({ tag: c.tag, at: i }))
        }
        function test_the_lines_are_the_fields(data) {
            const card = cards.itemAt(data.at)
            const field = root.fieldOf(card)
            const lines = card.laidLines
            const said = JSON.stringify(lines)
            verify(card.lineCount > 1, "the words take more than a line: " + card.lineCount)
            compare(lines.length, card.lineCount, "a laid line per line the field counts: " + said)
            let top = lines[0].top
            let from = 0
            for (const line of lines) {
                compare(line.from, from, "each line from where the last one ended: " + said)
                compare(line.top, top, "each line under the last: " + said)
                verify(line.height > 0, "a line has a height: " + said)
                for (let at = line.from; at < Math.max(line.to, line.from + 1) && at <= field.length; at++) {
                    const y = field.positionToRectangle(at).y
                    verify(y >= line.top - 0.5 && y < line.top + line.height - 0.5,
                           "the character at " + at + " stands at " + y + ", on its line: " + said)
                }
                top += line.height
                from = line.to
            }
            compare(from, field.length, "the lines hold the whole text: " + said)
            const end = field.positionToRectangle(field.length)
            verify(end.y + end.height <= card.height + 0.5, "the card holds its last line's letters: " + said)
        }

        /// The cap keeps whole lines: four by count, as many as the room holds whole, and every line where the count
        /// is more than the body has.
        function test_the_cap_keeps_whole_lines_data() {
            return [{ tag: "seven paragraphs", at: 0 }, { tag: "one paragraph wrapped", at: 1 }]
        }
        function test_the_cap_keeps_whole_lines(data) {
            const set = capped.itemAt(data.at)
            const tops = root.topsOf(root.fieldOf(set.byRows))
            verify(tops.length >= 7, "the body takes seven lines or more: " + tops.length)
            compare(set.byRows.lineCount, tops.length, "the field counts them all")
            fuzzyCompare(set.byRows.height, tops[4], 0.01, "four lines by count")
            verify(set.byRows.clipped, "the rest is cut")
            compare(set.byRows.lastKeptLine.top, tops[3], "the cut mark on the fourth")

            set.byRoom.capHeight = tops[3] + (tops[4] - tops[3]) / 2
            tryVerify(() => set.byRoom.clipped)
            fuzzyCompare(set.byRoom.height, tops[3], 0.01, "three lines whole in three and a half lines' room")
            compare(set.byRoom.lastKeptLine.top, tops[2], "the cut mark on the third")
            set.byRoom.capHeight = 0

            verify(!set.shortOfRows.clipped, "a count past the lines cuts nothing")
            fuzzyCompare(set.shortOfRows.height, root.fieldOf(set.shortOfRows).contentHeight, 0.01, "all shown")
        }

        /// The commit card as the graph opens it: a body wrapped to seven lines and more shows four, the cut mark on
        /// the fourth's baseline at its end.
        function test_the_commit_card_shows_four_lines_of_seven() {
            commitCard.open()
            tryCompare(commitCard, "opened", true)
            const body = root.find(commitCard.contentItem, item => item.laidLines !== undefined
                                                                   && item.text === root.wrapped)
            verify(body !== null, "the body's field")
            tryVerify(() => body.lineCount >= 7)
            const tops = root.topsOf(root.fieldOf(body))
            const topOf = n => tops[n]
            fuzzyCompare(body.height, topOf(4), 0.01, "four lines of the body")
            verify(commitCard.messageCut, "the card says the message was cut")
            const mark = root.find(body, item => String(item).startsWith("CutMark"))
            verify(mark !== null && mark.visible, "the cut mark stands")
            const markAt = mark.mapToItem(body, 0, mark.baselineOffset)
            verify(markAt.y > topOf(3) && markAt.y < topOf(4),
                   "the mark's baseline on the fourth line: " + markAt.y + " in " + topOf(3) + "–" + topOf(4))
            fuzzyCompare(mark.mapToItem(body, 0, 0).x, 0, 1, "at the end of a line of Arabic, its left")
            commitCard.close()
            tryCompare(commitCard, "visible", false)
        }
    }
}
