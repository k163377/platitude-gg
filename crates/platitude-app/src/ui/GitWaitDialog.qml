import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude
import platitude.ui
import platitude.ui.face

// The window was asked to close, or the tab in front to give way, while git is still at the writes somebody asked
// for: the close or the road off the tab waits for git to answer them (`WindowQuitGate`, `WindowLeaveGate`; the reads
// behind them are not waited for) and says so here. A dialog, because the subject is the window or the tab itself
// (デザイン規約 §可否・警告の出し場所). All answered, the owner goes on; one failed, it stays, and the page in front
// says why.
//
// **A loading mode with two ways out** (user decision — ask before changing), and modal — a press that queued another
// write would move the moment this waits for. The `✕` (and Escape, as every dialog's) walks away from the close or
// the road: the owner stays where it is, and git carries on with the writes. The other goes at once and gives up on
// what git has not answered yet — a write still queued never runs, a push under way is cancelled; a local write git
// is running runs to its end, since stopped part way it would leave the repository half-written
// (`RepoSession::abandon_asked_writes`) —, pressed through at the heaviest weight the app has, the `merge --abort`
// button's: red words, frame and mark, three presses (デザイン規約 §回数押しの色; user decision — ask before changing:
// a push thrown away unseen is worse than any discard the record keeps, and the dialog does not say what went).
// The dim is only the dimmer Qt brings with the modal: laying a second one would invent a new colour. The face is a
// ring, a heading and one line, however long the wait runs
// (デザイン規約 §進行中・回数押しの定数「ボタンでない席でも言葉は残る」; user decision — ask before changing), with
// the `✕` in the top-right corner and the discard under it at the foot, as the question bar stands its `✕` and its
// pill (`AskBar`'s `askColumns`; user decision — ask before changing).
AppDialog {
    id: gitWaitDialog

    /// What waits: `quit` (the window), `close` (the tab in front) or `leave` (the road off the tab in front).
    property string purpose: "quit"
    /// Asked on each sample: `waiting`, `done` once every write waited for has been answered, or `failed` once one of
    /// them failed. The owner's: what it waits on and what a failure is are its own.
    property var check: null

    /// Every write waited for has been answered: the dialog is down, and the owner goes on.
    signal settled()
    /// One of them failed: the dialog is down, and the owner stays.
    signal failed()
    /// The discard was pressed through: the dialog is down, and the owner gives up the writes and goes.
    signal abandoned()
    /// Walked away from (the `✕`, Escape): the dialog is down, the owner stays, and the writes run on.
    signal cancelled()

    /// Escape takes this down, as the `✕` does. Read off `closePolicy` itself, so `quit-locked` goes red if the bit
    /// goes.
    readonly property bool escapes: (gitWaitDialog.closePolicy & Popup.CloseOnEscape) !== 0

    /// How many closes this lock has turned away (Alt+F4 and the like; `quit-locked` reads it). Raised **from inside
    /// `WindowQuitGate.gateClose`** — a tally kept beside the veto would go on rising after the veto was gone.
    property int vetoes: 0
    function noteVeto() {
        gitWaitDialog.vetoes++
    }

    /// The discard, for a caller that presses it through without a hand (`ActionButton.completeHold`).
    readonly property alias wayOut: discardButton
    /// The `✕`, for a caller that presses it without a hand (`AbstractButton.click`).
    readonly property alias stayMark: closeMark

    /// Go on at the answer. Cleared from outside where the wait itself is being looked at — a write landing mid-look
    /// would take the window down.
    property bool selfCloses: true

    /// How the dialog is being taken down — `settled`, `failed` or `abandoned`; empty for a walk-away, which comes by
    /// Escape too, where nothing here is asked first. Said once it is down (`onClosed`).
    property string ending: ""
    function endWith(how) {
        gitWaitDialog.ending = how
        gitWaitDialog.close()
    }
    /// The `✕`'s body (Escape closes the dialog itself, `AppDialog`'s `closePolicy`).
    function walkAway() {
        gitWaitDialog.endWith("")
    }
    onClosed: {
        const how = gitWaitDialog.ending
        gitWaitDialog.ending = ""
        if (how === "settled")
            gitWaitDialog.settled()
        else if (how === "failed")
            gitWaitDialog.failed()
        else if (how === "abandoned")
            gitWaitDialog.abandoned()
        else
            gitWaitDialog.cancelled()
    }

    // Nothing but Escape needs a guard: a modal popup already seals the pointer and the window's `Shortcut`s (Qt
    // 6.10.3; F5 and Ctrl+F in `Main`, the Escape of `AskBar` / `NoticeBar`), so dropping them by hand would be dead
    // code.

    // Two columns: the words, and at the right the `✕` in the corner over the discard at the foot.
    contentItem: Item {
        id: waitColumns
        implicitHeight: Math.max(waitText.implicitHeight,
                                 closeMark.y + closeMark.height + Theme.spaceXs + discardButton.height)

        ColumnLayout {
            id: waitText
            anchors.left: parent.left
            anchors.right: parent.right
            // The right column (the discard is wider than the `✕`'s mark) and the gap in front of it (`AskBar`).
            anchors.rightMargin: discardButton.width + Theme.spaceMd
            anchors.top: parent.top
            spacing: Theme.spaceLg

            RowLayout {
                id: headingRow
                Layout.fillWidth: true
                spacing: Theme.spaceSm
                // The head of the words, turning about its middle on their capitals' middle (デザイン規約 §アイコンの席
                // の文頭記号) — the words' top is the row's.
                SpinnerIcon {
                    id: waitRing
                    wordSize: waitWords.pixelSize
                    Layout.preferredWidth: waitRing.width
                    Layout.preferredHeight: waitRing.height
                    Layout.alignment: Qt.AlignTop
                    Layout.topMargin: Math.round(waitWords.baselineOffset
                                                 - WordFace.drawnCapitalMiddle(waitWords.pixelSize)
                                                 - waitRing.height / 2)
                    spinning: gitWaitDialog.opened
                }
                CardText {
                    id: waitWords
                    Layout.alignment: Qt.AlignTop
                    Layout.fillWidth: true
                    pixelSize: Theme.fontXl
                    weight: Theme.fontWeightStrong
                    text: gitWaitDialog.purpose === "close" ? qsTr("Closing the tab when git finishes")
                        : gitWaitDialog.purpose === "leave" ? qsTr("Switching when git finishes")
                        : qsTr("Closing when git finishes")
                }
            }
            // One line (§長さ). Neither the command nor how many is said: there may be several, and a write may belong
            // to a tab already gone (user decision — ask before changing).
            CardText {
                Layout.fillWidth: true
                color: Theme.textSecondary
                text: qsTr("Waiting for background git work to finish.")
            }
        }
        // In the top-right corner, as the question bar's: the mark's right edge on the discard's and its top on the
        // heading's. The mark is a step up from the bars' (`SettingsHeader`'s): it stands beside a `fontXl` heading.
        CloseToolButton {
            id: closeMark
            markSize: Theme.iconMd
            x: waitColumns.width - closeMark.width + (closeMark.width - closeMark.markSize) / 2
            y: headingRow.y - (closeMark.height - closeMark.markSize) / 2
            Accessible.name: gitWaitDialog.purpose === "close" ? qsTr("Keep the tab open")
                           : gitWaitDialog.purpose === "leave" ? qsTr("Stay on this tab")
                           : qsTr("Keep the window open")
            // What the `✕` leaves alone, the one point its mark cannot say (規約 §hover のツールチップ).
            tip: qsTr("git carries on with the work")
            onClicked: gitWaitDialog.walkAway()
        }
        // The `merge --abort` button's dress (`OpExitCard`'s `abortButton`): the words are red because the gesture is a
        // hold (§回数押し), and the fill fills the frame. At the foot of the right column, as the question bar's pill.
        ActionButton {
            id: discardButton
            x: waitColumns.width - discardButton.width
            y: waitColumns.height - discardButton.height
            implicitHeight: Theme.controlHeight
            activeFocusOnTab: true
            words: gitWaitDialog.purpose === "close" ? qsTr("Discard and close")
                 : gitWaitDialog.purpose === "leave" ? qsTr("Discard and switch")
                 : qsTr("Discard and quit")
            tone: Theme.danger
            frameColor: Theme.danger
            holdPresses: Metrics.holdPressesWarned
            onHeld: gitWaitDialog.endWith("abandoned")
        }
    }

    // Asks the owner after the writes on a timer: the last can end in a session a closed tab left behind, which no
    // model of this window hears. Off without `selfCloses`; the gate and the veto stay real either way.
    SampleTimer {
        running: gitWaitDialog.opened && gitWaitDialog.selfCloses && gitWaitDialog.check !== null
        onTriggered: {
            const state = gitWaitDialog.check()
            if (state === "waiting")
                return
            gitWaitDialog.endWith(state === "failed" ? "failed" : "settled")
        }
    }
}
