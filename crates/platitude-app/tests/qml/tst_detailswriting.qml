import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui

// The commit card shows a message as recorded and takes the cut a save writes once a caret comes in
// (`DetailsPane.startWriting`, デザイン規約 §リポジトリの文は原文で描く). Only the details model stands in: the
// Rust-backed one is not given to these runs (`xtask::qmltest`).
Item {
    id: root
    width: 420
    height: 640

    /// As much of `DetailsModel` as the card reads: one commit whose recorded message differs from its saved cut.
    readonly property QtObject model: QtObject {
        id: model
        signal changed()
        property string shaHex: "a1"
        property string messageSubject: "  indented subject"
        property string messageBody: "The body.\n\n"
        property string editSubject: "indented subject"
        property string editBody: "The body."
        property string authorName: "Ada Lovelace"
        property string authorEmail: "ada@example.com"
        property string authorTime: "2026-11-25T00:54:00+09:00"
        property string sha8: "a1a1a1a1"
        property string parentHex: ""
        property var parentHexes: []
        property int avatar: 0
        property string avatarUrl: ""
        property var coAuthors: []
        property string committerName: "Ada Lovelace"
        property string committerEmail: "ada@example.com"
        property int selectionCount: 1
        property bool comparing: false
        property bool loading: false
        property int floorRows: 0
        property int fileTotal: 0
        property bool treeView: false
        function setTreeView(on) {}
        function toggleFolder(path) {}
        function rowOfFileIn(path, bucket) { return -1 }
    }

    DetailsPane {
        id: pane
        anchors.fill: parent
        details: model
        editable: true
    }

    TestCase {
        name: "DetailsWriting"
        when: windowShown

        /// Every item under `item` with the property `tell` — walked rather than reached through a handle the product
        /// would carry for this file alone.
        function drawn(item, tell) {
            let found = item[tell] === undefined ? [] : [item]
            const kids = item.children
            if (kids !== undefined)
                for (let i = 0; i < kids.length; i++)
                    found = found.concat(drawn(kids[i], tell))
            return found
        }
        function block() {
            const blocks = drawn(pane, "subjectText").filter(found => found.writing !== undefined)
            compare(blocks.length, 1, "one message block")
            return blocks[0]
        }
        /// The text area holding `text`, the subject's or the description's.
        function field(text) {
            const fields = drawn(pane, "positionToRectangle").filter(found => found.text === text)
            verify(fields.length > 0, "a field holding " + JSON.stringify(text))
            return fields[0]
        }

        /// The caret out, then the commit's own message back in the boxes, as a commit read anew puts it.
        function init() {
            pane.forceActiveFocus()
            tryVerify(() => !block().writing)
            model.messageBody = "The body.\n\n"
            model.editBody = "The body."
            pane.fillMessage(false)
        }

        function test_a_message_rests_as_recorded() {
            compare(block().subjectText, "  indented subject")
            compare(block().bodyText, "The body.\n\n")
            verify(!pane.messageDirty)
        }

        /// The caret coming in is what turns it: the boxes take the cut, and the difference is the edit's.
        function test_a_caret_coming_in_takes_the_cut_a_save_writes() {
            field("  indented subject").forceActiveFocus()
            tryVerify(() => block().writing)
            compare(block().subjectText, "indented subject")
            compare(block().bodyText, "The body.")
            verify(pane.messageDirty, "the save row stands for the cut, nothing typed")
        }

        /// A press puts the caret in and turns the texts in one go: the caret stays before the letter pressed — in the
        /// description, cut behind the caret, ahead of it, or both, and in the subject, which loses its indent ahead
        /// of it. An empty line's own blanks are none of the indent under it.
        function test_a_press_keeps_its_letter_through_the_cut_data() {
            return [{ "tag": "cut behind", "shown": "The body.\n\n", "pressed": 4, "cut": "The body.", "stands": 4 },
                    { "tag": "a fold ahead", "shown": "one  \n\n\ntwo  \nsix", "pressed": 9, "cut": "one\n\ntwo\nsix",
                      "stands": 6 },
                    { "tag": "blanks over an indent", "shown": "one\n  \n\n  two", "pressed": 8,
                      "cut": "one\n\n  two", "stands": 5 },
                    { "tag": "subject", "shown": "  indented subject", "pressed": 11, "cut": "indented subject",
                      "stands": 9 }]
        }
        function test_a_press_keeps_its_letter_through_the_cut(row) {
            if (row.tag !== "subject") {
                model.messageBody = row.shown
                model.editBody = row.cut
                pane.fillMessage(false)
            }
            const area = field(row.shown)
            const at = area.positionToRectangle(row.pressed)
            mouseClick(area, at.x + 1, at.y + at.height / 2)
            tryVerify(() => block().writing)
            compare(area.text, row.cut)
            compare(area.cursorPosition, row.stands)
        }
        /// And the description stays as far down as it was rolled, the line pressed under the pointer still.
        function test_a_press_leaves_a_rolled_description_where_it_stands() {
            const lines = Array.from({ length: 20 }, (_, i) => "line " + i).join("\n")
            model.messageBody = lines + "\n\n"
            model.editBody = lines
            pane.fillMessage(false)
            const at = Metrics.wheelRows * Theme.fontMdLine
            block().rollDescription(-120)
            tryCompare(block(), "descriptionAt", at)
            const area = field(model.messageBody)
            const press = Qt.point(area.width / 2, at + 1.5 * Theme.fontMdLine)
            const pressed = area.positionAt(press.x, press.y)
            mouseClick(area, press.x, press.y)
            tryVerify(() => block().writing)
            compare(area.text, lines)
            compare(area.cursorPosition, pressed)
            compare(block().descriptionAt, at)
        }

        /// A fold above the line pressed rolls the description back by what it took: the line stays under the pointer.
        function test_a_fold_above_a_press_leaves_the_line_under_the_pointer() {
            const lines = Array.from({ length: 20 }, (_, i) => "line " + i)
            model.messageBody = "top\n\n\n\n" + lines.join("\n")
            model.editBody = "top\n\n" + lines.join("\n")
            pane.fillMessage(false)
            const at = Metrics.wheelRows * Theme.fontMdLine
            block().rollDescription(-120)
            tryCompare(block(), "descriptionAt", at)
            const area = field(model.messageBody)
            const press = Qt.point(area.width / 2, at + 2.5 * Theme.fontMdLine)
            const pressed = area.positionAt(press.x, press.y)
            const stood = area.positionToRectangle(pressed).y - at
            mouseClick(area, press.x, press.y)
            tryVerify(() => block().writing)
            compare(area.text, model.editBody)
            compare(area.cursorPosition, pressed - 2)
            verify(block().descriptionAt < at)
            compare(area.positionToRectangle(area.cursorPosition).y - block().descriptionAt, stood)
        }
        /// Escape gives the resting text back, the caret and the view as far in as they were: over lines added ahead of
        /// the caret, which hold the resting text whole as a recorded message holds its cut; over blank ones, after
        /// which the caret comes back on another line and the view does not go with it; and over other words.
        function test_a_revert_keeps_the_description_where_it_stands_data() {
            return [{ "tag": "lines added", "typed": area => area.insert(area.cursorPosition, "one more\nand more\n") },
                    { "tag": "blank lines", "typed": area => area.insert(area.cursorPosition, "\n\n") },
                    { "tag": "other words", "typed": area => { area.text = "new"; area.cursorPosition = 3 } }]
        }
        function test_a_revert_keeps_the_description_where_it_stands(row) {
            const lines = Array.from({ length: 20 }, (_, i) => "line " + i).join("\n")
            model.messageBody = lines
            model.editBody = lines
            pane.fillMessage(false)
            const area = field(lines)
            area.forceActiveFocus()
            tryVerify(() => block().writing)
            area.cursorPosition = lines.indexOf("line 9")
            tryVerify(() => block().descriptionAt > 0)
            row.typed(area)
            const caret = area.cursorPosition
            const at = block().descriptionAt
            pane.revertMessage()
            compare(area.text, lines)
            compare(block().descriptionAt, at)
            compare(area.cursorPosition, caret)
        }

        /// Typed words are the reader's: the caret going out and back leaves them where they are.
        function test_typed_words_are_not_cut_again() {
            field("  indented subject").forceActiveFocus()
            tryVerify(() => block().writing)
            block().setTexts("  my own words", "kept\n")
            pane.forceActiveFocus()
            tryVerify(() => !block().writing)
            field("  my own words").forceActiveFocus()
            tryVerify(() => block().writing)
            compare(block().subjectText, "  my own words")
            compare(block().bodyText, "kept\n")
        }
    }
}
