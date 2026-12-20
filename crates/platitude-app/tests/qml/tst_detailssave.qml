import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui

// A save of the commit card's message, from the press to its answer (`DetailsPane.noteSaving` / `settleSaving`, which
// `RepoPage.saveMessage` and the answer's meaning call): the boxes take no keys while it is out, nor after a landing
// until the selection has followed it and the commit it went to is read (`DetailsPane.keysHeld`) — a landed save moves
// the selection to the commit it made, where the boxes start over from that commit's message, so a word typed
// meanwhile would be in no save and gone —, they look as they stood at the press, a landing rests on what was sent, a
// refusal gives the words back. Only the details model stands in: the Rust-backed one is not given to these runs
// (`xtask::qmltest`).
Item {
    id: root
    width: 420
    height: 640

    /// As much of `DetailsModel` as the card reads, with the commit it is on swapped by `read`.
    readonly property QtObject model: QtObject {
        id: model
        signal changed()
        property string shaHex: "a1"
        property string messageSubject: "first words"
        property string messageBody: ""
        property string editSubject: "first words"
        property string editBody: ""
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
        /// Another commit's details landing, as the selection moving puts them.
        function read(sha, subject) {
            model.shaHex = sha
            model.sha8 = (sha + sha + sha + sha).slice(0, 8)
            model.messageSubject = subject
            model.editSubject = subject
            model.changed()
        }
    }

    DetailsPane {
        id: pane
        anchors.fill: parent
        details: model
        editable: true
    }

    SignalSpy {
        id: submitted
        target: pane
        signalName: "messageSubmitted"
    }

    TestCase {
        name: "DetailsSave"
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
        /// The subject's own field, found by what it holds.
        function subjectField(text) {
            const fields = drawn(pane, "cursorPosition").filter(found => found.text === text)
            verify(fields.length > 0, "a field holding " + JSON.stringify(text))
            return fields[0]
        }
        /// The caret in the summary at its end, `words` typed over the commit's message, and the save pressed: what
        /// the page sends, and holds the boxes for once the queue took it.
        function save(words) {
            subjectField("first words").forceActiveFocus()
            tryVerify(() => block().writing)
            block().setTexts(words, "")
            subjectField(words).cursorPosition = words.length
            submitted.clear()
            pane.submitMessage()
            compare(submitted.count, 1, "the save was sent")
            compare(submitted.signalArguments[0][1], words)
            pane.noteSaving(model.shaHex, words, "")
        }

        /// No save out, the commit's own message in the boxes and the caret out, on `a1`.
        function init() {
            pane.settleSaving(false, false)
            model.read("a1", "first words")
            pane.forceActiveFocus()
            tryVerify(() => !block().writing)
            pane.fillMessage(false)
            submitted.clear()
        }

        /// A key while the save is out lands nowhere; the save landing with no landing owed to the selection rests
        /// the boxes on what it sent and gives the keys back there — a word typed then is a change of its own, kept.
        function test_a_save_out_takes_no_keys_and_lands_on_what_it_sent() {
            save("saved words")
            keyClick(Qt.Key_X)
            compare(block().subjectText, "saved words", "typed over a save out, nothing lands")
            verify(pane.messageDirty, "the commit still holds its old message")
            pane.settleSaving(true, false)
            verify(!pane.messageDirty, "what was sent is the resting text")
            keyClick(Qt.Key_X)
            compare(block().subjectText, "saved wordsx", "answered, the keys come back")
            verify(pane.messageDirty, "a word typed after the answer is a change to save")
        }

        /// The boxes look as they did before the press while the save is out: the empty description keeps its
        /// placeholder and the summary its caret — they only take no keys.
        function test_a_save_out_is_drawn_as_the_boxes_stood() {
            save("saved words")
            const description = drawn(pane, "placeholder").filter(found => found.placeholder === "Description")
            compare(description.length, 1, "the empty description still says what it wants")
            const field = subjectField("saved words")
            verify(field.activeFocus, "the caret stays in the summary")
            verify(field.cursorVisible, "and is drawn")
            compare(field.cursorPosition, "saved words".length, "where it stood at the press")
            keyClick(Qt.Key_Left)
            keyClick(Qt.Key_X)
            compare(block().subjectText, "saved words", "a key lands nowhere")
            tryVerify(() => field.cursorPosition === "saved words".length - 1)
            verify(field.cursorVisible, "the caret still drawn where the hand left it")
        }

        /// An edit that comes by no key — a paste, the words an input method commits — is put back as it lands; the
        /// editor's own write (a commit's message read in) is what the boxes hold from then on.
        function test_a_save_out_puts_back_an_edit_that_came_by_no_key() {
            save("saved words")
            subjectField("saved words").insert(5, "zz")
            compare(block().subjectText, "saved words", "the inserted words put back")
            block().setMessage("new words", "")
            compare(block().subjectText, "new words", "the editor's own write stands")
            subjectField("new words").insert(0, "zz")
            compare(block().subjectText, "new words", "and is what an edit is put back to")
        }

        /// A landed save the selection follows, as the page answers it: the landing owed, then settled.
        function land() {
            pane.selectionFollowing = true
            pane.settleSaving(true, true)
        }
        /// The page lands the selection on `sha`: the follow is over and that commit's read is out.
        function follow() {
            model.loading = true
            pane.selectionFollowing = false
        }
        /// A key in the summary, then one in the description: what each box holds after.
        function typeInBoth() {
            subjectField(block().subjectText).forceActiveFocus()
            subjectField(block().subjectText).cursorPosition = block().subjectText.length
            keyClick(Qt.Key_X)
            const description = drawn(pane, "cursorPosition").filter(found => found.placeholderShown !== undefined
                                                                      && found.text === block().bodyText
                                                                      && found.text !== block().subjectText)
            verify(description.length > 0, "the description's own field")
            description[0].forceActiveFocus()
            keyClick(Qt.Key_Y)
            return [block().subjectText, block().bodyText]
        }
        function cleanup() {
            model.loading = false
            pane.selectionFollowing = false
        }

        /// Landed with the selection following it to the commit it made, the boxes hold on until that commit is read:
        /// given back on the old commit, a word typed before the selection reaches the new one would go with the move.
        function test_a_landed_save_holds_the_keys_until_the_commit_it_made_is_read() {
            save("saved words")
            land()
            verify(!pane.messageDirty, "what was sent is the resting text")
            compare(typeInBoth(), ["saved words", ""], "the landing owed, nothing lands in either box")
            follow()
            compare(typeInBoth(), ["saved words", ""], "the commit's read out, nothing lands in either box")
            model.loading = false
            model.read("b2", "saved words")
            compare(block().subjectText, "saved words", "the commit the save made")
            compare(typeInBoth(), ["saved wordsx", "y"], "on the commit the save made, both boxes take keys")
        }

        /// The commit's read failed (the old answer stays on screen) or the landing was let go (the commit never
        /// came): the keys come back on what the boxes hold, the sent words kept.
        function test_a_follow_that_reads_nothing_gives_the_keys_back() {
            save("saved words")
            land()
            follow()
            model.loading = false
            compare(typeInBoth(), ["saved wordsx", "y"], "the read failed: the keys are back on the old commit")

            pane.settleSaving(false, false)
            model.read("a1", "first words")
            pane.fillMessage(false)
            save("saved words")
            land()
            pane.selectionFollowing = false
            compare(typeInBoth(), ["saved wordsx", "y"], "the landing let go: the keys are back")
        }

        /// Given back after a follow, a later landing owed for another write holds nothing.
        function test_a_later_landing_holds_nothing() {
            save("saved words")
            land()
            follow()
            model.loading = false
            model.read("b2", "saved words")
            tryVerify(() => pane.savingOid === "")
            pane.selectionFollowing = true
            compare(typeInBoth(), ["saved wordsx", "y"])
        }

        /// Escape over a save out takes the caret, not the words: they are what the save sends, no draft.
        function test_escape_over_a_save_out_keeps_the_words() {
            save("saved words")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !block().writing)
            compare(block().subjectText, "saved words")
        }

        /// Refused, the words stay in the boxes to save again, and the keys come back.
        function test_a_refused_save_gives_the_words_back() {
            save("saved words")
            pane.settleSaving(false, false)
            compare(block().subjectText, "saved words")
            verify(pane.messageDirty, "still a change to save")
            keyClick(Qt.Key_X)
            compare(block().subjectText, "saved wordsx")
        }

        /// Another commit read while the save is out shows its own message, and the landing leaves it so; back on the
        /// saved commit before the answer, its old message is what it holds until the selection follows.
        function test_a_commit_read_meanwhile_keeps_its_own_message() {
            save("saved words")
            model.read("c3", "another commit")
            compare(block().subjectText, "another commit")
            pane.settleSaving(true, false)
            verify(!pane.messageDirty)
            compare(block().subjectText, "another commit")

            pane.settleSaving(false, false)
            model.read("a1", "first words")
            save("saved words")
            model.read("c3", "another commit")
            model.read("a1", "first words")
            pane.settleSaving(true, false)
            compare(block().subjectText, "first words")
            verify(!pane.messageDirty, "nothing offered to save over the commit read back")
        }

        /// Nothing changed, the save sends nothing (the button stands from the caret on).
        function test_an_unchanged_save_sends_nothing() {
            subjectField("first words").forceActiveFocus()
            tryVerify(() => block().writing)
            pane.submitMessage()
            compare(submitted.count, 0)
        }
    }
}
