import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.words

// A new branch's name, asked inside the question's bar: one box, opening on the name the question offers, selected
// whole to be typed over (the flow: `WorktreeBranchFlow.qml`). Built from a `Component`, since it stands inside the
// bar. It grows to the bar's whole width, as the pair of boxes in `PublishForm` does.
ColumnLayout {
    id: nameForm

    /// The name the box opens holding, and holds while the flow keeps it (`nameEdited`).
    required property string name
    /// What is typed is no name the question takes (`NameVerdict.refused`): the frame says so, alone (user decision —
    /// ask before changing).
    required property bool refused

    signal nameEdited(string name)
    /// Enter in the box (デザイン規約 §立っている質問は 1 か所で聞く); whether that answers is the bar's (`AskBar`).
    signal answered()

    /// For automation: the box, what it holds and whether that is selected.
    property alias nameField: nameField

    SlimField {
        id: nameField
        leadMark: "branch"
        // As tall as the bar's pill, which shares the form's line (`AskBar.askColumns`).
        implicitHeight: Theme.controlHeight
        Layout.fillWidth: true
        placeholderText: Words.branchName
        refused: nameForm.refused
        text: nameForm.name
        onTextEdited: nameForm.nameEdited(nameField.text)
        onAccepted: nameForm.answered()
        // The question leaves the keyboard in its form (`AskBar.form`), the offered name selected whole.
        Component.onCompleted: {
            nameField.forceActiveFocus()
            nameField.selectAll()
        }
    }
}
