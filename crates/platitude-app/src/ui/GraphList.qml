pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import platitude
import platitude.ui

// The history list: the rows, the viewport arithmetic every mover in the pane goes through (`clampY` from
// `AppListView`, `firstVisibleRow`, `rowOnScreen`), where the keyboard goes, and the per-row state the delegates read
// off `ListView.view` — held here because a delegate is recycled the moment its row scrolls off. Outside reaches it as
// `GraphPane.view`.
AppListView {
    id: graphList

    required property var graphModel
    required property var worktree
    /// The three columns' arithmetic (`GraphColumnMetrics`).
    required property var columns
    /// The boundaries between them (`GraphColumnDividers`), whose lines a row and the stand-in draw again over their
    /// highlight grounds (`GraphDividerLines`).
    required property GraphColumnDividers dividers

    model: graphList.graphModel
    // The pane's hand for the tips the rows put out, as for their light (`TipAsk.hand`).
    rowsHand: graphList.hand
    // The middle button is the pane's, whose hand also pans the lanes sideways (`GraphPane`).
    ownsHand: false
    // The arrows are the pane's (`GraphRowWalk.stepRow`, 規約 §矢印で履歴を辿る): Qt's own key navigation moves
    // `currentIndex` and tells nobody, so the highlight would walk off screen (the chase is off in `AppListView`)
    // while the right panes kept showing the old commit.
    keyNavigationEnabled: false
    /// Where the keyboard goes when a press lands in this pane; every way in (row, lanes, find card closing, headless
    /// hook) comes through here. Opening a tab alone does not take it (user decision — ask before changing). Escape can
    /// stay a window `Shortcut` because this list has no Escape handler of its own.
    function takeKeyboard() {
        graphList.forceActiveFocus()
    }
    // With a diff open over the graph, the arrows would walk the selection behind it and so close the diff. A tab switch
    // leaves by the same road.
    letsGoOffScreen: true
    flickDeceleration: 8000
    maximumFlickVelocity: 9000
    // No header band here: this sliver drops the first row so its bottom line meets the neighbouring bands' bottom
    // edge when scrolled to the top.
    topMargin: Theme.headerHeight - Theme.graphRowHeight
    // A run-out so the oldest row does not read as clipped — the lanes visibly break off before the edge — and no more
    // (more reads as a blank row). Plus, while the lanes overflow, the lane bar's strip (user decision — ask before
    // changing): scrolled to the end, what the bar covers is the last row, which nothing can move further, so that one
    // edge clears it with room instead of a gutter. The strip is the bar's own height, not a token.
    bottomMargin: Theme.spaceSm + (graphList.columns.graphXMax > 0 ? graphList.columns.laneBarRoom : 0)
    property real labelWidth: graphList.columns.labelW
    property real graphColWidth: graphList.columns.graphColW
    property real graphFullWidth: graphList.columns.graphFullW
    property real graphXOffset: graphList.columns.graphX
    property int wipAdded: graphList.worktree.wipAdded
    property int wipModified: graphList.worktree.wipModified
    property int wipDeleted: graphList.worktree.wipDeleted
    property int wipRenamed: graphList.worktree.wipRenamed
    property int wipCopied: graphList.worktree.wipCopied
    property int wipConflicted: graphList.worktree.conflictCount
    // Which row's chip column is a name box, and what has been typed into it.
    property string namingOid: ""
    property string namingText: ""
    /// The name a rename box came up holding (`GraphPane.openNameBox`) — the box's least width, whichever
    /// delegate holds it.
    property string namingOpenedWith: ""
    // Which of the three the box is asking for ("tag" / "worktree" / "rename").
    property string namingMode: "tag"
    // What a rename box is naming ("branch" / "remote" / "tag" / "worktreeFolder", as `renameRow` takes it), so the
    // frame and the placeholder say the kind (規約 §ref の種別: 枠 = 種別); empty for the two boxes that make a name.
    property string namingKind: ""
    // Whether the box's text can be accepted, and why not — decided outside the pane
    // (`NameVerdict.refusedWhy`) — and the worktree's folder in that line, which its tip stands the tree
    // mark in front of.
    property bool namingRefused: false
    property string namingRefusedWhy: ""
    property string namingRefusedMark: ""
    /// …and the branch, tag or remote it names, behind their marks (`NameVerdict.refusedMarks`).
    property var namingRefusedMarks: []
    // The two clicks the rows answer with one gesture (デザイン規約 §グラフ行のダブルクリック). One for the whole graph,
    // shared with the chip's card (via `GraphPane.noteRowClick`): a pooled delegate would drop or misplace the wait,
    // and the card opens on the chip's seat, so a second click landing on it must still count as the second — a memory
    // per surface turns that second into a first, and the rename "sometimes does nothing". Headless
    // `graph-reclick-scrolled` (the row pooled under the wait) and `graph-reclick-across` (row, then card).
    // Keyed by the ref's kind and name (`encode::Chip::key`) — the same on both surfaces and stable across repaints:
    // keyed by the whole record, a background pass rewriting a flag (the cloud, the PR, `here`) would cut the gesture.
    // The card closing forgets nothing: the row under it is still on screen, wearing the mark.
    readonly property ReclickGesture reclick: ReclickGesture {
        id: reclick
        onRenameAsked: (key, names) => graphList.rowRenameRequested(names.oid, names.chip)
    }
    /// A row was left-pressed: answers whether it is a press of its own (`ReclickGesture.click`). `chip` is the chip's
    /// first ref, read now (the row may show something else when the wait ends); null where the row draws no ref.
    /// While the discard log's entry is on the graph no name takes a rename, on a row or in a chip's list.
    function noteClick(oidHex, chip) {
        // While a box stands, a click only takes it down (`RepoPage.activateRow`); arming a rename here would reopen it
        // a beat later. The key still counts, so the next click is an ordinary second one. Mostly the press has taken
        // the box down already (`GraphPane.stopNaming`); this is for the box a half-typed name keeps standing. While
        // the discard log's entry is on the graph the row takes no name either, and its key counts alike.
        const nameable = chip !== null && graphList.namingOid === "" && !graphList.graphModel.provisionalOn
        return reclick.click(graphList.clickKeyOf(oidHex, chip),
                             nameable ? { "oid": oidHex, "chip": chip } : null)
    }
    /// What a click on a row is a click on — the target a second click is told by (`ReclickGesture`), apart from
    /// whether it can be named (`GitFacts.rowClickKey`).
    function clickKeyOf(oidHex, chip) {
        return GitFacts.rowClickKey(oidHex, chip !== null ? chip.key : "")
    }
    /// The press being dealt is a row's (`ReclickGesture.pressTaken`): answers whether it closes a double-click there,
    /// to answer as one (`ReclickGesture.doubles`).
    function pressTaken() {
        return reclick.pressTaken()
    }
    function dropRename() {
        reclick.drop()
    }
    /// The rest of a gesture begun on something over these rows (a card, the stand-in) lands here
    /// (`ReclickGesture.hush`).
    function hushClicks() {
        reclick.hush()
    }
    /// Whether the press being dealt is that rest (`ReclickGesture.hushes`).
    function hushesClick() {
        return reclick.hushes()
    }
    /// Whether the double-click event being dealt is one a row answers (`ReclickGesture.answersDouble`): a run's alone
    /// — the hand's was answered at its second press (`pressTaken`).
    function answersDouble() {
        return reclick.answersDouble()
    }
    /// The hush's timer runs — what a run with no times reads.
    readonly property alias clicksHushed: reclick.hushed
    /// The hand over the pane (`HandWatch`), which the rows read their light and their rest off — never their own
    /// hover: a row the graph moved under a still hand lights, and opens nothing until the hand moves (デザイン規約
    /// §hover のツールチップ「手が動いていない所へ来た行は開かない」).
    required property HandWatch hand
    /// The box was taken down: the gesture is spent, so the click that took it down is no second click
    /// (`GraphPane.stopNaming`).
    function forgetClicks() {
        reclick.forget()
    }
    /// For the runs: which target the last left click landed on, and the gesture's state.
    readonly property alias clickedKey: reclick.activeKey
    readonly property alias clickGuarded: reclick.guarded
    /// A second click is waiting out the double-click window; meanwhile hover opens and closes nothing over the rows
    /// (the seats' `frozen`, `RowHoverHost`).
    readonly property alias renameWaiting: reclick.armed
    function renameArmed(chip) {
        return chip !== null && reclick.armedFor(chip.key)
    }
    /// The view is putting itself back over the rows it was reading, after a reread wrote commits in above them
    /// (`GraphRowWalk.shiftRows`): no reader moved anything, and nothing moved under the hand — the rows read it again,
    /// and what hangs off them stays (`HandWatch.rowsKept`).
    property bool keepingRows: false
    /// The rows a reread wrote are being laid out where the view does not take them back (`GraphRowWalk.shiftRows`):
    /// a row that moves now moved as the reread's, and what the hand is inside stays (`HandWatch.rowsMoved`).
    property bool rereading: false
    // Which row the standing question is about, and the bar's tone it wears (`AskBar.tone`); the words are on the bar.
    property string askOid: ""
    property color askTone: Theme.warning
    // A question waiting behind a report marks no row: the mark answers "which one" for words on screen
    // (`AskBar.shown`).
    property bool askShown: true
    // Rows dim while a search is on; written by the pane, which owns the find card.
    property bool findOn: false
    // The row the worktree stands on writes its message in the branch's blue, as its stand-in does (`GraphHeadPin`),
    // and keeps it once back in the list (user decision — ask before changing): pressing the stand-in lands on the row,
    // and the colour going out at that moment is the ground shifting just where certainty matters most.
    readonly property int headRow: graphList.graphModel.headRow
    /// The commits the page is holding, as a set of ids, and their count (デザイン規約 §複数のコミットを選ぶ). Empty while
    /// the worktree's row is shown — it is no commit and never joins a choice.
    property var chosenOids: ({})
    property int chosenCount: 0
    /// The arrows have walked onto rows not read yet (`GraphRowWalk.stepPending`): the rows light the current row, not
    /// the choice, until the read catches up (`GraphRowDelegate.selected`).
    property bool stepsUnread: false
    /// A row was clicked, with the modifiers held and the row it sits on (`RepoPage.activateRow`).
    signal rowSelected(string oidHex, int atRow, int modifiers)
    /// A row was right-clicked. `chip` is the name its chip draws (`encode::Chip`), null where it draws none
    /// (デザイン規約 §グラフ行の右クリック).
    signal rowMenuRequested(string oidHex, var chip)
    /// …on a row inside a choice of two, which the press leaves standing: the page offers what takes the pair, and
    /// where nothing does, takes the choice down to the row as any right-click does (`RepoPage.openChoiceMenu`).
    signal choiceMenuRequested(string oidHex, int atRow, var chip)
    signal rowSwitchRequested(string oidHex, var chip)
    /// Another worktree's uncommitted row was opened: the repository's tab moves onto that worktree
    /// (`tabs::strip::landing_for`).
    signal carriedOpenRequested(string path)
    /// …and right-clicked: its menu, on that worktree, named by its folder.
    signal carriedMenuRequested(string path, string name)
    /// A second click, late enough to rule out a double-click: rename the chip's first ref, whatever its kind.
    signal rowRenameRequested(string oidHex, var chip)
    signal chipExpandRequested(string oidHex, int atRow, var records, var anchor)
    /// `anchor` is the chip the pointer left, on `oidHex`'s row (`GraphRowDelegate.settlePointed`).
    signal chipCollapseRequested(string oidHex, var anchor)
    signal rowHoverRequested(var row, bool inside)
    /// The graph's reread rewrote `row` to another commit in place, or changed the chips of `anchor`'s row: the host
    /// weighs what hung off them (`RowHoverHost.rowGone` / `chipChanged` — it stays with a commit still in the graph
    /// and with names still on the chip, and goes with them).
    signal rowRewritten(var row)
    signal chipChanged(string oidHex, var anchor)
    /// What the page has out, by target key (`RowHoverHost.listKey` / `cardKey`); empty for none.
    property string listKey: ""
    property string cardKey: ""
    signal namingSubmitted(string oidHex, string name, string mode)
    signal namingCancelled()
    /// The wheel asked for the lanes sideways; the pane owns how far they may go.
    signal wheelPanned(real delta)
    delegate: GraphRowDelegate {}
    footer: GraphTailFooter {
        width: graphList.width
        graphModel: graphList.graphModel
        labelWidth: graphList.labelWidth
        graphColWidth: graphList.graphColWidth
        graphXOffset: graphList.graphXOffset
        graphFullWidth: graphList.graphFullWidth
        findOn: graphList.findOn
    }
    /// Topmost row with any of itself on screen; 0 while the view is in its own top margin. A move in flight answers
    /// for where it lands (`landingY`), off the rows' fixed height: the rows there may not be built yet.
    function firstVisibleRow() {
        if (send.sending)
            return Math.max(0, graphList.rowAt(graphList.landingY + 1))
        const row = graphList.indexAt(0, graphList.contentY + 1)
        return row >= 0 ? row : 0
    }
    /// Whether `row` is on screen: any of it under the top edge (`firstVisibleRow`), all of it over the bottom one —
    /// where a move in flight lands, as `firstVisibleRow`. No index at the bottom means a list shorter than its
    /// viewport, where nothing is out of sight.
    function rowOnScreen(row) {
        const low = graphList.landingY + graphList.height - Theme.graphRowHeight
        const bottom = send.sending ? graphList.rowAt(low) : graphList.indexAt(0, low)
        return row >= graphList.firstVisibleRow() && (bottom < 0 || row <= bottom)
    }
    /// The row standing at `y` in content, off the rows' fixed height.
    function rowAt(y) {
        return Math.floor((y - graphList.originY) / Theme.graphRowHeight)
    }
    /// The one clamp (`AppListView.clampY`), kept to the span of the discard log's entry while one is on the graph:
    /// the rows it would bring back, first to last, are all the view goes over. A span shorter than
    /// the view stands in its middle, with what it forked from in sight, and does not move.
    function clampY(y) {
        const minY = graphList.originY - graphList.topMargin
        const maxY = Math.max(minY, graphList.originY + graphList.contentHeight - graphList.height
                              + graphList.bottomMargin)
        const model = graphList.graphModel
        if (!model.provisionalOn || model.provisionalFirst < 0)
            return Math.max(minY, Math.min(y, maxY))
        const top = graphList.originY + model.provisionalFirst * Theme.graphRowHeight
        const bottom = graphList.originY + (model.provisionalLast + 1) * Theme.graphRowHeight
        const fits = bottom - top <= graphList.height
        const low = fits ? (top + bottom - graphList.height) / 2 : top
        const high = fits ? low : bottom - graphList.height
        return Math.max(minY, Math.min(maxY, Math.max(low, Math.min(y, high))))
    }
    /// Every way of moving the view that does not ask the clamp — the bar's thumb, a flick, `positionViewAtIndex`, a
    /// rebuild — is brought back inside the entry's span here, and so is the view when the span itself moves. **Never
    /// from inside a `contentY` change**: the list is still laying its rows out for that position, and a second write
    /// leaves the position and the rows drawn apart — the view stands still showing rows it is not at and presses seem
    /// to do nothing; hence a turn later (`spanLater`; rules-refs/app-ui.md「`contentY` の書き戻しを `onContentYChanged`
    /// の中で同期にしない」). Headless: `recover-open`'s `tipShown=` (the picked entry's tip row on screen) and `y=`.
    function keepToSpan() {
        if (!graphList.graphModel.provisionalOn || graphList.graphModel.provisionalFirst < 0)
            return
        const kept = graphList.clampY(graphList.contentY)
        if (Math.abs(kept - graphList.contentY) > 0.5) {
            graphList.haltSend()
            graphList.contentY = kept
        }
    }
    readonly property TurnLater spanLater: TurnLater {
        id: spanLater
        onTriggered: graphList.keepToSpan()
    }
    readonly property int spanFirst: graphList.graphModel.provisionalOn ? graphList.graphModel.provisionalFirst : -1
    readonly property int spanLast: graphList.graphModel.provisionalOn ? graphList.graphModel.provisionalLast : -1
    onSpanFirstChanged: spanLater.restart()
    onSpanLastChanged: spanLater.restart()
    onContentYChanged: {
        if (graphList.graphModel.provisionalOn)
            spanLater.restart()
    }
    // The span is measured against the view's height, and bars rising over the list change that with no move of the
    // view: the discard band itself, standing a layout pass after the pick landed the view
    // (`recover-open 18,unfold,short`), a report or a question, the window going down.
    onHeightChanged: {
        if (graphList.graphModel.provisionalOn)
            spanLater.restart()
    }
    /// The bars over the middle of the page hand it over in place (`BarTravel`): the question's bar is anchored in this
    /// pane and the page's are in its layout, so the list sees the swap in two passes, and the rows stay where they
    /// stood only if the place is kept through them (`PlaceKeep`). A span kept against the passing height
    /// (`keepToSpan`, run a turn later) is put back too.
    function keepPlace() {
        placeKeep.keep()
    }
    readonly property PlaceKeep placeKeep: PlaceKeep {
        id: placeKeep
        view: graphList
        still: !graphList.moving && !send.sending
    }
    /// The notice bar over the page's middle, whose reports change under the reader (`RowsStill`); none where the list
    /// stands without a page.
    property NoticeBar barOver: null
    readonly property RowsStill rowsStill: RowsStill {
        view: graphList
        bar: graphList.barOver
        resting: !graphList.moving && !send.sending
    }
    /// One notch, glided — also a run's way in, since a wheel cannot be injected (verify-ui スキル).
    function sendRows(pixels) {
        send.glideTo(graphList.clampY(send.at - pixels))
    }
    /// Something else is moving the view: the move in flight stops (`ScrollSend.halt`), or it drags the view back.
    function haltSend() {
        send.halt()
    }
    /// Something is about to write the view from a row's place: the move in flight lands first (`ScrollSend.land`),
    /// so the write measures from where the rows are read (`landingY`).
    function landSend() {
        send.land()
    }
    /// Dashes the view until `row` stands in its middle, as `positionViewAtIndex(row, ListView.Center)` puts it: where
    /// a search, a jump or a pick lands (`GraphFind.goToMatch`, `GraphRowWalk`).
    function dashToRow(row) {
        const to = graphList.clampY(graphList.originY + row * Theme.graphRowHeight
                                    - (graphList.height - Theme.graphRowHeight) / 2)
        if (Math.abs(to - send.at) >= 1)
            send.dashTo(to)
    }
    /// A jump is in flight: a move the view is owed (`GraphPane.placing`).
    readonly property bool dashing: send.dashing
    /// Where the view stands once the move in flight lands (`ScrollSend.at`) — `contentY` at rest: what a row's place
    /// is measured against (`firstVisibleRow`, `rowOnScreen`, `GraphRowWalk`).
    readonly property real landingY: send.at
    readonly property ScrollSend send: ScrollSend {
        id: send
        view: graphList
        dashMs: Metrics.jumpDashMs
    }
    // The bar's arrows and track glide their steps on this same send (`AutoScrollBar.stepSend`).
    Binding {
        target: graphList.ScrollBar.vertical
        property: "stepSend"
        value: send
    }
    // Mouse wheels scroll a fixed number of rows per notch; touchpads keep native Flickable panning.
    WheelHandler {
        acceptedDevices: PointerDevice.Mouse
        onWheel: event => {
            graphList.cancelFlick()
            if (event.angleDelta.x !== 0)
                graphList.wheelPanned(event.angleDelta.x)
            graphList.sendRows((event.angleDelta.y / 120) * Metrics.wheelRows * Theme.graphRowHeight)
        }
    }
}
