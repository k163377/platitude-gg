import QtQuick
import QtTest
import platitude.ui

// The name box a question holds (`BranchNameForm`): the names in its refusal's line stand behind their marks on the
// refusal's own tip, and only there — the box's other tip, the whole of a cut name (`SlimField.cutTip`), says the
// typed name, where marks placed for the refusal's words would stand on letters of another line.
Item {
    id: root
    width: 600
    height: 200

    readonly property var marks: [["Conflicts with ".length, "branch", undefined, "main".length]]

    BranchNameForm {
        id: form
        width: 300
        name: "main/topic"
        refused: true
        refusedWhy: "Conflicts with main, which would have to be a folder"
        refusedMarks: root.marks
    }

    TestCase {
        name: "BranchNameForm"
        when: windowShown

        function test_the_refusals_names_are_marked_on_its_own_tip_alone() {
            compare(form.refusalTip.marksNow, root.marks, "the refusal's tip marks its names")
            compare(form.nameField.cutTip.marksNow.length, 0, "the cut name's tip marks none of them")
        }
    }
}
