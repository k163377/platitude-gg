import QtQuick
import platitude
import platitude.ui

// The road off the tab in front, held while git is at the writes asked there (`TabsModel::holds`; the user decision
// and the roads are `models/tabs/leave.rs`'s): the model says it held one (`leaveHeld`), this stands the wait up
// (`GitWaitDialog`) and asks after it on the dialog's timer (`TabsModel.pollLeave`); the discard throws the writes
// away and takes the road (`TabsModel.forceLeave`), and the `✕` drops the road and leaves them running
// (`TabsModel.dropLeave`). The road is the model's to take or drop: the dialog only asks, and closes on the answer.
// Headless: `git-wait`.
//
// The user must `anchors.fill` it over the window: the dialog sizes off its parent (the `WindowDialogSeat` trap).
Item {
    id: gate

    required property TabsModel tabsModel
    /// The harness's door to the dialog (`WindowAutoActDriver`): null until a road is first held, or up front with
    /// [`keepBuilt`].
    readonly property var dialog: dialogSeat.item
    /// The dialog built up front, for a caller that reads it before a road is held (the harness, `WindowHarness`).
    /// False in every window a person opens: a held road is rare, so the dialog is built by the first
    /// (rules-refs/app-ui.md「窓が黙って実体化するダイアログは Loader の後ろに置く」).
    property bool keepBuilt: false

    /// The dialog's question, put to the model, which takes or drops the road as it answers.
    function waited() {
        const word = gate.tabsModel.pollLeave()
        if (word === "waiting")
            return "waiting"
        return word === "stayed" ? "failed" : "done"
    }

    Connections {
        target: gate.tabsModel
        // Said from inside the model's own call, so nothing here calls back into it: the dialog asks on its timer.
        function onLeaveHeld(closing) {
            // The build is synchronous, so the dialog is there on the next line.
            dialogSeat.active = true
            dialogSeat.item.purpose = closing ? "close" : "leave"
            dialogSeat.item.open()
        }
    }

    Loader {
        id: dialogSeat
        anchors.fill: parent
        active: gate.keepBuilt
        sourceComponent: GitWaitDialog {
            check: gate.waited
            onAbandoned: gate.tabsModel.forceLeave()
            onCancelled: gate.tabsModel.dropLeave()
        }
    }
}
