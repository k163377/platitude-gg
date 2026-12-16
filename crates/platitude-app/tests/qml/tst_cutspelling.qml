import QtQuick
import QtTest
import platitude.ui
import platitude.ui.face

// Where a text gives way is one of a few values (`cutAt`), read by every part that cuts one — a name in a column
// (`CutName`), a field (`LineText`), a chip (`CodeChip`), a line holding names (`CodeLine`) — and any other throws: one
// taken for another would cut the text somewhere else and nothing would say so.
Item {
    id: root
    width: 400
    height: 100

    readonly property string path: "crates/platitude-app/src/ui/face/WordFace.qml"

    Component {
        id: cutName
        CutName {
            width: 80
            height: 20
            text: root.path
        }
    }
    Component {
        id: lineText
        LineText {
            width: 80
            text: root.path
        }
    }
    Component {
        id: codeChip
        CodeChip {
            spells: "name"
            width: 80
            cutToWidth: true
            word: root.path
        }
    }
    Component {
        id: codeLine
        CodeLine {
            width: 80
            height: 20
            text: "Kept " + root.path + " as it was"
            marks: [[5, "file", undefined, root.path.length]]
        }
    }

    TestCase {
        name: "CutSpelling"
        when: windowShown

        /// Each value is answered with the elide that cuts there, a name's by its mark among them.
        function test_every_cut_is_answered_with_its_elide() {
            compare(WordFace.elideOf("end"), Text.ElideRight)
            compare(WordFace.elideOf("start"), Text.ElideLeft)
            compare(WordFace.elideOf("middle"), Text.ElideMiddle)
            compare(WordFace.nameElide("remote"), Text.ElideRight)
            compare(WordFace.nameElide("branch"), Text.ElideMiddle)
        }

        /// A part handed any of the values it takes is built with nothing thrown.
        function test_a_part_takes_each_of_its_cuts_data() {
            return [
                { tag: "a column's name", part: cutName, cuts: ["end", "start", "middle"] },
                { tag: "a field", part: lineText, cuts: ["end", "start", "middle"] },
                { tag: "a chip", part: codeChip, cuts: ["end", "start", "middle"] },
                { tag: "a line of names", part: codeLine, cuts: ["end", "middle"] }
            ]
        }
        function test_a_part_takes_each_of_its_cuts(row) {
            failOnWarning(/: Error: /)
            for (const cutAt of row.cuts)
                compare(createTemporaryObject(row.part, root, { cutAt: cutAt }).cutAt, cutAt)
        }

        /// A chip gives its word up where it is told: no other test cuts one at its start.
        function test_a_chip_is_cut_where_it_is_told_data() {
            return [
                { tag: "end", kept: /^[^\u2026]+\u2026$/ },
                { tag: "start", kept: /^\u2026[^\u2026]+$/ },
                { tag: "middle", kept: /^[^\u2026]+\u2026[^\u2026]+$/ }
            ]
        }
        function test_a_chip_is_cut_where_it_is_told(row) {
            const chip = createTemporaryObject(codeChip, root, { cutAt: row.tag })
            tryVerify(() => row.kept.test(chip.shownWord), undefined, chip.shownWord)
        }

        /// Handed any other, it says so as it is built: the throw the engine reports is what turns a run red
        /// (`verify::thrown`). A line of names has no cut at its start.
        function test_a_part_handed_a_cut_it_does_not_know_says_so_data() {
            return [
                { tag: "a column's name", part: cutName, cutAt: "midle", from: /WordFace\.qml:\d+: Error: / },
                { tag: "a field", part: lineText, cutAt: "midle", from: /WordFace\.qml:\d+: Error: / },
                { tag: "a chip", part: codeChip, cutAt: "midle", from: /WordFace\.qml:\d+: Error: / },
                { tag: "a line of names", part: codeLine, cutAt: "midle", from: /CodeLine\.qml:\d+: Error: / },
                { tag: "a line of names at its start", part: codeLine, cutAt: "start",
                  from: /CodeLine\.qml:\d+: Error: / }
            ]
        }
        function test_a_part_handed_a_cut_it_does_not_know_says_so(row) {
            ignoreWarning(row.from)
            verify(createTemporaryObject(row.part, root, { cutAt: row.cutAt }) !== null)
        }
    }
}
