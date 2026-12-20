import QtQuick
import QtTest
import platitude
import platitude.ui

// The tab arriving in the worktree it was sent to (`WorktreeBranchFlow.arrived`): once that worktree is read, the
// press is settled there — on the operation stopped in it, by a new branch, or by nothing. Only the branch is a write,
// so it alone waits for that worktree's door; one shut by a write still out there (a commit its hooks hold) keeps
// nobody from the ways out. A write whose own operation that may be (a replay left running) is waited out: half-way,
// it has no ways out to land on.
Item {
    id: root
    width: 100
    height: 100

    property var made: []
    property int landed: 0

    readonly property RepoTab tab: RepoTab {
        id: tab
        onBranchAsked: (name, at, switchTo) => root.made = root.made.concat([[name, at, switchTo]])
    }
    readonly property NavSectionModel section: NavSectionModel {
        id: section
    }
    WorktreeBranchFlow {
        id: flow
        repoTab: tab
        graphPane: null
        remotesModel: section
        worktreesModel: section
        branchesModel: section
        tagsModel: section
        onLandOnTreeRequested: root.landed++
        // The stand, as the page gives it: the tab's path moves, and what was read of the worktree left is dropped.
        onEnterRequested: path => {
            flow.treeRead = false
            flow.stoodIn(path)
            tab.repoPath = path
        }
    }

    TestCase {
        name: "WorktreeArrival"
        when: windowShown

        function init() {
            flow.forget()
            tab.repoPath = "/work/home"
            flow.treeRead = true
            flow.treeBlocked = false
            flow.operationRuns = false
            flow.doorOpen = true
            root.made = []
            root.landed = 0
        }

        /// The tab there with its door shut, the worktree read and an operation standing in it or not.
        function arrive(name, blocked) {
            flow.enterWith("/work/there", name)
            flow.doorOpen = false
            flow.treeBlocked = blocked
            verify(flow.owed, "owed until the worktree is read")
            flow.treeRead = true
        }

        function test_the_ways_out_are_not_held_by_a_write_out_there_data() {
            return [
                { tag: "no branch to make", name: "" },
                { tag: "one the operation leaves unmade", name: "there" },
            ]
        }
        function test_the_ways_out_are_not_held_by_a_write_out_there(data) {
            arrive(data.name, true)
            tryVerify(() => !flow.owed, undefined, "the press is settled")
            compare(root.landed, 1, "on the ways out")
            compare(root.made, [])
        }

        function test_an_operation_still_running_there_is_no_stop_data() {
            return [
                { tag: "gone with its end", name: "", stops: false, landed: 0, made: [] },
                { tag: "gone, a branch to make", name: "there", stops: false, landed: 0, made: [["there", "", true]] },
                { tag: "stopped at its end", name: "", stops: true, landed: 1, made: [] },
                { tag: "stopped, a branch unmade", name: "there", stops: true, landed: 1, made: [] },
            ]
        }
        function test_an_operation_still_running_there_is_no_stop(data) {
            flow.operationRuns = true
            arrive(data.name, true)
            verify(flow.owed && !flow.arrived, "held while the write runs")
            flow.treeBlocked = data.stops
            verify(flow.owed && !flow.arrived, "read between two of its steps, held still")
            flow.doorOpen = true
            flow.operationRuns = false
            tryVerify(() => !flow.owed, undefined, "ended, the press is settled")
            compare([root.landed, root.made], [data.landed, data.made])
        }

        function test_a_worktree_entered_for_itself_is_settled_once_read() {
            arrive("", false)
            tryVerify(() => !flow.owed, undefined, "nothing is waited for")
            compare([root.landed, root.made], [0, []])
        }

        function test_a_new_branch_waits_for_the_door() {
            arrive("there", false)
            verify(flow.owed && !flow.arrived, "held by the write out there")
            flow.doorOpen = true
            tryVerify(() => !flow.owed, undefined, "the door open, the press is settled")
            compare([root.landed, root.made], [0, [["there", "", true]]])
        }
    }
}
