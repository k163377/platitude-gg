import QtQuick
import platitude
import platitude.ui

// A confirmed control's drop told (`HoldDriver.spoilTold`) on an animation clock the run steps by hand
// (`SteppedClock`): QML's `Timer` runs on the animation timer, so a telling's time is up when the run has stepped
// past it, never sooner and never later for a busy machine. No window: a shown window's render loop would drive the
// animation timer itself. Presses go in at the driver's own entry (`begin`), as no hand makes them.
QtObject {
    id: root

    /// How long a drop is told.
    readonly property int told: Metrics.tipReadMs

    property SteppedClock clock: SteppedClock {}
    property PressHand hand: PressHand {}
    property HoldDriver drive: HoldDriver {
        holdPresses: Metrics.holdPressesWarned
        premise: "here"
    }

    /// One press, down and up.
    function click() {
        root.drive.begin()
        root.drive.letUp()
    }
    /// A press, then its target swapped under the hand: the press is dropped and told.
    function dropOn(premise) {
        root.click()
        root.drive.premise = premise
    }
    function toldNow(step) {
        return step + "[" + root.drive.spoiled + "]"
    }

    /// One drop, told for its whole time and no longer.
    function oneDrop() {
        const said = []
        root.dropOn("there")
        said.push(root.toldNow("drop"))
        root.clock.step(root.told - 16)
        said.push(root.toldNow("before"))
        root.clock.step(16)
        said.push(root.toldNow("at"))
        root.hand.say("one-drop", said.join(" "))
    }
    /// A second drop half way through the first's telling: told for its own whole time, the first's past.
    function secondDrop() {
        const said = []
        root.dropOn("here")
        said.push(root.toldNow("drop"))
        root.clock.step(root.told / 2)
        root.dropOn("there")
        said.push(root.toldNow("again"))
        root.clock.step(root.told / 2)
        said.push(root.toldNow("first"))
        root.clock.step(root.told / 2 - 16)
        said.push(root.toldNow("before"))
        root.clock.step(16)
        said.push(root.toldNow("second"))
        root.hand.say("second-drop", said.join(" "))
    }

    Component.onCompleted: {
        root.clock.take()
        try {
            root.oneDrop()
            root.secondDrop()
        } catch (e) {
            root.hand.say("error", String(e))
        } finally {
            Qt.quit()
        }
    }
}
