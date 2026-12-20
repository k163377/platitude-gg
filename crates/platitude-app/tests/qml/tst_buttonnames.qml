import QtQuick
import QtQuick.Templates as T
import QtTest
import platitude.ui
import platitude.ui.words

// Every button says a name to a screen reader in every state, whatever its face draws (.claude/rules-refs/app-ui.md
// 「ボタンは名前を持つ」):
// - a menu row its whole line — the chip, the words with their names, the code name, the far column's branch, the tag:
//   `words` alone is nothing on a chip's row and the end of the line on the rest;
// - a phrase button its whole phrase, in the order the label draws it;
// - a mark the name written where it is placed, held while it cannot be pressed and its tip is gone, its key apart
//   from the name as its tip spells both; an eye the press it takes now;
// - a file row's stage mark the name its bucket gives it, whether it can be pressed or not;
// - a combo's rows their words.
// A mark that is on or off says which, as Qt's own `checked` — what a screen reader is told — in step with whoever
// holds it, however it was turned. The parts built by hand are `tst_handbuilt`'s.
Item {
    id: root
    width: 640
    height: 480

    /// macOS writes a key as its menus' marks (`Words.keyName`); Windows and Linux by name.
    readonly property bool keyMarks: Qt.platform.os === "osx" || Qt.platform.os === "macos"

    AppMenu {
        id: menu
        AppMenuItem {
            id: chipRow
            code: "apply"
        }
        AppMenuItem {
            id: chipWordsRow
            code: "squash"
            words: "into parent"
        }
        AppMenuItem {
            id: sentenceRow
            code: "merge"
            refSentence: "into %1"
            refName: "main"
        }
        AppMenuItem {
            id: codeNameRow
            words: "Open"
            codeName: "feature"
            sideName: "main"
        }
        AppMenuItem {
            id: notedRow
            words: "Discard"
            note: "3 files"
        }
        AppMenuItem {
            id: warnedRow
            code: "reset --hard"
            warning: "uncommitted too"
        }
    }

    Column {
        ActionButton {
            id: phraseButton
            phraseHead: "commit"
            phraseCount: "3"
            words: "files to"
            phraseTail: "main"
        }
        ActionButton {
            id: notedButton
            phraseHead: "rebase -i"
            words: "2 commits"
            phraseNote: "1 already pushed"
        }
        ActionButton {
            id: wordButton
            words: "Remove"
        }
        Row {
            FindOptionGlyph {
                id: caseGlyph
                mark: "case"
                Accessible.name: "Match case"
                keyName: "Alt+C"
            }
            ViewMarkButton {
                id: viewHalf
                mark: "unified"
                showing: true
                Accessible.name: "Unified view"
            }
        }
        NavItemDelegate {
            id: fileRow
            index: 0
            name: "a.txt"
            full: "a.txt"
            oid_hex: ""
            change: "M"
            bucket: "unstaged"
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: false
            has_pr: false
            depth: 0
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            graph_eye: ""
            wont_open: ""
            listWidth: 260
            height: Theme.rowHeight
            kindHint: "file"
            showStage: true
            // Out for the row's peers, as a hand on a row of the same press puts it out (no hand here).
            stagePeer: true
        }
        AppCombo {
            id: combo
            width: 160
            model: ["origin", "upstream"]
        }
        DiffFindBar {
            id: findBar
            width: 600
            open: true
        }
        DiffViewToggle {
            id: views
            height: Theme.iconXl
            onChosen: split => views.split = split
        }
        NavHeader {
            id: tagsBand
            width: 260
            height: Theme.rowHeight
            kind: "tag"
            caption: "TAGS"
            count: 3
            eye: "shown"
        }
        NavHeader {
            id: remotesBand
            width: 260
            height: Theme.rowHeight
            kind: "remote"
            caption: "REMOTES"
            showAddRemote: true
        }
    }

    TestCase {
        name: "ButtonNames"
        when: windowShown

        function cleanup() {
            caseGlyph.enabled = true
            viewHalf.enabled = true
            fileRow.stageOpen = true
            fileRow.bucket = "unstaged"
            combo.popup.close()
            tagsBand.eye = "shown"
            remotesBand.addHeld = false
            findBar.matchCase = false
            views.split = false
        }

        /// The button under `item` named `name`.
        function named(item, name) {
            for (const child of item.children) {
                if (child instanceof T.AbstractButton && child.Accessible.name === name)
                    return child
                const found = named(child, name)
                if (found !== null)
                    return found
            }
            return null
        }

        function test_an_options_mark_says_whether_it_is_on() {
            const mark = named(findBar, "Match case")
            verify(mark.checkable, "an option is on or off")
            verify(!mark.checked)
            mouseClick(mark)
            compare([findBar.matchCase, mark.checked], [true, true], "pressed")
            findBar.toggleCase()
            compare(mark.checked, false, "turned by its key")
            mouseClick(mark)
            compare([findBar.matchCase, mark.checked], [true, true], "pressed again")
            for (const other of ["Whole word", "Regular expression"])
                verify(named(findBar, other).checkable, other)
            verify(!named(findBar, "New line").checkable, "a press, not an option")
        }

        function test_a_view_toggles_halves_say_which_view_shows() {
            const halves = [named(views, "Unified view"), named(views, "Split view")]
            const on = () => halves.map(half => half.checkable && half.checked)
            for (const half of halves)
                compare(half.Accessible.role, Accessible.RadioButton, "one of the two")
            compare(on(), [true, false])
            mouseClick(halves[0])
            compare(on(), [true, false], "a press on the view already showing turns nothing")
            mouseClick(halves[1])
            compare([views.split, on()], [true, [false, true]])
            views.split = false
            compare(on(), [true, false], "turned from elsewhere")
            mouseClick(halves[1])
            compare(on(), [false, true])
        }

        /// The one mark a band stands at its end: the button under `band` on show.
        function bandMark(band) {
            const stack = [band]
            while (stack.length > 0) {
                const item = stack.pop()
                if (item instanceof T.AbstractButton && item.visible)
                    return item
                for (const child of item.children)
                    stack.push(child)
            }
            return null
        }

        function test_a_bands_marks_keep_their_names() {
            const eye = bandMark(tagsBand)
            verify(eye !== null)
            compare(eye.Accessible.name, Words.eyePress(false, eye.kind, "", false), "the press it takes now")
            compare(eye.tip, eye.Accessible.name)
            tagsBand.eye = "hidden"
            compare(eye.Accessible.name, Words.eyePress(true, eye.kind, "", false))
            compare(eye.tip, eye.Accessible.name)
            const add = bandMark(remotesBand)
            verify(add !== null)
            compare(add.Accessible.name, Words.addRemote)
            compare(add.tip, Words.addRemote)
            remotesBand.addHeld = true
            compare(add.tip, "", "held, it says nothing on hover")
            compare(add.Accessible.name, Words.addRemote, "the name held")
        }

        /// The row's own stage mark.
        function stageMark() {
            return fileRow.stageMark
        }
        /// What each button under `item` says, by its name: its description and its tip.
        function saidUnder(item, said) {
            for (const child of item.children) {
                if (child instanceof T.AbstractButton)
                    said[child.Accessible.name] = [child.Accessible.description, child.tip]
                saidUnder(child, said)
            }
            return said
        }

        function test_the_find_bars_marks_say_their_name_and_their_key_apart() {
            const said = (name, named, marked) => {
                const key = root.keyMarks ? marked : named
                return [key, name + " (" + key + ")"]
            }
            compare(saidUnder(findBar, ({})), {
                "New line": said("New line", "Ctrl+Enter", "⌘↩"),
                "Match case": said("Match case", "Alt+C", "⌥C"),
                "Whole word": said("Whole word", "Alt+W", "⌥W"),
                "Regular expression": said("Regular expression", "Alt+R", "⌥R"),
                "Previous match": said("Previous match", "Shift+Enter", "⇧↩"),
                "Next match": said("Next match", "Enter", "↩"),
                "Close the find bar": ["", ""]
            })
        }

        function test_a_menu_row_says_its_whole_line() {
            compare(chipRow.words, "", "a chip's row has no words")
            compare(chipRow.Accessible.name, "apply")
            compare(chipWordsRow.Accessible.name, "squash into parent")
            compare(sentenceRow.Accessible.name, "merge into main")
            compare(codeNameRow.Accessible.name, "Open feature main")
            compare(codeNameRow.tip.words, codeNameRow.Accessible.name, "the line the hover gives back")
            compare(notedRow.Accessible.name, "Discard 3 files", "the tag is part of what the row runs")
            compare(warnedRow.Accessible.name, "reset --hard uncommitted too", "…or of what it costs")
            compare(notedRow.tip.words, "Discard", "the hover leaves the tag off: no cut takes it")
        }

        function test_a_phrase_button_says_its_whole_phrase() {
            compare(phraseButton.Accessible.name, "commit 3 files to main")
            compare(notedButton.Accessible.name, "rebase -i 2 commits 1 already pushed")
            compare(wordButton.Accessible.name, "Remove")
        }

        function test_a_mark_keeps_its_name_while_it_cannot_be_pressed() {
            compare(caseGlyph.tip, "Match case (Alt+C)")
            compare(caseGlyph.Accessible.description, "Alt+C", "the key apart from the name")
            compare(viewHalf.tip, "Unified view")
            caseGlyph.enabled = false
            viewHalf.enabled = false
            compare(caseGlyph.tip, "", "a button that cannot be pressed carries no tip")
            compare(viewHalf.tip, "")
            compare(caseGlyph.Accessible.name, "Match case")
            compare(viewHalf.Accessible.name, "Unified view")
        }

        function test_a_stage_mark_is_named_by_its_bucket_whether_it_can_be_pressed_or_not() {
            const mark = stageMark()
            verify(mark !== null && mark.visible, "the row stands its mark out")
            compare(mark.Accessible.name, "Stage file")
            compare(mark.tip, "Stage file")
            fileRow.stageOpen = false
            compare(mark.tip, "", "no tip while it cannot be pressed")
            compare(mark.Accessible.name, "Stage file", "the name held")
            fileRow.bucket = "staged"
            compare(mark.Accessible.name, "Unstage file")
            fileRow.bucket = "conflicts"
            compare(mark.Accessible.name, "Mark resolved")
        }

        function test_a_combos_rows_say_their_words() {
            combo.popup.open()
            tryCompare(combo.popup, "visible", true)
            let rows = null
            for (const child of combo.popup.contentItem.children)
                if (child.itemAtIndex !== undefined)
                    rows = child
            verify(rows !== null)
            tryVerify(() => rows.itemAtIndex(1) !== null)
            compare(rows.itemAtIndex(0).Accessible.name, "origin")
            compare(rows.itemAtIndex(1).Accessible.name, "upstream")
        }
    }
}
