import QtQuick
import platitude

// How a scene goes from one step of its own to the next: each runs guarded, and waits for what the scene comes to hold
// on the signal that says so.
QtObject {
    id: steps

    /// What the scene says through.
    required property PressHand hand
    property bool threw: false

    /// Runs `step`, the scene's own: where it throws, the scene says so (`error`, which fails the run) and ends —
    /// unguarded, it would stop where it threw and say nothing until the parent gave up on its silence. No step is run
    /// after one that threw.
    function guarded(step) {
        if (steps.threw)
            return
        try {
            step()
        } catch (e) {
            steps.threw = true
            steps.hand.say("error", String(e) + " " + e.stack)
            Qt.quit()
        }
    }
    /// Runs `then` guarded once `test()` holds, read now and as `signal` of `target` rings. A reading on the signal
    /// stands in no step of the scene's, so it is guarded with it.
    function whenSo(target, signal, test, then) {
        if (test()) {
            steps.guarded(then)
            return
        }
        const heard = () => steps.guarded(() => {
            if (!test())
                return
            target[signal].disconnect(heard)
            then()
        })
        target[signal].connect(heard)
    }
    /// Runs `step` guarded, in a turn of its own, once the property `name` of `scene` holds.
    function stepOnce(scene, name, step) {
        steps.whenSo(scene, name + "Changed", () => scene[name], () => Qt.callLater(steps.guarded, step))
    }
}
