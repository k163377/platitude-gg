import QtQuick
import platitude
import platitude.ui
import platitude.ui.words

// What a name box may accept, and the line that says why not — one verdict for the left panel's box
// (`SidebarRowGestures.editVerdict`), the graph's (`RepoPage.graphNameVerdict`, drawn by `GraphPane` through
// `namingRefused*`) and a question's (`CommitBranchFlow.verdict`, `WorktreeBranchFlow.verdict` / `folderVerdict`),
// each handing it what is typed, what it names and in which mode. A rename is refused even rubbed out, a new name only
// once one is typed: a box opened empty would come up turning down the reader's arrival (デザイン規約 §可否・警告の出し場所).
// The rules are git's own, asked of core; a stash's label is free text, a worktree's name a folder's.
//
// A `QtObject`: it holds no child (rules-refs/structure.md「切り出した非表示のホストは `Item` にする」).
QtObject {
    id: verdict

    /// The writes out, which hold a name's box (`branchHeld`).
    required property RepoTab repoTab
    /// The names already there: a remote's branches, the worktrees (and where a new one would go), the branches and
    /// the tags — and which remote owns a remote row (`NavSectionModel.remoteBranchOf`).
    required property NavSectionModel remotesModel
    required property NavSectionModel worktreesModel
    required property NavSectionModel branchesModel
    required property NavSectionModel tagsModel

    /// The box: whether one is open, what it makes — `rename`, or a new `branch` / `tag` / `worktree` — the kind of
    /// the row it stands on (`branch` / `remote` / `tag` / `stash` / `worktreeFolder` …), that row's id (a ref's full
    /// name, a worktree's path, a stash's commit) and what is typed.
    property bool open: false
    /// The box's own write is out and git has not answered it (`SidebarRowGestures.editWaiting`,
    /// `GraphPane.namingWaiting`): what that write holds is no reason to turn its name down (`worktreeHeld`).
    property bool waiting: false
    property string mode: ""
    property string kind: ""
    property string rowId: ""
    property string text: ""

    /// What is typed, as git takes it: trimmed, and composed where git composes it (`GitFacts.namesComposed`).
    readonly property string name: GitFacts.namesComposed() ? verdict.text.trim().normalize("NFC") : verdict.text.trim()
    /// The repository keeps its refs as files, whose names the system rules too (`RepoTab.refsAsFiles`).
    readonly property bool refsAsFiles: verdict.repoTab.refsAsFiles
    readonly property bool renaming: verdict.mode === "rename"
    /// The box names a tag: a new one, or a tag's rename. Every other ref box names a branch — a new one, a branch's
    /// rename, a remote branch's (a branch over there) — a stash's is free text, and a worktree's folder is a folder.
    readonly property bool namesTag: verdict.mode === "tag" || (verdict.renaming && verdict.kind === "tag")

    /// The remote a remote row lives on (`origin`), empty for every other kind and for a row no one remote owns
    /// (`NavSectionModel.remoteBranchOf`) — a remote's own name may contain `/`. **`refsRevision` is read on
    /// purpose**: a binding does not follow a slot call, and the owners land with the snapshot it counts, so each new
    /// one asks again.
    readonly property string remote: {
        verdict.remotesModel.refsRevision
        return verdict.kind !== "remote" ? "" : verdict.remotesModel.remoteBranchOf(verdict.rowId).remote
    }
    /// Why the remote would turn the rename down beside the branches it carries (`NavSectionModel.remoteClash`): the
    /// new name is pushed while the old one still stands over there (`remote::replace_remote_branch`), so the row's
    /// own name is in the way of a folder made of it, either way round. Rename only — the new-branch box on a remote
    /// row makes a local branch. Undefined where nothing is in the way. Headless:
    /// `replace-remote-box origin/feature/topic-a:feature/topic-a/more`.
    readonly property var remoteClash: {
        verdict.remotesModel.refsRevision
        return !verdict.renaming || verdict.remote === "" || verdict.name === "" ? undefined
            : verdict.remotesModel.remoteClash(verdict.remote, verdict.name,
                                               verdict.remotesModel.remoteBranchOf(verdict.rowId).branch)
    }
    /// A rename to a name the remote already carries. Refused here: a plain push to an existing name fast-forwards
    /// it and reports success, moving somebody else's branch.
    readonly property bool taken: verdict.remoteClash !== undefined && verdict.remoteClash.kind === "taken"
    /// Where the worktree named in the box would go (`NavSectionModel.newWorktreeFor`), asked per keystroke; undefined
    /// for every other box.
    readonly property var worktreePlace: verdict.mode !== "worktree" ? undefined
        : verdict.worktreesModel.newWorktreeFor(verdict.name)
    /// Where a worktree's folder would go renamed to what is typed (`NavSectionModel.renamedWorktreeFor`), asked per
    /// keystroke; undefined for every other box, and for a name that is not one folder's.
    readonly property var folderPlace: verdict.kind !== "worktreeFolder" ? undefined
        : verdict.worktreesModel.renamedWorktreeFor(verdict.rowId, verdict.name)
    /// A branch being renamed that a rebase or bisect stopped in some worktree holds — this one's too: git renames none
    /// such, whatever the name (`NavSectionModel.heldByOperation`). A branch merely checked out in a worktree is not
    /// turned down: git renames it and moves that worktree's HEAD along, locked or not — a lock stops `worktree remove`
    /// / `move` / `prune`, not this. Undefined for every other box. Headless:
    /// `rename-branch-box fix/rebasing:fix/renamed --preset worktree-places` (`<branch>:<typed>` opens the box on a row
    /// other than HEAD's).
    readonly property var held: verdict.renaming && verdict.kind === "branch"
        ? verdict.worktreesModel.heldByOperation(verdict.rowId) : undefined
    readonly property string heldWhy: verdict.held === undefined ? ""
        : Words.heldByOperation(verdict.held.by, verdict.held.here,
                                verdict.worktreesModel.worktreeName(verdict.held.path).called)

    /// A new branch's box — the left menu's, and the graph's question (`CommitBranchFlow`) — makes the branch and
    /// switches to it (`Door::BranchName`): a write out since it opened that may move HEAD, or the held doors, would
    /// turn the press away, and the name with it. So the box turns the name down while one is out and keeps it for
    /// Enter again. Read off the tab's writes out (`writesOutRevision`) and where HEAD is drawn (`headRevision`), which
    /// the door reads.
    readonly property bool branchHeld: verdict.throughThisDoor && verdict.mode === "branch"
        && verdict.repoTab.writesOutRevision >= 0 && verdict.headRevision >= 0
        && (verdict.repoTab.pressesOut.doorsHeld || verdict.repoTab.doorWaits("branch-name", ""))
    /// The branch is made through this worktree's door (`branchHeld`). False for one made in another worktree once
    /// the tab stands there (`WorktreeBranchFlow`), which waits for that worktree's door itself: this one's writes
    /// out say nothing of it.
    property bool throughThisDoor: true
    /// Moves with the worktree's reading (`WorktreeModel.readingRevision`): where HEAD is drawn, which a new
    /// branch's door reads (`branchHeld`).
    property int headRevision: 0
    /// A new worktree's box and a worktree folder's rename are turned away at the press while every door is held — a
    /// replay, a plan's run, a worktree's move (`RepoPage.addWorktreeAt`, `RepoPage.renameWorktreeFolder`), which can
    /// begin after the box opened: the box turns the name down meanwhile and keeps it for Enter once they open, as a
    /// new branch's does (`branchHeld`). Not a box waiting on its own move, which holds the doors itself (`waiting`).
    readonly property bool worktreeHeld: (verdict.mode === "worktree" || verdict.kind === "worktreeFolder")
        && !verdict.waiting && verdict.repoTab.pressesOut.doorsHeld

    /// Whether what is typed cannot be accepted, and why — empty for a name the box takes.
    readonly property bool refused: verdict.refusedWhy !== ""
    readonly property string refusedWhy: {
        if (!verdict.open)
            return ""
        // The names already there are asked through slots, which a binding does not follow: the revisions are read so
        // a name made or deleted outside while the box stands is answered again, in every mode.
        verdict.branchesModel.refsRevision
        verdict.tagsModel.refsRevision
        // So are the repository's own rules (`RepoTab.nameFault`): its ref store, and a path limit read as it opened.
        verdict.repoTab.nameRulesSeq
        // A worktree's folder follows the disk's rules, not git's, and nothing git said goes into its box.
        if (verdict.kind === "worktreeFolder") {
            const folder = Words.worktreeRenameRefused(verdict.text, verdict.folderPlace)
            return folder === "" && verdict.worktreeHeld ? Words.otherCommandRunning : folder
        }
        // A new worktree is warned of what stands in its way before the press — that is the box's whole answer.
        if (verdict.mode === "worktree") {
            const made = verdict.worktreeNameRefused(
                verdict.name, verdict.branchesModel.nameClash(verdict.name, "", verdict.refsAsFiles),
                verdict.worktreePlace)
            return made === "" && verdict.name !== "" && verdict.worktreeHeld ? Words.otherCommandRunning : made
        }
        const name = verdict.name
        const tag = verdict.namesTag
        // A new branch or tag: git's rules, then the names already there.
        if (verdict.mode === "branch" || verdict.mode === "tag") {
            if (name === "")
                return ""
            const fault = Words.nameFault(verdict.repoTab, tag ? "tag" : "branch", name)
            if (fault !== "")
                return fault
            const clash = Words.nameClashed(
                (tag ? verdict.tagsModel : verdict.branchesModel).nameClash(name, "", verdict.refsAsFiles), tag)
            return clash === "" && verdict.branchHeld ? Words.otherCommandRunning : clash
        }
        if (!verdict.renaming)
            return ""
        // A stash's label is free text on one line, untrimmed (`GitFacts.validStashMessage`).
        if (verdict.kind === "stash")
            return GitFacts.validStashMessage(verdict.text) ? ""
                 : name === "" ? Words.nameNeeded
                 : qsTr("One line, and nothing invisible in it")
        if (name === "")
            return Words.nameNeeded
        if (verdict.heldWhy !== "")
            return verdict.heldWhy
        // A tag renamed to its own name in other case: git writes a ref as a file, so on a case-insensitive disk the
        // new name lands on the old one's and both are gone; core refuses it (`tag::rename`), and asking here puts the
        // answer in the box (デザイン規約 §答えの要らない報せ).
        if (tag && verdict.refsAsFiles && GitFacts.tagRenameCaseOnly(verdict.rowId, name))
            return Words.caseOnlyRename
        if (verdict.taken)
            return Words.remoteHasBranch(verdict.remote)
        // A remote branch's new name is kept here as `refs/remotes/<remote>/<name>`, a longer path than a branch's.
        const fault = verdict.remote !== ""
                      ? Words.nameFault(verdict.repoTab, "tracking", name, verdict.remote)
                      : Words.nameFault(verdict.repoTab, tag ? "tag" : "branch", name)
        if (fault !== "")
            return fault
        // A remote branch's rename asks the remote's branches (`remoteClash`, its taken name said above); a local
        // branch's or tag's the names here — a branch's own out of its own way, a tag's only unchanged
        // (`RefsSnapshot::tag_clash`).
        if (verdict.kind === "remote")
            return Words.nameClashed(verdict.remoteClash, false)
        if (verdict.kind !== "branch" && verdict.kind !== "tag")
            return ""
        return Words.nameClashed(
            (tag ? verdict.tagsModel : verdict.branchesModel).nameClash(name, verdict.rowId, verdict.refsAsFiles), tag)
    }
    /// The branch, tag or remote that line names, behind its mark (`Words.refusalMarks`) — asked again of the clash it
    /// was written from.
    readonly property var refusedMarks: {
        // Nothing refused, nothing to seat — and no clash asked of the model for it.
        if (verdict.refusedWhy === "")
            return []
        // A remote row's rename clashes among the remote's branches, which wear the remote's mark (`remoteClash`).
        if (verdict.renaming && verdict.remote !== "")
            return Words.refusalMarks(verdict.refusedWhy, verdict.remoteClash, false, verdict.remote)
        verdict.branchesModel.refsRevision
        verdict.tagsModel.refsRevision
        // A new worktree's box names the branch it makes, refused against the branches.
        const branch = verdict.mode === "branch" || verdict.mode === "worktree"
                       || (verdict.renaming && verdict.kind === "branch")
        const clash = !verdict.namesTag && !branch ? undefined
            : (verdict.namesTag ? verdict.tagsModel : verdict.branchesModel).nameClash(
                  verdict.name, verdict.renaming ? verdict.rowId : "", verdict.refsAsFiles)
        return Words.refusalMarks(verdict.refusedWhy, clash, verdict.namesTag, "")
    }
    /// The worktree's folder in that line, which the box's tip stands the tree mark in front of
    /// (`Words.worktreeNameMark` / `worktreeRenameMark`); empty where the line names none.
    readonly property string refusedMark: verdict.kind === "worktreeFolder"
        ? Words.worktreeRenameMark(verdict.refusedWhy, verdict.folderPlace)
        : verdict.heldWhy !== "" && verdict.refusedWhy === verdict.heldWhy && !verdict.held.here
        ? verdict.worktreesModel.worktreeName(verdict.held.path).called
        : Words.worktreeNameMark(verdict.refusedWhy, verdict.worktreePlace)

    // Each box that opens asks where Git for Windows draws a ref's whole path here: a `core.longpaths` set since the
    // last box counts in this one.
    onOpenChanged: if (verdict.open) verdict.repoTab.readNameRules()

    /// Why the name typed into the new-worktree box cannot be taken — the box's tip in the graph and in the left
    /// menu alike, everything git would refuse that this end can see, said before the press. `clash` is what
    /// `NavSectionModel.nameClash` answered for it among the branches; `place` what `NavSectionModel.newWorktreeFor`
    /// answered. Empty while nothing is typed: a box opened empty would turn the reader's arrival down
    /// (デザイン規約 §可否・警告の出し場所).
    function worktreeNameRefused(typed, clash, place) {
        const name = typed.trim()
        if (name === "")
            return ""
        const fault = Words.nameFault(verdict.repoTab, "branch", name)
        if (fault !== "")
            return fault
        const clashed = Words.nameClashed(clash, false)
        if (clashed !== "")
            return clashed
        return place === undefined ? "" : Words.worktreePlaceTaken(place.taken, place.name)
    }
}
