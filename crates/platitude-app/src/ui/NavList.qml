pragma ComponentBehavior: Bound

import QtQuick
// For the attached ScrollBar alone (rules-refs/app-ui.md carries what an unimported one answers).
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.input
import platitude.ui.nav

// One sidebar section's scrolling list under its fixed NavHeader.
AppListView {
    id: navList
    property var sectionModel
    property bool expanded: true
    property string kindHint: "branch"
    /// REMOTES only: the remote names (`RepoTab.remoteNames`), the one pushes go to, and the one both origin keys
    /// name (`RepoTab.markedOrigin`). Held here, since rows are recycled (デザイン規約 §リモートを書き留める).
    property var remoteNames: []
    property string markedRemote: ""
    property string originRemote: ""
    /// Take the panel's spare height. Only the rail's peek wants it, alone in its panel; in the sidebar the ground
    /// at the column's foot takes it (SidebarPane).
    property bool stretch: false
    /// The sidebar's row gestures, which outlive the delegates and span sections — handed by every list here (the
    /// sections and the rail's peek). Null skips every call below.
    property var gestures: null
    /// The panel's hand (`HandWatch`), which the rows read their light and their rest off — handed by every list here
    /// (the sections and the rail's peek). Null, a list standing on its own, leaves the rows to Qt's hover.
    property HandWatch paneHand: null
    // The same hand for the tips the rows put out (`TipAsk.hand`).
    rowsHand: navList.paneHand
    /// Whether rows open their facts under themselves (`NavRowFacts`), and the section that knows which worktree
    /// has a branch out (`worktreeHolding`). Separate, since the WORKTREES list opens rows but has nothing to ask it.
    property bool offersFacts: false
    property var worktreesModel: null
    /// BRANCHES, for rows that speak of another's branch: a worktree's held branch, and the local branch reading
    /// a remote-tracking one (デザイン規約 §左メニューの所作). Null elsewhere.
    property var branchesModel: null
    /// TAGS only: the remote tag rows act on (`RepoTab.defaultRemote`), which an open tag row reads the others
    /// against (デザイン規約 §左メニューの所作 の TAGS の段).
    property string pushRemote: ""
    /// The row holding a seat under itself for the current branch's stand-in — the folded folder it is behind
    /// (`HeadPinRow.seatedUnder`) — or -1. BRANCHES only.
    property int pinSeatRow: -1
    /// The pointer's stand-in for headless (_PGG_AUTO_ACT=nav-tip); -1 points at no row.
    property int pointedTipRow: -1
    /// Where a row's open name box is drawn: outside this list, which clips, so the box can pass the pane's edge.
    /// Two out, not one — the sections' column is a layout and would give a box parented into it a row of its own.
    /// None without gestures (no box ever opens); settable to keep the box in its seat.
    property Item boxLayer:
        navList.gestures && navList.parent ? navList.parent.parent : null
    /// Where this list stands in that layer: its top-left, before the rows scroll.
    readonly property point boxListAt: Qt.point((navList.parent ? navList.parent.x : 0) + navList.x,
                                                (navList.parent ? navList.parent.y : 0) + navList.y)

    /// A row's click, to the commit it names (`NavItemDelegate.ordinaryClick`), with what keeps that off the graph
    /// (`NavSectionModel.hiddenKeyOf`), empty where nothing does.
    signal refActivated(string oidHex, string hiddenKey)
    signal fileActivated(string bucket, string path, string origPath)
    signal refMenuRequested(string kind, string name, string full, string oidHex, string aim)
    /// Right-click on the row a remote itself stands on.
    signal remoteMenuRequested(string name)

    /// A row's key across sections and rebuilds: the section keeps equal names apart, and no ref name holds a colon.
    function keyOf(full, name) {
        return navList.kindHint + ":" + (full !== "" ? full : name)
    }

    // ---- the keyboard ------------------------------------------------
    // A click on a row brings the keyboard here (user decision — ask before changing) — a folder row and a press on an
    // open row's lines included — where it answers the menu key / Shift+F10 on the row clicked last
    // (`SidebarRowGestures.activeKey`, the `bgSelected` row) with that row's own right-click menu, never the menu a
    // line naming a remote would give. Nothing here walks the rows, so the arrows go nowhere — to walk the graph, press
    // the graph (規約 §矢印で履歴を辿る「キーボードの居場所は手が決める」): Qt's own key navigation would move
    // `currentIndex` and tell nobody. **The sticky stand-in takes no keyboard** (`HeadPinRow`): it is a way to a place
    // only, with no menu, and a press does not light it. A right-click takes none either: the keyboard goes back where
    // it was when the menu closes. The folded rail's opened list works the same, but closing it takes the row clicked
    // last with it, and the keyboard goes back to where it was before the list opened.
    keyNavigationEnabled: false
    function takeKeyboard() {
        if (navList.gestures !== null)
            navList.forceActiveFocus()
    }
    // A folded section, the folded rail.
    letsGoOffScreen: true
    /// The menu key on the left menu (デザイン規約 §メニュー のキーボード): the row clicked last answers as its
    /// right-click does (`NavItemDelegate.rowPressed`), with the menu standing under the left end of the row's own
    /// line. The row comes on screen first, as little as will do; a row a filter or a fold hides opens nothing, and a
    /// list without the keyboard nothing (`KeyMenu.answer` comes here from its focus). Says whether a row was asked.
    function menuFromKeys() {
        if (!navList.activeFocus || navList.gestures === null || navList.sectionModel === null)
            return false
        const key = navList.gestures.activeKey
        const head = navList.kindHint + ":"
        if (!key.startsWith(head))
            return false
        const row = navList.sectionModel.rowOfName(key.substring(head.length))
        if (row < 0)
            return false
        navList.haltSend()
        navList.positionViewAtIndex(row, ListView.Contain)
        // A row the move brought on is built at the next polish; the menu needs it now.
        navList.forceLayout()
        const item = navList.itemAtIndex(row)
        if (!item)
            return false
        KeyMenu.ask(item.mapToItem(null, Qt.point(0, item.lineHeight)),
                    () => item.rowPressed(Qt.RightButton, Qt.NoModifier))
        return true
    }
    // The menu key; Windows' Shift+F10 comes through the window (`Main.keyMenuAsked`).
    Keys.onMenuPressed: event => event.accepted = navList.menuFromKeys()

    /// Bring this section's row into view when its box or its facts open: a row can be typed into while scrolled off (a
    /// second click's wait is long enough to scroll away in), and a name changing off screen is one nobody agreed to.
    /// Headless: `nav-rename-far`.
    Connections {
        target: navList.gestures
        function onOpenKeyChanged() {
            navList.keepOpenRowInView()
        }
        function onEditKeyChanged() {
            const key = navList.gestures.editKey
            const head = navList.kindHint + ":"
            if (!key.startsWith(head))
                return
            // Rows on show only: one behind a filter or a closed folder answers -1.
            const row = navList.sectionModel.rowOfName(key.substring(head.length))
            if (row >= 0) {
                navList.haltSend()
                navList.positionViewAtIndex(row, ListView.Contain)
            }
        }
    }

    // ---- the wheel (rules-refs/app-ui.md「ホイールの 1 ノッチは送られる、跳ばない」) ----------------
    /// One notch, sent — the left menu's lists glide as the graph does. **Not Flickable's own wheel**: at Qt's default
    /// deceleration it moves by a timeline that a row closing under it cuts short (the content shrinks,
    /// `setContentHeight` → `fixupY` rounds the place mid-way and resets the timeline), and closing is what a row the
    /// wheel takes from under the hand does (`NavItemDelegate.stillPointed`). Measured in a real window on Windows: the
    /// notch was cut to about 30px; `tst_wheelunderopenrow.qml` holds it to its whole way.
    ///
    /// **Not re-aimed when the content shrinks**: an aim past the end is put back in range by the resting list's own
    /// `fixupPosition` as it lays its rows (before the paint), so it stops at the end anyway; while shrinking,
    /// `contentHeight` and `originY` move separately, and an aim taken at that passing end stops short (measured).
    function sendRows(pixels) {
        send.glideTo(navList.clampY(send.at - pixels))
    }
    /// Something else is moving the view: the notch in flight stops (`ScrollSend.halt`), or it drags the view back.
    function haltSend() {
        send.halt()
    }
    readonly property ScrollSend send: ScrollSend {
        id: send
        view: navList
    }
    // The bar's arrows and track glide their steps on this same send (`AutoScrollBar.stepSend`).
    Binding {
        target: navList.ScrollBar.vertical
        property: "stepSend"
        value: send
    }
    // Mouse wheels send a fixed number of rows per notch; touchpads keep native Flickable panning.
    WheelHandler {
        acceptedDevices: PointerDevice.Mouse
        onWheel: event => {
            navList.cancelFlick()
            navList.sendRows((event.angleDelta.y / 120) * Metrics.wheelRows * Theme.rowHeight)
        }
    }
    Connections {
        target: navList.hand
        function onDrifted() {
            navList.haltSend()
        }
    }

    /// The room the open row grew by, asked for on top of the rows (`Layout.maximumHeight`); zero with nothing open.
    readonly property real openRoom: {
        const row = navList.openRow()
        return row === null ? 0 : Math.max(0, row.height - Theme.rowHeight)
    }
    /// Which row that is, or -1: `HeadPinRow` counts the room opened above it (via `NavSections`). One row is open at
    /// a time (`SidebarRowGestures.openKey`).
    readonly property int openIndex: {
        const row = navList.openRow()
        return row === null ? -1 : row.index
    }
    /// Where the list stood when the row opened, and where the opening last put it: a row at the foot scrolls the list
    /// to show its lines — its top scrolls away rather than its lines hiding under the panel's foot — and closing gives
    /// back what the opening sent; a row opened without sending moves nothing back. The room it grew by is asked for on
    /// top of the rows (`openRoom`): a section is as tall as its rows, and without it the open row slides, name and
    /// all, under the sticky stand-in.
    property real openRestY: 0
    property real openShownY: 0
    /// The opening owns the scroll. **Moved a pixel or more by anything else — a wheel, the middle button's drift, a
    /// row brought into view for a menu — the list is the reader's**: nothing is shown again or given back, or closing
    /// would undo where they sent it (where the reader sent it is theirs). Less than a pixel is the
    /// view rounding the place the opening wrote as it lays its rows (`QQuickFlickablePrivate::fixup`; a row's lines
    /// need not be whole pixels tall), and does not count.
    property bool openHeld: false
    // The reader moving this list (a notch's glide or the bar's step, `moving`, or the middle button's drift) is the
    // rows moving under the hand (`HandWatch.rowsMoved`): what the row under it had out goes, and nothing opens until
    // the hand walks. **Not the list's own writes in between** (an opening shown or given back): those are rows
    // growing and shrinking, where the row the hand walked to keeps its rest (デザイン規約 §hover のツールチップ
    // 「手が歩いて来た行が光を持つ」).
    onContentYChanged: {
        if (navList.openHeld && Math.abs(navList.contentY - navList.openShownY) >= 1)
            navList.openHeld = false
        if (navList.paneHand !== null && (send.gliding || navList.moving || navList.hand.scrolling))
            navList.paneHand.rowsMoved()
    }
    // The section's rows changed (`NavSectionModel.changed` — a read, or the reader's filter, fold or delete, which takes
    // the name off the list at the press): the open row and the name box are weighed again
    // (`SidebarRowGestures.rowsRebuiltLater`) — a turn later, as the model is still telling its news, which the
    // weighing asks it (`rowOfName`, `lists`): asked inside the notify, the model would be borrowed twice.
    Connections {
        // A test's stand-in model brings no read.
        target: navList.sectionModel && navList.sectionModel.rowsArrived !== undefined ? navList.sectionModel : null
        function onChanged() {
            if (navList.gestures)
                navList.gestures.rowsRebuiltLater.restart()
        }
    }
    function keepOpenRowInView() {
        if (navList.gestures === null)
            return
        // Give back first: the key can move straight from one row to the next.
        if (navList.openHeld) {
            navList.openHeld = false
            navList.haltSend()
            navList.contentY = navList.openRestY
        }
        if (navList.gestures.openKey === "")
            return
        navList.openRestY = navList.contentY
        navList.openShownY = navList.contentY
        navList.openHeld = true
        navList.revealOpenRow()
    }
    /// Scroll the open row's lines into view. Re-asked whenever the row or the section's height moves — neither is
    /// settled when the key arrives — and written as a place, not a delta, so an early answer is corrected rather
    /// than added to.
    function revealOpenRow() {
        if (!navList.openHeld)
            return
        const row = navList.openRow()
        if (row === null)
            return
        // Never below where the reader left it — a row that opened in full view moves nothing. Noted before it is
        // written, so the write is known for the opening's own.
        navList.openShownY = Math.max(navList.openRestY, row.y + row.height - navList.height)
        if (navList.contentY !== navList.openShownY) {
            navList.haltSend()
            navList.contentY = navList.openShownY
        }
    }
    onOpenRoomChanged: navList.revealOpenRow()
    onHeightChanged: navList.revealOpenRow()

    /// Smoke hooks (_PGG_AUTO_ACT=nav-reclick): a left click on one row, and what that row made of it. `clickRow` is
    /// false while the view has not built the row, so a run does not count the miss as a press.
    function clickRow(index) {
        const row = navList.itemAtIndex(index)
        if (!row)
            return false
        // Nothing was held down: a run with no pointer has no press to time (`ReclickGesture.click`).
        row.leftClick(Qt.NoModifier)
        return true
    }
    /// Smoke hooks (_PGG_AUTO_ACT=nav-eye): the eye at one row's head — what it says (`graph_eye`), whether it is out,
    /// and a press on it through its own handler. The press is false where the row is not built or its eye is not out
    /// (a shown row's comes out under the hand), so a run does not count the miss as a press.
    function rowEye(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.graph_eye : ""
    }
    function rowEyeOut(index) {
        const row = navList.itemAtIndex(index)
        return !!row && row.graphEye !== null
    }
    function pressRowEye(index) {
        const row = navList.itemAtIndex(index)
        if (!row || row.graphEye === null)
            return false
        row.graphEye.clicked()
        return true
    }
    /// The hand's stand-in on that eye itself (`HoverToolButton.pointedAt`), the one on its row already there.
    function pointRowEye(index, on) {
        const row = navList.itemAtIndex(index)
        if (!row || row.graphEye === null)
            return false
        row.graphEye.pointedAt = on
        return true
    }
    /// Smoke hook (_PGG_AUTO_ACT=worktree-not-opened): the state in the column of eyes at one row
    /// (`NavItemDelegate.stateShown`). Empty on an unbuilt row.
    function rowStateAt(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.stateShown : ""
    }
    /// Smoke hook (_PGG_AUTO_ACT=worktree-menu): a right-click on a row, through the row's own press
    /// (`NavItemDelegate.rowPressed`), so the menu it opens is routed the way a hand's is. False as `clickRow`.
    function rightClickRow(index) {
        const row = navList.itemAtIndex(index)
        if (!row)
            return false
        row.rowPressed(Qt.RightButton, Qt.NoModifier)
        return true
    }
    /// Where the smoke hooks' hand goes down on a row, in the row's coordinates: on its own line, at x 0 — left of the
    /// name in every section, seated or not (`NavRowBody.seated`).
    function runPressAt() {
        return Qt.point(0, Theme.rowHeight / 2)
    }
    /// Smoke hook (_PGG_AUTO_ACT=nav-drag-open): press a closed row's line and drag along it to the far side, through
    /// the row's own handlers (verify-ui implement.md「注入はハンドラ本体そのものへ入れる」). False as `clickRow`.
    function dragRow(index) {
        const row = navList.itemAtIndex(index)
        if (!row)
            return false
        const from = navList.runPressAt()
        row.linePressed(Qt.LeftButton, from)
        row.lineDragged(Qt.point(row.width, from.y))
        row.lineReleased()
        row.lineClicked(Qt.LeftButton, Qt.NoModifier)
        return true
    }
    /// Smoke hooks (_PGG_AUTO_ACT=nav-reclick-elsewhere): a hand's left click on a row in its two halves, through the
    /// row's own handlers — the press, and on a later beat the release that makes it a click, which is where the row
    /// answers. `rowPoint` is where that hand goes down, in the scene, for a run that presses through the window's
    /// watcher first as a hand does. False / null as `clickRow`.
    function pressRow(index) {
        const row = navList.itemAtIndex(index)
        if (!row)
            return false
        row.linePressed(Qt.LeftButton, navList.runPressAt())
        return true
    }
    function releaseRow(index) {
        const row = navList.itemAtIndex(index)
        if (!row)
            return false
        row.lineReleased()
        row.lineClicked(Qt.LeftButton, Qt.NoModifier)
        return true
    }
    function rowPoint(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.mapToItem(null, navList.runPressAt()) : null
    }
    /// What a drag over the open row's name took, and whether the keyboard went with it (_PGG_AUTO_ACT=nav-drag-open).
    function rowNameTook(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.nameTook : ""
    }
    function rowNameCaret(index) {
        const row = navList.itemAtIndex(index)
        return !!row && row.nameCaret
    }
    function rowArmed(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.renameArmed : false
    }
    function rowGuarded(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.clickGuarded : false
    }
    function rowFocused(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.editFocused : false
    }
    /// The box on one row, as drawn and as its placeholder and opened name want (_PGG_AUTO_ACT=nav-branch-box) — a
    /// picture cannot tell an elided word from a shorter one. 0 on an unbuilt row.
    function rowBoxWidth(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.editBoxWidth : 0
    }
    function rowBoxWhole(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.editBoxWhole : 0
    }
    function rowBoxSeat(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.editBoxSeat : 0
    }
    function rowBoxShown(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.editBoxShown : false
    }
    function rowBoxAt(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.editBoxAt : ""
    }
    /// Whether the window's tip stands on that row's box (_PGG_AUTO_ACT=rename-tag-box).
    function rowTipShown(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.editTipShown : false
    }
    /// What the box on that row says it takes (_PGG_AUTO_ACT=worktree-rename-box). Empty on an unbuilt row.
    function rowBoxPlaceholder(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.editPlaceholder : ""
    }
    /// What the pointed row would say, and its name (_PGG_AUTO_ACT=nav-tip). Read off `hoverText`: the row's
    /// `tipShown` is the window's seat's answer, false during the rest. An empty name: the row is unbuilt.
    function rowTipWords(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.hoverText : ""
    }
    /// The mark a click left on the row at `index` (_PGG_AUTO_ACT=nav-jump): `here` at full strength, `away` dimmed
    /// (`NavItemDelegate.markHere`), `none` unmarked; empty on an unbuilt row.
    function rowMarkAt(index) {
        const row = navList.itemAtIndex(index)
        return !row ? "" : !row.litNow ? "none" : row.chosen || row.markHere ? "here" : "away"
    }
    function rowNameAt(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.name : ""
    }
    /// The whole name a row goes by, its folders in it, as its chip says it (_PGG_AUTO_ACT=nav-jump). Empty on an
    /// unbuilt row.
    function rowFullNameAt(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.fullName : ""
    }
    /// What that row draws as its name (_PGG_AUTO_ACT=rebase-edit-stop) — the main worktree's row draws its branch in
    /// place of `name` where it has one (`NavRowBody.shownName`). Empty on an unbuilt row.
    function rowShownNameAt(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.shownName : ""
    }
    /// The commit a click on that row leads to, read off the row rather than the model (_PGG_AUTO_ACT=nav-jump).
    /// Empty on an unbuilt row, a folder, and a bare worktree entry.
    function rowOidAt(index) {
        const row = navList.itemAtIndex(index)
        return row ? row.oid_hex : ""
    }
    /// The row with its facts open in this list, and what they say (_PGG_AUTO_ACT=nav-open); null / empty when the
    /// open row is elsewhere.
    function openRow() {
        // No section: the rail's peek has closed (`SectionPeekPopup`).
        if (navList.gestures === null || navList.sectionModel === null)
            return null
        // The key names its section (`keyOf`), so another list's key finds nothing here.
        const key = navList.gestures.openKey
        const head = navList.kindHint + ":"
        if (!key.startsWith(head))
            return null
        const row = navList.itemAtIndex(navList.sectionModel.rowOfName(key.substring(head.length)))
        return row && row.factsOpen ? row : null
    }
    function openWords() {
        const row = navList.openRow()
        // The free fields (`why=` lock reason, then `supplement=`) come last: a claim is read as one substring
        // (`verify/verbs/nav.rs`), so everything judged stands ahead of them. `track=` is what the lines draw — on
        // a worktree's row, the branch it holds (`NavItemDelegate.factsCounts`).
        return row === null ? ""
             : row.factsName + " local=" + row.factsLocal
               + " track=" + (row.factsBranch !== "" ? row.factsCounts : row.counts).ahead
               + "/" + (row.factsBranch !== "" ? row.factsCounts : row.counts).behind
               + " held=" + row.factsHeldBy + " up=" + row.factsUpstream + " gone=" + row.factsGone
               + " branch=" + row.factsBranch
               + " state=" + row.factsState
               // A tag's carriers: comma lists, safe among the judged fields since git refuses a space or comma in
               // a remote's name.
               + " remotes=" + row.factsRemotes
               + " against=" + row.factsAgainst + " apart=" + row.factsApart
               // The copy here, weighed by the same test: what the row's own name wears. Then who the right reading
               // belongs to — empty where the remotes disagree and nobody decides.
               + " here_apart=" + row.factsHereApart + " by=" + row.factsBy
               + " why=" + row.factsWhy + " supplement=" + row.factsSupplement
    }
    /// Where the open row and its lines landed (_PGG_AUTO_ACT=nav-open); `view=` is the list's visible span.
    function openGeom() {
        const row = navList.openRow()
        if (row === null)
            return "none"
        const lines = row.factsItem
        const at = lines ? lines.mapToItem(row, Qt.point(0, 0)) : null
        return Math.round(row.y) + "+" + Math.round(row.height) + " line=" + Math.round(row.lineHeight)
             + " lines=" + (at ? Math.round(at.y) + "+" + Math.round(lines.height) : "none")
             + " view=" + Math.round(navList.contentY) + "+" + Math.round(navList.height)
             + " room=" + Math.round(navList.openRoom)
    }
    /// Whether the whole open row is inside what the list shows (_PGG_AUTO_ACT=nav-open-foot) — read off geometry,
    /// not the scroll asked for.
    function openShown() {
        const row = navList.openRow()
        if (row === null)
            return false
        return Math.round(row.y) >= Math.round(navList.contentY)
            && Math.round(row.y + row.height) <= Math.round(navList.contentY + navList.height)
    }
    /// The open lines (`NavRowFacts`) a run drives the hand into (_PGG_AUTO_ACT=nav-open-then).
    function openFactsItem() {
        const row = navList.openRow()
        return row === null ? null : row.factsItem
    }
    /// Whether a row wears the hover wash (_PGG_AUTO_ACT=nav-open-then; `NavItemDelegate.washLit`).
    function rowWashLit(index) {
        const row = navList.itemAtIndex(index)
        return !!row && row.washLit
    }
    /// Where the list has scrolled to, and how a run puts a row out of sight. Read off `contentY`, not a delegate:
    /// a scrolled-away row and an unbuilt list both have none.
    function rowInView(index) {
        const seat = navList.pinSeatRow >= 0 && navList.pinSeatRow < index ? Theme.rowHeight : 0
        const top = index * Theme.rowHeight + seat
        return top >= navList.contentY && top + Theme.rowHeight <= navList.contentY + navList.height
    }
    function scrollToEnd() {
        navList.contentY = Math.max(0, navList.contentHeight - navList.height)
    }
    /// The row at `index` scrolled just out of the view's top, from where it stands (_PGG_AUTO_ACT=nav-*-box:away):
    /// answers whether the list is long enough for that — a list the view holds whole moves nothing, and the row
    /// stays in sight whatever is asked.
    function scrollRowOut(index) {
        const past = (index + 1) * Theme.rowHeight
        const floor = Math.max(0, navList.contentHeight - navList.height)
        navList.contentY = Math.min(floor, past)
        return past <= floor
    }

    visible: expanded
    Layout.fillWidth: true
    Layout.fillHeight: expanded
    // The rows plus what they do not count: the open row's growth and the stand-in's seat (without them the lines
    // push the row up under the sticky stand-in), the top margin, and a hairline of ground that closes the section
    // (`spaceXs` or more reads as a blank row of the section). An open section with no rows keeps the hairline too —
    // then it is the section's whole share, and it stays empty: the stand-in takes no seat there (user decision — ask
    // before changing; `NavSections`).
    Layout.maximumHeight: !expanded ? 0
                          : stretch ? Number.POSITIVE_INFINITY
                          : count * Theme.rowHeight + navList.openRoom
                            + (navList.pinSeatRow >= 0 ? Theme.rowHeight : 0)
                            + navList.topMargin + Theme.borderWidth
    model: sectionModel
    verticalBar: PaneScrollBar {}
    delegate: NavItemDelegate {
        id: row
        listWidth: navList.width
        // Behind the column of eyes, as its heading (`NavHeader.leadRoom`).
        leadRoom: NavColumns.eyeLead
        opensFacts: navList.offersFacts
        openKey: navList.gestures ? navList.gestures.openKey : ""
        sectionModel: navList.sectionModel
        worktreesModel: navList.worktreesModel
        branchesModel: navList.branchesModel
        pushRemote: navList.pushRemote
        // `>= 0` first: a pooled delegate reports `index` -1, and every pooled row would grow by a seat.
        pinSeat: navList.pinSeatRow >= 0 && navList.pinSeatRow === row.index ? Theme.rowHeight : 0
        // So a scroll carries the box with its row.
        boxLayer: navList.boxLayer
        boxRowsAt: Qt.point(navList.boxListAt.x, navList.boxListAt.y - navList.contentY)
        boxRowsTop: navList.boxListAt.y
        boxRowsHeight: navList.height
        kindHint: navList.kindHint
        remoteNames: navList.remoteNames
        markedRemote: navList.markedRemote
        originRemote: navList.originRemote
        pointedTipRow: navList.pointedTipRow
        rowKey: navList.gestures ? navList.keyOf(full, name) : ""
        activeKey: navList.gestures ? navList.gestures.activeKey : ""
        // The gestures' own: the wait for a second click outlives this row (`ReclickGesture`).
        reclick: navList.gestures ? navList.gestures.reclick : null
        // The hand is read when it moves, never when the layout does — these rows grow in place
        // (`NavItemDelegate.syncHand`).
        paneHand: navList.paneHand
        editKey: navList.gestures ? navList.gestures.editKey : ""
        hereOid: navList.gestures ? navList.gestures.hereOid : ""
        menuOnOpenRow: navList.gestures ? navList.gestures.menuOnOpenRow : false
        editMode: navList.gestures ? navList.gestures.editMode : ""
        editKind: navList.gestures ? navList.gestures.editKind : navList.kindHint
        editText: navList.gestures ? navList.gestures.editText : ""
        editRefused: navList.gestures ? navList.gestures.editRefused : false
        editRefusedWhy: navList.gestures ? navList.gestures.editRefusedWhy : ""
        editRefusedMark: navList.gestures ? navList.gestures.editRefusedMark : ""
        editRefusedMarks: navList.gestures ? navList.gestures.editRefusedMarks : []
        onRefClicked: (oidHex, name) =>
            navList.refActivated(oidHex, navList.sectionModel.hiddenKeyOf(name))
        onFileClicked: (bucket, path, origPath) => navList.fileActivated(bucket, path, origPath)
        onFolderClicked: key => navList.sectionModel.toggleFolder(key)
        onGraphToggled: (name, folder) => navList.sectionModel.toggleGraph(name, folder)
        onRefMenuRequested: (name, full, oidHex, aim) =>
            navList.refMenuRequested(navList.kindHint, name, full, oidHex, aim)
        onRemoteMenuRequested: name => navList.remoteMenuRequested(name)
        onRowClicked: {
            if (navList.gestures)
                navList.gestures.noteClick(row.rowKey)
            navList.takeKeyboard()
        }
        onFactsAsked: (open, at, now) => {
            if (!navList.gestures)
                return
            if (open)
                navList.gestures.openFacts(row.rowKey, at, row, now, navList.sectionModel,
                                           row.full !== "" ? row.full : row.name)
            else
                navList.gestures.closeFacts(row.rowKey, now)
        }
        onFactsFollowed: (key, to, press) => {
            if (navList.gestures)
                navList.gestures.followLine(key, to, press)
            navList.takeKeyboard()
        }
        onActivateRequested: {
            if (navList.gestures)
                navList.gestures.activateRow(navList.kindHint, row.name, row.full, row.oid_hex)
        }
        onEditTyped: text => {
            if (navList.gestures)
                navList.gestures.editText = text
        }
        onEditAccepted: text => {
            if (navList.gestures)
                navList.gestures.submitEdit(text)
        }
        onEditCancelled: {
            if (navList.gestures)
                navList.gestures.stopEdit()
        }
    }
}
