pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import platitude
import platitude.ui
import platitude.ui.hover
import platitude.ui.words

// One row of the diff: as one column, two numbers with the mark's seat between them and the line; side by side, each
// side's number, seat and line either side of a hairline. A row that is not a line spans both: hunk headings, a gap's
// own bands, a commit's band, the binary note.
// Which number column a line's number stands in is what tells added from removed where colour cannot (type 2 colour
// blindness merges the two grounds — `Theme.diffAddedBg`): keep the old and new numbers in columns of their own.
//
// The mark is the only thing in a line that takes a press (デザイン規約 §diff の中のステージ; user decision — ask
// before changing): the text is a surface to read, select and copy, and a line's answer to the pointer is putting its
// mark out — the line itself lights only under a hand on a press that takes it, its mark or its hunk heading's words
// (`pressLit`). Which row the pointer is on, and whether it is on the row's press, is the pane's question
// (`hoverHunk` / `hoverLine` / `hoverPress`, `DiffPane.settlePointedRow`). A press on the mark writes that line at once,
// and the line moves to the other side where it was pressed. Selecting lines is the text's (`DiffTextSelect`, which
// takes the hit test); staging selects no lines.
//
// The two layouts are Loaders — only the one in use is built (rules-refs/app-ui.md「行のデリゲートが見せない部品は消す」).
//
// Two columns are laid out in Rust (`encode::pair_rows` → the `pair_*` roles, the right side's marks in the one
// `marks` record); the toggle is `DiffModel.setSplit` (`relay_rows`: no read, the place held) and the choice is kept
// as `layout.diff_split` (`AppBackend.saveLayoutFlags` / `startDiffSplit`). Each side's line is a `DiffLineCell`, its
// mark a `DiffStageMark`; the band's toggle is `DiffViewToggle`. Side by side, each side's `+` / `−` stands on its own
// line, nothing on an empty seat, and a press stages that column's line; a conflict's combined diff takes the same
// two columns, its side band at each column's left edge. Headless: `diff-split` / `split-tools` / `split-copy`
// (`AutoActSplitVerbs`).
Rectangle {
    id: diffRow

    required property string kind
    required property int old_no
    required property int new_no
    /// What this row draws, as `Text.StyledText` reads it — one format for every row (`encode::DiffRow`): a row whose
    /// format changes after it is measured counts its tags as letters in the diff's reach (`DiffReach`).
    required property string text
    /// Which row this is, for the width it reports back (`DiffReach.noteRow`).
    required property int index
    /// Which reading of the rows this row's text is from (`DiffModel.rowsGen`). A new one makes every row on screen
    /// say its width again: the pane files widths per reading, and a row whose width did not change would never
    /// speak for the new one.
    required property int rowsGen
    /// Where what changed inside this row falls in the line — runs of layout places (`[{ from, len }, …]`), empty
    /// for nothing (`encode::DiffRow.emph`).
    required property var emph
    /// The line's small facts under `own` — `{fence, noNewline, side, found, foundNow}`, a row at a gap's
    /// `{opens, over, ruled}` and a heading's `{plus, minus}` — and, on a split row with a line on the right, that
    /// line's under `pair` (`encode::Marks`).
    required property var marks
    /// Where the reader's selection falls on this row (`DiffLineItem.sel` — `{whole, runs}`): the whole line, or
    /// runs like `emph` on a row a drag cuts through. `undefined` wherever the plain `Copy` does not take — what is
    /// not washed is not copied (デザイン規約 §diff の中身をコピーする).
    required property var sel
    required property int hunk
    required property int line
    /// The right side of a split row: the same again for the line across from this one, `pair_kind` empty where
    /// there is none (`DiffLineItem`). Empty throughout as one column.
    required property string pair_kind
    required property string pair_text
    required property var pair_emph
    required property int pair_line
    required property var pair_sel

    required property real rowWidth
    /// How far the file's text has been sent sideways (`DiffCodeScroll.offset`); the gutter and the hunk headings
    /// stay put (デザイン規約 §diff を横へ送る): a gutter that travels takes the `+` out of reach (no staging one line
    /// while reading a long one), and a heading slid off leaves nothing saying which hunk is being read.
    required property real codeX
    /// One measured column of the mono font (`DiffTextMetrics.charW`) — only the wash on an empty line needs it.
    required property real charW
    /// Asked where each wash run of this row's line is drawn (`LineRuler`) — the same ruler `DiffTextSelect` reads a
    /// press against.
    required property var ruler
    /// The room beside a number for the mark (`DiffTextMetrics.seatW`).
    required property int seatW
    /// Whether the hunk and line tools stand (`DiffPane.partsPossible`), and why the file keeps them greyed, taking no
    /// press, `""` where it does not (`DiffPane.partsRefusedWhy`).
    required property bool partial
    required property string refusedWhy
    readonly property bool refused: diffRow.refusedWhy !== ""
    /// Which way a write on this diff goes, and whether one is running.
    required property bool staged
    required property bool busy
    /// Why the hunk's words and the lines' marks take no press now, as their tip says it under the hand (§無効): the
    /// file's reason first — waiting would not help —, else the wait for the write that holds them, as every control
    /// a write holds says it; `""` where they take one.
    readonly property string toolsOffWhy: diffRow.refused ? diffRow.refusedWhy
                                          : diffRow.busy ? Words.otherCommandRunning : ""
    readonly property bool toolsOff: diffRow.toolsOffWhy !== ""
    /// Whether discarding here goes unrecorded (`DiffPane.discardUnrecorded`), which decides `Discard hunk`'s colour.
    required property bool discardUnrecorded
    /// How wide a line number is (`DiffTextMetrics.numberW`).
    required property int numberW
    /// Whether the two sides are told apart by colour, and the two colours — properties, so the pane is not asked
    /// per row.
    required property bool sidesTold
    required property var oursColor
    required property var theirsColor
    /// Which hunk and line the pointer is on (`DiffPane.settlePointedRow`, or named by the automation — hover cannot
    /// be injected). Side by side the line names the side too: a paired row's two lines are two lines of the hunk.
    required property int hoverHunk
    required property int hoverLine
    /// …and whether it is on that row's press — a heading's two words, a line's mark (`overPress`).
    required property bool hoverPress
    /// Whether the rows are read as two columns (`DiffModel.split`), and how wide the left one is — the right
    /// starts a hairline after it (`DiffPane.halfW`).
    required property bool split
    required property real halfW

    /// How wide this row was laid out, sent again whenever it changes — a `Text` measures every glyph at the family's
    /// advance until the fallback for the wide ones resolves, so the first answer is not the last. Filed under
    /// `index` (`DiffReach`); side by side, the wider of the two lines. Headings send none: they never travel.
    signal rowDrawn(int row, real drawn)

    /// A press on a line's own mark: this line goes over to the other side now.
    signal lineStageRequested(int hunk, int line)
    signal discardRequested(int hunk)
    signal stageHunkRequested(int hunk)
    /// A press on the opener of the lines hidden at this row (`DiffGapOpener`): the gap over hunk `hunk`, or after the
    /// last hunk for -1.
    signal gapOpenRequested(int hunk, string way)

    // Automation: the hunk's discard, `null` on every row without hunk tools (`hunkTools`).
    readonly property var discardButton: hunkTools.item ? hunkTools.item.discardButton : null
    /// …and this row's gap opener where it opens `way`, `null` where it does not.
    function gapOpener(way) {
        const opener = oneBody.item ? oneBody.item.opener : null
        return opener && opener.way === way ? opener : null
    }
    /// …and the heading's count (`LineTally`), `null` on a row that is no heading.
    function headCount() {
        const body = oneBody.item
        return body ? body.headCount : null
    }
    /// …and how far apart the heading's two words stand, -1 on a row that is no heading.
    function hunkWordsApart() {
        return hunkTools.item ? hunkTools.item.wordsApart() : -1
    }
    /// …and how far its buttons reach past the row, -1 likewise.
    function hunkToolsSpill() {
        return hunkTools.item ? hunkTools.item.spill() : -1
    }

    // ---- the marks, read once -----------------------------------------------------------------------------------
    readonly property var ownMarks: diffRow.marks.own
    /// The right side's, or nothing where the row has no line on the right.
    readonly property var pairMarks: diffRow.marks.pair
    /// One of git's conflict fences (`encode::DiffRow`).
    readonly property bool fence: diffRow.ownMarks.fence
    /// This line ends the file without a newline (`DiffLineCell`'s mark).
    readonly property bool noNewline: diffRow.ownMarks.noNewline
    /// "ours" / "theirs" / "" — which side of a conflict the line came from (`side_of_markers`).
    readonly property string side: diffRow.ownMarks.side
    /// The find bar's hits on this line, and the one it stands on (`DiffFindBar`).
    readonly property var found: diffRow.ownMarks.found
    readonly property var foundNow: diffRow.ownMarks.foundNow
    readonly property bool pairFence: diffRow.pairMarks ? diffRow.pairMarks.fence : false
    readonly property bool pairNoNewline: diffRow.pairMarks ? diffRow.pairMarks.noNewline : false
    readonly property string pairSide: diffRow.pairMarks ? diffRow.pairMarks.side : ""
    readonly property var pairFound: diffRow.pairMarks ? diffRow.pairMarks.found : []
    readonly property var pairFoundNow: diffRow.pairMarks ? diffRow.pairMarks.foundNow : []

    width: diffRow.rowWidth
    // The list's row, not a code line height (IntelliJ's 1.2 at 13 is 15.6): the row holds the `+` / `−` mark and a
    // hunk heading's words, which need the room.
    height: Theme.rowHeight
    onRowsGenChanged: diffRow.tellWidth()
    onBandedChanged: diffRow.tellWidth()
    /// Says what this row was laid out at. Guarded: a reading can turn over while the row is still being built,
    /// before its parts exist. **Read off the cells, not off a binding over them** — from a cell's own
    /// `onInkWidthChanged` such a binding (`inkWidth: codeRoom.inkWidth`) is still one value behind, and a deep row's
    /// width is filed under the row reused next. A band (a heading, a footer) files nothing of its own: 0, over what it
    /// filed on the way in — a line's delegate reused for a heading takes the heading's words before its kind, and
    /// would leave their width filed as a line's.
    function tellWidth() {
        if (diffRow.banded) {
            diffRow.rowDrawn(diffRow.index, 0)
            return
        }
        if (diffRow.twoColumns) {
            const body = splitBody.item
            if (body)
                diffRow.rowDrawn(diffRow.index,
                                 Math.max(body.leftCell.lineCell.inkWidth, body.rightCell.lineCell.inkWidth))
        } else if (oneBody.item) {
            diffRow.rowDrawn(diffRow.index, oneBody.item.lineCell.inkWidth)
        }
    }
    /// Automation: how far right this row's ink stands inside `frame`, **asked of the placed item** — `codeInk` plus
    /// the send is built from what `codeMax` is, so checking that against `codeMax` checks a number against itself
    /// (verify-ui, `code-grow`). 0 on a heading; side by side, the further of the two lines.
    function inkRightIn(frame) {
        if (diffRow.banded)
            return 0
        const body = diffRow.twoColumns ? splitBody.item : oneBody.item
        return body ? body.inkRightIn(frame) : 0
    }
    /// A heading: a hunk's, or — where several commits' patches of one file stand one after another — the commit a
    /// block is of (デザイン規約 §複数のコミットを選ぶ) — or a band of a gap's own: a hunk's footer, or an empty
    /// heading over lines opened up (`gap`, `encode::gap_rows`). No number; it spans the row either way it is read.
    readonly property bool banded: diffRow.kind === "hunk" || diffRow.kind === "commit" || diffRow.kind === "gap"
    /// A row standing at a gap of the file (a hunk's heading, a band of the gap's own): its gutter holds the gap's
    /// opener, and its words start where the file's lines do (デザイン規約 §diff の省略を開く). Side by side the
    /// gutter is the left column's.
    readonly property bool gapped: diffRow.kind === "hunk" || diffRow.kind === "gap"
    /// The opener on this row: the way it opens, and the hunk the gap stands over, -1 after the last
    /// (`encode::DiffRow::opens` / `over`).
    readonly property string opens: diffRow.ownMarks.opens
    readonly property int gapOver: diffRow.ownMarks.over
    /// A footer with a heading under it, which a hairline closes (`encode::DiffRow::ruled`).
    readonly property bool ruled: diffRow.ownMarks.ruled
    /// On a hunk's heading, `+x` and `-y`: how many lines the hunk adds and removes — all the heading says
    /// (`LineTally`).
    readonly property string headPlus: diffRow.ownMarks.plus
    readonly property string headMinus: diffRow.ownMarks.minus
    /// Side by side, and a line of the file — a band, the binary note (`meta`) or a commit's mode change (`mode`) has
    /// no side and spans the row.
    readonly property bool twoColumns: diffRow.split && !diffRow.banded && diffRow.kind !== "meta"
                                       && diffRow.kind !== "mode"
    /// A changed line is bold, a fence is not. Three roles: the ground says which side (`groundOf`), the weight says
    /// the line changed, and the syntax colours every line's words — so a changed line's code reads in the same words
    /// as its context. A fence is scaffolding and keeps the plain weight. Named here because **the ruler has to be
    /// set in the weight the row is drawn in** — a bold face that advances differently puts every wash and press out
    /// (`DiffTextSelect` reads it off this row for the same reason).
    readonly property bool codeBold: !diffRow.fence && (diffRow.kind === "add" || diffRow.kind === "del")
    readonly property bool pairBold: !diffRow.pairFence && diffRow.pair_kind === "add"
    /// Automation: how far this row's own line is drawn — where the blank right of it begins
    /// (`_PGG_AUTO_ACT=diff-blank`).
    readonly property real codeInk: diffRow.twoColumns
                                    ? (splitBody.item ? splitBody.item.ownInk : 0)
                                    : (oneBody.item ? oneBody.item.lineCell.inkWidth : 0)

    // ---- what the hand over the rows asks of a row ---------------------------------------------------------------
    /// One side's line, weight and kind, for the hand reading a press against the line's layout
    /// (`DiffTextSelect.byteAt`). Side 0 is the row's own line; side 1 is the right of a split row.
    function textOf(side) { return side === 1 ? diffRow.pair_text : diffRow.text }
    function boldOf(side) { return side === 1 ? diffRow.pairBold : diffRow.codeBold }
    function kindOf(side) { return side === 1 ? diffRow.pair_kind : diffRow.kind }
    /// Automation: whether one side's mark is out, read off the mark itself (`_PGG_AUTO_ACT=split-tools`). As one
    /// column only side 0 has one.
    function markShown(side) {
        if (diffRow.twoColumns)
            return splitBody.item ? (side === 1 ? splitBody.item.rightMark : splitBody.item.leftMark) : false
        return side === 0 && oneBody.item ? oneBody.item.markShown : false
    }
    /// `[hunk, line]` under this row's `x`, for `DiffPane.settlePointedRow`. A heading, or an empty seat across from a
    /// line, names its hunk and no line (-1): anywhere in a hunk wakes its heading's two words (`inPointedHunk`). A
    /// row outside every hunk (a commit's band, the binary note) names neither.
    function pointedAt(x) {
        if (diffRow.banded || !diffRow.twoColumns)
            return [diffRow.hunk, diffRow.line]
        return [diffRow.hunk, x < diffRow.halfW ? diffRow.line : diffRow.pair_line]
    }
    /// Whether `point` (in this row) is on one of the row's presses — a heading's two words, a line's mark — for
    /// `DiffPane.settlePointedRow`. Read off where the presses stand, not off their hover: the pane's rule, right after
    /// a rebuild a row's hover is not to be trusted. A mark counts while hidden — the hand on its seat is the hand on
    /// its line, which puts it out.
    function overPress(point) {
        if (hunkTools.item)
            return hunkTools.item.overPress(point)
        const body = diffRow.twoColumns ? splitBody.item : oneBody.item
        return body ? body.overPress(point) : false
    }
    /// Whether `point`, in this row, falls on `item`.
    function hits(item, point) {
        return item.contains(item.mapFromItem(diffRow, point.x, point.y))
    }

    color: diffRow.twoColumns ? "transparent" : diffRow.groundOf(diffRow.kind)
    function groundOf(kind) {
        return kind === "add" ? Theme.diffAddedBg
             : kind === "del" ? Theme.diffRemovedBg
             : kind === "hunk" || kind === "gap" ? Theme.diffHunkHeaderBg
             // The window's band ground (`PaneHeader`): the hunk's own would make a commit and its hunks read as one
             // kind of row.
             : kind === "commit" ? Theme.bgElevated
             // The empty seat of a split row (across from a line with no partner): a step up, so it does not read as a
             // blank line. No token of its own: the value is also a hunk heading's, but a heading spans the row and
             // carries words, so the two do not mix.
             : kind === "" ? Theme.bgElevated
             : "transparent"
    }
    /// This row's own line is the one named — a heading has none. Not while pooled: the row that read took out keeps
    /// the place it named (`pooled`).
    readonly property bool underPointer: !diffRow.pooled && diffRow.line >= 0 && diffRow.hoverHunk === diffRow.hunk
                                         && diffRow.hoverLine === diffRow.line
    readonly property bool pairUnderPointer: !diffRow.pooled && diffRow.pair_line >= 0
                                             && diffRow.hoverHunk === diffRow.hunk
                                             && diffRow.hoverLine === diffRow.pair_line
    /// Pooled, the delegate stays `visible` where its row last stood (`NavItemDelegate.pooled`) — a line a read of the
    /// file took out, or one it pushed past the view's cache — and still names its hunk and line: nothing on it answers
    /// the pointer, and its tips go but for the box the hand is reading (`Tips.dropIn`).
    property bool pooled: false
    ListView.onPooled: {
        diffRow.pooled = true
        Tips.dropIn(diffRow)
    }
    ListView.onReused: diffRow.pooled = false
    /// The pointer is somewhere in this row's hunk — its heading, a line, an empty seat — which wakes the heading's two
    /// words (user decision — ask before changing): the hunk being read names the hunk the words take.
    readonly property bool inPointedHunk: !diffRow.pooled && diffRow.hunk >= 0 && diffRow.hoverHunk === diffRow.hunk
    /// The heading's two words are awake: the pointer is in their hunk and they take a press. Words that take none —
    /// the file's or a write's for now (`toolsOff`) — stay at rest: waking would put the discard's hold mark in its hue
    /// under the hand (§無効 keeps a hold mark's hue), a colour answering a hand over a press that does nothing.
    readonly property bool wordsAwake: diffRow.inPointedHunk && !diffRow.toolsOff
    /// The pointer is on a press, so what that press takes lights in `bgHover`, shown as it is reached: a heading's
    /// words light their hunk's body, a line's mark its one line. Only on the press: a pointer on a heading or a line
    /// is reading, and a wash there answers a click that does nothing (デザイン規約 §diff の中のステージ). Not while a
    /// write runs — the hand that pressed stays on the press, and the wash would stand through the wait
    /// (`ActionButton`'s wash keeps the same rule) —, nor where the file goes whole: both are `toolsOff`.
    readonly property bool pressLit: diffRow.partial && diffRow.hoverPress && !diffRow.toolsOff
    /// This row is in the body of the hunk whose heading's words are under the hand — its lines and the empty seats
    /// across from them, so the body lights as one block. Not the heading: on its row the word under the hand lights
    /// in its own wash (user decision — ask before changing).
    readonly property bool inAimedHunkBody: diffRow.pressLit && !diffRow.banded && diffRow.hoverLine < 0
                                            && diffRow.hoverHunk === diffRow.hunk
    readonly property bool lineAimed: diffRow.pressLit && diffRow.underPointer
    readonly property bool pairAimed: diffRow.pressLit && diffRow.pairUnderPointer
    /// The mark's seat between the numbers, none on a commit's band (`DiffTextMetrics.seatW`, デザイン規約 §diff の中の
    /// ステージ) — held on a row at a gap, whose gutter is the lines'.
    readonly property int stageSeatW: diffRow.kind === "commit" ? 0 : diffRow.seatW
    /// The right edge a hunk heading gives up to its two words — a band's words would otherwise run under them.
    readonly property real toolsRoom: hunkTools.item ? hunkTools.width + Theme.spaceSm * 2 : 0

    // ---- one column ----------------------------------------------------------------------------------------------
    Loader {
        id: oneBody
        active: !diffRow.twoColumns
        anchors.fill: parent
        // Not the body's own `Component.onCompleted`: that runs before `item` is set, and finds no body to read.
        onLoaded: diffRow.tellWidth()
        sourceComponent: Item {
            /// The cell itself — `diffRow.tellWidth` reads it directly.
            readonly property alias lineCell: codeRoom
            function inkRightIn(frame) { return codeRoom.inkRightIn(frame) }
            readonly property bool markShown: markSeat.item ? markSeat.item.visible : false
            function overPress(point) { return markSeat.item !== null && diffRow.hits(markSeat.item, point) }
            /// The gap's opener, `null` on a row with none, and the heading's count, `null` on a row that is no
            /// heading.
            readonly property var opener: openerSeat.item
            readonly property var headCount: headCountSeat.item ? headCountSeat.item.count : null

            // Which side of a conflict this line came from, in that branch's graph colour — git paints both sides
            // the same green.
            Rectangle {
                visible: diffRow.sidesTold && diffRow.side !== ""
                width: Theme.spaceXs
                height: parent.height
                color: diffRow.side === "ours" ? diffRow.oursColor : diffRow.theirsColor
            }
            // The gutter stays put however far the code is sent — a `+` scrolled out of reach would take partial
            // staging with it.
            Row {
                id: gutter
                height: parent.height
                spacing: 0
                PlainTextLabel {
                    id: oldNoCol
                    // No padding toward the seat, which carries the whole gap between the numbers. Both columns
                    // close on a commit's band, which takes the row from its left edge; a row at a gap keeps them
                    // for its openers.
                    width: diffRow.kind === "commit" ? 0 : Theme.spaceXs + diffRow.numberW
                    leftPadding: Theme.spaceXs
                    height: parent.height
                    verticalAlignment: Text.AlignVCenter
                    text: diffRow.old_no >= 0 ? diffRow.old_no : ""
                    horizontalAlignment: Text.AlignRight
                    color: Theme.textMuted
                    font.family: Theme.monoFamily
                    font.pixelSize: Theme.fontSm
                }
                // The mark's seat, held open on lines without a mark too — closing it would walk the numbers
                // sideways from row to row.
                Item {
                    width: diffRow.stageSeatW
                    height: parent.height
                }
                PlainTextLabel {
                    // Side by side, a row at a gap spans both columns and its gutter is the left one's.
                    width: diffRow.kind === "commit" || (diffRow.split && diffRow.gapped)
                           ? 0 : diffRow.numberW + Theme.spaceXs
                    height: parent.height
                    verticalAlignment: Text.AlignVCenter
                    text: diffRow.new_no >= 0 ? diffRow.new_no : ""
                    horizontalAlignment: Text.AlignRight
                    rightPadding: Theme.spaceXs
                    color: Theme.textMuted
                    font.family: Theme.monoFamily
                    font.pixelSize: Theme.fontSm
                }
            }
            // The opener of the lines hidden at this row, on the left line numbers: its mark stands in their column on
            // every row that holds one.
            Loader {
                id: openerSeat
                active: diffRow.gapped && diffRow.opens !== ""
                // The frame as the row lays it, the left column's side by side (`DiffTextMetrics.gutterW`).
                width: gutter.width
                height: parent.height
                z: 2
                sourceComponent: DiffGapOpener {
                    width: openerSeat.width
                    height: openerSeat.height
                    way: diffRow.opens
                    onClicked: diffRow.gapOpenRequested(diffRow.gapOver, diffRow.opens)
                }
            }
            DiffLineCell {
                id: codeRoom
                x: gutter.width
                width: Math.max(0, diffRow.rowWidth - codeRoom.x - diffRow.toolsRoom)
                height: parent.height
                text: diffRow.text
                kind: diffRow.kind
                emph: diffRow.emph
                sel: diffRow.sel
                found: diffRow.found
                foundNow: diffRow.foundNow
                fence: diffRow.fence
                noNewline: diffRow.noNewline
                codeBold: diffRow.codeBold
                codeX: diffRow.codeX
                charW: diffRow.charW
                ruler: diffRow.ruler
                banded: diffRow.banded
                // Again whenever the fallback resolves and the width moves; the first time is `onLoaded`.
                onInkWidthChanged: diffRow.tellWidth()
            }
            // A hunk's heading says how many lines the hunk adds and removes and no more (user decision — ask before
            // changing): past the line numbers' frame — the opener's wash — by a gap, about what parts its two words
            // (user decision — ask before changing), at the size of the row's buttons' words (`fontMd`) and on their
            // baseline, so the three stand on one line. In their colours only in the pointer's hunk — at rest in the
            // heading's own ink (user decision — ask before changing; デザイン規約 §diff の中のステージ). It wakes
            // with the hand that reads the hunk (`inPointedHunk`), where the two words wake only when they take a
            // press (`wordsAwake`): a count answers reading, not a press. A field the reader drags over and copies
            // (`LineTally`): the body's hand leaves a heading's presses (`DiffTextSelect.takesPress`). Built only on a
            // heading.
            Loader {
                id: headCountSeat
                active: diffRow.kind === "hunk"
                x: codeRoom.x + Theme.spaceXs
                height: parent.height
                sourceComponent: Item {
                    readonly property alias count: headCount
                    implicitWidth: headCount.implicitWidth
                    // The line the buttons' words stand on, centred in the row as a word in the window's face is,
                    // never shown: the count's box holds its face's leading, and centred on its own it would stand
                    // off them (rules-refs/app-ui.md「`CardText` を語と同じ行に置く所は、ベースラインを揃える」).
                    PlainTextLabel {
                        id: headLine
                        visible: false
                        anchors.verticalCenter: parent.verticalCenter
                        text: headCount.text
                        font.pixelSize: headCount.pixelSize
                    }
                    LineTally {
                        id: headCount
                        y: Math.round(headLine.y + headLine.baselineOffset - headCount.baselineOffset)
                        plus: diffRow.headPlus
                        minus: diffRow.headMinus
                        awake: diffRow.inPointedHunk
                        sleepInk: Theme.diffHunkHeaderFg
                    }
                }
            }
            // The wash under a hand on a press (`pressLit`): over the line, under the mark, as `HoverToolButton`'s
            // wash lies under its words — laid over the mark it would read as the ink lighting up.
            Rectangle {
                anchors.fill: parent
                color: Theme.bgHover
                visible: diffRow.inAimedHunkBody || diffRow.lineAimed
            }
            // The mark, built only on a changed line of a diff whose parts could be staged (`partial`, the hunk
            // tools' rule).
            Loader {
                id: markSeat
                active: diffRow.partial && (diffRow.kind === "add" || diffRow.kind === "del")
                x: oldNoCol.width + Theme.borderWidth
                anchors.verticalCenter: parent.verticalCenter
                sourceComponent: DiffStageMark {
                    shown: diffRow.underPointer
                    staged: diffRow.staged
                    offWhy: diffRow.toolsOffWhy
                    onPressed: diffRow.lineStageRequested(diffRow.hunk, diffRow.line)
                }
            }
        }
    }

    // ---- two columns ---------------------------------------------------------------------------------------------
    // Old side left, new right, each on its own ground; both travel by the one send (`DiffPane`'s `codeScroll`). The
    // hairline between them is `borderSubtle` (the pane edges' hairline) and breaks on a heading's row, which spans.
    Loader {
        id: splitBody
        active: diffRow.twoColumns
        anchors.fill: parent
        onLoaded: diffRow.tellWidth()
        sourceComponent: Item {
            readonly property alias leftCell: leftCell
            readonly property alias rightCell: rightCell
            readonly property real ownInk: leftCell.inkWidth
            function inkRightIn(frame) {
                return Math.max(leftCell.inkRightIn(frame), rightCell.inkRightIn(frame))
            }
            readonly property bool leftMark: leftCell.markShown
            readonly property bool rightMark: rightCell.markShown
            function overPress(point) { return leftCell.overPress(point) || rightCell.overPress(point) }

            // One side: its one number and the seat after it, so the code stands the same step from its number as
            // in one column.
            component SideColumn: Rectangle {
                id: column
                required property string kindHere
                required property int number
                required property string textHere
                required property var emphHere
                required property var selHere
                required property var foundHere
                required property var foundNowHere
                required property bool fenceHere
                required property bool noNewlineHere
                required property bool boldHere
                required property string sideHere
                required property bool pointed
                /// The hand is on this column's mark (`lineAimed` / `pairAimed`).
                required property bool aimed
                required property int lineHere
                /// The cell itself — `diffRow.tellWidth` reads it directly.
                readonly property alias lineCell: cell
                readonly property real inkWidth: cell.inkWidth
                function inkRightIn(frame) { return cell.inkRightIn(frame) }
                readonly property bool markShown: markSeat.item ? markSeat.item.visible : false
                function overPress(point) { return markSeat.item !== null && diffRow.hits(markSeat.item, point) }

                height: diffRow.height
                color: diffRow.groundOf(column.kindHere)
                Rectangle {
                    visible: diffRow.sidesTold && column.sideHere !== ""
                    width: Theme.spaceXs
                    height: parent.height
                    color: column.sideHere === "ours" ? diffRow.oursColor : diffRow.theirsColor
                }
                PlainTextLabel {
                    id: noCol
                    width: Theme.spaceXs + diffRow.numberW
                    leftPadding: Theme.spaceXs
                    height: parent.height
                    verticalAlignment: Text.AlignVCenter
                    text: column.number >= 0 ? column.number : ""
                    horizontalAlignment: Text.AlignRight
                    color: Theme.textMuted
                    font.family: Theme.monoFamily
                    font.pixelSize: Theme.fontSm
                }
                DiffLineCell {
                    id: cell
                    x: noCol.width + diffRow.stageSeatW
                    width: Math.max(0, column.width - x)
                    height: parent.height
                    text: column.textHere
                    kind: column.kindHere
                    emph: column.emphHere
                    sel: column.selHere
                    found: column.foundHere
                    foundNow: column.foundNowHere
                    fence: column.fenceHere
                    noNewline: column.noNewlineHere
                    codeBold: column.boldHere
                    codeX: diffRow.codeX
                    charW: diffRow.charW
                    ruler: diffRow.ruler
                    banded: false
                    onInkWidthChanged: diffRow.tellWidth()
                }
                // The wash as in one column, this column's alone.
                Rectangle {
                    anchors.fill: parent
                    color: Theme.bgHover
                    visible: diffRow.inAimedHunkBody || column.aimed
                }
                // The mark, built as in one column.
                Loader {
                    id: markSeat
                    active: diffRow.partial && (column.kindHere === "add" || column.kindHere === "del")
                    x: noCol.width + Theme.borderWidth
                    anchors.verticalCenter: parent.verticalCenter
                    sourceComponent: DiffStageMark {
                        shown: column.pointed
                        staged: diffRow.staged
                        offWhy: diffRow.toolsOffWhy
                        onPressed: diffRow.lineStageRequested(diffRow.hunk, column.lineHere)
                    }
                }
            }

            SideColumn {
                id: leftCell
                width: diffRow.halfW
                kindHere: diffRow.kind
                number: diffRow.old_no
                textHere: diffRow.text
                emphHere: diffRow.emph
                selHere: diffRow.sel
                foundHere: diffRow.found
                foundNowHere: diffRow.foundNow
                fenceHere: diffRow.fence
                noNewlineHere: diffRow.noNewline
                boldHere: diffRow.codeBold
                sideHere: diffRow.side
                pointed: diffRow.underPointer
                aimed: diffRow.lineAimed
                lineHere: diffRow.line
            }
            Rectangle {
                x: diffRow.halfW
                width: Theme.borderWidth
                height: parent.height
                color: Theme.borderSubtle
            }
            SideColumn {
                id: rightCell
                x: diffRow.halfW + Theme.borderWidth
                width: Math.max(0, diffRow.rowWidth - x)
                kindHere: diffRow.pair_kind
                number: diffRow.new_no
                textHere: diffRow.pair_text
                emphHere: diffRow.pair_emph
                selHere: diffRow.pair_sel
                foundHere: diffRow.pairFound
                foundNowHere: diffRow.pairFoundNow
                fenceHere: diffRow.pairFence
                noNewlineHere: diffRow.pairNoNewline
                boldHere: diffRow.pairBold
                sideHere: diffRow.pairSide
                pointed: diffRow.pairUnderPointer
                aimed: diffRow.pairAimed
                lineHere: diffRow.pair_line
            }
        }
    }

    // Hunk-level staging, built only on a heading of a diff whose parts could be staged (`partial`)
    // (rules-refs/app-ui.md「行のデリゲートが見せない部品は消す」).
    Loader {
        id: hunkTools
        active: diffRow.partial && diffRow.kind === "hunk"
        anchors.right: parent.right
        anchors.rightMargin: Theme.spaceSm
        anchors.verticalCenter: parent.verticalCenter
        z: 2
        sourceComponent: Row {
            id: toolsRow
            readonly property alias discardButton: discardHunkButton
            /// The seat both buttons stand in (デザイン規約 §タイポグラフィ「`rowHeight`(24)の帯に立つボタンは席を
            /// 書く」), with no padding over and under the word: the wash and the press's fill cover the button, and at
            /// a depth of its own — the style's padding round the word, and the discard's hold mark — a button is
            /// taller than the heading, its fills out over the rows either side. The seat is the hold mark's whole
            /// depth, so padding would hand the content less room than the mark takes. One depth for both also stands
            /// the two words on one line: a `Row` sets its children by their tops, and each word is centred in its
            /// button. Headless: `hunk-tools`' `fits=` and `level=` (the `fonts` tier, shot on macOS every push).
            readonly property int seat: Theme.iconLg
            /// Automation: how far apart the two words stand, baseline to baseline (`_PGG_AUTO_ACT=hunk-tools`) — what
            /// the one `seat` keeps level. Nothing on the staged side, which has the one word.
            function wordsApart() {
                return diffRow.staged ? 0
                    : Math.abs(discardHunkButton.wordBase(diffRow) - stageHunkButton.wordBase(diffRow))
            }
            /// Automation: how far the two buttons reach past the heading's top or bottom, 0 inside it
            /// (`_PGG_AUTO_ACT=hunk-tools`) — where they reach, so do the wash and the press's fill, over the rows on
            /// either side.
            function spill() {
                const top = toolsRow.mapToItem(diffRow, 0, 0).y
                return Math.max(0, -top, top + toolsRow.height - diffRow.height)
            }
            /// On either word, not the gap between them (`diffRow.overPress`).
            function overPress(point) {
                return (discardHunkButton.visible && diffRow.hits(discardHunkButton, point))
                    || diffRow.hits(stageHunkButton, point)
            }
            spacing: Theme.spaceXs
            // Unstaged side only: on the staged side, unstaging puts the hunk back where it can be discarded. Pressed
            // through (デザイン規約 §回数押し), with no ask bar — it stands in the heading of what it takes. Shaped like
            // a confirmed menu row: a frame around one word in a heading reads as a box come loose. `Discard hunk`
            // stays the word: what goes is the hunk as this diff shows it, from the working tree alone
            // (`platitude_core::stage::discard_partial`, no `--cached`), so what is partly staged survives
            // (`stage_integration::discard_a_single_hunk` holds "the index is untouched"). The hunk is the only unit,
            // whatever lines are picked in it (user decision — ask before changing).
            ActionButton {
                id: discardHunkButton
                /// The plain delete's ink and count — the hunk comes back from the discard record, and a hunk is the
                /// smallest thing a discard takes — unless this file's discard goes unrecorded (デザイン規約 §回数押し
                /// の色の表).
                readonly property color discardTone: diffRow.discardUnrecorded ? Theme.danger : Theme.textPrimary
                visible: !diffRow.staged
                implicitHeight: toolsRow.seat
                topPadding: 0
                bottomPadding: 0
                words: qsTr("Discard hunk")
                // Asleep until the pointer is in this hunk (`wordsAwake`, デザイン規約 §diff の中のステージ), the
                // press mark with it — the one grey hold mark (§回数押しの色): headings repeat once per hunk and must
                // not read louder than the file's one `Stage file`, so at rest its words, the mark and the heading's
                // `+x -y` are grey (user decision — ask before changing; `LineTally`). Its shape still says it takes
                // several. That grey has no hue to step down, so off it falls to §無効's `textMuted` (`HoldIcon.ink`).
                tone: diffRow.wordsAwake ? discardHunkButton.discardTone : Theme.textSecondary
                holdHue: discardHunkButton.tone
                holdTone: discardHunkButton.discardTone
                holdPresses: diffRow.discardUnrecorded ? Metrics.holdPressesWarned : Metrics.holdPressesPlain
                enabled: !diffRow.toolsOff
                // Off, it says why under the hand (`toolsOffWhy`, as the lines' marks): for the file it is the one
                // place the file says it goes whole (user decision — ask before changing).
                tip: diffRow.toolsOffWhy
                // Which hunk of which reading (`HoldDriver.premise`): the pane re-reads itself behind every write, and
                // a delegate re-used across that read would discard whatever it was pointed at by its last press.
                premise: diffRow.rowsGen + ":" + diffRow.hunk
                onHeld: diffRow.discardRequested(diffRow.hunk)
            }
            // The file rows' `+` / `−` colours, only in the pointer's hunk; at rest `textSecondary`, never a `*Dim` —
            // dimmed words read as disabled (デザイン規約 §diff の中のステージ). Both words at a button's own `fontMd`,
            // as the heading's count (`LineTally`): the band's heading over them stands at `fontLg` (`DiffPaneHeader`),
            // so the pane's name stays the larger type. All lit, the 2–4 words of the hunks would outshout the one word
            // that stages the file.
            ActionButton {
                id: stageHunkButton
                implicitHeight: toolsRow.seat
                topPadding: 0
                bottomPadding: 0
                words: diffRow.staged ? qsTr("Unstage hunk") : qsTr("Stage hunk")
                tone: !diffRow.wordsAwake ? Theme.textSecondary
                      : diffRow.staged ? Theme.minusFg : Theme.plusFg
                enabled: !diffRow.toolsOff
                // As `Discard hunk`'s.
                tip: diffRow.toolsOffWhy
                onActivated: diffRow.stageHunkRequested(diffRow.hunk)
            }
        }
    }
    // No per-line discard: a bare `×` has no words to say what it takes (デザイン規約 §回数押し「回数押しの的は文字を持つ」).
    // One line goes by staging the hunk's other lines, then discarding the hunk.

    // A footer closes with the bands' hairline where a heading stands under it: the two share a ground and would read
    // as one band (デザイン規約 §diff の省略を開く). Over the opener, whose wash would cover the edge.
    BandRule {
        visible: diffRow.ruled
        z: 3
    }
}
