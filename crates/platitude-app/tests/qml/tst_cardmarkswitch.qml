import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui

// A sentence's names and their marks change with the sentence (`CardText.seated`): from none to one to several and
// back, the same count with other names, the same names with other kinds, a name with no mark, a name cut at the
// ceiling — the field draws the new sentence, each new mark stands in the room in front of its own name, and nothing
// throws on the way. The sentence and its marks are two properties, set one after the other in either order, and
// everything read off the marks answers in between: read apart, a reader of one list past the end of another threw
// (a notice going from two names to none — `tst_reportdress`).
Control {
    id: root
    width: 760
    height: 200
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd

    readonly property string longName:
        "feature/" + "a-branch-name-long-enough-to-be-cut-in-its-middle-".repeat(2) + "end"
    /// The sentences, each in parts: words, and `[name, kind]` for a name (kind empty for a name with no mark).
    readonly property var sentences: ({
        "none": ["Nothing is named here"],
        "one": ["Delete ", ["feature/one", "branch"], "?"],
        "two": ["Move ", ["main", "branch"], " onto ", ["origin/topic", "remote"], " now"],
        "two, other names": ["Move ", ["develop/yet", "branch"], " onto ", ["upstream/x", "remote"], " now"],
        "two, other kinds": ["Move ", ["main", "tag"], " onto ", ["origin/topic", "stash"], " now"],
        "three": ["Put ", ["a.txt", "file"], ", ", ["b dir/c.txt", "file"], " and ", ["plain", ""], " back"],
        "cut": ["Delete ", [root.longName, "branch"], "?"],
    })

    CardText {
        id: card
        x: 10
        y: 10
        width: 740
        holdsNames: true
    }

    /// `parts` as the card takes it: its text, its marks (`CardText.marks`) and its names.
    function sentenceOf(parts) {
        let text = ""
        const marks = []
        const names = []
        for (const part of parts) {
            if (typeof part === "string") {
                text += part
                continue
            }
            marks.push([text.length, part[1], undefined, part[0].length])
            names.push({ name: part[0], kind: part[1] })
            text += part[0]
        }
        return { text: text, marks: marks, names: names }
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
    /// The marks the card draws, left to right.
    function drawnMarks() {
        const found = []
        const walk = node => {
            for (const child of node.children) {
                if (child.set === "sign" && child.kind !== undefined && child.visible)
                    found.push(child)
                walk(child)
            }
        }
        walk(card)
        return found.sort((a, b) => a.x - b.x)
    }

    TestCase {
        name: "CardMarkSwitch"
        when: windowShown

        /// The card as it stands, against `want`: why it is not that sentence yet, or "" once it is.
        function unlike(want) {
            const field = root.find(card, item => item.positionToRectangle !== undefined && item.getText !== undefined)
            if (field === null)
                return "no field"
            if (card.markRooms.length !== want.marks.length || card.nameSpans.length !== want.marks.length)
                return "a room and a span per mark: " + card.markRooms.length + ", " + card.nameSpans.length
            const marked = want.names.filter(name => name.kind !== "")
            const drawn = root.drawnMarks()
            if (drawn.length !== marked.length)
                return "a mark drawn per marked name: " + drawn.length + " of " + marked.length
            let m = 0
            for (let i = 0; i < want.names.length; i++) {
                const name = want.names[i].name
                const span = card.nameSpans[i]
                const shown = field.getText(span[0], span[1])
                const cut = name.length > Theme.nameMaxChars
                if (!cut && shown !== name)
                    return "name " + i + " drawn as " + JSON.stringify(shown)
                if (cut && !(shown.indexOf("…") > 0 && name.startsWith(shown.split("…")[0])
                             && name.endsWith(shown.split("…")[1])))
                    return "the cut name " + i + " drawn as " + JSON.stringify(shown)
                if (want.names[i].kind === "")
                    continue
                const mark = drawn[m++]
                if (mark.kind !== want.names[i].kind)
                    return "mark " + i + " is a " + mark.kind + ", not a " + want.names[i].kind
                const head = card.charRect(span[0]).x
                if (Math.abs(mark.x + mark.width - head) > 1)
                    return "mark " + i + " ends at " + (mark.x + mark.width) + ", its name begins at " + head
            }
            card.selectAll()
            const copied = card.copiedText()
            card.deselect()
            if (want.names.every(name => name.name.length <= Theme.nameMaxChars) && copied !== want.text)
                return "copied as " + JSON.stringify(copied)
            return ""
        }

        function test_the_marks_change_with_the_sentence_data() {
            const keys = Object.keys(root.sentences)
            const rows = []
            for (const from of keys) {
                for (const to of keys) {
                    if (from === to)
                        continue
                    rows.push({ tag: from + " to " + to + ", words first", from: from, to: to, wordsFirst: true })
                    rows.push({ tag: from + " to " + to + ", marks first", from: from, to: to, wordsFirst: false })
                }
            }
            return rows
        }
        function test_the_marks_change_with_the_sentence(data) {
            failOnWarning(/TypeError|ReferenceError/)
            const from = root.sentenceOf(root.sentences[data.from])
            const to = root.sentenceOf(root.sentences[data.to])
            card.marks = []
            card.text = from.text
            card.marks = from.marks
            tryVerify(() => unlike(from) === "", undefined, "the first sentence first: " + unlike(from))
            if (data.wordsFirst) {
                card.text = to.text
                card.marks = to.marks
            } else {
                card.marks = to.marks
                card.text = to.text
            }
            tryVerify(() => unlike(to) === "", undefined, unlike(to))
        }
    }
}
