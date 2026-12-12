import QtQuick
import QtQuick.Layouts
import platitude.ui

// The question bar's `<destination>/<name>` row (`PublishForm`, `UpstreamForm`): the box picking the remote, the `/`,
// and the box naming the branch over there — the form's own children, sized by what this row works out. **The two
// boxes grow to the row's whole width** (user decision — ask before changing): the bar is as wide as the window, and
// cutting a name with half the bar empty is a loss. Both stand on `askFieldMinW`, their floor, where the row holds the
// two (`remoteFloor` says how a short destination comes back to it); past it the name scrolls inside its box. A row
// narrower than the two floors (the graph at its floor) lets them give way, so nothing runs out past it.
//
// The destination stands on `remoteFloor` up to `remoteCeiling` and asks `remoteAsk`; the name on `nameFloor` up to
// `nameCeiling`, asks `nameWidth` and takes the slack. **Both boxes need ceilings**: a layout grants a box its ask and
// lets the row overflow.
//
// The form hands the row its width, and the boxes share what the `/` and the gaps leave of it (`room`).
RowLayout {
    id: askRow

    /// The widths at which each box's value stands whole (`AppCombo.wantedWidth`, `SlimField.wantedWidth`).
    required property real remoteWanted
    required property real nameWanted
    /// The `/` between the boxes.
    required property real slashWidth

    /// What the row takes besides the two boxes: the `/` and the gaps either side of it.
    readonly property real between: askRow.slashWidth + 2 * askRow.spacing
    readonly property real room: askRow.width - askRow.between
    /// The least width the pair takes: both boxes on their floor, the slash and the gaps. `AskBar` stands its pill
    /// under the form where this and the pill do not fit on one line.
    readonly property real leastWidth: 2 * Metrics.askFieldMinW + askRow.between
    /// Narrower than the two floors: the floors give way (user decision — ask before changing). The destination
    /// comes down to what its own name needs, never past half the row, and the name takes the rest.
    readonly property bool narrow: askRow.room < 2 * Metrics.askFieldMinW
    /// Past the two floors a short destination comes back up to its floor a pixel for each the row gains, the name
    /// keeping the width it had where the floors met, so neither box jumps as the row widens. Where the bar's pill
    /// moves up beside the words the row loses the pill's width, and the destination gives it, back down to its own
    /// name's width: the name being typed keeps its box (user decision — ask before changing).
    readonly property real remoteFloor:
        Math.min(Metrics.askFieldMinW,
                 Math.max(Math.min(askRow.remoteWanted, askRow.room / 2),
                          askRow.room - 2 * Metrics.askFieldMinW
                          + Math.min(askRow.remoteWanted, Metrics.askFieldMinW)))
    readonly property real nameFloor: askRow.narrow ? askRow.room - askRow.remoteFloor : Metrics.askFieldMinW
    readonly property real nameCeiling: Math.max(askRow.nameFloor, askRow.room - askRow.remoteFloor)
    /// The name being typed claims first (user decision), up to all but the destination's floor — so as the name
    /// grows, the destination comes down to its floor.
    readonly property real nameWidth: Math.min(Math.max(askRow.nameFloor, askRow.nameWanted), askRow.nameCeiling)
    /// The destination takes what is left, up to the width its own name needs.
    readonly property real remoteCeiling: Math.max(askRow.remoteFloor, askRow.room - askRow.nameWidth)
    readonly property real remoteAsk: Math.max(askRow.remoteFloor, askRow.remoteWanted)

    spacing: Theme.spaceXs
}
