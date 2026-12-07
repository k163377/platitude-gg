import QtQuick
import QtTest
import platitude
import "stages.js" as Stages
import "../../src/auto" as Automation

// A window's write pressed by an operation that does not join the page's dispatch is a breach said before it goes in
// (`WindowStage.pressWrite`): the dispatch's arm would take the write off the watch, and the run would wait on
// nothing until the ceiling.
Item {
    width: 100
    height: 100

    StageRig {
        id: rig
    }
    /// A tab's watch that counts its arms: a press refused before it goes in arms nothing.
    QtObject {
        id: tab
        property int arms: 0
        function watchNextWrite(what) {
            tab.arms = tab.arms + 1
            return ""
        }
        function writeInputWent() {
        }
    }
    Automation.WindowStage {
        id: op
        name: "unjoined"
        order: ["pressed"]
        property int presses: 0
        onTriggered: op.input("pressed", () => op.pressWrite(tab, "push", () => {
            op.presses = op.presses + 1
            return true
        }))
    }

    TestCase {
        name: "StageWriteUnjoined"
        when: windowShown

        function test_a_window_write_with_no_dispatch_to_join_is_refused_before_it_goes_in() {
            op.start()
            tryVerify(() => rig.route.read)
            compare(op.presses, 0, "the input path was never called")
            compare(tab.arms, 0, "nor the watch armed")
            const breaches = Stages.breaches(Harness.said)
            compare(breaches.length, 1)
            verify(breaches[0].includes("before joining the page's dispatch"), breaches[0])
        }
    }
}
