import QtQuick
import platitude
import platitude.ui
import "../qml/chips.js" as Chips

// Parts built in the background as a list builds its rows past its edge (`cacheBuffer`): a slice at a go, the window
// handing on to its frames in between. The slices here end where the build says (`SteppedBuilds`, a binding calling
// `builds.stop`), not where the machine's speed ends them, and the gap between two slices is the scene's to fill: Qt's
// queued calls run in it (`builds.settle`), or none do. Each case says what the part was in the gap — the state the
// build has to pass through for the case to mean anything — and what it came to.
Window {
    id: root
    width: 400
    height: 120
    visible: true

    /// What the test marks are filled with: not the window's own clear colour, so a pixel of it is a mark drawn.
    readonly property color ink: "red"
    /// The part a build stopped in, as its stop handed it over.
    property var partial: null
    property bool ran: false

    /// A build's stop: the part it is in is kept, and the build stops after this binding.
    function stopIn(part) {
        root.partial = part
        builds.stop()
        return 1
    }
    /// The first item under `item` the test holds true of, or null.
    function find(item, holds) {
        for (const child of item.children) {
            if (holds(child))
                return child
            const found = root.find(child, holds)
            if (found !== null)
                return found
        }
        return null
    }
    /// Every mark under `item`, drawn or not.
    function marksOf(item, found) {
        if (item.inked !== undefined && item.kind !== undefined)
            found.push(item)
        for (const child of item.children)
            root.marksOf(child, found)
        return found
    }

    /// `component` incubated in the background and built up to its stop; answers the incubator and the part.
    function builtToItsStop(component) {
        root.partial = null
        const incubator = component.incubateObject(stage, {}, Qt.Asynchronous)
        const left = builds.run()
        return { "incubator": incubator, "left": left, "part": root.partial }
    }
    /// A case's part taken out of the window at once: `destroy` waits for a turn of the event loop's own, which the
    /// next case's picture does not.
    function discard(part) {
        part.parent = null
        part.destroy()
    }
    function said(step, fields) {
        return step + "[" + Object.keys(fields).map(key => key + "=" + fields[key]).join(" ") + "]"
    }

    /// The mark's row with Qt's first ask run in the gap — on a canvas in its window with no size — or after the
    /// build, on the canvas sized: either way the mark is on screen once the row shows it.
    function markCase(name, askInTheGap) {
        const trace = []
        const built = root.builtToItsStop(lateRow)
        const row = built.part
        trace.push(root.said("gap", { "left": built.left, "loading": built.incubator.status === Component.Loading,
                                      "window": row.mark.Window.window !== null, "width": row.mark.width }))
        if (askInTheGap)
            builds.settle()
        const left = builds.run()
        builds.settle()
        trace.push(root.said("built", { "left": left, "ready": built.incubator.status === Component.Ready,
                                        "width": row.mark.width, "inked": row.mark.inked }))
        row.shown = true
        builds.settle()
        trace.push(root.said("shown", { "ink": builds.ink(8, 8), "inked": row.mark.inked }))
        hand.say(name, trace.join(" "))
        root.discard(row)
    }

    /// The graph's chip through the same build, Qt's ask run in the gap: its row gains a branch that is on a remote,
    /// and the cloud is drawn — read off the pixels against a chip built at once on the same records.
    function chipCase() {
        const trace = []
        const built = root.builtToItsStop(lateChip)
        const row = built.part
        const cloudOf = made => root.marksOf(made.chip, []).find(mark => mark.kind === "remote")
        const gapCloud = cloudOf(row)
        trace.push(root.said("gap", { "left": built.left, "cloud": gapCloud !== undefined,
                                      "width": gapCloud === undefined ? "-" : gapCloud.width }))
        builds.settle()
        const left = builds.run()
        builds.settle()
        const cloud = cloudOf(row)
        trace.push(root.said("built", { "left": left, "cell": cloud.width === cloud.wordCell && cloud.wordCell > 0 }))
        row.records = [Chips.chip("branch", "sample", { "hasRemote": true })]
        const atOnce = chipAtOnce.createObject(stage, { "records": row.records })
        builds.settle()
        row.chip.layOutNow()
        atOnce.chip.layOutNow()
        builds.settle()
        trace.push(root.said("gained", { "widths": row.chip.width === atOnce.chip.width,
                                         "apart": builds.apart(0, 0, 0, 40, 220, 28), "inked": cloud.inked }))
        hand.say("chip-ask-in-gap", trace.join(" "))
        root.discard(atOnce)
        root.discard(row)
    }

    /// A line of words and code names built the same way: in the gap its pieces are counted and not yet built, and
    /// once they are, each takes its width.
    function lineCase() {
        const trace = []
        const built = root.builtToItsStop(lateLine)
        const line = built.part.line
        const chipOf = word => root.find(line, item => item.word === word && item.cutAt !== undefined)
        trace.push(root.said("gap", { "left": built.left, "text": line.text !== "",
                                      "pieces": line.pieces.length, "origin": chipOf("origin") !== null }))
        const left = builds.run()
        builds.settle()
        const origin = chipOf("origin")
        trace.push(root.said("built", { "left": left, "origin": origin !== null && origin.width > 0,
                                        "cutting": line.cutting }))
        hand.say("line-pieces", trace.join(" "))
        root.discard(built.part)
    }

    function runAll() {
        root.ran = true
        try {
            root.markCase("mark-ask-in-gap", true)
            root.markCase("mark-ask-after-build", false)
            root.chipCase()
            root.lineCase()
        } catch (e) {
            hand.say("error", String(e) + " " + e.stack)
        } finally {
            Qt.quit()
        }
    }

    // A canvas is drawable once the window's scene graph stands, after its first frame.
    onFrameSwapped: {
        if (!root.ran)
            Qt.callLater(root.runAll)
    }

    SteppedBuilds {
        id: builds
    }
    PressHand {
        id: hand
    }
    // A window that never draws, or a case that never ends, ends the child, which then says no case, rather than
    // holding the parent's run.
    // waits(ceiling): names a run that hangs, far past any run's length; no case reads it
    Timer {
        interval: 120000
        running: true
        onTriggered: {
            hand.say("error", "the run never ended")
            Qt.quit()
        }
    }

    /// Where the background builds stand, at the window's corner.
    Item {
        id: stage
        width: root.width
        height: root.height
    }

    /// A row as a list builds one past its edge: the mark sized by a binding, its seat hidden, as a chip's cloud is on
    /// a row that carries no name. The stop is the row's first binding the builder runs, so the slice ends with the row
    /// in its window and its sizes not in.
    Component {
        id: lateRow
        Item {
            id: row
            property bool shown: false
            property real side: 16
            property int stop: root.stopIn(row)
            property alias mark: lateMark
            width: 32
            height: 28
            Item {
                visible: row.shown
                InkCanvas {
                    id: lateMark
                    width: row.side
                    height: row.side
                    onPaint: {
                        const ctx = getContext("2d")
                        ctx.fillStyle = root.ink
                        ctx.fillRect(0, 0, width, height)
                    }
                }
            }
        }
    }
    /// The same build around the graph's own chip, on a row with no name.
    Component {
        id: lateChip
        Item {
            id: row
            property var records: []
            property int stop: root.stopIn(row)
            property alias chip: chip
            width: 220
            height: 28
            RefChip {
                id: chip
                records: row.records
                maxWidth: 200
            }
        }
    }
    /// The chip built at once, in a row of the same size standing clear of the one above.
    Component {
        id: chipAtOnce
        Item {
            id: row
            property var records: []
            property alias chip: chip
            y: 40
            width: 220
            height: 28
            RefChip {
                id: chip
                records: row.records
                maxWidth: 200
            }
        }
    }
    Component {
        id: lateLine
        Item {
            id: wrapper
            property int stop: root.stopIn(wrapper)
            property alias line: line
            width: 600
            height: 30
            CodeLine {
                id: line
                width: 600
                height: 30
                text: "Deleted feature/login here and on origin"
                marks: [[8, "", undefined, 13], [34, "", undefined, 6]]
            }
        }
    }
}
