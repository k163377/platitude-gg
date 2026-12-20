pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.face
import platitude.ui.hover

// The commit's own hash over its parents', rows aligned right. Each hash is a control and a value: a press that lets go
// where it landed is the control's (copy the hash / go to that parent), one that travels drags over the digits
// (デザイン規約 §右のペインの字は掴める). A `TextEdit` takes the press wherever it is drawn — `selectByMouse: false`
// does not let it fall through to the control above — so the words take none (`grabbable: false`) and a hand over each
// face (`RowHand`) hands drags down to them; without the hand, a click on the digits never reaches the control
// (`tst_hashplate`). Both values are also swept from the row's gaps (`SweepRoom`,
// rules-refs/app-ui.md「右パネルの値は掴める字」). Headless: `hash-tip` / `hash-tip-counting` (the copy tip),
// `details-hand`, `details-sweep`.
// The parents share one line under the own hash, cut to the room the row leaves it (`CommitAuthorRow.parentRoom`):
// `←`, then each parent's short hash in git's order (`fontSm` mono, `textLink`), `, ` between them (user decision —
// ask before changing). One hash is one target, its tip `Go to parent commit`.
ColumnLayout {
    id: plate

    property string sha8: ""
    property string fullSha: ""
    /// Every parent, full hex in git's order (`DetailsModel.parentHexes`); none draws no parent line.
    property var parents: []
    /// How wide the parent line may stand (`CommitAuthorRow.parentRoom`).
    property real parentRoom: 0
    /// How loud the hash is: full in the details pane, under the message in a list (`ChosenCommitRow`).
    property color shaColor: Theme.textPrimary
    /// And how big: a list takes a step down, since mono at the words' size reads louder than they do.
    property real shaSize: Theme.fontMd

    signal copyRequested(string text)
    signal parentClicked(string oidHex)

    // ---- how the parent line fits its room ----
    /// The digits a hash shows whole, and the fewest it is cut to: a parent's before the tail of the line gives way,
    /// the own hash's before a long name beside it is cut (`shaDigits`).
    readonly property int wholeDigits: 8
    readonly property int cutDigits: 3
    /// How many of the own hash's digits stand: whole, or cut down to `cutDigits` beside a name that wants the room
    /// (`CommitAuthorRow.shaDigits`). A list's plate keeps it whole.
    property int shaDigits: plate.wholeDigits
    /// One digit, the cut mark and the count's characters, in the faces they are drawn in: measured, as the chip
    /// names' floor is (rules-refs/app-ui.md「字数の床の値付けは実測の字送り」). Properties, so the fit re-reads them.
    readonly property TextMetrics digitInk: TextMetrics {
        font.family: Theme.monoFamily
        font.pixelSize: Theme.fontSm
        text: "0"
    }
    /// The cut mark's room (`CutMark`): the hashes' face's own `…`.
    readonly property TextMetrics cutInk: TextMetrics {
        font.family: Theme.monoFamily
        font.pixelSize: Theme.fontSm
        text: WordFace.cutGlyph
    }
    /// The same two for the own hash, which stands at `shaSize`.
    readonly property TextMetrics shaDigitInk: TextMetrics {
        font.family: Theme.monoFamily
        font.pixelSize: plate.shaSize
        text: "0"
    }
    readonly property TextMetrics shaCutInk: TextMetrics {
        font.family: Theme.monoFamily
        font.pixelSize: plate.shaSize
        text: WordFace.cutGlyph
    }
    // The count's own font: the label draws in whatever face the window gives a `Label`, which need not be the one
    // `Theme.uiFamily` names.
    readonly property TextMetrics plusInk: TextMetrics {
        font: moreLabel.font
        text: "+"
    }
    readonly property TextMetrics figureInk: TextMetrics {
        font: moreLabel.font
        text: "0"
    }
    /// The commas between the links are drawn in the same face as the count.
    readonly property TextMetrics commaInk: TextMetrics {
        font: moreLabel.font
        text: ", "
    }
    /// The mark that stands for every parent once none is shown (`←…`), in the count's face: it is the count's seat.
    readonly property TextMetrics markInk: TextMetrics {
        font: moreLabel.font
        text: WordFace.cutGlyph
    }
    readonly property real commaWidth: Math.ceil(plate.commaInk.advanceWidth)
    /// The line's head before the first hash: the `←`, drawn in its place (デザイン規約 §アイコンの席 の字の代替) —
    /// its cell, and no step of the row's beside it.
    readonly property real leadWidth: parentBack.wordCell
    /// One parent's digits: whole, or `digits` of them and the mark, which `LineText` lays over the next one — its
    /// ground covers that digit whole even where the cut width is fractional (checked by eye at 8x). Every piece is
    /// priced at the whole pixel the layout hands it, which is the one above: summed as fractions, each piece overruns
    /// the room by under a pixel. `tst_parentline.qml`'s `laidOut()` holds laid-out width = this estimate.
    function hashWidth(digits) {
        return Math.ceil(digits >= plate.wholeDigits ? plate.wholeDigits * plate.digitInk.advanceWidth
                                                     : digits * plate.digitInk.advanceWidth + plate.cutInk.advanceWidth)
    }
    /// The own hash with `digits` standing, priced as a parent's (`hashWidth`).
    function shaWidth(digits) {
        return Math.ceil(digits >= plate.wholeDigits
                         ? plate.wholeDigits * plate.shaDigitInk.advanceWidth
                         : digits * plate.shaDigitInk.advanceWidth + plate.shaCutInk.advanceWidth)
    }
    /// Automation: the own hash drawn at its digits' width (`shaDigits`), whole or cut — laid out, which a run that
    /// points at it waits for (a sweep wants the value whole: `CommitAuthorRow.valueReady`).
    readonly property bool shaLaid: shaText.visible && Math.abs(shaText.width - (plate.shaDigits >= plate.wholeDigits
        ? shaText.implicitWidth : plate.shaWidth(plate.shaDigits))) < 0.5
    /// The hash's row with `digits` standing: the button's padding, the hash, the step to the copy mark and its ink.
    function firstLineWidthAt(digits) {
        return hashCopy.leftPadding + hashCopy.rightPadding + plate.shaWidth(digits) + Theme.spaceXs
            + copyMark.inkWidth
    }
    /// The line with `shown` parents at `digits`, a comma after each but the last, and `more` said as `+N` — or, with
    /// none shown, the arrow and the mark that stands for them all (`←…`).
    function lineWidth(shown, digits, more) {
        if (shown === 0)
            return plate.leadWidth + Math.ceil(plate.markInk.advanceWidth)
        const count = more > 0 ? Theme.spaceXs + Math.ceil(plate.plusInk.advanceWidth
                                                           + String(more).length * plate.figureInk.advanceWidth) : 0
        return plate.leadWidth + shown * plate.hashWidth(digits) + (shown - 1) * plate.commaWidth + count
    }

    // ---- onto the holder's baselines (`CommitAuthorRow.firstBase`) ----
    /// Where the words beside this plate stand, in the plate's y — the first line's and the second's — or -1, where
    /// the plate stands alone (`ChosenCommitRow`).
    property real firstBase: -1
    property real secondBase: -1
    /// How far down the plate an item stands as laid out. Transforms are left out: they are what this feeds.
    function laidY(item) {
        let y = 0
        for (let at = item; at !== null && at !== plate; at = at.parent)
            y += at.y
        return y
    }
    /// The hash row moved onto the first baseline, and the parent line onto the second. The line is read off a
    /// hash-faced word that stands in it whatever the line holds (`lineRef`), so it does not move as the links step
    /// out for the card.
    readonly property real hashShift: plate.firstBase < 0 ? 0
        : plate.firstBase - plate.laidY(shaText) - shaText.baselineOffset
    readonly property real lineShift: plate.secondBase < 0 ? 0
        : plate.secondBase - plate.laidY(lineRef) - lineRef.baselineOffset

    // ---- while the count's card is out (user decision — ask before changing) ----
    /// The card is out: the line stands as one parent's would — the arrow, then the room the card's first row fills,
    /// the card's frame and row air included, so the arrow stays clear of it. The other links and `+N` step out of the
    /// line meanwhile: nothing peeks out past the card. Only a line as wide as that seat at rest unrolls
    /// (`unrollsInPlace`).
    property bool unrolled: false
    /// The line at rest is as wide as a single parent's seat — the arrow, the card's frame and row air, a whole hash —
    /// so the card can open on it. Narrower (the kept form `←9dc… +1`, the mark `←…`) the line stays as it is and the
    /// card opens under it (`DetailsAuthorCards.openParentCard`; user decision — ask before changing): unrolled, the
    /// line would push its arrow left over the date line's words. Read off the line as it rests (`rolledLineWidth`),
    /// which unrolling does not move.
    readonly property bool unrollsInPlace: plate.rolledLineWidth
        >= plate.leadWidth + plate.unrollInset + plate.hashWidth(plate.wholeDigits) - 0.5
    /// The card's frame and row air left of its hashes (`ParentListCard.hashInset`), from the same two tokens, built
    /// apart on each side (`tst_parentcard` holds them equal).
    readonly property real unrollInset: Theme.borderWidth + Theme.spaceXs
    /// The arrow's box in `item`'s coordinates: a mark, a target only in the mark's form (`marked`), outside the card
    /// (automation reads its edge).
    function arrowBox(item) {
        const at = arrowSeat.mapToItem(item, Qt.point(0, 0))
        return Qt.rect(at.x, at.y, arrowSeat.width, arrowSeat.height)
    }
    /// Every parent, cut evenly from whole down to `cutDigits`; past that the tail goes to `+N`, down to one link; past
    /// that the line is the arrow and the mark (`←…`), which opens them all as the count does. Each step is a user
    /// decision (ask before changing). Evenly, since links cut to different lengths read as two kinds of parent. The
    /// parents give way before the date line's words down to one link (`keptLineWidth`), and to the mark only once the
    /// date line has given up its credit and its time (`CommitAuthorRow.parentRoom`): what they are is a rest on the
    /// mark away.
    readonly property var parentFit: {
        const count = plate.parents.length
        for (let digits = plate.wholeDigits; digits >= plate.cutDigits; digits--) {
            if (plate.lineWidth(count, digits, 0) <= plate.parentRoom)
                return { shown: count, digits: digits }
        }
        for (let shown = count - 1; shown >= 1; shown--) {
            if (plate.lineWidth(shown, plate.cutDigits, count - shown) <= plate.parentRoom)
                return { shown: shown, digits: plate.cutDigits }
        }
        return { shown: 0, digits: plate.cutDigits }
    }
    /// The line's last form before the mark: one link at `cutDigits` and the rest as `+N` (`←9dc… +1`); none without
    /// parents.
    readonly property real keptLineWidth: plate.parents.length === 0 ? 0
        : plate.lineWidth(1, plate.cutDigits, plate.parents.length - 1)
    /// Automation (verify-ui `details-parents`): how many links stand and how many digits each shows, and the count.
    readonly property int parentsShown: plate.parentFit.shown
    readonly property int parentDigits: plate.parentFit.digits
    readonly property int parentsLeft: plate.parents.length - plate.parentFit.shown
    /// What the count says: `+N`, or the cut mark (`moreMark`, named by `WordFace.cutGlyph`) once no link stands.
    readonly property string moreSaid: plate.parentsShown > 0 ? moreLabel.text
        : moreMark.visible ? WordFace.cutGlyph : ""
    readonly property bool moreStands: moreLabel.visible
    /// No link stands: the arrow and the cut mark (`←…`) stand for every parent, one stretch.
    readonly property bool marked: moreLabel.visible && plate.parentsShown === 0
    /// The pointer rests on the count, which asks for the parents' card — the pane's to open (`DetailsAuthorCards`),
    /// asked through the row (`CommitAuthorRow.parentsPointed`). In the mark's form, on the arrow too.
    readonly property bool morePointed: moreHover.hovered || (plate.marked && arrowHover.hovered)
    /// Automation: where each word of the plate sits on the page, in `item`'s y (-1 for one not drawn).
    function baselines(item) {
        const link = plate.linkAt(0)
        const drawn = !!link && link.visible
        const comma = plate.parentsShown > 1 && plate.linkAt(0) ? plate.linkAt(0).comma : null
        return {
            hash: shaText.mapToItem(item, Qt.point(0, shaText.baselineOffset)).y,
            parent: drawn ? link.field.mapToItem(item, Qt.point(0, link.field.baselineOffset)).y : -1,
            comma: comma && comma.visible ? comma.mapToItem(item, Qt.point(0, comma.baselineOffset)).y : -1,
            count: moreLabel.visible ? moreLabel.mapToItem(item, Qt.point(0, moreLabel.baselineOffset)).y : -1,
            countSize: moreLabel.font.pixelSize
        }
    }
    /// The line in `item`'s coordinates.
    function parentLineRect(item) {
        const at = parentLine.mapToItem(item, Qt.point(0, 0))
        return Qt.rect(at.x, at.y, parentLine.width, parentLine.height)
    }
    /// Where the parents' card opens: across, the line's span (its right end is a single parent's seat); down, the
    /// first hash's own box, so the card's first hash lands on the pixel row the line's stood on.
    function parentSeatRect(item) {
        const line = plate.parentLineRect(item)
        const link = plate.linkAt(0)
        // With no link shown (`←…`) the line's own box is the seat.
        if (!link || !link.visible)
            return line
        const hash = link.field.mapToItem(item, Qt.point(0, 0))
        return Qt.rect(line.x, hash.y, line.width, link.field.height)
    }
    /// The line's left edge in `item`'s x, and its width as laid out.
    function parentLineLeft(item) {
        return parentLine.mapToItem(item, Qt.point(0, 0)).x
    }
    readonly property real parentLineWidth: parentLine.width
    /// What each line of the plate draws, right-aligned in its one column: the hash's button on the first line, the
    /// parent line on the second (none without parents). The words beside the plate reach the one on their own line,
    /// not the column's edge (`CommitAuthorRow.textRoom`): with one parent the line is narrower than the hash, and the
    /// date would be cut beside a blank. The line's natural width as drawn (which `tst_parentline` holds to the fit's
    /// price, `lineWidth`), held while the parents' card is out (`unrolled`), when the line stands as one parent's
    /// would and the date would otherwise take back its time under the card.
    readonly property real firstLineWidth: hashCopy.implicitWidth
    readonly property real secondLineWidth: plate.parents.length === 0 ? 0 : plate.rolledLineWidth
    property real rolledLineWidth: 0
    Binding on rolledLineWidth {
        when: !plate.unrolled
        value: parentLine.implicitWidth
        restoreMode: Binding.RestoreNone
    }

    /// The parent links, in git's order; a link past `parentsShown` is laid out nowhere.
    function linkAt(index) {
        return index < parentLinks.count ? parentLinks.itemAt(index) : null
    }
    function parentFields() {
        const fields = []
        for (let i = 0; i < plate.parentsShown; i++) {
            const link = plate.linkAt(i)
            if (link)
                fields.push(link.field)
        }
        return fields
    }
    /// The fields a sweep may select into, and must keep its hands off (`SweepRoom`).
    function valueFields() {
        return [shaText].concat(plate.parentFields())
    }
    /// Whether a point in `item`'s coordinates lands on a control of this plate, whose press is the control's whole.
    function claims(item, position) {
        if (plate.inside(hashCopy, item, position))
            return true
        for (let i = 0; i < plate.parentsShown; i++) {
            const link = plate.linkAt(i)
            if (link && link.visible && plate.inside(link.face, item, position))
                return true
        }
        return false
    }
    /// Whether a point in `item`'s coordinates lands in `box`, its far edges left out.
    function inside(box, item, position) {
        const p = box.mapFromItem(item, position)
        return p.x >= 0 && p.y >= 0 && p.x < box.width && p.y < box.height
    }
    /// `"parent"` is the first parent's link, the one every commit but a root has.
    function fieldFor(which) {
        if (which !== "parent")
            return shaText
        const link = plate.linkAt(0)
        return link ? link.field : null
    }
    /// For the runs: the middle of that row's control, in `item`'s coordinates.
    function controlPoint(which, item) {
        const link = plate.linkAt(0)
        const box = which === "parent" ? (link ? link.face : null) : hashCopy
        return box ? box.mapToItem(item, Qt.point(box.width / 2, box.height / 2)) : Qt.point(0, 0)
    }

    /// The controls' actions; handlers and runs both enter here (verify-ui §壊れない動詞の実装).
    function copyFullNow() {
        plate.copyRequested(plate.fullSha)
        hashCopy.copied = true
        // The answer comes out with the click, whatever the rest had counted (`TipAsk.answer`).
        copyTip.answer()
    }
    function goToParentNow(index) {
        if (index < plate.parents.length)
            plate.parentClicked(plate.parents[index])
    }

    function selectSha() { shaText.selectAll() }
    function selectParent() {
        const field = plate.fieldFor("parent")
        if (field)
            field.selectAll()
    }
    /// Clears every row's selection: a press on any of them starts a gesture on the whole plate.
    function dropValues() {
        const fields = plate.valueFields()
        for (let i = 0; i < fields.length; i++)
            fields[i].deselect()
    }
    readonly property alias shaSelected: shaText.selected
    /// What the first parent's field holds selected; read after a gesture, so a function (the links come and go).
    function parentSelected() {
        const field = plate.fieldFor("parent")
        return field ? field.selected : ""
    }

    /// Automation: the two gestures, through the hand's own three functions. The tap lands mid-face; the drag runs
    /// from the value's head off its far end.
    function tapAt(which) {
        const hand = plate.handFor(which)
        const at = plate.controlPoint(which, hand)
        hand.takeAt(at)
        hand.releaseNow()
    }
    function dragAcross(which) {
        const hand = plate.handFor(which)
        const field = plate.fieldFor(which)
        const near = field.mapToItem(hand, Qt.point(0, field.height / 2))
        const far = field.mapToItem(hand, Qt.point(field.width, field.height / 2))
        hand.takeAt(near)
        hand.followAt(far)
        hand.releaseNow()
    }
    /// Automation: the word the copy control offers (hover cannot be injected; the tip itself is `tst_hashplate`'s).
    function tipWords() {
        return copyTip.words
    }
    /// Automation: what the window's tip shows for this control, empty while none is up — differs from `tipWords`
    /// when a standing tip missed a new text.
    function tipSaid() {
        return plate.tipStanding ? Tips.box.text : ""
    }
    /// Whether the window's one tip is up for this control, not merely up.
    readonly property bool tipStanding: copyTip.shown
    function forceTip(on) {
        hashCopy.tipForced = on
    }
    /// Automation: the hand is there, enabled and full-face — runs enter its functions, so a missing one would pass.
    function handStands(which) {
        const hand = plate.handFor(which)
        const link = plate.linkAt(0)
        const face = which === "parent" ? (link ? link.face : null) : hashCopy
        return !!hand && !!face && hand.enabled && hand.width === face.width && hand.height === face.height
    }
    function handFor(which) {
        if (which !== "parent")
            return hashHand
        const link = plate.linkAt(0)
        return link ? link.hand : null
    }

    spacing: 0

    // The hash is the button (the 16px glyph alone is too small to aim at), lit as one control with its icon. Its own
    // flat wash: a HoverToolButton's panel would make it taller than one line, out of step with the author name.
    ToolButton {
        id: hashCopy
        Layout.alignment: Qt.AlignRight
        // On the name's baseline, wash and all.
        transform: Translate {
            y: plate.hashShift
        }
        hoverEnabled: true
        // Named by the hash it shows — Qt would take its name from `text`, which is empty — and told what a press does
        // in the tip's words (rules-refs/app-ui.md「ボタンは名前を持つ」).
        Accessible.name: plate.sha8
        Accessible.description: qsTr("Copy full hash")
        leftPadding: Theme.spaceXs
        // 0: the mark's ink ends on the line the parent hash and the message frame below end on.
        rightPadding: 0
        topPadding: 0
        bottomPadding: 0
        readonly property bool lit: hovered || visualFocus
        /// The hash was just copied, and the tip's one word says so (規約 §hover のツールチップ「結論を先頭に、1 行で書く」):
        /// `Copied!` in place of `Copy full hash` — this target has no other place to answer (user decision).
        property bool copied: false
        // Back to the offer once the pointer is done with the plate. Arriving clears it as well as leaving: a keyboard
        // copy leaves it standing with no pointer near.
        onHoveredChanged: hashCopy.copied = false
        /// Automation: raise the tooltip with no pointer behind it (verify-ui §hover の絵の撮り方).
        property bool tipForced: false
        // The hand takes the pointer's press, so the face sinks from it until the press travels; `Space` sinks it too.
        down: hashCopy.pressed || (hashHand.containsPress && !hashHand.dragging)
        readonly property TipAsk copyTip: TipAsk {
            id: copyTip
            target: hashCopy
            asked: hashCopy.hovered || hashCopy.tipForced
            words: hashCopy.copied ? qsTr("Copied!") : qsTr("Copy full hash")
        }
        // The keyboard's way in; the pointer's press goes to the hand.
        onClicked: plate.copyFullNow()
        background: Rectangle {
            radius: Theme.radiusSm
            color: hashCopy.down ? Theme.bgPressed : hashCopy.lit ? Theme.bgHover : "transparent"
            // Under the icon too: hash and icon are one target, with one line.
            Rectangle {
                visible: hashCopy.lit
                color: Theme.textPrimary
                height: Theme.borderWidth
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                anchors.leftMargin: hashCopy.leftPadding
                anchors.rightMargin: hashCopy.rightPadding
            }
        }
        contentItem: RowLayout {
            spacing: Theme.spaceXs
            // The whole short hash in the field, cut at its end to `shaDigits` (`LineText`): the copy hands over the
            // whole hash whatever shows.
            LineText {
                id: shaText
                text: plate.sha8
                mono: true
                pixelSize: plate.shaSize
                color: plate.shaColor
                grabbable: false
                Layout.preferredWidth: plate.shaDigits >= plate.wholeDigits ? shaText.implicitWidth
                                                                            : plate.shaWidth(plate.shaDigits)
                Layout.alignment: Qt.AlignVCenter
            }
            // Seated to the mark's ink, not its 16px box, so the air beside it is not spent twice (デザイン規約 §余白).
            // The `iconMd` mark, not one sized to the hash's letters (a special design, user decision — ask before
            // changing); only its colour follows the rule for a mark among words (below).
            Item {
                Layout.preferredWidth: copyMark.inkWidth
                Layout.preferredHeight: Theme.iconMd
                Layout.alignment: Qt.AlignVCenter
                NavIcon {
                    id: copyMark
                    anchors.centerIn: parent
                    kind: "copyicon"
                    // Beside white words the mark keeps its own quieter ink; beside grey ones (a multi-selection
                    // row's `textMuted` hash) it takes theirs (デザイン規約 §アイコンの席).
                    tint: hashCopy.lit ? Theme.textPrimary
                          : Qt.colorEqual(plate.shaColor, Theme.textPrimary) ? Theme.textSecondary : plate.shaColor
                }
            }
        }
        // After the content, so it lies over the words.
        RowHand {
            id: hashHand
            field: shaText
            onTaken: plate.dropValues()
            onTapped: plate.copyFullNow()
        }
    }
    // The parents as git lists them, comma after comma, the arrow once at the head.
    RowLayout {
        id: parentLine
        visible: plate.parents.length > 0
        Layout.alignment: Qt.AlignRight
        // On the date's baseline, the arrow with it.
        transform: Translate {
            y: plate.lineShift
        }
        spacing: 0
        // A hash-faced word of no width that stands in the line whatever it holds: where the line's hashes sit, for
        // the shift above and the words below, and how tall the line is while the links step out for the card.
        LineText {
            id: lineRef
            text: "0"
            mono: true
            pixelSize: Theme.fontSm
            grabbable: false
            measureOnly: true
            opacity: 0
            Layout.preferredWidth: 0
            Layout.alignment: Qt.AlignVCenter
        }
        // While the card is out the line stands as one parent's, narrower than it was: the rest of its width stays
        // held here, ahead of the arrow, so the plate keeps its width and the name beside it does not move.
        Item {
            visible: plate.unrolled
            Layout.preferredWidth: Math.max(0, plate.lineWidth(plate.parentsShown, plate.parentDigits,
                                                                plate.parentsLeft)
                                               - plate.leadWidth - plate.unrollInset
                                               - plate.hashWidth(plate.wholeDigits))
            Layout.preferredHeight: 1
        }
        // Drawn rather than `←` (デザイン規約 §寸法「印は描いて出す」 — the glyph runs its tail long on Ubuntu alone), and
        // set inline: its cell is its seat (`leadWidth`). A mark, not a target: each hash is its own way to its parent
        // — the underline and the press are each link's own (`linkFace`), never the arrow's (`tst_parentline`'s
        // `test_h`) — and the arrow stays outside the card the count opens: the card's frame stands from the arrow
        // seat's right edge, only the seat's own air between them. With no link standing (`marked`, `←…`) the arrow
        // and the mark are one stretch: the count's underline runs under both and resting on either opens the card,
        // as the credit's line runs from its face to its count — and still no press, and the arrow keeps the links'
        // blue. Inline, a mark, outside the card and the mark's stretch: user decisions (ask before changing).
        // The `←` ahead of the hashes, drawn in its place (デザイン規約 §アイコンの席 の字の代替): the capitals' scale,
        // on the face's own `+`'s middle; its box is the line's (`lineRef`).
        Item {
            id: arrowSeat
            Layout.preferredWidth: plate.leadWidth
            Layout.preferredHeight: lineRef.implicitHeight
            Layout.alignment: Qt.AlignVCenter
            // Read only in the mark's form (`morePointed`); passive, so a press still goes nowhere.
            HoverHandler {
                id: arrowHover
            }
            NavIcon {
                id: parentBack
                anchors.horizontalCenter: parent.horizontalCenter
                kind: "arrow"
                set: "sign"
                characterStandIn: true
                size: lineRef.pixelSize
                wordBase: lineRef.baselineOffset
                // The family draws it leaving; turned to point back.
                turn: 180
                tint: Theme.textLink
                width: plate.leadWidth
                height: arrowSeat.height
            }
        }
        Repeater {
            id: parentLinks
            model: plate.parents
            delegate: Item {
                id: link

                required property string modelData
                required property int index
                readonly property alias field: parentText
                readonly property alias hand: parentHand
                /// The link itself — hash, underline and hand — without the comma after it.
                readonly property alias face: linkFace
                readonly property alias comma: commaLabel
                /// A comma follows every link but the last one standing.
                readonly property bool followed: link.index < plate.parentsShown - 1

                visible: !plate.unrolled && link.index < plate.parentsShown
                Layout.alignment: Qt.AlignVCenter
                implicitWidth: linkFace.width + (link.followed ? plate.commaWidth : 0)
                implicitHeight: parentText.implicitHeight
                Item {
                    id: linkFace
                    width: plate.hashWidth(plate.parentDigits)
                    height: parent.height
                    // Named by all eight digits, cut or not, and told what a press does in the tip's words, as the own
                    // hash is (`hashCopy`).
                    Accessible.role: Accessible.Button
                    Accessible.name: parentText.text
                    Accessible.description: qsTr("Go to parent commit")
                    Accessible.onPressAction: plate.goToParentNow(link.index)
                    readonly property TipAsk parentTip: TipAsk {
                        target: linkFace
                        asked: parentHand.containsMouse
                        words: linkFace.Accessible.description
                    }
                    // The whole short hash in the field, the cut drawn over it (`LineText`): a drag takes what shows,
                    // `Ctrl+A` all eight.
                    LineText {
                        id: parentText
                        width: parent.width
                        anchors.verticalCenter: parent.verticalCenter
                        text: link.modelData.substring(0, plate.wholeDigits)
                        mono: true
                        pixelSize: Theme.fontSm
                        color: Theme.textLink
                        grabbable: false
                    }
                    Rectangle {
                        visible: parentHand.containsMouse
                        color: Theme.textLink
                        height: Theme.borderWidth
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                    }
                    // Last, so it lies over the hash; also the link's only hover source (tooltip, underline).
                    RowHand {
                        id: parentHand
                        field: parentText
                        hoverEnabled: true
                        onTaken: plate.dropValues()
                        onTapped: plate.goToParentNow(link.index)
                    }
                }
                // Punctuation between two links, belonging to neither: a step down, like the count.
                Label {
                    id: commaLabel
                    visible: link.followed
                    x: linkFace.width
                    // On the hash's baseline: the two faces do not share one.
                    y: parentText.y + parentText.baselineOffset - commaLabel.baselineOffset
                    text: ", "
                    color: Theme.textSecondary
                    font.pixelSize: Theme.fontSm
                }
            }
        }
        // The parents the room could not hold, counted as the credit line counts its names (デザイン規約
        // §co-author の表示). Resting on it opens them all (`ParentListCard`). A step ahead of it, not a comma
        // (`a, b, c +5`): the count is not one of the links. With no link left it is the cut mark beside the arrow
        // (`←…`, `moreMark`) in the count's seat, standing for them all and opening them the same way.
        PlainTextLabel {
            id: moreLabel
            visible: !plate.unrolled && plate.parentsLeft > 0
            text: plate.parentsShown > 0 ? "+" + plate.parentsLeft : ""
            color: Theme.textSecondary
            font.pixelSize: Theme.fontSm
            Layout.leftMargin: plate.parentsShown > 0 ? Theme.spaceXs : 0
            Layout.preferredWidth: plate.parentsShown > 0 ? moreLabel.implicitWidth
                                                          : Math.ceil(plate.markInk.advanceWidth)
            Layout.alignment: Qt.AlignVCenter
            // On the hashes' baseline, as the credit's count is on its name's.
            transform: Translate {
                y: lineRef.y + lineRef.baselineOffset - moreLabel.y - moreLabel.baselineOffset
            }
            // "Hover opens more", said before the hover as the credit line says it, a step down from the count. In the
            // mark's form it reaches back under the arrow (`marked`).
            BandRule {
                color: Theme.borderStrong
                anchors.leftMargin: plate.marked ? arrowSeat.x - moreLabel.x : 0
            }
            // A handler is passive, so the card it opens keeps its own hover (規約 §hover のツールチップ).
            HoverHandler {
                id: moreHover
            }
            // The cut mark, on the count's baseline in the count's face (`CutMark`).
            CutMark {
                id: moreMark
                visible: plate.parentsShown === 0
                height: moreLabel.height
                base: moreLabel.baselineOffset
                color: moreLabel.color
                font: moreLabel.font
            }
        }
        // While the card is out, the room its first row stands in: where a single parent's hash would. As tall as the
        // line was with its count, or the plate would shrink under the card and the row it stands in would move.
        Item {
            visible: plate.unrolled
            Layout.preferredWidth: plate.unrollInset + plate.hashWidth(plate.wholeDigits)
            Layout.preferredHeight: Math.max(lineRef.implicitHeight, moreLabel.implicitHeight)
        }
    }
}
