import QtQuick
import QtTest
import platitude.ui

// A question raised by the answer of the one standing in the pane (`GraphPane.startAsking`, `RepoPage.moveAgreed`):
// it takes that one's place with the bar still up, dressed as its own, and its pill takes the presses from the first
// one on. Asked of the pane itself — what the bar does once told to raise is `tst_askheld.qml`'s. Alone in its window:
// the openings are focus.
Item {
    id: root
    width: 900
    height: 400

    GraphPane {
        id: pane
        anchors.fill: parent
        // A repository whose walk has brought no row yet: what the pane's parts read off the two models at rest.
        graphModel: ListModel {
            property int headRow: -1
            property string headRowOid: ""
            property var headLabels: []
            property var goneChips: []
            property int headColor: 0
            property bool headMatched: false
            property var headGeometry: []
            property int headLane: 0
            property int headAvatar: 0
            property string headAvatarUrl: ""
            property string headSubject: ""
            property int maxLanes: 1
            property int rowTotal: 0
            property bool loading: false
            property bool truncated: false
            property bool growing: false
            property bool provisionalOn: false
            signal statsChanged()
        }
        worktree: QtObject {
            property bool unborn: false
            property string branch: "main"
            property int wipAdded: 0
            property int wipModified: 0
            property int wipDeleted: 0
            property int wipRenamed: 0
            property int wipCopied: 0
            property int conflictCount: 0
        }
        onAskConfirmed: tc.answer()
    }

    TestCase {
        id: tc
        name: "AskInPlace"
        when: windowShown

        property int answers: 0
        /// The owner's answer (`RepoPage.answerRowAsk`): the first one's run raises another question in its place,
        /// which stays; the second's goes down with its question.
        function answer() {
            tc.answers += 1
            if (tc.answers === 1)
                pane.startAsking("", "Leave the rebase?", "It ends here.", "Leave", true, true)
            else
                pane.stopAsking()
        }

        function test_a_question_raised_by_the_standing_ones_answer_takes_the_first_press() {
            const bar = pane.askCard
            pane.startAsking("", "Move main?", "", "Move", true, true)
            tryVerify(() => bar.settled && bar.pill !== null && bar.pill.activeFocus)
            for (let i = 0; i < bar.holdPresses; i++)
                keyClick(Qt.Key_Space)
            compare(tc.answers, 1)
            verify(pane.asking && bar.settled, "the next question stands where the last one stood")
            compare(pane.askLabel, "Leave the rebase?")
            verify(!bar.onFloor, "the last answer's floor is over as the next question is raised")
            compare(bar.holdProgress, 0, "and its fill is not this question's")

            for (let i = 0; i < bar.holdPresses; i++)
                keyClick(Qt.Key_Space)
            compare(tc.answers, 2, "every press counts, the first one too")
            tryVerify(() => bar.shut)
        }
    }
}
