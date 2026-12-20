import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.face
import platitude.ui.words

// One row of the stopped operation's card: `AppMenuItem`'s row standing in a pane — the menu's chip, sentence and hold
// mark exactly, so the menu's reader reads it untaught. Not `MenuItem` itself, which only lays out inside a Menu. **The
// sentence wraps where a menu's is cut** (user decision — ask before changing): a menu is as wide as its widest row and
// says the rest on hover, while this card is only as wide as the pane — and what a row does is the one thing it is
// there to say. The chip, the mark and the note stand on the first line. Where the sentence beside the chip would break
// inside a word, it goes down under the chip instead, whole words to a line (`stacked`; user decision — ask before
// changing; the card asks it of every row at once, so the rows keep one shape): the card stands in a pane as narrow as
// its floor rather than widen it, which would fold the list before the right pane gave way.
Item {
    id: opRow

    /// The git flag, in git's own spelling.
    property string code: ""
    /// What the flag does, in words.
    property string text: ""
    /// A short tag after the words, as `AppMenuItem.note`: what running the row costs, or that it costs nothing.
    property string note: ""
    /// Pressed this many times, for a row that takes something away. Zero is an ordinary row (デザイン規約 §回数押し).
    property int holdPresses: 0
    /// How far into the presses the row has got, 0 to 1.
    readonly property alias holdProgress: holdDrive.progress
    /// The count the gesture under way was given, else the live one (`HoldDriver.armedPresses`). A tag worked out from
    /// the same answer reads this, so the wording holds between presses.
    readonly property alias armedPresses: holdDrive.armedPresses
    /// What the presses are aimed at (`HoldDriver.premise`): the stop the row is a way out of, which can give way to
    /// another between two presses with the count the same (`WorktreeModel.opStop`).
    property alias premise: holdDrive.premise
    /// `warning` unless the row names `danger` itself — the card's held rows do: what they throw away is the work of
    /// the stopped operation, which the discard record does not keep (デザイン規約 §回数押し の色の表). The default is
    /// `AppMenuItem.holdTone`'s, on the same terms (user decision — ask before changing).
    property color holdTone: Theme.warning
    /// The width this row's chip asks the card's shared column to hold, so every sentence starts on the same x.
    readonly property real codeColSeat: codeLabel.implicitWidth
    /// The column the card settled on.
    property real codeColW: 0
    /// The sentence stands under the chip rather than beside it (`OpExitCard.stacked`).
    property bool stacked: false
    /// Beside the chip, the sentence would break inside a word: its widest word is wider than the room the chip, the
    /// note and the gaps leave it. Read off the row's own width, so it does not move with `stacked`. The chip and the
    /// note in whole pixels, as the layout hands them out (`AppMenuItem.besideWords`); the margins and the gaps the
    /// grid's own (`opWords`).
    readonly property bool breaksBeside: opWords.width
        - Math.ceil(Math.max(opRow.codeColW, codeLabel.implicitWidth)) - opWords.columnSpacing
        - (opRow.note !== "" ? Math.ceil(noteLabel.implicitWidth) + opWords.columnSpacing : 0)
        < Math.ceil(widestWord.contentWidth)
    /// How far the words are pushed in to leave room for the mark — the same on every row, confirmed or not.
    property real leadSeat: 0
    /// How far the fill reaches past the row into the card's side padding (`HoldFill.bleed`).
    property real fillBleed: 0
    /// The row's work is out — git running it, or what it left still being read again (`OpExitCard.commandOut`): the
    /// full fill waits on it past the floor, with the ring in the mark's seat (デザイン規約 §回数押し).
    property bool waiting: false
    /// Why the row cannot be pressed, said on hover; empty where its reason shows elsewhere — the band's running
    /// command and the reading behind it, the same wait's tail; the conflicted rows — and a disabled row keeps quiet
    /// (デザイン規約 §無効).
    property string blockedWhy: ""

    /// Run, whichever gesture this row takes.
    signal picked()

    /// Automation: run the row to its end — every press at once where it takes several, the plain press where not. A
    /// row turned off answers it as it answers a hand: not at all. Answers whether the presses went in. A click row
    /// emits `picked()` itself: `HoldDriver.runOut()` does nothing at `holdPresses <= 0`, and `--continue` / `--quit`
    /// / a free `--skip` would sit silent to the watchdog.
    function completeHold() {
        if (!opRow.enabled)
            return false
        if (opRow.holdPresses <= 0)
            opRow.picked()
        else
            holdDrive.runOut()
        return true
    }
    readonly property bool holding: opRow.holdProgress > 0
    /// The presses' fill, or the red pushing back presses dropped under the hand (`HoldDriver.spoilPainted`), is on the
    /// row: what stands over it lifts.
    readonly property bool overFill: opRow.holding || holdDrive.spoilPainted
    /// Presses just dropped under the hand (`HoldDriver.spoiled`), on a row that can still be pressed: a `!` stands off
    /// the end of the row's words. A row turned off warns of nothing (デザイン規約 §無効), as a menu row's does.
    readonly property bool alertShown: holdDrive.spoiled && opRow.enabled
    /// Where the sentence's last line ends and where it starts down the sentence, in the sentence's own coordinates —
    /// what the `!` of dropped presses follows.
    property real lastLineEnd: 0
    property real lastLineTop: 0
    /// A gesture is under way, its completion included (`HoldDriver.gesturing`).
    readonly property alias gesturing: holdDrive.gesturing

    /// One line of the sentence; the row is a menu row's height for the first and grows by each one after it.
    readonly property real lineHeight: rowLabel.lineCount > 0 ? rowLabel.implicitHeight / rowLabel.lineCount
                                                              : rowLabel.implicitHeight
    /// The first line's band: the taller of the sentence's line and the chip, each piece of the first line centred in
    /// it. The chip's family and the sentence's differ by OS, so a margin worked out from one alone can go negative.
    readonly property real firstBand: Math.max(opRow.lineHeight, codeLabel.implicitHeight)
    /// How far the words move up to stand their first line's capitals on the middle of a menu row's band, as a menu
    /// row's words stand (`AppMenuItem.capsLift`).
    readonly property real capsLift: -WordFace.capitalDropOf(rowLabel.baselineOffset, rowLabel.font.pixelSize,
                                                             opRow.lineHeight)
    // Stacked, every line of the sentence stands under the first line's band.
    implicitHeight: !opRow.visible ? 0
                  : Theme.rowHeight + rowLabel.implicitHeight - (opRow.stacked ? 0 : opRow.lineHeight)
    // The whole row, as a menu row says its own (`AppMenuItem`). A screen reader's press runs a row of one press; a
    // counted row is left to the keys, the one way past the pointer (デザイン規約 §回数押し).
    Accessible.role: Accessible.Button
    Accessible.name: [opRow.code, opRow.text, opRow.note].filter(part => part !== "").join(" ")
    Accessible.description: opRow.holdPresses > 0 ? Words.pressToActivate(opRow.holdPresses) : ""
    Accessible.onPressAction: if (opRow.enabled && opRow.holdPresses <= 0) opRow.picked()

    /// Over the fill the words lift, the wait included: the row goes off while its own work runs.
    readonly property bool lifted: opRow.overFill && (opRow.enabled || holdDrive.done)
    // One colour for the chip and the sentence, so the chip cannot disagree with its sentence; a confirmed row wears
    // its cost before it is touched (デザイン規約 §状態).
    readonly property color wordColor: opRow.lifted ? Theme.textOnAccent
                                     : !opRow.enabled ? Theme.textMuted
                                     : opRow.armedPresses > 0 ? opRow.holdTone
                                     : Theme.textPrimary
    /// The tag after the words: `textSecondary`, and the words' colour where they have one of their own — lifted over
    /// the fill, grey where they grey (a lit tag in a grey row reads as the part that still works, デザイン規約 §無効).
    readonly property color noteColor: opRow.lifted ? Theme.textOnAccent
                                     : !opRow.enabled ? Theme.textMuted : Theme.textSecondary
    /// The row cannot be pressed: grey words, and the press mark keeps its tone a step down, as a menu row's does
    /// (`AppMenuItem.holdOff`, which says why a fill keeps it out).
    readonly property bool holdOff: !opRow.enabled && !opRow.holding
    readonly property color holdInk: opRow.holdOff ? opRow.holdTone : opRow.wordColor

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusSm
        color: rowHover.containsMouse && opRow.enabled && !opRow.overFill ? Theme.bgHover : "transparent"
        HoldFill {
            progress: opRow.holdProgress
            tone: opRow.holdTone
            dimmed: holdDrive.dimmed
            bleed: opRow.fillBleed
            kept: holdDrive.spoilKept
            sweep: holdDrive.spoilSweep
            sweepFade: holdDrive.spoilSweepFade
        }
    }
    // Presses dropped under the hand shake the row, as a toolbar button shakes (`HoldDriver.spoilShift`).
    transform: Translate {
        x: holdDrive.spoilShift
    }

    // In the seat the words leave for it at the row's left edge, centred there as a menu row's mark is
    // (`AppMenuItem`). The head of the row's words: as tall as the sentence's capitals and on their middle, its
    // first line's (デザイン規約 §アイコンの席 の文頭記号) — the chip's, once the sentence stands under it.
    HoldIcon {
        id: holdMark
        x: Math.round((opRow.leadSeat - holdMark.width) / 2)
        y: WordFace.drawnCapitalTop(opWords.y + (opRow.stacked ? codeSeat.y + codeLabel.y + codeLabel.baselineOffset
                                                               : rowLabel.y + rowLabel.baselineOffset),
                                    holdMark.size, holdMark.height)
        size: rowLabel.font.pixelSize
        progress: opRow.holdProgress
        presses: opRow.armedPresses
        tint: opRow.holdInk
        off: opRow.holdOff
        visible: opRow.armedPresses > 0 && !holdDrive.loading
    }
    // The ring the row's work turns in the mark's seat once the floor has passed (`HoldDriver.loading`).
    SpinnerIcon {
        x: holdMark.x + Math.round((holdMark.width - width) / 2)
        y: holdMark.y + Math.round((holdMark.height - height) / 2)
        wordSize: holdMark.size
        tint: opRow.wordColor
        spinning: holdDrive.loading
    }
    // Presses just dropped under the hand (`alertShown`): a `!` on the right shoulder of the sentence's last line,
    // wherever it wraps — words with no chip, so on that line's top (`WordShoulderMark.lineTop`) — half a gap inside the
    // card's frame, which stands the bleed past the row (`fillBleed`).
    WordShoulderMark {
        visible: opRow.alertShown
        tint: opRow.lifted ? Theme.textOnAccent : Theme.warning
        wordEnd: opWords.x + rowLabel.x + Math.ceil(opRow.lastLineEnd)
        wordBaseline: opWords.y + rowLabel.y + opRow.lastLineTop + rowLabel.baselineOffset
        size: rowLabel.font.pixelSize
        bare: true
        lineTop: opWords.y + rowLabel.y + opRow.lastLineTop
        frameRight: opRow.width + opRow.fillBleed
    }

    // `AppMenuItem`'s padding, so the card's rows and a menu's read alike. Hung from the top with the first line
    // centred in a menu row's band and lifted to its capitals as a menu row's words are (`capsLift`), so a one-line
    // row stands where a menu row's words do. Stacked, the sentence takes the line under the chip's, from the chip's
    // left edge across the row, and the note stays at the first line's end.
    GridLayout {
        id: opWords
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.leftMargin: Theme.spaceXs + opRow.leadSeat
        anchors.rightMargin: Theme.spaceXs
        anchors.topMargin: (Theme.rowHeight - opRow.firstBand) / 2 + opRow.capsLift
        columns: 3
        rowSpacing: 0
        columnSpacing: Theme.spaceSm
        Item {
            id: codeSeat
            Layout.row: 0
            Layout.column: 0
            Layout.alignment: Qt.AlignTop
            // As tall as the first line's band, so a sentence under it starts under the band.
            Layout.topMargin: (opRow.firstBand - codeLabel.implicitHeight) / 2
            Layout.bottomMargin: (opRow.firstBand - codeLabel.implicitHeight) / 2
            implicitWidth: Math.max(opRow.codeColW, codeLabel.implicitWidth)
            implicitHeight: codeLabel.implicitHeight
            // As the menu chips sit (`CodeGround`): the way out stands on a menu row's lines.
            CodeGround {
                wordStart: codeLabel.x
                wordEnd: codeLabel.x + codeLabel.width
                wordBaseline: codeLabel.y + codeLabel.baselineOffset
                size: codeLabel.font.pixelSize
            }
            // Beside the sentence, on its first line's baseline: centred on its own box, a code face's line box stands
            // its baseline elsewhere (Cascadia Mono a pixel over Noto Sans JP at 14px on Windows). Over it, the seat's
            // own line.
            PlainTextLabel {
                id: codeLabel
                anchors.left: parent.left
                y: opRow.stacked ? 0 : rowLabel.y + rowLabel.baselineOffset - codeSeat.y - codeLabel.baselineOffset
                text: opRow.code
                font: WordFace.commandFont(Theme.fontMd, Font.Normal)
                color: opRow.wordColor
            }
        }
        PlainTextLabel {
            id: rowLabel
            Layout.row: opRow.stacked ? 1 : 0
            Layout.column: opRow.stacked ? 0 : 1
            Layout.columnSpan: opRow.stacked ? 3 : 1
            Layout.fillWidth: true
            Layout.alignment: Qt.AlignTop
            Layout.topMargin: opRow.stacked ? 0 : (opRow.firstBand - opRow.lineHeight) / 2
            text: opRow.text
            font.pixelSize: Theme.fontMd
            wrapMode: Text.Wrap
            color: opRow.wordColor
            // Where the sentence ends, for the `!` that follows it.
            onLineLaidOut: line => {
                if (!line.isLast)
                    return
                opRow.lastLineEnd = line.x + line.implicitWidth
                opRow.lastLineTop = line.y
            }
        }
        // Stacked, what holds the note at the first line's end.
        Item {
            visible: opRow.stacked
            Layout.row: 0
            Layout.column: 1
            Layout.fillWidth: true
        }
        PlainTextLabel {
            id: noteLabel
            Layout.row: 0
            Layout.column: 2
            Layout.alignment: Qt.AlignTop
            Layout.topMargin: (opRow.firstBand - noteLabel.implicitHeight) / 2
            visible: opRow.note !== ""
            text: opRow.note
            color: opRow.noteColor
            font.pixelSize: Theme.fontSm
        }
    }
    // The sentence's widest word in its own face (`breaksBeside`): wrapped at word boundaries only into no room, each
    // word stands on a line of its own.
    PlainTextLabel {
        id: widestWord
        visible: false
        width: 1
        text: opRow.text
        font: rowLabel.font
        wrapMode: Text.WordWrap
    }

    MouseArea {
        id: rowHover
        anchors.fill: parent
        hoverEnabled: true
        onPressed: holdDrive.begin(rowHover)
        // A plain row runs on the release that lands on it.
        onReleased: mouse => {
            // Against the count **this gesture** was given, and nothing where that has moved since
            // (`HoldDriver.armedPresses` / `stale`): git answering between presses must not change the gesture
            // (デザイン規約 §回数押し).
            const plain = holdDrive.armedPresses <= 0 && !holdDrive.stale
                    && mouse.x >= 0 && mouse.y >= 0 && mouse.x <= width && mouse.y <= height
            holdDrive.letUp()
            if (plain)
                opRow.picked()
        }
        onCanceled: holdDrive.letUp()
        // Dragged off the row — judged on the press's way against the row as it stood when pressed
        // (`HoldDriver.moved`) —, or the hand left it part way through its presses: back to zero. A finger lifted
        // between its taps leaves nothing (`HoldDriver.hoverEnded`).
        onPositionChanged: holdDrive.moved()
        onExited: holdDrive.hoverEnded()
    }
    // Keyboard: focus it, then press Space or Enter as many times (`HoldDriver.pressKey`). Turned off — `enabled`, its
    // own or an ancestor's — the row drops the focus and the pointer's grab, so neither a key nor a release reaches
    // it, and the tab passes it by.
    activeFocusOnTab: true
    // Presses under way when it turns off are dropped (as `ActionButton.live`); the last press's fill stays for its
    // work (`HoldDriver.blank`).
    onEnabledChanged: if (!opRow.enabled) holdDrive.blank()
    Keys.onPressed: event => {
        if (holdDrive.pressKey(event))
            return
        // A row that takes one press runs on the same key, outright.
        if (holdDrive.ownsKey(event)) {
            opRow.picked()
            event.accepted = true
        }
    }
    Keys.onReleased: event => holdDrive.releaseKey(event)
    // Keys counted elsewhere are another gesture: the focus moved away drops them (`HoldDriver.focusLost`).
    onActiveFocusChanged: if (!opRow.activeFocus) holdDrive.focusLost()

    readonly property HoldDriver holdDrive: HoldDriver {
        id: holdDrive
        holdPresses: opRow.holdPresses
        waiting: opRow.waiting
        onFinished: opRow.picked()
    }
    /// The row's tip: why it cannot be pressed, or — pressable — that presses were just dropped under the hand
    /// (`HoldDriver.spoiled`), said at once as a toolbar button says it (`ActionButton.tipLead`).
    readonly property TipAsk rowTip: TipAsk {
        id: rowTip
        target: opRow
        asked: rowHover.containsMouse && (!opRow.enabled && opRow.blockedWhy !== "" || rowTip.lead !== "")
        words: opRow.enabled ? "" : opRow.blockedWhy
        lead: opRow.alertShown ? Words.pressesCancelled : ""
    }
}
