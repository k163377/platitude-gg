import QtQuick
import QtTest
import platitude.ui
import platitude.ui.words

// The exit card's `--continue` greys where git turns it down off the tree on screen, and only there
// (`OpExitCard.continueRefused`, measured on 2.55): a rebase over an unstaged change of a tracked file — a submodule's
// goes through (`WorktreeModel.unstagedBesideGitlinks`) —, a pick or a revert with nothing staged, whatever stands
// unstaged beside it, and a step's commit made of what is staged where git has said it lacks a person that commit
// records. Driven by the card's own inputs.
Item {
    id: root
    width: 400
    height: 400

    readonly property QtObject tab: QtObject {
        id: tab
        property int busyCount: 0
        property bool settling: false
        property bool stagingUnseen: false
        property int writesOutRevision: 0
        property bool committerMissing: false
        property bool identityMissing: false
        function doorWaits(door, name) {
            return false
        }
        function resolveOperation(how, command, step, commits) {}
    }
    readonly property QtObject tree: QtObject {
        id: tree
        property int readingRevision: 0
        property string opText: "REBASING"
        property string opCommand: "rebase"
        readonly property bool opStanding: opText !== ""
        property string opAlso: ""
        property int opStep: 1
        property int opSteps: 2
        property string opCommits: ""
        property string opStop: ""
        property bool opEditing: false
        property string opEditOid: ""
        property bool opMerging: false
        property bool opStepping: true
        property bool detached: false
        property string branch: "main"
        readonly property string headCalled: detached ? "HEAD" : branch
        property bool opSkipFree: false
        property int conflictCount: 0
        property int stagedCount: 0
        property int unstagedCount: 0
        property bool unstagedBesideGitlinks: false
    }

    OpExitCard {
        id: card
        width: root.width
        repoTab: tab
        worktree: tree
    }

    TestCase {
        name: "ContinueRefused"
        when: windowShown

        function init() {
            tree.opText = "REBASING"
            tree.opCommand = "rebase"
            tree.conflictCount = 0
            tree.stagedCount = 0
            tree.unstagedCount = 0
            tree.unstagedBesideGitlinks = false
            tab.committerMissing = false
            tab.identityMissing = false
        }

        /// The first item under `from` that `wanted` answers for, depth first.
        function find(from, wanted) {
            for (let i = 0; i < from.children.length; i++) {
                const child = from.children[i]
                if (wanted(child))
                    return child
                const deeper = find(child, wanted)
                if (deeper !== null)
                    return deeper
            }
            return null
        }
        function continueRow() {
            const found = find(card, item => item.code === "--continue")
            verify(found !== null, "the --continue row stands")
            return found
        }

        function test_a_rebase_goes_on_over_a_submodule_changed_alone() {
            const row = continueRow()
            tree.stagedCount = 1
            tree.unstagedCount = 1
            verify(row.enabled, "a submodule's change: git checks with --ignore-submodules")
            compare(row.blockedWhy, "")
            tree.unstagedBesideGitlinks = true
            verify(!row.enabled, "a file's change: git turns it down")
            compare(row.blockedWhy, card.continueRefused)
            verify(card.continueRefused !== "")
        }

        function test_a_pick_with_nothing_staged_greys_whatever_stands_unstaged() {
            const row = continueRow()
            for (const command of ["cherry-pick", "revert"]) {
                tree.opText = command === "revert" ? "REVERTING" : "CHERRY-PICKING"
                tree.opCommand = command
                tree.stagedCount = 0
                tree.unstagedCount = 1
                tree.unstagedBesideGitlinks = true
                verify(!row.enabled, command + ": nothing staged, an unrelated change beside it")
                verify(card.continueRefused !== "")
                tree.stagedCount = 1
                verify(row.enabled, command + ": something staged goes on over unstaged changes")
                compare(row.blockedWhy, "")
            }
        }

        /// What is staged is the stopped step's commit: a rebase's and a pick's keep the stopped commit's author and
        /// need the committer alone, a revert's are one's own and need both (`identity::Needs::of_continue`). Nothing
        /// staged, a rebase's may make no commit of its own, and goes to git.
        function test_a_steps_commit_greys_where_a_person_it_records_is_missing() {
            const row = continueRow()
            tab.identityMissing = true
            tree.stagedCount = 0
            verify(row.enabled, "rebase: nothing staged, maybe no commit")
            tree.stagedCount = 1
            verify(row.enabled, "rebase: the author missing, the step's kept")
            tab.committerMissing = true
            verify(!row.enabled, "rebase: the committer missing")
            compare(row.blockedWhy, Words.noIdentity)
            tree.opText = "CHERRY-PICKING"
            tree.opCommand = "cherry-pick"
            verify(!row.enabled, "cherry-pick: the committer missing")
            tab.committerMissing = false
            verify(row.enabled, "cherry-pick: the author missing, the picked one's kept")
            tree.opText = "REVERTING"
            tree.opCommand = "revert"
            verify(!row.enabled, "revert: its commit is one's own")
            compare(row.blockedWhy, Words.noIdentity)
            tab.identityMissing = false
            verify(row.enabled)
            compare(row.blockedWhy, "")
        }
    }
}
