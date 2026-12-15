pragma ComponentBehavior: Bound

import QtQuick
import platitude.ui

// The hand that picks the diff's text out of its rows: a drag selects, a double-click takes a word and the drag behind
// it goes word by word (`wordAt`), a right-click asks for the menu, a plain click puts the selection down
// (デザイン規約 §diff の中身をコピーする).
//
// A drag starts anywhere in the code column that no press belongs to — the ground under a short file's last row too,
// a sweep from there running on as the last row: nowhere in the frame does a press do nothing. Two exceptions only: a
// hunk heading (its presses are its two words' and its count's own field, `takesPress`) and the gutter (numbers and
// the `+`, outside the column).
// A drag takes the new side, unchanged and added lines; a removed line is taken whole from the menu (`DiffRowMenu`) —
// as one column; as two, the column pressed is the file. A drag near the frame's edge sends the diff after it (rows up
// and down, text sideways) the way a browser sends a selection (`TextPick`'s edge), along the one path each already
// has. A re-read drops the selection (`DiffModel` lays out new rows on every partial stage). The hand and the edge are
// `TextPick`'s.
//
// It covers the code: it starts after the first gutter, whose `+` keeps taking presses (`gutterW`), and stops short of
// the list's bar, which is drawn over the rows (`barRoom`, rules-refs/app-ui.md「一覧の上に面を重ねたら」). Side by
// side, the selection is the column's: the press picks the column and the file — left the old file (context and
// removed), right the new (context and added) — its wash is on that column only, and a drag across the hairline stays
// in it (pointing at its own line ends). `Copy removed lines` comes only off the right column (`removed_offered`):
// the left's own `Copy` already takes them.
//
// Where a press landed in the file is the model's to say (`DiffModel::selection`); this knows pixels.
//
// Headless: `diff-select` / `diff-copy` / `diff-menu` / `diff-copy-removed` / `diff-word`; the clipboard is read back
// through `ClipboardHelper.lastCopied` (the clipboard itself does not answer).
TextPick {
    id: pick

    required property var diffModel
    /// How wide a column's gutter is, which is where its code starts (`DiffTextMetrics.gutterW`).
    required property real gutterW
    /// Whether the rows are read as two columns, and how wide the left one is — the right starts a hairline after
    /// it (`DiffPane.halfW`).
    required property bool split
    required property real halfW
    /// The list's own scroll bar strip, where the code ends (`AppListView.barRoom`).
    required property real barRoom
    /// How far the code has been sent sideways (`DiffCodeScroll.offset`).
    required property real codeX
    /// The line's own layout, asked where the press landed (`LineRuler`) — the same ruler the wash is placed with, so
    /// the hit and the wash cannot disagree.
    required property var ruler

    /// A right-click landed on the text; the selection is already what it should act on.
    signal menuWanted()

    sideways: true
    // Across the first column's code.
    sweepTo: pick.split ? pick.divider : pick.width
    x: pick.view.x + pick.gutterW
    y: pick.view.y
    width: Math.max(0, pick.view.width - pick.gutterW - pick.barRoom)
    height: pick.view.height

    /// Which column the drag is of — the one the press landed in (`sideAt`).
    property int side: 0

    // ---- columns ---------------------------------------------------------------------------------------------------
    /// The hairline between the two columns, in this item's coordinates (the first gutter is left of this item).
    readonly property real divider: pick.halfW - pick.gutterW
    /// 0 for the rows' own lines — the only column as one — and 1 for the right of a split row.
    function sideAt(x) {
        return pick.split && x >= pick.divider ? 1 : 0
    }
    /// Where a column's code starts, in this item's coordinates: the second's is past the hairline and its gutter.
    function codeStart(side) {
        return side === 1 ? pick.divider + Theme.borderWidth + pick.gutterW : 0
    }

    // ---- what the hand does, named so a headless run enters where it enters -------------------------------------
    /// A press at a point of this item: true where the text took it, false where it goes down to what is under this —
    /// a gutter's mark, the hunk's two words, or the list. **`TextPick`'s `MouseArea`, the right button's below and a
    /// run enter here** (verify-ui §壊れない動詞の実装と反復).
    function takeAt(position, button) {
        const row = pick.rowAt(position.y)
        if (row < 0 || !pick.takesPress(row))
            return false
        const side = pick.sideAt(position.x)
        // The second column's gutter is the row's, as the first's is.
        if (position.x < pick.codeStart(side))
            return false
        pick.handPosition = position
        // A right-click starts no drag.
        if (button === Qt.LeftButton)
            pick.pressText(side, row, pick.byteAt(side, row, position.x - pick.codeStart(side)))
        return true
    }
    /// A double-click at a point of this item: the word under it becomes the selection, and the drag behind it grows
    /// word by word (`DiffModel::take_word`). It lands after the second press, which `takeAt` has already taken, and
    /// never where that press was turned down — the area is handed no double-click on a press it refused
    /// (`tst_textdoubleclick`), so a gutter and a heading keep theirs. The ground under the last row is that row's, as
    /// for a drag (`rowAt`); the blank past a line's end takes nothing, as a drag out there takes nothing.
    function wordAt(position) {
        const row = pick.rowAt(position.y)
        const item = pick.view.itemAtIndex(row)
        // A band has no place to land on (`byteAt`).
        if (!item || item.banded)
            return
        const side = pick.sideAt(position.x)
        const x = pick.codeX + position.x - pick.codeStart(side)
        pick.side = side
        pick.diffModel.selectWord(side, row, pick.ruler.unitAt(item.textOf(side), item.boldOf(side), x))
    }
    /// A right-click that has been let go of, at a point of this item.
    function answerAt(position) {
        const row = pick.rowAt(position.y)
        const side = pick.sideAt(position.x)
        if (row >= 0)
            pick.askMenu(side, row, pick.byteAt(side, row, position.x - pick.codeStart(side)))
    }
    /// The selection starts here and holds nothing until the hand moves.
    function pressText(side, row, at) {
        pick.side = side
        pick.diffModel.beginSelect(side, row, at)
        pick.pressedAt(row, at)
    }
    function dragText(row, at) {
        pick.diffModel.extendSelect(pick.side, row, at)
        pick.draggedTo(row, at)
    }
    /// The button is up. A press that never moved is cleared, which keeps `selActive` honest.
    function releaseText() {
        pick.dragging = false
        if (!pick.diffModel.selHasNew && pick.diffModel.selRemoved === 0)
            pick.diffModel.clearSelect()
    }
    /// Inside the selection it stays; outside it — the other column included — the row underneath becomes the
    /// selection (デザイン規約 §diff の中身をコピーする).
    function askMenu(side, row, at) {
        if (!pick.diffModel.selectionHolds(side, row, at)) {
            pick.side = side
            pick.diffModel.selectRow(side, row)
        }
        pick.menuWanted()
    }

    // ---- pixels to places ------------------------------------------------------------------------------------------
    /// A point of this item in the drag's column: a drag that has left its column keeps that one.
    function byteUnder(row, position) {
        return pick.byteAt(pick.side, row, position.x - pick.codeStart(pick.side))
    }
    /// Which byte of one side of that row's line an x of its column lands on: the row's layout names the place
    /// (`LineRuler`), the model the byte (`DiffModel.sourceByteAt`). Past the line's end the layout answers the end,
    /// and left of the column the head. A heading has no place to land on.
    function byteAt(side, row, x) {
        const item = pick.view.itemAtIndex(row)
        if (!item || item.banded)
            return 0
        return pick.diffModel.sourceByteAt(side, row,
                                           pick.ruler.placeAt(item.textOf(side), item.boldOf(side),
                                                              pick.codeX + Math.max(0, x)))
    }
    /// Where the selection's moving end is drawn (`DiffModel.selectionEnd` — the place a text box's caret would stand),
    /// in scene coordinates at the foot of its row, which the menu key opens under (デザイン規約 §メニュー のキーボード).
    /// The row comes on screen first, as little as will do; an end sent sideways out of its column stands at the
    /// column's edge. Null with nothing selected.
    function endPlace() {
        const end = pick.diffModel.selectionEnd()
        if (end === undefined)
            return null
        pick.view.positionViewAtIndex(end.row, ListView.Contain)
        // A row the move brought on is built at the next polish; the place is wanted now.
        pick.view.forceLayout()
        const item = pick.view.itemAtIndex(end.row)
        if (!item)
            return null
        const start = pick.codeStart(end.side)
        let x = start
        if (!item.banded) {
            pick.ruler.hold(item.textOf(end.side), item.boldOf(end.side))
            x += pick.ruler.xOf(Math.min(end.place, pick.ruler.length)) - pick.codeX
        }
        const right = pick.split && end.side === 0 ? pick.divider : pick.width
        const foot = item.mapToItem(null, Qt.point(0, item.height))
        return Qt.point(pick.mapToItem(null, Qt.point(Math.max(start, Math.min(x, right)), 0)).x, foot.y)
    }
    /// Not a hunk heading: the press there belongs to its two words, and its count is a field of its own
    /// (`LineTally`; デザイン規約 §diff の中身をコピーする; `diff-sweep`'s `ours=false`) — the one place in the frame
    /// besides the gutters the body's grip leaves.
    function takesPress(row) {
        const item = pick.view.itemAtIndex(row)
        return !!item && item.kind !== "hunk"
    }

    /// Automation: the first row of the view that is a hunk's heading, or -1.
    function firstHunkRow() {
        for (let i = 0; i < pick.view.count; i++) {
            const item = pick.view.itemAtIndex(i)
            if (item && item.kind === "hunk")
                return i
        }
        return -1
    }
    /// Automation: whether the list's own bar is standing — a diff that fits its frame proves nothing about the strip.
    readonly property bool barOut: pick.barRoom > 0
    /// Automation: whether this hand gives the bar's strip back (`_PGG_AUTO_ACT=diff-bar`) — where the hand ends
    /// against where the bar begins, and the edge answering beside it. The three judged words lead, since `must_say`
    /// only takes neighbours; the strip's width follows as a diagnostic.
    function barTally() {
        const handRight = Math.round(pick.x + pick.width)
        const barLeft = Math.round(pick.view.x + pick.view.width - pick.barRoom)
        return "out=" + pick.barOut
             + " clear=" + (pick.barOut && handRight <= barLeft)
             + " reach=" + pick.pressAtRightEdge()
             + " strip=" + Math.round(pick.barRoom)
    }
    /// Automation: a press on the last pixel this hand covers, on the first row that takes one — an edge that
    /// answers stops in the right place (`_PGG_AUTO_ACT=diff-bar`). A press that never moved leaves nothing selected.
    function pressAtRightEdge() {
        for (let i = 0; i < pick.view.count; i++) {
            const item = pick.view.itemAtIndex(i)
            if (!item || item.kind === "hunk")
                continue
            const took = pick.takeAt(Qt.point(pick.width - 1, item.y - pick.view.contentY + item.height / 2),
                                     Qt.LeftButton)
            pick.releaseText()
            return took
        }
        return false
    }
    /// Automation: whether a press on a hunk's heading is taken — it must not be (`takesPress`).
    function pressOnHunk(row) {
        const item = pick.view.itemAtIndex(row)
        if (!item)
            return true
        const took = pick.takeAt(Qt.point(1, item.y - pick.view.contentY + item.height / 2), Qt.LeftButton)
        pick.releaseText()
        return took
    }

    // The right button on an area of its own: an area with a double-click connected sends no `clicked` after the
    // second press of any double, so a quick second right-click on the left button's (`TextPick`'s) would raise no menu
    // (`tst_textdoubleclick`).
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.RightButton
        cursorShape: Qt.IBeamCursor
        onPressed: mouse => { mouse.accepted = pick.takeAt(Qt.point(mouse.x, mouse.y), mouse.button) }
        onReleased: pick.releaseText()
        onCanceled: pick.releaseText()
        onClicked: mouse => pick.answerAt(Qt.point(mouse.x, mouse.y))
    }
    // The second column's gutter keeps the arrow: a press there is the row's (`takeAt`), and a beam over the `+` reads
    // as selectable text. No button and no hover, so presses and hover go through. Built only side by side.
    Loader {
        active: pick.split
        x: pick.divider + Theme.borderWidth
        width: pick.gutterW
        height: pick.height
        sourceComponent: MouseArea {
            acceptedButtons: Qt.NoButton
            cursorShape: Qt.ArrowCursor
        }
    }
}
