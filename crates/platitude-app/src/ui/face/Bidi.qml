pragma Singleton

import QtQuick

// Letters written right to left — Hebrew, Arabic — in a window read from the left: which way a line of them is set, and
// how a value holding one is laid out where it is cut or stands among other words. Qt sets a text by Unicode's
// bidirectional algorithm (UAX #9): a run of such letters stands turned round wherever it falls, a sign, a space or a
// figure beside it going with it or not by what stands either side. So where a letter is drawn is never worked out from
// its place in the text: what a part needs is asked of the layout, and what would join two runs is parted by a
// direction mark the line draws nothing for.
QtObject {
    id: bidi

    /// A letter written right to left — Hebrew, Arabic and the scripts after them, their presentation forms, the
    /// historic ones past the first plane (by their first code unit), and the direction mark that stands for one: what
    /// turns a run round on the line. Tried on a character (`WordFace.drawnLast`, `sideOf`) or a whole name, for one
    /// anywhere in it.
    readonly property var rightToLeft: /[\u0590-\u08ff\u200f\ufb1d-\ufdff\ufe70-\ufeff\ud802\ud803\ud83a\ud83b]/
    /// Of those, the letters that join across a word (Arabic and the scripts after it): figures after one follow rules
    /// of their own (Unicode's W2), and a word of them cut keeps its letters' forms (`joinedPart`).
    readonly property var arabic: /[\u0600-\u07bf\u0860-\u08ff\ufb50-\ufdff\ufe70-\ufeff]/
    /// A space, a sign or a picture, which takes the side of the letters round it (`WordFace.drawnLast`, `sideOf`).
    readonly property var neutral: new RegExp("^[\\s\\u00a0-\\u00a9\\u00ab-\\u00b4\\u00b6-\\u00b9\\u00bb-\\u00bf"
                                              + "!-\\/:-@\\u005b-\\u0060\\u007b-~\\u2000-\\u200d\\u2010-\\u206f"
                                              + "\\u2190-\\u2bff\\u3000-\\u3004\\u3008-\\u3020\\ud83c-\\ud83e]")
    /// Unicode's direction marks, no ink and no width of their own: a letter written left to right, one written right
    /// to left, and an Arabic one.
    readonly property string markOn: "\u200e"
    readonly property string markBack: "\u200f"
    readonly property string markArabic: "\u061c"
    /// The mark that stands for the character `c`'s own direction, as Unicode's bidirectional rules read it; empty for
    /// one that takes the side of the letters round it — a sign, a space, a picture, a figure.
    function sideOf(c) {
        return bidi.arabic.test(c) ? bidi.markArabic : bidi.rightToLeft.test(c) ? bidi.markBack
             : bidi.neutral.test(c) || /[0-9]/.test(c) ? "" : bidi.markOn
    }
    /// Whether a line holding `text` alone is set left to right: as its first letter is written (Unicode's rule P2,
    /// which Qt keeps for a text given no direction), left to right where it has none.
    function leftToRight(text) {
        for (const c of text) {
            const side = bidi.sideOf(c)
            if (side !== "")
                return side === bidi.markOn
        }
        return true
    }
    /// The same for the lines a `TextEdit` sets `text` in, every paragraph of it alike: that field looks for the first
    /// letter a code unit at a time, and takes a character past the first plane — a picture — for one written left to
    /// right (`QQuickTextEditPrivate::textDirection`), where a label passes over it.
    function fieldLeftToRight(text) {
        const first = Array.from(text).find(c => c.length > 1 || bidi.sideOf(c) !== "")
        return first === undefined || first.length > 1 || bidi.sideOf(first) === bidi.markOn
    }
    /// Whether the line `text` of a text set left to right or not (`onward`) ends at its right edge: where all its
    /// letters are written one way, as they are, whatever the text it stands in; as the text where both ways meet on
    /// it, or it has no letter.
    function endsRight(text, onward) {
        const sides = Array.from(text).map(c => bidi.sideOf(c)).filter(side => side !== "")
        const some = sides.some(side => side === bidi.markOn)
        const every = sides.every(side => side === bidi.markOn)
        return some === every ? some : onward
    }
    /// The zero width joiner set beside a letter read alone off a word written right to left (`drawnLast`,
    /// `drawnFirst`), on the side its word goes on: the face draws the letter in the form it takes inside the word, as
    /// Arabic letters join, and nothing of its own. A word read whole is no stand-in for the letter at its end:
    /// measured whole, a word written right to left holds its first letter's air at its left, where its last letter is
    /// drawn (on Cascadia Mono at 14px, `تطوير` and `ت` alike).
    readonly property string joiner: "\u200d"
    /// The characters of `whole` from `from` to `to` in the forms they take inside it: a zero width joiner at an end
    /// where an Arabic word goes on past it.
    function joinedPart(whole, from, to) {
        const joins = at => at > 0 && at < whole.length && bidi.arabic.test(whole.charAt(at - 1))
                            && bidi.arabic.test(whole.charAt(at))
        return (joins(from) ? bidi.joiner : "") + whole.substring(from, to) + (joins(to) ? bidi.joiner : "")
    }
    /// The direction mark set either side of the `…` at `at` in `text`, a cut value on a line set left to right or not
    /// (`onward`): the direction the `…` takes there — the letters' either side where they are of one (a figure after
    /// the cut takes the side of the letter before it), else the line's (Unicode's N1, N2, W7). It changes nothing in
    /// the order the line draws; with it on both sides the `…` is a run of its own direction, whose box the layout
    /// answers at its two positions. Without it a figure beside the `…` answers its own edge, past the figures.
    function cutSide(text, at, onward) {
        const line = onward ? bidi.markOn : bidi.markBack
        const before = Array.from(text.substring(0, at)).reduce((side, c) => bidi.sideOf(c) || side, "") || line
        const next = Array.from(text.substring(at + 1)).find(c => bidi.sideOf(c) !== "" || /[0-9]/.test(c))
        const after = next === undefined ? line : bidi.sideOf(next) || before
        return (before === bidi.markOn) === (after === bidi.markOn) ? before : line
    }
    /// A value holding a letter written right to left, as a part lays it out in `font`: `{ text, rim, at, onward, left,
    /// right, width }` — `text` sets it whole between two marks of its line's direction (`onward`), `rim` characters at
    /// either end, which keep that direction whatever letter the cut left first and part the value from words round
    /// it. Where it is cut, its `…`, at `cut` in the value handed in (-1 for a whole one), stands between two marks of
    /// its own (`cutSide`): `at` is its place in `text`, `left` and `right` its box on the line `width` wide. What is
    /// drawn is that text on either side of the box, the cut mark in it (`CutPieces`, `CutName`): two pieces laid side
    /// by side would put the halves of a run cut in two in the wrong order. Answered by methods of the one ruler alone
    /// (`TurnedRuler`), so a binding calling it follows `font` and the text it hands in and nothing another part's call
    /// writes.
    function turnedLine(font, text, cut, onward) {
        const line = onward ? bidi.markOn : bidi.markBack
        const side = cut >= 0 ? bidi.cutSide(text, cut, onward) : ""
        const spelled = cut < 0 ? line + text + line
            : line + text.substring(0, cut) + side + WordFace.cutGlyph + side + text.substring(cut + 1) + line
        const at = cut < 0 ? -1 : line.length + cut + side.length
        TurnedRuler.font = font
        TurnedRuler.text = spelled
        const x = k => TurnedRuler.positionToRectangle(k).x
        const start = Math.min(x(0), x(spelled.length))
        const width = Math.max(x(0), x(spelled.length)) - start
        return { text: spelled, rim: line.length, at: at, onward: onward,
                 left: cut < 0 ? width : Math.min(x(at), x(at + 1)) - start,
                 right: cut < 0 ? width : Math.max(x(at), x(at + 1)) - start, width: width }
    }
    /// A line holding `text` alone in `font`, set left to right or not (`onward`), hidden at the edge it ends at as
    /// far as what is left of it fits `room`: the record `turnedLine` answers, its box (`left`, `right`) what is
    /// hidden, to the line's right edge for one read from the left, from its left edge for one read from the right. A
    /// browser's own cut (CSS, `text-overflow`): the letters that stay are the ones next to the edge the line starts
    /// at, whichever way each is written, so the cut mark stands where what is missing would. Characters dropped off
    /// the end of the text instead leave the head of a word written against the line beside the mark, and the missing
    /// rest of that word on its other side. Cut between two characters (`bounds`, the starts `Clusters` answers), never
    /// between two drawn as one letter, nor with a space beside the mark.
    function hiddenEnd(font, text, bounds, room, onward) {
        const line = onward ? bidi.markOn : bidi.markBack
        const spelled = line + text + line
        TurnedRuler.font = font
        TurnedRuler.text = spelled
        const x = k => TurnedRuler.positionToRectangle(k).x
        const start = Math.min(x(0), x(spelled.length))
        const width = Math.max(x(0), x(spelled.length)) - start
        // How far from the edge the line starts at a character can end, the farthest first. The end of figures inside a
        // run written right to left is the place of no character (`QTextLine::cursorToX`): a cut there falls one short.
        const reach = bounds.filter(k => !bidi.ligature.test(text.substr(k - 1, 2)))
            .map(k => onward ? x(line.length + k) - start : start + width - x(line.length + k))
            .filter(at => at > 0 && at <= room).sort((a, b) => b - a)
        // What is drawn up to there, asked of the line as it is drawn: beside figures inside a run written right to
        // left, a space's two places answer the figures' edges, not its own.
        const drawnAt = at => spelled.charAt(TurnedRuler.positionAt(start + (onward ? at - 0.5 : width - at + 0.5), 0,
                                                                    TextInput.CursorOnCharacter))
        const kept = reach.find(at => !/\s/.test(drawnAt(at))) ?? 0
        return { text: spelled, rim: line.length, at: -1, onward: onward, left: onward ? kept : 0,
                 right: onward ? width : width - kept, width: width }
    }
    /// The two Arabic letters that are always written as one: a lam and the alef after it.
    readonly property var ligature: /^\u0644[\u0622\u0623\u0625\u0627]$/
}
