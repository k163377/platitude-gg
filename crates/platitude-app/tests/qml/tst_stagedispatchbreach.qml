import QtQuick
import QtTest
import platitude
import "stages.js" as Stages
import "../../src/auto" as Automation

// An input whose press breaks the run — here the write contract, a write answering neither way — went in as no input
// (`StageTimer.inputThen`, which the verb's dispatches go through): the generation moves to no stage and keeps
// nothing the press witnessed, and what follows the input — reading that witness, finishing the dispatch — does not
// run. The run ends as the breach ends it, with no exception after it.
Item {
    id: root
    width: 100
    height: 100

    /// The tab the verb's write goes to.
    property QtObject tab: null
    /// What `inputThen` answered, once the beat ran.
    property var answered: undefined
    /// How often what follows the input ran.
    property int followed: 0

    StageRig {
        id: rig
    }
    /// A tab's watch as the contract talks to it (`repo_tab::write_watch`).
    Component {
        id: tabs
        QtObject {
            id: tab
            property string wanted: ""
            property bool went: false
            property bool broken: false
            function watchNextWrite(what) {
                tab.wanted = what
                return ""
            }
            function writeInputWent() {
                tab.went = true
            }
            function breakWriteContract(breach) {
                tab.broken = true
                tab.wanted = breach
            }
            function writeWanted() {
                return tab.wanted
            }
            function writeRunStage() {
                return tab.broken ? "broken" : tab.went ? "pressed" : "input"
            }
            function writeWatchStage() {
                return "armed"
            }
            function watchedWriteId() {
                return 0
            }
        }
    }
    Automation.PageStage {
        id: op
        name: "act"
        order: ["dispatched"]
        onTriggered: {
            root.answered = op.inputThen("dispatched", () => {
                op.witness("taken", Automation.WriteContract.press(root.tab, "push", () => {}))
            }, () => {
                root.followed = root.followed + 1
                op.witnessed("taken")
            })
            op.stop()
        }
    }

    TestCase {
        name: "StageDispatchBreach"
        when: windowShown

        function test_what_follows_an_input_whose_press_breaks_the_run_does_not_run() {
            failOnWarning(/no witness/)
            root.tab = tabs.createObject(root)
            op.start()
            tryVerify(() => rig.route.read)
            verify(Automation.Awaited.broken)
            compare(root.answered, false)
            compare(root.followed, 0, "nothing past the input")
            compare(Harness.said.filter(line => line.startsWith("write_contract ")).length, 1)
            compare(Stages.breaches(Harness.said).length, 0, "no stage breach follows it")
            compare(Harness.said.filter(line => line.startsWith("stage ") && line.indexOf(" to=dispatched ") >= 0)
                    .length, 0, "the input moved to no stage")
            verify(!Automation.Awaited.kept(op, "taken"), "nor kept the press's witness")
            root.tab.destroy()
        }
    }
}
