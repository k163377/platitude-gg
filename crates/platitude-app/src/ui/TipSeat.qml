import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui
import platitude.ui.pixel
import platitude.ui.hover
import platitude.ui.input
import platitude.ui.words

/// The window's one tooltip and who it answers (規約 §hover のツールチップ). The targets ask through `TipAsk`; this
/// decides what the box does — one `HoverSeat`, as every hover card has — and where it stands:
///
/// * **The words can be taken away** — the content is a `CardText`.
/// * **The hand can get to them** — it opens beside the hand and flush against the target: a gap is a band the
///   pointer crosses while touching neither.
/// * **It waits** — a target asks and the rest counts; the hand walking into the box is a hold, not a leave; a
///   neighbour's ask takes the box down and counts its own rest (「隣の的へは箱を下ろしてから移る」). A cut name's whole
///   text waits too, though it unfolds what the cut hid (user decision — ask before changing: the band's state card
///   is the one at that line that opens at once, `BandStateGroup.asking`).
///
/// The box is a `ToolTip` of this seat's own, not Qt's attached one, so nothing here is inferred from the popup going
/// down: the seat knows why. A `ToolTip` all the same, since Qt lets a tooltip alone stand without blocking the
/// window's shortcuts (rules-refs/app-ui.md「hover のカードは窓の `Shortcut` を塞がない」). Qt's attached `ToolTip` is
/// not used anywhere: nothing would set its `policy` or `delay`. Ground and words are the seat's own (`background` /
/// `contentItem`), so no target re-dresses them. Fixed by `tst_tipseat.qml`.
///
/// **The machine passes green either way**: `path-tip` / `tip-copy` / `tip-sweep` read the box's own API
/// (`Tips.box` / `Tips.current`), so whether it was drawn is told only by looking at the overlay.png.
///
/// An Item: the box is a child, and a QtObject has nowhere to put one.
Item {
    id: seat

    /// The item every placement is measured in — the window's content.
    required property Item host
    /// Where the hand is, window-wide (`HandWatch`); silent while a popup covers the pointer.
    required property HandWatch hand

    /// The box itself, for the harness (`Tips.box`).
    readonly property alias box: box
    /// The ask the box is out on or waiting for, null for none.
    readonly property var current: machine.target
    readonly property bool shownNow: machine.shown
    /// The beat after a leave is still counting (automation reads it), and the machine's word for where it stands.
    /// The box stays out through the beat: a test waiting for it to be down asks `!box.visible && !seat.settling`
    /// (a box left beside a list stands over the next part and takes the next case's hand — `tst_bargrab.qml`).
    readonly property bool settling: machine.leaving
    readonly property string machineState: machine.state
    /// A place word in the box was pressed; `Main` hands the href to the page that owns it.
    signal linkAsked(string href)

    /// Hover stand-in for runs with no pointer: where the hand is on the target, as a share of its width (0 = left
    /// edge, 1 = right). Negative — the ordinary case — means no stand-in. Read for the seat alone (`readAnchor`);
    /// what holds the box is the same seat in a run too — offscreen hands the window-wide `HoverHandler` a hand at the
    /// origin, so `hovered` cannot tell. A pointer's walk cannot be injected: it is verified by throwaway
    /// qmltestrunner scenes.
    property real handAcross: -1

    /// The pointer is on the box's ground or its words — two handlers, since background and content are siblings
    /// (rules-refs/app-ui.md「hover で開くものの 5 つの罠」(2)).
    property bool groundPointed: false
    property bool wordPointed: false
    readonly property bool pointed: seat.groundPointed || seat.wordPointed

    /// Where the box was opened beside, in `host` coordinates. Frozen when it comes out: a seat that followed the
    /// pointer would slide from under the hand walking into it. Its x is read once `anchorKnown`; its y only by a box
    /// beside its target (`current.beside`), and only once `anchorDown` — a run's stand-in has no height, so those
    /// runs seat the box at the target's top.
    property point anchor: Qt.point(0, 0)
    property bool anchorKnown: false
    property bool anchorDown: false

    // ---- what the targets ask ----------------------------------------------------------------------------------
    /// A target's ask rose. A refusal of what is typed standing — out or waiting — turns a hover's ask away: one box,
    /// left with the refusal until the typing changes it. The refusal itself waits the rest as any tip does
    /// (`point(a, false)`). Fixed by `tst_tipseat.qml` (the typed cases) and `tst_bargrab.qml`'s `test_f`.
    function ask(a) {
        if (machine.target !== null && machine.target !== a && machine.target.typed)
            return
        machine.point(a, false)
    }
    /// A target's ask fell: a hover's starts the beat (the hand may be walking into the box); a refusal's ends the
    /// box for good — the typing changed (「拒否が解けて下りた補足は出し直さない」).
    function unask(a) {
        if (machine.targetKey === a.key && a.typed) {
            machine.takeDown("typing", false)
            return
        }
        machine.unpoint(a.key)
    }
    /// The target took its ask back for a reason of its own: down now, no beat, no put-back — and no latch, since
    /// the target will ask afresh when its reason is gone.
    function drop(a) {
        if (machine.targetKey === a.key)
            machine.takeDown("withheld", false)
        else
            machine.unpoint(a.key)
    }
    /// A target answered a click in the box's words (`TipAsk.answer`): out now, as a press opens what its trigger owns
    /// (`HoverSeat.press`). A refusal of what is typed standing keeps the box, as against any ask.
    function answer(a) {
        if (machine.target !== null && machine.target !== a && machine.target.typed)
            return
        machine.press(a)
    }
    /// The target is going (a delegate destroyed): as `drop`.
    function forget(a) {
        seat.drop(a)
    }
    /// The rows the target moves with moved under the hand (`TipAsk.hand`): the box out on it, or its rest, goes now —
    /// no beat, no latch (`HoverSeat.displace`). A target still asking is asked again from where it stands now, with
    /// its rest: one under a hand the rows moved under has already let go (`TipAsk.live`), so what keeps asking is a
    /// target the hand is not on — a stand-in a run wrote, a hand the surface cannot hear. Another target's box, or an
    /// ask kept for one behind a menu, is not this target's to touch.
    ///
    /// **A read that moved the rows leaves the box the hand is in where it stands** (`HandWatch.disturbed`; デザイン規約
    /// §hover のツールチップ「外乱では閉じない」): its target moved, so the box comes off it and stays put in the window
    /// (`park`) — following the row, it would slide from under the hand reading it.
    function slid(a) {
        if (machine.target !== a)
            return
        if (a.hand !== null && a.hand.disturbed && seat.pointed && machine.shown) {
            seat.park()
            return
        }
        machine.displace("slid")
    }
    /// The box stands where the hand found it, off its target, until it goes; the next coming out seats it afresh
    /// (`freeze`). Not where it stands now: a box rides its target's place, and has moved with the rows by the time
    /// they say so.
    function park() {
        box.parent = seat.host
        box.x = seat.readAt.x
        box.y = seat.readAt.y
    }
    /// Where the box stood in `host` as the hand came into it.
    property point readAt: Qt.point(0, 0)
    /// The box parked off a row a read pushed past its view's cache (`Tips.dropIn`) says what it said, held by the
    /// seat's own ask (`heldAsk`): the view goes on to use the row's delegate for another row, or lets it go, and the
    /// box stays with the hand all the same. Qt hands out the oldest pooled delegate, not the one that was this row's
    /// (`QQmlReusableDelegateModelItemsPool::takeItem`), and a view that moves or resizes destroys its pool
    /// (`QQuickListView::geometryChange` → `drainReusableItemsPool(0)`). The ask moves with the rows' hand, so their
    /// moves still reach the box (`slid`).
    function detach() {
        const ask = machine.target
        seat.park()
        if (ask === null || ask === heldAsk)
            return
        heldAsk.words = ask.said
        heldAsk.marks = ask.marksNow
        heldAsk.markWord = ask.markWordNow
        heldAsk.markKind = ask.markKindNow
        heldAsk.place = ask.place
        heldAsk.href = ask.href
        heldAsk.rowSide = ask.rowSide
        heldAsk.beside = ask.beside
        heldAsk.under = ask.under
        heldAsk.hand = ask.hand
        machine.retarget(heldAsk)
    }
    /// …and the row standing again (`HandWatch.rowBack`): its ask saying the same words takes the box back on, as the
    /// target it came off — the box follows its words again, and the hand walking back onto the row is on its target.
    function takeBack(ask, row) {
        if (machine.target === heldAsk && ask !== heldAsk && ask.said === heldAsk.words
                && Tips.within(ask.target, row)) {
            // An ask made with the row stood again has not risen, so it knows no seat of its own yet.
            ask.seat = seat
            machine.retarget(ask)
        }
    }
    readonly property TipAsk heldAsk: TipAsk {
        id: heldAsk
        target: seat
    }

    readonly property HoverSeat machine: HoverSeat {
        id: machine
        card: box
        // The window's hand: a box the reader dismissed — or a menu took down — comes back only once the hand has
        // moved (the rest is the judgement, as on every seat that rests).
        hand: seat.hand
        restMs: Metrics.tipDelayMs
        graceMs: Metrics.hoverKeepMs
        // What hover did not open is not a held bar's or a press's to close, nor to keep from coming out.
        ignoresGrab: machine.target !== null && machine.target.typed
        grabExempt: ask => ask.typed
        // Behind a menu standing in the window nothing comes out, and what is out goes the moment it stands (デザイン規約
        // §メニュー「メニューが立っている間、その裏の hover は引っ込む」) — but for a menu's own rows, which are not behind
        // it, and a refusal of what is typed, which no hover opened.
        blockedBy: OutsidePress.standsOver(seat.host) ? "menu" : ""
        exempt: ask => ask.typed || OutsidePress.holds(ask.target)
        onOpenAsked: target => {
            box.parent = target.target
            seat.freeze()
            box.open()
        }
    }
    // The hand reached the box: a hold; letting go starts the beat.
    onPointedChanged: {
        if (seat.pointed && box.background !== null)
            seat.readAt = box.background.mapToItem(seat.host, Qt.point(0, 0))
        machine.hold("inside", seat.pointed)
        seat.cover()
    }
    /// The hand in the box is over the rows its target moves with, though they do not hear it — as the hand in a card
    /// is (`HoverSeat.covering`): the rows moving meanwhile hold it from the first place heard once the box is gone,
    /// so the row the box's going leaves under it does not ask (`TipAsk.hand`).
    property HandWatch covering: null
    function cover() {
        if (seat.covering !== null) {
            seat.covering.uncovered()
            seat.covering = null
        }
        const ask = machine.target
        if (seat.pointed && machine.shown && ask !== null && ask.hand !== null) {
            ask.hand.covered++
            seat.covering = ask.hand
        }
    }
    // A refusal of what is typed stands wherever the hand goes.
    readonly property bool typedStanding: machine.target !== null && machine.target.typed
    onTypedStandingChanged: machine.hold("typed", seat.typedStanding)

    Component.onCompleted: Tips.enter(seat)
    Component.onDestruction: Tips.leave(seat)

    // ---- where the box stands ----------------------------------------------------------------------------------
    /// The side, over or under its target, the box stood on when its words last changed while it was out: -1 over, 1
    /// under, 0 for none since it came out. Out, its words are swapped in place (デザイン規約 §hover のツールチップ「出て
    /// いる tip は出たまま字だけ入れ替わり」) — weighed afresh, a box whose words got shorter would jump over its target
    /// to the side they now fit (a confirmed control's dropped presses: `TipAsk.lead` going).
    property int keptSide: 0
    /// The words the box says: its target's (`TipAsk.said`), taken in as they change rather than bound, so the side the
    /// box stands on is read before the new words resize it — bound, the box has moved before anything hears them.
    /// Taken at once all the same: a change while the rest counts or while the box is out reaches the box, so a click
    /// before the tip comes out and a click on a tip already out both show the answer now (`HashPlate`'s `Copied!`, a
    /// reason that arrives late).
    property string shownWords: ""
    readonly property Connections wordsWatch: Connections {
        target: machine.target
        function onSaidChanged() {
            if (box.visible)
                seat.keptSide = box.y < 0 ? -1 : 1
            seat.shownWords = machine.target.said
        }
    }
    onCurrentChanged: {
        seat.keptSide = 0
        seat.shownWords = machine.target !== null ? machine.target.said : ""
    }
    /// Binds the seat, again at every coming out (`freeze`). Bindings: a popup is not its final size in the frame it
    /// gets its words, and assigned, a box above its target would come out one box too low
    /// (rules-refs/app-ui.md「出す前に採寸する」). Again: where the target stands is a call (`targetAt`) they do not
    /// follow, so a target moved while its box was down, under a hand back on the column it rested on, would come
    /// out where the target stood when they last ran (`tst_tipseat.qml`, the moved target).
    function seatBox() {
        box.x = Qt.binding(seat.seatX)
        box.y = Qt.binding(seat.seatY)
    }
    /// The target's top-left in `host` coordinates. A method, so nothing binds to it — the seat moves with the sizes
    /// and the anchor, and is read against the target's place again each time a box comes out.
    function targetAt() {
        const at = box.parent
        return at !== null ? at.mapToItem(seat.host, Qt.point(0, 0)) : Qt.point(0, 0)
    }
    /// Beside the hand (the target's middle when there is none), inside the window. A box at least as wide as its
    /// target sits on the target's left edge instead, so neighbouring tabs' boxes do not open at the same x
    /// (規約 §hover のツールチップ). A row among rows stands it beside the row instead (`rowSeatX`).
    function seatX() {
        const at = box.parent
        const ask = machine.target
        if (at === null || ask === null)
            return 0
        const p = seat.targetAt()
        // Beside it: flush against its right edge, pulled back inside the window.
        if (ask.beside) {
            const beside = p.x + at.width
            const last = seat.host.width - box.implicitWidth - Theme.spaceXs
            return Math.max(Theme.spaceXs, Math.min(beside, last)) - p.x
        }
        if (ask.rowSide !== "")
            return seat.rowSeatX(box.width, at, p, ask.rowSide) - p.x
        const edge = Theme.spaceXs
        const room = seat.host.width - box.implicitWidth - edge
        // A field's refusal starts where the field does, whatever its length.
        if (ask.typed)
            return Math.max(edge, Math.min(p.x, room)) - p.x
        const mid = seat.anchorKnown ? seat.anchor.x : p.x + at.width / 2
        const want = box.implicitWidth >= at.width ? p.x : mid - box.implicitWidth / 2
        return Math.max(edge, Math.min(want, room)) - p.x
    }
    /// A row's box, in `host` x: flush against the row's named side, else its other side — out of the list, so the rows
    /// above and below stay readable (規約 §hover のツールチップ「行の的は、行の横に立つ」). When neither outside holds the
    /// box, it stands on the row itself beside the hand, a step off it: the pointer stays on the row under the step,
    /// and the box is not under the pointer.
    function rowSeatX(width, at, p, side) {
        const edge = Theme.spaceXs
        const last = seat.host.width - width - edge
        const firstLeft = side === "left"
        const leftSeat = p.x - width
        const rightSeat = p.x + at.width
        if (leftSeat >= edge && (firstLeft || rightSeat > last))
            return leftSeat
        if (rightSeat <= last)
            return rightSeat
        const hand = seat.anchorKnown ? seat.anchor.x : p.x + at.width / 2
        const handLeft = hand - edge - width
        const handRight = hand + edge
        const goesLeft = firstLeft ? handLeft >= edge : handRight > last
        return Math.max(edge, Math.min(goesLeft ? handLeft : handRight, last))
    }
    /// Flush against the target: above while there is room, else below — below first for a target that asks for it
    /// (`TipAsk.under`), and on the side it stood on while its words change ([`keptSide`]). When neither fits (a
    /// wrapped name in a short window), the roomier side — "below" alone would hang out of the window with `margins`
    /// off.
    function seatY() {
        const at = box.parent
        const ask = machine.target
        if (at === null || ask === null)
            return 0
        const p = seat.targetAt()
        // Beside it: level with the hand (`HandWatch.at`, frozen as it opens), not the target's top — the asker is not
        // always the target: an open row of the left panel asks from its own name's line, and the box hugs the lines
        // under it (`NavRowFacts`). Seated at the target's top, the box stands a row below the hand, and a straight
        // sideways move misses both target and box. Runs keep the top: their stand-in holds only a share of the width
        // (`handAcross`), so a headless picture does not show the hand's seat (`tst_tipseat.qml`'s beside cases do).
        // Held above the foot, a box hangs as the foot does (`WindowPixels.hungFoot`).
        const foot = WindowPixels.hungFoot(seat.host)
        if (ask.beside) {
            const last = foot - box.implicitHeight - Theme.spaceXs
            const want = seat.anchorDown ? seat.anchor.y - box.implicitHeight / 2 : p.y
            return Math.max(Theme.spaceXs, Math.min(want, last)) - p.y
        }
        // A row's box: on the row's own band, centred on it — the rows either side keep all but the box's overhang.
        if (ask.rowSide !== "") {
            const last = foot - box.implicitHeight - Theme.spaceXs
            const want = p.y + (at.height - box.implicitHeight) / 2
            return Math.max(Theme.spaceXs, Math.min(want, last)) - p.y
        }
        const above = p.y
        const below = seat.host.height - (p.y + at.height)
        if (seat.keptSide < 0 && box.implicitHeight <= above)
            return -box.implicitHeight
        if (seat.keptSide > 0 && box.implicitHeight <= below)
            return at.height
        if (ask.under)
            return box.implicitHeight <= below || below >= above ? at.height : -box.implicitHeight
        return box.implicitHeight <= above || above >= below ? -box.implicitHeight : at.height
    }
    /// Reads the hand's seat off for a box coming out now, and again a turn later, before anything is drawn: the
    /// target's hover and the window's `HandWatch` are separate items in one delivery, in no set order, so read once
    /// the first box can find no hand yet and land on the target's middle.
    function freeze() {
        seat.keptSide = 0
        seat.readAnchor()
        seat.seatBox()
        anchorLater.restart()
    }
    function settleAnchor() {
        if (box.visible)
            seat.readAnchor()
    }
    readonly property TurnLater anchorLater: TurnLater {
        id: anchorLater
        onTriggered: seat.settleAnchor()
    }
    function readAnchor() {
        const ask = machine.target
        // A field's refusal: the hand may be anywhere in the window.
        if (ask === null || ask.typed) {
            seat.anchorKnown = false
            seat.anchorDown = false
            return
        }
        if (seat.handAcross >= 0) {
            seat.anchorKnown = true
            seat.anchorDown = false
            const top = seat.targetAt()
            seat.anchor = Qt.point(top.x + ask.target.width * seat.handAcross, top.y)
            return
        }
        seat.anchorKnown = seat.hand.known
        seat.anchorDown = seat.anchorKnown
        if (seat.anchorKnown)
            seat.anchor = seat.host.mapFromItem(null, seat.hand.at)
    }

    // ---- the box ------------------------------------------------------------------------------------------------
    ToolTip {
        id: box
        // The seat counts the rest and the beat itself.
        delay: 0
        timeout: -1
        padding: Theme.spaceSm
        // As wide as its words, up to the window between its edges (`seatX`): names are carried in full and wrap rather
        // than cut. The words take the box's width (`resizeContent`) and hold none of their own. A box wider than the
        // window is cut to it by the popup on every layout of its words, and a width of the words' own is a second
        // writer: either loops the words' width.
        implicitWidth: Math.min(Math.max(implicitBackgroundWidth + leftInset + rightInset,
                                         implicitContentWidth + leftPadding + rightPadding),
                                seat.host.width - 2 * Theme.spaceXs)
        // The seat clamps itself: `Popup`'s push-back knows nothing of the target and leaves the hand behind.
        margins: -1
        // The style's policy reads a press on the box — a selection starting — as a press outside the target.
        closePolicy: Popup.CloseOnEscape
        text: seat.shownWords
        // The same card as `EolHoverCard` / `CommitHoverCard` (`RefListPopup` alone takes `radiusSm` and no padding of
        // its own), and flat as they are: no card in the app casts a shadow.
        background: Rectangle {
            /// The sweep hand, named so a run can reach it at `box.background.pad`.
            property alias pad: tipPad
            color: Theme.bgElevated
            radius: Theme.radiusMd
            border.color: Theme.borderDefault
            border.width: Theme.borderWidth
            HoverHandler {
                id: groundHover
                onHoveredChanged: seat.groundPointed = groundHover.hovered
            }
            // Every press on the box, its words' included, as on a card's face (`AppCardFace`): the window's watcher
            // never hears a press inside a popup (`Hand.acted`).
            PointHandler {
                acceptedButtons: Qt.AllButtons
                onActiveChanged: if (active) Hand.acted()
            }
            // Under the words, so it gets only the presses they did not take (規約 §hover のツールチップ).
            SweepPad {
                id: tipPad
                anchors.fill: parent
                content: box.contentItem
            }
        }
        contentItem: CardText {
            id: tipWords
            text: box.text
            readonly property var ask: machine.target
            readonly property string markWord: tipWords.ask !== null ? tipWords.ask.markWordNow : ""
            /// Where the one name stands: a tip names it last, after its conclusion, or first, as what it is about
            /// (`Words.tipNameSeat`) — unless the ask seats its names itself (`TipAsk.marksNow`).
            readonly property int markAt: Words.tipNameSeat(box.text, tipWords.markWord)
            // Each a sign on its name (デザイン規約 §アイコンの席 の修飾), in a room the field opens; the sentence's own
            // space before the word stays the gap.
            marks: tipWords.ask === null ? []
                 : tipWords.ask.marksNow.length > 0 ? tipWords.ask.marksNow
                 : tipWords.markAt >= 0
                 ? [[tipWords.markAt, tipWords.ask.markKindNow, undefined, tipWords.markWord.length]]
                 : []
            // The field draws the place and its pointer step (`CardText.placeTint`).
            place: tipWords.ask !== null ? tipWords.ask.place : ""
            placeHref: tipWords.ask !== null ? tipWords.ask.href : ""
            onLinkAsked: href => seat.linkAsked(href)
            pixelSize: Theme.fontMd
            color: Theme.textPrimary
            onPointedChanged: seat.wordPointed = pointed
        }
    }
}
