import QtQuick
import platitude.ui
import platitude.ui.face

// The `!` on the right shoulder of a button's word — a toolbar button's, an answer pill's — whose last go failed or
// whose presses dropped under the hand (デザイン規約 §git 用語のコード表記「`!` の席」, §アイコンの席 の右肩 — the word's;
// a mark's shoulder is `ShoulderBadge`'s): past the word's end, its ink half a gap over the top of the word's code
// ground — over words with no chip, the top of the ground they would stand on (`WordFace.codeGroundTop`), so a row of
// buttons stands every `!` at one height — and pulled back to half a gap inside the frame wherever it would reach
// nearer: the frame wins over the ground. Over a chip the air the ground keeps past the word's end stands between word
// and mark; words with no chip take the mark half a gap into their trailing bearing, the air a chip's ground stands in.
// In an `iconSm` box, and it takes no seat: nothing beside the word moves.
NavIcon {
    id: alert

    /// Where the word's advance ends and where its baseline runs, in the coordinates of the item this stands in, and
    /// the word's pixel size.
    required property real wordEnd
    required property real wordBaseline
    property real size: Theme.fontMd
    /// The word wears no chip.
    property bool bare: false
    /// The inner edges of the frame the word stands in — its top line's foot and its right line's left — in the same
    /// coordinates, as the holder's own frame draws them; none where nothing frames the word. The ink keeps half a gap
    /// inside both.
    property real frameTop: Number.NEGATIVE_INFINITY
    property real frameRight: Number.POSITIVE_INFINITY

    kind: "bang"
    width: Theme.iconSm
    height: Theme.iconSm
    x: Math.min(alert.wordEnd - (alert.bare ? Theme.spaceXs / 2 : 0) + alert.inkRight,
                alert.frameRight - Theme.spaceXs / 2) - alert.inkRight
    y: Math.max(WordFace.codeGroundTop(alert.wordBaseline, alert.size) - Theme.spaceXs / 2,
                alert.frameTop + Theme.spaceXs / 2) - alert.inkTop
}
