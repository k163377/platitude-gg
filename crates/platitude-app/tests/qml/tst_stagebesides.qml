import QtQuick
import QtTest
import "../../src/auto" as Automation

// What an operation about to complete the run finds the page has left going (`Awaited.besides`, which the verb's
// dispatch asks — `AutoActDriver.dispatchFinished`): the page's other operations while their generations run, and not
// the asking one, one that has ended, or the window's, whose act completes a run of its own.
Item {
    id: root
    width: 100
    height: 100

    Automation.PageStage {
        id: dispatch
        name: "act"
    }
    Automation.PageStage {
        id: sampler
        name: "row_menu"
    }
    Automation.WindowStage {
        id: act
        name: "band"
    }

    TestCase {
        name: "StageBesides"
        when: windowShown

        function test_the_pages_other_operations_are_named_while_they_run() {
            compare(Automation.Awaited.besides(dispatch), [], "nothing was started")
            dispatch.start()
            act.start()
            compare(Automation.Awaited.besides(dispatch), [], "neither itself nor the window's")
            sampler.start()
            compare(Automation.Awaited.besides(dispatch), ["page/row_menu"])
            sampler.stop()
            compare(Automation.Awaited.besides(dispatch), [], "one that has ended is no longer waited for")
            dispatch.stop()
            act.stop()
        }
    }
}
