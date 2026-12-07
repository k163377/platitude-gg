import QtQuick
import QtTest
import platitude
import "stages.js" as Stages
import "../../src/auto" as Automation

// Arming over a pressed write not yet waited out is the tab's breach (`WriteContract.arm`): the input path is never
// called, the breach is said once in the tab's words, and the run ends. Past the end nothing arms — a write would go in
// after it — and a second breach says nothing more (`WriteContract.broke`).
Item {
    width: 100
    height: 100

    StageRig {
        id: rig
    }
    /// A tab whose watch is still waiting out a write the run pressed: every arm is the breach.
    QtObject {
        id: pressedTab
        function watchNextWrite(what) {
            return "the write pressed for (push) was still out: answered id 7 — and " + what + " was armed over it"
        }
    }
    /// A tab that counts what reaches it.
    QtObject {
        id: laterTab
        property int arms: 0
        function watchNextWrite(what) {
            laterTab.arms = laterTab.arms + 1
            return ""
        }
    }
    Automation.PageStage {
        id: op
        name: "rearm"
        order: ["pressed"]
        property int presses: 0
        onTriggered: op.input("pressed", () => Automation.WriteContract.press(pressedTab, "second", () => {
            op.presses = op.presses + 1
            return true
        }))
    }

    TestCase {
        name: "StageWriteArm"
        when: windowShown

        function test_an_arm_over_a_write_still_out_ends_the_run_and_nothing_arms_past_it() {
            op.start()
            tryVerify(() => rig.route.read)
            compare(op.presses, 0, "the input path was never called")
            const broke = Harness.said.filter(line => line.startsWith("write_contract "))
            compare(broke.length, 1)
            verify(broke[0].endsWith("and second was armed over it"), broke[0])
            compare(Stages.breaches(Harness.said).length, 0, "no stage breach follows it")

            verify(!Automation.WriteContract.arm(laterTab, "late"), "past the end nothing arms")
            compare(laterTab.arms, 0)
            compare(Automation.WriteContract.tab, pressedTab, "the ceiling still reads the tab the breach was on")
            Automation.WriteContract.broke("again")
            compare(Harness.said.filter(line => line.startsWith("write_contract ")).length, 1, "said once")
        }
    }
}
