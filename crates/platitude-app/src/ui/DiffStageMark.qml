import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui

// The mark a changed line puts out for the hand: `+` stages, `−` unstages — the direction of the write, not the kind
// of line (an added and a removed line on the unstaged side both stage with `+`); in the pair's colours, unframed —
// a frame at this size reads as a box come loose — with no ground but the pointer's `bgHover`
// (デザイン規約 §diff の中のステージ). Hidden rather than unbuilt off the pointer: the pointer moves faster than a
// canvas can be built and painted. Where it takes no press (`offWhy` — the file goes whole, or a write holds it) it
// still comes out under the hand, in §無効's `textMuted`, with no wash, and its tip says why instead of what it does
// (§無効, user decision — ask before changing). Not `enabled: false` for that: a disabled item takes no hover, and the
// tip is the reason's one place.
Rectangle {
    id: mark

    /// Whether the pointer is on this mark's line (`DiffPane.settlePointedRow`).
    required property bool shown
    /// Which way the write goes.
    required property bool staged
    /// Why the mark takes no press now, as its tip says it — the row picks it with its hunk's words
    /// (`DiffRowDelegate.toolsOffWhy`); `""` where it takes one.
    required property string offWhy
    readonly property bool off: mark.offWhy !== ""

    /// The press: this line goes over to the other side now.
    signal pressed()
    /// What the hand's press and a screen reader's both come through.
    function press() {
        if (!mark.off)
            mark.pressed()
    }

    visible: mark.shown
    width: Theme.iconMd
    height: Theme.iconMd
    radius: Theme.radiusSm
    color: markHover.containsMouse && !mark.off ? Theme.bgHover : "transparent"
    // Held while it takes no press, when the tip says why instead.
    Accessible.role: Accessible.Button
    Accessible.name: mark.staged ? qsTr("Unstage this line") : qsTr("Stage this line")
    Accessible.onPressAction: mark.press()
    readonly property TipAsk stageTip: TipAsk {
        target: mark
        asked: markHover.containsMouse
        words: mark.off ? mark.offWhy : mark.Accessible.name
        // On its own line, never over the lines either side; leftward first, off the code it stages.
        rowSide: "left"
    }
    NavIcon {
        anchors.centerIn: parent
        width: Theme.iconSm
        height: Theme.iconSm
        kind: mark.staged ? "minus" : "plus"
        tint: mark.off ? Theme.textMuted : mark.staged ? Theme.minusFg : Theme.plusFg
    }
    MouseArea {
        id: markHover
        anchors.fill: parent
        hoverEnabled: true
        // In a row of the diff's list (rules-refs/app-ui.md「行は渡されたドラッグを手放さない」).
        preventStealing: true
        onClicked: mark.press()
    }
}
