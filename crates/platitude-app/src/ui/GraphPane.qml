pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui
import platitude.ui.pixel

// Center pane: the commit graph.
//
// Every part that could leave has (`GraphList`, `GraphFind`, `AskBar`, `GraphRowWalk`, `GraphColumnMetrics`,
// `GraphColumnDividers`, `GraphDividerLines`, `GraphLanePan`, `GraphLaneBar`, `GraphHeadPin`, `MiddleAutoScroll`,
// `GraphEmptyState`).
// What is left is the seats and the page⇄part forwarding, and a further cut adds a level of forwarding and makes
// the whole longer. The seats stay in one file: the list is laid from the question bar and steps down by the find
// card, and the pane-wide `HoverHandler` sits on the pane itself
// (rules-refs/app-ui.md「ペイン全体の hover を測る handler はペイン自身に置く」).
Rectangle {
    id: graphArea

    required property var graphModel
    // The uncommitted row's tallies: the status the list is built from, counted by kind (`status::Kinds`).
    required property var worktree
    // No repository behind this pane: the empty-window call to action.
    property bool blank: false

    /// The commits the page holds chosen, and how many. The page owns the set — it re-resolves it by id after every
    /// background pass (デザイン規約 §複数のコミットを選ぶ).
    property var chosenOids: ({})
    property int chosenCount: 0

    /// A row was picked. `modifiers` tells "read this commit" from "add it to what is held"; what lands a row without
    /// a hand on it (the arrows, a landing) says `Qt.NoModifier`, the plain click.
    signal rowActivated(string oidHex, int atRow, int modifiers)
    /// Right-click anywhere along a row. `chip` is the name its chip draws (`encode::Chip`), null when none — the menu
    /// is the row's either way, and that name is what its cards are about.
    signal rowMenuOpenRequested(string oidHex, var chip)
    /// …on a row inside a choice of two (see `GraphList`).
    signal choiceMenuOpenRequested(string oidHex, int atRow, var chip)
    /// A row was double-clicked. `chip` is the chip it shows; null when the row shows no branch at all.
    signal rowSwitchRequested(string oidHex, var chip)
    /// Another worktree's uncommitted row was opened (see `GraphList`).
    signal carriedOpenRequested(string path)
    /// …and right-clicked (see `GraphList`).
    signal carriedMenuRequested(string path, string name)
    /// The chip's list and the commit's card the page has out, by target key (`RowHoverHost.listKey` / `cardKey`,
    /// empty when none). Rows read them through the view (`GraphRowDelegate.listOnThisChip` / `cardOnThisRow`): the
    /// row the card came out of stays lit under it, though the card took the pointer off it.
    property string listKey: ""
    property string cardKey: ""
    /// A stacked chip was hovered: unstack it under the chip. The row comes with it — every name in the card is on
    /// that one commit, so a click in the card is a click on that row.
    signal chipExpandRequested(string oidHex, int atRow, var records, var anchor)
    /// A row was clicked a second time, late enough to rule out a double-click: the name on its chip is being changed
    /// (デザイン規約 §グラフ行のダブルクリック). `chip` is the chip's first one, whatever kind it names. **Raised for
    /// the card the chip unfolds into as well** — its rows answer through the four below: a hand clicking one spot
    /// twice clicks the row and then the card, and those are one target.
    signal rowRenameRequested(string oidHex, var chip)
    /// How the graph's rows answer a click, for the card that stands on them (`RowHoverHost`) — one door, so the two
    /// cannot disagree on "the same target". The node comes with it, as with the row's own press (`revealNode`).
    function noteRowClick(oidHex, chip) {
        graphArea.revealNode(oidHex)
        return graphList.noteClick(oidHex, chip)
    }
    /// A click on a commit made from something standing over its row (a card): the node is brought on as the row's
    /// own press brings it (`GraphRowDelegate.revealNode`). Nothing for a row scrolled off — nothing over it was
    /// clicked.
    function revealNode(oidHex) {
        const row = graphList.itemAtIndex(graphArea.graphModel.rowOf(oidHex))
        if (row)
            row.revealNode()
    }
    function dropRowRename() {
        graphList.dropRename()
    }
    /// A press on something standing over these rows sent the graph somewhere — a card's line
    /// (`RowHoverHost.mateFollowed`), the stand-in or its card (`pinPressed`): **the rest of that gesture is not these
    /// rows'** (`ReclickGesture.hush`). That the rows moved under a still hand is the hand's own to notice
    /// (`HandWatch.rowsMoved`, below), not this click's.
    function hushRowClicks() {
        graphList.hushClicks()
    }
    /// A press on the current branch's stand-in (`GraphHeadPin`) or on the card its chip unfolds into
    /// (`RefListPopup.standInPressed`): brings the off-screen row on, its node too (`GraphRowWalk.jumpToRow`), then
    /// picks it with the modifiers the rows read. The stand-in goes once its row is on screen, so **the row now under
    /// the hand is not what the hand was on** (`hushRowClicks`, and the hand held still) — a double-click there would
    /// move the worktree.
    function pinPressed(row, modifiers) {
        graphArea.hushRowClicks()
        // The stand-in going is the rows moving under the hand, whether or not the jump scrolls.
        paneHand.rowsMoved()
        graphList.takeKeyboard()
        graphArea.jumpToRow(row)
        graphArea.rowActivated(graphArea.graphModel.oidAt(row), row, modifiers)
    }
    readonly property alias rowClicksHushed: graphList.clicksHushed
    /// The rows moved under a hand that has not moved since (`HandWatch.stillHeld`) — automation reads it.
    readonly property bool rowHandHeld: paneHand.stillHeld
    /// The hand over this pane, which the rows and the page's hover host read (`HandWatch`).
    readonly property alias hand: paneHand
    function rowRenameArmed(chip) {
        return graphList.renameArmed(chip)
    }
    /// A held click made in that card, put in at the row it stands on: the row's own `leftClick` decides what Ctrl or
    /// Shift does with the choice, the name box and the keyboard — a copy beside the card would leave the keyboard and
    /// the current item behind. False when the row is scrolled off (no delegate to take it).
    function heldRowClick(oidHex, modifiers) {
        const row = graphList.itemAtIndex(graphArea.graphModel.rowOf(oidHex))
        if (!row)
            return false
        row.leftClick(modifiers)
        return true
    }
    readonly property alias rowClickGuarded: graphList.clickGuarded
    /// The pointer came onto a row (or left it): the page's host rests and opens the commit card under it. `row` is
    /// the delegate, for its position and fields — the host weighs the commit, and asks the delegate again.
    signal rowHoverRequested(var row, bool inside)
    /// The reread rewrote a row in place — or the current branch's stand-in now stands for another commit — or
    /// changed the names on a chip (`GraphList`, `GraphHeadPin`). `row` is what asked: the delegate, or the stand-in.
    signal rowRewritten(var row)
    signal chipChanged(string oidHex, var anchor)
    /// The pointer left the chip `anchor` of `oidHex`'s row — put its list back, unless it went into the list itself
    /// (only the owner can tell).
    signal chipCollapseRequested(string oidHex, var anchor)
    /// A row's name box, answered with a tag.
    signal createTagRequested(string oidHex, string name)
    /// …and with a branch to be made in a worktree of its own (`RepoPage.worktreeFromBox`). No box here makes a branch
    /// to switch to: that is asked in the bar over the graph (`CommitBranchFlow`).
    signal createWorktreeRequested(string oidHex, string name)
    /// The same box, answered with a new name for something that has one. `kind` picks the git command
    /// (`RepoPage.renameRow`).
    signal renameSubmitted(string kind, string id, string name)
    signal openRepositoryRequested()

    // ---- naming something on a row ---------------------------------
    /// Puts the chip column of one row into a name box: `startTagging` for a tag.
    function startTagging(oidHex) {
        graphArea.openNameBox(oidHex, "tag", "", "", "")
    }
    /// …and `startWorktreeNaming` for a branch in a new worktree (`Create worktree here…`).
    function startWorktreeNaming(oidHex) {
        graphArea.openNameBox(oidHex, "worktree", "", "", "")
    }
    /// The box opens holding the existing name, to be typed over. `kind` is what git renames ("branch" / "remote" /
    /// "tag" / "worktreeFolder"), `id` the ref (a worktree's path), `text` the name as typed — a remote branch is typed
    /// without its remote, a worktree by its folder, so the two differ.
    function startRenaming(oidHex, kind, id, text) {
        graphArea.openNameBox(oidHex, "rename", kind, id, text)
    }
    function openNameBox(oidHex, mode, kind, id, text) {
        // A new box waits on nothing: an earlier rename's answer is no business of the name typed here.
        graphArea.namingWaiting = false
        graphList.askOid = ""
        // All before `namingOid`: the box comes up already wearing its own placeholder, and what it opened holding is
        // what a press elsewhere weighs against (`dropEmptyBoxes`).
        graphList.namingText = text
        graphList.namingMode = mode
        graphList.namingKind = kind
        graphArea.namingId = id
        graphList.namingOpenedWith = text
        graphList.namingOid = oidHex
    }
    /// A rename is out of this box and git has not answered yet — as the left menu's box carries it
    /// (`SidebarRowGestures.editWaiting`).
    property bool namingWaiting: false
    /// git's answer: the box has done its job, or it holds the name to try again (the report says why).
    function renameLanded() {
        if (graphArea.namingWaiting)
            graphArea.stopNaming()
    }
    function renameRefused() {
        if (!graphArea.namingWaiting)
            return
        graphArea.namingWaiting = false
        // Held for another try, which a row gone while git was asked has none of.
        graphArea.closeGoneBox()
    }
    /// The commit the box stands on has left the graph — rewritten by another git, or hidden: the box comes down with
    /// its row, as the left menu's does (`SidebarRowGestures.closeGoneBox`): keyed on no row it would hold the
    /// questions git's answers raise (`RepoPage.askRoom`) and the arrow keys (`GraphRowWalk.stepRow`) for nothing. One
    /// whose rename is out is git's answer's (`namingWaiting`). Asked as a pass over the graph finishes
    /// (`RepoPage`) — a row still streaming in is not a gone one. Headless: `box-reread graph`.
    function closeGoneBox() {
        if (graphList.namingOid !== "" && !graphArea.namingWaiting
                && graphArea.graphModel.rowOf(graphList.namingOid) < 0)
            graphArea.stopNaming()
    }
    function stopNaming() {
        graphArea.namingWaiting = false
        // **A box coming down spends the gesture that opened it**: the press away from a box lands before its click
        // (`FocusRelease`'s `PointHandler` → `pressedAway` → `dropEmptyBoxes`), so the row's click comes after the
        // box is gone — asking there whether a box stands is too late — and a click that found no box would count as a
        // second one and reopen it. `GraphList.noteClick` still asks, for a box a half-typed name keeps.
        if (graphList.namingOid !== "")
            graphList.forgetClicks()
        graphList.namingOid = ""
        graphList.namingText = ""
        graphList.namingKind = ""
        graphArea.namingId = ""
        graphList.namingOpenedWith = ""
    }
    /// The ref a rename box is changing the name of, and the name it came up holding. Empty for the two
    /// boxes that make a name.
    property string namingId: ""
    readonly property alias namingOpenedWith: graphList.namingOpenedWith
    /// What the box is standing on, for `NameVerdict` to decide whether what is typed can be accepted at all —
    /// the models that answer that are the page's (`NameVerdict.refusedWhy`).
    readonly property alias namingMode: graphList.namingMode
    readonly property alias namingKind: graphList.namingKind
    readonly property alias namingOid: graphList.namingOid
    readonly property alias namingText: graphList.namingText
    property alias namingRefused: graphList.namingRefused
    property alias namingRefusedWhy: graphList.namingRefusedWhy
    property alias namingRefusedMark: graphList.namingRefusedMark
    property alias namingRefusedMarks: graphList.namingRefusedMarks

    // ---- looking for a commit --------------------------------------
    /// The card itself — automation-only exposure, like `view`. A run types into its box, but the key that opens it
    /// cannot be pressed from there. Null until first raised, or up front with [`keepBuilt`].
    readonly property var findCard: findSeat.item
    /// The find card built up front, for a caller that reads it before it opens (the harness, `RepoPage.keepBuilt`).
    /// False in every page a person opens: the card is built by its first raising and kept, query and all
    /// (rules-refs/app-ui.md — the `WindowDialogSeat` line).
    property bool keepBuilt: false
    /// The one way to the card: built here, then called in the same turn — the build is synchronous.
    function builtFind() {
        findSeat.active = true
        return findSeat.item
    }
    /// How far the graph has stepped down out from under the card — the list's number, not the card's.
    readonly property real findShift: graphList.anchors.topMargin
    signal findLanded(string oidHex)
    function startFind() { graphArea.builtFind().startFind() }
    function findNext() { graphArea.builtFind().findNext() }
    function findPrevious() { graphArea.builtFind().findPrevious() }

    // ---- a press that landed somewhere else -------------------------
    /// The find card and a row's name box go with a press that landed elsewhere (`RepoPage.releasePressedAway`,
    /// `scenePos` = where it landed) while empty; typing in one keeps it (規約 §コミットを探す). "Elsewhere" is each
    /// box's own question (`FindBar.holds`). Headless: `find-drop` / `name-box-drop`.
    function dropEmptyBoxes(scenePos) {
        if (findSeat.item !== null)
            findSeat.item.dropIfEmpty(scenePos)
        // "Empty" is "nothing put in it": no text for a box that makes a name, the name it opened holding for a rename.
        if (graphList.namingOid !== "" && graphList.namingText === graphArea.namingOpenedWith)
            graphArea.stopNaming()
    }
    /// Whether all of `row` is on screen.
    function rowOnScreen(row) { return graphList.rowOnScreen(row) }

    // ---- a standing question ---------------------------------------
    // The bar comes down from the top of the pane and pushes the history down (デザイン規約 §可否・警告の出し場所); the row it
    // concerns is marked, so the question is written exactly once.

    /// Raises the bar. `oidHex` is the row it is about ("" for none; a row outside the loaded window goes unmarked —
    /// the bar stands either way). `hold` takes the answer as a held press (デザイン規約 §進行中・回数押しの定数) and
    /// `tip` is the pill's hover text. `form` is what the question needs to take an answer at all (a chooser, a name
    /// box). `code` is the git command, said at the head of the question and on the pill where the act has one word of
    /// its own (デザイン規約 §git 用語のコード表記); `accept` carries the wording otherwise. `refName` is the ref the
    /// question names, and **`label` then comes with the name's seat still in it (`%1`)**: the name is drawn in its own
    /// colour, `refTint`, so the sentence is cut at the seat (`AskBar.labelSentence`).
    /// `refMark` is the mark that name wears (デザイン規約 §ref の種別「名前の印」), and `marks` the names the words say
    /// otherwise, each behind its mark — `{label, detail, tip}`, each as the field takes them (`Words.marksOf`,
    /// `CardText.marks`).
    function startAsking(oidHex, label, detail, accept, danger, hold = false, tip = "", form = null, code = "",
                         refName = "", refTint = Theme.textLink, refMark = "", marks = null) {
        // A box whose rename is out stays for git's answer (user decision — `namingWaiting`): a question another press
        // raised meanwhile is no answer to it. The questions git's answers raise wait for every box to close
        // (`RepoPage.askInTurn`).
        if (!graphArea.namingWaiting)
            graphArea.stopNaming()
        // Down before the new one goes in, or the last question's typing comes back under these words (`AskBar.form`).
        askBar.form = null
        askBar.form = form
        askBar.answerable = true
        askBar.neutral = false
        askBar.alert = false
        askBar.plainWords = false
        askBar.labelSentence = refName === "" ? "" : label
        askBar.labelRef = refName
        askBar.labelRefTint = refTint
        askBar.labelRefMark = refMark
        askBar.labelMarks = marks !== null && marks.label !== undefined ? marks.label : []
        askBar.detailMarks = marks !== null && marks.detail !== undefined ? marks.detail : []
        askBar.tipMarks = marks !== null && marks.tip !== undefined ? marks.tip : []
        askBar.label = refName === "" ? label : label.arg(refName)
        askBar.detail = detail
        askBar.accept = accept
        askBar.code = code
        askBar.danger = danger
        askBar.hold = hold
        askBar.plainHold = false
        askBar.premise = ""
        askBar.tip = tip
        graphList.askOid = oidHex === undefined ? "" : oidHex
        // Last of all: dressed, then raised, in one turn — no frame shows a bar half dressed (`AskBar.raise`).
        askBar.raise()
    }
    /// Whether the standing question can be answered yet. A question with a form turns this off until the form has
    /// something to send.
    property alias askAnswerable: askBar.answerable
    /// Whether it is asking for information, how it is answered, and what it says while it stands — these change
    /// under a question as it stands: a publish question as the remote answers what the typed name means, the leave
    /// question as the tree clears the way (`PublishFlow`, `LeaveFlow`).
    property alias askNeutral: askBar.neutral
    /// Whether answering throws work in hand away, and the row the question is about — both move under a question
    /// about the tree as the tree moves (`LeaveFlow`). The marked row wears the bar's tone, whatever sets it
    /// (`GraphList.askTone`).
    property alias askDanger: askBar.danger
    property alias askOid: graphList.askOid
    property alias askHold: askBar.hold
    /// That hold is the plain delete's two presses (`AskBar.plainHold`); put down as each question is dressed.
    property alias askPlainHold: askBar.plainHold
    /// What the answer acts on, where that moves under the question (`AskBar.premise`); put down as each question is
    /// dressed.
    property alias askPremise: askBar.premise
    /// The word on the pill. **It may move while the question stands, and the gesture moves with it**
    /// (`PublishFlow.publishRefused`: `push` becomes `push -f`, the click a hold). A publish question leaves it
    /// empty for `askCode`; one answered from a chooser writes the picked answer's word here (`RenameCarryFlow`).
    property alias askAccept: askBar.accept
    /// The command the pill answers with, and whether the far side could be read at all — both move under a publish
    /// question as the remote answers, because what would run depends on what is over there; the command moves under
    /// the leave question as the tree does (`LeaveFlow`).
    property alias askCode: askBar.code
    property alias askAlert: askBar.alert
    /// Whether the heading is in the plain ink — for the question whose colour follows what is picked in it, and the
    /// plain delete's (`AskBar.plainWords`).
    property alias askPlainWords: askBar.plainWords
    /// The heading, for a question that turns into another while it stands (`UpstreamFlow`: an emptied name asks to
    /// take the upstream off; `LeaveFlow`: the way cleared asks the plain switch) — the words as drawn, any name in
    /// them filled in.
    property alias askLabel: askBar.label
    /// …and a name in it in its own colour while it stands (`AskBar.labelSentence` / `labelRef` / `labelRefTint`);
    /// `startAsking` dresses all three for each question, and a question that turns binds the sentence and the tint
    /// beside `askLabel`.
    property alias askLabelSentence: askBar.labelSentence
    property alias askLabelRef: askBar.labelRef
    property alias askLabelRefTint: askBar.labelRefTint
    property alias askLabelRefMark: askBar.labelRefMark
    property alias askLabelMarks: askBar.labelMarks
    property alias askDetail: askBar.detail
    property alias askDetailMarks: askBar.detailMarks
    property alias askTip: askBar.tip
    property alias askTipMarks: askBar.tipMarks
    /// The live form, so its owner can read what was typed into it.
    readonly property alias askForm: askBar.formItem
    /// The bar itself — automation-only exposure, like `view`.
    readonly property alias askCard: askBar
    /// Where the question stands now, as a bar coming over it takes its place (`RepoPage.raiseNotice`, `BarTravel`).
    readonly property real askHeight: askBar.height
    /// An answer is under way on the question's pill — pressed through, or its full fill standing: a report waits
    /// (`AskBar.answering`).
    readonly property alias askAnswering: askBar.answering
    /// The most the question may stand at, which the page works out with the graph's rows kept (`AskBar.room`).
    property alias askRoom: askBar.room
    /// The least the window's floor keeps for a question (`AskBar.floorHeight`).
    readonly property real askFloorHeight: askBar.floorHeight
    /// Whether a question is standing in this pane, on screen or waiting its turn (`askHeld`) — **product-facing**,
    /// unlike the bar above.
    readonly property alias asking: askBar.open
    /// The question waits behind the report over the middle of the page, which the page says (`AskBar.held`).
    property alias askHeld: askBar.held
    /// Something waits behind the question for the middle, so it goes at once when answered (`AskBar.givesWay`).
    property alias askGivesWay: askBar.givesWay
    /// The height of the bar the question takes the place of (`AskBar.enterFrom`).
    property alias askEnterFrom: askBar.enterFrom
    /// No question on screen and the bar all the way up: the discard band over the pane comes back (`RepoPage`).
    readonly property alias askShut: askBar.shut
    function stopAsking() {
        // Only lowered: the bar stays on screen for its whole exit, and the next question is what re-dresses it
        // (`AskBar.open`).
        askBar.open = false
        graphList.askOid = ""
    }
    /// A bar over the middle of the page is about to hand it to another in place: the rows stay where they stand
    /// (`GraphList.keepPlace`).
    function keepRowsInPlace() {
        graphList.keepPlace()
    }
    /// The notice bar over the middle of the page (`GraphList.barOver`).
    property NoticeBar barOver: null
    /// Automation: answer a held question the way a person does, by pressing the pill through to its last press.
    function completeHold() {
        askBar.completeHold()
    }
    signal askConfirmed()
    signal askCancelled()
    /// The question leaves the middle in one frame for what comes after it, standing at `height` until now
    /// (`AskBar.handingOver`).
    signal askHandingOver(real height)

    /// The list itself — automation-only exposure (rules-refs/app-ui.md「製品の部品はハーネスへ答える相手を丸ごと渡す」);
    /// app code goes through the functions.
    readonly property alias view: graphList

    /// Moves the selection without scrolling.
    function setCurrentRow(row) {
        graphList.currentIndex = row
    }
    /// The arrows are this pane's again, asked for from outside once what stood over the graph is put away
    /// (`RepoPage.closeDiffToGraph`) — through the list's own door, like every press inside the pane.
    function takeKeyboard() {
        graphList.takeKeyboard()
    }

    // ---- walking the history with the arrow keys, and where the view
    // stands for it (規約 §矢印で履歴を辿る) ---------------------------
    GraphRowWalk {
        id: rowWalk
        view: graphList
        graphModel: graphArea.graphModel
        standIn: headPin
        asking: askBar.open
        onActivated: (oidHex, atRow) => graphArea.rowActivated(oidHex, atRow, Qt.NoModifier)
    }
    function stepRow(delta, held) { return rowWalk.stepRow(delta, held) }
    function stepKeyUp() { rowWalk.keyUp() }
    function menuFromKeys() { return rowWalk.menuFromKeys() }
    function stepLanding(row, wasY) { return rowWalk.stepLanding(row, wasY) }
    /// Automation only: whether a step is still waiting to be read (`GraphRowWalk.settling`).
    readonly property alias stepSettling: rowWalk.settling
    /// Automation only: whether the view still has a move owed to it — the walk's (`GraphRowWalk.placing`), the rows'
    /// jump to a row (`GraphList.dashing`) or the lanes' to a node (`GraphColumnMetrics.lanesDashing`).
    readonly property bool placing: rowWalk.placing || graphList.dashing || metrics.lanesDashing
    function jumpToRow(row) { rowWalk.jumpToRow(row) }
    function revealRow(row) { rowWalk.revealRow(row) }
    function anchorSoon() { rowWalk.anchorSoon() }
    function shiftRows(rows) { rowWalk.shiftRows(rows) }
    function rereadShift() { return rowWalk.rereadShift() }
    function keepStep() { return rowWalk.keepStep() }
    function placeAfterPass(row) { rowWalk.placeAfterPass(row) }
    function noteHand() { rowWalk.noteHand() }
    function showRowSoon(row) { rowWalk.showRowSoon(row) }

    // The three columns' widths and the lanes' sideways offset, aliased below so everyone reads them off this pane.
    readonly property GraphColumnMetrics metrics: GraphColumnMetrics {
        id: metrics
        paneW: graphArea.width
        maxLanes: graphArea.graphModel.maxLanes
    }
    property alias labelWManual: metrics.labelWManual
    property alias graphColWManual: metrics.graphColWManual
    readonly property alias labelW: metrics.labelW
    readonly property alias contentMinW: metrics.contentMinW
    readonly property alias graphFullW: metrics.graphFullW
    readonly property alias graphColWMin: metrics.graphColWMin
    readonly property alias graphColWMax: metrics.graphColWMax
    readonly property alias graphColW: metrics.graphColW
    /// Read-only: the lanes move through `metrics.panTo`, which stops a node's dash in flight.
    readonly property alias graphX: metrics.graphX
    readonly property alias graphXMax: metrics.graphXMax
    readonly property alias subjectTextX: metrics.subjectTextX

    color: Theme.bgSurface

    // Divider hover-lines live under the list so the message ticks and lane strokes stay in front; a row's and the
    // stand-in's highlight grounds draw them again over themselves (`GraphDividerLines`).
    GraphDividerLines {
        id: dividerLines
        width: parent.width
        height: parent.height
        dividers: columnDividers
    }
    // The list starts under the question — the graph moves down; a closed bar has no height. **The report bar is not
    // here**: a write can be answered while a file is being read, so it stands over the whole middle of the page
    // (`RepoPage`, デザイン規約 §答えの要らない報せ).
    AskBar {
        id: askBar
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        z: 3
        onConfirmed: graphArea.askConfirmed()
        onCancelled: graphArea.askCancelled()
        onHandingOver: height => graphArea.askHandingOver(height)
    }
    // Hangs from the top-right corner, over the list — declared here because a Flickable adopts what is declared in
    // it and scrolls it away. Only one of the two is ever up: a question already standing keeps the place, since it
    // is one gesture from being over.
    Loader {
        id: findSeat
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.rightMargin: Theme.spaceLg
        z: 4
        active: graphArea.keepBuilt
        sourceComponent: GraphFind {
            id: findBar
            graphModel: graphArea.graphModel
            view: graphList
            asking: askBar.open
            // Grows with the query and stops `spaceXs` (about half a character) past where a subject starts — measured
            // from the columns, so the cap follows the dividers when they are dragged. A query long enough to read back
            // is worth the width, and the rows under it are covered from their end: with its head showing, a row still
            // says which commit it is. Too narrow a window for the card's minimum: the minimum wins
            // (`FindBar.implicitWidth`) — a tool that cannot be used is worse.
            maxWidth: graphArea.width - graphArea.subjectTextX - Theme.spaceXs - findSeat.anchors.rightMargin
            // Closing hands the arrows back to the graph (規約 §矢印で履歴を辿る「閉じる所作が返している」).
            onDismissed: {
                findBar.runFind()
                graphList.takeKeyboard()
            }
            onLanded: oidHex => graphArea.findLanded(oidHex)
        }
    }

    GraphList {
        id: graphList
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        // Its foot is laid out from the window's foot, and the HEAD stand-in stands on it (`WindowPixels.reach`).
        anchors.bottomMargin: WindowPixels.reach(graphList)
        anchors.top: askBar.bottom
        // When the newest commit is itself a match, the graph steps down by the card's height so the search does not
        // cover it, and back once the top row stops matching (`GraphFind.findClears`), at the pace the question bar
        // pushes the list down.
        anchors.topMargin: findSeat.item !== null && findSeat.item.findClears ? findSeat.item.height : 0
        Behavior on anchors.topMargin {
            NumberAnimation { duration: Metrics.animStandardMs }
        }
        graphModel: graphArea.graphModel
        worktree: graphArea.worktree
        barOver: graphArea.barOver
        askShown: askBar.shown
        askTone: askBar.tone
        columns: metrics
        dividers: columnDividers
        findOn: findSeat.item !== null && findSeat.item.findOn
        chosenOids: graphArea.chosenOids
        chosenCount: graphArea.chosenCount
        stepsUnread: rowWalk.stepPending
        listKey: graphArea.listKey
        cardKey: graphArea.cardKey
        rowsHand: paneHand
        shield: headPin.pressArea
        // The arrows are answered here, where the history is walked (規約 §矢印で履歴を辿る). `isAutoRepeat` is the only
        // thing that tells a run apart from a press (`GraphRowWalk.noteStep`). Attached, so they stay at this use site:
        // inside `GraphList` they would need the walk handed in, and the walk already reads the list (`walk.view`). On
        // the list, not the pane: the find card is the list's sibling, and arrows typed there never reach the pane.
        Keys.onUpPressed: event => {
            event.accepted = graphArea.stepRow(-1, event.isAutoRepeat)
        }
        Keys.onDownPressed: event => {
            event.accepted = graphArea.stepRow(1, event.isAutoRepeat)
        }
        // Where a held arrow stopped (`GraphRowWalk.keyUp`): the key's own release, not the ones a repeat brings.
        Keys.onReleased: event => {
            if ((event.key === Qt.Key_Up || event.key === Qt.Key_Down) && !event.isAutoRepeat)
                graphArea.stepKeyUp()
        }
        // The menu key; Windows' Shift+F10 comes through the window (`Main.keyMenuAsked`).
        Keys.onMenuPressed: event => {
            event.accepted = graphArea.menuFromKeys()
        }
        onRowMenuRequested: (oidHex, chip) => graphArea.rowMenuOpenRequested(oidHex, chip)
        onChoiceMenuRequested: (oidHex, atRow, chip) => graphArea.choiceMenuOpenRequested(oidHex, atRow, chip)
        onRowSelected: (oidHex, atRow, modifiers) => graphArea.rowActivated(oidHex, atRow, modifiers)
        onRowSwitchRequested: (oidHex, chip) => graphArea.rowSwitchRequested(oidHex, chip)
        onCarriedOpenRequested: path => graphArea.carriedOpenRequested(path)
        onCarriedMenuRequested: (path, name) => graphArea.carriedMenuRequested(path, name)
        onRowRenameRequested: (oidHex, chip) => graphArea.rowRenameRequested(oidHex, chip)
        onChipExpandRequested: (oidHex, atRow, records, anchor) =>
            graphArea.chipExpandRequested(oidHex, atRow, records, anchor)
        onChipCollapseRequested: (oidHex, anchor) => graphArea.chipCollapseRequested(oidHex, anchor)
        onRowHoverRequested: (row, inside) => graphArea.rowHoverRequested(row, inside)
        onRowRewritten: row => graphArea.rowRewritten(row)
        onChipChanged: (oidHex, anchor) => graphArea.chipChanged(oidHex, anchor)
        onNamingSubmitted: (oidHex, name, mode) => {
            const kind = graphList.namingKind
            const id = graphArea.namingId
            const was = graphArea.namingOpenedWith
            // **A rename keeps its box until git answers**, as the left menu's does (`SidebarRowGestures.submitEdit`,
            // デザイン規約 §答えの要らない報せ).
            if (mode === "rename" && name !== "" && name !== was) {
                graphArea.namingWaiting = true
                graphArea.renameSubmitted(kind, id, name)
                return
            }
            graphArea.stopNaming()
            // An empty box is the way out of making a name, and so is a rename reaching here (it holds its opening
            // name).
            if (name === "" || mode === "rename")
                return
            if (mode === "tag")
                graphArea.createTagRequested(oidHex, name)
            else if (mode === "worktree")
                graphArea.createWorktreeRequested(oidHex, name)
        }
        onNamingCancelled: graphArea.stopNaming()
        onWheelPanned: delta => metrics.panTo(metrics.graphX - delta / 2)
    }
    /// Whether a middle-click autoscroll is under way, and whether it carries the lanes sideways as well (automation).
    readonly property alias autoScrolling: autoScroll.scrolling
    readonly property alias autoPanning: autoScroll.panning
    /// Starts autoscroll from a point in this pane's frame, and moves the pointer of one already under way — for the
    /// presses and the automation hook alike.
    function startAutoScroll(position) {
        // A wheel notch still in flight would pull against the drift for its last beat (`ScrollSend.halt`).
        graphList.haltSend()
        autoScroll.start(position)
    }
    function driftPointer(position) {
        autoScroll.drift(position)
    }
    /// The middle button came up. **Which exit that is was decided while it was down** (`MiddleAutoScroll.letGo`).
    function letGoAutoScroll() {
        autoScroll.letGo()
    }
    /// Whether the hand left the dead zone before letting go, and how many times the drift has been asked for a
    /// distance — automation only.
    readonly property alias autoTravelled: autoScroll.travelled
    readonly property alias autoTicks: autoScroll.ticks
    MiddleAutoScroll {
        id: autoScroll
        anchors.fill: parent
        // **Over the rows**: at the default z the anchor mark goes behind the history and shows only past the last
        // row. At the lane strip's z and below the dividers, as the stand-in is.
        z: 1
        // Sideways too only when pressed in the lane column; vertical from anywhere. The subject column is prose read
        // top to bottom, and there a hand's slight sideways wobble would slide the lanes out from under the reader.
        panFrom: graphArea.labelW
        panTo: graphArea.labelW + graphArea.graphColW
        canPan: graphArea.graphXMax > 0
        onDrifted: by => {
            graphList.contentY = graphList.clampY(graphList.contentY + by.y)
            if (by.x !== 0)
                metrics.panTo(metrics.graphX + by.x)
        }
    }
    GraphLanePan {
        id: lanePan
        columns: metrics
        view: graphList
    }
    /// The lane strip — automation-only exposure, like `view`: the one way in for a run's press on the lane column.
    readonly property alias lanePan: lanePan
    // The current branch's stand-in, riding whichever edge its own row went out of. **Over the lane strip and under the
    // dividers**: below the strip, its own lanes would answer with the row scrolling underneath; the dividers stay on
    // top, a draggable boundary being only a few pixels wide.
    GraphHeadPin {
        id: headPin
        z: 1
        graphModel: graphArea.graphModel
        view: graphList
        labelWidth: graphArea.labelW
        graphColWidth: graphArea.graphColW
        graphFullWidth: graphArea.graphFullW
        graphXOffset: graphArea.graphX
        // The list's own bar, which this lies on top of — the strip every hand laid over a list gives back
        // (`AppListView.barRoom`).
        barRoom: graphList.barRoom
        // **The modifiers come with it**: the stand-in is the row (デザイン規約 §複数のコミットを選ぶ) — dropped, a held
        // press would put the choice back down to one commit.
        // Its own press is a tap of the rows' gesture, as a row's is (`ReclickGesture.pressTaken`); its card's rows
        // take the finger themselves and come in at `pinPressed` alone.
        onActivated: (row, modifiers) => {
            graphList.pressTaken()
            graphArea.pinPressed(row, modifiers)
        }
        // Its chip unfolds through the rows' own door: the card is the one the page holds for every chip.
        onChipExpandRequested: (oidHex, atRow, records, anchor) =>
            graphArea.chipExpandRequested(oidHex, atRow, records, anchor)
        onChipCollapseRequested: (oidHex, anchor) => graphArea.chipCollapseRequested(oidHex, anchor)
        // Standing for another commit, or its chip's names changing, as a row the reread rewrote would say.
        onRewritten: graphArea.rowRewritten(headPin)
        onChipChanged: (oidHex, anchor) => graphArea.chipChanged(oidHex, anchor)
        hand: paneHand
        listKey: graphArea.listKey
    }
    /// The stand-in itself — automation-only exposure, like `view`.
    readonly property alias headPin: headPin

    // Draggable column dividers (labels | graph | message). The hand is in there; the two lines it raises are drawn
    // above, under the list. Over the lane pan, under the lane bar.
    GraphColumnDividers {
        id: columnDividers
        anchors.fill: parent
        z: 2
        columns: metrics
        blank: graphArea.blank
        onLabelDoubled: metrics.resetLabels(graphArea.maximisedShare())
        onGraphDoubled: metrics.resetLanes(graphArea.maximisedShare())
    }
    /// This pane's width in a maximised window with the side panes at a first launch's widths
    /// (`PageLayout.maximisedGraphWidth`); 0 for none, which reads as that window.
    property real maximisedWidth: 0
    /// How much of that window's pane this one has, never over 1 (`GraphColumnMetrics.resetLabels`).
    function maximisedShare() {
        return graphArea.maximisedWidth > 0 ? Math.min(1, graphArea.width / graphArea.maximisedWidth) : 1
    }
    /// The dividers themselves — automation-only exposure, like `view`: a run reads where a boundary stands to
    /// double-click it through the window's presses (_PGG_AUTO_ACT=divider-double).
    readonly property alias columnDividers: columnDividers
    /// Whether either divider is refusing, and where the hand is while it does (**scene coordinates**) — the page draws
    /// the badge, since a drag carries the hand out past this pane.
    readonly property alias refused: columnDividers.refused
    readonly property alias refusedAt: columnDividers.refusedAt
    /// Automation: the pointer resting on the graph divider at `y` (this pane's coordinates), and a drag carried out
    /// past one of the four bounds these two dividers have. A resting pointer is this pane's hand as well, which lights
    /// the row under it.
    function restDividerPointer(inside, y) {
        columnDividers.restDividerPointer(inside, y)
        paneHand.stir(inside ? columnDividers.dividerPoint : null)
    }
    function dragDividerPast(which) {
        columnDividers.dragDividerPast(which)
    }
    /// What is drawn: the automation hook reports the line and the badge themselves, so a column that cannot be
    /// resized but still promises a drag cannot pass.
    readonly property alias graphDividerShown: columnDividers.graphDividerShown
    readonly property alias graphDividerLineShown: dividerLines.graphShown
    /// Whether the badge the page draws for this pane is up — the pane's half of that answer.
    readonly property alias graphDividerRefuses: columnDividers.refused
    /// The line of whichever divider has the hand. A refused drag has to leave it drawn — the boundary still moves the
    /// other way — and only the pane knows which of the two lines is being asked about.
    readonly property bool refusedLineShown: columnDividers.labelDragging ? dividerLines.labelShown
        : dividerLines.graphShown
    /// Whether the pointer is anywhere in this pane; real hover and the automation hook write it alike. The hand is
    /// read on the pane itself (`HandWatch`), passively, so the rows', chips' and dividers' own hover does not take it
    /// away — on an item stacked over the list it would take the hover from every row under it
    /// (rules-refs/app-ui.md「ペイン全体の hover を測る handler はペイン自身に置く」). The rows read their light and
    /// their rest off it: what arrives under a still hand lights as the row under it, and opens nothing until the hand
    /// moves.
    property bool pointerInside: false
    HandWatch {
        id: paneHand
        onKnownChanged: graphArea.pointerInside = paneHand.known
    }
    // The rows moved under the hand: a scroll, and the list stepping down the pane for the find bar (its
    // `anchors.topMargin`). A row put at another row's place is its own to notice (`GraphRowDelegate.placeMoved`), as
    // is a reread that rewrites it in place (`onOid_hexChanged`). The view putting
    // itself back over its rows after a reread moved nothing under the hand (`GraphList.keepingRows`); laying out a
    // reread it does not take back moves them as the reread's (`GraphList.rereading`).
    Connections {
        target: graphList
        function onContentYChanged() {
            if (graphList.keepingRows)
                paneHand.rowsKept()
            else
                paneHand.rowsMoved(graphList.rereading)
        }
        function onYChanged() { paneHand.rowsMoved() }
    }
    /// Automation: the pointer resting in the pane, which is what puts the lane bar on screen at all
    /// (`_PGG_AUTO_ACT=graph-bar`).
    function restPointer(inside) { graphArea.pointerInside = inside }
    /// What is drawn and how brightly: the hooks report the bar itself, so a broken binding cannot pass.
    readonly property alias laneBarShown: laneBar.visible
    readonly property alias laneBarInk: laneBar.opacity
    // The lanes' horizontal bar, on the pane's bottom edge. **Its own `z`**: at the default it would go under the lane
    // strip and the dividers it has to sit on top of.
    GraphLaneBar {
        id: laneBar
        readonly property Translate pixelMove: Translate {
            id: laneBarMove
            y: WindowPixels.hang(laneBar)
        }
        anchors.bottom: parent.bottom
        transform: laneBarMove
        z: 2
        columns: metrics
        pointerInside: graphArea.pointerInside
        rangeHover: paneHand
    }
    // What stands in the middle while there is no history to draw.
    GraphEmptyState {
        anchors.fill: parent
        graphModel: graphArea.graphModel
        blank: graphArea.blank
        worktree: graphArea.worktree
        onOpenRepositoryRequested: graphArea.openRepositoryRequested()
    }
}
