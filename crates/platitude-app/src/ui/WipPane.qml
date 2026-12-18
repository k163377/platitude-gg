pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude
import platitude.ui
import platitude.ui.pixel
import platitude.ui.face
import platitude.ui.input
import platitude.ui.words

// Right pane, worktree (WIP) mode: the changed files, one list per bucket with stage/unstage affordances, over
// the commit editor pinned to the pane's bottom.
//
// The parts are out (`WipBucketPane` per bucket, `WipCommitBlock` with the editor and the stopped operation's card,
// `FileRowWalk`, `TreeViewToggle`, `EolHoverCard`); what is left is what they share: the choice keyed
// `<bucket>:<path>` across the bucket lists, and the row lookups (`rowAt` / `rowFor`, walking each list's
// `itemAtIndex`) that `RepoPage` (`readOne`) and the automation (`rowAt` / `rowFor` / `chooseOnly` / `pointEol`) call
// directly. Moving it out only adds wiring to hand the lists and keys back. The EOL card and its seat (`pointEol` /
// `eolKeep`) stay with it: the card is placed from `rowIn(bucket, path)` and the pane's own coordinates.
ColumnLayout {
    id: wipPane

    required property var repoTab
    required property var worktree
    /// One model per bucket run, each showing its own run and answering about the whole tree
    /// (`NavSectionModel::attach_worktree`) — so `unstagedModel`, the unstaged one, is where the pane asks the
    /// tree.
    required property var unstagedModel
    required property var conflictsModel
    required property var stagedModel
    // Mirrored page state; `headPublished` shows the warning tag.
    property bool amending: false
    property bool headPublished: false
    /// Stands in for the pointer on a file row, for the cut-down row's tooltip (_PGG_AUTO_ACT=path-tip); -1 is none.
    property int pointedTipRow: -1
    /// A page's right-click menu is standing over this pane — the menus are the page's, so only it can say
    /// (デザイン規約 §メニュー).
    property bool menuStanding: false
    /// The worktree file the middle pane is reading, empty while the graph is there: what the arrows walk from
    /// (`FileRowWalk`). Its light is this list's own choice — see `readOne`: one highlight only, since every state
    /// a row wears beside it gets read as a contrast difference over which one is meant now. A plain click chooses the
    /// row and reads it in one.
    property string readBucket: ""
    property string readPath: ""
    /// The file being read, keyed as the rows are, and **empty unless both halves are there**: the page empties them
    /// one binding at a time (`RepoPage.closeDiff`), and a half-state key names no row. One key, not the pair: the
    /// halves come down separate bindings from one source, and a handler on one of them reads the other a beat late.
    readonly property string readKey:
        wipPane.readBucket === "" || wipPane.readPath === ""
        ? "" : GitFacts.fileKey(wipPane.readBucket, wipPane.readPath)
    /// The row the reading was last on.
    property string wasRead: ""
    /// The reading going away, by any door — a second click, `✕`, Escape — takes its row out of the choice —
    /// **only where that row was the whole of it**: several lit rows are a choice made for staging or discarding, and
    /// a diff standing on one of them was no reason the rest were chosen. Headless: the `wip-shut` / `changes-shut`
    /// pair.
    onReadKeyChanged: {
        if (wipPane.readKey === "" && wipPane.soleChosen !== "" && wipPane.soleChosen === wipPane.wasRead)
            wipPane.clearChoice()
        wipPane.wasRead = wipPane.readKey
    }

    /// Whoever the typed message credits, in the records the details pane's line is fed (`encode::mates_of`).
    readonly property var messageMates: GitFacts.coAuthorsOf(commitBlock.bodyText)
    /// One record per person.
    readonly property int mateCount: wipPane.messageMates.length
    /// Stands in for the pointer on the signing tick in the commit button (`commit-face`).
    property bool signingPointedAt: false
    /// What it puts on screen, for the headless report: the tooltip's own visible (the output side).
    readonly property bool signingTipShown: commitBlock.signingTipShown
    /// Where a press lands it. Detached, the chip says git's own `HEAD` — naming nothing would read as "somewhere".
    readonly property string commitTarget: wipPane.worktree.headCalled

    signal amendToggled(bool on)
    signal commitClicked()
    signal fileActivated(string bucket, string path, string origPath)
    /// The arrows walked onto another file. A signal of its own: a click on the file already open closes the
    /// diff, and holding Down keeps it open (`FileRowWalk`).
    signal fileWalked(string bucket, string path, string origPath)
    /// Right-click on a file row; the page owns the menu because delegates are recycled out from under an open popup.
    signal fileMenuRequested(string bucket, string path)

    /// Tree or flat paths — one choice for all three lists. **The page applies it**: the choice outlives this pane,
    /// and the pane another worktree is read in has the same toggle (`RepoPage.setWipTreeView`).
    signal treeViewChosen(bool tree)

    /// Automation: run one of the stopped operation's held rows to its end, named by its flag (`OpExitCard`).
    function completeOpExit(code) {
        return commitBlock.completeOpExit(code)
    }
    /// Automation: whether the card offers that row at all.
    function offersOpExit(code) {
        return commitBlock.offersOpExit(code)
    }
    /// Automation: press the button that finishes things, the way a click does.
    function pressCommit() {
        if (!commitBlock.commitEnabled)
            return false
        wipPane.commitClicked()
        return true
    }

    // ---- how the buckets share the pane ------------------------------
    // Even shares, and a share a bucket cannot fill goes to the ones that can (デザイン規約 §バケツごとの一覧と、ペインの分け方).
    // **One list per bucket**, conflicts → unstaged → staged, each with its own heading and scroll (user decision — ask
    // before changing): joined into one, 70 unstaged files push the staged ones out of the pane, and the side that
    // makes the commit is off screen. Only rows are shared out — a heading and the hairline between buckets are not
    // a bucket's to give up. The list keeps its floor, headings included, as the window shrinks (`listFloor`).
    // **The headings stand at 0 and do not scroll**: with nothing staged the pane would never say where staging goes;
    // after `Stage all` it would lose the heading that says where to take things back, and the next unstage would grow
    // one under the hand; and `Stage all` is about the whole bucket, not the rows it rides with. **The conflicts
    // bucket alone comes and goes**: while git is in the middle of nothing, nothing can land there, and it would name
    // a place with nowhere to go.

    /// **A clean tree stands no bucket**: a `(0)` heads nothing.
    readonly property bool bucketsStanding: wipPane.unstagedModel.total > 0
    /// The standing buckets, top to bottom — what everything reaching across buckets reads.
    readonly property var bucketPanes:
        conflictsBucket.visible ? [conflictsBucket, unstagedBucket, stagedBucket]
                                : [unstagedBucket, stagedBucket]
    /// Rows above the unstaged bucket in the pane's numbering.
    readonly property int conflictRows: conflictsBucket.visible ? conflictsBucket.rows : 0
    /// A heading each and the hairline between neighbours: both always stand, so neither is in the room shared out.
    readonly property real bucketFrame:
        wipPane.bucketPanes.length * Theme.rowHeight
        + (wipPane.bucketPanes.length - 1) * Theme.borderWidth
    readonly property real bucketRoom: Math.max(0, buckets.height - wipPane.bucketFrame)
    /// Each bucket's row room, always in the order conflicted / unstaged / staged.
    readonly property var bucketSeats: wipPane.shareOut(wipPane.bucketRoom, [
        conflictsBucket.visible ? conflictsBucket.wants : -1,
        unstagedBucket.wants,
        stagedBucket.wants])
    /// Shares `room` out between the buckets. `wants` is what each would take unhindered, in the same order as the
    /// answer, and **-1 for a bucket that is not standing**. Spare room is split evenly — handed to the last one, one
    /// file against none draws an empty bucket holding the whole pane over the file pressed into a single row.
    function shareOut(room, wants) {
        const out = []
        const standing = []
        for (let i = 0; i < wants.length; i++) {
            out.push(0)
            if (wants[i] >= 0)
                standing.push(i)
        }
        if (standing.length === 0)
            return out
        const asked = standing.slice().sort((a, b) => wants[a] - wants[b])
        let left = room
        for (let i = 0; i < asked.length; i++) {
            const at = asked[i]
            out[at] = Math.min(wants[at], left / (asked.length - i))
            left -= out[at]
        }
        const spare = left / standing.length
        for (let i = 0; i < standing.length; i++)
            out[standing[i]] += spare
        return out
    }

    // ---- which rows are chosen -------------------------------------
    // Held here, keyed `<bucket>:<path>`, because a delegate is recycled the moment its row scrolls off.
    property var chosenKeys: ({})
    property int chosenCount: 0
    /// The file the next Shift-click reaches from, as `<bucket>:<path>` — held by its file and placed in the pane's
    /// numbering at that click (`rowIndexOf`), as the graph holds its anchor by commit (`RepoPage.chosenAnchorOid`): a
    /// place outlives the rows it counted — a stage press moves a row ahead of git, a status read brings or takes rows
    /// — and would then reach from another file. Gone from the lists, a Shift-click chooses its own row alone.
    property string anchorKey: ""
    /// The one chosen row, as `<bucket>:<path>`, and empty unless exactly one is.
    readonly property string soleChosen: {
        if (wipPane.chosenCount !== 1)
            return ""
        for (const key in wipPane.chosenKeys)
            return key
        return ""
    }
    function isChosen(bucket, path) {
        return wipPane.chosenKeys[GitFacts.fileKey(bucket, path)] === true
    }
    /// The chosen files across all buckets, in standing order, as `{ bucket, fullName }`. **Asked of the models**
    /// (`keyAt` → `NavSectionModel.fileKeyAt`), as are `rowIndexOf` / `chooseRange` and the numbering: the view builds
    /// delegates only for the rows on screen, so a walk over them would silently cut a Shift range, and what a
    /// discard, stash or stage takes, down to the screen.
    function chosenRows() {
        const out = []
        for (let i = 0; i < wipPane.rowCount(); i++) {
            const key = wipPane.keyAt(i)
            const row = key !== "" && wipPane.chosenKeys[key] === true ? wipPane.rowOfKey(key) : undefined
            if (row !== undefined)
                out.push(row)
        }
        return out
    }
    /// The row a key names (`GitFacts.fileOfKey`); `undefined` for a key that names none.
    function rowOfKey(key) {
        const file = GitFacts.fileOfKey(key)
        return file === undefined ? undefined : { bucket: file.bucket, fullName: file.path }
    }
    /// The pane's row numbering across standing buckets, counted off the models, and the key at a place in it (empty
    /// for a folder row).
    function rowCount() {
        const standing = wipPane.bucketPanes
        let out = 0
        for (let i = 0; i < standing.length; i++)
            out += standing[i].rows
        return out
    }
    function keyAt(index) {
        const standing = wipPane.bucketPanes
        let at = index
        for (let i = 0; i < standing.length; i++) {
            if (at < standing[i].rows)
                return standing[i].model.fileKeyAt(at)
            at -= standing[i].rows
        }
        return ""
    }
    /// The delegate at a place in the rows — only for the automation's clicks and placing a card against its row. Null
    /// for a row the view has not built; walks over the choice go through [`keyAt`].
    function rowAt(index) {
        const standing = wipPane.bucketPanes
        let at = index
        for (let i = 0; i < standing.length; i++) {
            if (at < standing[i].rows)
                return standing[i].list.itemAtIndex(at)
            at -= standing[i].rows
        }
        return null
    }
    /// The menu key on a bucket's list (デザイン規約 §メニュー のキーボード): the choice's menu as a right-click on a
    /// chosen row raises it (`NavItemDelegate.rowPressed`), standing under the left end of the row the keyboard came
    /// with — the last one pressed or walked onto (`anchorKey`), or the first chosen row the lists still show where
    /// that one has left the choice or the lists (a status read took its file away, and the rest of the choice
    /// stands). The row comes on screen first, as little as will do. No chosen row shown, nothing opens; nor while no
    /// bucket's list holds the keyboard (`KeyMenu.answer` comes here from anything inside the pane). Says whether a
    /// row was asked.
    function menuFromKeys() {
        if (wipPane.chosenCount === 0 || !wipPane.bucketPanes.some(pane => pane.list.activeFocus))
            return false
        let at = wipPane.chosenKeys[wipPane.anchorKey] === true ? wipPane.rowIndexOf(wipPane.anchorKey) : -1
        for (let i = 0; at < 0 && i < wipPane.rowCount(); i++) {
            if (wipPane.chosenKeys[wipPane.keyAt(i)] === true)
                at = i
        }
        const standing = wipPane.bucketPanes
        for (let i = 0; i < standing.length && at >= 0; i++) {
            if (at >= standing[i].rows) {
                at -= standing[i].rows
                continue
            }
            const list = standing[i].list
            list.positionViewAtIndex(at, ListView.Contain)
            // A row the move brought on is built at the next polish; the menu needs it now.
            list.forceLayout()
            const item = list.itemAtIndex(at)
            if (!item)
                return false
            KeyMenu.ask(item.mapToItem(null, Qt.point(0, Theme.rowHeight)),
                        () => item.rowPressed(Qt.RightButton, Qt.NoModifier))
            return true
        }
        return false
    }
    /// Makes one row the whole of the choice — a plain click, or a right-click outside the choice before its menu
    /// (the menu acts on what is lit).
    function chooseOnly(bucket, path) {
        wipPane.applyClick(bucket, path, Qt.NoModifier)
    }
    /// A file is being read without a click saying so (`RepoPage.followEmptySide`, or an arrow): the choice follows
    /// it — left behind, the light would name a file nobody is reading.
    function readOne(bucket, path) {
        if (wipPane.chosenCount !== 1 || !wipPane.isChosen(bucket, path))
            wipPane.chooseOnly(bucket, path)
    }

    // ---- walking the files with the arrow keys ------------------------
    // The light this list already had is the choice, so a step moves the choice; the reading follows a beat later
    // (`FileRowWalk.noteStep`). A step from a choice of several folds it to the row landed on (`chooseOnly`).
    FileRowWalk {
        id: fileWalk
        // The arrows cross from one bucket's list into the next.
        sides: {
            const standing = wipPane.bucketPanes
            const out = []
            for (let i = 0; i < standing.length; i++)
                out.push({ view: standing[i].list, model: standing[i].model })
            return out
        }
        readBucket: wipPane.readBucket
        readPath: wipPane.readPath
        onStepped: (bucket, path) => wipPane.chooseOnly(bucket, path)
        onLanded: (bucket, path, origPath) => wipPane.fileWalked(bucket, path, origPath)
    }
    /// Automation only: the walk itself, for a run that presses the arrows and reads where they landed (as
    /// `GraphPane.view`).
    readonly property alias filesWalk: fileWalk
    function clearChoice() {
        wipPane.chosenKeys = ({})
        wipPane.chosenCount = 0
        wipPane.anchorKey = ""
    }
    /// Returns whether the diff should follow the click: adding to a choice is about the choice. Only a Shift-click
    /// asks the lists where files stand (`rowIndexOf`): the rest are keyed by the file the click names.
    function applyClick(bucket, path, modifiers) {
        const key = GitFacts.fileKey(bucket, path)
        if (modifiers & Qt.ShiftModifier) {
            const anchor = wipPane.anchorKey === "" ? -1 : wipPane.rowIndexOf(wipPane.anchorKey)
            if (anchor >= 0) {
                wipPane.chooseRange(anchor, wipPane.rowIndexOf(key))
                return false
            }
        }
        if (modifiers & Qt.ControlModifier) {
            // A fresh object every time: the rows follow this property, and assigning the same one back changes nothing
            // to follow.
            const next = ({})
            for (const k in wipPane.chosenKeys)
                next[k] = true
            if (next[key] === true)
                delete next[key]
            else
                next[key] = true
            wipPane.chosenKeys = next
            wipPane.chosenCount = Object.keys(next).length
            wipPane.anchorKey = key
            return false
        }
        const only = ({})
        only[key] = true
        wipPane.chosenKeys = only
        wipPane.chosenCount = 1
        wipPane.anchorKey = key
        return true
    }
    /// Where in the pane's numbering a key sits; -1 for a row no bucket is showing. **Each bucket is asked once** —
    /// a per-row walk would cross the bridge once per changed file on every Shift-click; a key shows in exactly one
    /// run, so the first owner is the answer.
    function rowIndexOf(key) {
        const named = wipPane.rowOfKey(key)
        if (named === undefined)
            return -1
        const standing = wipPane.bucketPanes
        let before = 0
        for (let i = 0; i < standing.length; i++) {
            const at = standing[i].model.rowOfFileIn(named.bucket, named.fullName)
            if (at >= 0)
                return before + at
            before += standing[i].rows
        }
        return -1
    }
    /// Every file row between two places in the pane's numbering, ends included — a Shift-click's reach, **rows
    /// scrolled past included**.
    function chooseRange(from, to) {
        if (from < 0 || to < 0)
            return
        const lo = Math.min(from, to)
        const hi = Math.max(from, to)
        const next = ({})
        for (let i = lo; i <= hi; i++) {
            const key = wipPane.keyAt(i)
            if (key !== "")
                next[key] = true
        }
        wipPane.chosenKeys = next
        wipPane.chosenCount = Object.keys(next).length
    }

    // ---- the marks that come out together ---------------------------
    // The marks on every row a press would move come out as the pointer reaches one of them (デザイン規約
    // §バケツごとの一覧と、ペインの分け方): the row's end has no place to say a count, so the rows that move say it
    // themselves. Held here, keyed like the choice, because delegates are recycled.
    property string stageHotKey: ""
    function showStageTools(bucket, path) {
        wipPane.stageHotKey = GitFacts.fileKey(bucket, path)
    }
    /// A row's mark under the hand asks for the line-ending card, which speaks for the file `path` names in `bucket`
    /// — the same path in two buckets is two rows, each with a change of its own to say, so the target is the row's
    /// (`eol:file:<bucket>:<path>`), and the warning data is that bucket's model's. The ask is the seat's from there
    /// (`eolKeep`: the rest, the hand inside the card holding it, the beat, a dismissal not put back under the same
    /// still hand). The target is alive while that bucket still marks the path (`NavSectionModel.eolMarked`), which
    /// the pane weighs again on every status read (`weighEol`), not only as the card opens.
    function pointEolIn(bucket, path) {
        eolKeep.point({ "key": wipPane.eolKey(bucket, path), "kind": "file", "bucket": bucket, "path": path,
                        "alive": () => wipPane.modelOf(bucket).eolMarked(path) })
    }
    function unpointEolIn(bucket, path) {
        eolKeep.unpoint(wipPane.eolKey(bucket, path))
    }
    function eolKey(bucket, path) {
        return "eol:file:" + GitFacts.fileKey(bucket, path)
    }
    /// Automation (hover cannot be injected): the row of `path` in the first bucket marking it, asked for as a hand
    /// on its mark asks, and asked again until the card is up — the marks arrive with the status read, and a re-ask
    /// for the one already resting keeps the rest. A row's key (`GitFacts.fileOfKey`) names the bucket; a key whose
    /// head is no bucket here is a bare path, colons and all.
    function pointEol(arg) {
        const keyed = GitFacts.fileOfKey("" + arg)
        const named = keyed !== undefined && wipPane.modelOf(keyed.bucket) !== null
        const bucket = named ? keyed.bucket : wipPane.bucketMarking(arg)
        if (bucket === "")
            return
        wipPane.pointEolIn(bucket, named ? keyed.path : arg)
    }
    function modelOf(bucket) {
        return bucket === "conflicts" ? wipPane.conflictsModel
             : bucket === "unstaged" ? wipPane.unstagedModel
             : bucket === "staged" ? wipPane.stagedModel : null
    }
    function bucketMarking(path) {
        for (const bucket of ["unstaged", "staged", "conflicts"]) {
            if (wipPane.modelOf(bucket).eolMarked(path))
                return bucket
        }
        return ""
    }
    /// The targets out, resting or kept, weighed against the marks as they stand now — **two questions**: whether the
    /// warning is still there (a warning gone with the status read, the row moved to the other bucket, the staged
    /// count fallen to nothing — the card goes, with the hand inside it as much as elsewhere), and, where it is, what
    /// it says now. **The same path is not the same warning**: a file rewritten in place keeps its mark and changes
    /// its kind or its count, so the card out names the row to its model again and takes the sentence that comes back
    /// (`NavSectionModel.pointEol`, which rebuilds it from the marks the read brought) — swapped in place, as the
    /// button's count is. Where the row went is the pane's to weigh as the read lands (`rowKeep`).
    function weighEol() {
        eolKeep.forget(target => target.alive !== undefined && !target.alive(), "gone")
        const target = eolKeep.target
        if (!eolKeep.shown || target === null || target.kind !== "file")
            return
        wipPane.modelOf(target.bucket).pointEol(target.path)
        wipPane.builtEolCard().notice = wipPane.pointedEolText
    }
    /// The card is out, or resting, for a row of `bucket`.
    function eolCardIn(bucket) {
        const target = eolKeep.target
        return (eolKeep.shown || eolKeep.waiting) && target !== null && target.kind === "file"
            && target.bucket === bucket
    }
    /// The rest ran out on the row named: the card opens under it, placed from the row — a row is a pane wide at
    /// most, so never far from the hand, and a pointer and the automation land the card alike. The marked row tells
    /// its bucket's model it is the one being read, so the card's sentence is built for it alone (`NavItem::eol_mark`).
    function openEolCard(bucket, path) {
        const row = wipPane.rowIn(bucket, path)
        if (row === null) {
            eolKeep.refuse()
            return
        }
        wipPane.pointedEolBucket = bucket
        wipPane.modelOf(bucket).pointEol(path)
        const at = row.mapToItem(wipPane, Qt.point(0, row.height))
        const eolCard = wipPane.builtEolCard()
        eolCard.path = path
        eolCard.notice = wipPane.pointedEolText
        eolCard.x = at.x + Theme.spaceMd
        eolCard.anchorY = at.y
        eolCard.above = false
        eolCard.open()
    }
    /// The row of `path` in `bucket`, null while the view has not built it.
    function rowIn(bucket, path) {
        const standing = wipPane.bucketPanes
        for (let i = 0; i < standing.length; i++) {
            if (standing[i].section !== bucket)
                continue
            for (let at = 0; at < standing[i].rows; at++) {
                const row = standing[i].list.itemAtIndex(at)
                if (row && row.fullName === path)
                    return row
            }
        }
        return null
    }
    /// Puts the commit button's card out without a pointer, the way the rows' is put out.
    property bool pointAtCommit: false
    /// The button is warning and the pointer (or a headless run) is on it: the card is asked for, and comes after
    /// the usual rest (規約 §hover のツールチップ「補足は待ってから開く」), as a row's does (user decision — ask before
    /// changing: the same card adds the same kind of fact, whether its target is in the list or not). Only staged
    /// files warn the button: a commit takes the index (`WipCommitBlock.eolWarned`). **The warning asks too**: the
    /// card is put out by a function (`openCommitCard`), so an ask read on the pointer's edges alone goes stale under
    /// a still pointer —
    /// the button answers for the pane as the pointer found it, usually mid-write after `Stage all`, not warning yet.
    /// The file rows need no such binding: a read moves only the rows it changed, and the row under the hand is
    /// weighed by `rowKeep`; the button is not a row. When the rest is over the seat reads the target again (`alive`).
    readonly property bool commitCardAsked:
        commitBlock.commitWarned && (commitBlock.commitPointed || wipPane.pointAtCommit)
    // Its own kind of target, apart from the files' (a file may be named `commit`).
    onCommitCardAskedChanged: {
        if (wipPane.commitCardAsked)
            eolKeep.point({ "key": "eol:button", "kind": "button", "alive": () => commitBlock.commitWarned })
        else
            eolKeep.unpoint("eol:button")
    }
    /// **The count moving while the card stands swaps its words in place** — sitting the rest out again would take
    /// the card down under a reading hand (規約「戻る手は即通す」) — and a count fallen to nothing takes it down, as any
    /// warning gone does.
    Connections {
        target: wipPane.worktree
        function onEolStagedCountChanged() {
            wipPane.weighEol()
            if (eolKeep.shownFor("eol:button"))
                wipPane.openCommitCard()
        }
    }
    // A status read that brings anything tells the buckets' rows that went, came or changed — a mark that moved alone
    // included (a file saved over in place: `models::nav::drain` counts it as news) — and says `changed` after; the
    // marks come with it (`NavSectionModel.eolMarked`). Weighed a turn later, once: the weighing names the row to the
    // model again, which is a call into the model that is still telling its news. Where the row under the hand went is
    // weighed as the read lands (`rowKeep`).
    Connections {
        target: wipPane.unstagedModel
        function onChanged() { eolLater.restart() }
        function onRowsArriving() { rowKeep.arriving() }
        function onRowsArrived() { rowKeep.arrived() }
    }
    Connections {
        target: wipPane.stagedModel
        function onChanged() { eolLater.restart() }
        function onRowsArriving() { rowKeep.arriving() }
        function onRowsArrived() { rowKeep.arrived() }
    }
    Connections {
        target: wipPane.conflictsModel
        function onChanged() { eolLater.restart() }
        function onRowsArriving() { rowKeep.arriving() }
        function onRowsArrived() { rowKeep.arrived() }
    }
    readonly property TurnLater eolLater: TurnLater {
        id: eolLater
        onTriggered: wipPane.weighEol()
    }
    /// The row under the pane's hand, kept where it was through a status read (`RowKeep`): a file written in above
    /// it, the bucket above growing — as far as its bucket's list can scroll.
    readonly property RowKeep rowKeep: RowKeep {
        id: rowKeep
        hand: paneHand
        views: wipPane.bucketPanes.map(pane => pane.list)
    }
    function openCommitCard() {
        // The button speaks for the whole index, so the words hold for all four cases at once: **"problems"**, since
        // only one case is a change, and **`may`**, since two are guesses from a sample (デザイン規約 §改行コードの警告).
        const eolCard = wipPane.builtEolCard()
        eolCard.path = ""
        eolCard.notice = wipPane.worktree.eolStagedCount === 1
            ? qsTr("1 staged file may have line-ending problems")
            : qsTr("%1 staged files may have line-ending problems").arg(wipPane.worktree.eolStagedCount)
        // Above the button: it is pinned to the pane's bottom edge, so under it is off the window.
        const at = commitBlock.commitSeat.mapToItem(wipPane, Qt.point(0, 0))
        eolCard.x = at.x
        eolCard.anchorY = at.y
        eolCard.above = true
        eolCard.open()
    }
    // The one card both hovers open (one pointer, one card). Owned here: a row is recycled the moment it scrolls off.
    // Built by its first opening and kept (rules-refs/app-ui.md — the `WindowDialogSeat` line), off a `Component`:
    // this pane is a `ColumnLayout`, where a `Loader` would be a row. Its parent is the pane, and the door writes and
    // opens it in the same turn.
    /// Built up front, for a caller that reads it before it opens (the harness, `RepoPage.keepBuilt`).
    property bool keepBuilt: false
    onKeepBuiltChanged: if (wipPane.keepBuilt) wipPane.builtEolCard()
    function builtEolCard() {
        if (wipPane.eolHoverCard === null)
            wipPane.eolHoverCard = eolCardMaker.createObject(wipPane)
        return wipPane.eolHoverCard
    }
    Component {
        id: eolCardMaker
        EolHoverCard {
            id: eolCard
            /// What the card hangs off, in pane coordinates, and which side of it the card is on.
            property real anchorY: 0
            property bool above: false
            /// **Bound** — the popup is not at its final height on the frame it is handed its words, so an assigned `y`
            /// opens a card-height too low. **Flush on either side**: the hand has to walk in to read and copy (規約
            /// §hover のツールチップ).
            y: eolCard.above ? eolCard.anchorY - eolCard.height : eolCard.anchorY
            // What put the card out is forgotten only when the card itself goes: the row's mark stays lit while the
            // card stands, and the card's sentence is read off the pointed row.
            onClosed: {
                eolCard.path = ""
                wipPane.modelOf(wipPane.pointedEolBucket).pointEol("")
            }
        }
    }
    // The one seat both askers go through, on the pane's hand: the card goes only when the hand is out of the mark
    // and the card both, and the rows moving under the hand take it down (`rowsShifted`) and hold the hand — but for a
    // status read that moved them with the hand inside the card, which stays where it stands (デザイン規約 §hover の
    // ツールチップ「外乱では閉じない」). Behind a menu of the page's — the rows' file menu, raised by a press or the menu
    // key — it goes the moment the menu stands and nothing opens while it does; an ask made meanwhile is kept for the
    // menu going (デザイン規約 §メニュー). Headless: `eol-hover` / `eol-commit` / `diff-file` (`--preset eol`); the words
    // swapped in place `eol-change`; the warning gone `eol-gone` / `wip-reread fixed`; behind a menu `menu-block eol` /
    // `eol-key`.
    readonly property HoverSeat eolKeep: HoverSeat {
        id: eolKeep
        hand: paneHand
        card: wipPane.eolHoverCard
        blockedBy: wipPane.menuStanding ? "menu" : ""
        onOpenAsked: target => {
            if (target.kind === "button")
                wipPane.openCommitCard()
            else
                wipPane.openEolCard(target.bucket, target.path)
        }
    }
    Connections {
        target: paneHand
        function onRowsShifted() {
            if (!(paneHand.disturbed && eolKeep.cardPointed))
                eolKeep.displace("slid")
        }
    }
    /// The card itself is up. Read by the headless runs — reporting what asked for it would go green with the wiring
    /// cut.
    readonly property bool eolCardOpen: wipPane.eolHoverCard !== null && wipPane.eolHoverCard.opened
    /// The card, null until built (`builtEolCard`). The runs that put the hand in the card or move it read it and the
    /// hand (`eol-gone`, `eol-walk`).
    property EolHoverCard eolHoverCard: null
    readonly property alias hand: paneHand
    /// The bucket whose model the card's row is named in (`openEolCard`), and what that row is saying — for the
    /// headless report; each bucket's rows read their own model's pointed path (`WipBucketPane`).
    property string pointedEolBucket: "unstaged"
    readonly property var pointedModel: wipPane.modelOf(wipPane.pointedEolBucket)
    readonly property string pointedEolPath: wipPane.pointedModel.pointedEolPath
    readonly property string pointedEolKind: wipPane.pointedModel.pointedEolKind
    readonly property string pointedEolFrom: wipPane.pointedModel.pointedEolFrom
    readonly property string pointedEolTo: wipPane.pointedModel.pointedEolTo
    readonly property int pointedEolLines: wipPane.pointedModel.pointedEolLines
    readonly property string pointedEolScope: wipPane.pointedModel.pointedEolScope
    readonly property string pointedEolExt: wipPane.pointedModel.pointedEolExt
    readonly property string pointedEolText:
        wipPane.pointedEolKind !== ""
        ? Words.lineEndings(wipPane.pointedEolKind, wipPane.pointedEolFrom, wipPane.pointedEolTo,
                            wipPane.pointedEolLines, wipPane.pointedEolScope, wipPane.pointedEolExt)
        : ""
    /// Whether a row should put its mark out because the pointer is on the mark of another row that would move with it.
    /// Only rows on the same side answer: `+` stages what is not staged, `−` takes back what is. A row whose mark waits
    /// (`stageOpen`) moves with no press, and a press on a waiting mark moves nothing (`stageTargets`, `moveStage`):
    /// neither puts a peer's mark out.
    function stagePeerOf(bucket, path) {
        const key = GitFacts.fileKey(bucket, path)
        if (wipPane.stageHotKey === "")
            return false
        // The pointed row answers too: a real pointer already shows its mark, and this is how a headless run does.
        if (wipPane.stageHotKey === key)
            return true
        if (!wipPane.isChosen(bucket, path) || !wipPane.stageOpen(path, bucket))
            return false
        const hot = GitFacts.fileOfKey(wipPane.stageHotKey)
        if (hot === undefined || !wipPane.isChosen(hot.bucket, hot.path) || !wipPane.stageOpen(hot.path, hot.bucket))
            return false
        return (hot.bucket === "staged") === (bucket === "staged")
    }
    /// The highlighted rows that would move with a press on `bucket`'s side — the whole of what one press takes. A row
    /// that was not highlighted takes only itself. **A row whose own mark waits stays out** (`stageOpen`): no row moves
    /// by another's press what a press on its own could not.
    function stageTargets(bucket, path) {
        if (!wipPane.isChosen(bucket, path))
            return [path]
        const out = []
        const rows = wipPane.chosenRows()
        for (let i = 0; i < rows.length; i++)
            if ((rows[i].bucket === "staged") === (bucket === "staged")
                    && wipPane.stageOpen(rows[i].fullName, rows[i].bucket))
                out.push(rows[i].fullName)
        return out.length > 0 ? out : [path]
    }
    /// Whether a row's `+` / `−` takes a press now. **A row moves at the press, ahead of git** (デザイン規約
    /// §バケツごとの一覧と、ペインの分け方), and **waits there until git has answered for it**
    /// (`RepoTab.stagingMovingPaths`, every row while a whole bucket's press is out — `stagingAllOut`): a press back
    /// meanwhile would queue a second write behind the first for every click. **A conflicted row's `Mark resolved`
    /// waits while the merge tool holds the queue**, with the bucket's (`WipBucketHeader.waitingForTool`, whose
    /// `Waiting for <tool>` says why for both): a press would only queue behind the tool, and mark the file resolved
    /// whatever the tool left. `bucket` is the row's (`stageWhy`); left out, the `+` is asked about.
    function stageOpen(path, bucket) {
        return !wipPane.repoTab.stagingAllOut && wipPane.movingPaths[path] !== true
               && !(bucket === "conflicts" && wipPane.repoTab.busyOp === "mergetool")
               && wipPane.stageWhy(path, bucket) === ""
    }
    /// Why a row's mark refuses a press for good — git would turn it down, not keep it waiting —, said in its tip
    /// (§無効): a file needing Git LFS where git cannot run it, its filter required. The `+` (`git add`) fails on one
    /// the tree still has to stage (`WorktreeModel.notCopied`, `clean filter 'lfs' failed`, exit 128); the `−` on a
    /// staged one HEAD's content goes back over (`WorktreeModel.unstageStuck`): `restore --staged` goes through, and
    /// every status after it fails cleaning the file — the list could not be read again until Git LFS is there. Both
    /// measured on 2.55 (`lfs::runs_on`). Empty where nothing does; `bucket` left out reads as the `+`.
    function stageWhy(path, bucket) {
        const stuck = bucket === "staged" ? wipPane.worktree.unstageStuck : wipPane.worktree.notCopied
        return stuck.indexOf(path) >= 0 ? Words.lfsStuck : ""
    }
    /// `RepoTab.stagingMovingPaths` as a set, built once per notify of the tab (`changed`, which carries it) rather
    /// than searched once per row.
    readonly property var movingPaths: {
        const out = ({})
        const paths = wipPane.repoTab.stagingMovingPaths
        for (let i = 0; i < paths.length; i++)
            out[paths[i]] = true
        return out
    }
    /// A press on a row's `+` / `−`: every lit row that can go the same way moves with it, in one git command
    /// (デザイン規約 §バケツごとの一覧と、ペインの分け方). Headless `stage-many`.
    function moveStage(bucket, path) {
        if (!wipPane.stageOpen(path, bucket))
            return
        const paths = wipPane.stageTargets(bucket, path)
        if (paths.length === 1) {
            if (bucket === "staged")
                wipPane.repoTab.unstagePath(paths[0])
            else
                wipPane.repoTab.stagePath(paths[0])
            return
        }
        wipPane.repoTab.beginPaths()
        for (let i = 0; i < paths.length; i++)
            wipPane.repoTab.addPath(paths[i])
        if (bucket === "staged")
            wipPane.repoTab.unstagePaths()
        else
            wipPane.repoTab.stagePaths()
    }

    // ---- the bucket headings, as the scene has them ------------------
    // Read off the headings themselves: an emptied bucket keeps its heading, and the whole of that claim is whether the
    // heading is in the scene (app-ui.md §UI 自動化).
    function bucketHeaded(section) {
        const standing = wipPane.bucketPanes
        for (let i = 0; i < standing.length; i++)
            if (standing[i].section === section)
                return standing[i].headed
        return false
    }
    /// Automation: press a bucket heading's whole-bucket button, where a hand presses it.
    function moveBucket(section) {
        const standing = wipPane.bucketPanes
        for (let i = 0; i < standing.length; i++)
            if (standing[i].section === section)
                return standing[i].moveAll()
        return false
    }
    /// The row a path is on — for the automation hooks, which enter a click where the row itself enters it. App code
    /// goes through the signals.
    function rowFor(path) {
        for (let i = 0; i < wipPane.rowCount(); i++) {
            const row = wipPane.rowAt(i)
            if (row && row.fullName === path)
                return row
        }
        return null
    }

    readonly property string subjectText: commitBlock.subjectText
    readonly property string bodyText: commitBlock.bodyText

    // -- the message a stopped merge already has --------------------
    //
    // A merge is the one operation finished from this seat, and git wrote its message when it stopped. The page puts
    // it in the boxes (`absorbOpMessage`); these are what the boxes fall back to when emptied — the placeholder, and
    // what the press commits (デザイン規約 §進行中の操作から出る).
    readonly property string standingSubject: wipPane.worktree.opMerging ? wipPane.worktree.opSubject : ""
    readonly property string standingBody: wipPane.worktree.opMerging ? wipPane.worktree.opBody : ""
    /// The boxes stand empty over one — **both** boxes: a description with no summary would commit a blank first
    /// line. **Outside amend mode**: the message belongs to the commit the merge is about to make, not to the one an
    /// amend replaces.
    readonly property bool onStandingMessage:
        !wipPane.amending && wipPane.standingSubject !== ""
        && commitBlock.subjectText.trim() === "" && commitBlock.bodyText.trim() === ""
    /// What a press would record. Read by the page, so the fallback is decided once.
    readonly property string outgoingSubject:
        wipPane.onStandingMessage ? wipPane.standingSubject : commitBlock.subjectText
    readonly property string outgoingBody:
        wipPane.onStandingMessage ? wipPane.standingBody : commitBlock.bodyText

    /// The label a stash made now would take: the typed summary, or empty for git's own `WIP on …`. A name already
    /// written is used (user decision — ask before changing) — not asked for, so the press stays one action
    /// (`BandStashButton`), and the one rule for every stash this application makes: the band's button and a file
    /// row's `stash` both read this (`git stash push -m`). git keeps its prefix: the list shows
    /// `On <branch>: <summary>`, in line with an unnamed entry's `WIP on <branch>: …`.
    ///
    /// **Not the standing merge message**, though `absorbOpMessage` put it in the box as text: the push
    /// takes `MERGE_HEAD` / `MERGE_MSG` / `AUTO_MERGE` away, so that name would promise a merge the entry no longer
    /// holds. Empty while the box matches `standingSubject`, so git names it. That this drops the stopped merge is
    /// the plain press (user decision — ask before changing): no code and no commit is lost, and the merge can be run
    /// again. **Nor in amend mode**, where the box holds an existing commit's message (`absorbHeadMessage`): the entry
    /// would wear the name of other work.
    ///
    /// The stash leaves the text in the box: the boxes are the one thing here not read back off disk, and a write a
    /// `pop` takes back must not take them away — the pop lands the work back under them. What a pop puts back is the
    /// entry's name, only into an empty box (`RepoPage.absorbPopLabel`).
    ///
    /// Valid by the rename box's own pure rule (`stash::is_valid_message`); a renamed entry (`stash store -m`) carries
    /// no prefix, so the two read differently in the list. Headless: `stash` and `stash named`, read as a pair —
    /// `graph_settled … named=` is the newest entry's name ending in the summary (`stashesModel.nameAt(0)`), so it
    /// stands only for a name that reached git, never for words left in the box.
    readonly property string stashName:
        !wipPane.amending && commitBlock.subjectText !== wipPane.standingSubject
        && GitFacts.validStashMessage(commitBlock.subjectText)
        ? commitBlock.subjectText : ""
    // Amend with the current identity as author (git keeps the original author otherwise).
    readonly property bool resetAuthor: commitBlock.resetAuthor
    /// Automation: whether `Make me the author` is offered, and what the commit button's phrase says of it — its
    /// command chip, and the kept author's face stacked over the committer's (-1 for none).
    readonly property bool authorOffered: commitBlock.authorOffered
    readonly property string commitHead: commitBlock.commitSeat.phraseHead
    readonly property int commitKeptFace: commitBlock.commitSeat.phraseKeptFace
    // Both open at the editor's rest height and first line (`MessageEditor.setMessage`).
    function setMessage(subject, body) {
        commitBlock.setMessage(subject, body)
    }
    function clearMessage() {
        commitBlock.setMessage("", "")
    }
    function setAmendChecked(on) {
        commitBlock.setAmendChecked(on)
    }
    function setResetAuthorChecked(on) {
        commitBlock.setResetAuthorChecked(on)
    }
    /// Smoke hook: the caret in the description box, the way a click in it puts it there.
    function focusDescription() {
        commitBlock.focusDescription()
    }
    readonly property color descriptionColor: commitBlock.descriptionColor
    readonly property bool descriptionFocused: commitBlock.descriptionFocused

    // -- what this pane lends the message editor --
    /// How short the list may go: **the bucket frame** and two rows — a heading counted as one of the two rows leaves a
    /// pane at the window's floor nothing but headings — or the rows it has, where it has fewer: a row's room with
    /// nothing in it would stand empty while the description gives way under it (user decision — ask before changing).
    /// A clean tree owes the list nothing.
    readonly property real listFloor: !wipPane.bucketsStanding ? 0
        : wipPane.bucketFrame + Math.min(2 * Theme.rowHeight,
                                         (conflictsBucket.visible ? conflictsBucket.wants : 0)
                                         + unstagedBucket.wants + stagedBucket.wants)
    /// What the block under the list may take before it scrolls: all of the pane but the list's floor and the hairline
    /// over the block, the grip's bound too (`DescriptionBox`).
    readonly property real blockRoom:
        Math.max(0, wipPane.height - headerBand.height - wipPane.listFloor - Theme.borderWidth)
    /// Moves the block by a wheel a box on it could not use (`WipCommitBlock.rollBlock`).
    function rollBlock(pixels) {
        commitBlock.rollBlock(pixels)
    }
    // -- smoke hooks and readouts, said under the pane's name because the automation reads the panes (MessageEditor) --
    function growDescription(dy) { commitBlock.growDescription(dy) }
    function pullDescriptionPast(down) { commitBlock.pullDescriptionPast(down) }
    /// Whether the grip is refusing a pull, and where — see `DetailsPane.descRefuses`.
    readonly property alias descRefuses: commitBlock.descRefuses
    readonly property alias descPoint: commitBlock.descPoint
    readonly property bool descGrips: commitBlock.descGrips
    readonly property real descHeight: commitBlock.descHeight
    readonly property real descWants: commitBlock.descWants
    readonly property real descCap: commitBlock.descCap
    readonly property int descListRows: commitBlock.descListRows
    /// Automation only: the block itself, handed whole rather than relayed per hand (as `DetailsPane.messageBlock`).
    readonly property alias commitBlock: commitBlock
    /// Whether anything in the block is below the fold, and its complement, for the headless runs
    /// (`_PGG_AUTO_ACT=window-floor wip`).
    readonly property bool blockScrolls: commitBlock.blockScrolls
    readonly property bool descKeeps: commitBlock.descKeeps
    /// The heading at its least that is still read: the caption's first word whole and the mark after it
    /// (`firstWordRoom` / `cutMarkRoom`, the caption's own cut), a count of up to three digits (`countRoom`) and the
    /// toggle — the right pane's floor (`PageLayout.rightFloorWidth`; user decision — ask before changing: a narrow
    /// pane cuts the headings' words, never their counts, and three digits still leave the first word). Read off the
    /// top heading alone: the buckets' headings under it cut their words the same way, their counts and buttons kept,
    /// and another worktree's pane says the same words in `DetailsChangesBand`. Read off the face the platform sets it
    /// in, not a number taken in one. The count is held to its budget so the floor does not move as files change; past
    /// three digits a pane at its floor cuts the first word. Each width taken up to a whole pixel, as the row takes its
    /// children's (rules-refs/app-ui.md「子の入札から自分の幅を決める入れ物は `Math.ceil` で受ける」).
    readonly property real headingFloorWidth: headingRow.anchors.leftMargin + headingRow.anchors.rightMargin
        + 3 * headingRow.spacing + Math.ceil(firstWordRoom.advanceWidth) + Math.ceil(cutMarkRoom.advanceWidth)
        + Math.ceil(countRoom.advanceWidth) + Math.ceil(headingToggle.implicitWidth)
    readonly property TextMetrics countRoom: TextMetrics {
        font: headingCount.font
        text: "(999)"
    }
    /// Automation (`window-fill`'s `headed=`): the caption reads at least its first word — whole, or cut past it. A
    /// caption squeezed to no width reads nothing, though it cuts nothing either (`CutName.cutting`).
    readonly property bool headingReads: wipCaption.width > 0
        && (!wipCaption.cutting || wipCaption.headText.startsWith(firstWordRoom.text))
    // In the caption's face (`CutName`'s labels: the UI family at the caption's size and weight).
    readonly property TextMetrics firstWordRoom: TextMetrics {
        font.family: Theme.uiFamily
        font.pixelSize: wipCaption.pixelSize
        font.weight: wipCaption.weight
        text: wipCaption.text.split(" ")[0]
    }
    readonly property TextMetrics cutMarkRoom: TextMetrics {
        font.family: Theme.uiFamily
        font.pixelSize: wipCaption.pixelSize
        font.weight: wipCaption.weight
        text: WordFace.cutGlyph
    }
    /// The bare bottom edge the page's corner text steps aside by — none: the commit block is pinned there and never
    /// empty, so the git version in the corner has no seat on this pane (`GitVersionCorner`;
    /// `DetailsPane.bottomRoom` is the one that answers).
    readonly property real bottomRoom: 0

    spacing: 0

    Rectangle {
        id: headerBand
        /// How far the caption moves up to stand its capitals on the band's middle (`WordFace.capitalDropOf`; デザイン規約
        /// §アイコンの席「大文字だけの見出しの語」); its count goes with it.
        readonly property real capsLift:
            -WordFace.capitalDropOf(wipCaption.baselineOffset, wipCaption.pixelSize, wipCaption.height)
        Layout.fillWidth: true
        implicitHeight: Theme.headerHeight
        color: Theme.bgElevated
        BandRule { z: 1 }
        RowLayout {
            id: headingRow
            anchors.fill: parent
            anchors.leftMargin: Theme.spaceXs
            anchors.rightMargin: Theme.spaceXs
            spacing: Theme.spaceXs
            // The words give way to a narrow pane, the count and the toggle never do (デザイン規約 §窓の床).
            CutName {
                id: wipCaption
                // A line in no column (`closed`): the mark straight after the word it cut.
                closed: true
                Layout.fillWidth: true
                Layout.maximumWidth: wipCaption.implicitWidth
                transform: Translate { y: headerBand.capsLift }
                text: qsTr("UNCOMMITTED CHANGES")
                cutAt: "end"
                // The pane's band, with the diff's beside it on one line: both at `fontLg` (`DiffPaneHeader`).
                pixelSize: Theme.fontLg
                weight: Theme.fontWeightStrong
                color: Theme.textSecondary
            }
            // The count stands at the caption's own step, as in every heading band (see DetailsChangesBand's).
            PlainTextLabel {
                id: headingCount
                transform: Translate { y: headerBand.capsLift }
                text: "(" + wipPane.unstagedModel.total + ")"
                font.pixelSize: Theme.fontLg
                color: Theme.textMuted
            }
            Item { Layout.fillWidth: true }
            TreeViewToggle {
                id: headingToggle
                treeView: wipPane.unstagedModel.treeView
                onChosen: tree => wipPane.treeViewChosen(tree)
            }
        }
    }

    // One list per bucket, each scrolling in a share the pane hands out (`bucketSeats`). Placed by hand: the shares
    // are worked out from this item's height, and a layout sizing itself from its children would read that answer
    // back into its own question.
    Item {
        id: buckets
        Layout.fillWidth: true
        Layout.fillHeight: true
        visible: wipPane.bucketsStanding

        // The hand over the file rows (`HandWatch`), as the left panel keeps one: the rows read their light and
        // their asks off it by geometry — a row the status read brought under a still hand lights as the row under
        // it, and its card waits for the hand to move — and the row under it is put back where it was through a read
        // (`rowKeep`).
        HandWatch {
            id: paneHand
        }

        WipBucketPane {
            id: conflictsBucket
            section: "conflicts"
            // Read off its own list, like the heading's count: two feeds carry the same status, and reading one for
            // the frame and the other for the words opens a queue-order window where they disagree.
            visible: conflictsBucket.model.runFiles > 0
            pane: wipPane
            repoTab: wipPane.repoTab
            worktree: wipPane.worktree
            model: wipPane.conflictsModel
            paneHand: paneHand
            tipRow: wipPane.pointedTipRow
            width: buckets.width
            y: 0
            height: conflictsBucket.headHeight + wipPane.bucketSeats[0]
        }
        WipBucketPane {
            id: unstagedBucket
            section: "unstaged"
            pane: wipPane
            repoTab: wipPane.repoTab
            worktree: wipPane.worktree
            model: wipPane.unstagedModel
            paneHand: paneHand
            tipRow: wipPane.pointedTipRow - wipPane.conflictRows
            width: buckets.width
            // A hairline of ground between buckets (`borderWidth`; user decision — ask before changing): both headings
            // wear `bgElevated`, and stacked flush an emptied bucket and the next read as one band with two lines.
            y: conflictsBucket.visible ? conflictsBucket.height + Theme.borderWidth : 0
            height: unstagedBucket.headHeight + wipPane.bucketSeats[1]
        }
        WipBucketPane {
            id: stagedBucket
            section: "staged"
            pane: wipPane
            repoTab: wipPane.repoTab
            worktree: wipPane.worktree
            model: wipPane.stagedModel
            paneHand: paneHand
            tipRow: wipPane.pointedTipRow - wipPane.conflictRows - unstagedBucket.rows
            width: buckets.width
            y: unstagedBucket.y + unstagedBucket.height + Theme.borderWidth
            height: stagedBucket.headHeight + wipPane.bucketSeats[2]
            // The spare room is all handed out (`shareOut`), so the last bucket ends on the commit block's rule.
            atFoot: true
        }
    }

    // Holds the buckets' room on a clean tree: with nothing that can grow, the layout centres each item in an even
    // share of the leftover — the commit block adrift mid-pane. Standing where the files were, it keeps the block
    // still when the last change is committed.
    Item {
        Layout.fillWidth: true
        Layout.fillHeight: true
        visible: !wipPane.bucketsStanding
    }

    // Under the list, the block that scrolls on its own when the pane is too short (`WipCommitBlock`). The list keeps
    // its floor throughout (`listFloor`, the grip's bound), so the two scrolling surfaces never share an edge: a wheel
    // is over exactly one of them. The list's `Layout.fillHeight` pushes the block to the floor: aligning the block
    // there by `Layout.alignment` leaves the list unable to take the rest, and the block floats.
    //
    // The hairline is the one every band closes with (`PaneHeader`): without it the list just stops a bare inset above
    // the summary box.
    //
    // Both are laid out from the window's foot, and hang from it (`WindowPixels.hang`).
    Rectangle {
        id: blockRule
        readonly property Translate pixelMove: Translate {
            id: blockRuleMove
            y: WindowPixels.hang(blockRule)
        }
        Layout.fillWidth: true
        implicitHeight: Theme.borderWidth
        color: Theme.borderSubtle
        transform: blockRuleMove
    }
    WipCommitBlock {
        id: commitBlock
        readonly property Translate pixelMove: Translate {
            id: commitBlockMove
            y: WindowPixels.hang(commitBlock)
        }
        Layout.fillWidth: true
        transform: commitBlockMove
        Layout.preferredHeight: Math.min(commitBlock.wants, wipPane.blockRoom)
        repoTab: wipPane.repoTab
        worktree: wipPane.worktree
        standingSubject: wipPane.standingSubject
        standingBody: wipPane.standingBody
        onStandingMessage: wipPane.onStandingMessage
        amending: wipPane.amending
        headPublished: wipPane.headPublished
        mateCount: wipPane.mateCount
        commitTarget: wipPane.commitTarget
        signingPointedAt: wipPane.signingPointedAt
        commitPointedAt: wipPane.pointAtCommit
        blockRoom: wipPane.blockRoom
        listHeight: buckets.height
        listFloor: wipPane.listFloor
        onAmendToggled: on => wipPane.amendToggled(on)
        onCommitClicked: wipPane.commitClicked()
    }
}
