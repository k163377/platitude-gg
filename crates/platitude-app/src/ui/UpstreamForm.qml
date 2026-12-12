import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui

// What the upstream question asks back: which remote, and which branch on it this one is measured against (the flow:
// `UpstreamFlow.qml`). Built from a `Component`, since it stands inside the question's bar.
//
// The remote is only picked; the branch name is typed, with a dropdown (user decision — ask before changing): its list
// is the branches the picked remote holds here, a shortcut for typing and nothing more, and the two boxes wear
// different grounds (デザイン規約 §選ぶ欄と打つ欄). Unlike the publish chooser, the remotes are the configured ones only,
// with no `Add remote…` row. A remote just written down holds no tracking ref yet, so the name's list has nothing to
// open (its mark drops) and typing answers.
//
// Its own width is the width both names stand whole at, as `PublishForm`'s is.
Item {
    id: upstreamForm

    /// The remotes this repository has — the whole set of answers, so this half only picks.
    required property var remotes
    /// The branches the chosen remote carries here, by the name half alone. Suggestions, not the set of answers.
    required property var branches
    /// Where the question opens: the remote and branch already configured, or the branch's own name where nothing is.
    required property string remote
    required property string branch

    signal remotePicked(int index)
    signal branchEdited(string name)
    /// Enter in the name box (デザイン規約 §立っている質問は 1 か所で聞く). Whether that answers, and what answering
    /// runs, is the bar's (`AskBar`).
    signal answered()

    /// For automation (no injected click opens either list offscreen) and `tst_askfields` (how the boxes share the
    /// row).
    property alias remotePick: remotePick
    property alias branchPick: upstreamBranchField
    /// The least width the pair takes (`AskPairRow.leastWidth`).
    readonly property real leastWidth: askRow.leastWidth

    implicitWidth: askRow.naturalWidth
    implicitHeight: askRow.implicitHeight

    // Shared out by `AskPairRow`, as `PublishForm`'s pair is: the typed name asks first, the remote takes what is left.
    AskPairRow {
        id: askRow
        width: upstreamForm.width
        remoteWanted: remotePick.wantedWidth
        nameWanted: upstreamBranchField.wantedWidth
        slashWidth: slash.implicitWidth
        AppCombo {
            id: remotePick
            leadMark: "remote"
            pickOnly: true
            // Both lists spread across the form to show each name whole, whatever the boxes gave way to.
            spreadWithin: upstreamForm
            Layout.minimumWidth: askRow.remoteFloor
            Layout.maximumWidth: askRow.remoteCeiling
            Layout.preferredWidth: askRow.remoteAsk
            model: upstreamForm.remotes
            wanted: upstreamForm.remote
            onActivated: index => upstreamForm.remotePicked(index)
        }
        Label {
            id: slash
            Layout.alignment: Qt.AlignVCenter
            text: "/"
            color: Theme.textMuted
            font.pixelSize: Theme.fontMd
        }
        // `wanted:` is only where the question opens: the first key breaks the binding and the box owns the name
        // (`AppCombo.wanted`), so a remote picked later swaps the list and leaves the name standing.
        AppCombo {
            id: upstreamBranchField
            leadMark: "branch"
            spreadWithin: upstreamForm
            Layout.minimumWidth: askRow.nameFloor
            Layout.maximumWidth: askRow.nameCeiling
            Layout.preferredWidth: askRow.nameWidth
            Layout.fillWidth: true
            model: upstreamForm.branches
            wanted: upstreamForm.branch
            onWantedChanged: upstreamForm.branchEdited(upstreamBranchField.wanted)
            // Enter, with the box's own list not standing in front of it (`AppCombo.submitted`).
            onSubmitted: upstreamForm.answered()
            Component.onCompleted: upstreamBranchField.forceActiveFocus()
        }
    }
}
