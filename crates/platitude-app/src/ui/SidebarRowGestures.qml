import QtQuick
import platitude
import platitude.ui

// The sidebar's row gestures: which row was clicked last, and which one has a name box open in it. Held beside the
// lists: only one row at a time is either, in whichever section, and both outlive the delegates that show them
// (デザイン規約 §左メニューの所作). The pane keeps only aliases and readings of what is here (`activeKey` / `editKey` /
// `openKey` / `menuOpen` …) and one-line forwards (`stopEdit` / `submitEdit` / the `begin*` boxes / `activateRow` …);
// the lists and the peek take this object as `gestures:`.
//
// `import platitude` is load-bearing: `RepoTab` / `NavSectionModel` are Rust-registered types, and without it
// `RepoPage` loads as "unavailable" and no window comes up.
QtObject {
    id: gestures

    /// The pane these gestures belong to. Where a gesture leads is raised as the pane's signal — the page listens to
    /// the pane, and a second emitter would be a second answer.
    required property Item host
    required property RepoTab repoTab
    /// The names already there, which the box's verdict asks (`editVerdict`).
    required property NavSectionModel remotesModel
    required property NavSectionModel branchesModel
    required property NavSectionModel worktreesModel
    required property NavSectionModel tagsModel
    /// Each section's model by its kind (`SidebarPane.sectionModels`), for the rows the keys name (`rowOf`).
    required property var sectionModels
    /// The row `key` names (`NavList.keyOf`): its section, and what that section knows it by.
    function rowOf(key) {
        const cut = key.indexOf(":")
        return { "section": gestures.sectionModels[key.slice(0, cut)], "name": key.slice(cut + 1) }
    }

    /// The page's standing menu's door (`SidebarPane.menuDoor`), null while none stands — raised on these rows or
    /// anywhere else. One property: what is weighed is both at once, that a menu stands and whether it is the open
    /// row's.
    property var menuDoor: null
    /// The commit the history is on, empty while on none (`SidebarPane.hereOid`): the mark a click leaves is full only
    /// on a row naming it (`NavItemDelegate.markHere`).
    property string hereOid: ""
    /// The worktree's reading's revision, for the box's verdict (`NameVerdict.headRevision`).
    property int headRevision: 0
    readonly property bool menuOpen: gestures.menuDoor !== null

    /// The pane's write doors are held (`SidebarPane.doorsHeld`): no name box opens (`startEdit`). A double-click's
    /// switch is held, and told, at the page's one door for it (`activateRow`); a click, a fold and a scroll go on
    /// working (デザイン規約 §消す操作は先に画面から消す「消すのは行だけ、周りは生きたまま」).
    property bool held: false

    /// The sidebar's one `ReclickGesture` (one per surface — see its header). What the wait was
    /// aimed at is read at the click (`p`): by the time it runs out the row may be showing another name. Its mark and
    /// the box go with the list that carries them: the peek's close forgets the clicks (`SectionPeekPopup`), a fold
    /// stops the box (`SidebarPane.applyFold`), a press elsewhere stops it (`RepoPage.releasePressedAway`). Headless:
    /// `nav-reclick` / `nav-reclick-away`, `nav-rename-drop fold|away`.
    property ReclickGesture reclick: ReclickGesture {
        onRenameAsked: (key, p) => {
            // The refusal opens no box and writes nothing, so held doors do not silence it — as on the graph's chip.
            if (p.refused !== undefined) {
                gestures.stopEdit()
                gestures.host.renameRefused(p.kind, p.named, p.refused)
            } else {
                gestures.startEdit(p.kind, key, "rename", p.id, "", gestures.typedName(p.kind, p.id, p.name))
            }
        }
    }
    property alias activeKey: gestures.reclick.activeKey
    /// The name a row is typed and renamed by: a stash's message (the row is known by its commit), a worktree's folder
    /// (git knows it by its path), a remote branch without the remote it lives on, and the id for everything else —
    /// the full name (`feature/login`), never the last part a folder row shows: retyped, that would quietly take the
    /// branch out of its folder.
    function typedName(kind, id, name) {
        return kind === "stash" || kind === "worktreeFolder" ? name
             : kind === "remote" ? gestures.remoteBranchHalf(id) : id
    }
    property string editKey: ""
    property string editKind: ""
    property string editMode: ""
    property string editId: ""
    property string editOid: ""
    property string editText: ""
    function remoteBranchHalf(id) {
        return gestures.remotesModel.remoteBranchOf(id).branch
    }
    /// What the box may accept, and why not — the verdict the graph's box is given too (`NameVerdict`).
    readonly property NameVerdict editVerdict: NameVerdict {
        repoTab: gestures.repoTab
        headRevision: gestures.headRevision
        remotesModel: gestures.remotesModel
        worktreesModel: gestures.worktreesModel
        branchesModel: gestures.branchesModel
        tagsModel: gestures.tagsModel
        open: gestures.editKey !== ""
        waiting: gestures.editWaiting
        mode: gestures.editMode
        kind: gestures.editKind
        rowId: gestures.editId
        text: gestures.editText
    }
    readonly property bool editRefused: gestures.editVerdict.refused
    readonly property string editRefusedWhy: gestures.editVerdict.refusedWhy
    readonly property var editRefusedMarks: gestures.editVerdict.refusedMarks
    readonly property string editRefusedMark: gestures.editVerdict.refusedMark

    function startEdit(kind, key, mode, id, oid, text) {
        // The one door into the box (the second click, a tag row's double-click and the menu's four `begin*`), so the
        // hold is asked here: a box opened while the doors are held would take a name nothing can be done with.
        if (gestures.held)
            return
        // The box opens where the row is; folded, that is the peek beside the rail, and the list stays folded
        // (`SectionPeekPopup`). The box holds the peek open the way a menu does (`pinned`).
        gestures.editKind = kind
        gestures.editMode = mode
        gestures.editId = id
        gestures.editOid = oid
        gestures.editText = text
        gestures.editOpenedWith = text
        // A new box waits on nothing: a rename still out elsewhere lands without taking it down (`renameLanded`).
        gestures.editWaiting = false
        gestures.editKey = key
    }
    /// What the box opened holding — a worktree's folder name, which is no rename to send back (git knows the worktree
    /// by its path, `editId`).
    property string editOpenedWith: ""
    function stopEdit() {
        // A box coming down spends the gesture that opened it (as `GraphPane.stopNaming` does), or the next click on
        // the same row reopens it a window later — a blink.
        if (gestures.editKey !== "")
            gestures.forgetClicks()
        gestures.editKey = ""
        gestures.editText = ""
        gestures.editMode = ""
        gestures.editWaiting = false
    }
    /// Sends what is typed without asking the box's refusal (`editRefused`): Enter is held back by the box itself
    /// (`NavNameBox`), so a caller that is not the box — a run — asks `editRefused` first, the gate a hand's Enter
    /// goes through (`rename-taken`).
    function submitEdit(text) {
        const kind = gestures.editKind
        const id = gestures.editId
        const oid = gestures.editOid
        const mode = gestures.editMode
        // Enter on a new box nobody has typed in leaves it standing, as on a refused one; the verdict refuses it
        // nothing (`NameVerdict.refusedWhy`).
        if ((mode === "branch" || mode === "tag" || mode === "worktree") && text.trim() === "")
            return
        // What the box opened holding, as `typedName` put it there: a stash's message and a folder's name are no ids.
        const was = kind === "worktreeFolder" || kind === "stash" ? gestures.editOpenedWith
                  : kind === "remote" ? gestures.remoteBranchHalf(id) : id
        if (mode === "branch") {
            gestures.stopEdit()
            gestures.host.branchAtRequested(oid, text.trim())
            return
        }
        if (mode === "worktree") {
            gestures.stopEdit()
            gestures.host.worktreeAtRequested(oid, text.trim())
            return
        }
        if (mode === "tag") {
            gestures.stopEdit()
            gestures.host.tagAtRequested(oid, text.trim())
            return
        }
        // The name it opened with, unchanged: not a rename, just the way out.
        if (text.trim() === was.trim()) {
            gestures.stopEdit()
            return
        }
        // A rename keeps its box until git answers (デザイン規約 §答えの要らない報せ; user decision — ask before
        // changing): git can still turn it down for what nothing here could know (another git holding a lock — in
        // that moment, or a lock file a crashed git left —, a name taken since the press, a rebase or bisect stopped
        // since in another worktree), and a box closed first loses what was typed. The page takes it down on the
        // landing (`RepoPage.absorbWriteResult`).
        gestures.editWaiting = true
        gestures.host.renameSubmitted(kind, id, text.trim())
    }
    /// A rename is out and git has not answered; the answer takes the box down, or leaves it holding the name to try
    /// again — the report says why, and the name was not what git turned down. So the box takes no refusal frame, and
    /// for a lock Enter simply tries again. The words are the report bar's, never git's (user decision — ask before
    /// changing); git's are under the row in the log. A rename with no box to go back to — a half-done one, whose row
    /// could not be found — closes the box and leaves the bar alone (`ReportWords.renameStillOpen`).
    property bool editWaiting: false
    function renameLanded() {
        if (gestures.editWaiting)
            gestures.stopEdit()
    }
    function renameRefused() {
        if (!gestures.editWaiting)
            return
        gestures.editWaiting = false
        // Held for another try, which a row gone while git was asked has none of.
        gestures.closeGoneBox()
    }
    /// The panel's hand (`HandWatch`), which the open row's seat reads: a row the rows moved under opens only once
    /// the hand has moved.
    property HandWatch hand: null
    /// The open row and its seat (`OpenRowSeat`), read here by the names the rows and the runs use.
    readonly property OpenRowSeat openRow: OpenRowSeat {
        id: openRowSeat
        hand: gestures.hand
        menuDoor: gestures.menuDoor
        editKey: gestures.editKey
        host: gestures.host
    }
    readonly property alias openKey: openRowSeat.openKey
    readonly property alias openSeat: openRowSeat.seat
    readonly property alias menuOnOpenRow: openRowSeat.menuOnRow
    /// `rowsRebuilt` a turn later, once however many sections changed in this one (`NavList`).
    readonly property TurnLater rowsRebuiltLater: TurnLater {
        id: rowsRebuiltLater
        onTriggered: gestures.rowsRebuilt()
    }
    function openFacts(key, at, row, now, model, name) {
        openRowSeat.openFacts(key, at, row, now, model, name)
    }
    function rowsRebuilt() {
        gestures.closeGoneBox()
        openRowSeat.rowsRebuilt()
    }
    /// A box stands on what its row names, not on the place it is listed at (user decision — ask before changing): a
    /// stash's row is known by its commit (`NavList.keyOf`), so an entry put on or taken off above it moves the box
    /// down or up with its own row. That row gone from its section — deleted, pruned or renamed by another git —, the
    /// box comes down (`stopEdit`): a box keyed on no row would hold the questions git's answers raise
    /// (`RepoPage.askRoom`), the rows that open under the hand (`OpenRowSeat.blockedBy`) and the folded rail's peek for
    /// nothing. A row a filter or a fold hides is listed still (`NavSectionModel.lists`), and a rename that is out
    /// takes its own row away: that box is git's answer's (`editWaiting`). Asked a turn after the rows changed
    /// (`rowsRebuiltLater`): inside the model's own news it would be borrowed twice. Headless: `box-reread nav`.
    function closeGoneBox() {
        if (gestures.editKey === "" || gestures.editWaiting)
            return
        const row = gestures.rowOf(gestures.editKey)
        if (!row.section.lists(row.name))
            gestures.stopEdit()
    }
    function closeFacts(key, now) {
        openRowSeat.closeFacts(key, now)
    }

    /// A click landed on `key`: a box open on any other row is dropped without asking, typing and all. Which row was
    /// clicked is the gesture's own to remember (`reclick`).
    function noteClick(key) {
        if (gestures.editKey !== "" && gestures.editKey !== key)
            gestures.stopEdit()
    }
    /// A line of an open row's facts was pressed (`NavRowFacts`): the graph goes to the commit it names and the panel
    /// stays (デザイン規約 §左メニューの所作「行き先はグラフ」, user decision): the graph lands where a single click on
    /// that name's own row would, and the panel neither moves its selection to that row nor scrolls. The row `key`
    /// (`NavList.keyOf`) — the row the press was in — becomes the one last clicked (`bgSelected`) but arms nothing — a
    /// line was pressed, not the row's name; pressing that row's name afterwards is an ordinary second click, spaced
    /// from `press`, the press the line's click is made of (`ReclickGesture.land`).
    function followLine(key, to, press) {
        gestures.noteClick(key)
        gestures.reclick.land(key, press)
        gestures.host.refActivated(to.oid, gestures.hiddenKeyAt(to))
    }
    /// What keeps the row `to` goes to (`NavFacts.place`) off the graph, as that row's own click says it
    /// (`NavList.refActivated`).
    function hiddenKeyAt(to) {
        const row = gestures.rowOf(to.key)
        return row.section.hiddenKeyOf(row.name)
    }
    /// The rows this gesture was made on have gone (the folded rail's peek closed): the memory and the wait go with
    /// them, or the next visit's first click comes up as a second one (the three teardowns: `reclick` above).
    function forgetClicks() {
        gestures.reclick.forget()
    }
    /// Double-click: where the row leads (デザイン規約 §左メニューの所作).
    function activateRow(kind, name, full, oidHex) {
        // Held doors are each target's own to answer for: the page turns the switch away and says so
        // (`RepoPage.pressHeld`), and the tag row's box does not open (`startEdit`). A worktree row goes through —
        // moving to another worktree writes nothing here (a branch it takes there goes through that worktree's door,
        // `WorktreeBranchFlow`), and the running write outlives the page that asked for it
        // (`RepoSession::close`, デザイン規約 §左メニューの所作「履歴を書き換える write が走っている間は、戸だけ閉じる」).
        const id = full !== "" ? full : name
        if (GitFacts.namesBranch(kind))
            gestures.host.refSwitchRequested(kind, id)
        else if (kind === "worktree")
            gestures.host.worktreeActivated(full)
        else if (kind === "tag")
            // A tag is a mark: the row offers the branch that would make it somewhere to carry on from.
            gestures.startEdit(kind, "tag:" + id, "branch", id, oidHex, "")
        // A stash is a shelf, and a folder a heading: both stay put.
    }
    /// The menu's way into the rename box, for anyone who cannot use the two-click gesture.
    function beginRename(kind, id, text) {
        // On the row it names: a worktree's folder is renamed on the WORKTREES row (`NavList.keyOf`).
        const row = kind === "worktreeFolder" ? "worktree" : kind
        gestures.startEdit(kind, row + ":" + id, "rename", id, "", text)
    }
    /// The new-branch box on any row that names a commit, not just a tag's.
    function beginBranchAt(kind, id, oidHex) {
        gestures.startEdit(kind, kind + ":" + id, "branch", id, oidHex, "")
    }
    /// The same box for a new tag. One field, four modes, told apart by the placeholder, the frame and what it opens
    /// holding (`NavNameBox`).
    function beginTagAt(kind, id, oidHex) {
        gestures.startEdit(kind, kind + ":" + id, "tag", id, oidHex, "")
    }
    /// …and for a new branch out in a worktree of its own (`Create worktree here…`).
    function beginWorktreeAt(kind, id, oidHex) {
        gestures.startEdit(kind, kind + ":" + id, "worktree", id, oidHex, "")
    }
}
