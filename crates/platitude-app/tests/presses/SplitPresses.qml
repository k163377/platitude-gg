import QtQuick
import QtQuick.Controls.Fusion
import platitude
import platitude.ui

// The split bar's double-click under presses sent to the window, each made at a time of the run's own, and a finger
// put down through the window system (`presses`, which says how and why not QML's `TestCase`): a real
// `SplitView` of `SplitHandleBar`s under the `SplitBarWatch` that hands a bar the time of the press that took it,
// wired as `RepoPage` wires them (the wiring itself is the `divider-double` verb's, in the app). Each case runs
// whole in one turn on a split of its own — the cases are dealt back to back, and a bar that heard the case before
// would pair its last press with this one's first — and says what the bar raised at each step and whether the bar
// ended where it began. A press is dealt as it is put in, and the split lays a drag out on demand (`ensurePolished`),
// as the frame after a move would.
Window {
    id: root
    width: 840
    height: 400
    visible: true

    /// The platform's double-click window and distance: the cases are made from them.
    readonly property int interval: Application.styleHints.mouseDoubleClickInterval
    readonly property int distance: Application.styleHints.mouseDoubleClickDistance
    /// Press to press, well inside the window.
    readonly property int near: 20
    /// Press to press, past the window by what QML's `TestCase` puts between two clicks past the offscreen platform's:
    /// press, release, half a second, press — 502 ms against 400.
    readonly property int far: interval + 102
    /// A move past the distance, and one inside it.
    readonly property int beyond: distance + 20
    readonly property int tremor: Math.max(1, Math.floor(distance / 2))
    /// Off the bar's middle by its width: off the bar, inside the double-click distance.
    readonly property int drift: Theme.splitterWidth
    /// Where the window system's 32-bit clock comes round to 0.
    readonly property real round: 4294967296
    /// Under the split, where a finger rests on nothing but the window.
    readonly property point rest: Qt.point(root.width / 2, root.height - 40)

    /// Steps: `press` / `release` at a time from the case's start, `drag` at a time by a width, `hold` for a span,
    /// `touch` / `lift` a finger at `rest` at a time, `off` a press at a time a width right of the bar's middle, which
    /// says whether the app's clock paired it with the press before as the hand's double-click (`pairs`) and has it
    /// close one on the parts that answer one (`closes`, `InputTimes.closesDouble`) — a row there would answer it. A
    /// case's presses are made `start` into the window system's clock where it says so, else far from every other
    /// case's, and go in through the window system's road where it says so (`system`).
    readonly property var cases: [
        { name: "one", steps: [["press", 0], ["release", 10]] },
        { name: "near", steps: root.twoAt(root.near) },
        { name: "far", steps: root.twoAt(root.far) },
        { name: "late", steps: [["press", 0], ["release", 10], ["hold", root.interval + 100],
                                ["press", root.near], ["release", root.near + 10]] },
        { name: "edge", steps: root.twoAt(root.interval) },
        { name: "past", steps: root.twoAt(root.interval + 1) },
        { name: "round-near", start: root.round - 10, steps: root.twoAt(root.near) },
        { name: "round-far", start: root.round - 5000, steps: root.twoAt(6000) },
        { name: "finger", steps: [["touch", -1000]].concat(root.twoAt(1000), [["lift", 2000]]) },
        { name: "finger-near", steps: [["touch", -1000]].concat(root.twoAt(root.near), [["lift", 2000]]) },
        { name: "drag-first", steps: [["press", 0], ["drag", 5, root.beyond], ["release", 10],
                                      ["press", root.near], ["release", root.near + 10]] },
        { name: "drag-second", steps: [["press", 0], ["release", 10],
                                       ["press", root.near], ["drag", root.near + 5, root.beyond],
                                       ["release", root.near + 10]] },
        { name: "tremor-first", steps: [["press", 0], ["drag", 5, root.tremor], ["release", 10],
                                        ["press", root.near], ["release", root.near + 10]] },
        { name: "tremor-second", steps: [["press", 0], ["release", 10],
                                         ["press", root.near], ["drag", root.near + 5, root.tremor],
                                         ["release", root.near + 10]] },
        { name: "off-after", system: true, steps: [["press", 0], ["release", 10], ["off", root.near, root.drift],
                                                   ["release", root.near + 10]] },
        { name: "off-twice", system: true, steps: [["off", 0, root.drift], ["release", 10],
                                                   ["off", root.near, root.drift], ["release", root.near + 10]] }
    ]

    /// The case's split, its bars as they announce themselves, and what the bar raised in the step under way.
    property Item split: null
    property var bars: []
    property var heard: []
    property bool ran: false

    /// The window shown, given the focus and its size — the two come in turns of their own, either first: the overlay
    /// that hears the presses fills the window's content, which has no size before it.
    readonly property bool shown: root.active && root.contentItem.width > 0 && root.contentItem.height > 0

    function twoAt(apart) {
        return [["press", 0], ["release", 10], ["press", apart], ["release", apart + 10]]
    }
    /// A press at `at`, made `when`: through the window system's road where the case says so (`system`), which Qt Gui
    /// reads as a hand's and pairs, else dealt to the window as it is put in.
    function press(c, at, when) {
        if (c.system)
            hand.systemPress(at.x, at.y, when, Qt.LeftButton, 0)
        else
            hand.press(at.x, at.y, when)
    }
    function bar() {
        return root.bars.find(b => b.visible)
    }
    function middle() {
        const b = root.bar()
        const p = b.mapToItem(null, b.width / 2, b.height / 2)
        return Qt.point(Math.round(p.x), Math.round(p.y))
    }
    /// One case, on a split of its own, its presses made from `start` on the window system's clock.
    function runCase(c, start) {
        root.bars = []
        root.split = splitMaker.createObject(root.contentItem)
        const split = root.split
        split.ensurePolished()
        const began = root.bar().x
        const stamp = after => (start + after) % root.round
        let at = root.middle()
        const said = []
        for (const step of c.steps) {
            root.heard = []
            const kind = step[0]
            if (kind === "press") {
                at = root.middle()
                root.press(c, at, stamp(step[1]))
            } else if (kind === "drag") {
                at = Qt.point(at.x + step[2], at.y)
                hand.moveTo(at.x, at.y, stamp(step[1]))
                split.ensurePolished()
            } else if (kind === "release") {
                if (c.system)
                    hand.systemRelease(at.x, at.y, stamp(step[1]), Qt.LeftButton, 0)
                else
                    hand.release(at.x, at.y, stamp(step[1]))
            } else if (kind === "off") {
                at = Qt.point(root.middle().x + step[2], root.middle().y)
                root.press(c, at, stamp(step[1]))
                const dealt = hand.stepped()
                if (dealt.partner !== undefined)
                    root.heard.push("pairs")
                if (dealt.closes !== undefined)
                    root.heard.push("closes")
            } else if (kind === "touch" || kind === "lift") {
                hand.touch(kind === "touch", root.rest.x, root.rest.y, stamp(step[1]))
            } else {
                hand.hold(step[1])
            }
            said.push(kind + "[" + root.heard.join(" ") + "]")
        }
        said.push(root.bar().x === began ? "still" : "moved")
        hand.say(c.name, said.join(" "))
        // Out of the next case's way at once: `destroy` takes it at a later turn.
        split.visible = false
        split.destroy()
    }
    function runAll() {
        root.ran = true
        try {
            root.cases.forEach((c, i) => root.runCase(c, c.start !== undefined ? c.start : 100000 * (i + 1)))
        } catch (e) {
            hand.say("error", String(e))
        } finally {
            Qt.quit()
        }
    }

    onShownChanged: {
        if (root.shown && !root.ran)
            root.runAll()
    }

    PressHand {
        id: hand
    }

    SplitBarWatch {
        id: watch
        refusalSource: null
        graphPane: Item {}
    }

    Component {
        id: splitMaker
        SplitView {
            width: root.width
            height: root.rest.y - 40
            orientation: Qt.Horizontal
            handle: SplitHandleBar {
                onHandChanged: (which, held) => {
                    if (root.bars.indexOf(which) < 0)
                        root.bars.push(which)
                    watch.holdSplitBar(which, held)
                    root.heard.push(held ? "held" : "let go")
                }
                onDoubled: which => root.heard.push("doubled")
            }
            Rectangle {
                SplitView.preferredWidth: 200
                SplitView.minimumWidth: 100
                color: "grey"
            }
            Rectangle {
                SplitView.fillWidth: true
                color: "black"
            }
        }
    }
}
