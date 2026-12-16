pragma Singleton

import QtQuick
import platitude.ui

// The lines of the window's face that a mark set beside words is drawn to (デザイン規約 §アイコンの席): the capitals'
// height, which every set mark is drawn to, and the face's own `+` — where a sign stands and the room it takes. Read
// off the face at run time, so each OS's face answers for itself; in shares of the pixel size, measured large, where
// hinting does not round them. And the cut: where an elide put its `…`, the drawn cut mark's dots and the grounds that
// end on it (`CutMark`).
QtObject {
    id: face

    /// The face's `H`, large.
    readonly property TextMetrics capitalInk: TextMetrics {
        font.family: Theme.uiFamily
        font.pixelSize: 1000
        text: "H"
    }
    /// The capitals' height: an `H`'s ink. Not the face's own table (`capitalHeight`): Yu Gothic UI's sets the capitals
    /// a tenth taller than the `H` it draws (0.772 of an em against 0.700); Noto Sans JP's and its `H` agree.
    readonly property real capital: face.capitalInk.tightBoundingRect.height / 1000
    /// The face's `+`, measured by a `TextMetrics`: its answers are properties, which the bindings below follow when
    /// the face changes — a `FontMetrics` method answers once (rules/app-ui.md「メソッドはバインディングが依存を取らない」).
    readonly property TextMetrics plusInk: TextMetrics {
        font.family: Theme.uiFamily
        font.pixelSize: 1000
        text: "+"
    }
    /// The face's `+`: `y` its top above the baseline (negative), `width` and `height` its ink. Qt's tight box never
    /// ends above the baseline (`QFontEngine::tightBoundingBox` starts its bottom at 0, every engine and OS), so a
    /// glyph standing clear of it — the plus — comes back with its foot at the baseline: the top and width are the
    /// face's, and the plus is taken as tall as it is wide (`tst_setmark.qml`).
    readonly property var plus: {
        const rect = face.share(face.plusInk.tightBoundingRect)
        return { y: rect.y, width: rect.width, height: rect.width }
    }
    /// The air the face's `+` holds either side of its ink: a sign's room in a run of words.
    readonly property real signSide: (face.plusInk.advanceWidth / 1000 - face.plus.width) / 2
    /// The code face large, in the two weights a name is set in, for where a glyph's ink ends and starts (`inkEnd`,
    /// `nameAir`) and how far a name's reaches over and under its baseline (`codeInkReach`): a glyph's box comes back
    /// rounded out to whole pixels where the face is FreeType's (offscreen, and Linux — `QFontEngineFT::boundingBox`
    /// takes FLOOR / CEIL: a `t` inked over 0.48..7.22 answers 0..8), up to a pixel past the ink at a name's size;
    /// here the rounding is a thousandth. A real Windows window's DirectWrite answers the design box. Offscreen also
    /// draws a ground's ends rounded out to whole pixels (`QSGSoftwareInternalRectangleNode::setRect`,
    /// `toAlignedRect`) where a real window antialiases the fraction, so a verify-ui / qmltest picture shows up to a
    /// pixel more air at either end: tests read a ground's ends off the item's geometry and the ink off the picture
    /// (`inked.js` in the QML tests).
    readonly property FontMetrics codeLarge: FontMetrics {
        font.family: Theme.monoFamily
        font.pixelSize: 1000
    }
    readonly property FontMetrics codeLargeStrong: FontMetrics {
        font.family: Theme.monoFamily
        font.pixelSize: 1000
        font.weight: Theme.fontWeightStrong
    }
    /// What a name's ink is measured on (`codeInkReach`): the code face's letters and digits and the `/` that cuts a
    /// name; the Japanese a name holds — kana, kanji with the tallest and the deepest strokes, one from past the basic
    /// plane — and Hangul and an emoji, each in whatever face the code face falls back to for it on this machine
    /// (Windows' Cascadia Mono has no Japanese; Ubuntu's Noto Sans Mono CJK JP has no emoji). `f`, `j` and `/` the
    /// tallest of the letters and `y`, `g` and `j` the deepest, by face; a kanji or a Hangul syllable stands taller
    /// than any of them. Not the marks over a capital (`É`) or the scripts set over and under their letters (Thai,
    /// Devanagari): a ground standing over all of them would stand well over every other name.
    readonly property string codeProbe: "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789/"
                                        + "\u3042\u30A2\u306E\u65E5\u672C\u8A9E\u4E8B\u9B31\u845B\u5B50"
                                        + "\u{2000B}\uD55C\u{1F680}"
    /// How far that ink reaches over the baseline and under it, as `{ over, under }` in shares of the pixel size: over
    /// both weights a name is set in, so a strong name's ground stands where a plain one's does. Measured large, as
    /// the face is drawn unhinted: measured at a name's size, a rasteriser that answers a glyph's box rounded out to
    /// whole pixels (FreeType's, offscreen and on Ubuntu) stands a 12px ground a pixel high, and the short foot under
    /// its `g`. Each character alone — Qt joins the ink of runs set in different faces wrongly
    /// (`QTextEngine::tightBoundingBox` takes the tallest run's height from the highest run's top: beside an emoji,
    /// Cascadia Mono's descenders drop out). Read once here, the metrics' heights read so it follows their faces
    /// (their methods take no dependency).
    readonly property var codeInkReach: {
        let top = 0
        let bottom = 0
        for (const metrics of [face.codeLarge, face.codeLargeStrong]) {
            if (metrics.height <= 0)
                continue
            for (const glyph of face.codeProbe) {
                const ink = metrics.tightBoundingRect(glyph)
                top = Math.min(top, ink.y)
                bottom = Math.max(bottom, ink.y + ink.height)
            }
        }
        return { over: -top / 1000, under: bottom / 1000 }
    }
    /// The capitals with marks set over them and the letter with a mark hung under — `É`, `Å`, `Ö` the tallest of
    /// Latin, `Ç` deeper than `g` in some faces (Noto Sans Mono CJK JP) — which a code ground holds over and under
    /// the rest of a name's ink (`codeGroundReach`; user decision — ask before changing): marks a name is likely to
    /// hold (`Écran`, `Åsa`, `Çağrı`).
    readonly property string groundProbe: "\u00C9\u00C5\u00D6\u00C7"
    /// How far a code ground holds ink over the baseline and under it, as `{ over, under }` in shares of the pixel
    /// size: the name's ink (`codeInkReach`) and those marks' (`groundProbe`), each character alone and over both
    /// weights, as `codeInkReach` reads its own. The same for every name set at a size, so grounds of one size stand
    /// alike whatever each holds — read off one name's letters, two names side by side stood at two heights.
    readonly property var codeGroundReach: {
        let over = face.codeInkReach.over
        let under = face.codeInkReach.under
        for (const metrics of [face.codeLarge, face.codeLargeStrong]) {
            if (metrics.height <= 0)
                continue
            for (const glyph of face.groundProbe) {
                const ink = metrics.tightBoundingRect(glyph)
                over = Math.max(over, -ink.y / 1000)
                under = Math.max(under, (ink.y + ink.height) / 1000)
            }
        }
        return { over: over, under: under }
    }
    /// The code face at each step a word is set in, in the two weights, for the ink as the rasteriser draws it there
    /// (`codeGroundReachAt`): hinting stands an edge on a whole pixel, as much as a pixel off the outline the face is
    /// measured large on, either way (FreeType — offscreen, Linux: `Ç`'s cedilla, outlined 2.8px under a 12px
    /// baseline, inked 3.7px down; Noto Sans Mono CJK JP's `Å` 0.8px over its outline at 14px, 1.3px under it at
    /// 16px). A glyph's box at its step comes back rounded out to whole pixels where the face is FreeType's
    /// (`codeLarge`), so it holds the drawn ink; a real Windows window's DirectWrite answers the design box.
    property list<FontMetrics> codeSteps: [
        FontMetrics {
            font.family: Theme.monoFamily
            font.pixelSize: Theme.fontSm
        },
        FontMetrics {
            font.family: Theme.monoFamily
            font.pixelSize: Theme.fontSm
            font.weight: Theme.fontWeightStrong
        },
        FontMetrics {
            font.family: Theme.monoFamily
            font.pixelSize: Theme.fontChip
        },
        FontMetrics {
            font.family: Theme.monoFamily
            font.pixelSize: Theme.fontChip
            font.weight: Theme.fontWeightStrong
        },
        FontMetrics {
            font.family: Theme.monoFamily
            font.pixelSize: Theme.fontMd
        },
        FontMetrics {
            font.family: Theme.monoFamily
            font.pixelSize: Theme.fontMd
            font.weight: Theme.fontWeightStrong
        },
        FontMetrics {
            font.family: Theme.monoFamily
            font.pixelSize: Theme.fontLg
        },
        FontMetrics {
            font.family: Theme.monoFamily
            font.pixelSize: Theme.fontLg
            font.weight: Theme.fontWeightStrong
        },
        FontMetrics {
            font.family: Theme.monoFamily
            font.pixelSize: Theme.fontXl
        },
        FontMetrics {
            font.family: Theme.monoFamily
            font.pixelSize: Theme.fontXl
            font.weight: Theme.fontWeightStrong
        }
    ]
    /// The ink a ground holds as drawn at each of those steps, `{ over, under }` in pixels by pixel size: the same
    /// characters as `codeGroundReach`, each alone, over both weights. Read once, the metrics' heights read so it
    /// follows their faces.
    readonly property var codeStepReach: {
        const reach = {}
        for (const metrics of face.codeSteps) {
            if (metrics.height <= 0)
                continue
            const size = metrics.font.pixelSize
            const held = reach[size] ?? { over: 0, under: 0 }
            for (const glyph of face.codeProbe + face.groundProbe) {
                const ink = metrics.tightBoundingRect(glyph)
                held.over = Math.max(held.over, -ink.y)
                held.under = Math.max(held.under, ink.y + ink.height)
            }
            reach[size] = held
        }
        return reach
    }
    /// How far a code ground holds ink over the baseline and under it at `size`, `{ over, under }` in pixels: the
    /// outline's (`codeGroundReach`), and the ink as drawn where `size` is a step a word is set in (`codeStepReach`).
    function codeGroundReachAt(size) {
        const drawn = face.codeStepReach[size]
        const over = face.codeGroundReach.over * size
        const under = face.codeGroundReach.under * size
        return drawn === undefined ? { over: over, under: under }
                                   : { over: Math.max(over, drawn.over), under: Math.max(under, drawn.under) }
    }
    /// How much closer a command's words stand than the code face sets them (デザイン規約 §git 用語のコード表記「チップ
    /// の中の語間は詰める」): a gap. A mono space is far wider than the air at a ground's ends, and `push -f`'s flag
    /// would stand off `push` as a second word on one ground. Wherever a command's words are drawn or measured — a
    /// ruler that sizes a box for one too, or the box comes out wider than the word (`ActionButtonLabel.widest`).
    readonly property real commandSpacing: -Theme.spaceXs
    /// The font a command's words are drawn and measured in: the code face at `size` and `weight`, its words closed up
    /// (`commandSpacing`).
    function commandFont(size, weight) {
        return Qt.font({ family: Theme.monoFamily, pixelSize: size, weight: weight, wordSpacing: face.commandSpacing })
    }
    /// The font a name set as code is drawn and measured in: the code face at `size` and `weight`, its spaces the
    /// face's own — a space in a path or a folder's name is one of its characters, not a gap between a command and its
    /// flag, and a name is spelled alike in a chip, a heading (`NameRun`) and a sentence (`CardText`).
    function nameFont(size, weight) {
        return Qt.font({ family: Theme.monoFamily, pixelSize: size, weight: weight })
    }
    /// Whether a word set as code has its words closed up (`commandSpacing`), by what it `spells` (`CodeChip.spells`):
    /// `"command"` — git's own words, a command with its flags, the version git printed — does, and `"name"`, a ref's,
    /// a path's, a folder's, does not. Any other value throws: read as either of the two, a misspelled one would set a
    /// path with its spaces closed up and nothing would say so, where a throw turns the run that meets it red.
    function closesUp(spells) {
        if (spells === "command")
            return true
        if (spells === "name")
            return false
        throw new Error("a code word spells \"command\" or \"name\", not \"" + spells + "\"")
    }
    /// The font for a word set as code, by what it `spells` (`closesUp`).
    function codeFont(spells, size, weight) {
        return face.closesUp(spells) ? face.commandFont(size, weight) : face.nameFont(size, weight)
    }
    /// Where a name of mark `kind` gives way when it will not fit (デザイン規約 §寸法「upstream 名(remote-tracking
    /// 名)だけは末尾で切る」): a remote's at its end, keeping its head, the remote; every other name in the middle —
    /// the tail tells two branch names apart (`feature/…-a` / `feature/…-b`). `CodeChip.cutAt`'s way by its own mark.
    function nameCutAt(kind) {
        return kind === "remote" ? "end" : "middle"
    }
    /// The same as the elide a name drawn inside rich text is cut with (`CardText`, `AppMenuItem`'s names).
    function nameElide(kind) {
        return face.elideOf(face.nameCutAt(kind))
    }
    /// The elide that takes out of a text what its `cutAt` gives up (`CutName.cutAt`, `LineText.cutAt`,
    /// `CodeChip.cutAt`): `"end"`, `"start"` or `"middle"`. Any other value throws, as `closesUp` does: a misspelled
    /// one would cut the text somewhere else and nothing would say so.
    function elideOf(cutAt) {
        if (cutAt === "end")
            return Qt.ElideRight
        if (cutAt === "start")
            return Qt.ElideLeft
        if (cutAt === "middle")
            return Qt.ElideMiddle
        throw new Error("a text is cut at its \"end\", its \"start\" or its \"middle\", not \"" + cutAt + "\"")
    }
    /// The word spacing of `codeFont`'s font, for a part that sets its font's members one by one
    /// (`LineText.wordSpacing`).
    function codeSpacing(spells) {
        return face.closesUp(spells) ? face.commandSpacing : 0
    }
    /// The window's face large in the same two weights, for where a name set in it starts its ink (`nameAir`).
    readonly property FontMetrics wordLarge: FontMetrics {
        font.family: Theme.uiFamily
        font.pixelSize: 1000
    }
    readonly property FontMetrics wordLargeStrong: FontMetrics {
        font.family: Theme.uiFamily
        font.pixelSize: 1000
        font.weight: Theme.fontWeightStrong
    }
    /// What `name` draws at its right end, set in a line written left to right: its last character (its last cluster,
    /// `Clusters`) — or, where it ends on letters written right to left (`Bidi.rightToLeft`), that run's first
    /// letter. The run reads from its first letter at its right, back over the signs, spaces and figures between its
    /// letters to the last letter written left to right (Unicode's bidirectional algorithm: a sign between the two
    /// directions takes the line's, and stands on the left-to-right side). Figures that end such a run, the signs
    /// between them included, are drawn inside it, at its left (rules W7 and N1: `origin/גרסה-2` draws `2-הסרג`), so a
    /// name ending on them ends on the run's first letter too. The letter is answered in the form it is drawn in, a
    /// zero width joiner after it where its word goes on (`Bidi.joiner`). What a name's ground ends past (`inkEnd`),
    /// asked of every marked ground: a name whose last character is neither is answered off that character.
    function drawnLast(name) {
        const low = name.length > 1 && /[\uDC00-\uDFFF]/.test(name.charAt(name.length - 1))
        const tail = name.substring(name.length - (low ? 2 : 1))
        if (tail === "" || (!Bidi.rightToLeft.test(tail) && !/[0-9]/.test(tail)))
            return Clusters.last(name)
        const chars = Array.from(name)
        let k = chars.length - 1
        while (k >= 0 && (/[0-9]/.test(chars[k]) || Bidi.neutral.test(chars[k])))
            k--
        if (k < 0 || !Bidi.rightToLeft.test(chars[k]))
            return Clusters.last(name)
        let start = chars.length - 1
        for (let i = chars.length - 1; i >= 0; i--) {
            if (Bidi.rightToLeft.test(chars[i]))
                start = i
            else if (!Bidi.neutral.test(chars[i]) && !/[0-9]/.test(chars[i]))
                break
        }
        let end = start
        while (end < chars.length && Bidi.rightToLeft.test(chars[end]))
            end++
        const word = chars.slice(start, end).join("")
        const first = Clusters.first(word)
        return first.length < word.length ? first + Bidi.joiner : first
    }
    /// What `name` draws at its left end, set in a line written left to right: its first character (its first
    /// cluster, `Clusters`) — or, where it opens on letters written right to left (`Bidi.rightToLeft`), what that run
    /// draws at its left. The run reads from its first letter over the signs, spaces and figures between its letters,
    /// to the last of its letters and figures before a letter written left to right (a sign there takes the line's
    /// side, as in `drawnLast`), and stands turned round: at its left its last letter, in the form it is drawn in — a
    /// zero width joiner ahead of it where its word comes before it (`Bidi.joiner`) —, or the figures closing it, which
    /// read left to right, their first digit leftmost (rules W7 and N1: `גרסה-2/x` draws `2-הסרג/x`). What a mark
    /// seated in front of the name stands off (`nameAir`).
    function drawnFirst(name) {
        const chars = Array.from(name)
        if (chars.length === 0 || !Bidi.rightToLeft.test(chars[0]))
            return Clusters.first(name)
        let end = 0
        for (let i = 0; i < chars.length; i++) {
            if (Bidi.rightToLeft.test(chars[i]) || /[0-9]/.test(chars[i]))
                end = i + 1
            else if (!Bidi.neutral.test(chars[i]))
                break
        }
        if (/[0-9]/.test(chars[end - 1])) {
            let k = end - 1
            while (k > 0 && /[0-9]/.test(chars[k - 1]))
                k--
            return chars[k]
        }
        let start = end - 1
        while (start > 0 && Bidi.rightToLeft.test(chars[start - 1]))
            start--
        const word = chars.slice(start, end).join("")
        const last = Clusters.last(word)
        return last.length < word.length ? Bidi.joiner + last : last
    }
    /// The face's own `…`: what an elide puts in a cut, and the glyph the cut mark takes its room and its dots' reach
    /// from (`CutMark.ruler`) — measured, never drawn as a mark.
    readonly property string cutGlyph: "\u2026"
    /// The dot every mark drawn in a character's place is made of — the middle dot (`DotMark`) and the cut mark's
    /// (`CutMark`), so the two are one dot: twice the hairline the drawn flag dash takes (`ActionButtonLabel`'s flag),
    /// as a round mark of one pixel would disappear beside 12px text.
    readonly property real cutDotSize: Theme.borderWidth * 2

    /// Where an elide put its `…` in `elided`, cut from `whole`: `{ at, head, tail }` — the `…`'s place in `elided`,
    /// and how many of `whole`'s characters were kept ahead of it and behind it — or null where `elided` holds no cut
    /// of `whole`. Searched for, since a name may hold its own `…` (a stash is named by its message): the first `…`
    /// with a head of the whole ahead of it and a tail behind. Qt's elide (`QTextEngine::elidedText`, v6.12.1) adds
    /// to what it keeps, and the additions stay in `elided` as drawn: a zero-width joiner between the `…` and a kept
    /// letter that joins across the cut, so an Arabic letter keeps the form it has inside the word; and, cutting at
    /// an end, the cut part's direction controls (LRE–RLO, LRM, RLM, LRI–PDI) on the `…`'s far side. A joiner of the
    /// name's own is never taken for one: the elide's is read off only where the name has none in that place.
    function cutOf(whole, elided) {
        const joiner = "\u200d"
        const controls = /^[\u202a-\u202e\u200e\u200f\u2066-\u2069]*$/
        for (let i = elided.indexOf("\u2026"); i >= 0; i = elided.indexOf("\u2026", i + 1)) {
            let ahead = elided.substring(0, i)
            let behind = elided.substring(i + 1)
            if (!whole.startsWith(ahead) && ahead.endsWith(joiner))
                ahead = ahead.slice(0, -1)
            if (!whole.endsWith(behind) && behind.startsWith(joiner))
                behind = behind.slice(1)
            const head = whole.startsWith(ahead) ? ahead.length : controls.test(ahead) ? 0 : -1
            const tail = whole.endsWith(behind) ? behind.length : controls.test(behind) ? 0 : -1
            if (head >= 0 && tail >= 0 && head + tail < whole.length)
                return { at: i, head: head, tail: tail }
        }
        return null
    }
    /// Where the `…` of a cut `elided` stands in it (`cutOf`); -1 for none. What a cut drawn in pieces splits the
    /// elide's answer at, to draw the cut mark in place of the face's glyph.
    function cutPoint(whole, elided) {
        const cut = face.cutOf(whole, elided)
        return cut !== null ? cut.at : -1
    }
    /// Where the cut mark's dot `i` (0–2) starts (`CutMark`), set by `ruler` — the words' face's own `…` laid out alone
    /// (`CutMark.ruler`) — for a mark set at `at` in a holder on whole pixels, in the holder's x: the three at an even
    /// pitch of a third of that glyph's advance, the middle one at its middle, each on a whole pixel. The pitch is a
    /// dot and a pixel at least, so the dots stay apart: three take 8px, and a `…` narrower than that (a code face's
    /// at 12px, 7px) has them reach a pixel past its left edge. Off the advance alone: a face's report of the glyph's ink
    /// is rounded out, by a pixel on Noto Sans CJK JP, and dots set by it touch the letter before. Read off the ruler's
    /// properties, so a binding calling it follows the face.
    function cutDotX(ruler, i, at) {
        const advance = ruler.advanceWidth
        const pitch = Math.max(face.cutDotSize + 1, Math.round(advance / 3))
        return Math.floor(at + advance / 2 + (i - 1) * pitch - face.cutDotSize / 2)
    }

    /// Where the ink `name` draws at its right end ends, for a name whose advance ends at `advanceEnd`, laid out in
    /// `code` — the code face at the drawn size: the drawn advance less the air the character's outline keeps after
    /// its ink, read off the face large (`codeLarge`). The advance end itself for an empty name. Where a name behind
    /// its mark ends its ground (`CodeGround`). What it draws there is `drawnLast`'s: a cluster — a letter with the
    /// accent set on it, an emoji with its selector; an accent alone has no advance and inks past its own end — or the
    /// first letter of a run written right to left, in the form it is drawn in. Its font is read here so a binding
    /// calling this follows it (rules/app-ui.md「メソッドはバインディングが依存を取らない」).
    function inkEnd(code, name, advanceEnd) {
        const font_ = code.font
        const last = face.drawnLast(name)
        if (last === "")
            return advanceEnd
        const large = code.font.weight === Theme.fontWeightStrong ? face.codeLargeStrong : face.codeLarge
        const ink = large.tightBoundingRect(last)
        const reach = (ink.x + ink.width) * code.font.pixelSize / 1000
        return advanceEnd - (code.advanceWidth(last) - reach)
    }
    /// Where the cut mark set at `markX` by `ruler` (`CutMark.ruler`, the name's face) ends its last dot, as that mark
    /// draws it: where a name cut at its end ends its ink (`CodeGround`).
    function cutMarkEnd(markX, ruler) {
        return face.cutDotX(ruler, 2, markX) + face.cutDotSize
    }
    /// The air what `name` draws at its left end (`drawnFirst`: its first character, its first cluster — or, opening on
    /// letters written right to left, what that run draws at its left) holds ahead of its ink, set in the font of
    /// `words` (what draws the name, or metrics in its font): the outline read off the face large, as `inkEnd` reads
    /// the right end's — the code face's for a name in the code face, the window's for any other, the faces the app
    /// sets names in. A mark seated in front of the name stands in the middle between its seat's head and that ink
    /// (`NavIcon.nameAir`). Its font is read here so a binding calling this follows it.
    function nameAir(words, name) {
        const font_ = words.font
        const first = face.drawnFirst(name)
        if (first === "")
            return 0
        const strong = words.font.weight === Theme.fontWeightStrong
        const large = words.font.family === Theme.monoFamily ? (strong ? face.codeLargeStrong : face.codeLarge)
                                                             : (strong ? face.wordLargeStrong : face.wordLarge)
        return large.tightBoundingRect(first).x * words.font.pixelSize / 1000
    }

    /// `text` cut to fill `room`, each piece measured by `measure` (a string's width as the field lays it out) and the
    /// cut mark `markWidth` wide between them (`CutMark`, drawn by `CutPieces`): at its end, or in its middle, the head
    /// given the odd character — as many characters kept as the room holds, the mark included, each a cluster
    /// (`Clusters`): never half of a surrogate pair, an accent apart from its letter. The answer holds a `…` where
    /// the mark goes (`cutPoint` finds it), so it reads as the cut value. Not Qt's own elide: its middle cut takes
    /// letters off both ends at once and stops up to two letters short, a gap before whatever stands at the room's
    /// edge (a combo's arrow). The measure is a `TextMetrics`'s, not a `FontMetrics.advanceWidth`, which answers the
    /// hinted advance where the field lays out with design metrics (`qquicktextmetrics.cpp`) and cuts a letter early.
    /// An empty text has nothing to cut, room or none: a field not laid out yet has none, and a mark there would widen
    /// the field it is sized by and flip it back (`tst_appcombo`).
    function cutToFit(measure, text, room, atEnd, markWidth) {
        if (text === "" || measure(text) <= room)
            return text
        const at = Clusters.bounds(text)
        const count = at.length - 1
        const fits = (head, tail) => head + tail < count
            && measure(text.slice(0, at[head])) + markWidth + measure(text.slice(at[count - tail])) <= room
        if (atEnd) {
            let kept = 0
            while (fits(kept + 1, 0))
                kept++
            return text.slice(0, at[kept]) + "\u2026"
        }
        let head = 0
        let tail = 0
        for (;;) {
            if (head <= tail && fits(head + 1, tail))
                head++
            else if (fits(head, tail + 1))
                tail++
            else if (fits(head + 1, tail))
                head++
            else
                break
        }
        return text.slice(0, at[head]) + "\u2026" + text.slice(at[count - tail])
    }

    function share(rect) {
        return { y: rect.y / 1000, width: rect.width / 1000, height: rect.height / 1000 }
    }
    /// The capitals' height at `size` as the face draws them, to whole pixels and rounded up: hinting stands their
    /// edges on whole pixels, mostly a pixel above `capital` at a name's size, and how far depends on the weight and
    /// on where the baseline falls — no measure taken off the face foretells it. A mark drawn to the height unrounded
    /// stands no taller than the letters beside it; rounded up, it stands past them at every size a name is set in
    /// (`tst_setmark.qml`).
    function capitalsAt(size) {
        return Math.ceil(face.capital * size - 1e-6)
    }
    /// How far above the baseline the capitals' middle stands, at `size` — where a picture beside words (a face)
    /// sets its own middle.
    function capitalMiddle(size) {
        return face.capital * size / 2
    }
    /// The air a code ground keeps over the tallest ink it holds: a quarter of a gap, every use of the ground alike.
    readonly property real codeGroundHeadAir: Theme.spaceXs / 4
    /// The air a code ground keeps under the deepest ink it holds, by its use (`CodeGround.use`): half a gap under a
    /// word among words (`inline`); a quarter of a gap under a button's word and a name alone. Most of a word's letters
    /// stand on the baseline, so under a word standing by itself — a button's, big in its frame; a name on its own
    /// line — a foot as deep as a word's among words leaves the ground empty under it (`fetch`, the diff band's
    /// `notes.txt` at `fontLg`), and the air under a descender looks wider than the same air over an ascender
    /// (`push`). Never none: a foot taken off the step stood a 12px `fly/jog`'s descenders on the ground's edge.
    /// Any other use throws, as an unknown spelling does (`closesUp`).
    function codeGroundFootAir(use) {
        if (use === "inline")
            return Theme.spaceXs / 2
        if (use === "button" || use === "alone")
            return Theme.spaceXs / 4
        throw new Error("a code ground's use is \"inline\", \"button\" or \"alone\", not \"" + use + "\"")
    }
    /// How far apart the grounds of two lines of words stand: half a gap (`codeLinePitch`, `CardText.bandAt`).
    readonly property real codeGroundsApart: Theme.spaceXs / 2
    /// Where the top of a code ground stands over a word, its baseline at `baseline`, at `size`: its head's air
    /// (`codeGroundHeadAir`) over the tallest ink a ground holds (`codeGroundReachAt`), to a whole pixel. What
    /// `CodeGround` stands on, and what a mark on the word's shoulder stands over, chip or no chip
    /// (`WordShoulderMark`).
    function codeGroundTop(baseline, size) {
        return Math.round(baseline - face.codeGroundReachAt(size).over - face.codeGroundHeadAir)
    }
    /// Where the foot of a code ground stands under that word: `air` under the deepest ink a ground holds
    /// (`codeGroundReachAt`), to a whole pixel — the foot's air of its use (`codeGroundFootAir`).
    function codeGroundFoot(baseline, size, air) {
        return Math.round(baseline + face.codeGroundReachAt(size).under + air)
    }
    /// The least distance between the baselines of two lines that set names at `size`: a ground among words and
    /// half a gap — what a text reserves for each of its lines as it lays them out (`CardText.namedMarkup`), so the
    /// grounds of two lines stand whole, half a gap apart. A ground's edges are taken to whole pixels where its
    /// baseline falls (`codeGroundTop`, `codeGroundFoot`), and a baseline between pixels (Noto Sans CJK JP's lines on
    /// Ubuntu) can stand one a pixel taller than on a whole one: the ground's reach is taken up to a whole pixel
    /// together, the most it takes wherever its baseline falls.
    function codeLinePitch(size) {
        const reach = face.codeGroundReachAt(size)
        return Math.ceil(reach.over + face.codeGroundHeadAir + reach.under + face.codeGroundFootAir("inline") - 1e-6)
               + face.codeGroundsApart
    }
    /// How far a part set at a row's top beside another comes down so the two stand their words on one baseline, given
    /// each one's baseline: the other's less its own, to a whole pixel — none where its own is the lower, as that one
    /// stays at the top and the other comes down instead (rules-refs/app-ui.md「深さの違う組」). Parts of one size and
    /// one depth stand on `Qt.AlignBaseline` instead.
    function baselineDrop(own, other) {
        return Math.max(0, Math.round(other - own))
    }
    /// How far above the baseline the face's `+` has its middle, at `size` — where a sign drawn beside words, a dot
    /// included, sets its own (`DotMark.middle`).
    function signMiddle(size) {
        return -(face.plus.y + face.plus.height / 2) * size
    }
    /// How far a box centred where `words`' box is centred moves its middle down to the capitals' middle.
    function capitalDrop(words) {
        return face.capitalDropOf(words.baselineOffset, words.font.pixelSize, words.height)
    }
    /// The same for words given by their baseline, pixel size and height (a field, which names its size itself).
    function capitalDropOf(base, size, height) {
        return Math.round(base - face.capitalMiddle(size) - height / 2)
    }
    /// How far above the baseline the middle of the capitals as the face draws them (`capitalsAt`) stands, at `size`:
    /// where a hold mark and a ring heading the words centre, as the marks among the words do (デザイン規約
    /// §アイコンの席「顔と回数押しの印」). Not `capitalMiddle`: a mark drawn to the rounded-up height but centred on the
    /// measured middle stands up to half a pixel off the name marks in the same column.
    function drawnCapitalMiddle(size) {
        return face.capitalsAt(size) / 2
    }
    /// Where a box `height` tall stands its top to set its middle on the middle of the capitals as drawn
    /// (`drawnCapitalMiddle`) of words of `size` whose baseline runs at `base`, to a whole pixel: where a hold mark or
    /// a ring heading the words stands (デザイン規約 §アイコンの席「顔と回数押しの印」). The holder says only which
    /// baseline and which seat.
    function drawnCapitalTop(base, size, height) {
        return Math.round(base - face.drawnCapitalMiddle(size) - height / 2)
    }
    /// How far a box centred where `words`' box is centred moves its middle down to `drawnCapitalMiddle`.
    function drawnCapitalDrop(words) {
        return face.drawnCapitalTop(words.baselineOffset, words.font.pixelSize, words.height)
    }
    /// Where a box `height` tall stands its top to set its middle on the face's own `+`'s middle (`signMiddle`) of
    /// words of `size` whose baseline runs at `base`, to a whole pixel: where a sign that turns about its own middle (a
    /// ring after the words) stands. The holder says only which baseline and which box.
    function signTop(base, size, height) {
        return Math.round(base - face.signMiddle(size) - height / 2)
    }
    /// How far a box centred where `words`' box is centred moves its middle down to their `+`'s middle (`signTop`).
    function signDrop(words) {
        return face.signTop(words.baselineOffset, words.font.pixelSize, words.height)
    }
}
