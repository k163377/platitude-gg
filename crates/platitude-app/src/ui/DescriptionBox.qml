import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.pixel

// The description box, wherever a commit message is written or read, and the one box whose corner grip pulls it
// taller. Its rest height is the pair's split (`MessageEditor`); the two description boxes (details pane, commit
// editor) can be pulled down from there by hand — a body longer than its rest is everyday, a summary that long an
// accident, so only this box grows. The pane owns the bound (`room` / `owed`): the pull stops where everything beside
// the box stays in view and the file list keeps its floor (`MessageEditor.listFloor`). What shares the block
// with the box (the committer row and the CHANGES band in the details pane, the check rows and the commit button in
// the commit editor) never gives, so that one bound guards them all. The box also stops at its own text: a box taller
// than its words stands as an empty frame under the next, shorter commit. A pane that shrinks under a pull — the
// window, the log coming up, the save row appearing — takes back what the hand added first (`owed`), or the column
// runs out of the pane and the author row or the commit button lands on the window's foot.
//
// The grip stands only where pulling moves something (the text runs past the box, or a pull stands): a target only
// where pressing works. Its mark is two slashes in the corner (`grip`), `borderStrong` at rest and `textSecondary`
// under the pointer; the cursor is the vertical sizing one, promising the direction only. A pull and the reading depth
// belong to the message they were made on: another commit, or an amend loading HEAD's words, puts the box back to that
// message's rest height and its first line (`resetForNewMessage`).
//
// Headless: `details-grow` / `details-grow-squeeze` / `wip-grow` / `wip-grow-squeeze`. A run reads a beat after the
// pull: inside the same handler the list still answers the height it had before it gave way.
Rectangle {
    id: box

    /// How much taller the pane can still let the box grow.
    property real room: 0
    /// How much of the pull the pane needs back.
    property real owed: 0

    property alias text: area.text
    property alias cursorPosition: area.cursorPosition
    readonly property alias cursorRectangle: area.cursorRectangle
    /// The flickable the words scroll in, which their `ScrollView` keeps to itself (`MessageEditor.rewrite`).
    readonly property var flick: textView.contentItem
    /// The words as the document holds them this moment — `text` says an edit's words only once it is told.
    function documentText() { return area.getText(0, area.length) }
    property alias readOnly: area.readOnly
    /// The words the empty box shows, drawn by the box with a `PlainTextLabel` (`SummaryArea.placeholder` says why).
    property string placeholder: ""
    /// The colour the text is painted in — the side the smoke hooks report (`descriptionColor`): `focused` alone reads
    /// lit even where the colour's binding is broken. Headless: `edit-message-focus` against `wip-message(-focus)`.
    readonly property color textColor: area.color
    /// Being written in: the caret is here, or this box's own menu stands over it (`FieldMenuSeat.holding`).
    readonly property bool focused: area.activeFocus || menuSeat.holding
    /// Automation: the bar inside the box (a run reads its opacity, the painted side) and how far the text stands.
    readonly property alias bar: textBar
    readonly property real textAt: textView.contentItem ? textView.contentItem.contentY : 0
    /// Automation only: the middle-button hand, driven without a pointer (a middle button cannot be injected).
    readonly property alias hand: hand

    /// What the pane allots this box at rest, before any pull.
    property real restHeight: Theme.messageMaxHeight
    /// How much taller than that the hand has pulled it; the pane adds it to the block it lays out. A plain property:
    /// `setBoxHeight` assigns to it, which would end a binding for good — and the give-back (`onOwedChanged`) calls it
    /// with no drag, so a bound `extra` would be cut there and every message after would keep that height.
    property real extra: 0
    /// What the text would take if nothing held it in.
    readonly property real wants: area.implicitHeight + Theme.spaceSm
    /// What the box was actually given, read back off the layout.
    readonly property real boxHeight: box.height
    /// The ceiling a pull can reach: its own text, capped at what the pane has left to lend.
    readonly property real ceiling: Math.min(Math.max(box.wants, box.restHeight), box.height + box.room)
    /// Reported to the smoke hooks.
    readonly property real cap: box.restHeight + box.extra
    /// Whether the grip is offered: while the text runs past the box, and while a pull stands (putting it back is the
    /// same grip).
    readonly property bool grips:
        box.wants > box.height + Theme.borderWidth && (box.room > 0 || box.extra > 0) || box.extra > 0

    /// The one place the pull is recorded, as an offset from the pane's allotment, so a summary that gains a line
    /// moves the box with it.
    function setBoxHeight(want) {
        box.extra = Math.max(0, Math.min(want - box.restHeight, box.wants - box.restHeight, box.extra + box.room))
    }
    /// Every pull — the drag and the smoke hooks — comes through here, so the clamp and the refusal are one answer.
    function pullTo(want) {
        box.unpin()
        box.askedHeight = want
        // Judged before the pull lands: the bound is `boxHeight + room`, and `room` only updates on the next layout,
        // so read afterwards it has grown by what the box took and always says the ask fitted.
        box.askedPast = want > box.ceiling + Theme.splitterWidth || want < box.restHeight - Theme.splitterWidth
        box.setBoxHeight(want)
    }
    /// Smoke hook: pull the grip down by dy, through the drag's clamp.
    function grow(dy) {
        box.pullTo(box.height + dy)
    }
    /// Put the pull and the reading position back — called wherever the pane swaps in a different message (see the
    /// header). The view follows the caret, so the caret goes to the top with it.
    function resetForNewMessage() {
        box.extra = 0
        area.cursorPosition = 0
        box.pinnedTop = true
        box.toTop()
    }
    function toTop() {
        if (textView.contentItem)
            textView.contentItem.contentY = 0
    }
    /// Held at the top until the reader moves it: Qt sends the caret to the end as `readOnly` flips
    /// (`QQuickTextEdit::setReadOnly`) and the view follows it there, and the flip can come after a one-off reset — a
    /// commit's message is put in and the card turns editable each on its own.
    property bool pinnedTop: false
    /// The reader took the box over: a wheel, a caret, or a pull.
    function unpin() {
        box.pinnedTop = false
    }
    Connections {
        target: textView.contentItem
        enabled: box.pinnedTop
        function onContentYChanged() {
            if (box.pinnedTop && textView.contentItem.contentY !== 0)
                textView.contentItem.contentY = 0
        }
        function onContentHeightChanged() {
            if (box.pinnedTop)
                textView.contentItem.contentY = 0
        }
    }

    // ---- a pull the box has nothing left to answer with -----------------
    /// What the last pull asked for, clamped or not — the only thing that can tell a refusal from a rest (規約
    /// §掴める境界は答える).
    property real askedHeight: 0
    /// Where the hand is, in scene coordinates — the badge is drawn in `RepoPage`'s overlay.
    property point gripPoint: Qt.point(0, 0)
    /// Automation only: stands in for the press the hooks cannot make.
    property bool gripHeld: false
    readonly property bool gripDragging: grip.pressed || box.gripHeld
    /// Whether the last ask was past what the box could give — only `pullTo` can judge it.
    property bool askedPast: false
    /// Whether a pull is asking for a height the box cannot be, either way. Letting go ends it, so no badge is
    /// stranded.
    readonly property bool gripRefused: box.gripDragging && box.askedPast
    /// How far into the text's inset the bar stops while the grip is offered: at the mark's highest ink, so the down
    /// arrow stands wholly above the grip, never down in the mark's square beside its slant (user decision — it reads
    /// as buried there), and keeps from it the air its end holds below it anywhere (`AutoScrollBar.arrowSpan`).
    /// Chromium yields the whole corner square and leaves its arrow floating above the grip; this stops closer (user
    /// decision). Rounded up: an end reaching into the mark would bring the arrow down onto it.
    readonly property int gripYield: Math.ceil(textView.y + textView.height - (grip.y + gripMark.y + gripMark.inkTop))
    /// Automation: a pull carried past one of the two ends (`_PGG_AUTO_ACT=divider-refuse`, cases `desc-max` /
    /// `desc-min`).
    function pullPast(down) {
        const over = 4 * Theme.splitterWidth
        const want = down ? box.ceiling + over : box.restHeight - over
        // The hand stands where a drag asking for `want` leaves it: on the grip's middle as a box that tall would put
        // it, written before the pull as the drag writes it. Not off `boxHeight`: the box takes the pull on the next
        // layout, so read after the pull it is still the height before, and the badge would stand at the corner the
        // grip leaves.
        box.gripPoint = box.mapToItem(null, Qt.point(box.width - gripMark.width / 2, want - gripMark.height / 2))
        box.gripHeld = true
        box.pullTo(want)
    }
    // The badge is the page's (`RepoPage`): a refused hand is outside this box, and a badge parented here is
    // composited under the author card and the file list.
    /// A wheel this box had nothing left to do with, in pixels. Whoever put the box on a scrolling surface moves that
    /// surface by it — the box covers most of it, which could otherwise not be reached by wheel. Handed on by hand,
    /// not by `event.accepted = false` for Qt to pass along: a wheel cannot be injected, so no headless run could prove
    /// that road.
    signal wheelPastEnd(real pixels)
    /// Escape with the caret in here; whoever owns the text decides what it means (`MessageEditor`).
    signal escaped()
    /// The wheel is taken here because a flickable at its end keeps the event and says nothing.
    readonly property real wheelStep: Metrics.wheelRows * Theme.fontMdLine
    function rollBy(dy) {
        box.unpin()
        const flick = textView.contentItem
        const pixels = dy / 120 * box.wheelStep
        const max = Math.max(0, flick.contentHeight - flick.height)
        // From where the notch in flight is aiming, or two quick notches land as one (`ScrollSend.at`).
        const from = send.at
        const next = Math.max(0, Math.min(max, from - pixels))
        if (Math.abs(next - from) > 0.5) {
            send.glideTo(next)
            return
        }
        box.wheelPastEnd(pixels)
    }
    readonly property ScrollSend send: ScrollSend {
        id: send
        view: textView.contentItem
    }
    /// The middle button's drift — the words and nothing else. Unlike the wheel it hands nothing to the surface under
    /// the box: the box travels with that surface and would carry the ring away from the pointer that set it.
    function driftText(dy) {
        box.unpin()
        // A notch still in flight would pull against the drift for its last beat (`ScrollSend.halt`).
        send.halt()
        const flick = textView.contentItem
        flick.contentY = Math.max(0, Math.min(flick.contentHeight - flick.height, flick.contentY + dy))
    }
    /// Smoke hook: the caret in the box, the way a click puts it there. Not `focus()`: that name resolves to Item's
    /// `focus` property and the call is a TypeError.
    function takeCaret() {
        box.unpin()
        area.forceActiveFocus()
    }
    /// The caret leaves the box (Escape).
    function dropCaret() {
        area.focus = false
    }
    // Given back at once, before the pane's column runs under its edge. By assignment: a binding would ring with the
    // layout.
    onOwedChanged: {
        if (box.owed > 0)
            box.setBoxHeight(box.height - box.owed)
    }
    // A viewport that grows without scrolling leaves TextEdit drawing only the old height (it rebuilds its nodes only
    // when it moves): the text stops short inside the opened box. Nudging `contentY` and putting it back makes it draw
    // again. No number catches this: judge the grow verbs' PNGs by eye.
    onHeightChanged: repaintLater.restart()
    function repaint() {
        const flick = textView.contentItem
        const was = flick.contentY
        flick.contentY = was + 1
        flick.contentY = was
    }
    readonly property TurnLater repaintLater: TurnLater {
        id: repaintLater
        onTriggered: box.repaint()
    }

    // Takes whatever the summary left of the pane's fixed-height block (`MessageEditor`).
    Layout.fillWidth: true
    Layout.fillHeight: true
    Layout.minimumHeight: 0
    color: Theme.bgBase
    radius: Theme.radiusMd
    border.color: Theme.borderSubtle
    border.width: Theme.borderWidth

    // Declared first: under the view and the grip, it takes only the inset's presses neither took (`SweepBand`).
    SweepBand {
        anchors.fill: parent
        field: area
    }

    ScrollView {
        id: textView
        /// The text drawn on whole device pixels, as a list's rows are (`AppListView`): a short pane sizes the box by
        /// the window's height, and the scroll's ends with it. Set on the flickable the view makes for itself, which
        /// holds no `contentMove`, so `WindowPixels.drawnY` does not read it: nothing in the text is placed by the rule.
        readonly property Translate textLand: Translate {
            y: WindowPixels.land(textView.contentItem.contentItem)
        }
        anchors.fill: parent
        // All four sides, the bar's included — no gutter: a floating bar, the words run under the thumb and stop inside
        // the frame's line, `spaceXs` off it (user decision — ask before changing; デザイン規約 §余白).
        anchors.margins: Theme.spaceXs
        // Upright only; the sideways bar is refused by policy — `AsNeeded` takes presses at the foot, `null` logs a
        // `TypeError` (rules-refs/app-ui.md「`ScrollView` の要らない側のバー」, `tst_messageband`).
        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
        // A bar handed to a `ScrollView` gets no geometry, so the three numbers are written here and its flickable is
        // named (`AutoScrollBar.view`). Same block in `MessageEditor`.
        ScrollBar.vertical: AutoScrollBar {
            id: textBar
            view: textView.contentItem
            x: textView.width - width
            y: textView.topPadding
            // Short of the grip's ink while it is offered (`gripYield`).
            height: textView.availableHeight - (box.grips ? box.gripYield : 0)
            lengthAlong: textBar.height
            stepSend: send
            // Taking the bar — thumb, arrow or track (`held`) — is the reader taking the box over, as the wheel is;
            // left out, a thumb drag is pulled back to the top (`tst_scrollarrow`'s
            // `test_dragging_the_thumb_takes_a_pinned_box_over`; `MessageEditor.unpinSummary` alike).
            onHeldChanged: if (textBar.held) box.unpin()
        }
        // Reached once it exists. Not `interactive`: the flickable would answer the wheel as well as the handler and
        // move the text twice; `rollBy` is the only thing that moves it.
        Component.onCompleted: {
            contentItem.boundsBehavior = Flickable.StopAtBounds
            contentItem.interactive = false
            contentItem.contentItem.transform = [textView.textLand]
        }
        TextArea {
            id: area
            /// The placeholder stands: nothing typed, nothing being composed.
            readonly property bool placeholderShown: !area.length && !area.preeditText
                && (!area.activeFocus || area.horizontalAlignment !== Qt.AlignHCenter)
            wrapMode: TextArea.Wrap
            font.pixelSize: Theme.fontMd
            Keys.onEscapePressed: event => {
                box.escaped()
                event.accepted = true
            }
            // Lit only while being written: `textSecondary` is the step for "not what to read now" (規約 §テキスト), and
            // the letters being typed would look faint, a disabled box, as they land. A read-only caret is for
            // selecting (nothing typed goes in), so it stays dim.
            // The one formula for it. `readOnly` is part of it: a read-only `TextArea` takes the caret too, and off
            // `activeFocus` alone a box that takes no keys (`offers::message_edit`) would wear "writable".
            color: !area.readOnly && box.focused ? Theme.textPrimary : Theme.textSecondary
            background: null
            padding: 0
            // What a screen reader says the box wants: Qt takes it from `placeholderText`, left empty here.
            Accessible.description: box.placeholder
            // The style's own size formula (Fusion's TextArea.qml) with this box's placeholder in it while it stands: a
            // standing message that wraps grows the text as the style's placeholder did, and the view scrolls it. Not
            // once words are typed over it (`SummaryArea`, same reason): `wants` is the words' own height.
            implicitWidth: Math.max(contentWidth + leftPadding + rightPadding,
                                    implicitBackgroundWidth + leftInset + rightInset,
                                    area.placeholderShown ? hint.implicitWidth + leftPadding + rightPadding : 0)
            implicitHeight: Math.max(contentHeight + topPadding + bottomPadding,
                                     implicitBackgroundHeight + topInset + bottomInset,
                                     area.placeholderShown ? hint.implicitHeight + topPadding + bottomPadding : 0)
            onActiveFocusChanged: if (area.activeFocus) box.unpin()
            // The product's right-click menu, not the style's, and the menu key's (`FieldMenuSeat`).
            ContextMenu.menu: null
            ContextMenu.onRequested: menuSeat.offer()
            Keys.onMenuPressed: event => event.accepted = menuSeat.offer()
            // Laid out as the style's PlaceholderText is (Fusion's TextArea.qml), so the words stand where they stood.
            PlainTextLabel {
                id: hint
                x: area.leftPadding
                y: area.topPadding
                width: area.width - (area.leftPadding + area.rightPadding)
                height: area.height - (area.topPadding + area.bottomPadding)
                text: box.placeholder
                font: area.font
                color: area.placeholderTextColor
                horizontalAlignment: area.horizontalAlignment
                verticalAlignment: area.verticalAlignment
                visible: area.placeholderShown
                wrapMode: area.wrapMode
                // Wrapped, the hint fits a box of one line and more; clipped at its box, never cut with a typed `…`.
                clip: true
                renderType: area.renderType
            }
            FieldMenuSeat {
                id: menuSeat
                editor: area
            }
            // On the text, so it is offered the wheel before the flickable can keep it (`rollBy`).
            WheelHandler {
                acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                onWheel: event => box.rollBy(event.angleDelta.y)
            }
        }
    }
    // Declared after the ScrollView, or the bar's end takes the corner. The mark hangs off the square's lower-right, on
    // the text's own inset. While the bar stands, the down arrow's end reaches into the square (`gripYield`): the part
    // of the square the bar covers is the bar's, the rest the grip's. Not the whole square: the ▼'s lower half would be
    // the grip's. Not split along the mark's slant: the square's left and the triangle above the slant would fall to
    // the text.
    MouseArea {
        id: grip
        // A mask is the whole of the hit test: Qt asks it instead of the item's own rectangle, so it says the square
        // itself — a point outside it answered true takes presses from anywhere in the window, another list's arrows,
        // thumb and track included (the last press of `tst_scrollarrow`'s
        // `test_the_down_arrow_stands_over_the_grip_and_shares_its_square`).
        readonly property QtObject gripMask: QtObject {
            function contains(point: point): bool {
                if (point.x < 0 || point.y < 0 || point.x > grip.width || point.y > grip.height)
                    return false
                return !textBar.visible || !textBar.contains(grip.mapToItem(textBar, point))
            }
        }
        visible: box.grips
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        width: Theme.iconMd
        height: Theme.iconMd
        containmentMask: grip.gripMask
        hoverEnabled: true
        cursorShape: Qt.SizeVerCursor
        /// Where the pull started, in the pane's coordinates — the grip travels with the edge it moves.
        property real fromY: 0
        property real fromHeight: 0
        onPressed: mouse => {
            grip.fromY = mapToItem(box.parent, Qt.point(0, mouse.y)).y
            grip.fromHeight = box.boxHeight
            // The last drag's answer is not this one's (it would show the badge a frame early).
            box.askedPast = false
        }
        onPositionChanged: mouse => {
            box.gripPoint = grip.mapToItem(null, Qt.point(mouse.x, mouse.y))
            if (!grip.pressed)
                return
            box.pullTo(grip.fromHeight + mapToItem(box.parent, Qt.point(0, mouse.y)).y - grip.fromY)
        }
        // On the box's foot, which a short pane's height moves: landed on a whole device pixel (`WindowPixels.land`).
        NavIcon {
            id: gripMark
            readonly property Translate pixelMove: Translate {
                id: gripMarkMove
                y: WindowPixels.land(gripMark)
            }
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            transform: gripMarkMove
            kind: "grip"
            tint: grip.containsMouse || grip.pressed ? Theme.textSecondary : Theme.borderStrong
        }
    }
    // The middle button's hand, over the words — last, so a gesture under way also stands over the grip. Only while
    // the words have somewhere to go (the bar's answer); otherwise a middle press is the surface's. Where the middle
    // button pastes, the words keep the press (`MiddleAutoScroll.claimedAt`).
    MiddleAutoScroll {
        id: hand
        anchors.fill: textView
        visible: textBar.visible
        onDrifted: by => box.driftText(by.y)
    }
}
