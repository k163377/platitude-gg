import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.words

// A new branch's name, asked inside the question's bar: one box, opening on the name the question offers — selected
// whole to be typed over — or empty (the flows: `WorktreeBranchFlow.qml`, `CommitBranchFlow.qml`). Built from a
// `Component`, since it stands inside the bar. It grows to the bar's whole width, as the pair of boxes in `PublishForm`
// does.
ColumnLayout {
    id: nameForm

    /// The name the box opens holding, and holds while the flow keeps it (`nameEdited`).
    required property string name
    /// What is typed is no name the question takes (`NameVerdict.refused`): the frame says so.
    required property bool refused
    /// Why, and the branches, tags or remotes that line names, behind their marks (`NameVerdict.refusedWhy` /
    /// `refusedMarks`): said in the window's tooltip while the refusal stands, as every name box's (デザイン規約 §hover の
    /// ツールチップ「入力の拒否への補足は一律」) — but flush under the box first, over it only where there is no room:
    /// over it stand the bar's heading and line, what the question asks (`TipAsk.under`, as the bar's pill; user
    /// decision — ask before changing). Empty for a question whose frame alone says it (`WorktreeBranchFlow`, user
    /// decision — ask before changing).
    property string refusedWhy: ""
    property var refusedMarks: []
    /// For automation: the box, what it holds and whether that is selected.
    property alias nameField: nameField
    /// The refusal is up on the box — the seat's own answer (`TipAsk.shown`), for the runs.
    readonly property bool tipShown: refusalTip.shown
    readonly property TipAsk refusalTip: TipAsk {
        id: refusalTip
        target: nameField
        // That tip answers what is typed, not a hand: it stands until the typing changes it (`TipAsk.typed`).
        asked: nameForm.refused && nameField.activeFocus && nameForm.refusedWhy !== ""
        typed: true
        under: true
        words: nameForm.refusedWhy
        // The tip's own: the box's other tip, a cut name's whole line (`SlimField.cutTip`), reads the box's.
        marks: nameForm.refusedMarks
    }

    signal nameEdited(string name)
    /// Enter in the box (デザイン規約 §立っている質問は 1 か所で聞く); whether that answers is the bar's (`AskBar`).
    signal answered()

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
