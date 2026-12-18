pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui

// The right-click on a worktree file row. Every row acts on the pane's chosen files (the click chose the row if
// nothing else was). Which rows there are and whether each can be pressed is the type's answer for the choice
// (`GitFacts.filesMenu` — core's `menu::lines` on `menu::On::Files`): the rows of every section the choice reaches,
// each acting on its own section's files; `Copy path` only reads the screen and stands outside it.
//
// Do not add a row that deletes a tracked file from disk (other tools offer `delete file`): a deletion is a new change,
// made by deleting the file and staging that.
//
// An `Item` because a menu measures the window through the item it was declared under (`AppMenu.ownerItem`).
Item {
    id: fileRowMenu

    required property RepoTab repoTab
    required property WorktreeModel worktree
    /// The worktree as it stood when the write out that may move the tree or HEAD was asked (`RepoPage.treeAtAsk`);
    /// null while none is. Back to null with the menu up, the rows stand on what the write left (`MenuLines.treeHeld`).
    property var treeAtAsk: null
    /// What the rows are read off, set by the door that stands them: the worktree's `reading` — or, for a menu raised
    /// under a command, `treeAtAsk`. Null before the first door, as `CommitMenuState.tree`.
    property var tree: null
    /// Moves each time what the rows stand on has been read again and moved (`RepoPage.menuReadRevision`): a menu
    /// standing follows it (`MenuLines.moved`).
    property int readRevision: 0
    /// Which rows are chosen (`chosenRows()` skips folder rows, which nothing here acts on).
    required property WipPane wipPane


    /// The section of the row right-clicked, as the menu opened — what the automation reads (`offered`); the rows
    /// stand on the whole choice (`lines`).
    property string bucket: ""
    /// The rows and why each is greyed, read off the choice and the tree as the menu opens and as it stands again,
    /// drawn into the menu. Standing again: on what the command left (`wait`) — what a discard would now take, whether
    /// a stash could now be made —, or on what moved with the menu up (`follow`), which keeps the discard on the files
    /// it showed (`standOn`). Files the command took out of their place in the list leave the menu nothing to act on.
    readonly property MenuLines lines: MenuLines {
        menu: fileMenu
        moved: fileRowMenu.readRevision
        treeHeld: fileRowMenu.treeAtAsk !== null
        tab: fileRowMenu.repoTab
        outRevision: fileRowMenu.repoTab.writesOutRevision || 0
        onStandAgain: again => {
            if (fileRowMenu.wipPane.chosenRows().length === 0) {
                fileMenu.dismiss()
                return
            }
            // On the tree as the write out that may move it was asked, as at the opening (`RefRowMenu.standAgain`).
            fileRowMenu.tree = fileRowMenu.treeAtAsk !== null ? fileRowMenu.treeAtAsk : fileRowMenu.worktree.reading
            fileRowMenu.standOn(again === "follow")
        }
    }
    /// How many files the rows here would touch, counted the way the writes count them.
    property int count: 0
    property var plan: null

    /// The tool is not configured yet, so the row is the door to the setting instead (規約 §conflict を外部ツールへ渡す).
    signal mergeToolWanted()
    signal copyRequested(string text)

    /// The card is on screen — what the page reads to know hover is behind a menu (デザイン規約 §メニュー). A plain
    /// property: `visible` read from another file comes back stale (`RefusalBadge`).
    readonly property bool showing: fileMenu.visible

    /// Automation: handles into these rows (the same exposure `GraphPane.view` is).
    readonly property alias menu: fileMenu
    readonly property alias keepItem: fileKeepItem
    readonly property alias takeItem: fileTakeItem
    readonly property alias stashItem: fileStashItem
    readonly property alias discardItem: fileDiscardItem

    anchors.fill: parent

    function offer(bucket) {
        fileRowMenu.lines.release()
        fileRowMenu.bucket = bucket
        fileRowMenu.tree = fileRowMenu.treeAtAsk !== null ? fileRowMenu.treeAtAsk : fileRowMenu.worktree.reading
        fileRowMenu.standOn(false)
        fileMenu.offer()
        fileRowMenu.offered(bucket)
    }
    /// Reads what the rows stand on off `tree` and the pane's choice as it is now. `following`: on what moved while
    /// the menu stood (`follow`), which leaves the discard's plan on the files the menu went up on — its press acts on
    /// the files it showed (デザイン規約 §メニュー「表示も押下も開いた時」). Only whether what goes is copied to the
    /// discard record is read again (`unrecorded`, the row's colour): that is the tree's at the press.
    function standOn(following) {
        const chosen = fileRowMenu.wipPane.chosenRows()
        const sections = []
        // A file needing Git LFS where git cannot run it greys the discard and the stash of the chosen rows whose
        // press git fails on for it (`lfs::runs_on`, read off the tree into `discardStuck` by row key and `stashStuck`
        // by path): a choice of other files keeps them live.
        let discardStuck = false
        let stashStuck = false
        for (let i = 0; i < chosen.length; i++) {
            const row = chosen[i]
            sections.push(row.bucket)
            if (fileRowMenu.tree.discardStuck.indexOf(GitFacts.fileKey(row.bucket, row.fullName)) >= 0)
                discardStuck = true
            if (fileRowMenu.tree.stashStuck.indexOf(row.fullName) >= 0)
                stashStuck = true
        }
        fileRowMenu.lines.answer = GitFacts.filesMenu(fileRowMenu.repoTab.state === "open", sections,
                                                      fileRowMenu.tree, fileRowMenu.lines.under(), discardStuck,
                                                      stashStuck)
        if (following !== true)
            fileRowMenu.plan = fileRowMenu.planDiscard()
        else if (fileRowMenu.plan)
            fileRowMenu.plan = Object.assign({}, fileRowMenu.plan, {
                unrecorded: GitFacts.discardUnrecorded(fileRowMenu.tree.unborn, fileRowMenu.tree.notCopied,
                                                       fileRowMenu.plan.paths)
            })
        // Rows, not `chosenCount`: a folder in the choice is a chosen key no command here reaches.
        fileRowMenu.count = chosen.length
    }
    /// Automation: the card was asked for on a row of `bucket`.
    signal offered(string bucket)

    /// What the chosen rows' discard would cost, asked of Rust (`RepoTab.planDiscard` / `discardRows`,
    /// 規約 §その他の操作). Keyed `<bucket>:<path>`: a file changed on both sides has a row in each bucket, and which one
    /// was chosen lives only in the choice. The sorting — bucket to command, a rename's other half, conflict rows left
    /// out, the count — is Rust's; the menu only hands the keys on. The keys stay on the plan so the words and the
    /// write read off the same choice.
    function planDiscard() {
        const rows = fileRowMenu.wipPane.chosenRows()
        const keys = []
        const paths = []
        for (let i = 0; i < rows.length; i++) {
            keys.push(GitFacts.fileKey(rows[i].bucket, rows[i].fullName))
            paths.push(rows[i].fullName)
        }
        fileRowMenu.sendPaths(keys)
        fileRowMenu.repoTab.planDiscard()
        return {
            keys: keys,
            // The files those keys name, which whether they are copied is asked of (`standOn`).
            paths: paths,
            count: fileRowMenu.repoTab.discardCount,
            only: fileRowMenu.repoTab.discardOnly,
            // Answered before the row is shown, as the colour has to be (デザイン規約 §回数押し).
            unrecorded: GitFacts.discardUnrecorded(fileRowMenu.tree.unborn, fileRowMenu.tree.notCopied,
                                                   paths)
        }
    }
    function discardNote(plan) {
        if (!plan || plan.count === 0)
            return ""
        if (plan.count > 1)
            return qsTr("%n files", "", plan.count)
        if (plan.only === "untracked")
            return qsTr("the file goes")
        if (plan.only === "staged")
            return qsTr("both sides")
        return ""
    }
    function discardChosenNow(plan) {
        if (!plan || plan.count === 0)
            return
        fileRowMenu.sendPaths(plan.keys)
        fileRowMenu.repoTab.discardRows()
    }
    function sendPaths(paths) {
        fileRowMenu.repoTab.beginPaths()
        for (let i = 0; i < paths.length; i++)
            fileRowMenu.repoTab.addPath(paths[i])
    }
    function chosenConflicts() {
        const rows = fileRowMenu.wipPane.chosenRows()
        const paths = []
        for (let i = 0; i < rows.length; i++)
            if (rows[i].bucket === "conflicts")
                paths.push(rows[i].fullName)
        return paths
    }
    /// One git command for every chosen conflicted row (デザイン規約 §conflict の ours / theirs).
    function takeSideNow(side) {
        const paths = fileRowMenu.chosenConflicts()
        if (paths.length === 0)
            return
        fileRowMenu.sendPaths(paths)
        fileRowMenu.repoTab.takeSidePaths(side)
    }
    /// The paths are always named: git walks a bare `mergetool` one file at a time and holds the write queue for the
    /// whole walk.
    function openInMergeTool() {
        if (fileRowMenu.worktree.mergeTool === "") {
            fileRowMenu.mergeToolWanted()
            return
        }
        const paths = fileRowMenu.chosenConflicts()
        if (paths.length === 0)
            return
        fileRowMenu.sendPaths(paths)
        fileRowMenu.repoTab.openMergetool()
    }

    AppMenu {
        id: fileMenu
        // Named by branch — during a rebase `--ours` / `--theirs` swap over (デザイン規約 §conflict の ours / theirs).
        // Plain clicks: a conflicted file has no settled version to lose.
        // Each side's branch behind its mark (デザイン規約 §ref の種別「名前の印」), plain — the branch stood on in its
        // own (§ref の種別「現在のブランチは、名前が出る場所すべてで」; `WorktreeModel.sideOursCurrent`). Off the tree
        // as it is, under a menu still up too (デザイン規約 §hover「中身が残っていれば字だけ替え」).
        AppMenuItem {
            id: fileKeepItem
            refSentence: fileRowMenu.worktree.sideOurs !== "" ? qsTr("Keep %1's version") : ""
            refName: fileRowMenu.worktree.sideOurs
            refTint: fileRowMenu.worktree.sideOursCurrent ? Theme.textLink : Theme.textPrimary
            refMark: "branch"
            words: fileRowMenu.worktree.sideOurs !== ""
                   ? qsTr("Keep %1's version").arg(fileRowMenu.worktree.sideOurs)
                   : qsTr("Keep this branch's version")
            word: "keep-ours"
            onTriggered: fileRowMenu.takeSideNow("ours")
        }
        AppMenuItem {
            id: fileTakeItem
            refSentence: fileRowMenu.worktree.sideTheirs !== "" ? qsTr("Take %1's version") : ""
            refName: fileRowMenu.worktree.sideTheirs
            refTint: fileRowMenu.worktree.sideTheirsCurrent ? Theme.textLink : Theme.textPrimary
            refMark: "branch"
            words: fileRowMenu.worktree.sideTheirs !== ""
                   ? qsTr("Take %1's version").arg(fileRowMenu.worktree.sideTheirs)
                   : qsTr("Take the incoming version")
            word: "take-theirs"
            onTriggered: fileRowMenu.takeSideNow("theirs")
        }
        // The third way to settle this conflict. Unset, the same sentence with the slot
        // empty: `…` keeps its "pressing asks" sense (§回数押し), the angle brackets say what goes there, and the words
        // match the label pressed through to (`Merge editor`). `Edit`, not `Open`: the two above say what becomes of
        // the file, `Open` would make the window the subject. The tool's name plain, not a chip — `stash` here wears
        // a chip as a command, and a config value in the same dress would split the mark's sense (§git 用語のコード表記).
        // Bright while unset too: `textMuted` says "cannot press", and unset is when a press is wanted (§無効).
        // Changing the tool is the settings' job, not a row's: a menu shows nothing until opened, and a rarely used
        // row costs every reader (§メニュー). The day a second thing to set wants a row here, make a row-end side
        // action and move this into it too. No `Mark resolved` row: a tool's resolution is staged by git itself, and
        // an editor's by the row's `+` — the bucket's `Mark all resolved` is a separate matter.
        AppMenuItem {
            words: fileRowMenu.worktree.mergeTool !== ""
                   ? qsTr("Edit in %1").arg(fileRowMenu.worktree.mergeTool)
                   : qsTr("Edit in <merge editor>…")
            word: "merge-tool"
            onTriggered: fileRowMenu.openInMergeTool()
        }
        AppMenuItem {
            id: fileStashItem
            code: "stash"
            note: fileRowMenu.count > 1 ? qsTr("%n files", "", fileRowMenu.count) : ""
            word: "stash-files"
            onTriggered: {
                const rows = fileRowMenu.wipPane.chosenRows()
                const paths = []
                for (let i = 0; i < rows.length; i++)
                    paths.push(rows[i].fullName)
                fileRowMenu.sendPaths(paths)
                // Named out of the commit box, like the band's button (デザイン規約 §変更を退避する).
                fileRowMenu.repoTab.stashPaths(fileRowMenu.wipPane.stashName)
            }
        }
        // Held (デザイン規約 §回数押し) — the consent is the row's own presses; its words and tag say what goes. **One
        // discard row on every row but a conflicted one, in the same words**: the reader always means "undo what
        // happened to this file", and an untracked file's change is its existence, so it going is the right undo. Only
        // the tag at the row's end changes (`discardNote`): unstaged none — the disk side only, what is staged stays;
        // untracked `the file goes`; staged `both sides` — both back to HEAD, an added file deleted, a rename back
        // to its old name. On a file changed on both sides the two rows are the split: the unstaged row keeps what is
        // staged, the staged row takes the lot; the row says which file. Several chosen, the tag counts (`3 files`) the
        // files the write touches — not a folder row, which no row here acts on, nor a conflicted one: git refuses to
        // restore an unmerged path, so a choice of conflicts alone has no row (core's `Part::Restorable`). `warning`:
        // what goes comes back from the discard record's copy — `danger` where it would not (before the first commit,
        // a file the copy cannot take; デザイン規約 §回数押し の色の表).
        AppMenuItem {
            id: fileDiscardItem
            words: !fileRowMenu.plan || fileRowMenu.plan.count === 0 ? "" : qsTr("Discard")
            note: fileRowMenu.discardNote(fileRowMenu.plan)
            word: "discard"
            holdPresses: Metrics.holdPressesWarned
            holdTone: fileRowMenu.plan && fileRowMenu.plan.unrecorded ? Theme.danger : Theme.warning
            // The files it takes and whether the copy keeps them (the tone).
            premise: fileRowMenu.plan ? fileRowMenu.plan.keys.join("\n") + "\n" + fileRowMenu.plan.unrecorded : ""
            onHeld: {
                fileDiscardItem.closeMenu()
                fileRowMenu.discardChosenNow(fileRowMenu.plan)
            }
        }
        AppMenuSeparator {}
        AppMenuItem {
            words: fileRowMenu.count > 1 ? qsTr("Copy paths") : qsTr("Copy path")
            // Reads the screen only, so a running command does not hold it.
            startsCommand: false
            onTriggered: {
                const rows = fileRowMenu.wipPane.chosenRows()
                const paths = []
                for (let i = 0; i < rows.length; i++)
                    paths.push(rows[i].fullName)
                fileRowMenu.copyRequested(paths.join("\n"))
            }
        }
    }
}
