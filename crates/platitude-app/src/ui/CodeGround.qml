import QtQuick
import platitude.ui
import platitude.ui.face

// The ground git's spelling stands on — a command's, a name's (デザイン規約 §git 用語のコード表記): faint, rounded, from a
// quarter of a gap over the tallest ink a name can hold to its foot's air under the deepest
// (`WordFace.codeGroundReachAt`: measured off the face and the faces it falls back to on this machine, as drawn at its
// step) — not its line box, which the code face makes different on every OS, nor the ink of the name it is under:
// grounds of one size stand alike whatever they hold.
//
// **The one ground, and every decision of its shape**: `ActionButtonLabel` / `CodeChip` / `AppMenuItem` /
// `OpExitRow`'s command grounds and `CardText` / `AppMenuItem` / `NameRun`'s name grounds. A caller says what it drew —
// where the word's advance starts and ends on the line (`wordStart` / `wordEnd`), the head of the mark's seat a name
// stands behind (`seatStart`), the name's last glyph and its face, the cut mark a name cut at its end ends on, whether
// the name goes on to the next line, its baseline, size and use — and the ground works out where it starts and ends,
// how tall it is and where it stands. No caller adds an overhang, a foot or a pixel of its own: a `CodeGround` is
// given no `x`, `width`, `y`, `height` or anchors anywhere but here (`cargo xtask structure`, `structure::placements`),
// and what stands beside the word reads how far the ground hangs past it (`hangBefore` / `hangAfter`). It draws and
// nothing more: the holder's `implicitHeight` stays its word's, so nothing around it moves.
//
// Along the line: a word with no mark — a command, a name drawn apart with nothing in front — hangs its ground half a
// gap off both ends of its advance, eating into the air around it and never moving it: its head lines up with the
// other rows' words, and the next word stays an ordinary word space away. Never a whole gap: on a row behind a hold
// mark the ground would reach the mark, and mark and word would read as one run of ink. A name behind its mark
// starts at the head of the mark's seat, with no overhang (user decision — ask before changing): the seat is one letter
// of the run and holds the mark's air, and ground air laid over it widens the chip's left inside, the more the thinner
// the mark. Measured from the seat, not the mark's ink, so a chip's outer edge lines up whatever mark it carries — row
// heads row by row, a column's chips down the column: the mark stands midway between the seat's head and the name's
// first ink (`NavIcon.nameAir`), so ground-to-mark equals mark-to-name; from the ink, each mark's leftover seat would
// move the start. It ends half a gap past the ink of the name's last glyph (user decision) — from the advance it would
// change with every last letter; from the ink it never passes half a gap beyond the advance, as a command's chip, and
// never reaches the next word —, or past the cut mark's last dot where the name was cut at its end. A piece of a name a
// wrap ends stops half a gap past its last glyph's advance, and the piece on the next line starts half a gap before
// its first: the wrap is the name going on, not ending. Not rounded: a ground drawn to a whole pixel moves each end by
// up to half a pixel, a different amount name by name.
//
// `wordBaseline`, `wordStart` and `wordEnd` are `required`, so a caller that forgets one fails to load.
Rectangle {
    id: ground

    /// The pixel size of the word it is under.
    property real size: Theme.fontMd
    /// That word's baseline, in the coordinates of the item this stands in.
    required property real wordBaseline
    /// Where the word as drawn on this line starts and ends its advance — its first glyph's head and its last glyph's
    /// end, in the coordinates of the item this stands in.
    required property real wordStart
    required property real wordEnd
    /// Where the seat of the mark the name stands behind starts (`MarkSeat`), on the line that opens the name; NaN for
    /// a word with no mark, and on the lines a wrapped name goes on to.
    property real seatStart: NaN
    /// The name stands behind its kind's mark, so it ends at its ink: on the seat's line, and on the last line of a
    /// name that wrapped (`CardText`).
    property bool marked: !isNaN(ground.seatStart)
    /// The name as drawn, and metrics in its font (a `FontMetrics`): its last glyph's ink is where a marked name ends.
    property string name: ""
    property var face: null
    /// Where the cut mark is set, for a name cut at its end (`CutMark`): the x of the room it is drawn in, and the
    /// ruler it is set by (`CutMark.ruler`). NaN for a name drawn to its last letter.
    property real cutMarkAt: NaN
    property var cutRuler: null
    /// The name goes on to the next line after this piece (`CardText`'s wrapped names).
    property bool goesOn: false
    /// In a text that can take several lines (`CardText`), the highest and the lowest the ground may reach on its
    /// line, in the coordinates of the item this stands in: half a gap short of halfway to the lines over and under
    /// it (`CardText.bandAt`), so a ground stands half a gap off one on the next line however the two lines differ.
    /// NaN for a word on a line of its own.
    property real bandTop: NaN
    property real bandBottom: NaN
    /// In a text, the top and the foot of the ink of the names on the ground's line: what the band never cuts. Where
    /// the code face sets its lines closer than a name's ink and half a gap (Cascadia Mono, 1.17 em: the lines of a
    /// name alone 14px apart at 12px), a ground keeps its name's ink and stands closer to the next — the one place a
    /// ground follows its name's letters. NaN for none: the band alone.
    property real inkTop: NaN
    property real inkBottom: NaN
    /// What the word is to the line it stands on, which is all that sets how far the ground reaches under its baseline
    /// out of a text — never the name's letters: a ground that moved with the descenders of the name over it would
    /// move whenever the name changed. Its shapes, one per use (`footAir`):
    ///   - `"inline"` — a word among words: a menu row's, a sentence's, a card line's, a stopped operation's way out
    ///   - `"button"` — a button's word: a label's own word, the chips of its phrase, the stash band's, an answer
    ///     pill's
    ///   - `"alone"` — a name on a line of its own: `NameRun`'s — a tab's, a band's, a pane's heading, the uncommitted
    ///     row's
    property string use: "inline"
    /// How far the ground reaches under the deepest ink it holds (`WordFace.codeGroundFoot`): half a gap under a word
    /// among words; a quarter of a gap under a button's word and a name alone. Most of a word's letters stand on the
    /// baseline, so under a word standing by itself — a button's, big in its frame; a name on its own line — a foot as
    /// deep as a word's among words leaves the ground empty under it (`fetch`, the diff band's `notes.txt` at
    /// `fontLg`), and the air under a descender looks wider than the same air over an ascender (`push`). Never none:
    /// a foot taken off the step stood a 12px `fly/jog`'s descenders on the ground's edge.
    readonly property real footAir: ground.use === "inline" ? Theme.spaceXs / 2 : Theme.spaceXs / 4

    /// The ground ends half a gap past the word's advance: anywhere but behind a mark, and on the lines of a wrapped
    /// name but its last.
    readonly property bool endsAtAdvance: !ground.marked || ground.goesOn
    /// Where the ground ends along the line: half a gap past the name's last ink, or past the cut mark's last dot,
    /// where it stands behind a mark and ends here; half a gap past the advance anywhere else. The mark's dots only
    /// where both its place and its ruler are handed: a holder that builds its mark while the word gives way hands
    /// the two one at a time as it comes and goes (`CodeChip`).
    readonly property real reach: ground.endsAtAdvance ? ground.wordEnd + Theme.spaceXs / 2
                                  : !isNaN(ground.cutMarkAt) && ground.cutRuler !== null
                                  ? WordFace.cutMarkEnd(ground.cutMarkAt, ground.cutRuler) + Theme.spaceXs / 2
                                  : WordFace.inkEnd(ground.face, ground.name, ground.wordEnd) + Theme.spaceXs / 2

    /// How far the ground reaches before the word's advance starts and past where it ends: the air a neighbour counts
    /// as the ground's own (デザイン規約 §余白「印が自分で持っている余白は、隣の詰めに数える」) — a hold mark's seat
    /// before a button's word (`ActionButtonLabel.hangBefore`, `CodeChip.hangBefore`), a button's split of its frame
    /// (`ActionButton.tailInk`). Behind a mark, the ground starts at the seat's head, so before the word it covers the
    /// seat. The half gap is said as itself wherever it is one: as a difference of the ends it can come out a rounding
    /// off (where they straddle a power of two), and the button halves and floors it.
    readonly property real hangBefore: !isNaN(ground.seatStart) ? ground.wordStart - ground.seatStart
                                                                : Theme.spaceXs / 2
    readonly property real hangAfter: ground.endsAtAdvance ? Theme.spaceXs / 2 : ground.reach - ground.wordEnd

    x: !isNaN(ground.seatStart) ? ground.seatStart : ground.wordStart - Theme.spaceXs / 2
    width: ground.reach - ground.x
    // Off the ink a name can hold, not the word's line box: a family leaves more room over its ascenders than under
    // its descenders, by an amount of its own (Cascadia Mono and Noto Sans Mono CJK JP: descent about the descenders'
    // depth, ascent past the letters), and a ground in the middle of the box has a `y` reach its foot or hang out of
    // it. A ground short at its foot (`footAir`) keeps the top a whole one has (`WordFace.codeGroundTop`). To a whole
    // pixel of the item it stands in.
    y: isNaN(ground.bandTop) ? WordFace.codeGroundTop(ground.wordBaseline, ground.size)
                             : Math.min(Math.max(WordFace.codeGroundTop(ground.wordBaseline, ground.size),
                                                 Math.ceil(ground.bandTop)),
                                        isNaN(ground.inkTop) ? Infinity : Math.floor(ground.inkTop))
    // In a text, cut to its line's band (`bandTop`, whole pixels inside it): Yu Gothic UI sets its lines 1.33 em
    // apart, and a whole ground would join two lines' grounds (0–1px apart). Headless never loads Yu Gothic UI (it
    // does not pick up a `.ttc`), so a real Windows line pitch is not in a headless picture.
    height: isNaN(ground.bandTop)
            ? WordFace.codeGroundFoot(ground.wordBaseline, ground.size, ground.footAir) - ground.y
            : Math.max(Math.min(WordFace.codeGroundFoot(ground.wordBaseline, ground.size, Theme.spaceXs / 2),
                                Math.floor(ground.bandBottom)),
                       isNaN(ground.inkBottom) ? -Infinity : Math.ceil(ground.inkBottom)) - ground.y
    radius: Theme.radiusSm
    color: Theme.bgHover
}
