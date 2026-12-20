pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui
import platitude.ui.words

// The tab going to another worktree, **by any road** (`RepoPage.enterWorktree` — the folder's chip and its row in the
// chip's card, the WORKTREES row, another worktree's row of changes, the menus' `Open`, the band's worktree rows, a
// branch another worktree holds; user decision — ask before changing). Where that worktree has a branch to land on —
// out, or **kept by a rebase or bisect stopped there, which lands back on it** (`keptBy`; user decision) — the tab
// goes, nothing asked. Where it stands on none, **the tab goes and stands in that worktree, and the worktree switches
// to a new branch there** (`git switch -c <name>` in it — `RepoTab.createBranch` once the tab stands there and has
// read it, `arrived`; user decision — ask before changing). The name is the worktree's folder, **asking nothing** where
// git's rules take it (user decision). Only where they turn it down — a branch already has it, it is no branch's at
// all (`NameVerdict`) — does the bar over the graph ask for another: the box opens on the folder's name, **its frame in
// `warning` the only word of why** (user decision — ask before changing), the line under the heading always asking
// for the name, the bar in its accent. While the question stands it follows that worktree as the list reads it: a
// branch taken outside, and the heading says so, **the box staying** — the question still asks for the name of a new
// branch to switch it to (user decision — ask before changing); the worktree gone, and the question is put away, the
// notice saying to create it again (user decision). **Where an operation stands on arrival, no branch is made** (user
// decision — ask before changing) — git refuses `switch` mid-merge / rebase / cherry-pick / revert and over unmerged
// paths, and mid-bisect moves the worktree off under the bisect with a warning; hanging HEAD on a new branch under a
// stopped pick (`branch` + `symbolic-ref`, which keeps it) was turned down, as what is done outside meanwhile would
// catch it half-way — and the page lands on its ways out (`landOnTreeRequested`). What a write left running there has
// standing half-way is none (デザイン規約 §メニュー): the press waits for that write to end (`operationRuns`). The
// worktree the tab stands in, one the list no longer holds and one listed without its `.git` go as asked: where git
// will not open it, the page says so and the tab stays (`RepoPage.refuseWorktree`). Draws nothing: the bar belongs to
// the graph.
// Headless: `worktree-branch` (the question, `--preset worktree-taken`; over the repository's own worktree,
// `--preset worktree-loose`) / `worktree-branch-cleared` / `-branched` / `-gone` (the question following outside) /
// `worktree-branch-go` (the tab there, on the branch, asked or not; `…:busy`, with this worktree's door shut;
// `<row>,<row>`, behind another press) / `worktree-branch-spent` (a press whose worktree the tab passes by) /
// `worktree-stand` (by the WORKTREES row) / `worktree-branch-stopped` (entered only, on the ways out: a rebase,
// `--preset worktree-places`; a pick on no branch, `--preset worktree-picking`) / `write-left rebase` (come back to
// one still running; `rebase:stops`, stopped at its end).
Item {
    id: flow

    required property RepoTab repoTab
    required property GraphPane graphPane
    /// The names already there, which the typed name is weighed against (`NameVerdict`), and the worktrees.
    required property NavSectionModel remotesModel
    required property NavSectionModel worktreesModel
    required property NavSectionModel branchesModel
    required property NavSectionModel tagsModel
    /// Where HEAD is drawn, which a new branch's door reads (`NameVerdict.headRevision`).
    property int headRevision: 0
    /// The door a new branch switched to goes through (`Door::BranchName`) is open: a tab just stood in a worktree
    /// holds its doors until that session settles, and a write asked through a held door is turned away.
    property bool doorOpen: true

    /// Raise the standing question with this form in it; the page owns the bar.
    signal askRequested(string oidHex, string label, string accept, var run, var form, var marks)
    /// Stand the tab in the worktree at `path` (`RepoPage.openWorktreeRequested`).
    signal enterRequested(string path)
    /// The question put away, the worktree it asked about gone: the page takes the bar down and says so.
    signal putAway(string label, string detail, var marks)
    /// The tab arrived where an operation stopped: the page lands on that worktree's own row, where its ways out stand
    /// (`OpExitCard`), as a tab opening on it does (`RepoPage.trySelectDefault`), rather than on the commit carried
    /// over.
    signal landOnTreeRequested()

    /// Whether this question is the one standing, which is what its bindings on the bar hang off.
    property bool asking: false
    /// The worktree asked about: its path (`NavSectionModel.worktreeAt`), and its folder as its chip says it, behind
    /// its mark — the house for the repository's own, the tree for the rest (デザイン規約 §ref の種別).
    property string path: ""
    property string folder: ""
    property string mark: "tree"
    /// The name in the box.
    property string name: ""

    /// That worktree as the list reads it now, undefined once it is gone. A listing that changes a row says so on the
    /// list's `changed` (`total` among it; its `refsRevision` follows refs alone), so what is done to it outside
    /// reaches a standing question.
    readonly property var standing: {
        flow.worktreesModel.total
        return flow.path === "" ? undefined : flow.worktreesModel.worktreeFacts(flow.path)
    }
    /// The branch it took while asked; empty while it stands on none.
    readonly property string branchNow: flow.standing === undefined ? "" : flow.standing.branch
    readonly property bool gone: flow.asking && flow.standing === undefined
    // A turn later: the list's notify is still being delivered, and the page takes the bar down.
    onGoneChanged: if (flow.gone) flow.goneLater.restart()
    readonly property TurnLater goneLater: TurnLater {
        onTriggered: {
            if (!flow.gone)
                return
            // What went is said in the heading; the line, what to do about it (`Words` reasons: what is wrong —
            // how to fix it).
            flow.putAway(flow.goneHeading(flow.folder), qsTr("Create the worktree again if you still need it."),
                         Words.marksOf(flow.goneHeading, [[flow.folder, flow.mark]]))
        }
    }

    /// The worktree the tab was sent to (`enterWith`), and the branch it is to switch to there — empty for none —,
    /// settled on its arrival (`arrived`). `owed` until then: the page reads it as a landing it owes
    /// (`RepoPage.pageLanding`).
    property string pendingPath: ""
    property string pendingName: ""
    readonly property bool owed: flow.pendingPath !== ""
    /// The arrived worktree read: its status in (`WorktreeModel.loaded` / `headKnown`, both reset by the stand), so
    /// what stands there is that worktree's and not the one left.
    property bool treeRead: false
    /// An operation stands there, or unmerged paths (`WorktreeModel.movesBlocked`): no `switch` is tried.
    property bool treeBlocked: false
    /// …and may be the doing of a write still running there (`RepoTab.operationRuns`): a replay, a merge, a pick or a
    /// pull left half-way has stopped nowhere, and what it leaves is read once it has ended.
    property bool operationRuns: false
    /// The tab stands in that worktree, its session open (`TabMsg::Opened` sets both at once), read, no operation still
    /// running there — and, where a branch is to be made, the door open. Nothing else done here writes, and that door
    /// may be shut for as long as a write left running there takes.
    readonly property bool arrived: flow.pendingPath !== "" && flow.repoTab.state === "open"
                                    && GitFacts.samePath(flow.repoTab.repoPath, flow.pendingPath)
                                    && flow.treeRead && !flow.operationRuns
                                    && (flow.pendingName === "" || flow.treeBlocked || flow.doorOpen)
    // A turn later: the tab's own notify is still being delivered, and the write is that tab's slot.
    onArrivedChanged: if (flow.arrived) flow.makeLater.restart()
    readonly property TurnLater makeLater: TurnLater {
        onTriggered: {
            if (!flow.arrived)
                return
            const name = flow.pendingName
            flow.forget()
            // An operation stopped there — one keeping a branch it lands back on, or one on no branch at all: no
            // branch is made, and its ways out are what the tab came to.
            if (flow.treeBlocked) {
                flow.landOnTreeRequested()
                return
            }
            // At the worktree's own HEAD: wherever it stands now, it keeps its work and takes the name.
            if (name !== "")
                flow.repoTab.createBranch(name, "", true)
        }
    }
    /// Where the tab's last stand went (`stoodIn`), and whether the one into `pendingPath` has begun. The strip
    /// places one road at a time and stands the tab in the order asked (`TabsModel::asking`), so a stand anywhere else
    /// before it is an earlier road's, and one after it means the tab went on elsewhere — that worktree would not open
    /// and the tab stood back home, or a later road took it: the press is spent.
    property string stoodToward: ""
    property bool pendingStood: false
    /// A stand begun, into `worktree` (`RepoPage.standInWorktree`).
    function stoodIn(worktree) {
        flow.stoodToward = worktree
        if (flow.pendingPath === "")
            return
        if (GitFacts.samePath(worktree, flow.pendingPath))
            flow.pendingStood = true
        else if (flow.pendingStood)
            flow.forget()
    }
    /// The worktree at `path` would not open, so no stand into it begins (`RepoPage.refuseWorktree`). A press on
    /// another worktree since is still on its way.
    function refused(path) {
        if (flow.pendingPath !== "" && GitFacts.samePath(path, flow.pendingPath))
            flow.forget()
    }
    /// The press spent: arrived, turned down, gone elsewhere, or its road ended off this page (`RepoPage.leaveFront`).
    function forget() {
        flow.pendingPath = ""
        flow.pendingName = ""
        flow.pendingStood = false
    }
    // Nowhere left to fall back to (`TabMsg::OpenFailed` on the repository's own worktree): the page shows that.
    readonly property bool tabFailed: flow.repoTab.state === "error"
    onTabFailedChanged: if (flow.tabFailed) flow.forget()

    /// What the box may take: a new branch's rules (`NameVerdict`'s `branch` mode) — but for its door, which is that
    /// worktree's: the tab waits for it there (`arrived`), and this one's writes out say nothing of it.
    readonly property NameVerdict verdict: NameVerdict {
        repoTab: flow.repoTab
        headRevision: flow.headRevision
        remotesModel: flow.remotesModel
        worktreesModel: flow.worktreesModel
        branchesModel: flow.branchesModel
        tagsModel: flow.tagsModel
        throughThisDoor: false
        open: flow.asking
        mode: "branch"
        text: flow.name
    }
    /// The folder's name, weighed by the same rules as the road in reads it (`enter`) and closed again after — open,
    /// it would ask the names again at every reading.
    property string folderTried: ""
    readonly property NameVerdict folderVerdict: NameVerdict {
        repoTab: flow.repoTab
        headRevision: flow.headRevision
        remotesModel: flow.remotesModel
        worktreesModel: flow.worktreesModel
        branchesModel: flow.branchesModel
        tagsModel: flow.tagsModel
        throughThisDoor: false
        open: flow.folderTried !== ""
        mode: "branch"
        text: flow.folderTried
    }

    /// The tab sent to the worktree at `path`, by any road (`RepoPage.enterWorktree`): straight there where it has a
    /// branch to land on — out, or kept by a stopped operation — or an operation stands there, else there on a new
    /// branch under its folder's name, or the question where that name is turned down. What stands there is settled
    /// again on arrival (`arrived`): the listing read it earlier, and unmerged paths are not in it. The worktree the tab
    /// stands in, one the list does not hold and one listed without its `.git` (`PRUNABLE`) go as asked, git saying
    /// what is there.
    function enter(path) {
        if (path === "")
            return
        const facts = flow.worktreesModel.worktreeFacts(path)
        if (facts === undefined || facts.change === "PRUNABLE" || GitFacts.samePath(path, flow.repoTab.repoPath)) {
            flow.enterRequested(path)
            return
        }
        // A branch out, one a stopped operation keeps, or an operation standing on none: nothing is made there, so
        // no name is asked for.
        if (facts.branch !== "" || facts.keptBy !== "" || facts.stopped) {
            flow.enterWith(path, "")
            return
        }
        const folder = facts.name
        flow.folderTried = folder
        const free = !flow.folderVerdict.refused
        const name = flow.folderVerdict.name
        flow.folderTried = ""
        if (free) {
            flow.enterWith(path, name)
            return
        }
        flow.path = path
        flow.folder = folder
        flow.mark = flow.worktreesModel.worktreeName(path).home ? "home" : "tree"
        flow.name = folder
        flow.askRequested(facts.head, flow.heading(folder), qsTr("Switch"), flow.answer, nameForm,
                          { "label": Words.marksOf(flow.heading, [[folder, flow.mark]]) })
        // After the bar is up: raising it resets what the bindings below own, and an unchanged binding does not push
        // back (`PublishFlow.startPublishAsk`).
        flow.asking = true
    }
    /// The tab sent to the worktree at `at`, there to make the branch `name` — none for empty. Already on its way
    /// there (a stand into it up), the press rides that stand: the strip answers it by the tab it moved, with no stand
    /// of its own (`TabsModel::ask`).
    function enterWith(at, name) {
        flow.pendingPath = at
        flow.pendingName = name
        flow.pendingStood = flow.repoTab.standing && GitFacts.samePath(flow.stoodToward, at)
        flow.enterRequested(at)
    }
    /// The pill: the worktree switched to a new branch under the name typed, a branch taken while asked or not.
    function answer() {
        if (flow.standing !== undefined)
            flow.enterWith(flow.path, flow.verdict.name)
    }

    /// The headings, the worktree's folder behind its mark (デザイン規約 §ref の種別「名前の印」). That worktree has no
    /// branch (user decision — ask before changing): HEAD detached, which `git branch` lists as `(HEAD detached at …)`.
    function heading(folder) {
        //: %1 is a worktree's folder name. Said when that worktree has no branch to switch to.
        return qsTr("%1 has no branch").arg(folder)
    }
    /// …and once it took one outside while asked.
    function headingOn(folder, branch) {
        //: %1 is a worktree's folder name, %2 the branch it took while the question stood.
        return qsTr("%1 is on %2").arg(folder).arg(branch)
    }
    /// The line under the heading, whatever the worktree stands on: a request to type (user decision — ask before
    /// changing) — `Enter`, as the app's other boxes ask — the name of the branch to use in the worktree the tab goes
    /// to (user decision), named by its folder behind its mark: "this worktree" would read as the one stood in.
    function line(folder) {
        //: %1 is the folder name of the worktree the tab goes to, which switches to the branch typed.
        return qsTr("Enter a name for the branch to use in %1.").arg(folder)
    }
    function goneHeading(folder) {
        //: %1 is a worktree's folder name. Said when that worktree was removed while the question stood.
        return qsTr("%1 is gone").arg(folder)
    }

    // Bindings, since the question changes with what is typed and with the worktree. `RestoreNone`: letting go happens
    // at the press that walks away, with the bar still on screen (`PublishFlow`).
    Binding {
        target: flow.graphPane
        property: "askLabel"
        value: flow.branchNow === "" ? flow.heading(flow.folder)
                                          : flow.headingOn(flow.folder, flow.branchNow)
        when: flow.asking
        restoreMode: Binding.RestoreNone
    }
    Binding {
        target: flow.graphPane
        property: "askLabelMarks"
        value: flow.branchNow === ""
               ? Words.marksOf(flow.heading, [[flow.folder, flow.mark]])
               : Words.marksOf(flow.headingOn, [[flow.folder, flow.mark], [flow.branchNow, "branch"]])
        when: flow.asking
        restoreMode: Binding.RestoreNone
    }
    // The worktree's row: where it stands now, moved outside or not.
    Binding {
        target: flow.graphPane
        property: "askOid"
        value: flow.standing === undefined ? "" : flow.standing.head
        when: flow.asking && flow.standing !== undefined
        restoreMode: Binding.RestoreNone
    }
    Binding {
        target: flow.graphPane
        property: "askAnswerable"
        value: flow.verdict.name !== "" && !flow.verdict.refused
        when: flow.asking
        restoreMode: Binding.RestoreNone
    }
    // It asks for something, so it wears the accent, a name it cannot take included: the warning is the box's alone
    // (user decision — ask before changing), the bar's words and the marked row keeping the accent.
    Binding {
        target: flow.graphPane
        property: "askNeutral"
        value: true
        when: flow.asking
        restoreMode: Binding.RestoreNone
    }
    // The same request to type, whatever is in the box and whatever the worktree stands on (user decision — ask before
    // changing): a name turned down says so in the box's frame alone.
    Binding {
        target: flow.graphPane
        property: "askDetail"
        value: flow.line(flow.folder)
        when: flow.asking
        restoreMode: Binding.RestoreNone
    }
    Binding {
        target: flow.graphPane
        property: "askDetailMarks"
        value: Words.marksOf(flow.line, [[flow.folder, flow.mark]])
        when: flow.asking
        restoreMode: Binding.RestoreNone
    }

    Component {
        id: nameForm
        BranchNameForm {
            name: flow.name
            refused: flow.verdict.refused
            onNameEdited: typed => flow.name = typed
        }
    }
}
