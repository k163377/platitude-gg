pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui
import platitude.ui.words

// A new branch at a commit, switched to (`git switch -c <name> <oid>` — `RepoTab.createBranch`): the double-click on a
// graph row that leads to no branch (`RepoPage.rowDoubleClicked`) and the graph's `Create branch here…`
// (`RepoPage.askBranchAt`). **Asked in the bar over the graph, as a worktree with no branch asks for one**
// (`WorktreeBranchFlow`; user decision — ask before changing): the heading says what the pill does and to which commit,
// the line under it asks for the name, the box opens empty, and `Switch` answers — Enter in the box too. The bar wears
// the accent, the commit's row marked. A name the box cannot take — git's rules, the names already there, a write out
// that may move HEAD or the held doors (`NameVerdict.branchHeld`) — shuts the pill, and the box says why as every name
// box does (`BranchNameForm.refusedWhy`); the name stays for the press again. The left panel's `Create branch here…`
// opens its box on the row that raised its menu (`RepoPage.askNameAt`). Draws nothing: the bar belongs to the graph.
// Headless: `commit-branch` (the question) / `commit-branch-refused` (a name turned down) / `commit-branch-go` (typed
// and answered) / `name-branch` (by the menu's row).
Item {
    id: flow

    required property RepoTab repoTab
    required property GraphPane graphPane
    /// The names already there, which the typed name is weighed against (`NameVerdict`).
    required property NavSectionModel remotesModel
    required property NavSectionModel worktreesModel
    required property NavSectionModel branchesModel
    required property NavSectionModel tagsModel
    /// Where HEAD is drawn, which the switch's door reads (`NameVerdict.headRevision`).
    property int headRevision: 0

    /// Whether this question is the one standing, which is what its bindings on the bar hang off.
    property bool asking: false
    /// The commit asked about, and the name in the box.
    property string oid: ""
    property string name: ""

    /// What the box may take: a new branch made and switched to here (`NameVerdict`'s `branch` mode, through this
    /// worktree's door).
    readonly property NameVerdict verdict: NameVerdict {
        repoTab: flow.repoTab
        headRevision: flow.headRevision
        remotesModel: flow.remotesModel
        worktreesModel: flow.worktreesModel
        branchesModel: flow.branchesModel
        tagsModel: flow.tagsModel
        open: flow.asking
        mode: "branch"
        text: flow.name
    }

    /// Raise the standing question with this form in it; the page owns the bar.
    signal askRequested(string oidHex, string label, string accept, var run, var form, var marks)

    /// The question raised on `oidHex`, the box empty — over whatever stood in the bar, as a press's own question is.
    function start(oidHex) {
        if (oidHex === "")
            return
        flow.oid = oidHex
        flow.name = ""
        const id = flow.shortId(oidHex)
        flow.askRequested(oidHex, flow.heading(id), qsTr("Switch"), flow.answer, nameForm,
                          { "label": Words.marksOf(flow.heading, [[id, Words.unmarked]]) })
        // After the bar is up: raising it resets what the bindings below own (`WorktreeBranchFlow.enter`).
        flow.asking = true
    }
    /// The pill, and Enter in the box (`AskBar.answerFromForm`, which asks the pill first). Answers whether the queue
    /// took it: `false` keeps the question, the name in it (`RepoPage.answerRowAsk`).
    function answer() {
        if (flow.verdict.name === "" || flow.verdict.refused)
            return false
        return flow.repoTab.createBranch(flow.verdict.name, flow.oid, true)
    }

    /// A commit as the rows name it (`GitHubLinks.shortId`).
    function shortId(oidHex) {
        return oidHex.substring(0, 8)
    }
    /// The heading: what the pill does, and the commit it does it at — named, since the row may be scrolled off by the
    /// time the reader answers.
    function heading(id) {
        //: %1 is the 8-character id of the commit the new branch starts at.
        return qsTr("Switch to a new branch at %1").arg(id)
    }
    /// The line under it: a request to type, `Enter`, as the app's other boxes ask.
    function line() {
        return qsTr("Enter a name for the branch.")
    }

    // Bindings, since the pill follows what is typed and the doors. `RestoreNone`: letting go happens at the press that
    // walks away, with the bar still on screen (`PublishFlow`).
    Binding {
        target: flow.graphPane
        property: "askAnswerable"
        value: flow.verdict.name !== "" && !flow.verdict.refused
        when: flow.asking
        restoreMode: Binding.RestoreNone
    }
    // It asks for something, so it wears the accent, a name it cannot take included (`WorktreeBranchFlow`).
    Binding {
        target: flow.graphPane
        property: "askNeutral"
        value: true
        when: flow.asking
        restoreMode: Binding.RestoreNone
    }
    Binding {
        target: flow.graphPane
        property: "askDetail"
        value: flow.line()
        when: flow.asking
        restoreMode: Binding.RestoreNone
    }

    Component {
        id: nameForm
        BranchNameForm {
            name: flow.name
            refused: flow.verdict.refused
            refusedWhy: flow.verdict.refusedWhy
            refusedMarks: flow.verdict.refusedMarks
            onNameEdited: typed => flow.name = typed
        }
    }
}
