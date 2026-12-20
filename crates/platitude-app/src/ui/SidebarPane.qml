import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.pixel

// Navigation sidebar. Owns its per-section fold state; what a click means (jump, menu, open a tab) is reported
// upward.
Rectangle {
    id: sidebar

    required property var repoTab
    required property var worktree
    required property var branchesModel
    required property var remotesModel
    required property var worktreesModel
    required property var stashesModel
    required property var tagsModel
    /// Each section's model by the kind of thing it lists (`NavKinds`), the one map of them: where the rail's cells,
    /// the section open beside it, the rows' keys (`SidebarRowGestures.rowOf`) and the menus (`RefMenuFacts`) find
    /// theirs.
    readonly property var sectionModels: ({
        "branch": sidebar.branchesModel, "remote": sidebar.remotesModel, "worktree": sidebar.worktreesModel,
        "stash": sidebar.stashesModel, "tag": sidebar.tagsModel
    })

    /// Folded down to the rail. Held by the page: opening a diff or a rebase plan folds it (`RepoPage.foldForDiff` /
    /// `foldForPlan`).
    required property bool collapsed
    /// The commit the history is on — the one the details pane reads — empty while it is on none
    /// (`RepoPage.selectedOid`). The mark the last click left is full only on a row naming it
    /// (`NavItemDelegate.markHere`).
    property string hereOid: ""
    /// The plan's freeze: while a rebase is being composed the only way into a write is the run button, so the list and
    /// the rail wear the disabled step whole (規約 §無効; デザイン規約 §フル interactive rebase). The `>_` band at the
    /// foot stays pressable — it answers "what is git doing" — so dimming the pane whole would paint it as disabled.
    /// `dimFade` goes on without `layer.enabled`, safe only here: Qt Quick's `opacity` applies node by node, not to the
    /// subtree as one sheet, so two overlapping items show through each other. Only `RepoPage.planShown` raises this,
    /// and the same property's `onPlanShownChanged` always folds to the rail (`foldForPlan(true)`), so what is drawn
    /// frozen is `NavRail`, whose cells never overlap. The one item over a row in the list is the pinned row
    /// (`HeadPinRow`), and its `NavSections` is `visible: !collapsed` — not drawn while frozen. **Freezing and folding
    /// apart breaks this.**
    property bool frozen: false
    /// The doors alone are held while a write replays behind the screen (`RepoPage.doorsHeldWhy`): a switch (the row's
    /// double-click), the name box, the REMOTES `+`, and the menus' write rows. The pane keeps its ink — everything
    /// else goes on working, so `textMuted` over the rows would lie (規約 §無効); what cannot be pressed greys itself.
    /// Held at `SidebarRowGestures.startEdit`, `NavHeader.addHeld` / `NavRail.addHeld` and `askAddRemote`,
    /// `AppMenu.heldReason`, and for the switch at the door the graph's go through (`RepoPage.switchToRef`, which says
    /// it did not switch); the graph's others read the same line (`RepoPage.rowDoubleClicked`,
    /// `CommitRowMenu.heldReason`). Which operations replay is core's word (`OperationKind::replays_history` →
    /// `RepoTab.replaying`), git's vocabulary kept there. Only a plan folds the pane (`frozen`): a plain rebase holds
    /// the doors alone — a write over in a moment must not make the column jump.
    property bool doorsHeld: false
    /// The page whose command log the foot row opens (`CommandsToggle`); null while no tab is open. The row goes while
    /// the log is up, whose header band takes its place (`CommandsPane`).
    property var commandsPage: null
    /// The page whose discard log the seat above the git commands' opens (`RecoverToggle`); null while no tab is open.
    /// The seat goes while the list is up, whose band takes its place (`RecoverPane`).
    property var recoverPage: null

    /// A row's click, to the commit it names, with what keeps that off the graph or empty (`NavList.refActivated`).
    signal refActivated(string oidHex, string hiddenKey)
    /// Right-click on a row. `kind` is the section it came from, `name` what the row shows and `full` what git knows
    /// it by; `area` is the surface the row is on — the list (`sidebar`) or the folded rail's open section (`peek`).
    signal refMenuRequested(string kind, string name, string full, string oidHex, string aim, string area)
    signal worktreeActivated(string path)
    /// Double-click on a branch row: `kind` is the word the page's dispatcher reads (`branch` / `remote`, the
    /// same word a chip goes out under).
    signal refSwitchRequested(string kind, string name)
    /// A name was typed for a new branch on the row's commit.
    signal branchAtRequested(string oidHex, string name)
    /// The same for a new tag.
    signal tagAtRequested(string oidHex, string name)
    /// …and for a new branch out in a worktree of its own (`RepoPage.worktreeFromBox`).
    signal worktreeAtRequested(string oidHex, string name)
    /// A row was renamed. `kind` is the section ("branch" / "tag" / "stash"), `id` what the row is known by — a
    /// stash's commit, the entry a stash rename means wherever a push or drop since has moved it.
    signal renameSubmitted(string kind, string id, string name)
    /// A spaced second click on a row that renames nothing opened no box (`NavItemDelegate.renameNames`): the page
    /// says why on the notice bar. `kind` is `worktree` — `named` its folder, `why` `GitFacts.worktreeRename`'s
    /// answer (`RepoPage.refuseWorktreeRename`) — or `remote` — `named` the remote branch, `why` the menu's word
    /// (`NavSectionModel.branchThereWhy`, `RepoPage.refuseRemoteRename`).
    signal renameRefused(string kind, string named, string why)
    signal foldRequested(bool collapse)
    /// The REMOTES `+`, past the doors' hold (`askAddRemote`).
    signal addRemoteRequested()
    /// Right-click on the row a remote itself stands on: what to do with that remote. `area` as above.
    signal remoteMenuRequested(string name, string area)

    // ---- the row gestures ------------------------------------------
    // The pane keeps the names its callers (the page's row menu, the smoke hooks) reach for.
    readonly property SidebarRowGestures rowGestures: SidebarRowGestures {
        id: rowGestures
        host: sidebar
        hand: paneHand
        // Only the doors' hold: the plan's freeze already takes the list out of the input path.
        held: sidebar.doorsHeld
        menuDoor: sidebar.menuDoor
        repoTab: sidebar.repoTab
        headRevision: sidebar.worktree.readingRevision
        hereOid: sidebar.hereOid
        remotesModel: sidebar.remotesModel
        branchesModel: sidebar.branchesModel
        worktreesModel: sidebar.worktreesModel
        tagsModel: sidebar.tagsModel
        sectionModels: sidebar.sectionModels
    }
    // The hand over the panel (`HandWatch`), heard once on the panel — an ancestor of every row, since a sibling over
    // them takes their hover. The rows read their light and their rest off it, never off their own hover: a row
    // growing in place does not hand the light to the row it pushed under the pointer, and a row the reader's scroll
    // brought there opens nothing until the hand moves (`NavItemDelegate.syncHand`;
    // rules-refs/app-ui.md, the 左メニューの行の重ね色 line). The folded rail's open section stands outside the panel
    // and counts as it (`alsoOver`).
    HandWatch {
        id: paneHand
        alsoOver: sidebar.peekSection !== null ? sidebar.peekSection.hover : null
    }
    readonly property alias hand: paneHand
    /// The row under the panel's hand, kept where it was through a read (`RowKeep`): a branch written in above it, the
    /// section above growing — as far as its list can scroll. The sections are laid out first: a section's height is
    /// its rows', and the column places them at the next polish.
    readonly property RowKeep rowKeep: RowKeep {
        id: rowKeep
        hand: paneHand
        views: [sections.listOf("branch"), sections.listOf("remote"), sections.listOf("worktree"),
                sections.listOf("stash"), sections.listOf("tag"),
                sidebar.peekSection !== null ? sidebar.peekSection.list : null]
        layout: sections
    }
    // Every section's reads, whichever moved the rows (`NavSectionModel.rowsArriving` … `rowsArrived`).
    Connections {
        target: sidebar.branchesModel
        function onRowsArriving() { rowKeep.arriving() }
        function onRowsArrived() { rowKeep.arrived() }
    }
    Connections {
        target: sidebar.remotesModel
        function onRowsArriving() { rowKeep.arriving() }
        function onRowsArrived() { rowKeep.arrived() }
    }
    Connections {
        target: sidebar.worktreesModel
        function onRowsArriving() { rowKeep.arriving() }
        function onRowsArrived() { rowKeep.arrived() }
    }
    Connections {
        target: sidebar.stashesModel
        function onRowsArriving() { rowKeep.arriving() }
        function onRowsArrived() { rowKeep.arrived() }
    }
    Connections {
        target: sidebar.tagsModel
        function onRowsArriving() { rowKeep.arriving() }
        function onRowsArrived() { rowKeep.arrived() }
    }
    property alias activeKey: rowGestures.activeKey
    property alias editKey: rowGestures.editKey
    /// Automation only: whether the box refuses what is typed, and its line — a frame colour and a tooltip.
    readonly property bool editRefused: rowGestures.editRefused
    readonly property string editRefusedWhy: rowGestures.editRefusedWhy
    /// …what the box renames and what it holds.
    readonly property string editKind: rowGestures.editKind
    readonly property string editText: rowGestures.editText
    /// The page's standing menu's door (`RepoPage.menuDoor`), null while none stands: raised on `sidebar` (the list's
    /// rows) or `peek` (the folded rail's open section's), or elsewhere. The page sets it, the menus being its.
    property var menuDoor: null
    readonly property string menuArea: sidebar.menuDoor !== null ? sidebar.menuDoor.area : ""
    /// Any of the page's menus is standing: no row opens or wears a tip behind it (`SidebarRowGestures.menuOpen`).
    readonly property bool menuOpen: rowGestures.menuOpen
    // What the rail opened is behind a menu raised anywhere else, and goes at once (デザイン規約 §メニュー); under
    // one raised on its own rows it stays (`peek.pinned`).
    onMenuAreaChanged: {
        if (sidebar.menuArea !== "" && sidebar.menuArea !== "peek")
            sidebar.closePeek()
    }
    function stopEdit() {
        rowGestures.stopEdit()
    }
    function submitEdit(text) {
        rowGestures.submitEdit(text)
    }
    function beginRename(kind, id, text) {
        rowGestures.beginRename(kind, id, text)
    }
    /// git's answer to a rename this pane's box sent (`SidebarRowGestures.submitEdit`): it landed, or git turned it
    /// down and the box holds the name to try again.
    function noteRenameLanded() {
        rowGestures.renameLanded()
    }
    function noteRenameRefused() {
        rowGestures.renameRefused()
    }
    function beginBranchAt(kind, id, oidHex) {
        rowGestures.beginBranchAt(kind, id, oidHex)
    }
    function beginTagAt(kind, id, oidHex) {
        rowGestures.beginTagAt(kind, id, oidHex)
    }
    function beginWorktreeAt(kind, id, oidHex) {
        rowGestures.beginWorktreeAt(kind, id, oidHex)
    }
    function activateRow(kind, name, full, oidHex) {
        rowGestures.activateRow(kind, name, full, oidHex)
    }
    /// The REMOTES `+`, wherever it stands, held in one place: the bands grey their own `+` (規約 §無効), and this
    /// makes the refusal true whatever else reaches the signal.
    function askAddRemote() {
        if (!sidebar.doorsHeld)
            sidebar.addRemoteRequested()
    }

    /// Automation-only exposures, like `GraphPane.view` (rules-refs/app-ui.md); `auto/NavProbe.qml` composes its runs
    /// from these.
    readonly property alias autoRail: rail
    readonly property alias autoSections: sections
    readonly property var autoPeek: peekSeat.item

    /// The pointer is on the current branch's sticky stand-in (`HeadPinRow`). The pane's own, because its bindings
    /// read it: a headless run writes the one property a real hover writes.
    property bool headPinPointed: false

    // The width the list goes back to: the reader's, taken as it folds (規約 §レイアウト初期値 is only where it starts).
    property real openWidth: 260
    readonly property int minOpenWidth: 180
    SplitView.preferredWidth: sidebar.openWidth
    SplitView.minimumWidth: sidebar.minOpenWidth
    color: Theme.bgSurface

    // Assigned, not bound: a drag writes the attached `preferredWidth`, and a binding there would be gone after the
    // first one. The minimum and maximum move with it, in the one place the fold is written.
    onCollapsedChanged: sidebar.applyFold()
    function applyFold() {
        // Whichever way it goes, the rail's open section goes with the rail.
        sidebar.closePeek()
        // And the box with the list it stood in, or it comes back up on a row nobody clicked.
        // `SidebarRowGestures.startEdit` never moves the fold, so this never closes a box just opened.
        sidebar.stopEdit()
        if (sidebar.collapsed) {
            // What a drag wrote into `preferredWidth` (or the width it started at), not the pane's width: a window
            // narrower than its floor squeezes the list first and then folds it for the room (`RepoPage.listFolded`),
            // and a page restored already folded has not been laid out and reports 0.
            sidebar.openWidth = sidebar.SplitView.preferredWidth
            sidebar.SplitView.minimumWidth = Theme.railWidth
            sidebar.SplitView.maximumWidth = Theme.railWidth
            sidebar.SplitView.preferredWidth = Theme.railWidth
        } else {
            sidebar.SplitView.minimumWidth = sidebar.minOpenWidth
            sidebar.SplitView.maximumWidth = Number.POSITIVE_INFINITY
            sidebar.SplitView.preferredWidth = sidebar.openWidth
        }
    }

    // Section expansion (the filter reveals folded sections). What a section shows is its band's answer
    // (`NavHeader.showsRows`): one with no rows leaves this alone, so the next repository with rows there opens the
    // way the reader left it.
    property bool expBranches: true
    property bool expRemotes: true
    property bool expWorktree: true
    property bool expStashes: true
    property bool expTags: true

    /// Beside the flags, so the pane stays the one writer of its fold state (`NavSections.sectionToggled`).
    function toggleSection(kind) {
        if (kind === "branch")
            sidebar.expBranches = !sidebar.expBranches
        else if (kind === "remote")
            sidebar.expRemotes = !sidebar.expRemotes
        else if (kind === "worktree")
            sidebar.expWorktree = !sidebar.expWorktree
        else if (kind === "stash")
            sidebar.expStashes = !sidebar.expStashes
        else if (kind === "tag")
            sidebar.expTags = !sidebar.expTags
    }

    // ---- the log's seat ----------------------------------------------
    // The foot of the pane (デザイン規約 §git が言ったことを読む場所).
    CommandsToggle {
        id: commandsSeat
        readonly property Translate pixelMove: Translate {
            id: commandsSeatMove
            y: WindowPixels.hang(commandsSeat)
        }
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        transform: commandsSeatMove
        // Folded, the fold control's block at the rail's other end; open, one more of the sections' bands.
        height: sidebar.collapsed ? Theme.headerHeight : Theme.rowHeight
        captioned: !sidebar.collapsed
        markSize: sidebar.collapsed ? Theme.iconLg : Theme.iconMd
        visible: sidebar.commandsPage !== null && !commandsSeat.open
        curPage: sidebar.commandsPage
    }
    /// Automation: the colour the `>_` painted while the panel is down (`_PGG_AUTO_ACT=commands-clear`).
    readonly property alias commandsMarkColor: commandsSeat.markColor
    readonly property real commandsRoom: commandsSeat.visible ? commandsSeat.height : 0

    // ---- the discard log's seat, stacked on the git commands' (`platitude_core::discards`) ----
    RecoverToggle {
        id: recoverSeat
        readonly property Translate pixelMove: Translate {
            id: recoverSeatMove
            y: WindowPixels.hang(recoverSeat)
        }
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.bottomMargin: sidebar.commandsRoom
        transform: recoverSeatMove
        height: sidebar.collapsed ? Theme.headerHeight : Theme.rowHeight
        captioned: !sidebar.collapsed
        markSize: sidebar.collapsed ? Theme.iconLg : Theme.iconMd
        lit: sidebar.recoverPage !== null && sidebar.recoverPage.recoverLit
        // The list's own band carries it while the list is up — but folded, the list is not on screen, and the rail's
        // seat is the one way back to it or out of it.
        visible: sidebar.recoverPage !== null && (!recoverSeat.open || sidebar.collapsed)
        // Frozen with the sections while a plan holds the menu (`frozen`).
        enabled: !sidebar.frozen
        opacity: sidebar.frozen ? Metrics.dimFade : 1
        curPage: sidebar.recoverPage
    }
    readonly property real footRoom: sidebar.commandsRoom + (recoverSeat.visible ? recoverSeat.height : 0)
    /// How short the pane may be with the whole menu on it (デザイン規約 §窓の床): folded, the rail's every cell; open,
    /// the list's bands (its rows scroll). The foot row counts while it stands — the log up takes it away.
    readonly property real floorHeight:
        (sidebar.collapsed ? rail.wholeHeight : sections.bandsHeight) + sidebar.footRoom
    /// The taller of the two faces, folded or open, with no foot: what the window's floor holds whichever face stands
    /// (`PageLayout.floorHeight`).
    readonly property real menuHeight: Math.max(rail.wholeHeight, sections.bandsHeight)

    /// Which row has its facts open, in the sections below or the rail's section (`SectionPeekPopup`): one row for the
    /// pane, since only one pointer is ever resting (`SidebarRowGestures.openKey`).
    property alias openKey: rowGestures.openKey
    /// Automation (_PGG_AUTO_ACT=nav-open): whether the pane names an open row (its one key), and what that row says —
    /// the words read off the row itself, so a run cannot go green with the wiring cut. The folded rail's peek is read
    /// off its own row (`NavProbe.peekFactsWords`): the same key has the hidden section's row open too.
    readonly property bool rowFactsOpen: sidebar.openKey !== ""
    function rowFactsWords() {
        const said = sections.openWords()
        return said !== "" || sidebar.peekSection === null ? said : sidebar.peekSection.openWords()
    }
    /// Where the open row and its lines landed, so a run reads the list having made room rather than the layout's
    /// word for it (_PGG_AUTO_ACT=nav-open).
    function rowFactsGeom() {
        return sections.openGeom()
    }
    /// Whether the open row shows whole, its lines included (_PGG_AUTO_ACT=nav-open-foot).
    function rowFactsShown() {
        return sections.openFactsItem() !== null ? sections.openShown()
             : sidebar.peekSection !== null && sidebar.peekSection.openShown()
    }
    /// For the runs that read what the hand did next (_PGG_AUTO_ACT=nav-open-then).
    function openFactsItem() {
        const lines = sections.openFactsItem()
        return lines !== null || sidebar.peekSection === null ? lines : sidebar.peekSection.openFactsItem()
    }

    // ---- the open list ----------------------------------------------
    NavSections {
        id: sections
        anchors.fill: parent
        anchors.bottomMargin: sidebar.footRoom
        // Not under the discard log either: the rows read the panel's hand by place (`paneHand`), which the log's
        // ground does not stop, so a row covered by the log would light and open its tip under an entry the hand rests
        // on. Hidden, they keep their scroll and fold for when the log goes.
        visible: !sidebar.collapsed && !sidebar.recoverShown
        enabled: !sidebar.frozen
        opacity: sidebar.frozen ? Metrics.dimFade : 1
        addHeld: sidebar.doorsHeld
        repoTab: sidebar.repoTab
        branchesModel: sidebar.branchesModel
        remotesModel: sidebar.remotesModel
        worktreesModel: sidebar.worktreesModel
        stashesModel: sidebar.stashesModel
        tagsModel: sidebar.tagsModel
        gestures: rowGestures
        expBranches: sidebar.expBranches
        expRemotes: sidebar.expRemotes
        expWorktree: sidebar.expWorktree
        expStashes: sidebar.expStashes
        expTags: sidebar.expTags
        headPinPointed: sidebar.headPinPointed
        paneHand: paneHand
        onSectionToggled: kind => sidebar.toggleSection(kind)
        onFoldRequested: collapse => sidebar.foldRequested(collapse)
        onRefActivated: (oidHex, hiddenKey) => sidebar.refActivated(oidHex, hiddenKey)
        onRefMenuRequested: (kind, name, full, oidHex, aim) =>
            sidebar.refMenuRequested(kind, name, full, oidHex, aim, "sidebar")
        onRemoteMenuRequested: name => sidebar.remoteMenuRequested(name, "sidebar")
        onAddRemoteRequested: sidebar.askAddRemote()
    }

    // ---- folded ------------------------------------------------------
    NavRail {
        id: rail
        anchors.fill: parent
        anchors.bottomMargin: sidebar.footRoom
        visible: sidebar.collapsed
        enabled: !sidebar.frozen
        opacity: sidebar.frozen ? Metrics.dimFade : 1
        addHeld: sidebar.doorsHeld
        sectionModels: sidebar.sectionModels
        openKind: sidebar.peekSection !== null && sidebar.peekSection.visible ? sidebar.peekKind : ""
        onPeekRequested: (kind, top) => sidebar.openPeek(kind, top)
        onPeekLeft: kind => sidebar.leavePeek(kind)
        onPeekToggled: (kind, top) => sidebar.togglePeek(kind, top)
        onUnfoldRequested: sidebar.foldRequested(false)
        onAddRemoteRequested: sidebar.askAddRemote()
    }

    // ---- the folded list's one open section --------------------------
    // The pane keeps the names the rail, the fold and the smoke hooks call it by. Built by its first opening and kept
    // (rules-refs/app-ui.md — the `WindowDialogSeat` line): a pane never folded opens none. Read before then, it is
    // closed and of no section.
    readonly property string peekKind: sidebar.peekSection !== null ? sidebar.peekSection.kind : ""
    readonly property real peekTop: sidebar.peekSection !== null ? sidebar.peekSection.top : 0
    /// For the smoke hooks alone (like `GraphPane.view`): _PGG_AUTO_ACT=nav-reclick clicks a row in here. Null until
    /// built, or up front with [`keepBuilt`].
    readonly property var peekSection: peekSeat.item
    /// The open section built up front, for a caller that reads it before it opens (the harness,
    /// `RepoPage.keepBuilt`).
    property bool keepBuilt: false

    // Opens under a standing menu too — the hand is on the rail, and a menu raised elsewhere does not hold what it
    // opens (user decision — ask before changing; `SectionPeekPopup`). Only the menu's standing up closes it
    // (`onMenuAreaChanged`). Headless: `menu-peek`, against `nav-peek`.
    function openPeek(kind, top) {
        peekSeat.active = true
        peekSeat.item.openAt(kind, top)
    }
    function togglePeek(kind, top) {
        peekSeat.active = true
        peekSeat.item.toggleAt(kind, top)
    }
    // Neither has anything to do before the first opening.
    function leavePeek(kind) {
        if (peekSeat.item !== null)
            peekSeat.item.leaveAt(kind)
    }
    function closePeek() {
        if (peekSeat.item !== null)
            peekSeat.item.shut()
    }

    // ---- the discard log, over the sections while it is up ----------
    // Laid on top of the menu rather than in its place, so the sections keep their scroll and fold underneath. Built
    // the first time it stands and kept from then on (rules-refs/app-ui.md — the `WindowDialogSeat` line): most pages
    // never open it, and one opened again finds its filter and its place as it left them.
    readonly property bool recoverShown: sidebar.recoverPage !== null && sidebar.recoverPage.recoverOpen
                                         && !sidebar.collapsed
    onRecoverShownChanged: if (sidebar.recoverShown) recoverLog.active = true
    Loader {
        id: recoverLog
        anchors.fill: parent
        anchors.bottomMargin: sidebar.commandsRoom
        visible: sidebar.recoverShown
        active: false
        sourceComponent: RecoverPane {
            curPage: sidebar.recoverPage
        }
    }
    /// Automation: the discard log, whose filter a run types into (_PGG_AUTO_ACT=recover-open `filter:`); null until
    /// it first stands.
    readonly property var autoRecover: recoverLog.item
    /// The keyboard comes to the discard log (`RepoPage.escapePressed`).
    function takeRecoverKeyboard() {
        if (recoverLog.item !== null)
            recoverLog.item.takeKeyboard()
    }

    // Filling the pane, so the section opens in the pane's coordinates and size. Inside the section a bare `paneHand`
    // is the section's own property, not this file's item, so it is handed over by name.
    Loader {
        id: peekSeat
        anchors.fill: parent
        active: sidebar.keepBuilt
        sourceComponent: SectionPeekPopup {
            id: peek
            addHeld: sidebar.doorsHeld
            repoTab: sidebar.repoTab
            worktree: sidebar.worktree
            sectionModels: sidebar.sectionModels
            gestures: rowGestures
            paneHand: sidebar.hand
            paneW: sidebar.width
            // To the pane's foot hung from the frame's (`WindowPixels.hungFoot`): a section held there hangs as the
            // foot does.
            paneH: WindowPixels.hungFoot(sidebar)
            listW: sidebar.openWidth
            // A menu raised on its rows holds it — this section's (the page keys the menu's row by its section), not
            // one a rest brought in under that menu; so does a box open on one of them: a name half typed into a list
            // the pointer walked away from is a name lost.
            pinned: (sidebar.menuDoor !== null && sidebar.menuDoor.area === "peek"
                     && sidebar.menuDoor.key.startsWith(peek.kind + ":"))
                    || sidebar.editKey !== ""
            onRefActivated: (oidHex, hiddenKey) => sidebar.refActivated(oidHex, hiddenKey)
            onRefMenuRequested: (kind, name, full, oidHex, aim) =>
                sidebar.refMenuRequested(kind, name, full, oidHex, aim, "peek")
            onRemoteMenuRequested: name => sidebar.remoteMenuRequested(name, "peek")
            onAddRemoteRequested: sidebar.askAddRemote()
        }
    }
}
