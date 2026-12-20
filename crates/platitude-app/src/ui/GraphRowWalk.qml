pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui
import platitude.ui.input

// The graph's selection and where the view stands to show it: the arrow keys (規約 §矢印で履歴を辿る), the page's
// jumps, and keeping the reader's place across a background rebuild. Draws nothing.
Item {
    id: walk

    required property var view
    required property var graphModel
    /// The current branch's stand-in (`GraphHeadPin`): the band it covers at the top edge, and whether it stands there
    /// at a given place of the view. Null for none.
    property var standIn: null
    /// A question is standing over a row.
    required property bool asking
    /// A step came to rest on a row: read it. The row travels with the id, since a worktree's uncommitted row names
    /// no commit (`RepoPage.openWipFor`).
    signal activated(string oidHex, int atRow)

    /// Moves the selection one row (`delta` = ∓1) and brings it into view; answers whether it moved. Keys and runs
    /// both come here. `held` = the key was already down (`KeyEvent.isAutoRepeat`), which only changes when the row
    /// is read (`noteStep`).
    ///
    /// Refused while the pane is off screen (verbs call this directly, past the keys), a question stands (it moves only
    /// once answered, 規約 §可否・警告の出し場所), or a name box is open (a half-typed name is not left behind) — a
    /// single-line box does not consume Up / Down (Left / Right it does), so they reach the list
    /// through the delegate. `namingOid` is asked by name: focus cannot tell, the list being a focus scope whose
    /// `activeFocus` stays true while a child holds it. Not refused for a message being written in the details pane:
    /// an arrow is a click, and leaving goes without asking about the draft (`DetailsPane.syncMessage`).
    function stepRow(delta, held) {
        if (!walk.visible || walk.asking
                || walk.view.namingOid !== "" || walk.view.count === 0)
            return false
        const from = walk.view.currentIndex
        // While the discard log's entry is on the graph the steps keep to its span, as the view does
        // (`GraphList.clampY`): a row past it could be selected and never shown.
        const spanned = walk.graphModel.provisionalOn && walk.graphModel.provisionalFirst >= 0
        const lowest = spanned ? walk.graphModel.provisionalFirst : 0
        const highest = spanned ? walk.graphModel.provisionalLast : walk.view.count - 1
        const row = from < 0 ? lowest : Math.max(lowest, Math.min(from + delta, highest))
        if (row === from)
            return false
        // Asked before the move: a selection that was out of sight is nobody's place, so that one is centered instead.
        const near = walk.view.rowOnScreen(from)
        walk.view.currentIndex = row
        walk.stepKey = walk.graphModel.keyAt(row)
        walk.stepAt = row
        walk.revealStep(row, near)
        walk.noteStep(held)
        return true
    }
    /// Brings a stepped-onto row into view: `near` moves as little as will do, anything else centers. Row positions
    /// are computed, since `itemAtIndex` answers null for rows the view has not built. A move in flight lands first
    /// (`GraphList.landSend`): `near` was weighed where it lands.
    function revealStep(row, near) {
        walk.view.landSend()
        if (!near) {
            walk.view.positionViewAtIndex(row, ListView.Center)
            return
        }
        // The first row's highlight covers the top margin, so stepping onto it goes all the way to the top.
        const top = walk.view.originY + row * Theme.graphRowHeight
                    - (row === 0 ? walk.view.topMargin : 0)
        const bottom = walk.view.originY + (row + 1) * Theme.graphRowHeight
        if (top < walk.view.contentY)
            walk.view.contentY = walk.view.clampY(top)
        else if (bottom > walk.view.contentY + walk.view.height)
            walk.view.contentY = walk.view.clampY(bottom - walk.view.height)
    }
    /// Whether any of `row` is on screen, where a move in flight lands (`GraphList.landingY`).
    function rowShows(row) {
        const top = walk.view.originY + row * Theme.graphRowHeight
        const y = walk.view.landingY
        return top + Theme.graphRowHeight > y && top < y + walk.view.height
    }
    /// The menu key on the history (デザイン規約 §メニュー のキーボード): the current row's own right-click
    /// (`GraphRowDelegate.askMenu` — inside a choice of two the pair's menu, elsewhere the choice drawn in to that row
    /// and its menu, none on the worktree's row),
    /// standing under the row's left end. The row comes on screen first as a step lands on it: as little as will do,
    /// into the middle from out of sight. Only while the list holds the keyboard — the window hands Shift+F10 to the
    /// nearest surface up from whatever does (`KeyMenu.answer`). Says whether a row was asked.
    function menuFromKeys() {
        const row = walk.view.currentIndex
        if (!walk.visible || !walk.view.activeFocus || row < 0 || row >= walk.view.count)
            return false
        walk.revealStep(row, walk.rowShows(row))
        // The rows a move brought on are built at the next polish; the menu needs this one now.
        walk.view.forceLayout()
        const item = walk.view.itemAtIndex(row)
        // This worktree's own uncommitted row has no menu; another worktree's has (`GraphRowDelegate.askMenu`).
        if (!item || item.isWip && !item.carried || item.menuShut())
            return false
        KeyMenu.ask(item.mapToItem(null, Qt.point(0, Theme.graphRowHeight)), () => item.askMenu())
        return true
    }
    /// For the runs: how the last step left `row` in the viewport, given `wasY` from before it — `in` (the view never
    /// moved), `edge` (flush against top or bottom), `center`, or `adrift` (規約 §矢印で履歴を辿る).
    function stepLanding(row, wasY) {
        if (Math.abs(walk.view.contentY - wasY) < 1)
            return "in"
        const top = walk.view.originY + row * Theme.graphRowHeight
        const bottom = top + Theme.graphRowHeight
        const viewBottom = walk.view.contentY + walk.view.height
        if (Math.abs(top - walk.view.contentY) < 1 || Math.abs(bottom - viewBottom) < 1)
            return "edge"
        if (Math.abs((top + bottom) / 2 - (walk.view.contentY + viewBottom) / 2) < Theme.graphRowHeight)
            return "center"
        return "adrift"
    }

    /// Books the reading of the row stepped onto. A press is read at once (it must answer inside the interaction
    /// budget), and presses closer together than the settle are read once they stop. A held arrow is read twice —
    /// where it set off and where it stopped (`keyUp`) — rather than running a selection's git processes at the repeat
    /// rate. The repeat says so itself (`held`), and the key coming up says where it stopped: no wait stands in for
    /// either, since how soon and how fast a key repeats is the person's setting. Closer together is as the presses are
    /// dealt, not as the hand made them (`InputTimes`): a frozen window deals presses made a settle or more apart
    /// together, and reading each as made would send the rows passed over their git reads at once — dealt together they
    /// are one run, read at its first press and where it stopped. Every row read is still the one the keys stood on.
    function noteStep(held) {
        if (held) {
            walk.keyHeld = true
            walk.stepPending = true
            stepTimer.stop()
            return
        }
        if (stepTimer.running) {
            walk.stepPending = true
            stepTimer.restart()
            return
        }
        walk.stepPending = false
        walk.landStep()
        stepTimer.restart()
    }
    /// The arrow is down and repeating: nothing is read until it comes up.
    property bool keyHeld: false
    /// The row the arrows last stood on, by its key (`GraphModel.keyAt`) and its number — followed by a reread while it
    /// is not read yet (`stepPending`, `keepStep`).
    property var stepKey: undefined
    property int stepAt: -1
    /// Keeps the current row on the row the arrows stand on while it is not read yet, through a reread that rewrote the
    /// rows — the highlight runs ahead of the reading (規約 §矢印で履歴を辿る), and a reread is no reader's move. Only
    /// while the current row is still the step's: a click since put it elsewhere. Answers whether it kept it.
    function keepStep() {
        if (!walk.stepPending || walk.stepKey === undefined || walk.view.currentIndex !== walk.stepAt)
            return false
        const now = walk.graphModel.rowOfKey(walk.stepKey)
        if (now < 0)
            return false
        walk.stepAt = now
        walk.view.currentIndex = now
        return true
    }
    /// Puts the current row back after a reread rewrote the rows: on the step not read yet (`keepStep`), else on `row`,
    /// the one the page stands on (`RepoPage.placeRead`).
    function placeAfterPass(row) {
        if (!walk.keepStep())
            walk.view.currentIndex = row
    }
    /// The arrow came up (its own release, not a repeat's), or the keyboard went elsewhere while it was down: a held
    /// run is read where it stopped. Presses after it are weighed against the settle as after any read.
    function keyUp() {
        if (!walk.keyHeld)
            return
        walk.keyHeld = false
        if (walk.stepPending) {
            walk.stepPending = false
            walk.landStep()
        }
        stepTimer.restart()
    }
    property Connections keyWatch: Connections {
        target: walk.view
        function onActiveFocusChanged() {
            if (!walk.view.activeFocus)
                walk.keyUp()
        }
    }
    /// A step went by unread; without it the settle behind a single press would read the row twice. While it stands
    /// the highlight is the current row's, not the choice's (`GraphList.stepsUnread`): the choice moves only when a row
    /// is read, and a held key's highlight runs ahead of that (規約 §矢印で履歴を辿る).
    property bool stepPending: false
    /// The row is read, and its node comes into the lane column (`revealNode`) with the read, not with each step: the
    /// highlight runs, the lanes do not swing at the repeat rate under it, and where the run stops they dash once.
    function landStep() {
        // Read the row as it stands now: a background rebuild during the settle rewrites rows in place.
        const row = walk.view.currentIndex
        walk.revealNode(row)
        // Whether a row stands there is the key's to say: a row of uncommitted work lands too, its id empty.
        if (walk.graphModel.keyAt(row) !== undefined)
            walk.activated(walk.graphModel.oidAt(row), row)
    }
    /// Sends the lanes to `row`'s node as a click on it does (`GraphColumnMetrics.revealLane`): where the arrows read
    /// a row (`landStep`) and where a jump lands (`jumpToRow`, `revealRow`). The menu key's comes with the row's own
    /// right-click (`GraphRowDelegate.askMenu`). The lane is the model's, since the row may not be built yet.
    function revealNode(row) {
        walk.view.columns.revealLane(walk.graphModel.laneAt(row))
    }
    /// Automation: a step is still waiting to be read — behind the settle, or behind a key still held.
    readonly property bool settling: stepTimer.running || walk.keyHeld
    /// A centering or a row brought into view is still owed to the view (the waits below, `FrameLater`);
    /// `PageSettled` waits on it (`placing`). A reread's own send is placed in the turn it lands and owes nothing.
    /// A new delay that writes the view's `contentY` joins this property, or a run completes before the view moves.
    readonly property bool placing: anchorWait.running || showWait.running
    Timer {
        id: stepTimer
        interval: Metrics.keyStepSettleMs
        onTriggered: {
            if (!walk.stepPending)
                return
            // Read before the highlight goes back to the choice: the read moves the choice onto the current row, so
            // the highlight stays where it ran to.
            walk.landStep()
            walk.stepPending = false
        }
    }
    /// A jump: the row selected, dashed to the middle (`GraphList.dashToRow`), and its node brought on (`revealNode`).
    function jumpToRow(row) {
        walk.view.currentIndex = row
        walk.view.dashToRow(row)
        walk.revealNode(row)
    }
    /// Re-centers on the current row once the next polish has run: a model reset zeroes contentY in the polish after
    /// our handlers.
    function anchorSoon() {
        anchorWait.restart()
    }
    /// Keeps the viewport over the rows it was reading after `rows` commits arrived above them — a rebuild rewrites
    /// rows in place, so the view would show other commits — in the same turn as the rebuild, so no frame shows them.
    /// At the top it stays pinned to the newest, but for a hand over the rows: a reread is no reader's doing, and what
    /// the hand is on stays where it is (デザイン規約 §hover のツールチップ「外乱では閉じない」). What the view cannot
    /// take back — a history too short to scroll that far — moves under the hand as the reread's
    /// (`HandWatch.rowsMoved`). The rebuild's layout is forced here, kept or not: clamped against the content height
    /// before it, the correction would be swallowed, and the rows it moves — a row built at the end lands too — are
    /// weighed in this turn, taken back with the view (`keepingRows`) or moved as the reread's (`rereading`), not at
    /// the next frame as a reader's move. The rows came in under a move in flight too, so it lands first
    /// (`GraphList.landSend`) and the rows are kept from where it was going.
    function shiftRows(rows) {
        const hand = walk.view.rowsHand
        if (rows !== 0)
            walk.view.landSend()
        const keep = rows !== 0 && (walk.view.contentY > walk.view.originY - walk.view.topMargin || hand.present)
        walk.view.keepingRows = keep
        walk.view.rereading = !keep
        walk.view.forceLayout()
        walk.view.rereading = false
        if (!keep) {
            walk.view.keepingRows = false
            return
        }
        const from = walk.view.contentY
        const full = rows * Theme.graphRowHeight
        walk.view.contentY = walk.view.clampY(from + walk.keptRows(rows, from) * Theme.graphRowHeight)
        walk.view.keepingRows = false
        if (Math.abs(walk.view.contentY - from - full) >= 1)
            hand.rowsMoved(true)
    }
    /// How many of the `rows` written in above the view takes back: all of them, but where the current branch's
    /// stand-in stands at the top edge then over the row the hand is over — the hand's row comes down just as far as
    /// clears its band (`GraphHeadPin.topBand`), the view giving back the rows the band would cover and going back up
    /// for the rest: a few commits on the branch move the rows down as they came
    /// (デザイン規約 §hover のツールチップ「外乱では閉じない」). Never into the band under the stand-in (user decision —
    /// ask before changing; `GraphHeadPin`): as many commits as the band holds (three) come in with
    /// nothing taken back and the rows lowered by as many — the card opens under its row, so the lowered row still
    /// reads at the card's edge; more, and the hand's row stops just under the band, the rest hidden above.
    /// A hand's row the band covered before the reread stays where it is (`handUnderBand`).
    function keptRows(rows, from) {
        const pin = walk.standIn
        if (pin === null || walk.handKey === undefined || !walk.view.rowsHand.present || walk.handUnderBand)
            return rows
        const row = walk.graphModel.rowOfKey(walk.handKey)
        if (row < 0)
            return rows
        let kept = rows
        for (;;) {
            const to = from + kept * Theme.graphRowHeight
            if (!pin.aboveAt(to) || walk.view.originY + row * Theme.graphRowHeight - to >= pin.topBand)
                return kept
            kept--
        }
    }
    /// The row the hand is over, by its key (`GraphModel.keyAt` — a commit, or whose uncommitted work), and its number
    /// — where it was last heard over the rows, kept while the hand is in a card hung off them, found again after every
    /// pass (`noteHand`) — by which a reread is weighed (`handShift`). Undefined with no row under the hand.
    property var handKey: undefined
    property int handRow: -1
    /// …and whether the current branch's stand-in covered that row then (`keptRows`).
    property bool handUnderBand: false
    /// Notes the row under the hand; for a hand the rows do not hear now (in a card, under a menu), where the row it
    /// was last over stands now.
    function noteHand() {
        const hand = walk.view.rowsHand
        if (hand.known) {
            const p = walk.view.contentItem.mapFromItem(null, hand.at)
            walk.handRow = walk.view.indexAt(p.x, p.y)
            walk.handKey = walk.handRow >= 0 ? walk.graphModel.keyAt(walk.handRow) : undefined
        } else {
            walk.handRow = walk.handKey === undefined ? -1 : walk.graphModel.rowOfKey(walk.handKey)
            if (walk.handRow < 0)
                walk.handKey = undefined
        }
        const pin = walk.standIn
        walk.handUnderBand = pin !== null && walk.handRow >= 0 && pin.aboveAt(walk.view.contentY)
            && walk.view.originY + walk.handRow * Theme.graphRowHeight - walk.view.contentY < pin.topBand
    }
    /// How far a reread moved the row the hand is over (デザイン規約 §hover のツールチップ「外乱では閉じない」), or
    /// `undefined` for no answer: no hand over the rows, the row it was over gone. Every kind of row is followed alike
    /// — a commit, this window's uncommitted row (which stays at the top), another worktree's (which stands above the
    /// commit that worktree is on, wherever new commits put it).
    function handShift() {
        if (!walk.view.rowsHand.present || walk.handKey === undefined)
            return undefined
        const now = walk.graphModel.rowOfKey(walk.handKey)
        return now < 0 ? undefined : now - walk.handRow
    }
    /// How far a reread moved the rows on screen, for a hand off them: the first commit row on screen it left, by how
    /// far it moved (`GraphModel.rowNowOf`, off the rows as they stood before it) — rows written in or taken out above
    /// it do not move the view, those under it close up or open below it (デザイン規約 §hover のツールチップ「外乱
    /// では閉じない」). Weighed where a move in flight lands (`landingY`), as `shiftRows` keeps the rows from there. Not
    /// by a worktree's row, which moves with its worktree, not with the rows around it. At the top the newest row stays
    /// there all the same (`shiftRows`). 0 where it left none of them.
    function screenShift() {
        const view = walk.view
        const first = Math.max(0, Math.floor((view.landingY - view.originY) / Theme.graphRowHeight))
        const last = Math.ceil((view.landingY + view.height - view.originY) / Theme.graphRowHeight)
        for (let row = first; row < last; row++) {
            const now = walk.graphModel.rowNowOf(row)
            if (now >= 0)
                return now - row
        }
        return 0
    }
    /// How far a reread moved the rows under the reader, as `shiftRows` takes it back: the hand's row while a hand is
    /// over them (`handShift`), else the rows on screen (`screenShift`).
    function rereadShift() {
        const held = walk.handShift()
        return held !== undefined ? held : walk.screenShift()
    }
    // Every place the hand is heard at, and every move of the rows under it.
    property Connections handWatch: Connections {
        target: walk.view.rowsHand
        function onMoved() { walk.noteHand() }
        function onShiftsChanged() { walk.noteHand() }
    }
    /// Brings `row` into view once its pass has settled, unless already on screen (as `goToMatch` does) — a beat later,
    /// weighed against where the view stands once the rows are laid out. Asked after `activateRow`. A reread's
    /// `shiftRows` does not wait for it: it runs in the turn that rewrote the rows (`stats_changed` closes the drain
    /// that wrote them → `RepoPage.onStatsChanged`), so "on screen" is weighed after that shift and no frame shows
    /// another commit.
    function showRowSoon(row) {
        showWait.showRow = row
        showWait.restart()
    }
    FrameLater {
        id: showWait
        property int showRow: -1
        onTriggered: {
            const row = showWait.showRow
            showWait.showRow = -1
            if (row < 0 || walk.view.rowOnScreen(row))
                return
            walk.view.dashToRow(row)
        }
    }
    /// Brings `row` into the open and touches nothing else — not the selection, not `currentIndex`: a row standing
    /// whole in the view and clear of the current branch's stand-in stays where it is; one cut by an edge, under the
    /// stand-in or out of sight is centred (デザイン規約 §複数のコミットを選ぶ). Its node comes on either way
    /// (`revealNode`): a row in the open with its node past the lane column's edge is not there to see. What a click on
    /// a held commit asks (`RepoPage.showChosen`). -1 is no row.
    function revealRow(row) {
        if (row < 0)
            return
        walk.revealNode(row)
        if (walk.rowInTheOpen(row))
            return
        walk.view.dashToRow(row)
    }
    /// Whether all of `row` stands in the view, none of it under the band the stand-in covers at the top edge
    /// (`GraphHeadPin.topBand`, as `keptRows` weighs it), where a move in flight lands (`GraphList.landingY`). Weighed
    /// off the rows' places, not `rowOnScreen`, which counts a row the top edge cuts as on screen.
    function rowInTheOpen(row) {
        const top = walk.view.originY + row * Theme.graphRowHeight
        const y = walk.view.landingY
        const pin = walk.standIn
        const covered = pin !== null && pin.aboveAt(y) ? pin.topBand : 0
        return top >= y + covered && top + Theme.graphRowHeight <= y + walk.view.height
    }
    FrameLater {
        id: anchorWait
        onTriggered: {
            walk.view.haltSend()
            if (walk.view.currentIndex >= 0)
                walk.view.positionViewAtIndex(walk.view.currentIndex, ListView.Center)
        }
    }
}
