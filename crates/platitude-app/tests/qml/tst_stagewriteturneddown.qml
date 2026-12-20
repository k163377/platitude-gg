import QtQuick
import QtTest
import platitude
import "stages.js" as Stages
import "../../src/auto" as Automation

// A press that went in but that the tab's door took nothing of — a pin that names no object, a gate a write out holds
// — is answered by nothing: the run ends on it as it goes in (`WriteContract.taken`), said once, instead of waiting for
// its write to the ceiling. A press the tab took, and one no door has heard yet (another model's), go on.
Item {
    width: 100
    height: 100

    StageRig {
        id: rig
    }
    /// A tab whose door leaves the watch at the stage the next press is to find (`RepoTab.writeWatchStage`).
    readonly property QtObject tab: QtObject {
        id: tab
        property string leaves: ""
        property string stage: "asleep"
        property int went: 0
        property string broken: ""
        function watchNextWrite(what) {
            tab.stage = "armed"
            return ""
        }
        function ask() {
            tab.stage = tab.leaves
            return true
        }
        function writeInputWent() {
            tab.went = tab.went + 1
        }
        function writeWatchStage() {
            return tab.stage
        }
        function writeWanted() {
            return "delete tag"
        }
        function breakWriteContract(breach) {
            tab.broken = breach
        }
    }
    Automation.PageStage {
        id: op
        name: "delete"
        order: ["pressed"]
        property var answered: undefined
        onTriggered: {
            op.input("pressed", () => {
                op.answered = Automation.WriteContract.press(tab, "delete tag", () => tab.ask())
                return op.answered
            })
            op.stop()
        }
    }

    TestCase {
        name: "StageWriteTurnedDown"
        when: windowShown

        /// One press, finding the door as `leaves` says; what it answered.
        function pressed(leaves) {
            tab.leaves = leaves
            op.answered = undefined
            op.start()
            tryVerify(() => op.answered !== undefined)
            return op.answered
        }

        function test_a_press_the_tab_took_nothing_of_ends_the_run_once() {
            compare(pressed("held"), true, "the tab took it")
            compare(pressed("armed"), true, "no door has heard it yet")
            compare(tab.went, 2)
            verify(!Automation.Awaited.broken)

            compare(pressed("turned-down"), false, "the tab took nothing")
            tryVerify(() => rig.route.read)
            verify(Automation.Awaited.broken)
            compare(tab.went, 2, "a press nothing answers is none the run waits on")
            verify(tab.broken.indexOf("delete tag") >= 0, "the watch is told, the press named")
            compare(Harness.said.filter(line => line.startsWith("write_contract ")).length, 1, "said once")
            compare(Stages.breaches(Harness.said).length, 0, "no stage breach follows it")
        }
    }
}
