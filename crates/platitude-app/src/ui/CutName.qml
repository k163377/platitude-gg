import QtQuick
import platitude.ui
import platitude.ui.face

// A name in a column narrower than itself, cut so the column keeps both of its edges
// (規約 §寸法「列に並ぶ名前の省略は、余りを切れ目へ入れる」). `Text.ElideMiddle` alone draws what fits from the left, so the
// unused width piles up at the right edge, differently on every row — the column's edge frays, and the hex tails that
// tell generated branch names apart stop lining up; and it can stop up to two characters short, as it gives one back
// to each end at a time. So the cut is filled out here a character at a time, the column used to its edge, and the
// leftover (under one character) goes into the cut, half either side of the mark: there it reads as "something is
// missing", never as a space inside a word, and neither edge moves.
//
// A sentence (`cutAt: "end"`, a commit's subject) keeps only its head, filled the same way, with the mark pinned to
// the column's right edge (規約 §寸法「文の省略は末尾で、印は列の右辺に貼る」): a sentence has no telling tail to keep,
// and a mark set right after the text lands where the elide stopped — a character short on some rows — so the `…`
// would stand at a different x on every row. The leftover goes in front of the mark.
//
// A line that stands alone, in no column (`closed`), is cut the same way and drawn as `Text.elide` draws its cut: the
// pieces closed up — the mark straight after the head, the tail straight after the mark — and the leftover past them.
// A cut at its start (`cutAt: "start"`) keeps its tail against the right edge, the mark straight before it.
//
// A text holding a letter written right to left is laid out whole with its `…`, on the line it stands on uncut, and
// drawn either side of it (`Bidi.turnedLine`), so its letters keep the order they have there: what stands left of
// the mark against the left edge, what stands right of it against the right — one opening on such a letter reads from
// the right, its head there and its tail at the left. Cut at its end, the line is hidden from the edge it ends at
// (`Bidi.hiddenEnd`), as a browser cuts one: a sentence of them ends on a mark at the left edge, and a name of the
// other way of writing in it keeps the letters that stand next to what is read before it.
//
// The name in full stays the row's hover (規約 §hover のツールチップ).
Item {
    id: cut

    /// The name in full.
    property string text: ""
    property color color: Theme.textPrimary
    property int weight: Font.Normal
    property real pixelSize: Theme.fontMd
    /// Letter spacing (the tab strip's tracking, `TabMetrics.titleTracking`). Set it here, not on the labels: the
    /// rulers measure through this font, so spacing set past them draws wider than it measured.
    property real letterSpacing: 0
    /// Set in git's own family, as a name set as code is (`NameRun`, デザイン規約 §ref の種別「文の中の名前」).
    property bool mono: false
    /// Added to the space between words (a code word's, `CodeGround`).
    property real wordSpacing: 0
    /// Where the mark falls: `middle` for a name (told apart by both of its ends), `end` for a sentence (read from the
    /// left, and nothing after the cut is worth keeping), `start` for a line set against the right edge whose end says
    /// it.
    property string cutAt: "middle"
    /// The pieces closed up, the leftover past them, as `Text.elide` lays its cut out — a line in no column. Off, the
    /// leftover goes into the cut (a name) or in front of the mark (a sentence), so a column keeps its edges.
    property bool closed: false
    /// The line stands for more lines past it (the first of a message): it ends on the mark where it fits with it, as
    /// a label held to one line ends.
    property bool more: false
    /// The face the name is drawn in, for a holder that sets a mark by the words (`WordFace.capitalDrop`).
    readonly property font font: headLabel.font
    /// Whether the pieces are drawn. False where something else draws the same name here (`NameCell.whole`); the cut
    /// is still worked out, so the column keeps its width and `cutting` keeps answering.
    property bool inked: true

    /// The two halves that are drawn, and whether the mark stands between them — `cutting` is how a caller asks
    /// whether the name was cut (`Text.truncated` means nothing here). A line hidden from its end (`Bidi.hiddenEnd`)
    /// has no halves: the head holds all of it. Written by `relayout()`: a binding that writes to the ruler it reads
    /// would retrigger itself forever.
    property string headText: ""
    property string tailText: ""
    property bool cutting: false
    /// The cut text as laid out whole, where it holds a letter written right to left (`Bidi.turnedLine`,
    /// `Bidi.hiddenEnd`); null for any other, drawn in its two halves. Written with them.
    property var turned: null
    /// What stands left of the mark, and right of it.
    readonly property real leftInk: cut.turned !== null ? cut.turned.left : headLabel.implicitWidth
    readonly property real rightInk: cut.turned !== null ? cut.turned.width - cut.turned.right : tailLabel.implicitWidth
    /// Where the ink ends: the name's own width while it is whole; cut, the column's edge — a cut not closed up pins
    /// its last piece there, as a cut at the start always does — and, closed up, the end of its pieces, short of the
    /// edge by what no glyph fills. What a mark on the name's shoulder is placed against.
    readonly property real inkWidth: !cut.cutting ? headLabel.implicitWidth
        : cut.closed && cut.cutAt !== "start" ? markLabel.x + markLabel.implicitWidth + cut.rightInk : cut.width
    /// The cut mark's width (`CutMark`): the least a holder hands a name it lets cut, so the cut still says so.
    readonly property real markWidth: markLabel.implicitWidth

    function relayout() {
        const whole = cut.text
        // The whole name goes onto `measure` here, before any branch, so `implicitWidth` never lags the text (a
        // binding would answer `textChanged` in an unwritten order). The fit test below reuses it, and an unchanged
        // text (a column drag) costs no layout.
        measure.font = headLabel.font
        measure.text = whole
        // Both rulers take the face here too: a run from the label's `fontChanged` comes before a binding on that font
        // has answered, and would cut for the face the label has just left (a menu's family arrives after its rows).
        probe.font = headLabel.font
        // Read after that write: a caller sizing the box off `implicitWidth` (a tab is as wide as its name:
        // `TabItemDelegate.width` → `titleEase` → this item's margin) re-enters this function from those two lines,
        // and a width read earlier would lay a cut for a column that is gone back over the nested answer. `TabPin`
        // runs the same arithmetic and comes out right — "one name, one width, crushed in one place only" is this
        // defect's shape. It shows in no width and no picture: `crushed=` / `kept=` of `tab-widths` / `tab-pin` /
        // `tab-pin-go` say it (`TabProbe.tabNamesCrushed`, `nameKept`). Pinned without a window by `tst_tabwidths.qml`
        // (`test_a_name_is_cut_against_the_column_it_ends_up_in_not_the_one_it_replaced`).
        const box = cut.width
        // No name or no column yet (a delegate is built before layout): the anchored labels would otherwise draw the
        // whole name over the row's neighbours.
        if (whole === "" || box <= 0) {
            cut.drawCut("", "", false)
            return
        }
        if (measure.advanceWidth <= box && !cut.more) {
            cut.drawCut(whole, "", false)
            return
        }
        if (cut.more && measure.advanceWidth + cut.inkOf(WordFace.cutGlyph) <= box) {
            cut.drawCut(whole, "", true)
            return
        }
        const room = box - cut.inkOf(WordFace.cutGlyph)
        // Where each character starts (`Clusters`): a cut falls between two, and the steps below move one at a time.
        const bounds = Clusters.bounds(whole)
        const turns = Bidi.rightToLeft.test(whole)
        if (cut.cutAt === "end" && turns) {
            cut.drawCut(whole, "", true, Bidi.hiddenEnd(headLabel.font, whole, bounds, room, Bidi.leftToRight(whole)))
            return
        }
        // Start from the elide's answer: it breaks only where text may break (never inside a surrogate pair or a
        // cluster).
        probe.elideWidth = box
        probe.text = whole
        const elided = probe.elidedText
        // How much of the name it kept either side, its additions round the `…` not counted (`WordFace.cutOf`).
        const kept = WordFace.cutOf(whole, elided)
        const toEnd = cut.cutAt === "end"
        const toStart = cut.cutAt === "start"
        let head = kept !== null ? kept.head : 0
        let tail = !toEnd && kept !== null ? kept.tail : 0
        // A piece in the forms its letters take inside the name, as it is drawn (`Bidi.joinedPart`) — asked only of a
        // name that can hold such a letter: this runs at every width a column is dragged through.
        const part = (from, to) => turns ? Bidi.joinedPart(whole, from, to) : whole.substring(from, to)
        const headTo = to => cut.inkOf(part(0, to))
        const tailOf = count => cut.inkOf(part(whole.length - count, whole.length))
        let headInk = headTo(head)
        let tailInk = tailOf(tail)
        // …which can run past the column (a middle cut of a small face, by a few pixels — `fontSm`, the WORKTREES rows'
        // branch column, `NavRowBody.branchSeat`): the tail would then be drawn over the mark. Taken back a character
        // at a time from the longer half until it fits; `tst_cutname.qml` walks the width a pixel at a time.
        while (headInk + tailInk > room && head + tail > 0) {
            if (head >= tail) {
                head -= cut.stepBack(bounds, head)
                headInk = headTo(head)
            } else {
                tail -= cut.stepOn(bounds, whole.length - tail)
                tailInk = tailOf(tail)
            }
        }
        // Fill the column, the tail first: a generated name is told apart by its end
        // (規約 §git 用語のコード表記「ref の省略は中央」). A cut at the end grows only the head, at the start only the tail.
        // A character at a time, not a binary search (built, measured, no difference): the elide's answer starts within
        // two characters of the fit, so this goes round two or three times. Propose a search again only with a new
        // measurement; what cutting costs is measuring the whole name (`measure`, and `probe`'s elide), not this loop.
        for (;;) {
            let grew = false
            const back = toEnd ? 0 : cut.stepBack(bounds, whole.length - tail)
            if (back > 0 && head + tail + back <= whole.length) {
                const ink = tailOf(tail + back)
                if (headInk + ink <= room) {
                    tail += back
                    tailInk = ink
                    grew = true
                }
            }
            const on = toStart ? 0 : cut.stepOn(bounds, head)
            if (on > 0 && head + tail + on <= whole.length) {
                const ink = headTo(head + on)
                if (ink + tailInk <= room) {
                    head += on
                    headInk = ink
                    grew = true
                }
            }
            if (!grew)
                break
        }
        // No space beside the mark: a cut landing on a word's edge would read as a gap beside the `…`.
        cut.drawCut(whole.substring(0, head).replace(/\s+$/, ""),
                    tail > 0 ? whole.substring(whole.length - tail).replace(/^\s+/, "") : "", true)
    }
    /// Hands the pieces the cut was worked out to: the two halves, whether the mark stands between them, and the whole
    /// line they make where a letter in the name is written right to left — `hidden` the one worked out already.
    function drawCut(head, tail, cutting, hidden) {
        const whole = cut.text
        let turned = hidden ?? null
        if (turned === null && cutting && Bidi.rightToLeft.test(whole)) {
            const ahead = Bidi.joinedPart(whole, 0, head.length)
            turned = Bidi.turnedLine(headLabel.font, ahead + WordFace.cutGlyph
                                         + Bidi.joinedPart(whole, whole.length - tail.length, whole.length),
                                         ahead.length, Bidi.leftToRight(whole))
        }
        cut.headText = head
        cut.tailText = tail
        cut.turned = turned
        cut.cutting = cutting
    }

    /// The advance of a piece of the name. Only `advanceWidth` equals the labels' `implicitWidth`; TextMetrics' other
    /// measures do not (`BandWidest`).
    function inkOf(part) {
        probe.text = part
        return probe.advanceWidth
    }

    /// How many code units the character from `at` on takes, and the one back from it: a cluster of the name
    /// (`Clusters.bounds`, handed in as `bounds`), so a surrogate pair is never halved, an accent never parted from its
    /// letter, nor a joined emoji or a flag split. 0 past either end.
    function stepOn(bounds, at) {
        const next = bounds.find(bound => bound > at)
        return next === undefined ? 0 : next - at
    }
    function stepBack(bounds, at) {
        let back = at
        for (const bound of bounds) {
            if (bound >= at)
                break
            back = bound
        }
        return at - back
    }

    // Rounded up once here for every caller (rules-refs/app-ui.md「自然幅の上限は切り上げる」). A closed cut stands in for
    // a label, and is as wide as that label (`lineRuler`).
    implicitWidth: Math.ceil(cut.closed ? lineRuler.implicitWidth : measure.advanceWidth)
    implicitHeight: headLabel.implicitHeight
    // The label's own, its centring in the box included: a mark set beside the name stands on it (`NavIcon.wordBase`).
    baselineOffset: headLabel.baselineOffset
    onTextChanged: cut.relayout()
    onMoreChanged: cut.relayout()
    onWidthChanged: cut.relayout()
    Component.onCompleted: cut.relayout()

    /// Two rulers, both written by `relayout()` — text and face: `measure` holds the whole name (the fit test and
    /// `implicitWidth`), `probe` the pieces — set a dozen times per relayout, so nothing binds to it.
    TextMetrics {
        id: measure
    }
    /// The whole line as a label lays it out, for a closed cut's width: a label sizes its text past the metrics'
    /// advance (a pixel: the words `Discard hunk` set at `fontSm`).
    PlainTextLabel {
        id: lineRuler
        visible: false
        text: cut.closed ? cut.text : ""
        font: headLabel.font
    }
    TextMetrics {
        id: probe
        elide: cut.cutAt === "end" ? Text.ElideRight : cut.cutAt === "start" ? Text.ElideLeft : Text.ElideMiddle
    }

    // The three pieces, centred vertically (`Text.AlignVCenter`): a `Label` draws at the top of its box, and callers
    // pass boxes taller than the line on purpose — `CarriedPane`'s name seat, `DiffPaneHeader`, `CloneDialog`'s framed
    // field — where the name alone would float up off the heading beside it and off a tree mark set by it. Checked by
    // `carried-stand topic --preset carried`, `carried-read <name> --preset carried`, `clone-dialog` (a modal box:
    // overlay.png). The head is what is centred, and the tail and the mark stand on its baseline: centred each on its
    // own line box, a head of Japanese stood a pixel off its Latin tail. The head against the left edge whatever the
    // name's first letter: a label left to its own choice sets a name opening on letters written right to left against
    // the right edge, off the column every name starts in. Where the text is laid out whole (`turned`), each label
    // holds the whole of it and shows its own side of the `…`.
    PlainTextLabel {
        id: headLabel
        visible: cut.inked
        x: cut.turned !== null && cut.cutAt === "start" ? markLabel.x - cut.leftInk : 0
        width: cut.turned !== null ? cut.leftInk : cut.width
        height: cut.height
        clip: cut.turned !== null
        horizontalAlignment: Text.AlignLeft
        verticalAlignment: Text.AlignVCenter
        text: cut.turned !== null ? cut.turned.text : cut.headText
        color: cut.color
        font.family: cut.mono ? Theme.monoFamily : Theme.uiFamily
        font.pixelSize: cut.pixelSize
        font.weight: cut.weight
        font.letterSpacing: cut.letterSpacing
        font.wordSpacing: cut.wordSpacing
        // The family arrives with the window and the size with the caller; either changes what fits.
        onFontChanged: cut.relayout()
    }
    // Against the right edge; straight after the mark where the cut is closed up.
    PlainTextLabel {
        id: tailLabel
        x: cut.closed && cut.cutAt !== "start" ? markLabel.x + markLabel.implicitWidth : cut.width - cut.rightInk
        y: headLabel.y + headLabel.baselineOffset - tailLabel.baselineOffset
        width: cut.rightInk
        clip: cut.turned !== null
        horizontalAlignment: Text.AlignRight
        visible: cut.inked && cut.cutting && cut.rightInk >= 0.5
        text: cut.turned !== null ? cut.turned.text : cut.tailText
        color: cut.color
        font: headLabel.font
    }
    // On the name's baseline (`CutMark` stands on the baseline it is set on).
    CutMark {
        id: markLabel
        y: headLabel.y + headLabel.baselineOffset - markLabel.baselineOffset
        visible: cut.inked && cut.cutting
        color: cut.color
        font: headLabel.font
        // In the middle of the cut, the sub-character leftover split either side of the mark, and never left of the
        // head's end (a hair-wide measure would draw the mark over it). A cut at the end pins it to the edge the
        // sentence ends at — the right one, or the left for one read from the right —, a cut at the start sets it
        // straight before the tail, and closed up it stands straight after what stands left of it.
        x: cut.cutAt === "start" ? cut.width - cut.rightInk - markLabel.implicitWidth
           : cut.closed ? cut.leftInk
           : cut.cutAt === "end" ? (cut.turned === null || cut.turned.onward ? cut.width - markLabel.implicitWidth : 0)
           : Math.max(cut.leftInk, (cut.leftInk + cut.width - cut.rightInk - markLabel.implicitWidth) / 2)
    }
}
