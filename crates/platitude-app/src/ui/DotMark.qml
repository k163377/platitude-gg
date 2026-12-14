import QtQuick
import platitude.ui
import platitude.ui.face

/// The separator between two short facts on one line, drawn: `·` is East Asian Ambiguous, so the CJK families this app
/// names hold it in a full-width cell whose leftover the row cannot control. Drawn in the character's place, its seat
/// is its ink and the row's spacing the gaps either side (デザイン規約 §アイコンの席 の字の代替).
Item {
    id: mark
    property color tint: Theme.textMuted
    /// The pixel size of the words the dot stands between, and their baseline in this item's y: given, the dot stands
    /// on the face's own `+`'s middle, as the sign it is drawn in place of would (デザイン規約 §アイコンの席 の字の代替,
    /// `WordFace.signMiddle`).
    property real size: 0
    property real wordBase: NaN
    /// Where the dot's middle stands, in this item's y: on the words' `+`'s middle where they are given, the box's
    /// middle otherwise.
    readonly property real middle: mark.size > 0 && !isNaN(mark.wordBase)
                                   ? mark.wordBase - WordFace.signMiddle(mark.size) : mark.height / 2
    implicitWidth: dot.width
    implicitHeight: Theme.iconXs
    Rectangle {
        id: dot
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.round(mark.middle - dot.height / 2)
        width: WordFace.cutDotSize
        height: dot.width
        radius: dot.width / 2
        color: mark.tint
    }
}
