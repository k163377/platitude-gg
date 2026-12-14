import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui
import platitude.ui.face
import platitude.ui.words

// A line a card puts out to be read, in a field the reader can select and copy
// (規約 §hover のツールチップ「hover が出した字は選べて、コピーできる」).
//
// A `TextEdit`, since a Label cannot select. `TextEdit` has no `elide`, so this part wraps and the caller caps the
// width (規約 §hover のツールチップ「名前は折り返して全文を出す」).
//
// A press on the words is the field's own; a press in the card's air (padding, between lines, beside a short one) is
// taken by the pad under the card and driven in from there (`SweepPad`). Both land on the same selection.
//
// The height is the one cap that cuts: by room (`capHeight`) or by lines (`capRows`), spent in whole lines either way
// (`capLines`). What is clipped stays in the field and can still be selected.
Item {
    id: cardText

    /// The full text, including whatever the cap hides.
    property string text: ""
    /// The same line as rich text the caller builds (`Words.placeInSentence`); empty elsewhere. It replaces the field's
    /// own markup, names and place included. `text` stays the plain sentence either way — that is what callers measure
    /// and read back. The ruler measures whichever is drawn, or a width would be bid for the tags as well.
    property string markup: ""
    /// One word of the line that is a place to go, drawn as a link in `placeTint` (`namedMarkup`) with the line's names
    /// still set as code round it; empty for none. Found outside the names, where the line first says it.
    property string place: ""
    property string placeHref: ""
    /// The tip's dress: `textMuted`, `textSecondary` under the pointer — a colour, which can only ride inside the
    /// field's markup.
    readonly property color placeTint: cardText.pointedLink !== "" ? Theme.textSecondary : Theme.textMuted
    property color color: Theme.textPrimary
    /// The anchor the pointer is on (empty on none), and the press on it — an anchor, since only the field knows where
    /// a run of glyphs inside a sentence begins and ends. Its colour is whatever the markup gave it: `linkColor` is
    /// `Text`'s (on a `TextEdit` the type fails to load) and `palette.link` is not read (the style's blue comes out).
    readonly property alias pointedLink: field.hoveredLink
    signal linkAsked(string href)
    property real pixelSize: Theme.fontMd
    property int weight: Font.Normal
    /// The whole field underlined in its own colour (`NavFactLine.goes`). The font's rule, not a drawn line: the field
    /// wraps, and a line at the foot of the box would underline the last line alone.
    property bool underline: false
    /// Spelled in git's own family (規約 §git 用語のコード表記) — the startup gate's line naming the settings directory
    /// the running build holds (`StartupGate`). A bool, since a family handed in by a caller would skip the per-OS
    /// fallback Theme resolves (規約 §QML 実装ルール).
    property bool mono: false
    /// Centred where a screen's whole content is the sentence (`NoticeLine`); left wherever a card stacks lines.
    property int horizontalAlignment: Text.AlignLeft
    /// The height cap; 0 = none.
    property real capHeight: 0
    /// The same cap in lines; wins over `capHeight`, 0 = not asked for.
    property int capRows: 0
    /// A line the cap cuts puts its whole up under the hand, as a cut name does (`cutPointed`): for a line whose rest
    /// nothing near it says. A card with a way to the whole of it of its own leaves this off (`CommitHoverCard`).
    property bool tipsCap: false
    /// The mark's ground, opaque over the line it cuts (`AppCardFace` paints `bgElevated`).
    property color ground: Theme.bgElevated
    /// Names in the line that wear their kind's mark in front of them (デザイン規約 §ref の種別「名前の印」):
    /// `[at, kind, nameColor, length]` each — `at` where the name begins in `text`, the kind a `NavIcon`'s (empty for a
    /// name drawn apart with no mark), the name's own colour where it says where the reader is (none for any other) and
    /// its length — in the line's order. Where the length is given, the name is set as code (`namedMarkup`): the code
    /// face, in `Words.nameInk`, its mark on the same ground (`codeGrounds`) in its kind's colour
    /// (`NavIcon.inkBeside`).
    /// The field opens a room at each — the seat's no-break spaces (`seatRoom`, `roomedText`) — and draws the mark
    /// in its middle, so no line ends between a mark and its name. A copy leaves the rooms out (デザイン規約
    /// §アイコンの席「コピー」).
    /// Made by `Words.marksOf` / `listMarks` / `reportMarks` / `reportWhyMarks`, seated by the sentence. A caller that
    /// moves the seats (`RecoverBand`, `RecoverEntries.listMarksOf`, `AppMenuItem.tipMarks`) carries the colour and
    /// the length along: without the length the name is not set as code, without the colour it loses where the
    /// reader is.
    property var marks: []
    /// Names past the name ceiling (`Theme.nameMaxChars`) cut in the middle — a remote's at its end (デザイン規約 §寸法
    /// 「upstream 名(remote-tracking 名)だけは末尾で切る」) — and the whole line given back by a hand on a cut name — a heading's
    /// (デザイン規約 §寸法「名前の天井」). Off, every name is drawn whole and wraps. Set on headings (the notice, the
    /// question, the remote dialog, the discard log's band) and on the question's second line (user decision
    /// — ask before changing); the notice's second line and the tooltip are never cut. A copy takes the line as drawn,
    /// cut names included (`tst_cardcopy`).
    property bool holdsNames: false
    /// The line as drawn, before the rooms: `text` with each name the marks give a length for cut where
    /// `holdsNames` cuts it, the marks moved onto it, which of them were cut, where in each name its `…` stands (-1
    /// for a name drawn whole) and whether the cut took the name's end (`WordFace.cutOf`) — `{ text, marks, cuts,
    /// cutAts, cutEnds }`. The `…` is drawn clear and the cut mark laid over it (`Words.codeMarkup`, `cutMarkSeats`).
    readonly property var held: {
        const marks = cardText.marks
        const cap = capRuler.advanceWidth
        // Read so a change of face cuts again: `advanceWidth` and `elidedText` are calls, which a binding does not
        // follow (rules/app-ui.md「メソッドはバインディングが依存を取らない」).
        const face_ = codeFace.font
        let line = ""
        let from = 0
        let shift = 0
        const moved = []
        const cuts = []
        const cutAts = []
        const cutEnds = []
        marks.forEach(mark => {
            const length = mark[3] > 0 ? mark[3] : 0
            const name = cardText.text.substr(mark[0], length)
            const shown = cardText.holdsNames && length > 0 && face_ !== null && codeFace.advanceWidth(name) > cap
                          ? codeFace.elidedText(name, WordFace.nameElide(mark[1]), cap)
                          : name
            line += cardText.text.substring(from, mark[0]) + shown
            moved.push([mark[0] + shift, mark[1], mark[2], length > 0 ? shown.length : mark[3]])
            const cut = shown !== name ? WordFace.cutOf(name, shown) : null
            cutAts.push(cut !== null ? cut.at : -1)
            cutEnds.push(cut !== null && cut.tail === 0)
            if (shown !== name)
                cuts.push(moved.length - 1)
            shift += shown.length - name.length
            from = mark[0] + length
        })
        return { text: line + cardText.text.substring(from), marks: moved, cuts: cuts, cutAts: cutAts,
                 cutEnds: cutEnds }
    }
    /// The seat in this line: as many of the field's own spaces — its font and weight — as hold the widest mark. The
    /// size is the field's own `pixelSize`, never read back off the ruler's font (that read loops the binding on
    /// Linux — `AppMenuItem.seatRoom`).
    readonly property string seatRoom: MarkSeat.room(markSpace.advanceWidth, cardText.pixelSize)
    /// The drawn line (`held`) and every list read off its marks, worked out at once: each mark's room (`texts` — the
    /// seat, whatever the kind; none for a name with no mark — and `rooms`, its length in the field's characters),
    /// where each room opens (`starts`), every room (`all`, `[at, length]` each) and where each name stands (`spans`,
    /// `[start, end)` — the characters set in the code face), in the field's characters. One binding, read whole by
    /// every reader: bound apart, the lists answer for two lines while Qt evaluates their readers one at a time as the
    /// marks change, and a reader of one beside another reaches past the end of the shorter (a notice whose names go
    /// from two to none).
    readonly property var seated: {
        const held = cardText.held
        const seat = cardText.seatRoom
        const texts = held.marks.map(mark => mark[1] === "" ? "" : seat)
        const rooms = texts.map(room => room.length)
        const starts = []
        const all = []
        const spans = []
        let shift = 0
        held.marks.forEach((mark, i) => {
            const at = mark[0] + shift
            starts.push(at)
            if (rooms[i] > 0)
                all.push([at, rooms[i]])
            spans.push([at + rooms[i], at + rooms[i] + mark[3]])
            shift += rooms[i]
        })
        return { held: held, texts: texts, rooms: rooms, starts: starts, all: all, spans: spans }
    }
    /// Each mark's room (`seated`).
    /// The seat as the field lays it out.
    readonly property real seatWidth: cardText.seatRoom.length * markSpace.advanceWidth
    /// How many characters each room takes in the field (`seated`).
    readonly property var markRooms: cardText.seated.rooms
    /// The drawn line (`held`) with those rooms opened: what the field draws where no `markup` is given.
    readonly property string roomedText: {
        const seated = cardText.seated
        const line = seated.held.text
        if (seated.held.marks.length === 0)
            return line
        let out = ""
        let from = 0
        seated.held.marks.forEach((mark, i) => {
            out += line.substring(from, mark[0]) + seated.texts[i]
            from = mark[0]
        })
        return out + line.substring(from)
    }
    /// The colour `mark`'s name is drawn in: the rule's where the mark gives the name's length, else the one it gives
    /// (or the line's) — a name not drawn apart keeps the line's colour, and its mark with it.
    function nameInkOf(mark) {
        if (mark[3] > 0)
            return Words.nameInk(cardText.color, mark[2])
        return mark[2] !== undefined ? mark[2] : cardText.color
    }
    /// `roomedText` as markup, with each name the marks give a length for set as code (`Words.codeMarkup`) in its
    /// colour (`nameInkOf`) and the `place` as its link; empty where neither is in the line, and wherever the caller
    /// hands its own `markup`. Where the words set a name (`setsName`), set left to right whatever letter they open
    /// with: the words are the window's English, and a sentence opening with a name written right to left (`<name> has
    /// no commits yet`) would be set right to left, its words turned round the name and the name parted from its own
    /// tail (Unicode's rule P2) — and the field takes its first letter for the words' side and turns a left alignment
    /// right (`QQuickTextEditPrivate::updateDefaultTextOption`), which the block's own alignment, the caller's
    /// (`horizontalAlignment`), overrides. Every such line laid out at least as tall as a name's ground and half a gap
    /// (`WordFace.codeLinePitch`; `line-height` in pixels, a block's least line height,
    /// `QTextBlockFormat::MinimumHeight`, its extra room over the line — the first line's too, which stands that much
    /// lower than words without a name; user decision): a line setting a name alone takes the code face's pitch,
    /// 1.17em in Cascadia Mono, which stands two grounds on adjacent lines a pixel apart. Under the last line, this
    /// part keeps the room a ground's foot takes past the line (`nameFootRoom`): a block's bottom margin is not laid
    /// out under the document's last line. A line that only links a place keeps its words' lines.
    readonly property string namedMarkup: {
        const seated = cardText.seated
        const line = seated.held.text
        if (cardText.markup !== "" || (seated.held.marks.length === 0 && cardText.placeAt < 0))
            return ""
        let out = ""
        let from = 0
        let apart = cardText.placeAt >= 0
        seated.held.marks.forEach((mark, i) => {
            out += cardText.wordsMarkup(line, from, mark[0]) + Words.inked(seated.texts[i])
            from = mark[0]
            if (mark[3] > 0) {
                out += Words.codeMarkup(line.substr(mark[0], mark[3]), cardText.nameInkOf(mark), seated.held.cutAts[i])
                from = mark[0] + mark[3]
                apart = true
            }
        })
        if (!apart)
            return ""
        out += cardText.wordsMarkup(line, from, line.length)
        if (!cardText.setsName)
            return out
        const align = cardText.horizontalAlignment === Text.AlignHCenter ? "center"
                    : cardText.horizontalAlignment === Text.AlignRight ? "right" : "left"
        return "<div dir=\"ltr\" align=\"" + align + "\" style=\"line-height:"
            + WordFace.codeLinePitch(cardText.pixelSize) + "px\">" + out + "</div>"
    }
    /// The words set a name as code — a mark with a length (`marks`), and no markup of the caller's: each line keeps
    /// room for a name's ground (`namedMarkup`), and a press in that room is taken here (`onLine`).
    readonly property bool setsName: cardText.markup === "" && cardText.seated.held.marks.some(mark => mark[3] > 0)
    /// How far a name's ground reaches under the line it stands on, past the line: its foot under the baseline
    /// (`WordFace.codeGroundFoot`) less the code face's descent, the least a line setting a name takes under its
    /// baseline — the room this part keeps under the field's last line where the words set a name (`setsName`), and
    /// under the last line a cap keeps. The face's height read so it follows the face.
    readonly property real nameFootRoom: cardText.setsName && codeFace.height > 0
        ? Math.max(0, Math.ceil(WordFace.codeGroundFoot(0, cardText.pixelSize, WordFace.codeGroundFootAir("inline"))
                                - codeFace.descent))
        : 0
    /// Where the line as drawn first says `place` outside its names; -1 for nowhere.
    readonly property int placeAt: {
        const line = cardText.held.text
        if (cardText.place === "")
            return -1
        let at = line.indexOf(cardText.place)
        while (at >= 0 && cardText.held.marks.some(mark => mark[3] > 0 && at < mark[0] + mark[3]
                                                     && at + cardText.place.length > mark[0]))
            at = line.indexOf(cardText.place, at + 1)
        return at
    }
    /// The words of the drawn `line` from `from` to `to` as markup, the place's link where it falls among them.
    function wordsMarkup(line, from, to) {
        const at = cardText.placeAt
        if (at < from || at + cardText.place.length > to)
            return Words.inked(line.substring(from, to))
        return Words.inked(line.substring(from, at))
             + "<a href=\"" + cardText.placeHref + "\"><font color=\"" + cardText.placeTint + "\">"
             + Words.inked(cardText.place) + "</font></a>" + Words.inked(line.substring(at + cardText.place.length, to))
    }
    /// Where each name's code ground runs (`CodeGround`), a piece per line the name takes, as the field drew it:
    /// `{start, end, seat, marked, goesOn, last, cutAt, baseline, band}` in this part's coordinates — where the name's
    /// glyphs on the line are drawn, left and right (`drawnSpan`: a name's letters written right to left stand right
    /// to left, a run of them anywhere in it; a piece a wrap began opens its line, at the line's left edge where the
    /// sentence stands to the left — `namedMarkup` sets it left to right — and from its letters where it stands
    /// centred or to the right), the head of the mark's room on the line
    /// that opens a marked name (NaN on any other), whether the name wears a drawn mark and goes on past the line, the
    /// name's letters on the line — whose ink at the right the ground ends past (`WordFace.inkEnd`) —, where the cut
    /// mark laid over its clear `…` stands where it was cut at its end (NaN for none), and the line's baseline
    /// (`baselineAt`) and band (`bandAt`). The ground works out its ends from these. One binding over its inputs, since
    /// `positionToRectangle` and the marks' items are calls (rules/app-ui.md「メソッドはバインディングが依存を取らない」).
    readonly property var codeGrounds: {
        const seated = cardText.seated
        const rooms = seated.rooms
        const drawn = lineMarks.count
        if (!cardText.setsName || field.text === "" || cardText.width <= 0 || cardText.height <= 0)
            return []
        const line = seated.held.text
        // The field takes a new line after the marks made for it: until it has, a name can lie past its end, and
        // Qt warns at every position asked for there. The binding runs again once the field has the line.
        const length = field.length
        const pieces = []
        seated.held.marks.forEach((mark, i) => {
            const start = seated.spans[i][0]
            const end = seated.spans[i][1]
            if (!(mark[3] > 0) || end > length)
                return
            const name = line.substr(mark[0], mark[3])
            const marked = rooms[i] > 0 && i < drawn
            // A name cut at its end ends on the cut mark laid over its clear `…` (`codeCut`).
            const endsOnMark = seated.held.cutEnds[i]
            const inCode = part => codeFace.advanceWidth(part)
            let room = rooms[i] > 0 ? cardText.drawnSpan(seated.starts[i], start, () => cardText.seatWidth) : null
            // The name a character at a time (`Clusters`): a wrap falls between two, and a line's piece is measured
            // whole — an emoji, a letter with its accent.
            const bounds = Clusters.bounds(name)
            const piece = k => name.substring(bounds[k], bounds[k + 1])
            let lineStart = 0
            for (let k = 0; k + 1 < bounds.length; k++) {
                const here = field.positionToRectangle(start + bounds[k])
                const next = field.positionToRectangle(start + bounds[k + 1])
                const sameLine = Math.abs(next.y - here.y) < 1
                const goesOn = k + 2 < bounds.length
                if (goesOn && sameLine)
                    continue
                // The piece on this line: not the space the field broke at, which ends the line unseen.
                let inked = k
                while (!sameLine && inked > lineStart && /^\s+$/.test(piece(inked)))
                    inked--
                const drawn = cardText.drawnSpan(start + bounds[lineStart], start + bounds[inked + 1], inCode)
                // The `…` itself, not the name's last character: an elide may close a cut run after it.
                const at = start + seated.held.cutAts[i]
                const cut = !goesOn && endsOnMark ? cardText.drawnSpan(at, at + 1, inCode).left : NaN
                // A run written right to left that opens a line answers its head off the field a little in from
                // the edge (`drawnSpan`): a line standing to the left starts at the edge itself.
                const opens = lineStart > 0 && cardText.horizontalAlignment === Text.AlignLeft
                pieces.push({ start: opens ? 0 : drawn.left, end: drawn.right,
                              seat: room !== null ? room.left : NaN, marked: marked, goesOn: goesOn,
                              last: name.substring(bounds[lineStart], bounds[inked + 1]), cutAt: cut,
                              baseline: cardText.baselineAt(here),
                              band: cardText.bandAt(here) })
                lineStart = k + 1
                room = null
            }
        })
        return pieces
    }
    /// Where each cut name's clear `…` stands (`Words.codeMarkup`): `{at, x, top, height, baseline, ink}` in this
    /// part's coordinates, the cut mark laid over it in the glyph's face, so in its room. One binding over its inputs,
    /// as `codeGrounds`.
    readonly property var cutMarkSeats: {
        const seated = cardText.seated
        if (!cardText.setsName || field.text === "" || cardText.width <= 0 || cardText.height <= 0)
            return []
        const length = field.length
        const seats = []
        seated.held.marks.forEach((mark, i) => {
            const cut = seated.held.cutAts[i]
            const at = seated.spans[i][0] + cut
            if (cut < 0 || at + 1 > length)
                return
            const here = field.positionToRectangle(at)
            const glyph = cardText.drawnSpan(at, at + 1, part => codeFace.advanceWidth(part))
            seats.push({ at: at, x: glyph.left, top: here.y, height: here.height, baseline: cardText.baselineAt(here),
                         ink: cardText.nameInkOf(mark) })
        })
        return seats
    }
    /// What the field draws, and whether as markup.
    readonly property string drawnText: cardText.markup !== "" ? cardText.markup
                                      : cardText.namedMarkup !== "" ? cardText.namedMarkup : cardText.roomedText
    readonly property bool drawnRich: cardText.markup !== "" || cardText.namedMarkup !== ""
    /// Where the first mark's name came out (empty while it has no room), and that mark's room — what a run reads
    /// (`NoticeBar.markSeat`).
    readonly property rect firstMarkSeat: {
        const seated = cardText.seated
        if (seated.rooms.length === 0 || seated.rooms[0] <= 0 || field.text === "" || cardText.width <= 0
                || cardText.height <= 0 || seated.spans[0][0] > field.length)
            return Qt.rect(0, 0, 0, 0)
        return cardText.charRect(seated.spans[0][0])
    }
    readonly property real firstMarkCell: cardText.seated.rooms.length > 0 && cardText.seated.rooms[0] > 0
                                          ? cardText.seatWidth : 0
    /// Where mark `i`'s room starts in the field, every room before it counted (`seated`).
    function markRoomAt(i) {
        return cardText.seated.starts[i]
    }
    /// Where each name stands, in the field's characters: `[start, end)` each — the characters set in the code face
    /// (`seated`).
    readonly property var nameSpans: cardText.seated.spans

    /// The pointer is on the words. The card ORs this into its `pointerInside` (`AppCard.contentPointed` —
    /// rules-refs/app-ui.md「hover で開くものの 5 つの罠」の (2)).
    readonly property alias pointed: wordHover.hovered
    /// A hand on a name `holdsNames` cut, or anywhere on a line `tipsCap` says the cap cut — what puts the whole line
    /// up. One binding over its inputs, since `positionAt` is a call.
    readonly property bool cutPointed: {
        if (cardText.tipsCap && cardText.clipped && wordHover.hovered)
            return true
        const seated = cardText.seated
        const cuts = seated.held.cuts
        if (cuts.length === 0 || !wordHover.hovered || field.text === "" || field.width <= 0)
            return false
        const at = field.positionAt(wordHover.point.position.x, cardText.onLine(wordHover.point.position.y))
        return cuts.some(i => at >= seated.spans[i][0] && at <= seated.spans[i][1])
    }
    /// The whole line's names behind their marks, for the tip the cut puts up (`TipAsk.marksNow`).
    readonly property var tipMarks: cardText.seated.held.cuts.length > 0 || (cardText.tipsCap && cardText.clipped)
                                    ? cardText.marks : []
    /// The lines the field laid the words out in, top to bottom: `{ from, to, top, height, charTop }` — where each
    /// starts and ends in the field's text, the box it takes, and where the field answers a position on it
    /// (`positionToRectangle`, `charRect`): the line's own top, under the room a sentence setting a name keeps over
    /// each line (`namedMarkup` — a block's least line height, the room over the line and none where the line is
    /// taller). The boxes run down the field one under another from its top, each to the next one's, the last to the
    /// field's foot: a line's height holds its own room over it and none of the next one's. Lines of one
    /// sentence stand apart by their own heights: each takes the tallest face set on it, a face the code face falls
    /// back to for a character it lacks included (Noto Sans JP and Cascadia Mono, 14px: a line of words beside a name
    /// 20px, a name's line of Japanese 19, of Latin 16). A line opens at the first character standing under the line
    /// before, searched for by halves: the characters run down the lines in their order whichever way a line is
    /// written, while across a line no edge says where it opens — a right-to-left paragraph stands its lines on the
    /// right with their ends at the left edge, and a line of mixed directions has its first character anywhere. An
    /// empty line (a paragraph with nothing in it, one after a closing newline) holds the one position at its start.
    /// One binding over the field's layout, since `positionToRectangle` is a call.
    readonly property var laidLines: {
        const length = field.length
        const laid = field.contentWidth + field.contentHeight + cardText.width
        if (field.text === "" || laid <= 0)
            return []
        const pitch = cardText.setsName ? WordFace.codeLinePitch(cardText.pixelSize) : 0
        const lines = []
        let from = 0
        let rect = field.positionToRectangle(0)
        for (;;) {
            const top = rect.y
            let on = from
            let under = length + 1
            while (under - on > 1) {
                const half = (on + under) >> 1
                if (field.positionToRectangle(half).y > top + 0.5)
                    under = half
                else
                    on = half
            }
            const box = top - Math.max(0, pitch - rect.height)
            if (lines.length > 0)
                lines[lines.length - 1].height = box - lines[lines.length - 1].top
            lines.push({ from: from, to: Math.min(under, length), top: box, height: field.contentHeight - box,
                         charTop: top })
            if (under > length)
                return lines
            from = under
            rect = field.positionToRectangle(from)
        }
    }
    /// One line's height: what the first line takes in this part (`linesHeight`), the room kept over it and under it
    /// for a name's ground included (`namedMarkup`, `nameFootRoom`) — the least a part capped to a line stands at, and
    /// what the lines after it take is this part's height less this (`NameCell`, `HeadPinRow`, `RecoverBand`).
    /// Lines of one sentence can stand apart by their faces, so what several take is `linesHeight`, never this times a
    /// count.
    readonly property real lineHeight: cardText.linesHeight(1)
    /// What the first `count` lines take, as the field set them, with the room kept under the last for a name's
    /// ground (`nameFootRoom`) — as tall as this part stands capped to them; a line past those laid out counts as the
    /// last one.
    function linesHeight(count) {
        const lines = cardText.laidLines
        if (count <= 0 || lines.length === 0)
            return 0
        const shown = Math.min(count, lines.length)
        const last = lines[shown - 1]
        return last.top + last.height + (count - shown) * last.height + cardText.nameFootRoom
    }
    /// The laid line `rect` (a character's, `charRect`) stands on, as an index into `laidLines`; -1 for none.
    function lineAt(rect) {
        const lines = cardText.laidLines
        for (let i = 0; i < lines.length; i++) {
            if (Math.abs(lines[i].charTop - rect.y) < 0.5)
                return i
        }
        return -1
    }
    /// What each laid line sets in each face, where the words set a name (`setsName`): `{ code, plain }` — the
    /// characters of the names on it, in the code face, and the rest, in the words' face. What the line's own
    /// baseline is read off (`lineRulers`). The spaces a line ends on are none of its runs: the field sets a line
    /// without the space it breaks at, or the paragraph's end (`QTextLine`), so a name's last line followed by the
    /// words it broke from stands on the code face's ascent alone.
    readonly property var lineRuns: {
        const spans = cardText.seated.spans
        if (!cardText.setsName || spans.length === 0)
            return []
        return cardText.laidLines.map(line => {
            let code = ""
            let plain = ""
            let at = line.from
            for (const span of spans) {
                const from = Math.max(span[0], line.from)
                const to = Math.min(span[1], line.to)
                if (from >= to)
                    continue
                plain += field.getText(at, from)
                code += field.getText(from, to)
                at = to
            }
            plain += field.getText(at, line.to).replace(/\s+$/, "")
            return { code: code, plain: plain }
        })
    }
    /// The ink of the names on each laid line (`lineRuns`), as `{ over, under }` off its baseline: each character
    /// measured alone in the code face, or in the face it falls back to — Qt joins runs of different faces wrongly
    /// (`WordFace.codeInkReach`). What a name's ground on the line never cuts (`CodeGround.inkTop`). The face's height
    /// read so it follows the face (its method takes no dependency).
    readonly property var lineInks: {
        if (codeFace.height <= 0)
            return []
        return cardText.lineRuns.map(run => {
            const bounds = Clusters.bounds(run.code)
            let over = 0
            let under = 0
            for (let k = 0; k + 1 < bounds.length; k++) {
                const ink = codeFace.tightBoundingRect(run.code.substring(bounds[k], bounds[k + 1]))
                over = Math.max(over, -ink.y)
                under = Math.max(under, ink.y + ink.height)
            }
            return { over: over, under: under }
        })
    }
    /// The baseline of each laid line, off its top: the line's top and the tallest ascent of the runs set on it, the
    /// faces they fall back to included (`lineRulers`) — the field files its leading under each line
    /// (`QTextDocumentLayout`), so a line's baseline is its ascent under its top. Where no name is set, the words'
    /// face's ascent alone.
    readonly property var lineBaselines: {
        const lines = cardText.laidLines
        const rulers = lineRulers.count === lines.length && cardText.lineRuns.length === lines.length
        return lines.map((line, i) => line.charTop + (rulers && lineRulers.itemAt(i) !== null
                                                      ? lineRulers.itemAt(i).ascent : face.ascent))
    }
    /// The band a name's ground may take on the line `rect` (a character's, `charRect`) stands on
    /// (`CodeGround.bandTop`), as `{ top, bottom, inkTop, inkBottom }`: from a quarter of a gap under the middle of
    /// the gap between its ground and the line over it's (`groundsMiddle`) to a quarter of a gap over the middle of
    /// the one under it, and the ink of the names on the line, which it never cuts (`lineInks`) — so the grounds of
    /// two lines stand half a gap apart whatever faces set either line; on a side with no line beyond, the field's
    /// own edge, which keeps the room for a ground over its first line and under its last (`namedMarkup`).
    function bandAt(rect) {
        const i = cardText.lineAt(rect)
        const lines = cardText.laidLines
        const base = cardText.lineBaselines
        const known = i >= 0 && base.length === lines.length
        const own = known ? base[i] : cardText.baselineAt(rect)
        const height = known ? lines[i].height : rect.height
        const above = known && i > 0 ? base[i - 1] : own - height
        const below = known && i + 1 < base.length ? base[i + 1] : own + height
        const ink = known && i < cardText.lineInks.length ? cardText.lineInks[i] : { over: 0, under: 0 }
        const apart = WordFace.codeGroundsApart / 2
        return { top: known && i === 0 ? field.y : cardText.groundsMiddle(above, own) + apart,
                 bottom: known && i + 1 === base.length ? field.y + field.contentHeight + cardText.nameFootRoom
                                                        : cardText.groundsMiddle(own, below) - apart,
                 inkTop: own - ink.over, inkBottom: own + ink.under }
    }
    /// The middle of the gap between the grounds of two lines, on the baselines `upper` and `lower`: between the one's
    /// foot and the other's top as a ground stands them, to whole pixels where its baseline falls
    /// (`WordFace.codeGroundTop`) — taken off the baselines alone, a baseline between pixels (Ubuntu's) set the band's
    /// edge a fraction past the ground's and cut it a pixel.
    function groundsMiddle(upper, lower) {
        return (WordFace.codeGroundFoot(upper, cardText.pixelSize, WordFace.codeGroundFootAir("inline"))
                + WordFace.codeGroundTop(lower, cardText.pixelSize)) / 2
    }
    /// One line of these words, unwrapped: it holds still whatever width the field is laid out at — for an owner that
    /// keeps room by a line it may not be showing. Laid out by `Text`:
    /// words that set a name are rich text, the field's own engine; plain words may file the leading under a line
    /// apart from the field, so an owner measures by a line that sets a name (`NoticeBar.floorHeight`,
    /// `RecoverBand.floorHeight`) — the room kept under it for a name's ground too (`nameFootRoom`).
    readonly property real setLineHeight: ruler.implicitHeight + cardText.nameFootRoom
    /// The lines the words wrap to, the cap's or not.
    readonly property alias lineCount: field.lineCount
    /// How many whole lines the cap leaves room for, by the lines' own heights (`laidLines`). A height taken at its
    /// word cuts a line through the waist, with the mark on a baseline of its own; counted in whole lines, the field
    /// ends the way an elide does. At least one line, or a cap shorter than a line leaves a blank strip with a mark.
    readonly property int capLines: {
        if (cardText.capRows > 0)
            return cardText.capRows
        const lines = cardText.laidLines
        if (cardText.capHeight <= 0 || lines.length === 0)
            return 0
        let kept = 0
        while (kept < lines.length
               && lines[kept].top + lines[kept].height + cardText.nameFootRoom <= cardText.capHeight + 0.01)
            kept++
        return Math.max(1, kept)
    }
    /// The last line the cap keeps (`capLines`), or the last line: where its cut mark stands, and that line's
    /// baseline off its top (`lineBaselines`).
    readonly property var lastKeptLine: {
        const lines = cardText.laidLines
        const base = cardText.lineBaselines
        if (lines.length === 0)
            return { top: 0, height: 0, base: face.ascent }
        const i = Math.min(lines.length, cardText.capLines > 0 ? cardText.capLines : lines.length) - 1
        return { top: lines[i].top, height: lines[i].height,
                 base: (i < base.length ? base[i] : lines[i].charTop + face.ascent) - lines[i].top }
    }
    /// The cap left something behind — what a headless run reads in place of a mark it cannot see.
    readonly property bool clipped: cardText.capLines > 0 && field.lineCount > cardText.capLines
    /// What is selected right now, for a run that has no pointer to drag with.
    readonly property alias selected: field.selectedText
    /// A value a sweep from the gaps can land on: `SweepPad` walks the card for this, so a new field is reachable
    /// without being listed anywhere.
    readonly property bool sweepable: true
    /// Whether the keyboard is here — what `Ctrl+C` needs, and what a selection alone does not say.
    readonly property alias hasCaret: field.activeFocus

    /// Where the mark's ground begins, rounded out to a character boundary — a glyph cut down its middle is the same
    /// broken line `capLines` avoids, on its side.
    readonly property real markLeft: {
        const want = cardText.width - markLabel.implicitWidth - Theme.spaceXs
        // The guard is also the dependency list: `positionAt` is a call, so the reads that decide it are made here
        // (rules/app-ui.md「メソッドはバインディングが依存を取らない」).
        if (field.text === "" || field.width <= 0 || field.contentHeight <= 0 || want <= 0)
            return Math.max(0, want)
        const under = field.positionAt(want, cardText.lastKeptLine.top + cardText.lastKeptLine.height / 2)
        // `positionAt` answers the *nearest* boundary; one that overshot the mark is walked back by one.
        const near = field.positionToRectangle(under).x
        const left = near > want && under > 0 ? field.positionToRectangle(under - 1).x : near
        return Math.max(0, Math.min(want, left))
    }

    /// Where one character stands, in this part's coordinates (the field fills it with no margin). What a mark drawn
    /// in its room is placed against (`marks`). A call, so a caller binding to it reads `width` / `text` in the same
    /// binding, as `markLeft` does.
    function charRect(pos) {
        return field.positionToRectangle(pos)
    }
    /// Where the field's characters `from` to `to`, all on one laid line, are drawn: `{ left, right }` in this part's
    /// x. Their order in the text is not their order on the line where directions mix: Arabic and Hebrew are written
    /// right to left, a run of them inside left-to-right words and the other way round, and a sentence opening with one
    /// is set right to left (Unicode's bidirectional algorithm). So the characters go a run of one direction at a time
    /// — a letter's own, a sign or a space taking the side of the letter before it — and the runs stand side by side.
    /// The field answers a position with the edge its character starts at, except at the head of a run set against the
    /// paragraph, where it answers the far edge of the run before (`QTextLine::cursorToX` puts the neighbour of the
    /// paragraph's direction first), and a run a wrap ends has no position at its far edge on the line. A run is placed
    /// by its first position — its left edge where the second one stands to its right, its right edge where to its left
    /// —, and closed by the position after it where that stands beyond the run, or else by its own advance (`measure`,
    /// a string's width as the field lays it); a run of one character is closed by the position after it, or else by
    /// its advance on the side the paragraph is written to (`paragraphLeftToRight`). A call: a binding calling it reads
    /// the field's layout itself, as `codeGrounds` does.
    function drawnSpan(from, to, measure) {
        const text = field.getText(from, to)
        const bounds = Clusters.bounds(text)
        const count = bounds.length - 1
        const top = field.positionToRectangle(from).y
        const xAt = k => field.positionToRectangle(from + bounds[k]).x
        const sides = []
        for (let k = 0; k < count; k++) {
            const first = text.charAt(bounds[k])
            sides.push(WordFace.rightToLeft.test(first) ? "r" : WordFace.neutral.test(first) ? "" : "l")
        }
        let side = sides.find(s => s !== "") || "l"
        for (let k = 0; k < count; k++) {
            if (sides[k] === "")
                sides[k] = side
            else
                side = sides[k]
        }
        const after = to <= field.length && Math.abs(field.positionToRectangle(to).y - top) < 1
        let left = Infinity
        let right = -Infinity
        for (let rs = 0; rs < count;) {
            let re = rs + 1
            while (re < count && sides[re] === sides[rs])
                re++
            const head = xAt(rs)
            const beyond = re < count || after ? xAt(re) : NaN
            const width = measure(text.substring(bounds[rs], bounds[re]))
            let lo = head
            let hi = head
            if (re - rs >= 2) {
                const second = xAt(rs + 1)
                const last = xAt(re - 1)
                if (second > head)
                    hi = beyond > Math.max(second, last) ? beyond : head + width
                else
                    lo = beyond < Math.min(second, last) ? beyond : head - width
            } else if (Math.abs(beyond - head) > 0.5) {
                lo = Math.min(head, beyond)
                hi = Math.max(head, beyond)
            } else if (cardText.paragraphLeftToRight(from)) {
                hi = head + width
            } else {
                lo = head - width
            }
            left = Math.min(left, lo)
            right = Math.max(right, hi)
            rs = re
        }
        return count > 0 ? { left: left, right: right } : { left: xAt(0), right: xAt(0) }
    }
    /// Whether the paragraph holding position `at` is set left to right: always where the words set a name
    /// (`setsName`, `namedMarkup`), else as its first letter is written (Unicode's rule P2, the field's own), left to
    /// right where
    /// it has none.
    function paragraphLeftToRight(at) {
        if (cardText.setsName)
            return true
        const before = field.getText(0, at)
        const start = Math.max(before.lastIndexOf("\n"), before.lastIndexOf("\u2029")) + 1
        const rest = field.getText(start, field.length)
        for (let i = 0; i < rest.length; i++) {
            const c = rest.charAt(i)
            if (c === "\n" || c === "\u2029")
                break
            if (WordFace.rightToLeft.test(c))
                return false
            if (!WordFace.neutral.test(c) && !/[0-9]/.test(c))
                return true
        }
        return true
    }

    /// For the automation; `Ctrl+A` reaches the field itself (`selectByKeyboard`).
    function selectAll() {
        field.selectAll()
    }
    function deselect() {
        field.deselect()
    }
    /// The selection as copied: the line as drawn (`held` — a cut name goes out cut, as read) over the same span, the
    /// rooms taken out.
    function copiedText() {
        const seated = cardText.seated
        const plain = pos => {
            let taken = 0
            for (const room of seated.all)
                taken += Math.max(0, Math.min(room[1], pos - room[0]))
            return pos - taken
        }
        return seated.held.text.substring(plain(field.selectionStart), plain(field.selectionEnd))
    }

    // ---- driven from outside ----------------------------------------
    // A gesture begun in the card's air: the pad under the card hands points down and the field turns them into
    // characters (`SweepPad`). The anchor is set once where the drag began, as the field's own drag does.
    /// Where the gesture started, in characters.
    property int grabAnchor: 0
    /// A point in another item's coordinates, clamped into this box on both axes and onto a line's words (`onLine`):
    /// outside it `positionAt` answers about the line alone, so a sweep from the padding picks the same character at
    /// both ends (`LineText.onLine`).
    function inBox(item, position) {
        const p = cardText.mapFromItem(item, position)
        return Qt.point(Math.max(0, Math.min(cardText.width - 1, p.x)),
                        cardText.onLine(Math.max(0, Math.min(cardText.height - 1, p.y))))
    }
    /// A height in this item moved onto the words of the line it stands on (`laidLines`). The field places a point by
    /// each line's words alone (`QTextDocumentLayout::hitTest` reads a line's natural rect): one in the room a line
    /// keeps over its words for a name's ground (`namedMarkup`) lands on the line's start, and one under the last line
    /// past the words — whatever its x.
    function onLine(y) {
        const lines = cardText.laidLines
        if (lines.length === 0)
            return y
        const last = lines[lines.length - 1]
        const at = Math.min(y, last.top + last.height - 1)
        for (const line of lines) {
            if (at < line.top + line.height)
                return Math.max(at, line.charTop)
        }
        return at
    }
    function anchorFrom(item, position) {
        const p = cardText.inBox(item, position)
        // Taking focus is what clears whichever field held the selection (one selection in the window); a press on
        // the words does the same on its own (`activeFocusOnPress`).
        field.forceActiveFocus()
        cardText.grabAnchor = field.positionAt(p.x, p.y)
        field.select(cardText.grabAnchor, cardText.grabAnchor)
    }
    function extendFrom(item, position) {
        const p = cardText.inBox(item, position)
        field.select(cardText.grabAnchor, field.positionAt(p.x, p.y))
    }

    /// The unwrapped width, off a ruler: the field's own `implicitWidth` follows its `width` once it wraps
    /// (rules-refs/app-ui.md「自然幅は隠した `Text` の ruler で測る」). Rounded up: a layout floors a fractional width,
    /// and a line asking for 79.28 given 79 wraps.
    implicitWidth: Math.ceil(ruler.implicitWidth)
    implicitHeight: (cardText.capLines > 0
                     ? Math.min(field.implicitHeight, cardText.lastKeptLine.top + cardText.lastKeptLine.height)
                     : field.implicitHeight) + cardText.nameFootRoom
    /// The baseline of the line a character stands on (`charRect` — `positionToRectangle` answers the line's top and
    /// height), off that line's own runs (`lineBaselines`): what a mark set in the sentence and a name's ground are
    /// drawn against (`NavIcon.wordBase`, `codeGrounds`). Read off the faces named instead, a line of a name's
    /// Japanese stands the ground off its ink by what the fallback face sets taller.
    function baselineAt(rect) {
        const i = cardText.lineAt(rect)
        const base = cardText.lineBaselines
        return i >= 0 && i < base.length ? base[i] : rect.y + face.ascent
    }
    /// Where the words' last line ends and that line's baseline, in this item's coordinates — what an owner stands
    /// something after the words on (the discard log's time, `RecoverPane`). One binding over the field's layout,
    /// since `positionToRectangle` is a call.
    readonly property point lastLineEnd: {
        const laid = field.contentWidth + field.contentHeight + cardText.width
        if (field.text === "" || field.length === 0 || laid <= 0)
            return Qt.point(0, cardText.baselineOffset)
        const end = field.positionToRectangle(field.length)
        return Qt.point(field.x + end.x, field.y + cardText.baselineAt(end))
    }
    /// The first line's, so a row can stand the sentence on another item's baseline (`Qt.AlignBaseline`), as
    /// `LineText`'s. A row that leaves it on its default vertical centring stands the sentence half its leading
    /// above the words beside it (the leading is filed under each line; 2–3px on macOS). The field answers the first
    /// line's ascent alone, not the room a sentence setting a name reserves over it (`namedMarkup`): where the field
    /// answers a position on that line is added (`laidLines`).
    baselineOffset: field.y + field.baselineOffset + (cardText.laidLines.length > 0 ? cardText.laidLines[0].charTop : 0)
    clip: cardText.clipped
    /// The whole line, where a name was cut (`holdsNames`): the ask for the window's tooltip, whose names behind their
    /// marks the seat reads off this field (`tipMarks`).
    readonly property alias tip: cutTip
    readonly property TipAsk cutTip: TipAsk {
        id: cutTip
        target: cardText
        asked: cardText.cutPointed
        words: cardText.text
    }

    FontMetrics {
        id: face
        font: field.font
    }
    /// The face the names are set in (`Words.codeMarkup`), at the line's size and weight.
    FontMetrics {
        id: codeFace
        font: WordFace.nameFont(cardText.pixelSize, cardText.weight)
    }
    /// That face's own `…`, the ruler a cut name's mark is set by (`CutMark.ruler`): for where the name's ground ends.
    TextMetrics {
        id: codeCut
        font: codeFace.font
        text: WordFace.cutGlyph
    }
    Text {
        id: ruler
        visible: false
        text: cardText.drawnText
        textFormat: cardText.drawnRich ? Text.RichText : Text.PlainText
        font: field.font
        wrapMode: Text.NoWrap
    }

    // The names' code grounds, under the words (`codeGrounds`).
    Repeater {
        model: cardText.codeGrounds
        CodeGround {
            required property var modelData
            wordStart: modelData.start
            wordEnd: modelData.end
            seatStart: modelData.seat
            marked: modelData.marked
            goesOn: modelData.goesOn
            name: modelData.last
            face: codeFace
            cutMarkAt: modelData.cutAt
            cutRuler: codeCut
            wordBaseline: modelData.baseline
            size: cardText.pixelSize
            bandTop: modelData.band.top
            bandBottom: modelData.band.bottom
            inkTop: modelData.band.inkTop
            inkBottom: modelData.band.inkBottom
        }
    }
    // Each laid line's runs set apart, one face each, never shown: a plain `Text`'s baseline is its line's ascent,
    // the faces it falls back to included — what the field set that line on (`lineBaselines`). Built only where the
    // words set a name (`lineRuns`).
    Repeater {
        id: lineRulers
        model: cardText.lineRuns
        Item {
            required property var modelData
            readonly property real ascent: Math.max(codeRun.text !== "" ? codeRun.baselineOffset : 0,
                                                    plainRun.text !== "" ? plainRun.baselineOffset : 0)
            visible: false
            Text {
                id: codeRun
                text: modelData.code
                textFormat: Text.PlainText
                font: codeFace.font
            }
            Text {
                id: plainRun
                text: modelData.plain
                textFormat: Text.PlainText
                font: field.font
            }
        }
    }
    TextEdit {
        id: field
        width: cardText.width
        text: cardText.drawnText
        // Pinned: AutoText guesses by whether a string looks like markup, and git's words can (a branch called `<b>`
        // would vanish). `markup` is escaped by the caller that built it, `namedMarkup` here.
        textFormat: cardText.drawnRich ? TextEdit.RichText : TextEdit.PlainText
        color: cardText.color
        onLinkActivated: href => cardText.linkAsked(href)
        font.family: cardText.mono ? Theme.monoFamily : Theme.uiFamily
        font.pixelSize: cardText.pixelSize
        font.weight: cardText.weight
        font.underline: cardText.underline
        horizontalAlignment: cardText.horizontalAlignment
        wrapMode: Text.Wrap
        readOnly: true
        // `selectByKeyboard` is off by default on a read-only field, and `Ctrl+A` goes with it.
        selectByMouse: true
        selectByKeyboard: true
        // No `persistentSelection`: one selection in the window, held by the field with the caret
        // (規約 §右のペインの字は掴める「選択は窓に 1 つだけ」).
        selectionColor: Theme.accent
        selectedTextColor: Theme.textOnAccent
        // The card's padding is the card's.
        padding: 0
        textMargin: 0
        HoverHandler {
            id: wordHover
        }
        // A sentence setting a name keeps room over each line (`setsName`), where the field's own hand lands a press
        // on the line's start (`onLine`): a press there is taken here and given to the field as a sweep's is
        // (`anchorFrom`, `extendFrom`) — a press anchors, Shift extends, a drag extends, a double press takes the
        // word, the hand's tremor before its release keeping it. A press on the words is the field's own
        // (`containmentMask`): a link's, a double or triple press's, a drag's by words. An area over the words would
        // take them all: a `MouseArea` keeps a double press it is shown (`QQuickMouseArea::mouseDoubleClickEvent`).
        MouseArea {
            id: roomHand
            /// A double press here took a word, which the moves until the release keep.
            property bool tookWord: false
            anchors.fill: parent
            enabled: cardText.setsName
            preventStealing: true
            cursorShape: Qt.IBeamCursor
            containmentMask: QtObject {
                function contains(point: point): bool {
                    return point.x >= 0 && point.x < roomHand.width && point.y >= 0 && point.y < roomHand.height
                        && cardText.onLine(point.y) !== point.y
                }
            }
            onPressed: mouse => {
                roomHand.tookWord = false
                if (mouse.modifiers & Qt.ShiftModifier) {
                    cardText.grabAnchor = field.cursorPosition === field.selectionEnd ? field.selectionStart
                                                                                   : field.selectionEnd
                    field.forceActiveFocus()
                    cardText.extendFrom(field, Qt.point(mouse.x, mouse.y))
                } else {
                    cardText.anchorFrom(field, Qt.point(mouse.x, mouse.y))
                }
            }
            onPositionChanged: mouse => {
                if (!roomHand.tookWord)
                    cardText.extendFrom(field, Qt.point(mouse.x, mouse.y))
            }
            onDoubleClicked: mouse => {
                const at = cardText.inBox(field, Qt.point(mouse.x, mouse.y))
                field.cursorPosition = field.positionAt(at.x, at.y)
                field.selectWord()
                roomHand.tookWord = true
            }
        }
        // Copied here where the line holds a room: the field's own copy would carry its spaces out.
        Keys.onPressed: event => {
            if (copier.item && event.matches(StandardKey.Copy) && field.selectedText !== "") {
                copier.item.copy(cardText.copiedText())
                event.accepted = true
            }
        }
    }
    // The name ceiling, in the names' own face (`holdsNames`).
    TextMetrics {
        id: capRuler
        font: codeFace.font
        text: "n".repeat(Theme.nameMaxChars)
    }
    /// A space in the field's own font and weight (`seatWidth`).
    TextMetrics {
        id: markSpace
        font: field.font
        text: "\u00a0"
    }
    // Each cut name's mark, over its clear `…` (`cutMarkSeats`). A selection draws the clear glyph in its own text
    // colour, so while the glyph is selected the mark stands on a patch of the selection's colour over it, in the
    // selection's text colour.
    Repeater {
        model: cardText.cutMarkSeats
        Item {
            id: seat
            required property var modelData
            readonly property bool selected: field.selectionStart <= seat.modelData.at
                                             && seat.modelData.at < field.selectionEnd
            Rectangle {
                visible: seat.selected
                x: seat.modelData.x
                y: seat.modelData.top
                width: seatMark.width
                height: seat.modelData.height
                color: field.selectionColor
            }
            CutMark {
                id: seatMark
                x: seat.modelData.x
                y: seat.modelData.baseline - seatMark.baselineOffset
                font: codeFace.font
                color: seat.selected ? field.selectedTextColor : seat.modelData.ink
            }
        }
    }
    // The marks, each in the room opened in front of its name, against that name's baseline (`baselineAt`) with a
    // step of the box under it for a stem that runs past it.
    Repeater {
        id: lineMarks
        // A record per mark, each holding all a mark reads (`seated`): a mark never reads another's by its index.
        model: {
            const seated = cardText.seated
            return seated.held.marks.map((mark, i) => ({ kind: mark[1], room: seated.rooms[i], name: seated.spans[i][0],
                                                         ink: cardText.nameInkOf(mark),
                                                         word: mark[3] > 0 ? seated.held.text.substr(mark[0], mark[3])
                                                                           : "" }))
        }
        NavIcon {
            id: lineMark
            required property var modelData
            /// Where the name came out (empty when it has no room yet), and where its room is drawn — before the name
            /// on a line set left to right, after it on one set right to left (`drawnSpan`). One binding over its
            /// inputs, since `charRect` is a call (rules/app-ui.md「メソッドはバインディングが依存を取らない」).
            readonly property rect seat: {
                const mark = lineMark.modelData
                if (mark.room <= 0 || field.text === "" || cardText.width <= 0 || cardText.height <= 0
                        || mark.name > field.length)
                    return Qt.rect(0, 0, 0, 0)
                return cardText.charRect(mark.name)
            }
            readonly property real roomLeft: {
                const mark = lineMark.modelData
                if (lineMark.seat.width <= 0 && lineMark.seat.height <= 0)
                    return 0
                return cardText.drawnSpan(mark.name - mark.room, mark.name, () => cardText.seatWidth).left
            }
            /// A name drawn apart with no mark of its own (`marks`' kind left empty).
            readonly property bool unmarked: lineMark.modelData.kind === ""
            visible: !lineMark.unmarked && (lineMark.seat.width > 0 || lineMark.seat.height > 0)
            kind: lineMark.unmarked ? "tree" : lineMark.modelData.kind
            // A sign on its name (デザイン規約 §アイコンの席 の修飾), in the middle of the room the line opened for it.
            set: "sign"
            size: cardText.pixelSize
            tint: lineMark.inkBeside(lineMark.modelData.ink)
            wordBase: Math.ceil(lineMark.size)
            nameAir: lineMark.modelData.word !== "" ? WordFace.nameAir(codeFace, lineMark.modelData.word) : 0
            width: cardText.seatWidth
            height: lineMark.wordBase + Theme.spaceXs
            x: Math.round(lineMark.roomLeft)
            y: Math.round(cardText.baselineAt(lineMark.seat)) - lineMark.wordBase
        }
    }
    // Built only on a line that holds a room: a helper is a second field, and most lines copy as they are.
    Loader {
        id: copier
        active: cardText.seated.all.length > 0
        sourceComponent: ClipboardHelper {}
    }

    // The cut mark, on the tail of the last kept line, over the card's ground so the line under it does not show
    // through. A line tall so the mark sits on that line's baseline.
    Rectangle {
        visible: cardText.clipped
        color: cardText.ground
        width: cardText.width - cardText.markLeft
        height: cardText.lastKeptLine.height
        x: cardText.markLeft
        y: cardText.lastKeptLine.top
        // On that line's baseline, where the field stands its words (`baselineAt`).
        CutMark {
            id: markLabel
            anchors.right: parent.right
            y: cardText.lastKeptLine.base - markLabel.baselineOffset
            color: cardText.color
            font: field.font
        }
    }
}
