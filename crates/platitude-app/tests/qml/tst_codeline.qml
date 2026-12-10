import QtQuick
import QtTest
import platitude.ui

// One line of words and code names (`CodeLine`) as its column cuts it: cut at the end inside a name, nothing after that
// name is drawn. Built in the background a slice at a go (a list's row past its edge), its pieces still take their
// widths once they are built: the app's `presses::background`, where the slice ends where the test says.
Item {
    id: root
    width: 800
    height: 180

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
    }
}
