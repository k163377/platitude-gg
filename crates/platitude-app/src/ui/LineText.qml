import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui
import platitude.ui.face

// One line a pane draws to be read, in a field the reader can take away (デザイン規約 §右のペインの字は掴める) — the
// one-line half of `CardText`. It cuts its width by clipping, not eliding: `TextEdit` has no `elide`, and an elided
// field would hand over `Yuki Tana…`. The whole value stays in the field and a mark on the ground says it was cut
// (デザイン規約 §hover のツールチップ「切ったのは見えている量であって、持ち帰れる量ではない」); a cut line is read in full
// in the card its row opens.
//
// A value holding a letter written right to left and cut at its end is clipped from the edge its line ends at — the
// left one for a value read from the right — as far as `CutName` hides one (`Bidi.hiddenEnd`). A middle or a start
// cut of it cannot be made by clipping: its last letter can be drawn anywhere on the line, and what a clip leaves at
// an edge is the head of a word whose end is the value's (a path opening in Hebrew keeps its file's name in the middle
// of the line). Such a value too wide for the line is cut as a name drawn in pieces is (`CutName`), the field holding
// it as that part lays it out — whole, its `…` under the mark (`Bidi.turnedLine`) — and a selection of it is read back
// off the value (`taken`): across the `…`, what the cut left out with it.
Item {
    id: line

    /// The value in full — including whatever the width is hiding.
    property string text: ""
    /// The line as rich-text markup where one word wears its own colour, its pieces escaped (`Words.inked`); empty
    /// otherwise.
    /// `text` stays the plain sentence either way — callers measure and read it back. Only the tail cut takes markup:
    /// a middle cut spells the head from `text`, which would come out in the wrong colour.
    property string markup: ""
    property color color: Theme.textPrimary
    property real pixelSize: Theme.fontMd
    property int weight: Font.Normal
    /// The mono family (a hash — デザイン規約 §git 用語のコード表記) instead of the UI one. A bool, not a family: a
    /// caller's family would skip Theme's per-OS fallback.
    property bool mono: false
    /// Added to the space between words. Negative only in `CodeChip`, where a mono space would split a command and its
    /// flag into two words on one ground.
    property real wordSpacing: 0
    /// The opaque ground the cut mark is drawn on, over the glyphs it cuts. Off a pane, hand in the ground beneath
    /// (`CommitHoverCard`'s credit line): left at the pane's, the `…` stands in a pane-coloured box on the card.
    property color ground: Theme.bgBase
    /// Whatever is laid over `ground` where this line stands (a row's hover wash). The mark's patch wears both
    /// layers, or it reads as a box around the `…`.
    property color groundOverlay: "transparent"
    /// Where that overlay stands down the line, in the line's y: the whole line, or for words on a ground shorter than
    /// their line box (a code ground, `NameRun`) that ground's band — the code face's line box is taller than its
    /// ground by an amount of each OS's own (rules-refs/app-ui.md「コードの地は `CodeGround` 1 つ」), and an overlay the
    /// line's height stands out of the ground as a tab over and under the `…`.
    property real overlayTop: 0
    property real overlayHeight: line.height
    /// A press on the words starts a selection here. Off only where a control stands over the words (the hash plate,
    /// the parent link); the selection is then driven in from beside (`SweepRoom`, `anchorFrom`).
    property bool grabbable: true
    /// Stands to be measured by and draws nothing to read: a screen reader is not told of it.
    property bool measureOnly: false
    /// Which end goes when the value is too wide: `"end"` (names, stamps — the head tells them apart), `"start"`, or
    /// `"middle"` (paths told apart by both ends — `DiffPaneHeader`'s, through `NameRun`); the same choice as
    /// `CutName.cutAt`. A middle cut
    /// is held like `"start"`, with the head painted onto the mark's ground beside the `…`, so the copy stays whole.
    property string cutAt: "end"

    /// The value is wider than the line — what `Text.truncated` says on a Label, and what a headless run reads.
    readonly property bool clipped: line.tooWide && (turnedCut.item === null || turnedCut.item.cutting)
    readonly property bool tooWide: Math.ceil(ruler.implicitWidth) > line.width + 0.5
    /// The cut is taken from the head (or the middle): the words are held against the far edge, the mark at the near
    /// one.
    readonly property bool cutsHead: (line.cutAt === "start" || line.cutAt === "middle") && line.clipped
                                     && line.turned === null
    /// The value as cut and laid out whole, where it is too wide, holds a letter written right to left and is cut in
    /// its middle or at its start (`Bidi.turnedLine`); null for any other.
    readonly property var turned: turnedCut.item !== null ? turnedCut.item.turned : null
    /// What an end cut hides of a value holding such a letter (`Bidi.hiddenEnd`), in the words' own x; null for any
    /// other. The words are held back from the line's left edge where that is the side hidden (`hiddenLeft`).
    readonly property var hidden: line.cutAt === "end" && line.clipped && Bidi.rightToLeft.test(line.text)
        ? Bidi.hiddenEnd(field.font, line.text, Clusters.bounds(line.text), Math.max(0, line.width - line.markInk),
                         Bidi.fieldLeftToRight(line.text)) : null
    readonly property bool hiddenLeft: line.hidden !== null && !line.hidden.onward
    /// A middle cut's head, drawn ahead of the mark on its patch: split where `Text.ElideMiddle` would at this width.
    readonly property string markHead: line.cutAt === "middle" && line.clipped && line.turned === null
                                       ? line.headOf(middleRuler.elidedText) : ""
    /// What the patch holds: the cut mark (`CutMark`), behind a middle cut's head.
    readonly property real markInk: (line.markHead !== "" ? markHeadLabel.implicitWidth : 0) + cutMark.implicitWidth
    /// Where an end cut's mark starts: the far edge of the last character standing whole before it. Cut by the pixel,
    /// a character stands half under the mark and reads as another (`12` as `1` and a stroke). One binding over what
    /// moves the answer, since `positionAt` is a call (rules/app-ui.md「メソッドはバインディングが依存を取らない」).
    /// Held, with `tailSlack`, by `tests/qml/tst_linecut.qml`.
    readonly property real markAt: {
        const room = Math.max(0, line.width - line.markInk)
        if (line.turned !== null)
            return line.turned.left
        if (line.hidden !== null)
            return line.hiddenLeft ? 0 : line.hidden.left
        if (!line.clipped || line.cutsHead || field.text === "" || field.contentWidth <= 0)
            return room
        // Asked on the line's first row: below the line a field answers with its last character.
        let at = field.positionAt(room, 0)
        const edge = field.positionToRectangle(at).x
        // `positionAt` answers the nearer edge, which can be the one past the room. Under a pixel past it is the
        // character's own air and it stands: a holder that sized the line for a count of characters rounds its sum
        // apart from the mark's width here, and comes out a fraction short of the last one (`HashPlate.hashWidth`
        // under a face of fractional advances).
        if (edge < room + 1 || at <= 0)
            return Math.min(edge, room)
        // Back to the edge before it — past every position inside a character of several code units, each of which
        // answers that character's far edge.
        let back = edge
        while (at > 0 && back >= edge)
            back = field.positionToRectangle(--at).x
        return Math.min(back, room)
    }
    /// How far a head cut draws the words back from the far edge, so the first character past the mark stands whole:
    /// held hard against that edge, whatever character the mark's end falls in shows its back half. The same binding
    /// as `markAt`, read off where the words would stand unmoved (not `field.x`, which this feeds).
    readonly property real tailSlack: {
        if (!line.cutsHead || field.text === "" || field.contentWidth <= 0)
            return 0
        const from = line.markInk - (line.width - field.width)
        const at = field.positionAt(from, 0)
        const edge = field.positionToRectangle(at).x
        // `positionAt` answers the nearer edge, which can be the one the mark still covers — by under a pixel, the
        // character's own air, and it stands (as `markAt`).
        const next = edge > from - 1 || at >= field.length ? edge : field.positionToRectangle(at + 1).x
        return Math.max(0, next - from)
    }
    /// How wide the mark is, with a middle cut's head (`markInk`): what a holder that cuts the value back to a word of
    /// its own choosing leaves past that word (`CommitAuthorRow.dateHourRoom` / `dateDayRoom`).
    readonly property real markWidth: line.markInk
    /// Where the words' advance ends, in the line's x: the value's own width, or cut at its head (or middle), the far
    /// edge less `tailSlack`, or the end of the line a value that turns is laid out in. What a code ground behind the
    /// words ends by (`NameRun`, `CodeGround.wordEnd`). No answer for a cut at the end, which ends on its mark: this
    /// reads past the line there.
    readonly property real wordsEnd: line.turned !== null ? line.turned.width : field.x + ruler.implicitWidth
    /// What is selected right now: what a copy takes, and what a run with no pointer to drag with reads.
    readonly property string selected: line.turned === null ? field.selectedText
        : line.text.substring(line.taken(field.selectionStart), line.taken(field.selectionEnd))
    /// A value a `SweepPad` walking a card can land a sweep on.
    readonly property bool sweepable: true
    /// The keyboard is here, which `Ctrl+C` needs and a selection alone does not say.
    readonly property alias hasCaret: field.activeFocus
    /// The output side of `grabbable`, for runs.
    readonly property alias grabs: field.selectByMouse
    /// Where the caret ended up, for a run that has to say why a drag came away with nothing.
    readonly property alias caretPos: field.cursorPosition

    /// Selects the whole value, for automation and `Ctrl+A`; takes the caret first, as `Ctrl+A` does. `Ctrl+A` comes
    /// only to the field with the focus, so a selection made without it is a second way no hand can take, and
    /// `details-select-away` would go green for ever (規約 §右のペインの字は掴める「選択は窓に 1 つだけ」).
    function selectAll() {
        field.forceActiveFocus()
        field.selectAll()
    }
    function deselect() {
        field.deselect()
    }
    /// The place in the value of the place `at` in the field, where it holds the value as cut (`turned`): counted from
    /// the value's start up to the `…`, and from its end past it.
    function taken(at) {
        const cut = turnedCut.item
        return at <= line.turned.at
            ? Math.max(0, Math.min(cut.headText.length, at - line.turned.rim))
            : line.text.length - Math.max(0, Math.min(cut.tailText.length,
                                                      field.length - line.turned.rim - at))
    }
    /// The head of the value as `elided` cuts it (`WordFace.cutPoint`); empty for no cut.
    function headOf(elided) {
        const at = WordFace.cutPoint(line.text, elided)
        return at >= 0 ? elided.substring(0, at) : ""
    }
    /// Where the character at `index` starts in the value as laid out, for a holder that cuts it back to a head of its
    /// own choosing and sizes the line to that head and the mark (`BuildLine.cutWidth`). The field's face and `length`
    /// (notified with its text) are read here so a binding calling this follows them (rules/app-ui.md
    /// 「メソッドはバインディングが依存を取らない」): such a binding runs as soon as the value it prices moves, before the
    /// field takes it (`BuildLine.gitWidth` as git's version comes in), and again once the field holds it. Asked only
    /// at a place the field has — past either end Qt warns at every place.
    function edgeAt(index) {
        const font_ = field.font
        return field.positionToRectangle(Math.max(0, Math.min(index, field.length))).x
    }

    // ---- driven from outside ----------------------------------------
    // For words a control stands over: the press's owner hands the gesture down in its own coordinates.
    /// Where the gesture started, in characters.
    property int grabAnchor: 0
    /// A point in `item`'s coordinates, in the field's own. The height is clamped: a one-line field asked above or
    /// below its box answers with the line's ends. The x is the field's, not this item's — a field cutting its head
    /// hangs off the near edge (negative `field.x`).
    function onLine(item, position) {
        const p = line.mapFromItem(item, position)
        return Qt.point(p.x - field.x, Math.max(0, Math.min(line.height - 1, p.y - field.y)))
    }
    function anchorFrom(item, position) {
        const p = line.onLine(item, position)
        // Taking the caret clears the selection of whatever field held it (no `persistentSelection`).
        field.forceActiveFocus()
        line.grabAnchor = field.positionAt(p.x, p.y)
        field.select(line.grabAnchor, line.grabAnchor)
    }
    function extendFrom(item, position) {
        const p = line.onLine(item, position)
        field.select(line.grabAnchor, field.positionAt(p.x, p.y))
    }

    /// Measured off `ruler`, since a squeezed field answers with its box
    /// (rules-refs/app-ui.md「自然幅は隠した `Text` の ruler で測る」), and rounded up, since a layout hands out the
    /// whole pixel below (rules-refs/app-ui.md「自然幅の上限は切り上げる」).
    implicitWidth: Math.ceil(ruler.implicitWidth)
    implicitHeight: field.implicitHeight
    // The field's own, for a holder that sets words of two faces on one line (`CommitAuthorRow.firstBase` /
    // `secondBase`).
    baselineOffset: field.y + field.baselineOffset
    clip: line.clipped

    Text {
        id: ruler
        visible: false
        text: line.markup !== "" ? line.markup : line.text
        textFormat: line.markup !== "" ? Text.RichText : Text.PlainText
        font: field.font
        wrapMode: Text.NoWrap
    }
    /// Where a middle elide would split at this width; no text in the other modes, so nothing is laid out twice — the
    /// elide is every mode's, and where a `cutAt` nothing knows throws. The room it keeps for its `…` is the mark's
    /// (`CutMark`).
    TextMetrics {
        id: middleRuler
        font: field.font
        elide: WordFace.elideOf(line.cutAt)
        elideWidth: line.width
        text: line.cutAt === "middle" ? line.text : ""
    }
    // How a value that turns is cut, worked out and never drawn. Built only for one too wide for the line, and for a
    // line with some width: in none a name is neither cut nor drawn (`CutName`), and the field would draw all of it.
    Loader {
        id: turnedCut
        active: line.tooWide && line.width > 0 && line.cutAt !== "end" && line.markup === ""
                && Bidi.rightToLeft.test(line.text)
        width: line.width
        sourceComponent: CutName {
            inked: false
            closed: true
            text: line.text
            cutAt: line.cutAt
            mono: line.mono
            pixelSize: line.pixelSize
            weight: line.weight
            wordSpacing: line.wordSpacing
        }
    }
    // Built only while the field holds less than the value: its own copy would carry the cut out.
    Loader {
        id: copier
        active: line.turned !== null
        sourceComponent: ClipboardHelper {}
    }

    TextEdit {
        id: field
        // Cutting the head: as wide as the words, held against the far edge less what stands the first character past
        // the mark whole (`tailSlack`); the item clips what hangs off. Hiding the left of a value read from the right:
        // what stays of it straight after the mark.
        width: line.cutsHead || line.hiddenLeft ? Math.max(line.width, Math.ceil(ruler.implicitWidth)) : line.width
        x: line.cutsHead ? line.width - field.width - line.tailSlack
         : line.hiddenLeft ? line.markInk - line.hidden.right : 0
        // The line in the middle of the box, where a `Label` of the same face stands. A field files the face's leading
        // under its line (Hiragino Sans: 7px at `fontMd`), so beside a label the words stand half of it high, and an
        // underline at the box's foot hangs all of it under them. Whole pixels; nothing where the face has no leading,
        // and nothing for a `markup` line, whose ruler is rich text and carries the leading as the field does.
        y: Math.floor((field.implicitHeight - ruler.implicitHeight) / 2)
        height: line.height
        // Against the left edge whatever the first letter: left to its own choice the field sets a value opening on a
        // letter written right to left against the right one, off the edge every value starts at.
        horizontalAlignment: TextEdit.AlignLeft
        text: line.markup !== "" ? line.markup : line.turned !== null ? line.turned.text : line.text
        // Pinned: `AutoText` guesses, and a branch called `<b>` would vanish. `markup` is escaped by the caller that
        // built it.
        textFormat: line.markup !== "" ? TextEdit.RichText : TextEdit.PlainText
        color: line.color
        font.family: line.mono ? Theme.monoFamily : Theme.uiFamily
        font.pixelSize: line.pixelSize
        font.weight: line.weight
        font.wordSpacing: line.wordSpacing
        wrapMode: Text.NoWrap
        readOnly: true
        selectByMouse: line.grabbable
        // Where the words take no press, the caret comes only with a sweep's selection — a press on a value is no
        // reason to take the arrows from the graph.
        activeFocusOnPress: line.grabbable
        // Off by default on a read-only field, taking `Ctrl+A` with it — the only way to reach a tail the width cut.
        // On even without `grabbable`: `Ctrl+C` has to reach a swept selection.
        selectByKeyboard: true
        // No `persistentSelection` — one selection in the window, camera included
        // (規約 §右のペインの字は掴める「選択は窓に 1 つだけ」).
        selectionColor: Theme.accent
        selectedTextColor: Theme.textOnAccent
        padding: 0
        textMargin: 0
        // On the field: ignoring the line around it leaves the field told.
        Accessible.ignored: line.measureOnly
        Keys.onPressed: event => {
            if (copier.item && event.matches(StandardKey.Copy) && field.selectedText !== "") {
                copier.item.copy(line.selected)
                event.accepted = true
            }
        }
    }

    // The cut mark, on an opaque patch over the glyphs it cuts, at the end the cut was taken from (the shape `CardText`
    // draws for its height cap). An end cut's patch runs from the last whole character to the line's end (`markAt`);
    // at the line's left edge, and over the `…` of a value that turns, it is as wide as that glyph.
    Rectangle {
        visible: line.clipped
        color: line.ground
        width: line.cutsHead || line.hiddenLeft || line.turned !== null ? line.markInk : line.width - line.markAt
        height: line.height
        x: line.cutsHead ? 0 : line.markAt
        Rectangle {
            y: line.overlayTop
            width: parent.width
            height: line.overlayHeight
            color: line.groundOverlay
        }
        // Both on the words' own baseline, not at the patch's middle: the two are half a pixel apart where the face's
        // leading is odd, and each rounds its own way — the head of a path cut in its middle would stand a pixel off
        // its tail. The mark is drawn (`CutMark`).
        PlainTextLabel {
            id: markHeadLabel
            visible: line.markHead !== ""
            y: field.y + field.baselineOffset - markHeadLabel.baselineOffset
            text: line.markHead
            color: line.color
            font: field.font
        }
        CutMark {
            id: cutMark
            x: line.markHead !== "" ? markHeadLabel.implicitWidth : 0
            y: field.y + field.baselineOffset - cutMark.baselineOffset
            color: line.color
            font: field.font
        }
    }
}
