pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui
import platitude.ui.face

// The graph pane's column arithmetic: what each of the three columns may be and is, and how far the lanes are sent
// sideways. Draws nothing; the pane, rows, dividers and find bar read their geometry here.
//
// The graph column reaches as far as the widest place's lanes: `graphDefaultLanes` by default, and a divider drag
// widens it up to the repository's most lanes. Past the last lane is always blank, and that width comes out of the
// subject column — no column is spent where nothing is drawn. A narrow window stops it first where `messageMinW` would
// no longer be left to the subjects (the ceiling is the narrower of the two); on a thin history the column stops at
// its content, so the divider does not move wider — narrower always moves, one lane still has room down to the floor.
// A drag past either bound gets the one refusal badge (`GraphColumnDividers`, `RefusalBadge`): the last lane or the
// window, to the hand both are one "no more". Squeezed until ceiling meets floor, the column has one width: no line,
// and the badge on hover (`graphColWFixed`). Past the column's edge everything drawn sinks into the row's ground
// (`LaneDissolve`). The chip column narrows to a name's first 3 characters and a `…`: counted in characters, as a
// tab title's floor is (`TabMetrics.titleMinChars`, three at each end of a middle cut). Both dragged widths are
// remembered in state.toml (`PageLayout.reportLayout`).
QtObject {
    id: metrics

    /// The width the three columns are laid out in.
    required property real paneW
    /// The widest the graph gets, in lanes (`GraphModel.maxLanes`).
    required property int maxLanes

    // Widths a divider drag wrote (labels / graph); -1 = automatic.
    property real labelWManual: -1
    property real graphColWManual: -1
    /// A chip name's font (`RefChip`), the family named: nothing here has a window to inherit it from.
    readonly property FontMetrics chipFont: FontMetrics {
        font.family: Theme.uiFamily
        font.pixelSize: Theme.fontChip
    }
    /// The cut mark's room (`CutMark`): the chip face's own `…`. A `TextMetrics`, whose `advanceWidth` is a property:
    /// `FontMetrics.advanceWidth()` is a method, so a binding reads it once, on the default font.
    readonly property TextMetrics chipCutInk: TextMetrics {
        font: metrics.chipFont.font
        text: WordFace.cutGlyph
    }
    /// What one kept character costs: a measured `n`, as the tab titles' floor (`TabMetrics.titleMinW`). Not
    /// `averageCharacterWidth` (rules-refs/app-ui.md「字数の床の値付けは実測の字送り」).
    readonly property TextMetrics chipLetterInk: TextMetrics {
        font: metrics.chipFont.font
        text: "n"
    }
    /// How many leading characters, plus the cut mark, the chip column keeps at its narrowest — counted in characters
    /// like a tab's (`TabMetrics.titleMinChars`).
    readonly property int labelMinChars: 3
    readonly property real chipNameMinW: Math.ceil(chipCutInk.advanceWidth
        + labelMinChars * chipLetterInk.advanceWidth)
    /// The fan of sheets behind the card, asked of the stack itself (its own arithmetic). Draws nothing.
    readonly property RefChipStack chipFan: RefChipStack {}
    /// The `+N` count (`RefChip`) at the widest the floor prices it: two digits, where real repositories stop. Measured
    /// off a `Label` — metrics come out a few pixels tight, and a tight floor still elides
    /// (`GraphRowChips.placeholderW`). Draws nothing; the family is named as in `chipFont`. A deeper count is not
    /// crushed: the card measures its own (`RefChip.countW`), and the extra digit comes out of the name.
    readonly property Label chipCountInk: Label {
        text: "+99"
        font.family: Theme.uiFamily
        font.pixelSize: Theme.fontSm
    }
    /// The seat a mark round a chip's name takes, at the chip's letters (`MarkSeat`): the padlock's, the tree's or the
    /// house's before the name (`RefChip.markCell`), the cloud's or the pull request's after it (`RefChip.badgeCell`)
    /// — one width whatever the mark, priced as `RefChip` seats it. What each mark's ink reaches (`NavIcon.reaches`)
    /// stays out of here.
    readonly property real chipMarkSeat: MarkSeat.cell(Theme.fontChip)
    /// Everything a chip spends on what is not the name: fan, count with its half gap (`RefChip`'s row spacing), the
    /// two marks' seats, plus the frame's padding either side, less the seat's air the mark before the name gives back
    /// on the frame's side (`RefChip.frameAir`). Every mark counts though it comes and goes — the column must fit the
    /// worst-dressed chip: a branch a locked worktree holds, on a remote too, with other refs on its commit. Neither
    /// `--preset worktrees` nor `basic` has one; build a throwaway repository and shoot it with `--repo`.
    readonly property real chipFurnitureW: chipFan.fanMaxW
        + chipCountInk.implicitWidth + Theme.spaceXs / 2
        + 2 * chipMarkSeat
        + 2 * Theme.spaceXs - MarkSeat.airAt(Theme.fontChip)
    /// A character of the current branch's name, set strong (`RefChip`): the widest a pushed branch's name is drawn.
    readonly property TextMetrics chipStrongLetterInk: TextMetrics {
        font.family: Theme.uiFamily
        font.pixelSize: Theme.fontChip
        font.weight: Theme.fontWeightStrong
        text: "n"
    }
    /// The chip column's own width, a first launch's: a pushed branch's or tag's chip — the cloud's seat after the name,
    /// as `RefChip` seats it — keeping `Metrics.labelColChars` of its name whole, `n`s of the chip's face in the strong
    /// weight the current branch wears (a face whose strong `n` is wider, Linux's, leaves the other chips a character
    /// more), plus the frame's padding and the `spaceSm` `GraphRowChips` keeps in front of the chip. Whole pixels up,
    /// so the last character is never a fraction short.
    readonly property real labelColW: Math.ceil(Metrics.labelColChars * chipStrongLetterInk.advanceWidth)
                                      + chipMarkSeat + 2 * Theme.spaceXs + Theme.spaceSm
    // The chip column's floor — name, furniture, and the `spaceSm` `GraphRowChips` keeps in front of the chip; move
    // any of those and this moves too — and its ceiling, where the next two columns can still say something. The
    // floor stays under `labelColW` (`tst_refstack.qml` pins it): the automatic `labelW` is not clamped to it, so a
    // floor past it would open every window with crushed chips. Headless: `divider-refuse label-min`.
    readonly property real labelColWMin: chipNameMinW + chipFurnitureW + Theme.spaceSm
    readonly property real labelColWMax: Math.max(labelColWMin, paneW - graphColWMin - Metrics.messageMinW)
    // The automatic width does not follow the pane: the lanes give instead (`graphColWMax`), and the window's floor
    // reserves this column (規約 §窓の床). A column that followed would crush chips and jump when the left menu folds.
    // Only a dragged width is clamped, so the message column survives a later narrowing.
    //
    // Rounded here and in `graphColW`: the rows' ticks snap to whole pixels (RowLayout) while the hover lines read
    // these raw, so on a fractional width tick and line miss each other.
    readonly property real labelW: Math.round(labelWManual >= 0
        ? Math.max(labelColWMin, Math.min(labelWManual, labelColWMax))
        : labelColW)
    // The narrowest the pane lays out with all three columns saying something; the page's floor is built on it.
    readonly property real contentMinW: labelColW + graphColWMin + Metrics.messageMinW
    readonly property real graphFullW: metrics.lanesWidth(maxLanes)
    /// The lane column that holds `lanes` lanes whole: the inset, the lanes, and the gap before the message tick.
    function lanesWidth(lanes) {
        return Metrics.laneInset + Math.max(1, lanes) * Metrics.laneW + Theme.spaceSm
    }
    // The floor: the message tick against lane 0's co-author badge, the widest ink on that lane. Mirrors
    // GraphLaneCell's badge geometry — move one, move both. The tick stands `spaceSm` past the column's edge, where the
    // ink's clipper also reaches (the dissolve's far end), so that much comes off.
    readonly property real graphColWMin: Math.ceil(Metrics.laneInset + Metrics.laneW / 2
        + Metrics.nodeIcon / 2 - 2 * Theme.borderWidth + (Theme.iconSm + Theme.borderWidth) / 2)
        - Theme.spaceSm
    // The ceiling: the lanes' full width, or earlier where the message column would vanish. Floor and ceiling are each
    // decided here once, and both the shown width (`graphColW`) and the drag's clamp
    // (`GraphColumnDividers.dragDividerTo`) read them: either side on a formula of its own brings back a width that is
    // written but not in force. Headless: `graph-divider` read as the `--preset noremote` / `basic` pair.
    readonly property real graphColWMax: Math.max(graphColWMin,
        Math.min(graphFullW, paneW - labelW - Metrics.messageMinW))
    /// Nothing but the tail gap between ceiling and floor, so a drag would do nothing: the divider drops its line and
    /// answers a hover with the refusal badge beside the unchanged cursor (規約 §掴める境界は答える). A one-lane
    /// history still has a drag.
    readonly property bool graphColWFixed: graphColWMax <= graphColWMin + Theme.spaceSm
    // Rounded for the same one-grid reason as `labelW`.
    readonly property real graphColW: Math.round(Math.min(graphColWMax,
        graphColWManual >= 0 ? Math.max(graphColWManual, graphColWMin) : metrics.lanesWidth(Metrics.graphDefaultLanes)))
    /// A double-click on either divider (`GraphColumnDividers.labelDoubled` / `graphDoubled`): the column left of it at
    /// a first launch's width (`labelColW`, `graphDefaultLanes`), as a maximised window shows it, scaled by `share` —
    /// how much of that window's pane this one has (`PageLayout.maximisedGraphWidth`). The chips read none of the
    /// rows: where the view stands would move the column. The lanes are no wider than the graph's (`graphColWMax` stops
    /// at `graphFullW`). Held between floor and ceiling as a drag is, and kept as a dragged width
    /// (`PageLayout.reportLayout`).
    function resetLabels(share) {
        metrics.labelWManual = Math.max(metrics.labelColWMin, Math.min(metrics.labelColW * share, metrics.labelColWMax))
    }
    function resetLanes(share) {
        if (metrics.graphColWFixed)
            return
        metrics.graphColWManual = Math.max(metrics.graphColWMin,
            Math.min(metrics.lanesWidth(Metrics.graphDefaultLanes) * share, metrics.graphColWMax))
    }
    /// How far the lanes are sent sideways, when they overflow their column (widening the column is the divider's
    /// business). Three hands write it, each over its own reach: a left drag on the lanes, over the lane column only —
    /// it moves what it grabs, so where it can grab is its reach (`GraphLanePan`); the wheel's sideways component
    /// (tilt, touchpad), anywhere on the graph — the input says it means sideways (`GraphList.wheelPanned`); and the
    /// middle-click drift, only when pressed in the lane column (`GraphPane`'s `MiddleAutoScroll`). Plus the bar
    /// (`GraphLaneBar`). Every hand writes it through `panTo`. Besides the hands, a commit clicked, stepped onto or
    /// jumped to whose node lies past the column's edge dashes it (`revealLane`).
    property real graphX: 0
    readonly property real graphXMax: Math.max(0, graphFullW - graphColW)
    // A narrower reach (the window, the divider, a reread's lanes) takes the lanes back inside it, and a dash aiming
    // past the new end stops where it stands.
    onGraphXMaxChanged: metrics.panTo(metrics.graphX)
    /// The lanes sent at once and clamped — by a hand, or held inside a changed reach (`onGraphXMaxChanged`). A node's
    /// dash still in flight stops (`ScrollSend.halt`): the lanes are the hand's now, and the dash would drag them back
    /// to its aim.
    function panTo(x) {
        metrics.laneSend.halt()
        metrics.graphX = Math.max(0, Math.min(x, metrics.graphXMax))
    }
    /// The lanes' send: a node is dashed on (`ScrollSend.dashTo`), at the lanes' own length (`Metrics.laneDashMs`),
    /// its landing measured in the column.
    readonly property ScrollSend laneSend: ScrollSend {
        view: metrics
        axis: "graphX"
        dashMs: Metrics.laneDashMs
        span: metrics.graphColW
    }
    /// A node's dash is in flight: a move the view is owed (`GraphPane.placing`).
    readonly property bool lanesDashing: laneSend.dashing
    /// Dashes the lanes sideways to the node on `lane` when it is not whole in the column: what a commit clicked,
    /// stepped onto or jumped to asks for when its node is not there to see (`GraphRowDelegate.revealNode`,
    /// `GraphLanePan.releaseLanded`, `GraphRowWalk.revealNode`, `GraphFind.goToMatch`). A lane below 0 is no node
    /// (`GraphModel.laneAt` past the rows) and moves nothing. A node already whole stays where it is. One past the
    /// left edge comes to where lane 0 stands unpanned, one past the right to where the last lane stands panned to the
    /// end — the two places the column's ends already show a lane at, so the lanes move no further than that. A column
    /// too narrow for both places' gaps (near its floor, `graphColWMin`) takes the left one, where the node shows as
    /// lane 0 does unpanned at that width, and a second click on the same row moves nothing. Weighed against where a
    /// dash in flight is going (`ScrollSend.at`), so a second reveal mid-flight measures from the first one's aim.
    /// Mirrors GraphLaneCell's node geometry — move one, move both.
    function revealLane(lane) {
        if (lane < 0)
            return
        const from = metrics.laneSend.at
        const mid = Metrics.laneInset + lane * Metrics.laneW + Metrics.laneW / 2
        if (mid - Metrics.nodeIcon / 2 >= from && mid + Metrics.nodeIcon / 2 <= from + metrics.graphColW)
            return
        const atRest = mid - (Metrics.laneInset + Metrics.laneW / 2)
        const atEnd = mid - (metrics.graphColW - Theme.spaceSm - Metrics.laneW / 2)
        const to = Math.max(0, Math.min(metrics.graphXMax, Math.min(atRest, Math.max(atEnd, from))))
        if (to !== from)
            metrics.laneSend.dashTo(to)
    }
    /// The lane bar's height, written by the bar (`GraphLaneBar`). The list adds it to its run-out while the lanes
    /// overflow, or the bar covers the oldest row for good (`GraphList.bottomMargin`).
    property real laneBarRoom: 0
    /// Where a subject's first character sits. Must match GraphRowDelegate's third column, which lays out the same
    /// steps; the find bar's cap is measured from here.
    readonly property real subjectTextX: labelW + graphColW + Theme.spaceSm + 2 * Theme.borderWidth + Theme.spaceXs
}
