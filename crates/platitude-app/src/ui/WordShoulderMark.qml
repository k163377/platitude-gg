import QtQuick
import platitude.ui
import platitude.ui.face

// The `!` on the right shoulder of a word (デザイン規約 §git 用語のコード表記「`!` の席」, §アイコンの席 の右肩 — the
// word's; a mark's shoulder is `ShoulderBadge`'s): a button's whose last go failed, a menu row's or a stopped
// operation's whose presses dropped under the hand, a working tree file's whose line endings change, a settings
// category's holding unsaved work. Past the word's end, its ink half a gap over the top of the word's code ground; a
// button's word with no chip takes the top of the ground it would stand on (`WordFace.codeGroundTop`), so a row of
// buttons stands every `!` at one height, and a word with no chip in a row of words — a list's, a menu's, a stopped
// operation's — stands the mark's box on its line's top (`lineTop`). Pulled back to half a gap inside the frame
// wherever it would reach nearer: the frame wins over both. Over a chip the air the ground keeps past the word's end
// stands between word and mark; words with no chip take the mark half a gap into their trailing bearing, the air a
// chip's ground stands in. In an `iconSm` box, and it takes no seat: nothing beside the word moves.
NavIcon {
    id: alert

    /// Where the word's advance ends and where its baseline runs, in the coordinates of the item this stands in. The
    /// word's pixel size is `size`, as a mark set beside words is given it.
    required property real wordEnd
    required property real wordBaseline
    /// The word wears no chip.
    property bool bare: false
    /// The inner edges of the frame the word stands in — its top line's foot and its right line's left — in the same
    /// coordinates, as the holder's own frame draws them; none where nothing frames the word. The ink keeps half a gap
    /// inside both.
    property real frameTop: Number.NEGATIVE_INFINITY
    property real frameRight: Number.POSITIVE_INFINITY
    /// Where the line box of a word with no chip in a row of words starts, in the same coordinates: given, the mark's
    /// box stands on it rather than over the ground the word would stand on.
    property real lineTop: NaN

    kind: "bang"
    width: Theme.iconSm
    height: Theme.iconSm
    x: Math.min(alert.wordEnd - (alert.bare ? Theme.spaceXs / 2 : 0) + alert.inkRight,
                alert.frameRight - Theme.spaceXs / 2) - alert.inkRight
    y: Math.max(isNaN(alert.lineTop)
                ? WordFace.codeGroundTop(alert.wordBaseline, alert.size) - Theme.spaceXs / 2 - alert.inkTop
                : alert.lineTop,
                alert.frameTop + Theme.spaceXs / 2 - alert.inkTop)
}
