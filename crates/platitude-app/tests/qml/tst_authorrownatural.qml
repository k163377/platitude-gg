import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui

// What the details pane's author row asks of its block (`CommitAuthorRow.implicitWidth`): every value whole, whatever
// the width it is handed cuts. A row no layout has handed a width yet stands at its implicit one, so an ask that
// followed the cuts would chase the width round the row's layout for good — a polish loop Qt only cuts after thousands
// of passes, with the pane's layouts behind it left unlaid. Here the row is handed nothing, as it is in the pane
// between the commit's answer and the block's first layout.
//
// A control, to hand the row the window's font as `Main` does (`tst_authorrowroom.qml`).
Control {
    id: root
    width: 800
    height: 100
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd

    readonly property QtObject commit: QtObject {
        id: commit
        property string authorName: "Tatu Saloranta"
        property string authorEmail: "demo@example.com"
        property int authorTime: 1790751420
        property int avatar: 3
        property string avatarUrl: ""
        property string sha8: "d2fb0666"
        property string shaHex: "d2fb0666f8e9c68c3f67b3c149e0346eb2c3dd37"
        property var coAuthors: []
        property var parentHexes: []
        property string parentHex: parentHexes.length > 0 ? parentHexes[0] : ""
    }

    CommitAuthorRow {
        id: row
        details: commit
        paneWidth: 289
    }

    TestCase {
        name: "AuthorRowNatural"
        when: windowShown

        function init() {
            commit.coAuthors = []
            commit.parentHexes = ["e1dddaae6aaaabbbbccccddddeeeeffff0000111"]
        }

        /// The row laid out to the width it stands at: the date at its room, the own hash at its digits' width.
        function settled() {
            tryVerify(() => {
                const hash = row.fieldFor("hash")
                const wants = row.plate.shaDigits >= row.plate.wholeDigits ? hash.implicitWidth
                                                                           : row.plate.shaWidth(row.plate.shaDigits)
                return Math.abs(row.dateWidth - row.dateRoom) < 0.5 && Math.abs(hash.width - wants) < 0.5
            })
        }

        // Handed nothing, the row stands at what it asks — and that is room for every value whole.
        function test_a_a_row_handed_nothing_stands_with_every_value_whole() {
            settled()
            compare(row.plate.shaDigits, row.plate.wholeDigits, "the own hash whole")
            compare(row.plate.parentsShown, commit.parentHexes.length, "every parent stands")
            compare(row.plate.parentDigits, row.plate.wholeDigits, "at whole digits")
            verify(!row.dateClipped, "the date whole")
            verify(!row.nameClipped, "the name whole")
        }

        // A root commit asks for its name's line and its date alone, and stands with both whole beside the whole hash.
        function test_a_b_a_row_without_parents_asks_for_its_own_lines() {
            commit.parentHexes = []
            settled()
            compare(row.plate.shaDigits, row.plate.wholeDigits, "the own hash whole")
            verify(!row.dateClipped, "the date whole")
            verify(!row.nameClipped, "the name whole")
        }

        // The cuts follow the width the row is handed; what it asks does not. Many parents and co-authors, so that the
        // cuts move far between the two widths.
        function test_b_what_the_row_asks_does_not_move_with_its_width() {
            const parents = []
            for (let i = 0; i < 13; i++)
                parents.push(i + "a1b2c3d4aaaabbbbccccddddeeeeffff000044" + (10 + i))
            commit.parentHexes = parents
            const mates = []
            for (let i = 1; i <= 3; i++)
                mates.push({ name: "Pair Programmer " + i, email: "pair" + i + "@example.com", face: i })
            commit.coAuthors = mates
            settled()
            const asked = row.implicitWidth
            row.width = 180
            settled()
            verify(row.plate.shaDigits < row.plate.wholeDigits || row.plate.parentsShown < parents.length,
                   "the narrow row cut something")
            compare(row.implicitWidth, asked, "and asked for what it asked before")
            row.width = Qt.binding(() => row.implicitWidth)
            settled()
            compare(row.plate.parentsShown, parents.length, "back at what it asks, every parent stands again")
        }
    }
}
