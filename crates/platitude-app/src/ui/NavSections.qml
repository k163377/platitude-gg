import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.nav
import platitude.ui.pixel

// The open sidebar as one column: the filter band, the five sections (a header band over a list scrolling inside its
// own share), and the ground under the last. Everything here reports upward.
//
// The fold flags stay on the pane (`SidebarPane.exp*` — the page saves and restores them there by name); this column
// only reads them.
ColumnLayout {
    id: sections

    required property var repoTab
    required property var branchesModel
    required property var remotesModel
    required property var worktreesModel
    required property var stashesModel
    required property var tagsModel
    /// The pane's row gestures (`SidebarRowGestures`): which row was clicked last and which is being typed into
    /// outlive both the delegates and these lists.
    required property var gestures
    /// The panel's hand (`HandWatch`), which every row here reads its light and its rest off.
    required property HandWatch paneHand
    /// Automation (_PGG_AUTO_ACT=nav-open): what the open row says under itself, asked of the rows — they are what a
    /// run has to find wired up. One key names the open row (`SidebarRowGestures.openKey`), so these ask each list in
    /// turn; **the stand-in first** — while it is on screen its own row is not (`HeadPinRow`). **A list that opens rows
    /// goes here and into `openGeom`**: one key names the open row, so a list left out still draws its open row but
    /// drops it from every report line.
    readonly property var openable: [headPin, branchList, remoteList, worktreeList, stashList, tagList]
    function openWords() {
        for (const list of sections.openable) {
            const said = list.openWords()
            if (said !== "")
                return said
        }
        return ""
    }
    function openFactsItem() {
        for (const list of sections.openable) {
            const lines = list.openFactsItem()
            if (lines !== null)
                return lines
        }
        return null
    }
    /// Where the open row landed. **Not asked of the stand-in**: it is pinned to an edge and opens the other way
    /// (`HeadPinRow.openShown`).
    function openGeom() {
        return branchList.openRow() !== null ? branchList.openGeom()
             : remoteList.openRow() !== null ? remoteList.openGeom()
             : worktreeList.openRow() !== null ? worktreeList.openGeom()
             : stashList.openRow() !== null ? stashList.openGeom() : tagList.openGeom()
    }
    /// Whether the open row is showing whole, lines included — asked of whichever list holds it.
    function openShown() {
        for (const list of sections.openable) {
            if (list.openFactsItem() !== null)
                return list.openShown()
        }
        return false
    }
    // Section expansion, read only (see above).
    required property bool expBranches
    required property bool expRemotes
    required property bool expWorktree
    required property bool expStashes
    required property bool expTags
    /// The current branch's sticky stand-in is being pointed at — written on the pane (its smoke hooks), read here.
    property bool headPinPointed: false
    /// The `+` on the REMOTES band is held (`SidebarPane.doorsHeld`) — the one control in this column that writes.
    property bool addHeld: false

    /// A section's header band took a click; the pane flips the flag.
    signal sectionToggled(string kind)
    signal foldRequested(bool collapse)
    /// A row's single click, to the commit it names, with what it is hidden by or empty (`NavList.refActivated`).
    /// **Each section's list is wired to it below by hand**: a section added without its `onRefActivated` answers a
    /// click with nothing.
    signal refActivated(string oidHex, string hiddenKey)
    signal refMenuRequested(string kind, string name, string full, string oidHex, string aim)
    signal remoteMenuRequested(string name)
    signal addRemoteRequested()

    /// Which band and which list a section name answers to — the harness (`NavProbe`) reaches both through these,
    /// the pane the lists (`SidebarPane`'s `views`).
    function headOf(kind) {
        return kind === "branch" ? branchHead
            : kind === "remote" ? remoteHead
            : kind === "worktree" ? worktreeHead
            : kind === "stash" ? stashHead
            : kind === "tag" ? tagHead : null
    }
    function listOf(kind) {
        return kind === "branch" ? branchList
            : kind === "remote" ? remoteList
            : kind === "worktree" ? worktreeList
            : kind === "stash" ? stashList
            : kind === "tag" ? tagList : null
    }
    /// What the filter band holds — `NavProbe.typeFilter` writes it, the sections' expansion reads it.
    property alias filterText: refFilter.text
    /// Where the ground under the last section begins (_PGG_AUTO_ACT=nav-close).
    readonly property real groundTop: ground.y
    /// The sticky stand-in, as lit and as worded (`HeadPinRow`).
    readonly property bool headPinLit: headPin.visible && headPin.lit
    readonly property string headPinWords: headPin.tipWords
    /// Automation (_PGG_AUTO_ACT=nav-pin-edge): whether the stand-in is standing, which edge it took, and where that
    /// edge came out — a number a run can hold, where the pane's height is not.
    readonly property bool headPinShown: headPin.visible
    readonly property bool headPinAbove: headPin.rowAbove
    readonly property real headPinY: headPin.y
    /// The folded row the stand-in is sitting under, or -1 while it is sitting under none
    /// (_PGG_AUTO_ACT=nav-open head).
    readonly property int headPinUnder: headPin.seatedUnder ? headPin.underRow : -1
    /// Where that seat came out, **read off the row holding it** — a witness outside the arithmetic the stand-in
    /// placed itself by. -1 while no row holds a seat, or the view has not built it.
    function headPinSeatY() {
        const row = headPin.seatedUnder ? branchList.itemAtIndex(headPin.underRow) : null
        return row ? row.y + row.height - row.pinSeat - branchList.contentY : -1
    }
    /// Automation (_PGG_AUTO_ACT=nav-pin-edge): scroll the branches list to its end — headless has no other scroll.
    /// Answers where it came to rest, so a caller can tell a list with nothing to scroll from one still building.
    function scrollBranchesToEnd() {
        branchList.contentY = Math.max(0, branchList.contentHeight - branchList.height)
        return branchList.contentY
    }

    // Sections stack from the top, each no taller than its rows, and the ground under the last takes the rest: a closed
    // section is its header alone, so a section above holding the spare height would push that one header down to the
    // pane's foot. Short of height, the sections that cannot show all their rows split it evenly, and one with fewer
    // rows stays whole. Both ends must name a pull — Qt reads an unset one as zero and hands it nothing — and at this
    // ratio the ground gets nothing while any section has rows it cannot show.
    readonly property int sectionPull: 10000
    readonly property int groundPull: 1
    /// The filter band and the five section bands — what the column holds whatever the rows (`SidebarPane.floorHeight`).
    /// The rows scroll inside their own share, so they are not counted.
    readonly property real bandsHeight:
        refFilter.implicitHeight + branchHead.implicitHeight + remoteHead.implicitHeight
        + worktreeHead.implicitHeight + stashHead.implicitHeight + tagHead.implicitHeight
    /// Whether the sections ask for more height than the column has: read off what each list asks for, not off where
    /// the layout put them, so a margin set by it does not ask again.
    readonly property bool shortOfHeight: sections.bandsHeight + branchList.Layout.maximumHeight
        + remoteList.Layout.maximumHeight + worktreeList.Layout.maximumHeight + stashList.Layout.maximumHeight
        + tagList.Layout.maximumHeight > sections.height

    spacing: 0
    SidebarFilterRow {
        id: refFilter
        Layout.fillWidth: true
        onTextChanged: {
            sections.branchesModel.setFilter(refFilter.text)
            sections.remotesModel.setFilter(refFilter.text)
            sections.worktreesModel.setFilter(refFilter.text)
            sections.stashesModel.setFilter(refFilter.text)
            sections.tagsModel.setFilter(refFilter.text)
        }
        onFoldRequested: sections.foldRequested(true)
    }

    NavHeader {
        id: branchHead
        caption: qsTr("BRANCHES")
        kind: "branch"
        count: sections.branchesModel.total
        expanded: sections.expBranches || refFilter.text !== ""
        onToggled: sections.sectionToggled("branch")
        eye: sections.branchesModel.graphEye
        paneHand: sections.paneHand
        rows: branchList
        onGraphToggled: sections.branchesModel.toggleGraph("", true)
    }
    NavList {
        id: branchList
        sectionModel: sections.branchesModel
        // The rows under the stand-in are not under the hand on it.
        shield: headPin
        // Rows open their facts; the worktrees' model says which worktree holds each branch.
        offersFacts: true
        worktreesModel: sections.worktreesModel
        expanded: branchHead.showsRows
        kindHint: "branch"
        gestures: sections.gestures
        paneHand: sections.paneHand
        // With no row to ride above, the stand-in takes a row of its own: under the folder that closed over the
        // branch (`pinSeatRow`), else at the head of the list — and the list asks for that much more height, or the
        // row pushed down could not be read. **Not in an empty section**: its 1px of ground is an instruction
        // (user decision — `NavList`'s `Layout.maximumHeight`). The model's rows, not the view's `count`: a view with
        // no size yet applies the rows it holds back inside the refill this margin's write sets off, and says
        // `countChanged` there — a binding loop that drops the margin's second reading.
        topMargin: headPin.seated && !headPin.seatedUnder && sections.branchesModel.shownRows > 0 ? Theme.rowHeight : 0
        pinSeatRow: headPin.seatedUnder ? headPin.underRow : -1
        Layout.verticalStretchFactor: sections.sectionPull
        onRefActivated: (oidHex, hiddenKey) => sections.refActivated(oidHex, hiddenKey)
        onRefMenuRequested: (kind, name, full, oidHex, aim) => sections.refMenuRequested(kind, name, full, oidHex, aim)

        HeadPinRow {
            id: headPin
            // Kept off the scrolling content (rules-refs/app-ui.md「Flickable(ListView 含む)に宣言した子は
            // contentItem に養子入りする」).
            parent: branchList
            leadRoom: NavColumns.eyeLead
            pointed: sections.headPinPointed
                     || (branchList.pointedTipRow >= 0
                         && branchList.pointedTipRow === sections.branchesModel.headRow)
            branchesModel: sections.branchesModel
            // Opens the way the row it stands for does (デザイン規約 §左メニューの所作); on the bottom edge it grows
            // upward (`HeadPinRow.y`).
            opensFacts: true
            gestures: sections.gestures
            paneHand: sections.paneHand
            worktreesModel: sections.worktreesModel
            contentY: branchList.contentY
            viewHeight: branchList.height
            // The room a row opened above the seat took, which the seat moved down by (`HeadPinRow.roomAbove`).
            roomAbove: branchList.openIndex >= 0 && branchList.openIndex <= headPin.underRow
                       ? branchList.openRoom : 0
            width: branchList.width
            onActivated: oidHex => sections.refActivated(oidHex, "")
        }
    }

    NavHeader {
        id: remoteHead
        caption: qsTr("REMOTES")
        kind: "remote"
        count: sections.remotesModel.total
        holds: sections.remotesModel.holds
        expanded: sections.expRemotes || refFilter.text !== ""
        onToggled: sections.sectionToggled("remote")
        eye: sections.remotesModel.graphEye
        paneHand: sections.paneHand
        rows: remoteList
        onGraphToggled: sections.remotesModel.toggleGraph("", true)
        // The only band with a way to make its own rows, and whose control outlives the section going unavailable
        // (デザイン規約 §左メニューの所作).
        showAddRemote: true
        addHeld: sections.addHeld
        onAddRemoteRequested: sections.addRemoteRequested()
    }
    NavList {
        id: remoteList
        sectionModel: sections.remotesModel
        expanded: remoteHead.showsRows
        kindHint: "remote"
        gestures: sections.gestures
        paneHand: sections.paneHand
        // Rows open like BRANCHES ones and name a branch: the worktrees' model says which worktree holds it…
        offersFacts: true
        worktreesModel: sections.worktreesModel
        // …and the branches model where it stands, for a press on its name.
        branchesModel: sections.branchesModel
        remoteNames: sections.repoTab.remoteNames
        markedRemote: sections.repoTab.pushDefault
        originRemote: sections.repoTab.markedOrigin
        Layout.verticalStretchFactor: sections.sectionPull
        onRefActivated: (oidHex, hiddenKey) => sections.refActivated(oidHex, hiddenKey)
        onRefMenuRequested: (kind, name, full, oidHex, aim) => sections.refMenuRequested(kind, name, full, oidHex, aim)
        onRemoteMenuRequested: name => sections.remoteMenuRequested(name)
    }

    NavHeader {
        id: worktreeHead
        caption: qsTr("WORKTREES")
        kind: "worktree"
        count: sections.worktreesModel.total
        expanded: sections.expWorktree || refFilter.text !== ""
        onToggled: sections.sectionToggled("worktree")
        eye: sections.worktreesModel.graphEye
        paneHand: sections.paneHand
        rows: worktreeList
        onGraphToggled: sections.worktreesModel.toggleGraph("", true)
    }
    NavList {
        id: worktreeList
        sectionModel: sections.worktreesModel
        expanded: worktreeHead.showsRows
        kindHint: "worktree"
        gestures: sections.gestures
        paneHand: sections.paneHand
        // Rows open with the branch the worktree holds, read off BRANCHES. **No worktrees' model**: a row here *is*
        // a worktree.
        offersFacts: true
        branchesModel: sections.branchesModel
        Layout.verticalStretchFactor: sections.sectionPull
        onRefActivated: (oidHex, hiddenKey) => sections.refActivated(oidHex, hiddenKey)
        onRefMenuRequested: (kind, name, full, oidHex, aim) => sections.refMenuRequested(kind, name, full, oidHex, aim)
    }

    NavHeader {
        id: stashHead
        caption: qsTr("STASHES")
        kind: "stash"
        count: sections.stashesModel.total
        expanded: sections.expStashes || refFilter.text !== ""
        onToggled: sections.sectionToggled("stash")
        eye: sections.stashesModel.graphEye
        paneHand: sections.paneHand
        rows: stashList
        onGraphToggled: sections.stashesModel.toggleGraph("", true)
    }
    NavList {
        id: stashList
        sectionModel: sections.stashesModel
        expanded: stashHead.showsRows
        kindHint: "stash"
        gestures: sections.gestures
        paneHand: sections.paneHand
        // Rows open on their message whole, with no line under it (`NavFacts`).
        offersFacts: true
        Layout.verticalStretchFactor: sections.sectionPull
        // A stash is a commit: clicking shows its stashed changes in the details pane.
        onRefActivated: (oidHex, hiddenKey) => sections.refActivated(oidHex, hiddenKey)
        onRefMenuRequested: (kind, name, full, oidHex, aim) => sections.refMenuRequested(kind, name, full, oidHex, aim)
    }

    NavHeader {
        id: tagHead
        caption: qsTr("TAGS")
        kind: "tag"
        count: sections.tagsModel.total
        expanded: sections.expTags || refFilter.text !== ""
        onToggled: sections.sectionToggled("tag")
        eye: sections.tagsModel.graphEye
        paneHand: sections.paneHand
        rows: tagList
        onGraphToggled: sections.tagsModel.toggleGraph("", true)
    }
    NavList {
        id: tagList
        sectionModel: sections.tagsModel
        expanded: tagHead.showsRows
        kindHint: "tag"
        gestures: sections.gestures
        paneHand: sections.paneHand
        // Rows open on the remotes carrying the tag (デザイン規約 §左メニューの所作). `pushRemote` is the remote the
        // row's own menu acts on, so the lines read against the same one.
        offersFacts: true
        pushRemote: sections.repoTab.defaultRemote
        Layout.verticalStretchFactor: sections.sectionPull
        // Short of height, the ground gets nothing and this list ends on the column's foot, which the window's foot
        // lays out (`WindowPixels.reach`). Not otherwise: capped at its rows, it ends where they do, and the ground
        // under it takes the column's foot.
        Layout.bottomMargin: sections.shortOfHeight ? WindowPixels.reach(tagList) : 0
        onRefActivated: (oidHex, hiddenKey) => sections.refActivated(oidHex, hiddenKey)
        onRefMenuRequested: (kind, name, full, oidHex, aim) => sections.refMenuRequested(kind, name, full, oidHex, aim)
    }

    // Takes the height the sections have no rows for (`groundPull`). Needed: height nobody can take turns into gaps
    // between the sections. Every section stays capped at its rows, overflowing or not — one uncapped, and an empty
    // TAGS holds a third of the panel; only the rail's peek stretches (`NavList.stretch`). Headless: `nav-close`.
    Item {
        id: ground
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.verticalStretchFactor: sections.groundPull
    }
}
