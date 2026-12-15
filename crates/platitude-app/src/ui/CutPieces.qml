import QtQuick
import platitude.ui
import platitude.ui.face

// A value cut by an elide or `WordFace.cutToFit`, drawn in pieces: the head and the tail in the words' own font, the
// cut mark between them (`CutMark`), every piece on one baseline (`wordBase`) — each piece centred on its own line
// box stood a head of Japanese a pixel over its Latin tail —, each closed up to the last: the leftover of the room
// after them, not in the cut (a lone field or a chip: no column edge to line up, unlike `CutName`). `text` is the value
// as cut, holding the cut's `…` (`WordFace.cutPoint`), so a caller and a run read the cut as a string; a value cut
// nowhere is drawn whole. A value holding a letter written right to left is laid out whole with its `…`, as the elide
// spelled it, and drawn either side of it (`Bidi.turnedLine`): pieces laid side by side left to right put a run of
// Arabic or Hebrew cut in two in the wrong order.
Item {
    id: pieces

    /// The value in full, and as cut.
    property string whole: ""
    property string text: ""
    property color color: Theme.textPrimary
    /// What the pieces stand on, laid under them across their room inside the frame's border: a field's own wash, over
    /// the field's words while the cut stands in for them — words drawn in a clear colour still draw their emoji, which
    /// keep their own colours whatever the text's. Clear where nothing is under the pieces to cover.
    property color ground: "transparent"
    /// The words' font: the pieces and the mark are drawn in it.
    property font font
    /// Where the pieces stand their baseline in this item: the holder's, where it stands other words on one
    /// (`CodeChip`: its word's, so a word that gives way keeps its letters where they stood) — by default the middle
    /// of the words' face's line in this item's height.
    property real wordBase: baseRuler.y + baseRuler.baselineOffset
    /// The mark's ruler and x (`CutMark.ruler`), for a holder that ends a ground on the mark
    /// (`CodeGround.cutRuler`).
    readonly property alias markRuler: mark.ruler
    readonly property alias markX: mark.x
    /// The cut mark ends the pieces: nothing of the value is drawn right of it.
    readonly property bool endsOnMark: pieces.at >= 0 && tailLabel.width < 0.5
    /// Where this item starts in the holder, where that is between its pixels: the cut mark's dots stand on the
    /// holder's (`CutMark.origin`).
    property real origin: 0
    /// Where the cut's `…` stands in `text`; -1 where nothing was cut — a value's own `…` stays a character.
    readonly property int at: pieces.text === pieces.whole ? -1 : WordFace.cutPoint(pieces.whole, pieces.text)
    /// A cut value holding a letter written right to left, laid out whole (`Bidi.turnedLine`), on the line the whole
    /// value stands on; null for any other.
    readonly property var turned: pieces.at >= 0 && Bidi.rightToLeft.test(pieces.whole)
        ? Bidi.turnedLine(pieces.font, pieces.text, pieces.at, Bidi.leftToRight(pieces.whole)) : null

    implicitWidth: pieces.turned !== null ? pieces.turned.width
                 : pieces.at < 0 ? headLabel.implicitWidth
                 : headLabel.implicitWidth + mark.implicitWidth + tailLabel.implicitWidth
    implicitHeight: baseRuler.implicitHeight
    baselineOffset: pieces.wordBase

    // The pieces' line: a cut that left no head has no line of its own to stand the mark on — an empty label has no
    // baseline, and the mark would stand above the ground.
    PlainTextLabel {
        id: baseRuler
        visible: false
        height: pieces.height
        verticalAlignment: Text.AlignVCenter
        text: "x"
        font: pieces.font
    }
    Rectangle {
        y: Theme.borderWidth
        width: pieces.width
        height: pieces.height - 2 * Theme.borderWidth
        color: pieces.ground
    }
    // What stands left of the cut mark, and what stands right of it: the head and the tail, or the two sides of the
    // whole line's `…`.
    PlainTextLabel {
        id: headLabel
        y: pieces.wordBase - headLabel.baselineOffset
        width: pieces.turned !== null ? pieces.turned.left : headLabel.implicitWidth
        clip: pieces.turned !== null
        horizontalAlignment: Text.AlignLeft
        text: pieces.turned !== null ? pieces.turned.text
            : pieces.at < 0 ? pieces.text : pieces.text.substring(0, pieces.at)
        color: pieces.color
        font: pieces.font
    }
    CutMark {
        id: mark
        visible: pieces.at >= 0
        x: headLabel.width
        y: pieces.wordBase - mark.baselineOffset
        origin: pieces.origin
        font: pieces.font
        color: pieces.color
    }
    PlainTextLabel {
        id: tailLabel
        visible: tailLabel.width >= 0.5
        x: mark.x + mark.implicitWidth
        y: pieces.wordBase - tailLabel.baselineOffset
        width: pieces.turned !== null ? pieces.turned.width - pieces.turned.right : tailLabel.implicitWidth
        clip: pieces.turned !== null
        horizontalAlignment: pieces.turned !== null ? Text.AlignRight : Text.AlignLeft
        text: pieces.turned !== null ? pieces.turned.text
            : pieces.at < 0 ? "" : pieces.text.substring(pieces.at + 1)
        color: pieces.color
        font: pieces.font
    }
}
