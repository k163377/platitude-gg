import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import platitude.ui.words

// A sentence that sets a name keeps room over each line for the name's ground (`CardText.setsName`), where the field's
// own hand lands a press or a hand on the line's start: the card takes those there (`CardText.onLine`) and leaves
// every press on the words to the field — a link the sentence holds, a double press that takes a word. A sentence that
// only links a place keeps the words' lines, and a centred one stays centred with a name in it.
Control {
    id: root
    width: 700
    height: 700
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd

    readonly property string name: "feature/keep-the-press"
    readonly property string longName:
        "bugfix/keep-the-long-branch-names-readable-in-every-menu-card-tooltip-question-bar-notice-and-the-button"

    Column {
        spacing: 16
        CardText {
            id: linked
            width: 600
            text: "Pushed " + root.name + " — see Commands"
            marks: [[7, "branch", undefined, root.name.length]]
            place: "Commands"
            placeHref: "commands"
        }
        CardText {
            id: placeOnly
            width: 600
            text: "Nothing pushed — see Commands"
            place: "Commands"
            placeHref: "commands"
        }
        CardText {
            id: plainLine
            width: 600
            text: "Nothing pushed — see Commands"
        }
        CardText {
            id: centred
            width: 220
            horizontalAlignment: Text.AlignHCenter
            text: "The first commit will start " + root.name
            marks: [[28, "branch", undefined, root.name.length]]
        }
        CardText {
            id: centredLong
            width: 220
            horizontalAlignment: Text.AlignHCenter
            text: "The first commit will start " + root.longName
            marks: [[28, "branch", undefined, root.longName.length]]
        }
        CardText {
            id: held
            width: 600
            text: "Deleted " + root.longName + " here"
            marks: Words.marksOf(name => "Deleted " + name + " here", [[root.longName, "branch"]])
            holdsNames: true
        }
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
        return root.find(card, item => item.positionToRectangle !== undefined && item.length > 0)
    }
    /// The middle of the field's character at `at`, over its words, in the card's coordinates.
    function charMiddle(card, at) {
        const field = root.fieldOf(card)
        const left = field.positionToRectangle(at)
        const right = field.positionToRectangle(at + 1)
        return Qt.point((left.x + right.x) / 2, left.y + left.height / 2)
    }

    SignalSpy {
        id: linkedAsked
        target: linked
        signalName: "linkAsked"
    }
    SignalSpy {
        id: placeAsked
        target: placeOnly
        signalName: "linkAsked"
    }

    TestCase {
        name: "CardPress"
        when: windowShown

        function initTestCase() {
            tryVerify(() => linked.laidLines.length > 0 && centred.laidLines.length > 1 && held.held.cuts.length > 0
                            && centredLong.codeGrounds.length > 2)
        }

        /// A click on the place a sentence links asks for it, in a sentence that sets a name as in one that does not.
        function test_a_click_on_the_place_asks_for_it() {
            for (const [card, spy] of [[linked, linkedAsked], [placeOnly, placeAsked]]) {
                const field = root.fieldOf(card)
                const at = field.getText(0, field.length).indexOf("Commands")
                verify(at > 0, "the place in " + card.text)
                const on = root.charMiddle(card, at + 2)
                spy.clear()
                mouseClick(card, on.x, on.y)
                tryCompare(spy, "count", 1, undefined, "clicked the place in " + card.text)
                compare(spy.signalArguments[0][0], "commands")
            }
            root.fieldOf(linked).deselect()
        }

        /// A sentence that links a place and sets no name keeps the lines its words take: no room for a ground.
        function test_a_place_alone_keeps_the_words_lines() {
            compare(placeOnly.nameFootRoom, 0, "no room under the line")
            compare(placeOnly.height, plainLine.height, "as tall as the words without the link")
        }

        /// A centred sentence keeps its lines centred with a name set in it: the line the name runs onto stands with
        /// as much air at its left as at its right.
        function test_a_centred_sentence_stays_centred() {
            const field = root.fieldOf(centred)
            const lines = centred.laidLines
            const last = lines[lines.length - 1]
            const left = field.positionToRectangle(last.from).x
            const right = centred.width - field.positionToRectangle(field.length).x
            verify(left > 1, "the last line stands in from the left: " + left)
            verify(Math.abs(left - right) <= 1, "as much air either side: " + left + " and " + right)
        }

        /// The grounds of a name wrapped in a centred sentence stand under its letters: a piece on a line the name goes
        /// on to starts half a gap before its line's first letter, not at the card's left edge.
        function test_a_centred_names_grounds_stand_under_its_letters() {
            const field = root.fieldOf(centredLong)
            const pieces = centredLong.codeGrounds
            verify(pieces.length > 2, "the name wraps: " + pieces.length)
            for (let i = 1; i < pieces.length; i++) {
                const line = centredLong.laidLines.find(laid => laid.top <= pieces[i].baseline
                                                                && pieces[i].baseline < laid.top + laid.height)
                const first = field.positionToRectangle(line.from).x
                verify(first > Theme.spaceXs, "line " + i + " stands in from the left: " + first)
                fuzzyCompare(pieces[i].start, first, 0.5, "piece " + i + " starts on its line's first letter")
            }
        }

        /// A double press on a word's letters takes the word, as the field takes it.
        function test_a_double_press_on_a_word_takes_it() {
            const field = root.fieldOf(linked)
            const at = field.getText(0, field.length).indexOf("Pushed") + 2
            field.cursorPosition = at
            field.selectWord()
            const word = field.selectedText
            field.deselect()
            const on = root.charMiddle(linked, at)
            mouseDoubleClickSequence(linked, on.x, on.y)
            compare(linked.selected, word, "double pressed on the word")
            field.deselect()
        }

        /// A hand in the room over a cut name's letters is on the name: the whole line goes up for it.
        function test_a_hand_over_a_cut_name_is_on_it() {
            const field = root.fieldOf(held)
            const line = held.laidLines[0]
            verify(line.charTop - line.top >= 2, "the line keeps room over its words: " + JSON.stringify(line))
            const on = root.charMiddle(held, held.markRoomAt(0) + held.markRooms[0] + 3)
            mouseMove(held, on.x, line.top + 1)
            tryVerify(() => held.cutPointed, undefined, "the hand over the cut name")
            mouseMove(root, root.width - 1, root.height - 1)
            tryVerify(() => !held.cutPointed, undefined, "the hand gone")
        }
    }
}
