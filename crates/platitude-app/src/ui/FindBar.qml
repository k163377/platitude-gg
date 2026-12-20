pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.words

// Ctrl+F over the graph: a card that hangs from the top-right corner of the list, over it (デザイン規約 §コミットを探す).
// Headless: `find` / `find-next` / `find-prev`; the note under the card: `find-hint` / `find-hint-key`.
Rectangle {
    id: findBar

    property bool open: false
    /// Writable so a headless run can fill the box — keystrokes cannot be injected.
    property alias query: field.text
    /// A line is standing — the owner says what counts as one. Only then is there anything to count, `0 / 0` included.
    property bool searching: false
    /// How many rows the query matched, and which of them the view is on.
    property int matches: 0
    property int atMatch: 0
    /// Rows loaded: the widest the count can get, and the width its place is held at so the caret does not slide as
    /// the matches narrow (§コミットを探す).
    property int loaded: 0
    /// Something was typed that nothing answers. No state colour — nothing spills over and nothing waits for a hand
    /// (規約 §状態); the count says `0 / 0` and `unansweredNote` says why, under the card.
    property bool unanswered: false
    property string unansweredNote: ""
    /// The words of `unansweredNote` a press acts on (`noteActed`); `""` for none.
    property string unansweredAction: ""
    /// How wide the card may grow before it covers a subject's first character; the owner measures it.
    property real maxWidth: 0
    /// The searched list's width: under four `Metrics.findBoxW` it takes the box down to `Metrics.findBoxShare` of it.
    required property real placeWidth
    /// A note on what was typed, hung under the card once the typing stops and gone with the next keystroke
    /// (§コミットを探す). Empty: nothing to note.
    property string hint: ""
    /// What the note says: the line's own `hint` first — it says why there is no answer — else why nothing answers.
    readonly property string note: findBar.hint !== "" ? findBar.hint
                                                        : findBar.unanswered ? findBar.unansweredNote : ""
    /// The words of the note a press acts on: `unansweredAction` while that note is the one up, never on a `hint`.
    readonly property string noteAction: findBar.hint === "" && findBar.unanswered ? findBar.unansweredAction : ""
    /// The typing stopped a tooltip's wait ago — since the last keystroke, or since the card came up. Comes on a line
    /// with no note too, so the note verbs (`find-hint` / `find-hint-key`) wait on this, not on the note.
    readonly property bool typingStopped: typingPause.over
    /// Keeps the typing from stopping while set, for a picture of a keystroke's frame — the note it took down, which a
    /// completion and a grab on a loaded machine would outlast. False unless written from outside.
    property bool holdTyping: false
    /// The note is up: the typing stopped, on a line that has one.
    readonly property bool noteShown: findBar.open && findBar.typingStopped && findBar.note !== ""
    /// Automation: whether the caret is in the box — what a press on the note must leave as it was.
    readonly property bool boxFocused: field.activeFocus

    signal dismissed()
    /// The note's acting words were pressed (`actOnNote`).
    signal noteActed()
    /// Enter and Shift+Enter: on to the next match, back to the previous.
    signal nextRequested()
    signal previousRequested()

    /// Brings the card up with the caret in it; on a card already up, takes the focus back and selects the query.
    function raise() {
        findBar.open = true
        field.forceActiveFocus()
        field.selectAll()
        typingPause.begin()
    }
    function dismiss() {
        if (!findBar.open)
            return
        findBar.open = false
        typingPause.halt()
        findBar.dismissed()
    }
    /// Closes without `dismissed`: the press that landed elsewhere owns the keyboard, and the answer to `dismissed`
    /// would take the caret from the box that press landed in.
    function dropAway() {
        findBar.open = false
        typingPause.halt()
    }
    /// The note's acting words, pressed: the caret goes back to the box before `noteActed` — the note is a `CardText`,
    /// a `TextEdit` that takes the focus on a press, and the keys that step through matches (Enter, Shift+Enter)
    /// belong to the box.
    function actOnNote() {
        field.forceActiveFocus()
        findBar.noteActed()
    }
    /// Whether a press at `scenePos` (scene coordinates) landed on this card, `✕` and count included. `null` — a
    /// headless press with no place — is never on it. Why the press-away road carries the place: a press on the card's
    /// own `✕` is a press on the card, and without it the `✕` would take the card down by that road, `dismiss()` would
    /// find it shut, and the keyboard would be nobody's.
    function holds(scenePos) {
        if (!scenePos)
            return false
        const p = findBar.mapFromItem(null, scenePos)
        return p.x >= 0 && p.y >= 0 && p.x < findBar.width && p.y < findBar.height
    }

    // Hangs from the edge above, so only the lower corners are rounded — the note's, while it hangs below.
    bottomLeftRadius: findBar.noteShown ? 0 : Theme.radiusMd
    bottomRightRadius: findBar.bottomLeftRadius
    color: Theme.bgElevated
    border.width: Theme.borderWidth
    border.color: Theme.borderDefault

    // Grows with the query up to `maxWidth`, and the minimum wins over the cap. Built from what the parts *want*:
    // reading the card's own width back through a child's `Layout.maximumWidth` is a loop Qt settles at the minimum.
    implicitWidth: Math.max(findBar.minWidth, Math.min(findRow.wantedWidth + findRow.margins, findBar.maxWidth))
    implicitHeight: Theme.headerHeight
    readonly property real minWidth: findRow.minWidth + findRow.margins

    // Fades whole: a height animating while the contents keep their size looks broken halfway through.
    visible: opacity > 0
    opacity: findBar.open ? 1 : 0
    Behavior on opacity {
        NumberAnimation { duration: Metrics.animShortMs }
    }

    RowLayout {
        id: findRow
        anchors.fill: parent
        anchors.leftMargin: Theme.spaceSm
        anchors.rightMargin: Theme.spaceXs
        spacing: Theme.spaceSm
        // Between the card's edges and the row: a card that adds up to more than its parts hands the rest to the box,
        // which then rests wider than its own width.
        readonly property real margins: findRow.anchors.leftMargin + findRow.anchors.rightMargin
        readonly property real minWidth: findRow.fieldMinWidth + findRow.fixedWidth
        readonly property real wantedWidth:
            Math.max(findRow.fieldMinWidth, field.wantedWidth) + findRow.fixedWidth
        // Everything right of the box. The count's place is held with nothing typed and at no match alike, so crossing
        // either edge does not move the box's left edge — the card hangs from the right.
        readonly property real fixedWidth: count.place + findRow.spacing + closeButton.implicitWidth + findRow.spacing

        // The box at rest (デザイン規約 §レイアウト初期値), here its floor: the query grows it from there.
        readonly property real fieldMinWidth: Math.min(Metrics.findBoxW, findBar.placeWidth * Metrics.findBoxShare)

        SlimField {
            id: field
            Layout.fillWidth: true
            Layout.minimumWidth: findRow.fieldMinWidth
            placeholderText: qsTr("Find commits")
            onTextChanged: typingPause.begin()
            Keys.onEscapePressed: findBar.dismiss()
            Keys.onPressed: event => {
                if (event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter)
                    return
                if (event.modifiers & Qt.ShiftModifier)
                    findBar.previousRequested()
                else
                    findBar.nextRequested()
                event.accepted = true
            }
        }
        // Emptied by its text, never hidden: a Layout skips an invisible item and its spacing with it, and the row
        // would no longer add up to `fixedWidth`.
        PlainTextLabel {
            id: count
            text: findBar.searching ? qsTr("%1 / %2").arg(findBar.atMatch).arg(findBar.matches) : ""
            color: Theme.textSecondary
            font.pixelSize: Theme.fontSm
            // Held at its widest (`loaded`) and right-aligned, so the numbers grow away from the box. Taken up to a
            // whole pixel: the row lays its parts at whole pixels, and a fraction here would be taken off the box.
            readonly property real place: Math.ceil(widest.implicitWidth)
            Layout.preferredWidth: count.place
            horizontalAlignment: Text.AlignRight
            PlainTextLabel {
                id: widest
                visible: false
                font: count.font
                text: qsTr("%1 / %2").arg(findBar.loaded).arg(findBar.loaded)
            }
        }
        CloseToolButton {
            id: closeButton
            Layout.alignment: Qt.AlignVCenter
            Accessible.name: qsTr("Close the find bar")
            onClicked: findBar.dismiss()
        }
    }

    // A keystroke starts the wait over and takes down a note already up: a hand still typing has not stopped to read.
    // The wait is a tooltip's — the note is one more fact about what is in the box (規約 §hover のツールチップ).
    Timer {
        id: typingPause
        property bool over: false
        function begin() {
            typingPause.over = false
            typingPause.restart()
        }
        function halt() {
            typingPause.over = false
            typingPause.stop()
        }
        interval: Metrics.tipDelayMs
        // Held (`holdTyping`), the wait runs on rather than ending, so the typing still stops a wait after the hold
        // lets go.
        repeat: findBar.holdTyping
        onTriggered: {
            if (!findBar.holdTyping)
                typingPause.over = true
        }
    }
    // Under the card, outside its height: the graph steps out from under the card by that height (`findClears`), and a
    // note that comes and goes with the typing must not move the rows. It shares the card's bottom line and takes over
    // its rounded corners. Comes and goes at once, like a tooltip.
    Rectangle {
        anchors.top: parent.bottom
        anchors.topMargin: -Theme.borderWidth
        anchors.left: parent.left
        anchors.right: parent.right
        implicitHeight: noteWords.implicitHeight + 2 * Theme.spaceXs
        visible: findBar.noteShown
        bottomLeftRadius: Theme.radiusMd
        bottomRightRadius: Theme.radiusMd
        color: Theme.bgElevated
        border.width: Theme.borderWidth
        border.color: Theme.borderDefault
        // A `CardText`, the field whose words can carry a link: the place a press acts on is underlined in the line
        // (as the report bar's `see GIT COMMANDS`).
        CardText {
            id: noteWords
            anchors.verticalCenter: parent.verticalCenter
            anchors.left: parent.left
            anchors.right: parent.right
            // Level with the box's own words, and wrapped rather than cut: the card may be at its narrowest.
            anchors.leftMargin: findRow.anchors.leftMargin + field.leftPadding
            anchors.rightMargin: findRow.anchors.leftMargin
            text: findBar.note
            markup: findBar.noteAction === "" ? ""
                    : Words.placeInSentence(findBar.note, findBar.noteAction, "find:further",
                                            noteWords.pointedLink !== "" ? Theme.textPrimary : Theme.textSecondary)
            color: Theme.textSecondary
            pixelSize: Theme.fontSm
            onLinkAsked: findBar.actOnNote()
        }
    }
}
