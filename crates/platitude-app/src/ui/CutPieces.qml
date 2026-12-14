import QtQuick
import platitude.ui
import platitude.ui.face

// A value cut by an elide or `WordFace.cutToFit`, drawn in pieces: the head and the tail in the words' own font, the
// cut mark between them (`CutMark`), every piece on one baseline (`wordBase`) — each piece centred on its own line
// box stood a head of Japanese a pixel over its Latin tail —, each closed up to the last: the leftover of the room
// after them, not in the cut (a lone field or a chip: no column edge to line up, unlike `CutName`). `text` is the value
// as cut, holding the cut's `…` (`WordFace.cutPoint`), so a caller and a run read the cut as a string; a value cut
// nowhere is drawn whole. A value holding a letter written right to left (`WordFace.rightToLeft`) is laid out whole,
// as the elide spelled it: pieces laid side by side left to right put a run of Arabic or Hebrew cut in two in the
// wrong order, where the field sets the whole of it, the `…` inside the run, in the order Unicode's bidirectional
// algorithm gives. Its cut mark stands in the face's `…`'s place there, the value drawn on either side of it
// (`turnedGap`): no cut mark is the face's (`CutMark`).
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
    /// Where the cut's `…` stands in `text`; -1 where nothing was cut — a value's own `…` stays a character — and
    /// where the value holds a letter written right to left, laid out whole (`turnedAt`).
    readonly property int at: pieces.text === pieces.whole || pieces.turns
                              ? -1 : WordFace.cutPoint(pieces.whole, pieces.text)
    /// The value holds a letter written right to left somewhere (`WordFace.rightToLeft`, tried at every place).
    readonly property bool turns: {
        for (let i = 0; i < pieces.text.length; i++) {
            if (WordFace.rightToLeft.test(pieces.text.charAt(i)))
                return true
        }
        return false
    }
    /// Where the cut's `…` stands in such a value (`turns`); -1 where nothing was cut.
    readonly property int turnedAt: pieces.turns && pieces.text !== pieces.whole
                                    ? WordFace.cutPoint(pieces.whole, pieces.text) : -1
    /// That `…`'s box on the line, `{ left, right }`, as the whole value is laid out (`turned`); null for none.
    readonly property var turnedGap: turned.item !== null ? turned.item.gap : null

    implicitWidth: pieces.at < 0 ? headLabel.implicitWidth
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
    PlainTextLabel {
        id: headLabel
        visible: pieces.turnedGap === null
        y: pieces.wordBase - headLabel.baselineOffset
        text: pieces.at < 0 ? pieces.text : pieces.text.substring(0, pieces.at)
        color: pieces.color
        font: pieces.font
    }
    CutMark {
        id: mark
        visible: pieces.at >= 0 || pieces.turnedGap !== null
        x: pieces.turnedGap !== null ? pieces.turnedGap.left : headLabel.implicitWidth
        y: pieces.wordBase - mark.baselineOffset
        font: pieces.font
        color: pieces.color
    }
    PlainTextLabel {
        id: tailLabel
        visible: pieces.at >= 0 && pieces.at < pieces.text.length - 1
        x: mark.x + mark.implicitWidth
        y: pieces.wordBase - tailLabel.baselineOffset
        text: pieces.at < 0 ? "" : pieces.text.substring(pieces.at + 1)
        color: pieces.color
        font: pieces.font
    }
    // A cut value read right to left: laid out whole twice, each copy shown on one side of the face's `…` and the
    // cut mark between them. Where the field answers the positions before and after the `…` is that glyph's box,
    // whichever way the run it stands in reads. Built only for such a cut: a chip stands on every plan row.
    Loader {
        id: turned
        active: pieces.turnedAt >= 0
        sourceComponent: Item {
            readonly property var gap: {
                if (ruler.text === "" || ruler.contentWidth <= 0)
                    return null
                const before = ruler.positionToRectangle(pieces.turnedAt).x
                const after = ruler.positionToRectangle(pieces.turnedAt + 1).x
                return { left: Math.min(before, after), right: Math.max(before, after) }
            }
            TextInput {
                id: ruler
                visible: false
                readOnly: true
                text: pieces.text
                font: pieces.font
            }
            Repeater {
                model: parent.gap !== null ? 2 : 0
                // A side of the `…`, clipped to it: tall past the line, so the clip cuts only across it.
                Item {
                    required property int index
                    readonly property real edge: index === 0 ? 0 : parent.gap.right
                    x: edge
                    y: -pieces.height
                    width: index === 0 ? parent.gap.left : Math.max(0, headLabel.implicitWidth - edge)
                    height: 3 * pieces.height
                    clip: true
                    PlainTextLabel {
                        x: -parent.edge
                        y: pieces.height + pieces.wordBase - baselineOffset
                        text: pieces.text
                        color: pieces.color
                        font: pieces.font
                    }
                }
            }
        }
    }
}
