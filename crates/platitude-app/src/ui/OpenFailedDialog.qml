import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.words

// The folder the picker handed over cannot be opened. A window of its own: the folder never became a tab, so there is
// nothing for a bar to stand over (デザイン規約 §可否・警告の出し場所). The picker's road alone comes here — where a
// failure is said is the road's, its words the kind's (デザイン規約 §リポジトリを開く), and the words are
// `OpenWords.openFailure`'s alone (a sibling, not a variant: `OpenFailedScreen`). Headless: `open-not-a-repo` /
// `open-bare` / `open-not-a-repo-retry` / `open-not-a-repo-cancel`.
//
// The path sits right under the heading, in the same seat for every kind: the picker is closed and a tab names only
// the leaf, so this line alone names the folder. `Choose again…` opens the picker at the picked folder's parent
// (`near`, `urlpath::picker_folder_url`): the repository looked for is usually beside it, the reason the picker opens
// beside an open repository. Backing out has one shape: `Cancel`, Escape, and backing out of the picker opened again
// all land on the screen from before this began — undoing one step instead would give `Cancel` a "back" meaning and
// leave Escape the only way out of the loop. With no tab, the empty window's `Open repository…` is that screen. The
// same folder taken again says the same words, the same number of times.
AppDialog {
    id: openFailedDialog

    /// What was picked, and what git made of it: `plain` (no repository here or in any folder above), `bare` (one with
    /// no working tree), `untrusted` (one another account owns — `message` is git's answer, with the line that allows
    /// it), `config` (a configuration file git could not open — `message` is its answer, naming the file), or `other`
    /// (git had trouble of its own — `message` is its answer).
    property string path: ""
    property string kind: ""
    property string message: ""
    /// The folder to bring the picker back up at, decided in Rust.
    property string near: ""

    /// Show me the picker again, at `near`.
    signal chooseAnother(string near)

    function show(path, kind, message, near) {
        openFailedDialog.path = path
        openFailedDialog.kind = kind
        openFailedDialog.message = message
        openFailedDialog.near = near
        openFailedDialog.open()
    }

    function retry() {
        const near = openFailedDialog.near
        openFailedDialog.close()
        openFailedDialog.chooseAnother(near)
    }

    // The way on takes the focus: the other button is what Escape already does.
    onOpened: actions.acceptButton.forceActiveFocus()

    /// Every gap, padding included, starts a selection (規約 §右のペインの字は掴める) — a modal has no way to the
    /// command log, so this is all there is to copy. Headless: `open-dialog-sweep`.
    textContent: failedColumn

    contentItem: ColumnLayout {
        id: failedColumn
        spacing: Theme.spaceLg

        CardText {
            Layout.fillWidth: true
            pixelSize: Theme.fontXl
            weight: Theme.fontWeightStrong
            // One line (§長さ): "not a repository" already says what git says about parent folders. Shared with the
            // tab's failure screen (`OpenWords.openFailure`).
            text: OpenWords.openFailure(openFailedDialog.kind)
        }
        // The folder, wrapped whole: a cut path would hand a dragging reader a `…`.
        CardText {
            Layout.fillWidth: true
            color: Theme.textSecondary
            text: openFailedDialog.path
        }
        // The reader's own step, in this application's words and colour (`OpenWords.openFailureNext`).
        CardText {
            Layout.fillWidth: true
            visible: text !== ""
            text: OpenWords.openFailureNext(openFailedDialog.kind)
        }
        // git's words, and the only red here: the gate that reports a git it cannot use draws the line the same way
        // (`StartupGate`).
        CardText {
            Layout.fillWidth: true
            visible: OpenWords.openFailureQuotesGit(openFailedDialog.kind)
            color: Theme.danger
            text: openFailedDialog.message
        }

        DialogActions {
            id: actions
            cancelText: Words.cancel
            acceptKind: "folder"
            // `again`, not "another": `another` claims the folder was the wrong one, which `other` cannot say and
            // `config` contradicts (the fix is to choose the same folder again); the other kinds' headings already say
            // it, so nothing is lost.
            acceptText: qsTr("Choose again…")
            onCancelled: openFailedDialog.close()
            onAccepted: openFailedDialog.retry()
        }
    }
}
