import QtQuick
import QtTest
import platitude
import "stages.js" as Stages
import "../../src/auto" as Automation

// What follows an input that went in (`StageTimer.inputThen`) runs once, in the same beat, at the stage the input moved
// to and with what its press kept; one whose press answered false waits for the beat after, which presses again.
Item {
    id: root
    width: 100
    height: 100

    /// Whether the press takes the input yet.
    property bool ready: false
    property int presses: 0
    /// Whether each run of the follow-up stood at the stage the input moved to, and the press's witness it read.
    property var followed: []
    property var taken: undefined

    StageRig {
        id: rig
    }
    Automation.PageStage {
        id: op
        name: "act"
        order: ["dispatched"]
        onTriggered: {
            if (op.at("start")) {
                op.inputThen("dispatched", () => {
                    root.presses = root.presses + 1
                    if (!root.ready)
                        return false
                    op.witness("taken", true)
                }, () => {
                    root.followed = root.followed.concat([op.at("dispatched")])
                    root.taken = op.witnessed("taken")
                })
                return
            }
            op.complete({ "name": "input_then_ready", "when": () => ({}), "report": () => "input_then" })
        }
    }

    TestCase {
        name: "StageInputThen"
        when: windowShown

        function test_what_follows_an_input_runs_once_it_went_in() {
            failOnWarning(/no witness/)
            op.start()
            tryVerify(() => root.presses >= 2)
            compare(root.followed, [], "not while the press answers false")
            root.ready = true
            tryVerify(() => rig.route.read)
            compare(root.followed, [true], "once, at the stage the input moved to")
            compare(root.taken, true)
            compare(Stages.breaches(Harness.said), [])
        }
    }
}
