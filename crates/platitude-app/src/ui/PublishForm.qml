import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui

// The first push's question: where the branch goes and what it is called there (the flow: `PublishFlow.qml`).
// Built from a `Component`: it stands inside the question's bar, and the form is always one line — the destination
// and the name over there, nothing else. The destination is a dropdown, not chips: a fork-style repository has several
// remotes, and chips grow sideways one per remote and push the name out of the frame. Adding a remote is the dialog
// (`RemoteDialog`), not fields here: name + URL in the bar would drop the remote's own name and URL to a second line
// and leave the branch name beside the destination — the grouping backwards.
//
// Its own width is the width both names stand whole at (`AskPairRow.naturalWidth`); a width handed in is the row's to
// share out and moves none of it, so a form handed no width comes to rest.
Item {
    id: publishForm

    /// The remotes to choose from, with the add-remote row last.
    required property var choices
    /// The remote this repository pushes to (empty if none is marked); the list marks it.
    property string markedRemote: ""
    /// What is chosen now, and what the branch is to be called over there.
    required property string remote
    required property string branch

    signal remotePicked(int index)
    signal branchEdited(string name)
    /// Enter in the name box answers the question (デザイン規約 §立っている質問は 1 か所で聞く); whether it may is the
    /// bar's to weigh (`AskBar`).
    signal answered()

    /// For automation and `tst_askfields`: no injected click opens the list offscreen.
    property alias remotePick: remotePick
    property alias branchField: publishBranchField
    /// The least width the pair takes (`AskPairRow.leastWidth`).
    readonly property real leastWidth: askRow.leastWidth

    implicitWidth: askRow.naturalWidth
    implicitHeight: askRow.implicitHeight

    // The `<destination>/<name>` pair, shared out by `AskPairRow`.
    AskPairRow {
        id: askRow
        width: publishForm.width
        remoteWanted: remotePick.wantedWidth
        nameWanted: publishBranchField.wantedWidth
        slashWidth: slash.implicitWidth
        AppCombo {
            id: remotePick
            leadMark: "remote"
            pickOnly: true
            lastRowActs: true
            // The list spreads across the form to show each remote whole, whatever the box gave way to.
            spreadWithin: publishForm
            Layout.minimumWidth: askRow.remoteFloor
            Layout.maximumWidth: askRow.remoteCeiling
            Layout.preferredWidth: askRow.remoteAsk
            model: publishForm.choices
            markedRow: publishForm.markedRemote
            wanted: publishForm.remote
            onActivated: index => publishForm.remotePicked(index)
        }
        Label {
            id: slash
            Layout.alignment: Qt.AlignVCenter
            text: "/"
            color: Theme.textMuted
            font.pixelSize: Theme.fontMd
        }
        // Takes the slack; past its ceiling the text scrolls inside it.
        SlimField {
            id: publishBranchField
            leadMark: "branch"
            // As tall as the destination's box and the bar's pill, which shares the form's line (`AskBar.askColumns`).
            implicitHeight: Theme.controlHeight
            Layout.minimumWidth: askRow.nameFloor
            Layout.maximumWidth: askRow.nameCeiling
            Layout.preferredWidth: askRow.nameWidth
            Layout.fillWidth: true
            text: publishForm.branch
            onTextEdited: publishForm.branchEdited(text)
            onAccepted: publishForm.answered()
            Component.onCompleted: publishBranchField.forceActiveFocus()
        }
    }
}
