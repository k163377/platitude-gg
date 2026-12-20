pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import platitude
import platitude.ui
import platitude.ui.pixel

/// HEAD's row, standing in at the edge it scrolled out of until the row itself is back on screen; a press goes to that
/// row. Drawn as that commit's own row — its chip, its own lanes and node
/// (`GraphLaneCell`), its subject — then dissolving into the ground, so no hard edge cuts the row underneath.
///
/// The current branch's row is always in the graph (user decision — ask before changing): the left menu does the same
/// for the same branch (`HeadPinRow`, 規約 §左メニューの所作), so the middle answers alike. It steps aside the moment
/// the real row is back — never two of the same branch on screen — and stands only while HEAD is inside the loaded
/// window (`wanted`). Its graph is the row's own (`headGeometry`, user decision): lanes borrowed from the rows flowing
/// under it would join the commit to lines it is not on; only the lanes leaving the row reach into the dissolve, which
/// is how the graph says "not drawn here" (規約 §省略の表し方). Not a dotted lane, nor a solid one with one `≈`, nor `≈`
/// on every lane: each says twice what the fading lane already says.
///
/// A press lands as a row press (view and selection move; from out of sight into the middle, 規約 §矢印で履歴を辿る).
/// The card of its chip closes there and then — the stand-in steps aside once the row is on screen, leaving the card
/// nowhere to stand — and the second click of the same double-click is let pass (`GraphPane.hushRowClicks`): another
/// row now sits where the stand-in was. A row arriving in that seat lights but opens nothing until the hand moves
/// (規約 §hover のツールチップ「手が動いていない所へ来た行は開かない」). The chip's list is not closed by disturbances and
/// goes once the stand-in stands for another commit (user decisions — `RowHoverHost.rowGone`).
///
/// Adopted by the pane, not the list: inside the list, the lane column's press strip (`GraphLanePan`) would answer for
/// the row underneath.
///
/// **The one surface with no gestures** — no spaced second click, no double-click: a name box opened on a stand-in
/// renames a row the reader cannot see (規約 §左メニューの所作). Its hover is a row's (the chip column unfolds, the
/// rest is the commit's), and a press on its card's rows is its own press (`RefListPopup.standInPressed` →
/// `GraphPane.pinPressed`, the same door as `activated`, modifiers and all): through the card's rule
/// (`noteRowClick` → `activateRow`) a row nobody can see would be picked and the view would not move. Headless
/// `graph-head-list` / `graph-head-list click`.
Rectangle {
    id: pin

    required property var graphModel
    /// The list this rides; which edge it takes, and whether it shows, is read off it.
    required property var view
    /// The column geometry the rows use.
    required property real labelWidth
    required property real graphColWidth
    required property real graphFullWidth
    required property real graphXOffset
    /// The right strip that is the list's scroll bar. Only the press area stops short of it, or the trough jumps to
    /// HEAD; the ink and ground run under the bar as a row's do.
    required property real barRoom

    /// The stand-in was pressed. `modifiers` ride along: Ctrl / Shift are decided where every row press is
    /// (デザイン規約 §複数のコミットを選ぶ).
    signal activated(int row, int modifiers)
    /// The pointer came onto the chip: unfold it, as a row's chip unfolds (`GraphRowDelegate.settlePointed`).
    signal chipExpandRequested(string oidHex, int atRow, var records, var anchor)
    /// And left it — put it back, unless it went into the card (only the owner can tell). `anchor` is the chip it left.
    signal chipCollapseRequested(string oidHex, var anchor)
    /// The stand-in stands for another commit now, or for none — HEAD moved, another commit took HEAD's row in place
    /// (an amend) — or it went off the edge. The host weighs it (`RowHoverHost.rowGone`, as a row the graph rewrote):
    /// another commit's chip is another chip, and its list goes; gone from the edge, the list waits for it while the
    /// hand is inside.
    signal rewritten()
    /// The names on the chip changed under the same commit (a branch made or deleted there): the list out of it says
    /// them again, or goes with the last of them (`RowHoverHost.chipChanged`, as a row's chips changing).
    signal chipChanged(string oidHex, var anchor)
    /// The pane's hand, which the stand-in reads its light and its chip's unfolding off, as the rows do
    /// (`GraphRowDelegate.syncHand`).
    required property HandWatch hand
    /// The chip's list the page has out, by target key (`RowHoverHost.listKey`).
    required property string listKey

    /// Where along the stand-in the hand is, or -1 — the row's `pointerRowX`; a headless run writes it too.
    property real pointerX: -1
    readonly property int handMoves: pin.hand.moves
    onHandMovesChanged: pin.syncHand()
    // The rows' rule (`GraphRowDelegate.syncHand`): read again as the rows move under the hand too — the light is the
    // stand-in's while the hand is on it, and the list it unfolds waits for the hand's move (`HoverSeat.stillHeld`).
    readonly property int handShifts: pin.hand.shifts
    onHandShiftsChanged: pin.syncHand()
    function syncHand() {
        const hand = pin.hand
        if (!pin.visible || !hand.known) {
            pin.pointerX = -1
            return
        }
        const p = pinMouse.mapFromItem(null, hand.at)
        pin.pointerX = p.x >= 0 && p.y >= 0 && p.x < pinMouse.width && p.y < pinMouse.height ? p.x : -1
    }
    /// The commit the stand-in stands for — HEAD's row's, as the model last drew it (`models::graph::head`), empty
    /// while it stands for none. What its chip's list is keyed by and weighed against.
    readonly property string standsFor: pin.graphModel.headRowOid
    // Gone from the edge, the stand-in is under no hand, and the host is told the same turn.
    onVisibleChanged: {
        if (pin.visible)
            return
        pin.pointerX = -1
        pin.rewritten()
    }
    // Standing for another commit now: the same, and the next move of the hand reads it afresh.
    onStandsForChanged: {
        pin.pointerX = -1
        pin.rewritten()
    }
    // By what the chip says (`chipSays`): a reread tells HEAD's names again whether or not they changed.
    onChipSaysChanged: pin.chipChanged(pin.standsFor, pinStack)
    /// The chip's card stands on this stand-in's chip (as `GraphRowDelegate.listOnThisChip`).
    readonly property bool listOnThisChip: pin.listKey === "chip:" + pin.standsFor + ":pin"
    /// The pointer is on the chip column — divided at the column's edge, not the chip's frame, as a row divides it
    /// (`GraphRowDelegate.partAt`).
    readonly property bool chipPointed: pin.pointerX >= 0 && pin.pointerX < pin.labelWidth && pin.records.length > 0
    onChipPointedChanged: pin.settleChip()
    /// Unfolds at once, as a row's chip does (規約 §hover のツールチップ「展開は即時に開く」); whether it may is the page's
    /// seat's to say (`RowHoverHost`).
    function settleChip() {
        if (pin.chipPointed)
            pin.chipExpandRequested(pin.standsFor, pin.headRow, pin.records, pinStack)
        else
            pin.chipCollapseRequested(pin.standsFor, pinStack)
    }
    /// The hand came onto the stand-in at `x`, or left it — **every leave answered**, as on a row
    /// (`GraphRowDelegate.pointerCrossed`, which a run enters the same way).
    function pointerCrossed(inside, x) {
        pin.pointerX = inside ? x : -1
    }

    readonly property int headRow: pin.graphModel.headRow
    /// That row's top in the list's content coordinates — computed, since the view may not have built it (as
    /// `GraphRowWalk.revealStep`).
    readonly property real rowTop: pin.view.originY + pin.headRow * Theme.graphRowHeight
    readonly property bool rowAbove: pin.rowTop < pin.view.contentY
    readonly property bool rowBelow: pin.rowTop + Theme.graphRowHeight > pin.view.contentY + pin.view.height
    /// HEAD is inside the loaded window and its chips have arrived (`models::graph::head`). Not while the discard log's
    /// entry is on the graph: the view keeps to the entry's span, HEAD is out of its reach, and a stand-in at the edge
    /// would cover the span's edge row — the entry's tip, often — where no scroll can take it out from under.
    readonly property bool wanted: pin.wantedAt(pin.headRow)
    function wantedAt(row) {
        return row >= 0 && pin.graphModel.headLabels.length > 0 && !pin.graphModel.provisionalOn
    }
    /// Whether the stand-in stands at the top edge with the view at `contentY` — read off the model as it is now: a
    /// pass tells its rows and HEAD's row in one signal (`stats_changed`), and the bindings here may not have weighed
    /// it again by the time the view puts itself back over its rows (`GraphRowWalk.keptRows`).
    function aboveAt(contentY) {
        const row = pin.graphModel.headRow
        return pin.wantedAt(row) && pin.view.originY + row * Theme.graphRowHeight < contentY
    }
    /// HEAD's row would be drawn selected, by the row's own rule (`GraphRowDelegate.selected`): the choice says, and
    /// the list's current row with nothing held or while a held arrow runs ahead of the read. The current row alone
    /// is where the arrows go on from, which a press or a pass puts on another commit of the choice. The grounds read
    /// this, not each other's `visible` — that is the effective one, false whenever the stand-in is hidden.
    readonly property bool selected: pin.view.chosenCount > 0 && !pin.view.stepsUnread
        ? pin.view.chosenOids[pin.standsFor] === true
        : pin.view.currentIndex === pin.headRow
    /// Chips the window has already said are gone, left out as the rows leave them out (`encode::chips_shown`) —
    /// HEAD's own branch never is, but another on the same commit can be.
    readonly property var goneChips: pin.graphModel.goneChips
    readonly property var records: GitFacts.chipsShown(pin.graphModel.headLabels, pin.goneChips)
    /// What the chip says, every field of every name — as a row's (`GraphRowDelegate.chipSays`).
    readonly property string chipSays: JSON.stringify(pin.records)
    readonly property color laneColor: Theme.graphLane[pin.graphModel.headColor % Theme.graphLane.length]
    /// The search passed HEAD's row over, as `GraphRowDelegate.dimmed`: the stand-in is that row, so its brightness
    /// must not change as the scroll carries the row to the edge. Read off the model: the row is off screen
    /// whenever this is up.
    readonly property bool dimmed: pin.view.findOn && !pin.graphModel.headMatched
    /// The row's box as its grounds add up (`GraphRowDelegate.laneGround`), read off the two as drawn: what its ink
    /// sinks into at the column's edge. The hold under it is the band's plain ground.
    readonly property color rowGround: pin.picked ? Theme.bgSelected
                                       : pin.lit ? Qt.tint(Theme.bgSurface, Theme.bgHover) : Theme.bgSurface

    // ---- the three bands --------------------------------------------------------------------------------------------
    //
    // The row, where the graph goes out, and where the rows come back — plus, at the top edge only, the list's sliver
    // above the row. Each flips with the edge this rides. Two stages past the row (user decision — ask before
    // changing): the row's lanes dissolve into a ground still whole (`hold`, the sudden dark), then the ground
    // withdraws and the rows under it come back (`fadeRoom`); with the row, 2.5 rows — dark early, gradient long.

    /// How far past the row the ground stays whole: the graph has to be gone before the rows come back, or the two
    /// overlap and neither reads — a half-strength row is what would be left under the stand-in. The lanes dissolve in
    /// it, so it cannot go to zero: without it the sudden dark becomes a step. A quarter, to put the fade as high as it
    /// goes: at half a row the commit right under the stand-in sits head to foot inside the gradient, a wiped-out row.
    readonly property real hold: Theme.graphRowHeight / 4
    /// How long the rows take coming back. Hold and fade together stay a row and a half — shortening the whole
    /// steepens the gradient and the fade turns abrupt; what the hold gave up goes here — and the fade keeps at least a
    /// row, or it cuts the commit it lands on straight across, message and face.
    readonly property real fadeRoom: Theme.graphRowHeight * 5 / 4
    /// The list's sliver above its first row (`GraphList.topMargin`), kept at the top edge so the stand-in's foot meets
    /// the bands either side as the row's does (user decision — ask before changing): without it the row jumps up by
    /// the sliver the moment the list scrolls. The row's grounds reach over it (`pinPicked`). None at the bottom edge:
    /// the room there is the run-out that says history is cut, with no band to meet.
    readonly property real topRoom: pin.rowAbove ? pin.view.topMargin : 0
    readonly property real rowY: pin.rowAbove ? pin.topRoom : pin.hold + pin.fadeRoom
    readonly property real rowMidY: pin.rowY + Theme.graphRowHeight / 2
    /// A hairline past the node's edge: the row's own cell is cut here and the going-out takes over (user decision):
    /// from the row's bottom edge, the darkening would start late by the row's empty lower half. On a whole pixel of
    /// the window (`onWindowPixel`): the two clips meet here (`tst_headpin.qml`).
    readonly property real nodeOutY: pin.onWindowPixel(pin.rowMidY
        + (pin.rowAbove ? 1 : -1) * (Metrics.nodeIcon / 2 + Theme.borderWidth))
    /// The stand-in's top in the window as drawn (`WindowPixels.drawnY`): a band opening above the pane moves the pane,
    /// not the stand-in.
    readonly property real windowY: WindowPixels.drawnY(pin)
    /// `y`, in the stand-in, moved to the nearest whole device pixel of the window. Two clips that meet at a `y` off
    /// one can both leave out the pixel there: Qt rounds each clip's scissor on its own (`SideClip`), and at a scale
    /// that is not whole the stand-in's own pixels are not the window's.
    function onWindowPixel(y) {
        return y + WindowPixels.landOffset(pin.Window.window, pin.windowY + y)
    }
    readonly property real groundRoom: pin.topRoom + Theme.graphRowHeight + pin.hold
    /// How far down the stand-in reaches at the top edge, its fade included — what a row there is covered by
    /// (`GraphRowWalk.keptRows`).
    readonly property real topBand: pin.view.topMargin + Theme.graphRowHeight + pin.hold + pin.fadeRoom
    /// Where the going-out ends: the hold's far edge, while the ground is still whole.
    readonly property real outTo: pin.rowAbove ? pin.groundRoom : pin.fadeRoom

    visible: pin.wanted && (pin.rowAbove || pin.rowBelow)
    height: pin.groundRoom + pin.fadeRoom
    x: pin.view.x
    // The list's full width, so the message cuts where a row's does; `barRoom` comes off the press area only.
    width: pin.view.width
    // At the foot it stands on the list's foot, which hangs from the frame's (`GraphPane`, `WindowPixels.reach`).
    y: pin.view.y + (pin.rowAbove ? 0 : pin.view.height - pin.height)
    color: "transparent"

    // The graph's own ground: opaque so the rows under it do not show through, and no lighter (user decision — ask
    // before changing) — a lighter band is emphasis standing as long as the branch is off screen, the strongest thing
    // in the graph; the emphasis is the colour of the words. Whole through the sliver, the row and the hold, then
    // fading — started at the row, the strip the list keeps empty at rest would show the rows flowing under it.
    //
    // Parented into the list: full width, over the rows and under the bar (`AutoScrollBar` takes `z: 1`). Out on the
    // pane, a ground stopped short of the bar would show the tail of the rows flowing underneath in that strip.
    // Everything else stays out here (the header says why).
    Item {
        id: band
        parent: pin.view
        visible: pin.visible
        y: pin.rowAbove ? 0 : pin.view.height - pin.height
        width: pin.view.width
        height: pin.height

        Rectangle {
            y: pin.rowAbove ? 0 : pin.fadeRoom
            width: parent.width
            height: pin.groundRoom
            color: Theme.bgSurface
        }
        Rectangle {
            id: fade
            // The ground at zero alpha, as `LaneDissolve`'s: `transparent` is black and would fade through a colour the
            // ground has not got.
            readonly property color clear: Qt.rgba(Theme.bgSurface.r, Theme.bgSurface.g, Theme.bgSurface.b, 0)
            y: pin.rowAbove ? pin.groundRoom : 0
            width: parent.width
            height: pin.fadeRoom
            gradient: Gradient {
                GradientStop { position: 0; color: pin.rowAbove ? Theme.bgSurface : fade.clear }
                GradientStop { position: 1; color: pin.rowAbove ? fade.clear : Theme.bgSurface }
            }
        }
        // A row's two grounds, in its order with selection winning (`GraphRowDelegate`), over the row and its sliver
        // (as `GraphRowDelegate.topBleed`). Worn as the row wears them (user decision — ask before changing): the
        // picked commit is the one mark the reader set, so it stays as the scroll carries the row to the edge, and a
        // picked stand-in, as a picked row, does not light under the pointer.
        Rectangle {
            id: pinPicked
            y: pin.rowY - pin.topRoom
            width: parent.width
            height: Theme.graphRowHeight + pin.topRoom
            color: Theme.bgSelected
            visible: pin.selected
        }
        Rectangle {
            id: pinHover
            y: pinPicked.y
            width: parent.width
            height: pinPicked.height
            color: Theme.bgHover
            // The chip's card holds it lit, as on a row — the card takes the pointer the moment it is drawn
            // (`GraphRowDelegate.lit`).
            visible: (pin.pointerX >= 0 || pin.listOnThisChip) && !pin.selected
        }
        // The column boundaries' lines over the row's two grounds only, as over a row's (`GraphDividerLines`); the rest
        // of the band — the opaque strip and the dissolve — cuts them, as it cuts the rows under it (user decision —
        // ask before changing).
        GraphDividerLines {
            id: pinLines
            y: pinPicked.y
            width: parent.width
            height: pinPicked.height
            visible: pinPicked.visible || pinHover.visible
            dividers: pin.view.dividers
        }
    }

    /// The two grounds as drawn, for the headless run — not their conditions, which would pass unwired grounds.
    readonly property alias lit: pinHover.visible
    readonly property alias picked: pinPicked.visible
    /// The message's strength as drawn, for the headless run.
    readonly property alias wordsOpacity: subject.opacity
    /// The chip, sheets and all — what its card stands on, for the headless run.
    readonly property alias chipItem: pinStack
    /// The area a press lands in — what the rows under the stand-in are shielded by (`AppListView.shield`), as a row's
    /// own (`GraphRowDelegate.pressArea`).
    readonly property alias pressArea: pinMouse
    /// The boundaries' lines over the row's grounds, for the headless run (_PGG_AUTO_ACT=graph-divider).
    readonly property alias lines: pinLines

    // Laid out as a row's chip column is (`GraphRowChips`).
    RefChipStack {
        id: pinStack
        x: pin.labelWidth - width - Theme.spaceXs
        y: pin.rowMidY - height / 2 - pinStack.lift
        opacity: pin.dimmed ? Metrics.dimFade : 1
        records: pin.records
        maxWidth: pin.labelWidth - Theme.spaceSm
        // The card takes the fan's ground, as it does on a row (`GraphRowChips.listOpen`).
        unstacked: pin.listOnThisChip
    }
    // This commit's lanes and face, drawn by a row's own cell, cut at the node's edge where the going-out takes over.
    // Cut there only: sideways the cell reaches, and sinks, as far as a row's (`spaceSm` past the column). Cut there
    // exactly: the cell draws on below the cut, and a clip reaching past it (`SideClip`) lays the cell's lanes over the
    // going-out's, which a dimmed row shows as a lit pixel. The two clips meet on a whole pixel of the window
    // (`nodeOutY`).
    Item {
        x: pin.labelWidth
        y: pin.rowAbove ? pin.rowY : pin.nodeOutY
        width: pin.graphColWidth + Theme.spaceSm
        height: pin.rowAbove ? pin.nodeOutY - pin.rowY : pin.rowY + Theme.graphRowHeight - pin.nodeOutY
        clip: true
        GraphLaneCell {
            y: pin.rowAbove ? 0 : pin.rowY - pin.nodeOutY
            width: pin.graphColWidth
            height: Theme.graphRowHeight
            xOffset: pin.graphXOffset
            fullWidth: pin.graphFullWidth
            geometry: pin.graphModel.headGeometry
            nodeLane: pin.graphModel.headLane
            // No co-author badge on a stand-in (規約 §co-author の表示).
            coAuthors: []
            avatar: pin.graphModel.headAvatar
            avatarUrl: pin.graphModel.headAvatarUrl
            isWip: false
            stashRef: ""
            dimmed: pin.dimmed
            ground: pin.rowGround
        }
    }
    // The lanes leaving on this side, fading from the node to the hold's far edge (`into` reaches the top edge, `out`
    // the bottom — `SegmentKind`), and sinking at the column's edge as the row's do — where the two fades cross, the
    // ink is at the product of both.
    Item {
        id: goingOutBox
        x: pin.labelWidth
        y: Math.min(pin.nodeOutY, pin.outTo)
        width: pin.graphColWidth + Theme.spaceSm
        height: Math.abs(pin.outTo - pin.nodeOutY)
        clip: true
        // The fade is laid over the box, and the canvas's whole-pixel height does not follow every move of the cut.
        onHeightChanged: goingOut.requestPaint()
        InkCanvas {
            id: goingOut
            /// How far the canvas reaches past each end of its box. Qt makes a canvas's image as its size rounded
            /// (`InkCanvas.wipe`), so the image's last row can stand partly past where the strokes end: at the node's
            /// end, a lighter line across the lanes. Past the box, and a whole number of pixels tall, the canvas has
            /// whole rows where the box's clip cuts it.
            readonly property real overhang: 1
            y: -goingOut.overhang
            width: parent.width
            height: Math.ceil(goingOutBox.height) + 2 * goingOut.overhang
            // Resizing a canvas scales what it already holds; only a repaint redraws it (`GraphLaneCell`). Its height
            // follows the box's, which repaints it.
            onWidthChanged: requestPaint()
            onPaint: {
                const ctx = getContext("2d")
                goingOut.wipe(ctx)
                ctx.lineWidth = Metrics.laneStroke
                // Out of the node at the strength the row's own lanes have, so a dimmed row does not grow a lit tail.
                const full = pin.dimmed ? Metrics.dimFade : 1
                for (const seg of pin.graphModel.headGeometry) {
                    if (seg.kind !== "through" && seg.kind !== (pin.rowAbove ? "out" : "into"))
                        continue
                    const hex = Theme.graphLane[seg.color % Theme.graphLane.length]
                    const x = Metrics.laneInset + seg.lane * Metrics.laneW + Metrics.laneW / 2 - pin.graphXOffset
                    // Over the box, held at either end past it.
                    const fade = ctx.createLinearGradient(0, goingOut.overhang, 0,
                                                          goingOut.overhang + goingOutBox.height)
                    fade.addColorStop(0, goingOut.faded(hex, pin.rowAbove ? full : 0))
                    fade.addColorStop(1, goingOut.faded(hex, pin.rowAbove ? 0 : full))
                    ctx.strokeStyle = fade
                    ctx.setLineDash(seg.dashed ? Metrics.laneDash : [])
                    ctx.beginPath()
                    ctx.moveTo(x, 0)
                    ctx.lineTo(x, height)
                    ctx.stroke()
                }
                ctx.setLineDash([])
            }
            /// A lane's colour at `a` of its strength. `Theme.graphLane` holds strings, so `.r` / `.g` / `.b` are
            /// undefined and `Qt.rgba` of them draws nothing; the alpha goes on the front as `#AARRGGBB`.
            function faded(hex, a) {
                const v = Math.round(Math.max(0, Math.min(1, a)) * 255)
                return "#" + (v < 16 ? "0" : "") + v.toString(16) + hex.substring(1)
            }
        }
        // The edge, one strip per ground under it — the row's box, then the hold — each trimmed to the going-out by
        // this box's clip.
        LaneDissolve {
            x: pin.graphColWidth
            y: pin.rowY - parent.y
            height: Theme.graphRowHeight
            ground: pin.rowGround
        }
        LaneDissolve {
            x: pin.graphColWidth
            y: (pin.rowAbove ? pin.rowY + Theme.graphRowHeight : pin.rowY - pin.hold) - parent.y
            height: pin.hold
            ground: Theme.bgSurface
        }
    }
    // A canvas repaints only when it is asked to, and none of these is its own property.
    onGraphXOffsetChanged: goingOut.requestPaint()
    onRowAboveChanged: goingOut.requestPaint()
    onDimmedChanged: goingOut.requestPaint()
    Connections {
        target: pin.graphModel
        function onStatsChanged() { goingOut.requestPaint() }
    }

    // The message tick and subject, at the steps `GraphPane.subjectTextX` adds up.
    Rectangle {
        x: pin.labelWidth + pin.graphColWidth + Theme.spaceSm
        y: pin.rowMidY - height / 2
        width: 2 * Theme.borderWidth
        height: Theme.iconMd
        radius: Theme.borderWidth
        opacity: pin.dimmed ? Metrics.dimFade : 1
        color: pin.laneColor
    }
    CutName {
        id: subject
        x: pin.labelWidth + pin.graphColWidth + Theme.spaceSm + 2 * Theme.borderWidth + Theme.spaceXs
        y: pin.rowMidY - height / 2
        // The box a row gives its message, to the pane's inset (デザイン規約 §余白), so it cuts at the same character.
        // Not stopped at the bar's box (`barRoom`, 10): one commit's words would cut a word apart on the row and here.
        width: pin.width - subject.x - Theme.spaceXs
        opacity: pin.dimmed ? Metrics.dimFade : 1
        cutAt: "end"
        text: pin.graphModel.headSubject
        pixelSize: Theme.fontMd
        // The whole emphasis: the current branch's blue, as on HEAD's own row (`GraphRowDelegate.isHead`). A detached
        // HEAD takes it too — blue answers "this is the commit you are on", branch or none, and the chip says what
        // differs (`HEAD` in `warning`, 規約 §状態); a message in `warning` would read as a fault in the commit.
        color: Theme.textLink
    }

    // No rule along the edge (user decision — ask before changing): the graph has no horizontal lines, and one here
    // would be the loudest thing on the pane for as long as the branch is off screen.

    // A left press goes to the row. The right button is taken and dropped, or it falls through to the row underneath;
    // the middle is left alone so the pane's autoscroll starts from here too.
    MouseArea {
        id: pinMouse
        // The ground's box, sliver and all (`pinPicked`) — what lights must take the press.
        y: pin.rowY - pin.topRoom
        // The only part that gives the bar room (`barRoom`).
        width: parent.width - pin.barRoom
        height: Theme.graphRowHeight + pin.topRoom
        // Presses only: the hand is the pane's (`syncHand`).
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        // On press, as the rows answer (`GraphRowDelegate`).
        onPressed: mouse => {
            if (mouse.button === Qt.LeftButton)
                pin.activated(pin.headRow, mouse.modifiers)
        }
    }
}
