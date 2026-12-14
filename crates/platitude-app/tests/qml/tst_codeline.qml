import QtQuick
import QtTest
import platitude.ui
import platitude.ui.face

// One line of words and code names (`CodeLine`) as its column cuts it: cut at the end inside a name, nothing after that
// name is drawn. Built in the background a slice at a go (a list's row past its edge), its pieces still take their
// widths once they are built: the app's `presses::background`, where the slice ends where the test says.
Item {
    id: root
    width: 800
    height: 220

    // The column's edge falls inside the first name.
    CodeLine {
        id: cutInName
        y: 60
        width: 90
        height: 30
        text: "Deleted feature/login-with-a-longer-name here and on origin"
        marks: [[8, "", undefined, 32], [53, "", undefined, 6]]
    }
    // The line opens on the name, as a discard list row does: what was done goes first, then the name's end.
    CodeLine {
        id: nameFirst
        y: 90
        width: 120
        height: 30
        text: "feature/login deleted both locally"
        marks: [[0, "", undefined, 13]]
    }
    CodeLine {
        id: longNameFirst
        y: 120
        width: 90
        height: 30
        text: "feature/login-with-a-longer-name deleted"
        marks: [[0, "", undefined, 32]]
    }

    // A name after words opening on a kanji: a full width, where the code face's `x` is about half of one.
    CodeLine {
        id: wideHead
        y: 160
        width: 400
        height: 30
        text: "Deleted 機能/ログイン here"
        marks: [[8, "branch", undefined, 7]]
    }
    TextMetrics {
        id: headLeast
        font: WordFace.nameFont(wideHead.pixelSize, Font.Normal)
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

    TestCase {
        name: "CodeLine"
        when: windowShown

        function test_a_name_cut_at_the_end_has_nothing_drawn_after_it() {
            const chip = root.find(cutInName, item => item.word === "feature/login-with-a-longer-name"
                                                      && item.cutAt !== undefined)
            tryVerify(() => chip.width > 0 && chip.cut, undefined, "the edge falls in the name")
            const after = root.find(cutInName, item => item.headText !== undefined && item.text === " here and on ")
            verify(!after.visible, "nothing after the cut name")
            verify(!root.find(cutInName, item => item.word === "origin" && item.cutAt !== undefined).visible)
        }

        function test_a_line_opening_on_its_name_loses_what_was_done_first() {
            const whole = root.find(nameFirst, item => item.word === "feature/login" && item.cutAt !== undefined)
            tryVerify(() => whole.width > 0 && nameFirst.cutting, undefined, "the edge falls past the name")
            verify(!whole.cut, "the name is whole")

            const chip = root.find(longNameFirst, item => item.word === "feature/login-with-a-longer-name"
                                                          && item.cutAt !== undefined)
            tryVerify(() => chip.width > 0 && chip.cut, undefined, "a name past the edge is cut in its turn")
            const after = root.find(longNameFirst, item => item.headText !== undefined && item.text === " deleted")
            verify(!after.visible, "nothing after the cut name")
        }

        /// A name the edge leaves no room for its own first character and the cut mark is not drawn — the words before
        /// it end on the cut mark (`moreAt`) — a pixel short of that room, however narrow another name's first glyph
        /// is: a name opening on a kanji stood as its mark and a `…` alone down to an `x`'s room. Its first character
        /// read whole: a picture past the 16 bits, an emoji with its variation selector — where a face draws them wider
        /// than their first code unit.
        function test_a_name_with_no_room_for_its_own_first_glyph_gives_way_to_the_words_data() {
            return [{ tag: "a kanji", name: "機能/ログイン", head: "機" },
                    { tag: "an emoji with its variation selector", name: "\u263A\uFE0F/feature", head: "\u263A\uFE0F" },
                    { tag: "a picture past the 16 bits", name: "\u{1F680}-ready", head: "\u{1F680}" }]
        }
        function test_a_name_with_no_room_for_its_own_first_glyph_gives_way_to_the_words(data) {
            wideHead.width = 400
            wideHead.text = "Deleted " + data.name + " here"
            wideHead.marks = [[8, "branch", undefined, data.name.length]]
            headLeast.text = data.head + WordFace.cutGlyph
            tryVerify(() => {
                const chip = root.find(wideHead, item => item.word === data.name && item.cutAt !== undefined)
                return chip !== null && chip.width > 0 && !wideHead.cutting
            }, undefined, "the whole line, where the name stands")
            const chip = root.find(wideHead, item => item.word === data.name && item.cutAt !== undefined)
            tryVerify(() => chip.parent.x > 0, undefined, "the name laid out after the words")
            const at = chip.parent.x
            const own = at + chip.markRoom + Math.ceil(headLeast.advanceWidth) + 1

            wideHead.width = own - 1
            tryCompare(wideHead, "moreAt", 0, undefined, "a pixel short of its own first character and the cut mark")
            verify(!chip.visible, "no name drawn as its mark and a cut mark alone")

            wideHead.width = own
            tryCompare(wideHead, "moreAt", -1, undefined, "room for its own first character: the name stands, cut")
            verify(chip.visible && chip.cut, "the name cut after its first character")
        }
    }
}
