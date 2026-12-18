pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import platitude
import platitude.ui
import platitude.ui.face
import platitude.ui.input

// A form field that also offers a list, only ever a shortcut past typing: what git accepts is wider than anything this
// app can enumerate. Drawn from tokens: the built-in popup's ground is `palette.base` with no frame, lost on the pane.
ComboBox {
    id: combo

    /// Shown while the field is empty (`TextInput` has no placeholder of its own).
    property string placeholder: ""

    /// The list is the whole set of answers: the field takes no text, and the owner keeps `wanted` — picking a row
    /// reports the choice without overwriting a binding on `wanted`.
    property bool pickOnly: false

    /// A read is out for the list; the arrow's seat turns instead, since an arrow over an empty list says "nothing".
    property bool loading: false

    /// The width at which the value stands uncut — the word, the input's insets, the control's left one, and the
    /// arrow's seat, counted whether the arrow is drawn or not: the control gives way by the seat only while it is
    /// drawn (Fusion's `rightPadding`), so a box with no list asks that much over. Rounded up and one over: a field
    /// exactly its name's width comes back elided by the rounding. What a layout asks of the box (`AskPairRow`), and
    /// picking only, the box's own width (`implicitWidth`).
    readonly property real wantedWidth: Math.ceil(input.fitWidth) + 1
                                        + input.leftPadding + input.rightPadding
                                        + combo.leftPadding + seat.width

    /// The last row acts (the way to an answer the list lacks), set off by a menu's separator (デザイン規約 §メニュー).
    property bool lastRowActs: false

    /// The row that wears the push mark; empty marks none (デザイン規約 §リモートを書き留める).
    property string markedRow: ""

    /// The rows that cannot be taken now, by their words: listed in the warning colour, as a name box wears what it
    /// turns down, and passed over — a press on one, the arrows and Enter leave the value where it is and the list
    /// down. Why is the owner's to say beside the field, so the rows have no tip (デザイン規約 §無効). Picking only; the
    /// owner still turns down a refused row reported — a letter typed on the shut field takes Qt's search's row.
    property var refusedRows: []
    /// Whether row `index` is one of them.
    function refuses(index) {
        return index >= 0 && index < combo.count && combo.refusedRows.indexOf(String(combo.model[index])) >= 0
    }
    /// The arrow keys over refused rows: one step `by` past every refused row in the way — none where only refused
    /// rows lie that way. In the list the keyboard's row moves, as Qt's step moves it; on the shut field the row is
    /// taken, as Qt's step takes it, with no refused row reported on the way.
    function stepOver(by) {
        let at = combo.popup.visible ? combo.highlightedIndex : combo.currentIndex
        let to = at + by
        while (combo.refuses(to))
            to += by
        if (to < 0 || to >= combo.count)
            return
        if (!combo.popup.visible) {
            combo.currentIndex = to
            combo.activated(to)
            return
        }
        for (; at !== to; at += by) {
            if (by > 0)
                combo.incrementCurrentIndex()
            else
                combo.decrementCurrentIndex()
        }
    }
    // Before Qt's own keys (`Keys.priority` is before the item): an arrow steps over the refused rows, and the keys
    // that take the row under the keyboard — Enter on its press and its release, Space on its release — are kept off
    // a refused one. Only while there are any, so every other field keeps Qt's keys whole.
    Keys.onPressed: event => {
        if (combo.refusedRows.length === 0)
            return
        if (event.key === Qt.Key_Up || event.key === Qt.Key_Down) {
            combo.stepOver(event.key === Qt.Key_Down ? 1 : -1)
            event.accepted = true
        } else if (combo.takesRefused(event.key)) {
            event.accepted = true
        }
    }
    Keys.onReleased: event => {
        if (combo.refusedRows.length !== 0 && combo.takesRefused(event.key))
            event.accepted = true
    }
    /// `key` would take the refused row the open list's keyboard stands on.
    function takesRefused(key) {
        return combo.popup.visible && combo.refuses(combo.highlightedIndex)
               && (key === Qt.Key_Return || key === Qt.Key_Enter || key === Qt.Key_Space || key === Qt.Key_Select)
    }

    /// The item the list may spread across, wider than the field, to show its rows whole (デザイン規約 §選ぶ欄と打つ欄;
    /// user decision — ask before changing): a field in the left half of it spreads to the right, one in the right half
    /// to the left, and no row is cut while the item holds it. Null for a list as wide as the field.
    property Item spreadWithin: null
    /// The list's width: the field's, or as wide as its rows need where it may spread, up to the item it spreads in.
    readonly property real listWidth: combo.spreadWithin === null ? combo.width
        : Math.min(combo.spreadWithin.width,
                   Math.max(combo.width, combo.rowsWidth(combo.model, combo.font, combo.markedRow, combo.markStep)))
    /// How far the push mark stands in from its row's end, past the row's own inset (`spaceXs`): clear of the list's
    /// floating thumb while it stands, since right-set ink on that side would stand under it whenever the list scrolls
    /// (デザイン規約 §QML 実装ルール「その辺に右揃えのインクが立つ」). A list that fits has no thumb, and the mark ends
    /// at the row's inset, as a menu row's end column does (`AppMenuItem`'s badge).
    readonly property real markStep: rows.ScrollBar.vertical.visible
                                     ? rows.ScrollBar.vertical.width - Theme.spaceXs : 0

    /// The value cut to fill the box up to the arrow's step (`WordFace.cutToFit`): in its middle, a remote's at its
    /// end. Worked out again whenever what it reads changes while it is drawn (`recut`), not bound: the ruler that
    /// agrees with the laid-out text measures the string it is handed, which a binding cannot hand it.
    property string cutValue: ""
    readonly property real cutRoom: input.room
    /// A typed name too long for the box, with nobody typing in it, is shown cut as a picked value is; typing, it
    /// scrolls whole (user decision — ask before changing; デザイン規約 §選ぶ欄と打つ欄 — the web's `text-overflow:
    /// ellipsis` on a field not being edited). Only a box that holds a name (`leadMark`).
    readonly property bool idleCut: !combo.pickOnly && combo.leadMark !== "" && !input.activeFocus
                                    && input.fitWidth > input.room
    /// The value is drawn cut, picked or idle.
    readonly property bool shownCut: input.fitWidth > input.room && (combo.pickOnly || combo.idleCut)
    /// Automation: the idle cut as drawn, to read where its line stands against the input's.
    readonly property alias idleLabel: idleWord
    /// The whole value under a hand on a cut one (デザイン規約 §寸法「名前の天井」— 全文は hover). Under the box, as the
    /// list comes down, and never over the list.
    readonly property TipAsk cutTip: TipAsk {
        target: combo
        under: true
        asked: combo.shownCut && fieldHover.hovered && !Hand.away && !combo.popup.visible
        words: combo.wanted
    }

    /// The kind of name the field holds, as a mark at its left edge that is no part of the value — it cannot be typed
    /// over, selected or pressed (デザイン規約 §ref の種別「名前の印」): the cloud of a remote, the branch of a branch's
    /// name. Empty for none.
    property string leadMark: ""

    /// The value; `editText` follows it. A model arriving snaps `currentIndex` to the first row and drags the text
    /// along, so the text is held here and put back once the swap settles. Only a person moves it — a picked row, or
    /// `textEdited` (not emitted for text set in code). `editText` changing, `activeFocus` and `popup.opened` cannot
    /// tell a person from the reset, which runs before `onModelChanged`.
    property string wanted: ""
    onWantedChanged: {
        if (!combo.pickOnly && combo.editText !== combo.wanted)
            combo.editText = combo.wanted
        combo.recut()
    }
    onActivated: index => {
        if (!combo.pickOnly)
            combo.wanted = combo.textAt(index)
    }
    // Undo the swap's reset once it has finished.
    onModelChanged: wantedLater.restart()
    readonly property TurnLater wantedLater: TurnLater {
        id: wantedLater
        onTriggered: {
            if (!combo.pickOnly)
                combo.editText = combo.wanted
        }
    }

    /// A list row's air either side of its word (`AppMenuItem.padding`, デザイン規約 §選ぶ欄と打つ欄), not the style's
    /// wider one: what the rows stand their words in, and what the list's width counts (`rowsWidth`).
    readonly property real rowAir: Theme.spaceXs

    /// The width the list needs for its widest row, whole: the word, the push mark and its step where the row wears
    /// it, the row's air and the card's. Its inputs are arguments, so a binding calling it follows them
    /// (rules/app-ui.md「メソッドはバインディングが依存を取らない」), and the ruler is handed the rows' face here —
    /// `Theme.uiFamily` at the field's size, as the rows draw it — rather than by a binding, which can land after the
    /// binding that calls this. A `FontMetrics` reads a little wider than the laid-out text (`WordFace.cutToFit`),
    /// which only leaves the widest row a little air.
    function rowsWidth(model, font_, marked, step) {
        rowFace.font = Qt.font({ family: Theme.uiFamily, pixelSize: font_.pixelSize })
        let widest = 0
        const count = model !== null && model !== undefined && model.length !== undefined ? model.length : 0
        for (let i = 0; i < count; i++) {
            const word = String(model[i])
            const mark = word !== "" && word === marked ? MarkSeat.cell(font_.pixelSize) + step : 0
            widest = Math.max(widest, rowFace.advanceWidth(word) + mark)
        }
        return Math.ceil(widest) + 1 + 2 * (combo.rowAir + list.padding)
    }
    /// Seats the list as it opens: under the field's left edge, spreading right, or under its right edge, spreading
    /// left — by which half of `spreadWithin` the field stands in — and held inside that item.
    function placeList() {
        if (combo.spreadWithin === null) {
            list.x = 0
            return
        }
        const at = combo.mapToItem(combo.spreadWithin, Qt.point(0, 0)).x
        const right = at + combo.width / 2 <= combo.spreadWithin.width / 2
        list.x = right ? Math.min(0, combo.spreadWithin.width - at - list.width)
                       : Math.max(combo.width - list.width, -at)
    }
    /// Cuts the value again (`cutValue`) — only where it is drawn cut: a picked value, or a typed one with nobody
    /// typing in it. The ruler takes the field's face here rather than by a binding, which can land after the handler
    /// that calls this.
    function recut() {
        if (!combo.pickOnly && !combo.idleCut)
            return
        cutRuler.font = combo.font
        // The mark's room: the face's own `…` (`CutMark`).
        cutRuler.text = WordFace.cutGlyph
        const markWidth = cutRuler.advanceWidth
        combo.cutValue = WordFace.cutToFit(word => {
            cutRuler.text = word
            return cutRuler.advanceWidth
        }, combo.wanted, input.room, combo.leadMark === "remote", markWidth)
    }

    editable: !combo.pickOnly
    // Picking only, the width the value stands whole at (`wantedWidth`): the style's reads the input's, which follows
    // the value as cut to the input's room, which follows the box's own width — a box with no width given yet sizes
    // itself from itself (a remote of a letter or two loops it). Editable, the style's.
    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            combo.pickOnly ? combo.wantedWidth : implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Theme.controlHeight
    font.pixelSize: Theme.fontMd
    onCutRoomChanged: combo.recut()
    onFontChanged: combo.recut()
    onLeadMarkChanged: combo.recut()
    onIdleCutChanged: combo.recut()
    Component.onCompleted: combo.recut()

    // The ground says whether there is anything to type here (デザイン規約 §選ぶ欄と打つ欄).
    background: Rectangle {
        color: combo.pickOnly ? "transparent" : Theme.bgBase
        radius: Theme.radiusSm
        border.color: combo.activeFocus ? Theme.borderFocus : Theme.borderDefault
        border.width: Theme.borderWidth
    }

    // Own contentItem, so it does not go through palette (§無効).
    contentItem: TextInput {
        id: input
        /// The word's room and the whole value's width. Whether to cut is decided from these two, not from the elide's
        /// answer, which cuts a name that fits by a fraction too; `wantedWidth` reads the same pair.
        readonly property real room: input.width - input.leftPadding - input.rightPadding
        readonly property real fitWidth: whole.advanceWidth
        // Picking only, the value is the owner's (ComboBox keeps `editText` only when editable), cut in the middle — a
        // remote's at its end, its head being the remote (デザイン規約 §寸法「upstream 名(remote-tracking 名)だけは末尾で切る」): a
        // read-only `TextInput` too narrow scrolls to the caret and loses the name's head unmarked. Cut to fill the
        // room up to the arrow's step (`WordFace.cutToFit`), into the string the field holds (`cutValue`).
        text: combo.pickOnly ? (input.fitWidth > input.room ? combo.cutValue : combo.wanted) : combo.editText
        // Clear while the cut stands in for it (`idleWord`): a typed value with nobody typing in it, or a picked one
        // cut — its text the cut value, whose `…` is the font's.
        color: combo.idleCut || combo.shownCut ? "transparent" : combo.enabled ? Theme.textPrimary : Theme.textMuted
        font: combo.font
        // The plain boxes' inset (`SlimField`), which this field stands beside in the question bar — and the kind's
        // mark after it, a sign on the value (`leadMark`), in the seat it takes leading the frame
        // (`MarkSeat.leadCell`).
        leftPadding: Theme.spaceXs + (combo.leadMark !== "" ? MarkSeat.leadCell(input.font.pixelSize) : 0)
        // Stops the word short of the arrow: the control gives way only by the indicator's width, and the arrow's seat
        // stands its step from the frame (`seat`, `spaceXs`) further in, while a `TextInput` does not elide —
        // unstopped, a long name runs under the arrow. The word ends `spaceXs` short of the arrow's ink, as the ink
        // ends `spaceXs` short of the frame (user decision — ask before changing; デザイン規約 §余白「印の側も同じ刻み」):
        // that step, plus the seat's step, less the air the seat holds left of the ink. No list, the plain inset: no
        // width is given up to an arrow not drawn. `tst_appcombo` holds both, and that the control gives way by exactly
        // the indicator's width.
        rightPadding: combo.hasList ? 2 * Theme.spaceXs - seat.inkLeft : Theme.spaceXs
        verticalAlignment: Text.AlignVCenter
        readOnly: combo.pickOnly
        selectByMouse: !combo.pickOnly
        selectionColor: Theme.bgSelected
        selectedTextColor: Theme.textPrimary
        onTextChanged: if (!combo.pickOnly) combo.editText = text
        onTextEdited: combo.wanted = text
        // A typed value longer than the box scrolls to the caret, and unclipped its head is drawn out past the frame
        // (`set-upstream` with an 80-letter name shows it).
        clip: true
        // The whole name's width, from a ruler with no cut: the cut answers about what it drew, so a field sized from
        // it stays cut.
        TextMetrics {
            id: whole
            font: input.font
            text: combo.wanted
        }
        // The inset's own ground inside the frame and clear of its rounded corners, so a scrolled value's head passes
        // under the mark, not through it. A picked value is cut to its room and never scrolls.
        Rectangle {
            id: leadGround
            readonly property real inX: Math.max(0, Theme.borderWidth - input.x)
            readonly property real inY: Math.max(0, Theme.radiusSm - input.y)
            visible: combo.leadMark !== "" && !combo.pickOnly
            x: leadGround.inX
            y: leadGround.inY
            width: input.leftPadding - leadGround.inX
            height: Math.min(input.height, combo.height - Theme.radiusSm - input.y) - leadGround.inY
            color: Theme.bgBase
        }
        // The value, cut, while nobody is typing in it (`idleCut`) or as picked (`shownCut`), on the input's own line
        // in pieces round the cut mark (`CutPieces`); the input's own text goes clear meanwhile, so no scrolled piece
        // of it and no typed `…` is drawn beside.
        CutPieces {
            id: idleWord
            visible: combo.idleCut || combo.shownCut
            x: input.leftPadding
            width: input.room
            height: input.height
            whole: combo.wanted
            text: combo.cutValue
            color: combo.enabled ? Theme.textPrimary : Theme.textMuted
            // The field's wash where it has one: picking only, the value under the pieces is the cut itself, drawn
            // where they are drawn.
            ground: combo.pickOnly ? "transparent" : Theme.bgBase
            font: input.font
        }
        // In the inset, on the value's line: drawn, not written, so the value starts after it and none of it is text.
        NavIcon {
            id: leadIcon
            visible: combo.leadMark !== ""
            x: Theme.spaceXs + MarkSeat.leadX(leadIcon.size, leadIcon.width)
            y: 0
            width: leadIcon.wordCell
            height: input.height
            kind: combo.leadMark !== "" ? combo.leadMark : "branch"
            set: "sign"
            size: input.font.pixelSize
            wordBase: input.baselineOffset
            nameAir: WordFace.nameAir(input, input.text)
            // Its kind's colour, as a name's mark is anywhere (`NavIcon.inkBeside`); grey with the box.
            tint: leadIcon.inkBeside(combo.enabled ? Theme.textPrimary : Theme.textMuted)
        }
        // A read-only input still takes the press, so the control would never see the click that opens its list.
        MouseArea {
            anchors.fill: parent
            enabled: combo.pickOnly
            onClicked: combo.pressField()
        }
        // Editable, Qt hands the press to the input and only the arrow would open the list. A handler, so the input
        // still places the caret; a tap, so a drag-select does not drop the list over the selection.
        TapHandler {
            enabled: !combo.pickOnly
            onTapped: combo.pressField()
        }
        PlainTextLabel {
            anchors.fill: parent
            visible: input.text === ""
            text: combo.placeholder
            color: Theme.textMuted
            font: combo.font
            leftPadding: input.leftPadding
            verticalAlignment: Text.AlignVCenter
        }
    }

    indicator: Item {
        id: seat
        // The field's inner step from the frame, as the words keep on the left; the mark a step down so its own air
        // does not stack on that step (デザイン規約 §余白「印の側も同じ刻み」).
        x: combo.width - width - Theme.spaceXs
        y: (combo.height - height) / 2
        width: Theme.iconSm
        height: Theme.iconSm
        // Nothing to open, nothing to point at (see `hasList`).
        visible: combo.hasList
        /// The air the seat holds left of the arrow's ink (the mark is centred in it), which the word's stop takes
        /// back.
        readonly property real inkLeft: (seat.width - arrowMark.inkWidth) / 2
        // One ring at a time: here while the card is shut, inside it once it is up.
        readonly property bool waits: combo.loading && !combo.popup.opened
        // Two marks, not one: an animator takes the property it turns, killing the arrow's `rotation` binding for good,
        // so a shared mark comes back pointing sideways. Invisible in headless, where the ring is held still.
        SpinnerIcon {
            anchors.fill: parent
            spinning: seat.waits
        }
        NavIcon {
            id: arrowMark
            anchors.fill: parent
            visible: !seat.waits
            kind: "chevron"
            tint: Theme.textSecondary
            // Drawn pointing right; down is where the list comes from.
            rotation: 90
        }
    }

    /// A press on the field, wherever it came from — the one meaning of a press, which the `TapHandler` (typed), the
    /// `MouseArea` (`pickOnly`) and the automation verbs all enter. Picking only, it toggles; editable, the caret lands
    /// and the list comes down, and a second press only moves the caret.
    function pressField() {
        if (combo.pickOnly) {
            if (combo.popup.opened)
                combo.popup.close()
            else
                combo.offer()
            return
        }
        // For the automation verb, which has no pointer; a real press already placed the caret.
        input.forceActiveFocus()
        // After the release: a list opened while the input's exclusive grab is still unwinding is taken straight back
        // down a frame later. `pickOnly`'s MouseArea holds the grab itself, so it needs no wait.
        offerLater.restart()
    }
    readonly property TurnLater offerLater: TurnLater {
        id: offerLater
        onTriggered: combo.offer()
    }

    /// A letter typed now would land in the field — for runs, since a photograph cannot answer it.
    readonly property bool typing: !combo.pickOnly && input.activeFocus

    /// Enter with nothing standing over the box. Not `accepted`: Qt raises it on the key press, before the release
    /// picks the highlighted row, so it carries the name that row is about to replace (`tst_appcombo`). Under the list,
    /// Enter picks the row (デザイン規約 §立っている質問は 1 か所で聞く).
    signal submitted()
    onAccepted: if (!combo.popup.visible) combo.submitted()

    /// Opens the list, if `hasList`.
    function offer() {
        if (combo.hasList)
            combo.popup.open()
    }

    /// Rows, or a read that may still bring some: the card opens on that with a ring, since refusing leaves the press
    /// unanswered (デザイン規約 §進行中・回数押しの定数「進行中を言うのはリングの仕事」). With neither, the arrow goes.
    readonly property bool hasList: combo.count > 0 || combo.loading
    /// Automation only: the card's middle-button hand, and how far it has sent the rows (a middle button cannot be
    /// injected).
    readonly property alias listHand: listHand
    readonly property real listAt: rows.contentY
    // The read came back empty while the card was up: the card cannot say nothing, so it goes.
    onHasListChanged: if (!combo.hasList) combo.popup.close()

    popup: Popup {
        id: list
        // Written in while it stands: some presses outside never reach the scene to close it (`OutsidePress`).
        readonly property bool inOutsidePress: OutsidePress.counts(list.visible, list.closePolicy)
        y: combo.height
        width: combo.listWidth
        padding: Theme.spaceXs
        // A list wider than the field is seated as it opens, and again when its rows widen while it stands.
        onWidthChanged: if (list.visible) combo.placeList()
        // The default policy reads the field's own press as outside, so a second press could never close the list.
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
        onInOutsidePressChanged: OutsidePress.stand(list, list.inOutsidePress)
        Component.onDestruction: OutsidePress.stand(list, false)
        // Also reached by the control's own press. Picking only, the arrows start from the value; on an editable list
        // moving `currentIndex` drags the text (see `wanted`).
        onAboutToShow: {
            if (!combo.hasList) {
                combo.popup.close()
                return
            }
            if (combo.pickOnly)
                combo.currentIndex = combo.find(combo.wanted)
            combo.placeList()
        }
        // Plus the popup's own padding, or the last row is cut.
        implicitHeight: Math.min(contentItem.implicitHeight, Theme.rowHeight * 8) + topPadding + bottomPadding
        background: AppCardFace {}
        // A ring in a row's height while the rows are read, then the rows.
        contentItem: Item {
            implicitHeight: rows.count > 0 ? rows.contentHeight : Theme.rowHeight
            SpinnerIcon {
                anchors.centerIn: parent
                width: Theme.iconMd
                height: Theme.iconMd
                spinning: rows.count === 0 && combo.loading
            }
            ListView {
                id: rows
                anchors.fill: parent
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                implicitHeight: contentHeight
                model: combo.delegateModel
                currentIndex: combo.highlightedIndex
                // The see-through thumb: the rows run under it (デザイン規約 §色 スクロールバー).
                ScrollBar.vertical: AutoScrollBar {}
                // The hand an `AppListView` carries, since this list is not one.
                MiddleAutoScroll {
                    id: listHand
                    parent: rows
                    anchors.fill: parent
                    visible: rows.ScrollBar.vertical.visible
                    onDrifted: by => rows.contentY =
                        Math.max(0, Math.min(rows.contentY + by.y, rows.contentHeight - rows.height))
                }
            }
        }
    }

    delegate: ItemDelegate {
        id: row
        required property string modelData
        required property int index
        readonly property bool acts: combo.lastRowActs && row.index === combo.count - 1
        /// The separator above and its air (デザイン規約 §メニュー).
        readonly property int lead: row.acts ? 2 * Theme.spaceXs + Theme.borderWidth : 0
        /// The row holding the value; Qt's highlight is only where the keyboard is (デザイン規約 §選ぶ欄と打つ欄).
        readonly property bool current:
            !row.acts && row.modelData !== "" && row.modelData === (combo.pickOnly ? combo.wanted : combo.editText)
        /// Listed, not to be taken (`refusedRows`): disabled, so a press is not a click and a hand lights nothing.
        readonly property bool refused: combo.refusedRows.indexOf(row.modelData) >= 0
        enabled: !row.refused
        width: combo.popup.availableWidth
        height: Theme.rowHeight + row.lead
        topPadding: row.lead
        leftPadding: combo.rowAir
        rightPadding: combo.rowAir
        highlighted: combo.highlightedIndex === row.index
        // Said: Qt would name the row after its `text`, which holds no words (rules-refs/app-ui.md「ボタンは名前を持つ」).
        Accessible.name: row.modelData
        // The line and the row's grounds apart: a wash over the whole item would swallow the line.
        background: Item {
            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                y: Theme.spaceXs
                height: Theme.borderWidth
                color: Theme.borderSubtle
                visible: row.acts
            }
            // The value's ground under the hand's wash, an overlay colour, so both read (デザイン規約 §選ぶ欄と打つ欄).
            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: Theme.rowHeight
                radius: Theme.radiusSm
                color: row.current ? Theme.bgSelected : "transparent"
            }
            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: Theme.rowHeight
                radius: Theme.radiusSm
                color: row.highlighted ? Theme.bgHover : "transparent"
            }
        }
        contentItem: Item {
            // Cut at the end with the cut mark (`CutName`, closed up), in the face `rowsWidth` measures the list in: a
            // popup takes its window's face, not the field's.
            CutName {
                id: rowWord
                closed: true
                cutAt: "end"
                anchors.fill: parent
                anchors.rightMargin: mark.visible ? mark.width + mark.anchors.rightMargin : 0
                text: row.modelData
                color: row.refused ? Theme.warning : Theme.textPrimary
                pixelSize: Theme.fontMd
            }
            // The left menu's push mark for that remote, at its colour: a state after the name, as the left menu sets
            // it (デザイン規約 §アイコンの席「名前の後の状態」).
            NavIcon {
                id: mark
                visible: !row.acts && row.modelData !== "" && row.modelData === combo.markedRow
                kind: "push"
                set: "name"
                size: rowWord.font.pixelSize
                wordBase: rowWord.y + rowWord.baselineOffset - mark.y
                tint: Theme.accent
                // The seat of the row's letters (`MarkSeat`, デザイン規約 §アイコンの席 の名指し).
                width: MarkSeat.cell(rowWord.font.pixelSize)
                // Past the baseline: the mark's foot hangs a share of a pixel under it (`NavIcon.footed`).
                height: Theme.iconMd
                anchors.right: parent.right
                // Clear of the list's floating thumb while it stands (`markStep`), which the list's width counts.
                anchors.rightMargin: combo.markStep
                anchors.verticalCenter: parent.verticalCenter
            }
        }
    }

    FontMetrics {
        id: rowFace
    }
    TextMetrics {
        id: cutRuler
    }
    HoverHandler {
        id: fieldHover
    }
}
