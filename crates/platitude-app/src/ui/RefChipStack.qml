pragma ComponentBehavior: Bound

import QtQuick
import platitude.ui

// The chip column of one commit: the front card (`RefChip`) and behind it one sheet per colour the row carries — the
// front card's own colour may take a second, saying "and more of these" — while the card's `+N` counts the names.
// The fan goes down and right within the column's width, pushing the front card left; the card the chip unfolds into
// grows the same way over it (`RefListPopup`).
//
// The row's other refs are said on two channels, colour and count, and neither can be read off the other: one colour
// is one sheet however many carry it, so a row of 41 tags draws the very fan a row of 2 does and only `+41` tells
// them apart. One sheet per colour, not per name: the colour is what a chip says first (frame = kind,
// デザイン規約 §ref の種別), and a sheet per name only says it again. The one repeat is the sheet straight behind the
// front card in the card's own colour, at the same step as any other ([`sheets`]). Six colours are counted — the five
// frame colours and a tag's dimmed step (`RefChip.kindKeys`) — so five sheets at most.
//
// A sheet is its kind's chip with only the edge showing: the frame and the kind's ground (user decision — ask before
// changing; what shows is a `spaceXs / 2` strip, and painted in, it reads as neither a card nor a frame). The deepest
// sheet's right edge stands where a bare chip's would, and the front card moves left by the fan. A left edge that
// differs row to row is accepted: the hover card opens from the front card's top left down and right, onto the ground
// the fan stands on.
Item {
    id: stack

    /// The row's records, in the order core sorted them: the current branch (or the detached HEAD marker) first, then
    /// locals, remotes, worktree markers and tags (`LabelIndex::from_pairs`). The front card is the first of them.
    property var records: []
    /// How wide the column leaves this — none given, no cap: the front card is cut to what is left of it after the fan.
    property real maxWidth: Infinity
    /// The front card has taken a second click and is waiting out the double-click window (`RefChip.waiting`).
    property bool waiting: false
    /// The unfolded card stands over this, so the sheets are not drawn: they would peek out from under it.
    property bool unstacked: false

    /// The front card. The unfolded list is placed against the stack, not this: the stack is what it covers.
    readonly property alias chipItem: frontChip
    /// The mark as the card is actually wearing it, for the run that photographs the wait (`RefChip.waiting`).
    readonly property alias chipWaiting: frontChip.waiting

    /// How far each sheet stands right of the one in front: the card's half gap, so what shows is a card's edge
    /// (user decision — ask before changing: at `spaceXs` the fan reaches too far right).
    readonly property real step: Theme.spaceXs / 2
    /// How far each sheet falls: the steepest whole step the row's sheet count fits, one rate for the whole row,
    /// between a border and [`step`] — steeper than the step, what shows is a band of the sheet's ground. One rate
    /// for the row (user decision): stepped down with depth, only the deepest row's last sheet turns and slides
    /// sideways. Not a flat border either (user decision): the edges touch into one thick line, and a one-sheet row
    /// reads as a shadow. What has to fit is the chip's height and the fan's depth with a border free above and below
    /// ([`fanDepthMax`]) — count it again when a colour joins `RefChip.kindKeys`.
    readonly property real drop: {
        if (stack.sheets.length === 0)
            return stack.step
        const held = Math.floor(stack.fanDepthMax / stack.sheets.length)
        return Math.max(Theme.borderWidth, Math.min(stack.step, held))
    }
    /// The most sheets behind one card: one per colour less the card's own, which the repeat takes back (`sheets`).
    readonly property int maxSheets: frontChip.kindKeys.length - 1
    /// The room on one side of the card: half of what the row is taller than a chip.
    readonly property real fanRoom: (Theme.graphRowHeight - frontChip.height) / 2
    /// How deep the fan may go: both sides' room, since `lift` centres card and fan together, less a border either
    /// side to keep the deepest sheet off the neighbouring rows' ink.
    readonly property real fanDepthMax: 2 * stack.fanRoom - 2 * Theme.borderWidth

    /// One key per sheet behind the front card, in the row's own order: every colour on the row once, and the front
    /// card's own a second time when the row carries more than one of it. None drawn while the card stands over the
    /// stack; `sheetsStacked` is the fan as it stands when nothing covers it, which is what the card has to cover
    /// (`stackedWidth`, `RowHoverHost.openRefList`).
    readonly property var sheets: stack.unstacked ? [] : stack.sheetsStacked
    readonly property var sheetsStacked: {
        const order = []
        const seen = ({})
        for (let i = 0; i < stack.records.length; ++i) {
            const key = frontChip.kindKeyOf(stack.records[i])
            if (seen[key] === undefined) {
                seen[key] = 1
                order.push(key)
            } else {
                seen[key] += 1
            }
        }
        if (order.length === 0)
            return []
        const out = seen[order[0]] > 1 ? [order[0]] : []
        for (let j = 1; j < order.length; ++j)
            out.push(order[j])
        return out.slice(0, stack.maxSheets)
    }
    /// Where each sheet stands off the front card's corner: one step and one drop apiece, the repeat sheet included.
    readonly property var layout: {
        const out = []
        for (let i = 0; i < stack.sheets.length; ++i)
            out.push({ key: stack.sheets[i], x: (i + 1) * stack.step, y: (i + 1) * stack.drop })
        return out
    }
    readonly property real fanW: stack.sheets.length * stack.step
    readonly property real fanDepth: stack.sheets.length * stack.drop
    /// The stack's width with every sheet drawn, whether or not they are now: the card that covers it is measured
    /// against this, so it is the same card whichever is read first.
    readonly property real stackedWidth: frontChip.width + stack.sheetsStacked.length * stack.step
    /// The widest fan, which the column's floor keeps back (`GraphColumnMetrics.chipFurnitureW`).
    readonly property real fanMaxW: stack.maxSheets * stack.step
    /// How far the stack rises off the row's middle, so the row centres card and fan together, the odd pixel above
    /// (user decision — ask before changing): with the card alone centred, a deep row's fan spills down and sits on
    /// the row's floor.
    readonly property real lift: Math.floor(stack.fanDepth / 2)
    /// …and with every sheet drawn, as `stackedWidth`: where the stack stood as the reader saw it.
    readonly property real stackedLift: Math.floor(stack.sheetsStacked.length * stack.drop / 2)

    /// Lays the front card out now, for a caller reading `stackedWidth` in the turn its names changed — the card that
    /// covers the stack, said over again in place (`RowHoverHost.refreshRefList`). Unforced, the front card answers
    /// with the width it had for the names before (`RefChip.layOutNow`).
    function layOutNow() {
        frontChip.layOutNow()
    }

    implicitWidth: frontChip.width + stack.fanW
    implicitHeight: frontChip.height
    width: implicitWidth
    height: implicitHeight

    // Each sheet draws only the L it shows (right strip, floor band): a card that is not a tag has no ground, so a
    // whole sheet behind it would show through the name.
    Repeater {
        model: stack.layout
        Item {
            id: sheet
            required property var modelData
            readonly property color ink: frontChip.kindColourFor(sheet.modelData.key)
            readonly property color ground: frontChip.kindGroundFor(sheet.modelData.key)
            visible: frontChip.visible

            // The strip down the right edge, from where the card in front stops to the sheet's own edge.
            Item {
                x: sheet.modelData.x - stack.step + frontChip.width
                y: sheet.modelData.y
                width: stack.step
                height: frontChip.height
                clip: true
                Rectangle {
                    x: -(frontChip.width - stack.step)
                    width: frontChip.width
                    height: parent.height
                    radius: Theme.radiusSm
                    color: sheet.ground
                    border.width: Theme.borderWidth
                    border.color: sheet.ink
                }
            }
            // The band along the floor, under the part of the sheet the card in front still covers.
            Item {
                id: floorBand
                x: sheet.modelData.x
                y: sheet.modelData.y - stack.drop + frontChip.height
                width: frontChip.width - stack.step
                height: stack.drop
                clip: true
                Rectangle {
                    y: -(frontChip.height - floorBand.height)
                    width: frontChip.width
                    height: frontChip.height
                    radius: Theme.radiusSm
                    color: sheet.ground
                    border.width: Theme.borderWidth
                    border.color: sheet.ink
                }
            }
        }
    }
    RefChip {
        id: frontChip
        records: stack.records
        maxWidth: stack.maxWidth - stack.fanW
        waiting: stack.waiting
    }
}
