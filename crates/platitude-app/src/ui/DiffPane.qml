pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.input
import platitude.ui.pixel
import platitude.ui.words

// Center pane, diff mode: one file's unified diff with per-file, per-hunk and per-line staging affordances, plus
// image / binary previews.
Rectangle {
    id: diffPane

    required property var diffModel
    // Whether the shown diff is a worktree file (stageable).
    property bool fromWorktree: false
    // Whether it is the staged side (flips the affordance wording).
    property bool staged: false
    /// A file git stopped on: `git add` still runs, but means "this is dealt with", and the words follow that.
    property bool conflicted: false
    /// A conflicted file's two stage letters (`UU`, `DU`, …) and what each side is called. On the conflicts git prints
    /// no patch for, they are all the pane can say.
    property string conflictChange: ""
    property string sideOurs: ""
    property string sideTheirs: ""
    /// Whether each side is the branch this worktree stands on, which that side says in its own colour (デザイン規約
    /// §ref の種別「現在のブランチは、名前が出る場所すべてで `textLink`」; `WorktreeModel.sideOursCurrent`).
    property bool sideOursCurrent: false
    property bool sideTheirsCurrent: false
    /// Each side's colour as an index into `Theme.graphLane` — the branch's own lane colour where it has one, and
    /// always two different ones (`encode::conflict_side_colors`).
    required property int sideColorOurs
    required property int sideColorTheirs
    // A write is running: staging buttons disable.
    property bool busy: false
    /// Why git would turn the whole-file stage word down for good, as the file's row's mark says it
    /// (`WipPane.stageWhy`); empty where nothing does (`DiffPaneHeader.refusedWhy`).
    property string stageRefusedWhy: ""
    /// Whether a discard of this file leaves something the discard record does not keep — before the first commit,
    /// or under a required LFS filter that cannot run (`GitFacts.discardUnrecorded`). `Discard hunk` is held in
    /// `danger` then, in `warning` otherwise (デザイン規約 §回数押し の色の表).
    property bool discardUnrecorded: false
    /// False for a file read out of another worktree, which reads the way a commit's file does (デザイン規約
    /// §別の worktree を読む): no whole-file word, no hunk or line seats. Not disabled — not offered: staging belongs
    /// to the worktree that holds the index.
    property bool writable: true
    /// The worktree the file was read from, where it is not this window's — said in the band before the path: while a
    /// diff is open nothing else on screen can say whose file it is.
    property string worktreeName: ""
    /// That worktree is the repository's own (`DiffPaneHeader.worktreeHome`).
    property bool worktreeHome: false
    /// Whether a part of this diff could be staged at all: this window's own file, a write it may make, not a new file —
    /// its one hunk is the whole file (デザイン規約 §diff の中のステージ) — nor a conflicted one, whose combined diff
    /// `git apply` refuses (and so does core, `stage::refuse_combined`). All keep the header's one word. The hunk and
    /// line tools stand wherever this holds — pressable but where `partsRefusedWhy` says otherwise.
    readonly property bool partsPossible: diffPane.fromWorktree && diffPane.writable && !diffPane.diffModel.isNewFile
                                          && !diffPane.combined
    /// Why the file goes whole where parts were possible: a gitlink or a file through Git LFS, a part of whose patch
    /// breaks what git stores, or a change of type, no part of which is a step of it (`DiffModel.wholeWhy`); `""`
    /// elsewhere.
    readonly property string wholeWhy: diffPane.partsPossible ? diffPane.diffModel.wholeWhy : ""
    /// Why the file keeps the hunk and line tools from a press, as their tip says it (`Words.wholeOnlyTip`; a write's
    /// wait the rows add, `DiffRowDelegate.toolsOffWhy`); `""` where it does not. They stand greyed where they would
    /// (デザイン規約 §無効), and the tip under the hand is the one place the file says it goes whole (user decision —
    /// ask before changing): a tool other files have, missing or dead with no reason, reads as a bug.
    readonly property string partsRefusedWhy: Words.wholeOnlyTip(diffPane.wholeWhy)

    // ---- one column or two ----------------------------------------
    /// Side by side (old left, new right) rather than one column (`DiffRowDelegate`). The model's: it
    /// lays the rows out, and the band's toggle asks the page to write it (`splitChosen`).
    readonly property bool split: diffPane.diffModel.split
    /// How wide the left column is; the right starts a hairline after it. The hairline is the row's, so the two
    /// columns share the rows' width to the pixel and a row is never a pixel wider than the list.
    readonly property real halfW: Math.floor((diffList.width - Theme.borderWidth) / 2)
    /// The band's toggle, forwarded: the page owns the choice.
    signal splitChosen(bool split)
    /// Automation: the toggle itself, so a run flips the view through the press a hand makes (`diff-split`).
    readonly property alias viewToggle: paneHeader.viewToggle

    // ---- a conflicted file's diff -----------------------------------
    /// This diff has more than one old side, so every row carries a marker
    /// column per side (`platitude_core::parse::diff`).
    readonly property bool combined: diffPane.diffModel.isCombined
    /// Whether the two sides are told apart by colour — always, on a conflicted file: where the graph has no two
    /// colours to lend, `encode::conflict_side_colors` completes the pair.
    readonly property bool sidesTold: diffPane.combined
    function sideColor(side) {
        const index = side === "ours" ? diffPane.sideColorOurs : diffPane.sideColorTheirs
        return Theme.graphLane[index % Theme.graphLane.length]
    }
    /// Automation (`conflict-sides`): how many rows each side is named on — the bands are too thin for a picture to
    /// answer. The model counts (`DiffModel.sideCount`).
    function sideTally() {
        const ours = diffPane.diffModel.sideCount("ours")
        const theirs = diffPane.diffModel.sideCount("theirs")
        return "combined=" + diffPane.combined + " told=" + diffPane.sidesTold
             + " both=" + (ours > 0 && theirs > 0) + " ours=" + ours + " theirs=" + theirs
    }

    /// A page right-click menu is standing: nothing behind it is hovered, or a row's marks would draw over the rows
    /// the menu is about (デザイン規約 §メニュー).
    property bool menuStanding: false

    signal closeRequested()
    /// Stage or unstage the whole file (direction follows `staged`).
    signal stageFileRequested()
    /// Stage or unstage one hunk (line < 0) or one line of it.
    signal stageSelectionRequested(int hunk, int line)
    /// Text the reader picked out of the rows, on its way to the clipboard (the page owns it).
    signal copyRequested(string text)
    /// A right-click on the text; the selection it acts on is already settled (`DiffTextSelect.askMenu`).
    signal codeMenuRequested()
    /// A place word in the pane's notes was pressed — the command log, from a diff git could not produce
    /// (`DiffFileNotices`); the page goes there (`RepoPage.tipLinkAsked`).
    signal linkAsked(string href)

    /// A press on one line's mark, and one on a heading's stage word (デザイン規約 §diff の中のステージ). Named so a run
    /// enters where each does — the mark exists only under a pointer, and a press on it cannot be injected (verify-ui).
    function stageLine(hunk, line) {
        diffPane.stageSelectionRequested(hunk, line)
    }
    function stageHunk(hunk) {
        diffPane.stageSelectionRequested(hunk, -1)
    }

    // ---- the find bar (`DiffFindBar`) ---------------------------------------------------------------------------
    /// Automation: the strip itself — null until first raised, or up front with [`keepBuilt`].
    readonly property var findBar: findSeat.item
    /// The strip built up front, for a caller that reads it before it opens (the harness, `RepoPage.keepBuilt`).
    /// False in every page a person opens: the strip is built by its first raising and kept, query and options and
    /// all (rules-refs/app-ui.md — the `WindowDialogSeat` line).
    property bool keepBuilt: false
    /// Whether the strip is up — false while it has never been built.
    readonly property bool findOpen: findSeat.item !== null && findSeat.item.open
    /// Ctrl+F while the diff is up (`RepoPage.startFind`): the strip comes up with the caret in it, the lines under
    /// the hand's selection in the box where there is one. Built here, then raised in the same turn — the build is
    /// synchronous.
    function startFind() {
        findSeat.active = true
        findSeat.item.raise(diffPane.diffModel.selActive ? diffPane.diffModel.selectionText() : "")
    }
    /// A press landed elsewhere (`RepoPage.releasePressedAway`) at `scenePos`: an empty strip goes, one with a line
    /// stays (the graph's rule, §コミットを探す). "Empty" is the model's answer: no query stands (`findSearching`)
    /// and none was refused (`findError`) — a refused line is a typed one.
    function dropEmptyFind(scenePos) {
        if (!diffPane.findOpen || diffPane.diffModel.findSearching || diffPane.diffModel.findError !== ""
                || findSeat.item.holds(scenePos))
            return
        findSeat.item.dropAway()
    }
    /// Searches again — the strip coming or going, every keystroke, every option — and goes to where it lands: the
    /// first hit from the top of the view, the view moving only where that hit is off screen. Every keystroke walks
    /// the rows in memory, no git. Asked by the strip, which hands itself over.
    function runFind(findBar) {
        diffPane.diffModel.setFind(findBar.open ? findBar.query : "",
                                   findBar.matchCase, findBar.wholeWord, findBar.regex)
        diffPane.goToHit(diffPane.diffModel.findFrom(diffList.firstVisibleRow()))
    }
    function findNext() { diffPane.goToHit(diffPane.diffModel.findNext()) }
    function findPrevious() { diffPane.goToHit(diffPane.diffModel.findPrevious()) }
    /// Puts the view on `row` only when the row is off screen (§コミットを探す, the same rule).
    function goToHit(row) {
        if (row < 0 || diffList.rowOnScreen(row))
            return
        // A wheel notch still in flight was aimed elsewhere (`ScrollSend.halt`).
        diffList.haltSend()
        diffList.positionViewAtIndex(row, ListView.Center)
    }
    // The rows were laid out again under a standing query (another file, one column or two): the model searched
    // them already (`DiffModel::refind`); this end stands on the first hit without moving the view. The view has no
    // rows yet to say which is its first (`firstVisibleRow` answers 0), and its own scroll restore is still to land.
    // **A property, not a `Connections` on the model**: the model's every property notifies on its one `changed`,
    // so a handler there runs on every search and, asking the model, calls itself without end (`RangeError: Maximum
    // call stack`; rules-refs/app-ui.md「モデルの値の変化は property で受ける」).
    readonly property int rowsGen: diffPane.diffModel.rowsGen
    onRowsGenChanged: {
        // The rows laid out again are rows moved under the hand (`diffHand`) — but for the file read again, whose rows
        // that stayed the pane puts back under the hand (`rowKeep`).
        if (!rowKeep.busy)
            diffHand.rowsMoved()
        if (diffPane.findOpen)
            diffPane.diffModel.findFrom(diffList.firstVisibleRow())
    }
    // The pane went (the diff closed under the strip): the strip goes with it, and so do the marks. Qt keeps active
    // focus on an invisible box otherwise.
    onVisibleChanged: {
        if (!diffPane.visible && findSeat.item !== null)
            findSeat.item.dropAway()
    }
    /// Where the pointer is. **The pane works out which row it is over, not the rows** — right after a rebuild a row's
    /// hover is not to be trusted (rules-refs/app-ui.md「行を作り直した直後は、行の hover を当てにしない」), and every
    /// write rebuilds the rows under the hand: asked of the row, the next `+` could wait for the mouse to be wiggled
    /// after one line is staged — no run of presses. Asked on three triggers: this
    /// handler's point, the list's `contentY`, and `pointedRowWait` once replaced rows are laid out. **On the pane**:
    /// laid over the rows, a `HoverHandler` takes their hover away.
    HoverHandler {
        id: panePointer
        onPointChanged: diffPane.settlePointedRow()
        // Leaving clears the mark here, not in `settlePointedRow`, so the row a headless run named stands.
        onHoveredChanged: {
            if (panePointer.hovered)
                diffPane.settlePointedRow()
            else
                diffPane.showLineTools(-1, -1)
        }
    }
    // Every press in this pane: the hand is here now, so the arrows are (`DiffRowWalk.handArrived`). A `PointHandler`
    // takes only passive grabs, so the buttons, the bars and the rows' marks underneath keep working.
    //
    // **On a sheet in front of everything** (rules-refs の「画面全体の入力観測」の行): on the pane itself it hears no
    // press — the list (a `Flickable`) and the text hand take them all first. A bare `Item`, so the rows keep their
    // hover (a `HoverHandler` here would take it).
    Item {
        id: pressDoor
        anchors.fill: parent
        z: 100
        PointHandler {
            acceptedButtons: Qt.AllButtons
            onActiveChanged: {
                if (active)
                    diffPane.handArrived()
            }
        }
    }
    /// Automation: whether that sheet is still in front of everything this pane draws — a run cannot inject a press
    /// (verify-ui; `diff-select` reports it as `door=`). **Strictly above; a tie reads false** (one more declaration
    /// would put it behind). `childAt` cannot answer this: it walks the children in declaration order and ignores `z`,
    /// so it names the last-declared sibling at a point the topmost one covers.
    function doorOnTop() {
        const kids = diffPane.children
        for (let i = 0; i < kids.length; i++) {
            if (kids[i] !== pressDoor && kids[i].visible && kids[i].z >= pressDoor.z)
                return false
        }
        return true
    }
    /// Names the row the pointer is over, or none, and whether it is on the row's press
    /// (`DiffRowDelegate.overPress`). Anywhere in a hunk wakes its heading's two words (`DiffRowDelegate.pointedAt`);
    /// on either word, the hunk's body lights.
    function settlePointedRow() {
        // A menu is what the pointer is over now; the row it was opened on is behind it.
        if (diffPane.menuStanding) {
            diffPane.showLineTools(-1, -1)
            return
        }
        if (!panePointer.hovered)
            return
        const at = diffPane.mapToItem(diffList, panePointer.point.position)
        const row = at.y >= 0 && at.y <= diffList.height
                  ? diffList.itemAt(at.x + diffList.contentX, at.y + diffList.contentY)
                  : null
        if (!row) {
            diffPane.showLineTools(-1, -1)
            return
        }
        // The row answers which of its lines the point is over — side by side it has two (`pointedAt`).
        const aim = row.pointedAt(at.x)
        diffPane.showLineTools(aim[0], aim[1], row.overPress(diffPane.mapToItem(row, panePointer.point.position)))
    }
    // A menu standing takes the marks away there and then: the pointer has not moved, so nothing else would ask again.
    onMenuStandingChanged: diffPane.settlePointedRow()
    /// The hand over the rows (`HandWatch`), told as they move under it — a scroll, a find landing off screen, the code
    /// sent sideways, the rows laid out again (another file, one column or two, a write landing) — so the tip of a
    /// line's mark does not come out on a line brought under a still hand (`TipAsk.hand`, through
    /// `diffList.rowsHand`). On the pane, beside `panePointer`: a passive handler, which takes no row's hover.
    HandWatch {
        id: diffHand
    }
    readonly property alias hand: diffHand
    /// The row under the hand, kept where it was through a read of the same file (`RowKeep`) — a write of this
    /// window's, an edit from outside: the model moves only the rows that changed (`DiffModel.rowsArriving` …
    /// `rowsArrived`), and the lines written in or taken out above the hand's are taken back by the scroll, as far as
    /// it goes.
    readonly property RowKeep rowKeep: RowKeep {
        id: rowKeep
        hand: diffHand
        views: [diffList]
    }
    Connections {
        target: diffPane.diffModel
        function onRowsArriving() { rowKeep.arriving() }
        function onRowsArrived() { rowKeep.arrived() }
    }
    Connections {
        target: codeScroll
        function onOffsetChanged() { diffHand.rowsMoved() }
    }
    // After the rows are replaced: on the frame they land the list has not laid them out — the scroll restore's wait
    // (`DiffScrollPlace`).
    FrameLater {
        id: pointedRowWait
        onTriggered: diffPane.settlePointedRow()
    }
    // The keyboard and the reading position live in `DiffRowWalk`; callers read them off this pane's forwards.
    DiffRowWalk {
        id: rowWalk
        view: diffList
    }
    function handArrived() { rowWalk.handArrived() }
    function stepRows(delta) { return rowWalk.stepRows(delta) }
    readonly property alias atEnd: rowWalk.atEnd
    /// Automation only: the list itself, for a run that reads where the view stands (as `GraphPane.view` is).
    readonly property alias view: diffList

    /// Throw one hunk away — unstaged side only, consented to by holding the heading's button (デザイン規約 §その他の操作).
    signal discardHunkRequested(int hunk)

    /// Automation: hold the first hunk's discard button to its end. Answers whether the press went in: not before the
    /// row is there, nor on a button waiting on git.
    function completeHold() {
        const row = diffList.itemAtIndex(0)
        return row !== null && row.discardButton !== null && row.discardButton.completeHold()
    }

    // ---- the row the pointer is over ----
    // Written by `settlePointedRow`, and by a run naming a row as though the pointer were on it — hover cannot be
    // injected (verify-ui).
    property int hoverHunk: -1
    property int hoverLine: -1
    /// …and whether it is on that row's press. A run naming a row leaves it off: the hand it stands in for is on the
    /// row, not on its press.
    property bool hoverPress: false
    function showLineTools(hunk, line, press = false) {
        diffPane.hoverHunk = hunk
        diffPane.hoverLine = line
        diffPane.hoverPress = press
    }
    /// Automation: the sideways offset and its limit, whether the bar is out, and the two ways of moving it — a middle
    /// button cannot be injected (verify-ui).
    readonly property alias codeAt: codeScroll.offset
    readonly property alias codeMax: codeScroll.maxOffset
    /// The longest line as measured (`DiffTextMetrics.codeW`) — how far the lines reach, where `codeMax` is what is
    /// left once the room is taken.
    readonly property alias codeMeasured: metrics.codeW
    /// What the rows themselves came to (`DiffReach.rowsWidth`) — whether a row wanted more than the measured pick.
    readonly property alias codeDrawn: reachTally.rowsWidth
    /// Which row that width was filed under (`DiffReach.widestRow`). Delegates are reused, and a width filed under the
    /// wrong row looks right while nothing on screen is that wide.
    readonly property alias codeWidestRow: reachTally.widestRow
    /// Automation: where the built rows' ink ends on the right, in the list's coordinates (`code-grow`). `codeMax`
    /// cannot answer this — it derives from the reach's own width, so a reach measured past every line's end agrees
    /// with itself. Rows the list has not built answer nothing.
    function codeInkRight() {
        let right = 0
        for (let i = 0; i < diffList.count; i++) {
            const row = diffList.itemAtIndex(i)
            if (row)
                right = Math.max(right, row.inkRightIn(diffList))
        }
        return right
    }
    readonly property alias codeBarShown: codeScroll.barShown
    readonly property alias codeHandOn: codeScroll.handScrolling
    function sendCode(dx) { codeScroll.shift(dx) }
    function startCodeHand(position) { codeScroll.startHand(position) }
    function driftCodeHand(position) { codeScroll.driftHand(position) }

    // ---- the text the reader picked out -------------------------------
    /// What `Copy` and Ctrl+C put on the clipboard (デザイン規約 §diff の中身をコピーする). An empty selection sends
    /// nothing and answers false, which lets the key fall through.
    function copySelection() {
        const text = diffPane.diffModel.selectionText()
        if (text === "")
            return false
        diffPane.copyRequested(text)
        return true
    }
    /// The menu key on the diff (デザイン規約 §メニュー のキーボード): the selection's menu, as a right-click inside the
    /// selection raises it, standing under the selection's moving end (`DiffTextSelect.endPlace`). Nothing selected,
    /// nothing opens; nor while the rows do not hold the keyboard (`KeyMenu.answer` comes here from anything inside
    /// the pane). Says whether the selection was asked.
    function menuFromKeys() {
        if (!diffList.activeFocus || !diffPane.diffModel.selHasNew && diffPane.diffModel.selRemoved === 0)
            return false
        const place = textPick.endPlace()
        if (place === null)
            return false
        KeyMenu.ask(place, () => diffPane.codeMenuRequested())
        return true
    }
    /// Automation: the text hand without a pointer (verify-ui), through the same three functions the `MouseArea`'s
    /// handlers call, so a run cannot pass while they do something else. `side`: 0 for the rows' own lines, 1 for the
    /// right of a split row.
    function pickText(side, fromRow, fromAt, toRow, toAt) {
        textPick.pressText(side, fromRow, fromAt)
        textPick.dragText(toRow, toAt)
        textPick.releaseText()
    }
    /// Automation: the hand itself, for runs that go in by pixel — the ground under the last row only a coordinate
    /// can name (`diff-sweep`).
    readonly property alias textHand: textPick
    /// Automation: whether the band's word takes a press (`DiffPaneHeader.stageOffered`), and whether a hunk or a line
    /// puts a seat out — both false on another worktree's file (`carried-read`).
    readonly property alias stageOffered: paneHeader.stageOffered
    readonly property bool piecesOffered: diffPane.partsPossible
    /// Automation: the band's own hand, which drags over the path from the air beside it (`diff-band-sweep`).
    readonly property alias headerHand: paneHeader.pad
    /// Automation: whether that band ran out of room for the path — the half a picture of a wide pane cannot answer.
    readonly property alias headerCut: paneHeader.cut
    /// Automation: how far apart the band's caption and its path stand, baseline to baseline, the caption and
    /// `Stage file`, and the same for the first heading's two words (-1 until that row is built), and how far those
    /// words' buttons reach past their row — `_PGG_AUTO_ACT=hunk-tools`.
    function captionApart() { return paneHeader.captionApart() }
    function stageApart() { return paneHeader.stageApart() }
    function hunkWordsApart() {
        const row = diffList.itemAtIndex(0)
        return row !== null ? row.hunkWordsApart() : -1
    }
    function hunkToolsSpill() {
        const row = diffList.itemAtIndex(0)
        return row !== null ? row.hunkToolsSpill() : -1
    }
    /// Automation: the right-click at a place in one column's text, where the menu's answer is settled.
    function askCodeMenu(side, row, at) { textPick.askMenu(side, row, at) }
    /// Automation: the first row holding a removed line, or -1 — what the menu's second word is about. Side by side
    /// it is the left of its row.
    function firstRemovedRow() {
        for (let i = 0; i < diffList.count; i++) {
            const row = diffList.itemAtIndex(i)
            if (row && row.kind === "del")
                return i
        }
        return -1
    }
    /// Automation: the first row standing at a gap whose opener opens it `way` (`down` / `up`), or -1 (`gap-up` /
    /// `gap-down`).
    function gapRow(way) {
        for (let i = 0; i < diffList.count; i++) {
            const row = diffList.itemAtIndex(i)
            if (row && row.gapped && row.opens === way)
                return i
        }
        return -1
    }
    /// Automation: presses row `row`'s opener through its own `clicked`, the handler a hand's press runs
    /// (verify-ui「注入はハンドラ本体そのものへ入れる」), where it opens `way`; says whether there was one to press.
    function pressGapOpener(row, way) {
        const item = diffList.itemAtIndex(row)
        const opener = item ? item.gapOpener(way) : null
        if (!opener)
            return false
        opener.clicked()
        return true
    }
    /// Automation: the first row read across — a removed line with the added one that replaced it on its right — or
    /// -1 (`diff-split`).
    function firstPairedRow() {
        for (let i = 0; i < diffList.count; i++) {
            const row = diffList.itemAtIndex(i)
            if (row && row.kind === "del" && row.pair_kind === "add")
                return i
        }
        return -1
    }
    /// Automation: how many rows wear the selection, and what the two menu rows would take. Side by side a row wears
    /// it on one column, never both (`DiffModel::selection`).
    function pickTally() {
        let washed = 0
        for (let i = 0; i < diffList.count; i++) {
            const row = diffList.itemAtIndex(i)
            if (row && (row.sel || row.pair_sel))
                washed++
        }
        return "new=" + diffPane.diffModel.selHasNew
             + " removed=" + diffPane.diffModel.selRemoved
             + " washed=" + washed
    }

    // ---- the view's place in a diff that is about to be rebuilt -------
    DiffScrollPlace {
        id: scrollPlace
        view: diffList
    }
    function holdScroll() { scrollPlace.hold() }
    function restoreScroll() { scrollPlace.restore() }
    function dropScroll() { scrollPlace.drop() }
    /// Automation: read the view away from the top, so that a rebuild can be seen to put it back where it was.
    function scrollTo(y) { scrollPlace.scrollTo(y) }

    /// The first line of a hunk that a partial write can act on, or -1. Lines are numbered through the hunk's context,
    /// so line 0 is usually unchanged — a patch of it is empty and core refuses it.
    function firstChangedLine(hunk) {
        for (let i = 0; i < diffList.count; i++) {
            const row = diffList.itemAtIndex(i)
            if (!row || row.hunk !== hunk)
                continue
            if (row.kind === "add" || row.kind === "del")
                return row.line
            // Side by side, an added line nothing was removed for stands on the right of a row with an empty left.
            if (row.pair_kind === "add")
                return row.pair_line
        }
        return -1
    }

    /// Automation: whether the read is over and came back with something to look at — rows with their settled
    /// colours, which come after the rows (`DiffModel.coloured`; every read with rows gets them, plain where nothing
    /// is known of the language), or a picture, a binary or an embedded repository, which have none. Line-level verbs
    /// wait on `firstChangedLine` instead (true only once the list has built the rows).
    function diffSettled() {
        const m = diffPane.diffModel
        if (m.loading)
            return false
        // The gaps' openers come behind the rows, and the colours of lines opened in them behind the press
        // (`DiffModel.gapsSettled`).
        if (diffList.count > 0)
            return m.coloured && m.gapsSettled
        // `embedded` never becomes rows: git will not open a nested repository, so the pane shows a line about it
        // (`DiffFileNotices`); nor does a read of headers alone, nor a conflict with one side left (git prints no
        // patch, and the pane says what each side did), nor a read git could not make (the pane says so). Each one left
        // out here is a verb opening such a diff that waits to its watchdog.
        return m.isBinary || m.previewKind !== "" || m.embedded || fileNotices.headersOnly || m.unmerged || m.unread
    }
    /// Automation: a settled read is not yet a picture on screen — the decode is asynchronous
    /// (`DiffFileNotices.picturesSettled`).
    readonly property bool picturesSettled: fileNotices.picturesSettled
    /// Automation: the lines over the rows as they stand (`DiffFileNotices.modeShown` and its neighbours).
    readonly property alias notices: fileNotices
    readonly property int picturesShown: fileNotices.picturesShown

    // The widths the rows are laid out from, measured off rulers that are never drawn.
    DiffTextMetrics {
        id: metrics
        diffModel: diffPane.diffModel
        partial: diffPane.partsPossible
        split: diffPane.split
    }
    /// Where a place in a row's line is drawn and which place a point is over, asked of the line laid out. One for the
    /// pane: a ruler handed a line answers about it in the same statement.
    LineRuler {
        id: lineRuler
        // The rows' own format and size (`markup::styled`, `DiffRowDelegate`): in any other, the ruler measures a line
        // this pane never draws.
        textFormat: TextEdit.RichText
        font.pixelSize: Theme.fontCode
    }
    /// How far this diff reaches sideways: the lines the model picked, measured before any row exists, and the rows
    /// themselves as they are laid out.
    readonly property DiffReach reachTally: DiffReach {
        id: reachTally
        rowsGen: diffPane.diffModel.rowsGen
        measured: metrics.codeW
        // A different file starts over, as `DiffCodeScroll`'s offset does on the same word; the same file read again
        // keeps its reach.
        file: diffPane.diffModel.title
    }

    color: Theme.bgSurface
    ColumnLayout {
        anchors.fill: parent
        spacing: 0
        DiffPaneHeader {
            id: paneHeader
            Layout.fillWidth: true
            title: diffPane.diffModel.title
            tallyPlus: diffPane.diffModel.tallyPlus
            tallyMinus: diffPane.diffModel.tallyMinus
            tallyPlusCut: diffPane.diffModel.tallyPlusCut
            tallyMinusCut: diffPane.diffModel.tallyMinusCut
            fromWorktree: diffPane.fromWorktree
            staged: diffPane.staged
            conflicted: diffPane.conflicted
            busy: diffPane.busy
            refusedWhy: diffPane.stageRefusedWhy
            writable: diffPane.writable
            worktreeName: diffPane.worktreeName
            worktreeHome: diffPane.worktreeHome
            split: diffPane.split
            onStageFileRequested: diffPane.stageFileRequested()
            onCloseRequested: diffPane.closeRequested()
            onSplitChosen: split => diffPane.splitChosen(split)
        }
        // Under the band, over everything the pane says about the file: the rows step down for it.
        // Shown with the strip: closed, the strip is hidden and the column gives it no room, which a seat holding a
        // closed strip at its height would take.
        Loader {
            id: findSeat
            Layout.fillWidth: true
            visible: diffPane.findOpen
            active: diffPane.keepBuilt
            sourceComponent: DiffFindBar {
                id: findBar
                searching: diffPane.diffModel.findSearching
                matches: diffPane.diffModel.findCount
                atMatch: diffPane.diffModel.findAt
                loaded: diffList.count
                error: diffPane.diffModel.findError
                // The model searches what the strip holds: its lines while it is up, nothing once it is down (the marks
                // come off with it).
                onOpenChanged: diffPane.runFind(findBar)
                onQueryChanged: diffPane.runFind(findBar)
                onOptionsChanged: diffPane.runFind(findBar)
                onNextRequested: diffPane.findNext()
                onPreviousRequested: diffPane.findPrevious()
                // Closed by its `✕` or Escape: the keyboard goes back to the rows (the graph's rule, §矢印で履歴を辿る
                // 「閉じる所作が返している」).
                onDismissed: rowWalk.handArrived()
            }
        }
        // What the pane says about the file itself, and the picture that stands in for one no rows can show.
        DiffFileNotices {
            id: fileNotices
            Layout.fillWidth: true
            Layout.fillHeight: diffPane.diffModel.previewKind === "image"
            diffModel: diffPane.diffModel
            rowCount: diffList.count
            conflictChange: diffPane.conflictChange
            sideOurs: diffPane.sideOurs
            sideTheirs: diffPane.sideTheirs
            oursCurrent: diffPane.sideOursCurrent
            theirsCurrent: diffPane.sideTheirsCurrent
            sidesTold: diffPane.sidesTold
            oursColor: diffPane.sideColor("ours")
            theirsColor: diffPane.sideColor("theirs")
            nameCap: diffPane.width / 3
            onLinkAsked: href => diffPane.linkAsked(href)
        }
        AppListView {
            id: diffList
            Layout.fillWidth: true
            Layout.fillHeight: true
            // The sideways bar's strip below the last row; none where there is nowhere sideways to go. Laid out from
            // the window's foot, the strip and the bar under it with it (`WindowPixels.reach`).
            Layout.bottomMargin: codeScroll.barRoom + WindowPixels.reach(diffList)
            // The middle button is the pane's: its hand goes sideways as well, over the hand that picks the text
            // (`DiffCodeScroll`).
            ownsHand: false
            model: diffPane.diffModel
            rowsHand: diffHand
            // The rows the write asked for have landed. The filled half only — a reset shows up here as zero first. A
            // read of the same file is the pane's to tell the hand of (`rowKeep`).
            onCountChanged: {
                if (!rowKeep.busy)
                    diffHand.rowsMoved()
                if (count > 0) {
                    diffPane.restoreScroll()
                    pointedRowWait.restart()
                }
            }
            // A row moving under a pointer standing still is the same question as the pointer moving over the rows.
            onContentYChanged: {
                if (!rowKeep.busy)
                    diffHand.rowsMoved()
                diffPane.settlePointedRow()
            }
            onYChanged: if (!rowKeep.busy) diffHand.rowsMoved()
            // An image with no text rows hands its space to the preview (SVG edits keep both).
            visible: diffPane.diffModel.previewKind !== "image" || count > 0
            /// How far down the view can go, and the one clamp every hand that sends it shares (`DiffRowWalk`).
            /// One expression: a second would drift apart once only one was fixed. It overrides `AppListView.clampY`.
            readonly property real maxY: Math.max(0, contentHeight - height)
            function clampY(y) {
                return Math.max(0, Math.min(y, diffList.maxY))
            }
            /// One notch, sent — and the way in for a run, since a wheel cannot be injected (verify-ui スキル).
            function sendRows(pixels) {
                send.glideTo(diffList.clampY(send.at - pixels))
            }
            /// Something else is moving the view: the notch in flight loses it (`ScrollSend.halt`).
            function haltSend() {
                send.halt()
            }
            /// The row at the top of the view, and whether `row` is on screen (as `GraphList`'s at rest — a notch in
            /// flight is read where it stands): where a search starts, and the one test of whether a hit needs the
            /// view moved.
            function firstVisibleRow() {
                const row = diffList.indexAt(0, diffList.contentY + 1)
                return row >= 0 ? row : 0
            }
            function rowOnScreen(row) {
                const bottom = diffList.indexAt(0, diffList.contentY + diffList.height - Theme.rowHeight)
                return row >= diffList.firstVisibleRow() && (bottom < 0 || row <= bottom)
            }
            readonly property ScrollSend send: ScrollSend {
                id: send
                view: diffList
            }
            // The bar's arrows and track glide their steps on this same send (`AutoScrollBar.stepSend`).
            Binding {
                target: diffList.ScrollBar.vertical
                property: "stepSend"
                value: send
            }
            // The arrows are answered below (`DiffRowWalk`): Qt's own key navigation would scroll to a
            // `currentIndex` nothing here follows.
            keyNavigationEnabled: false
            // The one key this pane answers that is not a step; `StandardKey`, so the platform's copy is what matches.
            // Qt offers this handler only what the arrow handlers below leave unaccepted.
            Keys.onPressed: event => {
                if (event.matches(StandardKey.Copy))
                    event.accepted = diffPane.copySelection()
            }
            Keys.onUpPressed: event => event.accepted = diffPane.stepRows(-1)
            Keys.onDownPressed: event => event.accepted = diffPane.stepRows(1)
            // The menu key; Windows' Shift+F10 comes through the window (`Main.keyMenuAsked`).
            Keys.onMenuPressed: event => event.accepted = diffPane.menuFromKeys()
            // Mouse wheels send `Metrics.wheelRows` rows per notch, as every other surface does; touchpads keep
            // Flickable's own panning. Flickable's own wheel is a pseudo-flick, duller than every other surface. No
            // wheel can be injected, so headless says this only as a regression (`diff-file` / `keep-place` still
            // pass).
            WheelHandler {
                acceptedDevices: PointerDevice.Mouse
                onWheel: event => {
                    // Sending the rows is the hand arriving here without a press to say so (`DiffRowWalk.handArrived`).
                    diffPane.handArrived()
                    diffList.cancelFlick()
                    // A sideways component (tilt wheel, touchpad) is answered wherever the pointer is (the graph's
                    // rule, `GraphColumnMetrics.graphX`).
                    if (event.angleDelta.x !== 0)
                        codeScroll.shift(-event.angleDelta.x / 2)
                    diffList.sendRows((event.angleDelta.y / 120) * Metrics.wheelRows * Theme.rowHeight)
                }
            }
            delegate: DiffRowDelegate {
                id: diffRow
                rowWidth: diffList.width
                rowsGen: diffPane.diffModel.rowsGen
                onRowDrawn: (row, drawn) => reachTally.noteRow(row, drawn)
                codeX: codeScroll.offset
                charW: metrics.charW
                ruler: lineRuler
                seatW: metrics.seatW
                partial: diffPane.partsPossible
                refusedWhy: diffPane.partsRefusedWhy
                staged: diffPane.staged
                busy: diffPane.busy
                discardUnrecorded: diffPane.discardUnrecorded
                numberW: metrics.numberW
                sidesTold: diffPane.sidesTold
                oursColor: diffPane.sideColor("ours")
                theirsColor: diffPane.sideColor("theirs")
                hoverHunk: diffPane.hoverHunk
                hoverLine: diffPane.hoverLine
                hoverPress: diffPane.hoverPress
                split: diffPane.split
                halfW: diffPane.halfW
                onLineStageRequested: (hunk, line) => diffPane.stageLine(hunk, line)
                onDiscardRequested: hunk => diffPane.discardHunkRequested(hunk)
                onStageHunkRequested: hunk => diffPane.stageHunk(hunk)
                // No read and no write: the lines come in where they stand (`DiffModel.openGap`).
                onGapOpenRequested: (hunk, way) => diffPane.diffModel.openGap(hunk, way)
            }
        }
    }
    // The hand that picks the text out of the rows. Declared after the body so it stands over them, and before the
    // scroll below so that the bar along the bottom edge and the middle-click hand keep their own presses.
    DiffTextSelect {
        id: textPick
        view: diffList
        diffModel: diffPane.diffModel
        gutterW: metrics.gutterW
        split: diffPane.split
        halfW: diffPane.halfW
        barRoom: diffList.barRoom
        codeX: codeScroll.offset
        ruler: lineRuler
        // Through the one clamp and the one shift every hand that sends this pane uses.
        onScrollWanted: by => {
            diffList.contentY = diffList.clampY(diffList.contentY + by.y)
            codeScroll.shift(by.x)
        }
        onMenuWanted: diffPane.codeMenuRequested()
    }
    // The hand that sends the rows sideways and up and down, and the sideways bar. Declared after the body so it
    // stands over the rows, and beside the list (`DiffCodeScroll` says why).
    DiffCodeScroll {
        id: codeScroll
        anchors.fill: parent
        view: diffList
        paneHand: panePointer
        file: diffPane.diffModel.title
        // The reach, plus the pane's own gap past the longest line's last character.
        codeWidth: reachTally.width > 0 ? reachTally.width + Theme.spaceSm : 0
        // Side by side the room is a column's, not the row's: one offset sends both — a pair is read across at the same
        // columns, and sent apart the pairs break — so the reach is the wider of the two and the narrower right one
        // runs out first.
        roomWidth: Math.max(0, (diffPane.split ? diffList.width - diffPane.halfW - Theme.borderWidth : diffList.width)
                               - metrics.gutterW)
    }
}
