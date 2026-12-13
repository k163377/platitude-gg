import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui

// The mark a changed line puts out for the hand: `+` stages, `−` unstages — the direction of the write, not the kind
// of line (an added and a removed line on the unstaged side both stage with `+`); in the pair's colours, unframed —
// a frame at this size reads as a box come loose — with no ground but the pointer's `bgHover`
// (デザイン規約 §diff の中のステージ). Hidden rather than unbuilt off the pointer: the pointer moves faster than a
// canvas can be built and painted. Where the file goes whole (`refusedWhy`) it still comes out under the hand, in
// §無効's `textMuted`, with no wash, and its tip says why instead of what it does (user decision — ask before changing).
// Not `enabled: false` for that: a disabled item takes no hover, and the tip is the reason's one place.
Rectangle {
    id: mark

    /// Whether the pointer is on this mark's line (`DiffPane.settlePointedRow`).
    required property bool shown
    /// Which way the write goes, and whether one is running.
    required property bool staged
    required property bool busy
    /// Why the mark takes no press, as its tip says it; `""` where it takes one (`DiffPane.partsRefusedWhy`).
    required property string refusedWhy
    readonly property bool refused: mark.refusedWhy !== ""

    /// The press: this line goes over to the other side now.
    signal pressed()

    visible: mark.shown
    width: Theme.iconMd
    height: Theme.iconMd
    radius: Theme.radiusSm
    color: markHover.containsMouse && !mark.refused ? Theme.bgHover : "transparent"
    readonly property TipAsk stageTip: TipAsk {
        target: mark
        asked: markHover.containsMouse
        words: mark.refused ? mark.refusedWhy : mark.staged ? qsTr("Unstage this line") : qsTr("Stage this line")
        // On its own line, never over the lines either side; leftward first, off the code it stages.
        rowSide: "left"
    }
    NavIcon {
        anchors.centerIn: parent
        width: Theme.iconSm
        height: Theme.iconSm
        kind: mark.staged ? "minus" : "plus"
        tint: mark.refused ? Theme.textMuted : mark.staged ? Theme.minusFg : Theme.plusFg
    }
    MouseArea {
        id: markHover
        anchors.fill: parent
        hoverEnabled: true
        enabled: !mark.busy
        onClicked: {
            if (!mark.refused)
                mark.pressed()
        }
    }
}
