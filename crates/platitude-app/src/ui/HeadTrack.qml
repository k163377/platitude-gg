import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui

/// A branch's ahead / behind against its upstream, arrows drawn rather than set as `↑` / `↓` (East Asian Ambiguous,
/// full-width in the CJK families — デザイン規約 §寸法「印は描いて出す」).
///
/// On a branch row of the left panel it is said at the far end, **only when there is something to say, and only what
/// there is** (user decision — ask before changing): `↑2`, `↓1`, `↑1 ↓1`. Only a nonzero leg is drawn, as git spells
/// `[ahead 2]` and never `[ahead 2, behind 0]`, and as other products drop the 0 beside an inline name; a 0 belongs
/// only in a table where the count has a column of its own. Whoever seats this leaves it empty when both are zero, and
/// with no upstream or a gone one: it shows only where `counts.level` is false. Level and "no upstream" look alike
/// on the row — accepted (git's short `trackshort` has `=` for level; here it is empty). Every local branch with an
/// upstream draws it, a branch behind too.
GridLayout {
    id: track
    /// The pair as one record (`encode::counts`: `ahead`, `behind`, `level`), handed on as it was read.
    required property var counts
    property color tint: Theme.textSecondary
    /// The two legs. A host whose record goes away (a chip's card closing under the hand) can hand none for the last
    /// beat before its `Loader` lets this go — read as level, not as a `TypeError`.
    readonly property int ahead: track.counts === undefined || track.counts === null ? 0 : track.counts.ahead
    readonly property int behind: track.counts === undefined || track.counts === null ? 0 : track.counts.behind

    /// One colour for the pair: `warning` once anything is behind — something came in from outside, to act on before a
    /// push: the "diverged" a standing state colour is allowed for (デザイン規約 §状態), the same colour on the same
    /// condition as the toolbar's `push -f` (§リモートへ送る). Ahead alone is plain: a push goes through as it is, the
    /// ordinary state no standing colour is for.
    readonly property color hue: track.behind > 0 ? Theme.warning : track.tint
    /// A leg's arrow cell: the room its arrow takes before the figures.
    readonly property real cell: aheadLeg.cell

    /// One leg under the other, the arrows in one column, where a host has no room for the pair on one line beside
    /// the words it measures (`RefChip.trackStacked`). `lineStep` is how far the second leg stands under the first —
    /// a line of the host's words (`Theme.fontChipLine` on a chip, the pair standing in the middle of the words
    /// beside it); 0 for the legs' own height.
    property bool stacked: false
    property real lineStep: 0
    /// Both legs are drawn: only then is there anything to stack.
    readonly property bool twoLegs: track.ahead > 0 && track.behind > 0
    /// The width of the pair on one line, stacked or not — what a host decides by whether to stack (`stacked`) —
    /// and stacked: read off each leg's figures (`Leg.wide`), as the layout will lay them, not off the layout, which
    /// answers a polish late, so a host measuring this turn reads the width it will be shown at.
    readonly property real rowWidth: (track.ahead > 0 ? aheadLeg.wide : 0) + (track.behind > 0 ? behindLeg.wide : 0)
                                     + (track.twoLegs ? track.columnSpacing : 0)
    readonly property real stackWidth: Math.max(track.ahead > 0 ? aheadLeg.wide : 0,
                                                track.behind > 0 ? behindLeg.wide : 0)
    /// The width this measure is drawn at: stacked or on one line.
    readonly property real drawnWidth: track.stacked ? track.stackWidth : track.rowWidth

    /// The width this measure takes for `counts` — each leg drawn its arrow's cell and its figures, `measure(text)`
    /// wide as a label lays them out and taken up to a whole pixel, as a layout takes an item's width (Noto Sans CJK
    /// JP's figures are fractional on Ubuntu), a gap between two legs and no leg for a 0 — for an owner keeping room
    /// for counts it has not drawn (`RefListPopup.recordsWidth`). Beside the layout it mirrors, so the two answer alike
    /// (`tst_reflistrows.qml` holds them to it).
    function widthFor(counts, measure) {
        const legs = [counts.ahead, counts.behind].filter(count => count > 0)
        return legs.reduce((sum, count) => sum + track.cell + Math.ceil(measure(String(count))), 0)
               + Math.max(0, legs.length - 1) * track.columnSpacing
    }

    columns: track.stacked ? 1 : 2
    /// The gap between the legs side by side; inside a leg, mark and number are one thing.
    columnSpacing: Theme.spaceXs
    rowSpacing: track.stacked && track.lineStep > 0 ? track.lineStep - aheadLeg.implicitHeight : 0
    /// The numbers', so a line of words can stand the pair on its baseline (`NavFactLine`). The legs stand alike, so
    /// whichever is drawn answers.
    baselineOffset: track.ahead > 0 ? aheadLeg.y + aheadLeg.baselineOffset : behindLeg.y + behindLeg.baselineOffset

    /// One arrow and its count, cut like the graph row's tally (`WipTallyRow.Tally`): no step between them.
    component Leg: RowLayout {
        id: leg
        required property int turn
        required property int count
        required property color hue
        readonly property real cell: legMark.wordCell
        /// The leg's width as the layout lays it: its arrow's cell and its figures, taken up to a whole pixel.
        readonly property real wide: leg.cell + Math.ceil(countWord.implicitWidth)
        spacing: 0
        baselineOffset: countWord.y + countWord.baselineOffset
        // The `↑` / `↓` before the count, drawn in their place (デザイン規約 §アイコンの席 の字の代替): its box is the
        // count's line, its cell the face's own room round it, as the character's would be.
        NavIcon {
            id: legMark
            Layout.preferredWidth: legMark.wordCell
            Layout.preferredHeight: countWord.implicitHeight
            kind: "arrow"
            set: "sign"
            characterStandIn: true
            size: countWord.font.pixelSize
            wordBase: countWord.baselineOffset
            turn: leg.turn
            tint: leg.hue
            width: legMark.wordCell
            height: countWord.implicitHeight
        }
        PlainTextLabel {
            id: countWord
            text: leg.count
            color: leg.hue
            font.pixelSize: Theme.fontSm
        }
    }

    Leg {
        id: aheadLeg
        turn: -90
        count: track.ahead
        hue: track.hue
        visible: track.ahead > 0
        Layout.alignment: track.stacked ? Qt.AlignLeft | Qt.AlignTop : Qt.AlignVCenter
    }
    Leg {
        id: behindLeg
        turn: 90
        count: track.behind
        hue: track.hue
        visible: track.behind > 0
        Layout.alignment: track.stacked ? Qt.AlignLeft | Qt.AlignTop : Qt.AlignVCenter
    }
}
