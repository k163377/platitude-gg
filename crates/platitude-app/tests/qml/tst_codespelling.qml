import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import platitude.ui.face

// A word set as code is spelled by what it is, never by the part that draws it, its mark or its ground
// (`CodeChip.spells`, `WordFace.codeFont`): a command's words close up, so `push -f` reads as one word; a name keeps
// its spaces, characters of the name — as wide in a chip as in a heading (`NameRun`) and in a sentence (`CardText`),
// at a step and a weight. And a chip measures, cuts and draws its word in one font: as wide as its word wants, it
// holds it whole; a pixel short, it cuts. What a word spells and what its ground is used as are each one of a few
// values, and any other throws.
Control {
    id: root
    width: 900
    height: 400
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd

    readonly property string spaced: "my notes/a b.txt"

    Column {
        x: 8
        y: 8
        spacing: 10
        CodeChip {
            id: nameChip
            spells: "name"
            word: root.spaced
        }
        CodeChip {
            id: strongNameChip
            spells: "name"
            word: root.spaced
            size: Theme.fontSm
            weight: Theme.fontWeightStrong
        }
        CodeChip {
            id: commandChip
            spells: "command"
            word: "push -f"
        }
        CodeChip {
            id: commandAsName
            spells: "name"
            word: "push -f"
        }
        CodeChip {
            id: plainCommand
            spells: "command"
            word: "fetch"
        }
        CodeChip {
            id: plainName
            spells: "name"
            word: "fetch"
        }
        NameRun {
            id: run
            name: root.spaced
            kind: "file"
        }
        NameRun {
            id: strongRun
            name: root.spaced
            kind: "file"
            pixelSize: Theme.fontSm
            weight: Theme.fontWeightStrong
        }
        CardText {
            id: sentence
            width: 600
            text: "Remove " + root.spaced + " here?"
            marks: [[7, "file", undefined, root.spaced.length]]
        }
        CodeChip {
            id: cutChip
            spells: "name"
            word: root.spaced
            cutToWidth: true
            width: cutChip.wantWidth
        }
    }

    Component {
        id: misspelledChip
        CodeChip {
            spells: "nmae"
            word: root.spaced
        }
    }
    Component {
        id: misspelledField
        CodeChip {
            spells: "nmae"
            word: root.spaced
            grabbable: true
        }
    }
    Component {
        id: misusedChip
        CodeChip {
            spells: "name"
            word: root.spaced
            use: "inlnie"
        }
    }
    Component {
        id: misusedGround
        CodeGround {
            wordStart: 0
            wordEnd: 40
            wordBaseline: 20
            use: "inlnie"
        }
    }

    /// Whether `read` throws.
    function throwsOn(read) {
        try {
            read()
        } catch (error) {
            return true
        }
        return false
    }

    TestCase {
        name: "CodeSpelling"
        when: windowShown

        function initTestCase() {
            tryVerify(() => nameChip.width > 0 && run.width > 0 && sentence.nameSpans.length > 0)
        }

        /// A name is as wide wherever it is set as code: a chip, a heading's run, a sentence.
        function test_a_name_keeps_its_spaces_in_a_chip_a_heading_and_a_sentence() {
            const spans = sentence.nameSpans[0]
            const inSentence = sentence.charRect(spans[1]).x - sentence.charRect(spans[0]).x
            for (const [chip, line, what] of [[nameChip, run.nameEnd - run.markCell, "at a name's step"],
                                              [strongNameChip, strongRun.nameEnd - strongRun.markCell,
                                               "small and strong"]]) {
                fuzzyCompare(chip.wantWidth, line, 0.5, what + ": a chip's name as wide as a heading's, "
                             + chip.wantWidth.toFixed(2) + " against " + line.toFixed(2))
            }
            fuzzyCompare(nameChip.wantWidth, inSentence, 0.5, "a chip's name as wide as a sentence's, "
                         + nameChip.wantWidth.toFixed(2) + " against " + inSentence.toFixed(2))
        }

        /// A command closes its words up and a name does not; a word with no space is as wide either way.
        function test_a_command_closes_its_words_up_and_a_name_does_not() {
            verify(commandChip.wantWidth < commandAsName.wantWidth - 1, "`push -f` closer as a command, "
                   + commandChip.wantWidth.toFixed(2) + " against " + commandAsName.wantWidth.toFixed(2))
            fuzzyCompare(plainCommand.wantWidth, plainName.wantWidth, 0.01, "a word with no space")
        }

        /// The width a chip asks for holds its word whole, and a pixel less cuts it: what it measures is what it draws.
        function test_a_chip_measures_and_cuts_in_the_font_it_draws() {
            cutChip.width = Qt.binding(() => cutChip.wantWidth)
            tryVerify(() => cutChip.width > 0)
            verify(!cutChip.cut, "whole at the width it asks for, " + cutChip.width.toFixed(2))
            cutChip.width = Math.floor(cutChip.wantWidth) - 1
            verify(cutChip.cut, "cut a pixel short of it, " + cutChip.width.toFixed(2))
        }

        /// Each spelling is answered with its own spacing, and each use with its own foot.
        function test_every_spelling_and_every_use_is_answered() {
            compare(WordFace.codeSpacing("command"), WordFace.commandSpacing)
            compare(WordFace.codeSpacing("name"), 0)
            compare(WordFace.codeFont("command", Theme.fontMd, Font.Normal).wordSpacing, WordFace.commandSpacing)
            compare(WordFace.codeFont("name", Theme.fontMd, Font.Normal).wordSpacing, 0)
            compare(WordFace.codeGroundFootAir("inline"), Theme.spaceXs / 2)
            compare(WordFace.codeGroundFootAir("button"), Theme.spaceXs / 4)
            compare(WordFace.codeGroundFootAir("alone"), Theme.spaceXs / 4)
        }

        /// Any other value is refused by every reader.
        function test_a_spelling_or_a_use_nothing_knows_throws() {
            for (const wrong of ["nmae", "Name", "", undefined]) {
                verify(root.throwsOn(() => WordFace.codeFont(wrong, Theme.fontMd, Font.Normal)), "a font for " + wrong)
                verify(root.throwsOn(() => WordFace.codeSpacing(wrong)), "a spacing for " + wrong)
                verify(root.throwsOn(() => WordFace.codeGroundFootAir(wrong)), "a foot for " + wrong)
            }
        }

        /// And a part handed one says so as it is built: the throw the engine reports is what turns a run red
        /// (`verify::thrown`). One is asked for per reader: the label's font, a field's spacing, a ground's foot.
        function test_a_part_handed_a_misspelled_value_says_so_data() {
            return [
                { tag: "a chip's spelling", part: misspelledChip, times: 1 },
                { tag: "a grabbable chip's spelling", part: misspelledField, times: 2 },
                { tag: "a chip's use", part: misusedChip, times: 1 },
                { tag: "a ground's use", part: misusedGround, times: 1 }
            ]
        }
        function test_a_part_handed_a_misspelled_value_says_so(row) {
            for (let i = 0; i < row.times; i++)
                ignoreWarning(/WordFace\.qml:\d+: Error: /)
            verify(createTemporaryObject(row.part, root) !== null)
        }
    }
}
