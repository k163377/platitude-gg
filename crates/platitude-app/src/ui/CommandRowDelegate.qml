pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui

// One git invocation in the command log: the clock, the command, and how it went, with git's own words under a
// failure. The three are tab-separated columns of one line (`models/commands/selection.rs`); `git` and its
// arguments are one column, drawn in two colours a character apart.
Rectangle {
    id: row

    required property int index
    required property string clock
    required property string args
    required property string full
    required property string status
    required property string result
    required property string duration
    required property string output
    /// Where the reader's selection falls on this row (`CommandsModel.sel` — `{clock, command, outcome, whole}`): the
    /// runs of each column, and whether the line was taken whole, which brings git's words with it. Nothing on a row
    /// the selection does not reach.
    required property var sel

    /// One measured column of the mono font (`CommandsPane.charW`), used for two spacings only: after `git`, and
    /// between the two words about how it went. Where a column's characters fall is the `ruler`'s to answer.
    required property real charW
    /// Where the selection lives, and where this row's three columns are cut from.
    required property var commandsModel
    /// Asked where a run of a column is drawn (`LineRuler`); the same ruler `CommandsTextSelect` reads a press against.
    required property var ruler

    /// The reader was sent to this row from elsewhere in the window and has made no move since
    /// (`CommandsPane.attention`, `CommandsModel.sentRow`).
    property bool sentHere: false

    readonly property bool failed: row.status === "failed"
    /// git's words under the row: a failure's only. Do not show a success's for its line-ending warnings — under
    /// `core.autocrlf=true` git warns on read commands too, run after run, and the log turns to noise. Whether a
    /// success's words ever show is for a use other than line endings to decide.
    readonly property bool showsOutput: row.failed && row.output !== ""

    // ---- where this row's columns are drawn ---------------------------------------------------------------------
    /// Column edges, which `CommandsTextSelect` reads to decide which column a press landed in.
    readonly property real clockX: clock_.x
    readonly property real clockEnd: clock_.x + clock_.implicitWidth
    readonly property real cmdX: program.x
    readonly property real cmdEnd: Math.min(argsText.x + argsText.implicitWidth, outcome.x)
    readonly property real outX: outcome.x
    readonly property real outEnd: outcome.x + outcome.width
    /// How tall the command's own line is — below it is the block of words a failure carries.
    readonly property real lineHeight: line.height

    height: Theme.rowHeight + (row.showsOutput ? outputText.implicitHeight + 2 * Theme.spaceXs : 0)
    color: row.failed || rowHover.containsMouse ? Theme.bgElevated : "transparent"
    // The row under the hand moved — a row above it grew with a failure's words, a row came in above it: the hand is
    // told, so this row's tip does not stay on a line that slid away nor come out on the one that slid in
    // (`TipAsk.hand`). Read before Qt hands the hover on, so the row that had the hand is the one that says it.
    onYChanged: {
        const view = row.ListView.view
        if (rowHover.containsMouse && view && view.rowsHand)
            view.rowsHand.rowsMoved()
    }

    // A failure's edge, findable while scrolling past at speed.
    Rectangle {
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        width: 2 * Theme.borderWidth
        color: Theme.danger
        visible: row.failed
    }

    // The place a link sent the reader to says so, in the frame every such place wears (デザイン規約 §hover のツールチップ
    // 「送った先は名乗る」): the row whole, git's words under it included.
    Rectangle {
        anchors.fill: parent
        visible: row.sentHere
        color: "transparent"
        border.color: Theme.accent
        border.width: Theme.borderWidth
        z: 1
    }

    // Hover only, for the lit ground and the full command: presses belong to `CommandsTextSelect`, laid over the list.
    MouseArea {
        id: rowHover
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.NoButton
        readonly property TipAsk rowTip: TipAsk {
            target: rowHover
            asked: rowHover.containsMouse && row.status !== "running"
            // The reproducible form is long; it is here so the log stays one line per command.
            words: row.full
        }
    }

    // ---- the reader's own selection -----------------------------------------------------------------------------
    readonly property bool tookLine: row.sel ? row.sel.whole : false
    /// The three columns as `CommandsModel` numbers them (`Column::of` in `models/commands/selection.rs`; the odd
    /// numbers are the gaps). `CommandsTextSelect` spells the same five, so a renumbering has to find both.
    readonly property var washCols: [0, 2, 4]

    /// How far into each column the wash reaches, in that column's coordinates — `{ x, w }`, or null — taken from the
    /// column's own layout (`LineRuler`).
    ///
    /// Pushed, not bound (as `DiffLineCell.emphRects` is): asking the ruler writes to it, and a binding that writes
    /// while evaluated is a binding loop that holds the previous row's wash.
    property var washSpans: [null, null, null]
    function settleWash() {
        // `sel` is read again here: a change handler runs before the bindings derived from its property, so those
        // still hold the previous selection (rules-refs/app-ui.md「`onXChanged` は、同じ `x` から導かれる」).
        const wash = row.sel
        const runs = wash ? [wash.clock, wash.command, wash.outcome] : []
        const out = [null, null, null]
        for (let at = 0; at < 3; at++) {
            if (!runs[at] || runs[at].length === 0)
                continue
            const text = row.commandsModel.columnText(row.index, row.washCols[at])
            out[at] = row.bounds(row.ruler.rectsOf(text, false, runs[at]))
        }
        row.washSpans = out
    }
    /// The bounding box of a run's pieces: a bidirectional column comes back as several, and this log's wash is one
    /// rectangle (`washEdge`), so it cannot draw them apart the way the diff does.
    function bounds(rects) {
        if (rects.length === 0)
            return null
        let from = rects[0].x
        let to = rects[0].x + rects[0].w
        for (const rect of rects) {
            from = Math.min(from, rect.x)
            to = Math.max(to, rect.x + rect.w)
        }
        return { x: from, w: to - from }
    }
    // Every input of the wash; a delegate reused for another row (`reuseItems`) arrives through these same handlers.
    onSelChanged: row.settleWash()
    onClockChanged: row.settleWash()
    onArgsChanged: row.settleWash()
    onResultChanged: row.settleWash()
    onDurationChanged: row.settleWash()
    Component.onCompleted: row.settleWash()

    /// The wash is one rectangle from the first column the selection reaches to the last, so it covers the gaps too —
    /// a tab is a character of the line, and a terminal washes it like one.
    function washEdge(wantFirst) {
        const bases = [row.clockX, row.cmdX, row.outX]
        for (let i = 0; i < 3; i++) {
            const at = wantFirst ? i : 2 - i
            const span = row.washSpans[at]
            if (!span)
                continue
            return bases[at] + (wantFirst ? span.x : span.x + span.w)
        }
        return 0
    }
    // Both read only `washSpans`; `settleWash` is the one reader of `sel`.
    readonly property real washX: row.washEdge(true)
    // Clamped to the row: a command too long for its column is elided, and the wash would run on past it.
    readonly property real washRight: Math.min(row.washEdge(false), row.width - Theme.spaceMd)

    Rectangle {
        x: row.washX
        y: 0
        width: Math.max(0, row.washRight - row.washX)
        height: line.height
        color: Theme.bgSelected
    }
    // git's words come with a command line taken whole, so they are washed with it.
    Rectangle {
        x: outputText.x
        y: outputText.y
        width: outputText.implicitWidth
        height: outputText.implicitHeight
        visible: row.showsOutput && row.tookLine
        color: Theme.bgSelected
    }

    Item {
        id: line
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: Theme.rowHeight

        PlainTextLabel {
            id: clock_
            x: Theme.spaceMd
            anchors.verticalCenter: parent.verticalCenter
            text: row.clock
            // `PlainTextLabel` on all five: the ruler (`row.ruler`) is set in plain text, and a format guessed from
            // what a command carries would draw a line the ruler has never seen.
            color: Theme.textMuted
            font.family: Theme.monoFamily
            font.pixelSize: Theme.fontSm
        }
        // `git` never varies, so it is muted; what changes from row to row is the part after it.
        PlainTextLabel {
            id: program
            x: row.clockEnd + Theme.spaceLg
            anchors.verticalCenter: parent.verticalCenter
            text: "git"
            color: Theme.textMuted
            font.family: Theme.monoFamily
            font.pixelSize: Theme.fontSm
        }
        // Cut at its end (`CutName`, closed up).
        CutName {
            id: argsText
            closed: true
            cutAt: "end"
            // One space after `git`: the ruler is handed `git <args>` as one string (`CommandsModel.columnText`), so
            // a selection lands on the pixels the copy names. The width is written, since a right anchor would move
            // the x as well.
            x: program.x + 4 * row.charW
            width: Math.max(0, outcome.x - Theme.spaceMd - x)
            height: implicitHeight
            anchors.verticalCenter: parent.verticalCenter
            text: row.args
            mono: true
            color: Theme.textPrimary
            pixelSize: Theme.fontSm
        }
        Row {
            id: outcome
            anchors.right: parent.right
            anchors.rightMargin: Theme.spaceMd
            anchors.verticalCenter: parent.verticalCenter
            // The same one space the copy puts between them: two words about how it went.
            spacing: row.charW
            PlainTextLabel {
                text: row.result
                visible: text !== ""
                color: Theme.danger
                font.family: Theme.monoFamily
                font.pixelSize: Theme.fontSm
            }
            PlainTextLabel {
                // Exit 0 is not written, only the time it took: a code that is always 0 says nothing.
                text: row.status === "running" ? qsTr("running…") : row.duration
                color: row.status === "running" ? Theme.accent : Theme.textMuted
                font.family: Theme.monoFamily
                font.pixelSize: Theme.fontSm
            }
        }
    }

    // Indented to the command. Positioned, not anchored: `program` is inside `line`, neither parent nor sibling.
    PlainTextLabel {
        id: outputText
        visible: row.showsOutput
        x: program.x
        y: line.height + Theme.spaceXs
        width: row.width - program.x - Theme.spaceMd
        text: row.output
        wrapMode: Text.Wrap
        color: Theme.textSecondary
        font.family: Theme.monoFamily
        font.pixelSize: Theme.fontSm
        lineHeight: Theme.fontSmLine
        lineHeightMode: Text.FixedHeight
    }
}
