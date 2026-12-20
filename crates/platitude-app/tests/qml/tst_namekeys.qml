import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import platitude.ui.words

// A name's `&` pressed through Qt's own keys (.claude/rules-refs/app-ui.md「名前の `&` はキーにならない」), as the
// product runs them: Qt's access keys on, but on macOS, where Qt reads no `&` (`QKeySequence::mnemonic`).
// - Qt's `text` / `title` holds no words, only the key a part was given (`Words.keyMark`): the name's letter presses
//   no row of an open menu and no button under Alt, whichever way the name came in — a sentence's name (`refName`),
//   words with a name in them (`words`), a card's title (`titleRef`), a button's or a box's words. The key a part was
//   given does press it: the witness that a press would be seen.
// - The key goes while a press would not run: a row counting presses, a greyed row still enabled, a busy button, a
//   button that toggles (Qt's key clicks without toggling). A box takes none.
// - The parts draw and say the name whole (`words`, `Accessible.name`).
Item {
    id: root
    width: 640
    height: 480

    /// What the keys pressed, in order.
    property var ran: []
    /// Qt reads an `&` as a key everywhere but macOS.
    readonly property bool keysRead: Qt.platform.os !== "osx" && Qt.platform.os !== "macos"

    AppMenu {
        id: menu
        AppMenuItem {
            id: sentenceRow
            code: "merge"
            refSentence: "%1 into main"
            refName: "r&d"
            onTriggered: root.ran.push("sentence")
        }
        AppMenuItem {
            id: wordsRow
            words: qsTr("Keep %1's version").arg("r&d")
            onTriggered: root.ran.push("words")
        }
        AppMenu {
            id: card
            titleSentence: "%1"
            titleRef: "r&d"
            titleRefMark: "branch"
            AppMenuItem {
                words: "Inside"
            }
        }
        AppMenuItem {
            id: heldRow
            words: "Held"
            accessKey: "H"
            holdPresses: 2
            onTriggered: root.ran.push("held")
        }
        AppMenuItem {
            id: greyRow
            words: "Grey"
            accessKey: "G"
            blockedReason: "Finish merging first"
            onTriggered: root.ran.push("grey")
        }
        AppMenuItem {
            id: witnessRow
            words: "Witness"
            accessKey: "W"
            onTriggered: root.ran.push("witness")
        }
    }
    Row {
        y: 300
        HoverToolButton {
            id: nameButton
            words: "Switch to r&d"
            onClicked: root.ran.push("button")
        }
        // Qt's key clicks: `clicked` is what a key would set off.
        AppCheckBox {
            id: nameBox
            words: "Track r&d"
            onClicked: root.ran.push("box")
        }
        ActionButton {
            id: busyButton
            words: "Busy"
            accessKey: "B"
            busy: true
            onClicked: root.ran.push("busy")
        }
        HoverToolButton {
            id: toggler
            words: "Toggle"
            accessKey: "T"
            onClicked: root.ran.push("toggler")
        }
        HoverToolButton {
            id: witnessButton
            words: "Witness"
            accessKey: "W"
            onClicked: root.ran.push("witness button")
        }
    }

    TestCase {
        name: "NameKeys"
        when: windowShown

        function init() {
            menu.close()
            tryCompare(menu, "visible", false)
            busyButton.busy = true
            busyButton.holdPresses = 0
            toggler.checkable = false
            root.ran = []
            // A window's key reaches its buttons only while it is the focus window (`QQuickShortcutContext::matcher`).
            tryVerify(() => root.Window.active)
        }

        function test_a_names_letter_presses_no_row_of_an_open_menu() {
            verify(menu.offer())
            tryCompare(menu, "opened", true)
            keyClick(Qt.Key_D)
            compare(root.ran, [], "D presses none of the rows a name's `&` stands in")
            verify(!card.opened, "nor opens the card whose title holds one")
            verify(menu.opened, "and the menu stays")
            keyClick(Qt.Key_H)
            keyClick(Qt.Key_G)
            compare(root.ran, [], "a row counting presses and a greyed row hold no key")
            keyClick(Qt.Key_W)
            compare(root.ran, root.keysRead ? ["witness"] : [], "the key a row was given presses it")
        }

        function test_alt_and_a_names_letter_press_no_button() {
            keyClick(Qt.Key_D, Qt.AltModifier)
            compare(root.ran, [], "Alt+D presses no button or box a name's `&` stands in")
            keyClick(Qt.Key_B, Qt.AltModifier)
            compare(root.ran, [], "a busy button holds no key")
            keyClick(Qt.Key_W, Qt.AltModifier)
            compare(root.ran, root.keysRead ? ["witness button"] : [], "the key a button was given presses it")
        }

        function test_qt_holds_the_key_alone_and_the_parts_the_words() {
            for (const part of [sentenceRow, wordsRow, nameButton, nameBox])
                compare(part.text, "", "Qt's text holds no words")
            compare(card.title, "", "nor a card's title")
            compare(witnessRow.text, "&W")
            compare(witnessButton.text, "&W")
            compare(sentenceRow.words, "r&d into main")
            compare(sentenceRow.Accessible.name, "merge r&d into main",
                    "the chip and the sentence, as the row says them")
            compare(wordsRow.Accessible.name, "Keep r&d's version")
            compare(card.words, "r&d")
            // The card's title row, which the menu builds (`AppMenu.delegate`): Qt hands it the card's title.
            const titleRow = menu.itemAt(2)
            compare(titleRow.subMenu, card)
            compare(titleRow.words, "r&d")
            compare(titleRow.text, "")
            compare(nameButton.Accessible.name, "Switch to r&d")
            compare(nameButton.contentItem.text, "Switch to r&d", "the button draws its words as written")
            compare(nameBox.Accessible.name, "Track r&d")
            compare(witnessButton.Accessible.name, "Witness", "not the key's letter Qt would name it after")
        }

        function test_the_key_goes_while_a_press_would_not_run() {
            compare(heldRow.text, "", "a row counting presses")
            verify(greyRow.enabled && greyRow.greyed, "a greyed row Qt still takes presses on")
            compare(greyRow.text, "", "a greyed row")
            toggler.checkable = true
            compare(toggler.text, "", "a button that toggles")
            toggler.checkable = false
            compare(toggler.text, "&T")
            compare(busyButton.text, "", "a busy button")
            busyButton.busy = false
            compare(busyButton.text, "&B", "the key comes back with the press")
            busyButton.holdPresses = 2
            compare(busyButton.text, "", "a button counting presses")
            witnessButton.enabled = false
            compare(witnessButton.text, "", "a disabled button")
            witnessButton.enabled = true
            compare(witnessButton.text, "&W")
        }

        function test_a_key_is_marked_once() {
            compare(Words.keyMark(""), "")
            compare(Words.keyMark("W"), "&W")
        }
    }
}
