import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.words

// The details pane's author row: avatar + name/date on the left, own hash over the parents' on the right.
//
// Hovering the name or the co-author credit opens a card (`AuthorCard`, `CoAuthorCard`). The cards
// belong to the pane, which keeps them put while this block scrolls; this row only raises the anchor point.
// An `Item` around the layout: the sweep hand lies under everything and a layout would give it a place in the line
// (`SweepRoom`, 規約 §右のペインの字は掴める).
Item {
    id: authorRow

    // What the row asks of its block, whatever it is cut to: every value whole — the name's line beside the whole own
    // hash, the date line beside every parent at whole digits, priced with the steps `shaDigits` and `parentRoom` cut
    // by, and rounded up so a row standing at it cuts nothing by a fraction. Not `rowContent.implicitWidth`, which
    // follows those cuts: they follow the width this row is handed, and a row no layout has handed a width yet stands
    // at its implicit one (Qt). The two then chase each other through `rowContent`'s polish, every pass laying the
    // fields' text out again, until Qt gives up at ten thousand passes (`possible QQuickItem::polish() loop` from the
    // thousandth), with the pane's layouts behind it left unlaid. `CoAuthorLine.naturalWidth` keeps the same rule.
    implicitWidth: Math.ceil(Metrics.detailsAvatar + 2 * rowContent.spacing + Math.max(
        authorRow.nameNeed + hashPlate.firstLineWidthAt(hashPlate.wholeDigits),
        authorRow.dateNeed + (hashPlate.parents.length === 0 ? 0
            : Theme.spaceXs + hashPlate.lineWidth(hashPlate.parents.length, hashPlate.wholeDigits, 0))))
    implicitHeight: rowContent.implicitHeight

    /// Whether this row was given the whole block it stands in: the hash plate is right-aligned to the row, so a row
    /// left at its implicit width stands the plate short of the block's edge. A PNG cannot tell; judge it where the row
    /// is narrower than its block (--preset authorship) — an overflowing row is clamped and answers true anyway.
    readonly property bool fillsBlock: !!authorRow.parent && authorRow.width + 0.5 >= authorRow.parent.width

    required property var details
    /// What git makes of this commit's signature (`SignatureMark`).
    property string signatureKind: ""
    property string signatureCode: ""
    property string signatureSigner: ""
    /// Headless stand-ins for hover, which cannot be injected (avatar-hover / signature-tip / date-tip).
    property bool avatarPointedAt: false
    property bool signaturePointedAt: false
    property bool datePointedAt: false
    /// A date short of its stamp says the whole of it on the hover — day, hour and minute (user decision), as a cut
    /// name is read in full on its hover (規約 §右のペインの字は掴める「切れた名前はカードで読む」). Not while it
    /// stands whole: the box would repeat it. Left of the date, level with it, as a row's box stands (user decision):
    /// over it, the box would cover the name's line.
    readonly property TipAsk dateTip: TipAsk {
        id: dateTip
        target: detailsDate
        asked: (dateHover.hovered || authorRow.datePointedAt) && detailsDate.clipped
        words: Words.stamp(authorRow.details.authorTime)
        rowSide: "left"
    }
    /// The pane's width; the credit line takes half of it.
    property real paneWidth: 0
    /// A stash entry: its parents past the first are the index and untracked commits git files it with, which the graph
    /// sifts out (`rows::sift_batch`), so the line names only the base it was made on: a link to the others would lead
    /// to nothing on screen.
    property bool stashed: false
    /// The cards' own hover, fed back so the stretch that opened a card and the card itself read as one.
    property bool mateCardInside: false
    property bool authorCardInside: false

    // ---- co-authors -------------------------------------------------
    // `Co-authored-by` trailers (`encode::mates_of`), shown as a credit on the date's line under the author
    // (`CoAuthorLine`). Not on the name's line: `<author> + <co-author>` there would claim two authors, which git does
    // not have. Not a line of its own: in this repository nearly every commit would carry a standing extra row.
    // Headless: the pair `co-authors` / `co-authors-open` (`--preset co-authors`),
    // reported off the card's own `opened` (`DetailsAuthorCards.matesCardOpen`).
    readonly property var coAuthorRecords: coBlock.records
    /// Whether the pointer is on the underlined stretch. The real hover and the automation hook write this same one, so
    /// a run cannot go green with the hover unwired.
    property bool matesPointed: false
    /// ...or on the card it opened.
    readonly property bool matesLit: authorRow.matesPointed || authorRow.mateCardInside

    // ---- the parents' card -----------------------------------------
    // Every parent, opened from the parent line's count or, at its mark, its arrow (`ParentListCard`; the line is
    // `HashPlate`'s): over the line where it unrolls in place, under it where it is narrower than that.
    /// Whether the pointer is on the count — the same pair of writers as `matesPointed`.
    property bool parentsPointed: false
    /// The card is out. Where the line can, it stands as one parent's would under it (`HashPlate.unrolled`).
    property bool parentsUnrolled: false

    // ---- the author's own card --------------------------------------
    /// Whether the pointer is on the name — the same pair of writers as `matesPointed`.
    property bool authorPointed: false
    readonly property bool authorLit: authorRow.authorPointed || authorRow.authorCardInside

    /// The verdict tooltip is up (`SignatureMark.tipShown` — the output side, so a cut binding cannot read as green).
    readonly property bool signatureTipShown: sigMark.tipShown

    /// The name did not fit — for headless runs, which cannot see an ellipsis (`LineText.clipped`, the output side).
    readonly property bool nameClipped: authorLabel.clipped
    /// The same question for the credit line under it (`CoAuthorLine.clipped`), and for the date beside that.
    readonly property bool matesClipped: coBlock.clipped
    readonly property bool dateClipped: detailsDate.clipped
    /// Whether the credit folded to its face and a count, and the count it says (`CoAuthorLine.folded`).
    readonly property bool matesFolded: coBlock.folded
    readonly property string matesSaid: coBlock.countStands ? coBlock.countSaid : "-"

    signal avatarClicked()
    signal copyRequested(string text)
    signal parentClicked(string oidHex)
    /// The pointer came onto the stretch that opens the card, at this anchor (row coordinates), or left it. Raised
    /// when the pointer turns, real hover and stand-in alike; the owner's seat decides what the card does.
    signal openMateRequested(point at)
    signal settleMateRequested()
    signal openAuthorRequested(point at)
    signal settleAuthorRequested()
    /// The same pair for the parents' card, at the parent line's seat (`HashPlate.parentSeatRect`, row coordinates).
    signal openParentsRequested(rect line)
    signal settleParentsRequested()

    function showCoAuthors(on) {
        authorRow.matesPointed = on
    }
    function showAuthor(on) {
        authorRow.authorPointed = on
    }
    function showParents(on) {
        authorRow.parentsPointed = on
    }
    function coAuthorName(i) {
        return coBlock.nameAt(i)
    }

    /// Automation: a drag cannot be injected, so a run selects a field as `Ctrl+A` does and reads back what it holds;
    /// a value still drawn as a label reports nothing. The clipboard is left alone — that would be testing Qt.
    function selectValue(which) {
        if (which === "author")
            authorLabel.selectAll()
        else if (which === "date")
            detailsDate.selectAll()
        else if (which === "mate")
            coBlock.selectNames()
        else if (which === "hash")
            hashPlate.selectSha()
        else if (which === "parent")
            hashPlate.selectParent()
    }
    function selectedValue(which) {
        if (which === "author")
            return authorLabel.selected
        if (which === "date")
            return detailsDate.selected
        if (which === "mate")
            return coBlock.namesSelected
        if (which === "hash")
            return hashPlate.shaSelected
        if (which === "parent")
            return hashPlate.parentSelected()
        return ""
    }
    /// The row beside the face, which the date line's words and the parent line beside them share.
    readonly property real textAcross: rowContent.width - avatarBadge.width - 2 * rowContent.spacing
    /// The name's line at its own width — the name, the signature mark and its word.
    readonly property real nameNeed: nameLine.implicitWidth
    /// The own hash's digits (user decision — ask before changing): whole while the name's line has room beside it,
    /// then cut a digit at a time down to three before the name is cut — a long name reads further, and the copy hands
    /// over the whole hash whatever shows (`HashPlate.shaDigits`). No slack of the line's own: the row's step to the
    /// plate and the button's padding stand between the name and the hash however short the line (`nameLine`).
    readonly property int shaDigits: {
        const room = authorRow.textAcross - authorRow.nameNeed
        for (let digits = hashPlate.wholeDigits; digits > hashPlate.cutDigits; digits--) {
            if (hashPlate.firstLineWidthAt(digits) <= room)
                return digits
        }
        return hashPlate.cutDigits
    }
    /// The width the parent line may take (user decision — ask before changing): what the date line's words do not
    /// need, keeping a `spaceXs` slack of its own (a row's slack is a way into its values, 規約 §右のペインの字は掴める
    /// 「行の余白は必ず残す」), down to its kept form — one link at three digits and the count (`←9dc… +1`,
    /// `HashPlate.keptLineWidth`). Past that the date line gives way first — the credit, then the time, down to the
    /// day (`dateFloorNeed`) — and only a date line that would go under its day beside the kept form takes the parent
    /// line to its mark (`←…`), beside which the time stays given up (`parentsMarked`). The date line's alone: each
    /// line of words reaches the plate's word on its own line (`HashPlate.firstLineWidth` / `secondLineWidth`, the
    /// lines' margins below), so a wider parent line leaves the name's line as it was. Read off the line's natural
    /// widths, which the plate's width does not move. The date's words thus stand clear of the line by the slack and
    /// the row's step (8px), and by the row's step alone (4px) where the line sits at its kept form or its mark and
    /// crowds the date line — a line's own steps stand between its words only, none before a slack gone to nothing.
    readonly property real parentRoom: {
        const free = authorRow.textAcross - authorRow.dateNeed - Theme.spaceXs
        const kept = hashPlate.keptLineWidth
        return free < kept && authorRow.textAcross - kept >= authorRow.dateFloorNeed ? kept : free
    }
    /// The date line at its least beside the parent line's kept form: the date at its day, the credit folded.
    readonly property real dateFloorNeed: authorRow.dateDayRoom
        + (coBlock.visible ? Theme.spaceXs + coBlock.foldedWidth : 0)
    /// The date line's words at their own widths, the credit a step after the date — counted here rather than read off
    /// the line, whose date is held to what the line is handed (`detailsDate`), which the plate's width moves.
    readonly property real dateNeed: detailsDate.implicitWidth
        + (coBlock.visible ? Theme.spaceXs + Math.ceil(coBlock.implicitWidth) : 0)
    /// Who gives way on the date line when it is short (user decision — ask before changing): the credit's name is
    /// cut, then folded to its face and count, and only then does the date give up its time — a unit at a time, its
    /// minutes and then its hour, leaving the hour and the cut mark (`2026-10-04 13…`), then the day
    /// (`2026-10-04…`): a time cut through its figures (`2026-10-04 1…`) reads as another time, and a cut by pixels
    /// halves a glyph. While the time is given up the credit stays folded (what the time gave is not the name's), and
    /// the field keeps the whole stamp (`Ctrl+A` takes the time too). The folded credit is the floor:
    /// under it the face and count would run into the parent line. All this beside the parent line at its kept form,
    /// or at its mark once the day would not stand beside that (`parentRoom`). Measured top down —
    /// the row less the face and the parent line beside the date (`HashPlate.secondLineWidth`; the date line reaches
    /// under the plate's column up to it) — not off the line, whose items are laid out to these: a floor read off the
    /// width it holds up would hold it up for good.
    readonly property real textRoom: Math.max(0, authorRow.textAcross - hashPlate.secondLineWidth)
    /// What the line can spare the date, the credit at its floor.
    readonly property real dateSpare: Math.max(0, authorRow.textRoom
        - (coBlock.visible ? Theme.spaceXs + coBlock.foldedWidth : 0))
    /// The date cut back to its hour, or to its day, and the mark — the steps it takes: a unit at a time, since a
    /// stamp cut through its figures reads as another time. Under the day's own width there is only the cut the field
    /// makes.
    readonly property real dateHourRoom: Math.ceil(hourRuler.implicitWidth) + detailsDate.markWidth
    readonly property real dateDayRoom: Math.ceil(dayRuler.implicitWidth) + detailsDate.markWidth
    /// The parent line stands at its mark (`←…`): beside it the date stands at its day at most — the time gave way
    /// before the line went under its kept form (`parentRoom`), so what the mark frees does not bring it back.
    readonly property bool parentsMarked: hashPlate.parents.length > 0 && hashPlate.parentsShown === 0
    readonly property real dateRoom: authorRow.parentsMarked ? Math.min(authorRow.dateSpare, authorRow.dateDayRoom)
        : authorRow.dateSpare >= detailsDate.implicitWidth ? detailsDate.implicitWidth
        : authorRow.dateSpare >= authorRow.dateHourRoom ? authorRow.dateHourRoom
        : Math.min(authorRow.dateSpare, authorRow.dateDayRoom)
    readonly property bool dateShort: authorRow.dateRoom < detailsDate.implicitWidth
    /// The credit stays at its floor while the date is short of its time: what the time gave up is not the name's.
    readonly property real creditCeiling: authorRow.dateShort ? coBlock.foldedWidth : Math.ceil(coBlock.implicitWidth)
    readonly property real creditRoom: Math.min(authorRow.creditCeiling, Math.max(coBlock.foldedWidth,
        authorRow.textRoom - authorRow.dateRoom - Theme.spaceXs))
    /// Automation: the date and the credit as laid out, which reach `dateRoom` / `creditRoom` a pass after a width is
    /// handed down.
    readonly property real dateWidth: detailsDate.width
    readonly property real creditWidth: coBlock.width
    /// …and how the date came out: `whole`, cut back to its `hour` or its `day`, or `cut` by the field under that.
    readonly property string dateSaid: !detailsDate.clipped ? "whole"
        : Math.abs(detailsDate.width - authorRow.dateHourRoom) < 0.5 ? "hour"
        : Math.abs(detailsDate.width - authorRow.dateDayRoom) < 0.5 ? "day" : "cut"
    /// Where the date line's drawn words end, in `item`'s x: the credit's stretch, or the date where nobody is
    /// credited.
    function dateWordsEnd(item) {
        return coBlock.visible ? coBlock.mapToItem(item, Qt.point(coBlock.stretchWidth, 0)).x
                               : detailsDate.mapToItem(item, Qt.point(detailsDate.width, 0)).x
    }
    // ---- one baseline per line (user decision — ask before changing) ----
    // The name and the commit's hash on the first; the date, the credit and the parent line (hashes, `, `, `+N`) on
    // the second, whatever face each word is in. The credit's `+N` and the parents' are one size (`fontSm`) on one
    // height. The two columns stand side by side, each centred on its own content, and words of two faces (the
    // name's, the hashes' mono) sit at different heights in boxes of one height. The left column is the reference: the
    // plate moves its rows onto the name's baseline and the date's (`HashPlate.firstBase` / `secondBase`), by
    // `transform: Translate`: a layout margin would change the plate's height, the row would centre it again and the
    // reference would move with it (a loop). The date line's words meet by `Qt.AlignBaseline` (`LineText` and
    // `CoAuthorLine` name their `baselineOffset`). The misfit to undo differs by OS (one parent: Windows sets the
    // parent hash 4px above the date, Linux 0), so one OS's picture cannot judge it. Headless `details-align` (`line1=`
    // / `line2=` / `sizes=` / `apart=` = the date line's words stand at least `spaceXs` clear of the parent line's
    // `←`).
    /// How far down this row an item stands as laid out. Transforms are left out: they are what this feeds.
    function laidY(item) {
        let y = 0
        for (let at = item; at !== null && at !== authorRow; at = at.parent)
            y += at.y
        return y
    }
    readonly property real firstBase: authorRow.laidY(authorLabel) + authorLabel.baselineOffset
    readonly property real secondBase: authorRow.laidY(detailsDate) + detailsDate.baselineOffset

    /// Automation (verify-ui `details-align`): where every word of the row sits, in the window's y (-1 for one not
    /// drawn) — the name and the hash share the first line, the date, the credit and the parents the second.
    function baselines() {
        const plate = hashPlate.baselines(null)
        const mates = coBlock.baselines(null)
        return {
            name: authorLabel.mapToItem(null, Qt.point(0, authorLabel.baselineOffset)).y,
            hash: plate.hash,
            date: detailsDate.mapToItem(null, Qt.point(0, detailsDate.baselineOffset)).y,
            dateSize: detailsDate.pixelSize,
            face: coBlock.faceMiddle(null),
            mate: mates.name,
            mateCount: mates.count,
            mateCountSize: mates.countSize,
            parent: plate.parent,
            comma: plate.comma,
            parentCount: plate.count,
            parentCountSize: plate.countSize,
            // How far the date line's words stand clear of the parent line's arrow: the two must not meet.
            apart: hashPlate.parents.length > 0
                ? hashPlate.arrowBox(null).x - authorRow.dateWordsEnd(null) : Number.POSITIVE_INFINITY
        }
    }
    /// Automation (verify-ui `details-parents`): the plate, and where the date line's words end in the row's x.
    readonly property alias plate: hashPlate
    // ---- what a sweep over this row needs to know (`SweepRoom`) ------
    //
    // A gesture belongs to one of the two lines, decided by where the press landed (nearness to the glyphs picks the
    // line above where lines are taller). The border is the middle of the gap, measured on the words: the slack has
    // no height of its own, so a border read off it lands wherever a spacer happens to be centred. Positions come
    // through `laidY`: a binding takes no dependency on what `mapToItem` read, and would keep the first pass's border.
    readonly property real lineBorder:
        (authorRow.laidY(authorLabel) + authorLabel.height + authorRow.laidY(detailsDate)) / 2
    /// Which of the two lines a point of this row is on.
    function lineAt(position) {
        return position.y < authorRow.lineBorder ? 0 : 1
    }
    function lineValues(line) {
        return line === 0
            ? [authorLabel, hashPlate.fieldFor("hash")]
            : [detailsDate].concat(coBlock.valueFields, hashPlate.parentFields())
    }
    /// Whether a press at a point in `item`'s coordinates belongs to a control of this row (the avatar badge, the
    /// plate's two), which keep their whole hit areas.
    function claimedAt(item, position) {
        const a = avatarBadge.mapFromItem(item, position)
        if (a.x >= 0 && a.y >= 0 && a.x < avatarBadge.width && a.y < avatarBadge.height)
            return true
        return hashPlate.claims(item, position)
    }
    /// Clear every selection on this row: one selection in the window (規約 §右のペインの字は掴める).
    function dropValues() {
        const fields = authorRow.lineValues(0).concat(authorRow.lineValues(1))
        for (let i = 0; i < fields.length; i++) {
            if (fields[i])
                fields[i].deselect()
        }
    }

    // ---- and what a run needs, on top of that (verify-ui) -------------
    /// The field that draws one value, the slack a hand reaches it through, and its line's band — from the row's edge
    /// to the far side of the line's words, since the air beyond a value must answer a press too. Read off the words,
    /// not `lineBorder`: a band cut at the border agrees with the border wherever it stands.
    function fieldFor(which) {
        if (which === "author")
            return authorLabel
        if (which === "date")
            return detailsDate
        if (which === "mate")
            return coBlock.valueFields[0] ?? null
        return hashPlate.fieldFor(which)
    }
    function slackFor(which) {
        return which === "author" || which === "hash" ? nameSlack : dateSlack
    }
    function bandFor(which) {
        return which === "author" || which === "hash"
            ? [0, authorRow.laidY(authorLabel) + authorLabel.height]
            : [authorRow.laidY(detailsDate), authorRow.height]
    }
    /// Whether that value is drawn and laid out to its own width, and the geometry a run watches settle before it
    /// sweeps. A looser test passes a field a fraction of a pixel wide, which answers the same character at both ends
    /// of a drag. Swept values are never cut (cut ones are read with `Ctrl+A`), so full width is the readiness.
    function valueReady(which) {
        const f = authorRow.fieldFor(which)
        const slack = authorRow.slackFor(which)
        return !!f && f.visible && f.text !== "" && f.width + 0.5 >= f.implicitWidth
            && !!slack && slack.width > 0
    }
    function valueGeom(which) {
        const f = authorRow.fieldFor(which)
        const slack = authorRow.slackFor(which)
        return (f ? Math.round(f.width) + "x" + Math.round(f.height) : "-")
            + "," + (slack ? Math.round(slack.width) + "x" + Math.round(slack.height) : "-")
    }
    /// Where a run probes whether a press is still a control's (the plate's control for the two hashes, the words'
    /// middle elsewhere), and whether those words take a press of their own (false only under a control).
    function controlPoint(which, item) {
        if (which === "hash" || which === "parent")
            return hashPlate.controlPoint(which, item)
        const f = authorRow.fieldFor(which)
        return f ? f.mapToItem(item, Qt.point(f.width / 2, f.height / 2)) : Qt.point(0, 0)
    }
    function valueGrabs(which) { const f = authorRow.fieldFor(which); return !!f && f.grabs }
    /// The plate's gestures, entered where its hand enters them (`HashPlate`): the tap copies the whole hash, the drag
    /// selects the shown one.
    function tapHash() { hashPlate.tapAt("hash") }
    function dragHash() { hashPlate.dragAcross("hash") }
    function hashHandStands() { return hashPlate.handStands("hash") }
    /// The plate's tip, raised without a pointer (`HashPlate`): what the copy control offers, and what the tip shows.
    function forceHashTip(on) { hashPlate.forceTip(on) }
    function hashTipWords() { return hashPlate.tipWords() }
    function hashTipSaid() { return hashPlate.tipSaid() }
    /// What the plate's own control hands over, which is more than the row is showing.
    readonly property string fullShown: authorRow.details.shaHex
    /// The sweep as a hand makes it, and what it came away with (`SweepRoom`).
    function sweepAt(which, fx, fy) { return sweepHand.sweepAt(which, fx, fy) }
    function pressOnControl(which) { return sweepHand.pressOnControl(which) }
    function sweptField() { return sweepHand.endedOn }
    function sweptCaret() { return sweepHand.caretLanded }
    function sweptTrace() { return sweepHand.trace }
    /// What the pane is drawing at that value, read off the model: the two have to agree for a run to pass.
    function shownValue(which) {
        if (which === "author")
            return authorRow.details.authorName
        if (which === "date")
            return Words.stamp(authorRow.details.authorTime)
        if (which === "mate")
            return coBlock.nameAt(0)
        if (which === "hash")
            return authorRow.details.sha8
        if (which === "parent")
            return authorRow.details.parentHex.substring(0, 8)
        return ""
    }

    // Asked on the pointer alone: the hand inside the card it opened is the card's own hold (`HoverSeat`), and a
    // card the reader dismissed is not put back under the same still hand — the pointer has to leave the stretch and
    // come back (`DetailsAuthorCards`).
    onMatesPointedChanged: {
        if (authorRow.matesPointed)
            authorRow.openMateRequested(coBlock.mapToItem(authorRow, Qt.point(0, coBlock.height)))
        else
            authorRow.settleMateRequested()
    }
    onParentsPointedChanged: {
        if (authorRow.parentsPointed)
            authorRow.openParentsRequested(hashPlate.parentSeatRect(authorRow))
        else
            authorRow.settleParentsRequested()
    }
    onAuthorPointedChanged: {
        if (authorRow.authorPointed)
            authorRow.openAuthorRequested(authorLabel.mapToItem(authorRow, Qt.point(0, authorLabel.height)))
        else
            authorRow.settleAuthorRequested()
    }

    // The stamp's hour and its day in the date's own face: the steps the date is cut back to (`dateHourRoom` /
    // `dateDayRoom`).
    PlainTextLabel {
        id: hourRuler
        visible: false
        text: Words.stampHour(authorRow.details.authorTime)
        font.family: Theme.uiFamily
        font.pixelSize: detailsDate.pixelSize
    }
    PlainTextLabel {
        id: dayRuler
        visible: false
        text: Words.stampDay(authorRow.details.authorTime)
        font.family: Theme.uiFamily
        font.pixelSize: detailsDate.pixelSize
    }
    // Takes the presses no control or value took (規約 §右のペインの字は掴める). Declared before the content so it
    // lies beneath it.
    SweepRoom {
        id: sweepHand
        anchors.fill: parent
        row: authorRow
    }
    RowLayout {
        id: rowContent
        anchors.fill: parent

        // The face's own gap from the pane's edge; any wider reads as the name pushed off the face (デザイン規約 §余白).
        spacing: Theme.spaceXs

        // No signature mark on the face: here it hangs off the name (user decision — ask before changing). A signature
        // is about the person, and the name is what names them; with the name on screen the face uses one corner only
        // (the pen's).
        AvatarButton {
            id: avatarBadge
            face: authorRow.details.avatar
            faceUrl: authorRow.details.avatarUrl
            email: authorRow.details.authorEmail
            pointedAt: authorRow.avatarPointedAt
            Layout.preferredWidth: Metrics.detailsAvatar
            Layout.preferredHeight: Metrics.detailsAvatar
            onClicked: authorRow.avatarClicked()
        }
        ColumnLayout {
            spacing: 0
            Layout.fillWidth: true
            // Name, the signature mark on its shoulder, and — only for a broken signature — a word right of the mark
            // (no frame, `fontSm`): an error read only on hover does not work as one. On the name's line, not the
            // date's: the date line is the co-authors', and a third thing there fights the date and the credit for the
            // left column until the credit is cut; the name line holds one word and has room. Kept against the name:
            // loose, the name takes all the slack and the mark and word drift over to the hash, nobody's. A long name
            // shrinks and the mark and word stay.
            RowLayout {
                id: nameLine
                Layout.fillWidth: true
                // Under the plate's column up to the hash's button, the word on this line: a parent line wider than
                // the hash leaves that blank on this line (`HashPlate.firstLineWidth`).
                Layout.rightMargin: -Math.max(0, hashPlate.implicitWidth - hashPlate.firstLineWidth)
                // The line's steps stand between its words alone (the mark's and the word's margins): a step before the
                // slack would hold a cut name a step off the hash after the slack had gone to nothing — the row's own
                // step to the plate is the slack's floor (規約 §右のペインの字は掴める「行の余白は必ず残す」).
                spacing: 0
                // A field, so the name can be dragged over (規約 §右のペインの字は掴める). It has no `elide`: a long name
                // is clipped with a mark and read in full in the hover card.
                LineText {
                    id: authorLabel
                    text: authorRow.details.authorName
                    // Capped at the name's own width so the mark sits against it, and shrinks with the name clipped
                    // when a long one would crowd the mark out. `LineText.implicitWidth` is already rounded up
                    // (rules-refs/app-ui.md「自然幅の上限は切り上げる」).
                    Layout.fillWidth: true
                    Layout.maximumWidth: authorLabel.implicitWidth
                    color: Theme.textPrimary
                    pixelSize: Theme.fontMd
                    weight: Theme.fontWeightStrong
                    // The "hover opens more" underline, the credit line's vocabulary (規約 §co-author の表示):
                    // `borderStrong` at rest, the name's own colour under the pointer. The only ink an ordinary row
                    // gains is this 1px.
                    BandRule {
                        visible: authorLabel.text !== ""
                        color: authorRow.authorLit ? Theme.textPrimary : Theme.borderStrong
                    }
                    // A handler is passive, so the card it opens keeps its own hover (規約 §hover のツールチップ).
                    HoverHandler {
                        id: authorHover
                        onHoveredChanged: authorRow.showAuthor(authorHover.hovered)
                    }
                }
                // On the name's shoulder like every `!` on a word's right (デザイン規約 §アイコンの席 の右肩; the
                // `iconSm` box), set straight into the name's line: half a gap past the name and nothing after it,
                // both distances measured to the ink, which differs per mark (`SignatureMark.inkAir*`). Top-aligned and
                // left there — a shoulder mark and the signature line up on the box's top, and pulled down they float
                // off the name (a `!` left of a word is another seat, on the capitals' middle).
                SignatureMark {
                    id: sigMark
                    kind: authorRow.signatureKind
                    code: authorRow.signatureCode
                    signer: authorRow.signatureSigner
                    pointedAt: authorRow.signaturePointedAt
                    // A shoulder mark on a word: the `iconSm` box's line, the grid's ratio of `iconStroke`
                    // (デザイン規約 §アイコンの席 の右肩).
                    stroke: Metrics.iconStroke * Theme.iconSm / Theme.iconMd
                    Layout.alignment: Qt.AlignTop
                    Layout.leftMargin: Theme.spaceXs / 2 - sigMark.inkAirLeft
                    Layout.rightMargin: -sigMark.inkAirRight
                }
                Label {
                    visible: sigMark.broken
                    text: qsTr("Bad signature")
                    color: sigMark.tone
                    font.pixelSize: Theme.fontSm
                    Layout.alignment: Qt.AlignVCenter
                    Layout.leftMargin: Theme.spaceXs
                }
                // The slack goes past all three so the mark and the word stay against the name; it is also the hand's
                // widest way into this line (`SweepRoom`).
                Item {
                    id: nameSlack
                    Layout.fillWidth: true
                }
            }
            RowLayout {
                id: dateLine
                Layout.fillWidth: true
                // Under the plate's column up to the parent line, the words on this line (`textRoom`): one parent's
                // line is narrower than the hash, and the date would be cut beside a blank.
                Layout.rightMargin: -Math.max(0, hashPlate.implicitWidth - hashPlate.secondLineWidth)
                // Between the words alone, as on the name's line (the credit's margin): none before the slack.
                spacing: 0
                LineText {
                    id: detailsDate
                    text: Words.stamp(authorRow.details.authorTime)
                    color: Theme.textSecondary
                    pixelSize: Theme.fontSm
                    // The credit beside it sits on the same baseline, its face and count in another box.
                    Layout.alignment: Qt.AlignBaseline
                    // Held at its room both ways (`dateRoom`), so the credit's name gives way — cut, then folded —
                    // before the date does: a crowded Qt layout shrinks every item between its minimum and preferred
                    // widths by one ratio, so a date left loose would lose characters before the credit folds.
                    // Pinned by `tst_authorrowroom.qml`.
                    Layout.preferredWidth: authorRow.dateRoom
                    Layout.minimumWidth: authorRow.dateRoom
                    Layout.maximumWidth: authorRow.dateRoom
                    // A handler is passive: the field keeps its press and drag (`dateTip`).
                    HoverHandler {
                        id: dateHover
                    }
                }
                // The first co-author's face and name, then `+N` (`CoAuthorLine`).
                CoAuthorLine {
                    id: coBlock
                    records: authorRow.details.coAuthors
                    lit: authorRow.matesLit
                    nameWidth: authorRow.paneWidth / 2
                    // Capped at the names' width and yielding when the row cannot hold them, as the name above does.
                    // Without the pair the line is Fixed — a floor the layout cannot go under — and every box in the
                    // pane paints past the window's edge.
                    Layout.fillWidth: true
                    Layout.maximumWidth: authorRow.creditCeiling
                    Layout.preferredWidth: authorRow.creditRoom
                    // Folded is as small as it draws: under that its face and count would run into the parents.
                    Layout.minimumWidth: coBlock.foldedWidth
                    Layout.alignment: Qt.AlignBaseline
                    // The date's minutes stand from the credit's face as the face from its name (user decision — ask
                    // before changing).
                    Layout.leftMargin: Theme.spaceXs
                    onPointerChanged: inside => authorRow.showCoAuthors(inside)
                }
                Item {
                    id: dateSlack
                    Layout.fillWidth: true
                }
            }
        }
        HashPlate {
            id: hashPlate
            Layout.alignment: Qt.AlignRight
            sha8: authorRow.details.sha8
            fullSha: authorRow.details.shaHex
            parents: authorRow.stashed && authorRow.details.parentHex !== "" ? [authorRow.details.parentHex]
                                                                             : authorRow.details.parentHexes
            parentRoom: authorRow.parentRoom
            shaDigits: authorRow.shaDigits
            unrolled: authorRow.parentsUnrolled && hashPlate.unrollsInPlace
            firstBase: authorRow.firstBase - authorRow.laidY(hashPlate)
            secondBase: authorRow.secondBase - authorRow.laidY(hashPlate)
            onMorePointedChanged: authorRow.showParents(hashPlate.morePointed)
            onCopyRequested: text => authorRow.copyRequested(text)
            onParentClicked: oidHex => authorRow.parentClicked(oidHex)
        }
    }
}
