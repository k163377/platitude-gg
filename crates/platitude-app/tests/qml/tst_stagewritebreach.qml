import QtQuick
import QtTest
import platitude
import "stages.js" as Stages
import "../../src/auto" as Automation

// An input path that answers neither true nor false breaks the write contract (`WriteContract.went`): read as "not
// yet", its write would go in again on every beat. The tab's watch is told, the breach is said once, and the run ends
// as a stage's breach ends it (`Awaited.endBroken`) — nothing after it is a second failure, and nothing the press
// kept is said. The ceiling's line reads the tab as it stands: `-` before any arm, `gone` once that tab has closed.
Item {
    id: root
    width: 100
    height: 100

    /// The tab the run's write goes to, made in the test so it can close.
    property QtObject tab: null

    StageRig {
        id: rig
    }
    /// A tab's watch as the contract talks to it, saying what `repo_tab::write_watch` says: once broken, what the run
    /// called its press gives way to the breach's words (`WriteWatch::broke`).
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
        name: "write"
        order: ["pressed"]
        property int presses: 0
        // Kept before the press breaks, and the press answers nothing — went in, for the input — so only the breach
        // keeps the witness from being said.
        onTriggered: op.input("pressed", () => {
            op.witness("before", "kept")
            Automation.WriteContract.press(root.tab, "push", () => {
                op.presses = op.presses + 1
            })
        })
    }

    TestCase {
        name: "StageWriteBreach"
        when: windowShown

        function test_an_input_answering_neither_way_ends_the_run_once() {
            compare(Automation.WriteContract.line(), "-", "nothing armed yet")
            root.tab = tabs.createObject(root)
            op.start()
            tryVerify(() => rig.route.read)
            compare(op.presses, 1, "pressed once, not again on a later beat")
            verify(!root.tab.went, "the watch was not told the input went")
            verify(root.tab.wanted.startsWith("the input path answered undefined"), root.tab.wanted)
            compare(Harness.said.filter(line => line.startsWith("write_contract ")).length, 1)
            compare(Stages.breaches(Harness.said).length, 0, "no stage breach follows it")
            compare(Harness.said.filter(line => line.startsWith("witness ") && line.endsWith(" name=before")).length,
                    0, "nor the press's witness")
            verify(Automation.Awaited.broken)
            compare(Automation.WriteContract.line(),
                    "verb=stages press=" + root.tab.wanted + " run=broken watch=armed id=0")

            // A sampler still ticking past the end reads its terms as ever and says none of its waits; what is no
            // wait — a held record let go — is still said.
            verify(!Automation.Awaited.all("after_end", { "come": false }))
            verify(Automation.Awaited.all("after_end", { "come": true }))
            compare(Harness.said.filter(line => line.startsWith("after_end ")).length, 0)
            Automation.Awaited.note("fault_records released=1")
            compare(Harness.said[Harness.said.length - 1], "fault_records released=1")

            root.tab.destroy()
            tryVerify(() => Automation.WriteContract.line() === "gone")
        }
    }
}
