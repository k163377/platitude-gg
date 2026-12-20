import QtQuick
import QtTest
import platitude.ui
import "painted.js" as Painted

// What the two blocks that hold a message pair say stands beside it (`WipCommitBlock.besidePair`,
// `DetailsMessageBlock.besidePair`) against the column as laid out, under each set of rows. The sum is written out by
// hand — read off the column's own height, which carries the pair's, it would ring — so a row or a margin it misses or
// counts twice shows nowhere else: too little scrolls the block with the description still at rest, too much takes
// lines off the description the pane has room for (`MessageEditor.pairRoom`).
Item {
    id: root
    width: 420
    height: 900

    readonly property QtObject tab: QtObject {
        id: tab
        property int busyCount: 0
        property bool settling: false
        property bool stagingUnseen: false
        property int writesOutRevision: 0
        property bool amendEmpties: false
        property bool commitWaits: false
        property bool identityRead: true
        property bool identityUnread: false
        property bool identityMissing: false
        property bool committerMissing: false
        property bool signsCommits: false
        property string signingFormat: ""
        property int authorAvatar: 0
        property string authorAvatarUrl: ""
        property int committerAvatar: 0
        property string committerAvatarUrl: ""
        property bool headAuthorDiffers: false
        property bool headAuthorAnother: false
        property string headAuthorName: "Grace Hopper"
        property string headAuthorEmail: "grace@example.com"
        property int headAuthorAvatar: 1
        property string headAuthorAvatarUrl: ""
        function doorWaits(door, name) { return false }
        function resolveOperation(how, command, step, commits) {}
    }
    readonly property QtObject tree: QtObject {
        id: tree
        property int readingRevision: 0
        property string headOid: ""
        property string branch: "main"
        property string headCalled: "main"
        property bool detached: false
        property int stagedCount: 1
        property int unstagedCount: 0
        property int eolStagedCount: 0
        property int conflictCount: 0
        property bool unstagedBesideGitlinks: false
        property string opText: ""
        property string opCommand: ""
        property string opAlso: ""
        property int opStep: 0
        property int opSteps: 0
        property string opCommits: ""
        property string opStop: ""
        property string opEditOid: ""
        property bool opStanding: false
        property bool opMerging: false
        property bool opStepping: false
        property bool opEditing: false
        property bool opSkipFree: false
    }
    readonly property QtObject commit: QtObject {
        id: commit
        property string shaHex: "a1"
        property string sha8: "a1a1a1a1"
        property string authorName: "Ada Lovelace"
        property string authorEmail: "ada@example.com"
        property string authorTime: "2026-11-25T00:54:00+09:00"
        property int avatar: 0
        property string avatarUrl: ""
        property var coAuthors: []
        property string parentHex: ""
        property var parentHexes: []
    }

    WipCommitBlock {
        id: wip
        width: root.width
        height: 400
        repoTab: tab
        worktree: tree
        standingSubject: ""
        standingBody: ""
        onStandingMessage: false
        amending: false
        headPublished: false
        mateCount: 0
        commitTarget: "main"
        signingPointedAt: false
        commitPointedAt: false
        blockRoom: 400
        listHeight: 200
        listFloor: 2 * Theme.rowHeight
    }
    DetailsMessageBlock {
        id: details
        y: 450
        width: root.width
        height: 400
        details: commit
        blockRoom: 400
        listHeight: 200
        listFloor: 2 * Theme.rowHeight
        paneWidth: root.width
        editable: true
        editBlocked: ""
        saving: false
        busy: false
        published: false
        amendEmpties: false
        amendWaits: false
        amendConflicted: false
        amendNoIdentity: false
        intoPlan: false
        messageDirty: false
        signatureKind: ""
        signatureCode: ""
        signatureSigner: ""
        committerFace: 0
        committerFaceUrl: ""
        keptFace: -1
        keptFaceUrl: ""
        stashed: false
        signsCommits: false
        signingTip: ""
        avatarPointedAt: false
        signaturePointedAt: false
        summaryPointedAt: false
        savePointedAt: false
        mateCardInside: false
        authorCardInside: false
        parentCardOpen: false
    }

    TestCase {
        name: "BesidePair"
        when: windowShown

        /// `block`'s column less the pair in it is what the block says stands beside the pair — read once a frame has
        /// laid the rows out: a sum that misses a row stands against the column as it was before the row came.
        function readsAsLaidOut(block) {
            root.Window.window.update()
            verify(waitForRendering(block), "a frame laid the column out")
            const pair = Painted.itemUnder(block, child => child.pairHeight !== undefined)
            compare(pair.height, pair.pairHeight, "the pair stands at its own height")
            compare(block.wants - pair.pairHeight, block.besidePair)
        }

        function test_the_commit_block_data() {
            return [{ tag: "a first commit: the button", head: "", rows: [] },
                    { tag: "the amend row", head: "a1", rows: ["amend"] },
                    { tag: "the author box under it", head: "a1", rows: ["amend", "author"] },
                    { tag: "a merge: the exit card", head: "a1", rows: ["exit"] },
                    { tag: "an edit step: the amend row and the exit card", head: "a1", rows: ["amend", "exit"] }]
        }
        function test_the_commit_block(data) {
            const exit = data.rows.includes("exit")
            const edit = exit && data.rows.includes("amend")
            tree.headOid = data.head
            wip.amending = data.rows.includes("author")
            tab.headAuthorDiffers = wip.amending
            tree.opText = exit ? "STOPPED" : ""
            tree.opCommand = !exit ? "" : edit ? "rebase" : "merge"
            tree.opStanding = exit
            tree.opMerging = exit && !edit
            tree.opStepping = edit
            tree.opEditing = edit
            compare(wip.amendRowShown, data.rows.includes("amend"))
            compare(wip.authorOffered, data.rows.includes("author"))
            readsAsLaidOut(wip)
        }

        function test_the_details_block_data() {
            return [{ tag: "at rest", dirty: false }, { tag: "with the save row", dirty: true }]
        }
        function test_the_details_block(data) {
            details.messageDirty = data.dirty
            compare(details.saveRowShown, data.dirty)
            readsAsLaidOut(details)
        }
    }
}
