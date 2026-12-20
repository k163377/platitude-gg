import QtQuick
import QtQuick.Controls.Fusion
import platitude
import platitude.ui

// Presses on the app's confirmed controls (`HoldDriver`), each made at a time of the run's own (`presses`, which says
// how and why not QML's `TestCase`): a toolbar button (`ActionButton`), a stopped operation's row (`OpExitRow`), a
// question's pill (`AskBar`) and a menu row (`AppMenuItem`), pressed by the mouse, a finger and the keys that stand in
// for a press — a key sent to the window, which deals it to the item holding the focus, a held key's repeats
// included. The inputs of a case are dealt in one turn, however far apart they were made — a frozen window deals them
// so — unless the case holds the window still (`hold`) or lets the idle timer give the count up first (`lapse`).
//
// Each case runs on a control of its own, aimed at a target named after the case, with the mouse resting off every
// control (a cursor resting on one would keep the hover a finger's lift ends), standing still before the case's
// first input (`settle`), and says apart what the driver did and what the control did, each heard on its own signal:
// the driver's answers and what the driver stood aimed at as each came (`finished`), its floors passed (`landed`),
// the control's own answers — what its owner runs — and what the control stood aimed at as each came (`acted`: its own
// `premise`), the control's other word of the completion (`told`: the button's `landed`, the menu's note of the row
// pressed through), a plain control's own click (`clicked`), the count each press of the hand's found (`seen`), the
// count it ended on, and whether anything was left down (`down`: the driver's hand or the control's own).
Window {
    id: root
    width: 640
    height: 480
    visible: true

    /// The time a count lapses after its last press.
    readonly property int reset: Metrics.holdResetMs
    /// Off every control: where the pointer rests between cases and goes when it leaves one.
    readonly property point away: Qt.point(root.width - 20, root.height - 20)

    /// `part` the control, `presses` its count (0: a plain control), `by` the hand pressing it where a step names
    /// none — "mouse" (sent to the window: no double-click event follows), "system" (the mouse through Qt Gui's road,
    /// which sends its double-click event after a second press), "touch", or a key: "space" ("key"), "enter",
    /// "return", "a". Steps:
    /// - `["at", ms, by]`: a press made `ms` into the case, let go 10 ms later; `ms` "none" for one with no time
    /// - `["down", ms, key]` / `["up", ms, key]`: a key held down, let go; `["repeat", ms, key]`: the held key
    ///   repeating; `["repeatUp", ms, key]`: the release some platforms send ahead of each repeat
    /// - `["aim", label]`: the control aimed elsewhere; `["presses", n]`: its count changed
    /// - `["blur"]`: the focus taken elsewhere; `["focus"]`: given to the control
    /// - `["leave", ms]`: the pointer carried off the control; `["off", ms]`: the mouse pressed on the control, carried
    ///   off it held and let go there; `["slide", ms]`: the same of a finger; `["back", ms]`: the case's hand
    ///   pressed on the control, carried off it held, back on and let go there; `["elsewhere", ms, by]`: a press off
    ///   every control, where the pointer leaves for
    /// - `["fdown", ms]`: a finger put down on the control; `["fmove", ms, spot]`: carried to `spot` of its way
    ///   (`way`); `["fup", ms, spot]`: lifted there; `["sample"]`: the count found now, among the presses' (`seen`)
    /// - `["mdown", ms]`, `["mmove", ms, spot]`, `["mup", ms, spot]`: the same of the mouse, held down
    /// - `["held"]`: whether the driver has a hand or a key down now (`<name>/held`)
    /// - `["relay"]`: the control laid out anew, a whole height of its own further down, under whatever is down on it
    /// - `["run"]`: automation runs the control out (`completeHold`)
    /// - `["hold", ms]`: the window held still; `["lapse"]`: turns run until the idle timer has given the count up;
    ///   `["frame"]`: turns run until a frame is drawn (`frameThen`)
    ///
    /// A case may say `focused`: the control is given the focus before its first input and never again — a key goes
    /// where the focus stands —, and says whether it held it as each key went down (`<name>/focus`). One that names an
    /// `edge` spot says whether Qt Quick reads that spot on the control (`contains`), and whether the control's edges
    /// are whole pixels, which a hand's spot lands on (`<name>/edge`).
    readonly property var cases: root.timedCases.concat(root.deviceCases, root.repeatCases, root.targetCases,
                                                        root.pathCases, root.keyCases, root.edgeCases,
                                                        root.overlapCases, root.plainKeyCases, root.strayKeyCases,
                                                        root.stillCases)

    /// One device's presses against the reset.
    readonly property var timedCases: [
        { name: "button-mouse-2-inside", part: "button", presses: 2, by: "mouse",
          steps: [["at", 0], ["at", root.reset - 1]] },
        { name: "button-mouse-2-edge", part: "button", presses: 2, by: "mouse",
          steps: [["at", 0], ["at", root.reset]] },
        { name: "button-mouse-2-past", part: "button", presses: 2, by: "mouse",
          steps: [["at", 0], ["at", root.reset + 1]] },
        { name: "button-mouse-3-inside", part: "button", presses: 3, by: "mouse",
          steps: [["at", 0], ["at", 10], ["at", root.reset + 9]] },
        { name: "button-mouse-3-renewed", part: "button", presses: 3, by: "mouse",
          steps: [["at", 0], ["at", root.reset - 1], ["at", 2 * root.reset - 2]] },
        { name: "button-mouse-3-edge", part: "button", presses: 3, by: "mouse",
          steps: [["at", 0], ["at", 10], ["at", root.reset + 10]] },
        { name: "button-mouse-3-past", part: "button", presses: 3, by: "mouse",
          steps: [["at", 0], ["at", 10], ["at", root.reset + 11]] },
        { name: "button-mouse-3-past-first", part: "button", presses: 3, by: "mouse",
          steps: [["at", 0], ["at", root.reset], ["at", root.reset + 10]] },
        { name: "button-mouse-2-late", part: "button", presses: 2, by: "mouse",
          steps: [["at", 0], ["hold", root.reset + 100], ["at", 100]] },
        { name: "button-mouse-2-lapsed", part: "button", presses: 2, by: "mouse",
          steps: [["at", 0], ["lapse"], ["at", 100]] },
        { name: "button-key-2-inside", part: "button", presses: 2, by: "key",
          steps: [["at", 0], ["at", root.reset - 1]] },
        { name: "button-key-2-edge", part: "button", presses: 2, by: "key",
          steps: [["at", 0], ["at", root.reset]] },
        { name: "button-key-2-past", part: "button", presses: 2, by: "key",
          steps: [["at", 0], ["at", root.reset + 1]] },
        { name: "button-key-3-renewed", part: "button", presses: 3, by: "key",
          steps: [["at", 0], ["at", root.reset - 1], ["at", 2 * root.reset - 2]] },
        { name: "button-key-3-past", part: "button", presses: 3, by: "key",
          steps: [["at", 0], ["at", 10], ["at", root.reset + 11]] },
        { name: "button-key-2-lapsed", part: "button", presses: 2, by: "key",
          steps: [["at", 0], ["lapse"], ["at", 100]] },
        { name: "button-touch-2-inside", part: "button", presses: 2, by: "touch",
          steps: [["at", 0], ["at", root.reset - 1]] },
        { name: "button-touch-2-past", part: "button", presses: 2, by: "touch",
          steps: [["at", 0], ["at", root.reset + 1]] },
        { name: "exit-mouse-2-inside", part: "exit", presses: 2, by: "mouse",
          steps: [["at", 0], ["at", root.reset - 1]] },
        { name: "exit-mouse-2-past", part: "exit", presses: 2, by: "mouse",
          steps: [["at", 0], ["at", root.reset + 1]] },
        { name: "exit-key-2-past", part: "exit", presses: 2, by: "key",
          steps: [["at", 0], ["at", root.reset + 1]] },
        { name: "exit-touch-2-inside", part: "exit", presses: 2, by: "touch",
          steps: [["at", 0], ["at", root.reset - 1]] },
        { name: "exit-touch-2-past", part: "exit", presses: 2, by: "touch",
          steps: [["at", 0], ["at", root.reset + 1]] },
        { name: "ask-mouse-3-inside", part: "ask", presses: 3, by: "mouse",
          steps: [["at", 0], ["at", 10], ["at", root.reset + 9]] },
        { name: "ask-mouse-3-past", part: "ask", presses: 3, by: "mouse",
          steps: [["at", 0], ["at", 10], ["at", root.reset + 11]] },
        { name: "ask-key-3-past", part: "ask", presses: 3, by: "key",
          steps: [["at", 0], ["at", 10], ["at", root.reset + 11]] },
        { name: "ask-touch-3-inside", part: "ask", presses: 3, by: "touch",
          steps: [["at", 0], ["at", 10], ["at", root.reset + 9]] },
        { name: "ask-touch-3-past", part: "ask", presses: 3, by: "touch",
          steps: [["at", 0], ["at", 10], ["at", root.reset + 11]] },
        { name: "menu-mouse-2-inside", part: "menu", presses: 2, by: "mouse",
          steps: [["at", 0], ["at", root.reset - 1]] },
        { name: "menu-mouse-2-past", part: "menu", presses: 2, by: "mouse",
          steps: [["at", 0], ["at", root.reset + 1]] },
        { name: "menu-touch-2-inside", part: "menu", presses: 2, by: "touch",
          steps: [["at", 0], ["at", root.reset - 1]] },
        { name: "menu-key-2-past", part: "menu", presses: 2, by: "key",
          steps: [["at", 0], ["at", root.reset + 1]] }
    ]

    /// Presses of different devices, one clock between them; presses with no time; a run with no hand.
    readonly property var deviceCases: {
        const made = []
        const pairs = [["mouse", "key"], ["key", "mouse"], ["mouse", "touch"], ["touch", "mouse"], ["key", "touch"],
                       ["touch", "key"]]
        for (const pair of pairs) {
            for (const edge of [["inside", root.reset - 1], ["edge", root.reset], ["past", root.reset + 1]])
                made.push({ name: "button-" + pair[0] + "-" + pair[1] + "-" + edge[0], part: "button", presses: 2,
                            by: pair[0], steps: [["at", 0], ["at", edge[1], pair[1]]] })
        }
        return made.concat([
            { name: "button-mix-3-inside", part: "button", presses: 3, by: "mouse",
              steps: [["at", 0], ["at", 10, "key"], ["at", root.reset + 9, "touch"]] },
            { name: "button-mix-3-past", part: "button", presses: 3, by: "mouse",
              steps: [["at", 0], ["at", 10, "key"], ["at", root.reset + 11, "touch"]] },
            { name: "button-mix-3-between", part: "button", presses: 3, by: "key",
              steps: [["at", 0], ["at", 10, "mouse"], ["at", 20]] },
            { name: "button-mix-3-turned", part: "button", presses: 3, by: "mouse",
              steps: [["at", 0], ["at", 500], ["at", 500 + root.reset + 1500, "key"]] },
            { name: "exit-key-mouse-inside", part: "exit", presses: 2, by: "key",
              steps: [["at", 0], ["at", root.reset - 1, "mouse"]] },
            { name: "exit-mouse-key-past", part: "exit", presses: 2, by: "mouse",
              steps: [["at", 0], ["at", root.reset + 1, "key"]] },
            { name: "exit-touch-mouse-inside", part: "exit", presses: 2, by: "touch",
              steps: [["at", 0], ["at", root.reset - 1, "mouse"]] },
            { name: "ask-mouse-key-past", part: "ask", presses: 3, by: "mouse",
              steps: [["at", 0], ["at", 10], ["at", root.reset + 11, "key"]] },
            { name: "ask-touch-key-past", part: "ask", presses: 3, by: "touch",
              steps: [["at", 0], ["at", 10], ["at", root.reset + 11, "key"]] },
            { name: "menu-touch-key-past", part: "menu", presses: 2, by: "touch",
              steps: [["at", 0], ["at", root.reset + 1, "key"]] },
            { name: "menu-mouse-key-inside", part: "menu", presses: 2, by: "mouse",
              steps: [["at", 0], ["at", root.reset - 1, "key"]] },
            { name: "menu-key-mouse-past", part: "menu", presses: 2, by: "key",
              steps: [["at", 0], ["at", root.reset + 1, "mouse"]] },
            { name: "button-mouse-none", part: "button", presses: 2, by: "mouse",
              steps: [["at", 0], ["at", "none"]] },
            { name: "button-none-mouse", part: "button", presses: 2, by: "mouse",
              steps: [["at", "none"], ["at", 10]] },
            { name: "button-none-none", part: "button", presses: 2, by: "mouse",
              steps: [["at", "none"], ["at", "none"]] },
            { name: "button-key-none", part: "button", presses: 2, by: "key",
              steps: [["at", 0], ["at", "none"]] },
            { name: "button-touch-none", part: "button", presses: 2, by: "touch",
              steps: [["at", 0], ["at", "none"]] },
            { name: "button-mouse-lapsed-key", part: "button", presses: 2, by: "mouse",
              steps: [["at", 0], ["lapse"], ["at", 100, "key"]] },
            { name: "button-key-lapsed-touch", part: "button", presses: 2, by: "key",
              steps: [["at", 0], ["lapse"], ["at", 100, "touch"]] },
            { name: "button-run", part: "button", presses: 2, steps: [["run"]] },
            { name: "button-mouse-run", part: "button", presses: 3, by: "mouse", steps: [["at", 0], ["run"]] },
            { name: "exit-run", part: "exit", presses: 2, steps: [["run"]] },
            { name: "ask-run", part: "ask", presses: 3, steps: [["run"]] },
            { name: "menu-key-run", part: "menu", presses: 2, by: "key", steps: [["at", 0], ["run"]] }
        ])
    }

    /// A key held down on each control: its repeats press nothing, a fresh press after its release does.
    readonly property var repeatCases: {
        const made = []
        const held = key => [["down", 0, key], ["repeat", 500, key], ["repeat", 530, key], ["up", 600, key]]
        const heldUp = key => [["down", 0, key], ["repeatUp", 499, key], ["repeat", 500, key], ["repeatUp", 529, key],
                               ["repeat", 530, key], ["up", 600, key]]
        const fresh = key => [["down", 0, key], ["up", 10, key], ["down", 100, key], ["repeatUp", 599, key],
                              ["repeat", 600, key], ["repeat", 630, key], ["up", 700, key]]
        for (const part of ["button", "exit", "ask", "menu"]) {
            for (const key of ["space", "enter", "return"]) {
                const name = part + "-" + key
                made.push({ name: name + "-held-2", part: part, presses: 2, steps: held(key) },
                          { name: name + "-held-up-2", part: part, presses: 2, steps: heldUp(key) },
                          { name: name + "-held-up-3", part: part, presses: 3, steps: heldUp(key) },
                          { name: name + "-fresh-2", part: part, presses: 2, steps: fresh(key) })
            }
        }
        return made.concat([
            { name: "button-plain-space-held", part: "button", presses: 0, steps: held("space") },
            { name: "button-plain-space-held-up", part: "button", presses: 0, steps: heldUp("space") },
            { name: "exit-plain-space-held", part: "exit", presses: 0, steps: held("space") },
            { name: "ask-plain-space-held", part: "ask", presses: 0, steps: held("space") },
            { name: "ask-plain-space-held-up", part: "ask", presses: 0, steps: heldUp("space") },
            { name: "button-a-held", part: "button", presses: 2, steps: heldUp("a").concat([["down", 700, "a"],
                                                                                           ["up", 710, "a"]]) }
        ])
    }

    /// The control aimed elsewhere or its count changed part way, a press after the last, the presses called off.
    readonly property var targetCases: {
        const made = []
        for (const part of ["button", "exit", "ask", "menu"]) {
            const presses = part === "ask" ? 3 : 2
            const through = presses === 3 ? [["at", 10], ["at", 20], ["at", 30]] : [["at", 10], ["at", 20]]
            made.push({ name: part + "-aimed-part-way", part: part, presses: presses, by: "mouse",
                        steps: [["at", 0], ["aim", "B"]].concat(through) },
                      { name: part + "-aimed-after-lapse", part: part, presses: presses, by: "mouse",
                        steps: [["at", 0], ["lapse"], ["aim", "B"]].concat(through) },
                      { name: part + "-press-after-last", part: part, presses: presses, by: "mouse",
                        steps: [["at", 0]].concat(through) },
                      { name: part + "-focus-lost", part: part, presses: presses, by: "key",
                        steps: [["at", 0], ["blur"], ["at", 10]] },
                      { name: part + "-pointer-left", part: part, presses: presses, by: "mouse",
                        steps: [["at", 0], ["leave", 5], ["at", 10]] },
                      { name: part + "-pressed-off", part: part, presses: presses, by: "mouse",
                        steps: [["off", 0], ["at", 20]] },
                      { name: part + "-finger-left", part: part, presses: presses, by: "touch",
                        steps: [["slide", 0], ["at", 20]] },
                      { name: part + "-dragged-back", part: part, presses: presses, by: "mouse",
                        steps: [["back", 0], ["at", 20]] },
                      { name: part + "-system-dragged-back", part: part, presses: presses, by: "system",
                        steps: [["back", 0], ["at", 20]] },
                      { name: part + "-finger-dragged-back", part: part, presses: presses, by: "touch",
                        steps: [["back", 0], ["at", 20]] },
                      { name: part + "-system-3-quick", part: part, presses: 3, by: "system",
                        steps: [["at", 0], ["at", 10]] },
                      { name: part + "-system-3-through", part: part, presses: 3, by: "system",
                        steps: [["at", 0], ["at", 10], ["at", 20]] })
            // A press off the menu closes it.
            if (part !== "menu")
                made.push({ name: part + "-finger-elsewhere", part: part, presses: presses, by: "touch",
                            steps: [["at", 0], ["elsewhere", 10], ["at", 20]] },
                          { name: part + "-key-click-key", part: part, presses: presses, by: "key",
                            steps: [["at", 0], ["elsewhere", 10, "mouse"], ["at", 20]] })
        }
        return made.concat([
            { name: "button-count-changed", part: "button", presses: 3, by: "mouse",
              steps: [["at", 0], ["presses", 2], ["at", 10], ["at", 20]] }
        ])
    }

    /// A finger carried on a way of its own before it lifts — off the control and lifted there (`off`), off and back
    /// onto it (`off-back`), about inside it (`inside`) — and the next tap 230 ms in, its moves dealt as the app's
    /// are: merged with the lift in the turn it comes in (`turn`), or the move off dealt alone at a frame drawn before
    /// the rest (`frame`). The count found right after the move off says which was taken — still standing where Qt
    /// Quick held the move, given up where the frame dealt it —, and nothing else may differ.
    readonly property var pathCases: {
        const made = []
        for (const part of ["button", "exit", "ask", "menu"]) {
            const presses = part === "ask" ? 3 : 2
            const rest = presses === 3 ? [["at", 230], ["at", 240]] : [["at", 230]]
            for (const drawn of ["turn", "frame"]) {
                const frame = drawn === "frame" ? [["frame"]] : []
                const off = [["fdown", 0], ["fmove", 70, "off"]].concat(frame, [["sample"]])
                made.push({ name: part + "-finger-off-" + drawn, part: part, presses: presses, by: "touch",
                            steps: off.concat([["fup", 80, "off"], ["at", 230]]) },
                          { name: part + "-finger-off-back-" + drawn, part: part, presses: presses, by: "touch",
                            steps: off.concat([["fmove", 135, "middle"], ["fup", 145, "middle"], ["at", 230]]) },
                          { name: part + "-finger-inside-" + drawn, part: part, presses: presses, by: "touch",
                            steps: [["fdown", 0], ["fmove", 70, "inside"]].concat(frame, [["fup", 80, "inside"]],
                                                                                 rest) })
            }
        }
        return made
    }

    /// A finger carried to a spot on an edge of the control or about one and lifted there (`stay`), or brought back to
    /// where it went down and lifted there (`back`), then a tap 230 ms in — its moves merged with its lift in the turn
    /// they come in (`turn`), or the move to the spot dealt alone at a frame drawn before the rest (`frame`). The
    /// spots: each edge's own line (`on`), a pixel inside it (`in`) and one outside it (`out`), and the four corners.
    /// The control's left and top edges are on it and its right and bottom edges off it, as Qt Quick reads a point of
    /// a part (`QQuickItem::contains`, which each case asks of the control at its spot).
    readonly property var edgeCases: {
        const made = []
        const spots = ["left-on", "left-in", "left-out", "top-on", "top-in", "top-out", "right-on", "right-in",
                       "right-out", "bottom-on", "bottom-in", "bottom-out", "top-left", "top-right", "bottom-left",
                       "bottom-right"]
        for (const part of ["button", "exit", "ask", "menu"]) {
            const presses = part === "ask" ? 3 : 2
            for (const spot of spots) {
                for (const path of ["stay", "back"]) {
                    const end = path === "stay" ? [["fup", 145, spot]]
                                                : [["fmove", 135, "middle"], ["fup", 145, "middle"]]
                    for (const drawn of ["turn", "frame"]) {
                        const frame = drawn === "frame" ? [["frame"]] : []
                        made.push({ name: part + "-edge-" + spot + "-" + path + "-" + drawn, part: part,
                                    presses: presses, by: "touch", edge: spot,
                                    steps: [["fdown", 0], ["fmove", 70, spot]].concat(frame, end, [["at", 230]]) })
                    }
                }
            }
        }
        return made
    }

    /// A key and a pointer down on the control at once, the focus given to it before the case's first input: a finger
    /// down on it as the key goes down and up — kept still (`still`), carried off it and left there (`off`), carried
    /// off and back (`back`) — and lifted after; the key once the finger is up, after it was carried off and back
    /// (`lifted`) or kept still (`tapped`); the mouse held down on it, kept still or carried off and back
    /// (`mouse-still`, `mouse-back`); the key held down as the mouse or a finger presses (`key-mouse`,
    /// `key-finger`). Each move off dealt with the key's press (`turn`) or alone at a frame drawn before it
    /// (`frame`). A pointer let go after the key completed a count, or once the key is up, is let go after a later
    /// press; one let go with the key still down leaves the key's down (`old-release`, `held`).
    readonly property var overlapCases: {
        const made = []
        const key = [["down", 230, "space"], ["up", 240, "space"]]
        for (const part of ["button", "exit", "ask", "menu"]) {
            const presses = part === "ask" ? 3 : 2
            const add = (name, steps) => made.push({ name: part + "-overlap-" + name, part: part, presses: presses,
                                                    by: "touch", focused: true, steps: steps })
            add("still", [["fdown", 0]].concat(key, [["fup", 300, "middle"]]))
            add("tapped", [["fdown", 0], ["fup", 145, "middle"]].concat(key))
            add("mouse-still", [["mdown", 0]].concat(key, [["mup", 300, "middle"]]))
            add("key-mouse", [["down", 0, "space"], ["at", 100, "mouse"], ["up", 200, "space"]])
            add("key-finger", [["down", 0, "space"], ["at", 100, "touch"], ["up", 200, "space"]])
            // A pointer's count, the focus leaving with the key still down on it.
            add("mouse-key-blur", [["mdown", 0], ["down", 50, "space"], ["blur"], ["mup", 60, "middle"], ["held"]])
            for (const drawn of ["turn", "frame"]) {
                const frame = drawn === "frame" ? [["frame"]] : []
                add("off-" + drawn, [["fdown", 0], ["fmove", 70, "off"]].concat(frame, key, [["fup", 300, "off"]]))
                add("back-" + drawn, [["fdown", 0], ["fmove", 70, "off"]].concat(frame, [["fmove", 135, "middle"]], key,
                                                                                  [["fup", 300, "middle"]]))
                add("lifted-" + drawn, [["fdown", 0], ["fmove", 70, "off"]].concat(frame, [["fmove", 135, "middle"],
                                                                                    ["fup", 145, "middle"]], key))
                add("mouse-back-" + drawn, [["mdown", 0], ["mmove", 70, "off"]].concat(
                        frame, [["mmove", 135, "middle"]], key, [["mup", 300, "middle"]]))
            }
        }
        const three = (name, steps) => made.push({ name: "button-3-overlap-" + name, part: "button", presses: 3,
                                                   by: "touch", focused: true, steps: steps })
        three("still", [["fdown", 0]].concat(key, [["fup", 300, "middle"], ["at", 400]]))
        for (const drawn of ["turn", "frame"]) {
            const frame = drawn === "frame" ? [["frame"]] : []
            three("back-" + drawn, [["fdown", 0], ["fmove", 70, "off"]].concat(frame, [["fmove", 135, "middle"]], key,
                                                                                [["fup", 300, "middle"], ["at", 400]]))
        }
        three("old-release", [["fdown", 0], ["down", 100, "space"], ["fup", 150, "middle"], ["held"],
                              ["up", 200, "space"], ["held"]])
        return made
    }

    /// A key held down on a plain button or a plain question's pill, let go where no signal of the button's own says so
    /// alone: another key pressed and let go meanwhile (`other`), the focus moved off by the keys (`tab`), the mouse
    /// pressed first and let go first (`mouse`, the button's alone: a pill answers the mouse too, and its question goes
    /// with that answer) — then the control counted, and clicked once.
    readonly property var plainKeyCases: {
        const ways = {
            "other": [["down", 0, "space"], ["down", 50, "a"], ["up", 60, "a"], ["up", 100, "space"]],
            "tab": [["down", 0, "space"], ["down", 50, "tab"], ["up", 60, "tab"], ["up", 100, "space"]],
            "mouse": [["mdown", 0], ["down", 50, "space"], ["mup", 60, "middle"], ["up", 100, "space"]]
        }
        const made = (part, way) => ({
            name: part + "-plain-key-" + way, part: part, presses: 0, focused: true,
            steps: ways[way].concat([["held"], ["presses", 2], ["at", 200, "mouse"]])
        })
        return Object.keys(ways).map(way => made("button", way)).concat(["other", "tab"].map(way => made("ask", way)))
    }

    /// A key that went down with the focus elsewhere, let go on a plain control the focus was given to meanwhile, then
    /// a press of the control's own.
    readonly property var strayKeyCases: ["button", "exit", "ask"].map(part => ({
        name: part + "-stray-key", part: part, presses: 0, focused: true,
        steps: [["blur"], ["down", 0, "space"], ["focus"], ["up", 100, "space"], ["held"], ["at", 200, "space"]]
    }))

    /// A control standing still, a finger nudged a pixel on it and back before it lifts (`nudge`), and one laid out
    /// anew a whole height further down under the finger, which is then nudged and brought back where it went down
    /// (`relaid`) — each move dealt with the lift (`turn`) or alone at a frame drawn before the next (`frame`), the
    /// rest of the count tapped on where the control stands then. The hand never went off where the control stood as
    /// it pressed it: neither leaves it.
    readonly property var stillCases: {
        const made = []
        for (const part of ["button", "exit", "ask", "menu"]) {
            const presses = part === "ask" ? 3 : 2
            const rest = presses === 3 ? [["at", 230], ["at", 390]] : [["at", 230]]
            for (const drawn of ["turn", "frame"]) {
                const frame = drawn === "frame" ? [["frame"]] : []
                const nudge = [["fmove", 70, "nudge"]].concat(frame, [["fmove", 135, "middle"], ["fup", 145, "middle"]])
                made.push({ name: part + "-finger-nudge-" + drawn, part: part, presses: presses, by: "touch",
                            steps: [["fdown", 0]].concat(nudge, rest) },
                          { name: part + "-finger-relaid-" + drawn, part: part, presses: presses, by: "touch",
                            steps: [["fdown", 0], ["relay"]].concat(frame, nudge, rest) })
            }
        }
        return made
    }

    /// Keys pressed between two presses of a count, the focus staying on the control: no press elsewhere, the count
    /// stands — a modifier alone (Shift, Ctrl, Alt, Meta), a key the control does not take, a shortcut the window acts
    /// on (`shortcut`) —, unless the key moves the focus (Tab), which gives a keyboard count up and leaves a pointer's.
    readonly property var keyCases: {
        const made = []
        for (const between of ["shift", "control", "alt", "meta", "a", "shortcut", "tab"]) {
            for (const by of ["mouse", "key", "touch"])
                made.push({ name: "button-" + by + "-" + between + "-" + by, part: "button", presses: 2, by: by,
                            steps: [["at", 0], ["down", 100, between], ["up", 150, between], ["at", 220]] })
        }
        return made
    }

    /// The case under way: its index, its control (`part` — the control, its driver, where a hand presses it), its
    /// steps still to go, when its presses are made from, and what the driver and the control did.
    property int at: -1
    property var part: null
    property var left: []
    property real start: 0
    property var finishedAt: []
    property int landed: 0
    property var actedAt: []
    property int told: 0
    property int clicked: 0
    property var seen: []
    property bool ran: false
    /// How often the window's shortcut ran in the case, and where the focus stood once its last key was up.
    property int shortcutRan: 0
    property string focusAfterKey: "-"
    /// Whether the driver had a hand or a key down at each `held` step, and whether the control held the focus as
    /// each key went down.
    property var heldAt: []
    property var focusAtKeys: []

    /// The window shown, given the focus and its size — the two come in turns of their own, either first.
    readonly property bool shown: root.active && root.contentItem.width > 0 && root.contentItem.height > 0

    /// Runs `then` once `test()` holds, read now and as `signal` of `target` rings.
    function whenSo(target, signal, test, then) {
        if (test()) {
            then()
            return
        }
        const heard = () => {
            if (!test())
                return
            target[signal].disconnect(heard)
            then()
        }
        target[signal].connect(heard)
    }

    /// The next case, and the next of its steps: the scene's own code, run guarded (`guarded`).
    function nextCase() {
        root.guarded(root.startCase)
    }
    function nextStep() {
        root.guarded(root.takeSteps)
    }
    /// Runs `step`, the scene's own: where it throws, the scene says so (`error`, which fails the run) and ends —
    /// unguarded, it would stop where it threw and say nothing until the parent gave up on its silence.
    property bool threw: false
    function guarded(step) {
        if (root.threw)
            return
        try {
            step()
        } catch (e) {
            root.threw = true
            hand.say("error", String(e) + " " + e.stack)
            Qt.quit()
        }
    }
    function startCase() {
        if (root.part !== null)
            root.part.destroy()
        root.at += 1
        if (root.at >= root.cases.length) {
            Qt.quit()
            return
        }
        const c = root.cases[root.at]
        root.finishedAt = []
        root.landed = 0
        root.actedAt = []
        root.told = 0
        root.clicked = 0
        root.seen = []
        root.shortcutRan = 0
        root.focusAfterKey = "-"
        root.heldAt = []
        root.focusAtKeys = []
        root.left = c.steps.slice()
        // Far from every other case's presses: a driver hears no press of another case, but the clock is one.
        root.start = 100000 * (root.at + 1)
        // The mouse rests off every control before the control stands: one it came to rest on would be hovered by the
        // mouse, a hover no finger's lift ends.
        hand.moveTo(root.away.x, root.away.y, root.start)
        root.part = root.build(c)
        root.whenSo(root.part, "readyChanged", () => root.part.ready, () => root.settle(() => {
            if (c.focused)
                root.part.focusItem.forceActiveFocus()
            root.nextStep()
        }))
    }
    /// Turns run until the control stands still: frames drawn until one lays it out nowhere new, its hit's place and
    /// size in the window the same after the frame as before it. A part's own word that it is up (`ready`) comes
    /// before the frame lays it out: a layout places what it holds as the frame is polished, so the question's pill
    /// stands a line higher until the first frame lays its column out (`AskBar`) — the pill and its loader are made as
    /// the question opens, the bar's height moves only while it travels (`settled`), and the focus it takes a tick
    /// later moves nothing. Every frame lays out what the one before left to lay out, so the first that moves nothing
    /// leaves nothing; a hand pressing before it would press where the control does not stand.
    function settle(then) {
        const before = root.standing()
        root.frameThen(() => {
            if (root.standing() !== before)
                root.settle(then)
            else
                then()
        })
    }
    /// Where the control's hit stands in the window, and its size.
    function standing() {
        const hit = root.part.hit
        const at = hit.mapToItem(null, 0, 0)
        return [at.x, at.y, hit.width, hit.height].join(" ")
    }
    /// The case's control, built afresh and aimed at the case, and what is heard of it.
    function build(c) {
        const maker = c.part === "button" ? buttonMaker : c.part === "exit" ? exitMaker
                      : c.part === "ask" ? askMaker : menuMaker
        const part = maker.createObject(root.contentItem, { "presses": c.presses, "target": c.name })
        part.drive.finished.connect(() => root.finishedAt = root.finishedAt.concat([part.drive.armedPremise]))
        part.drive.landed.connect(() => root.landed += 1)
        part.acted.connect(() => root.actedAt = root.actedAt.concat([part.aimedAt()]))
        part.told.connect(() => root.told += 1)
        part.clicked.connect(() => root.clicked += 1)
        return part
    }
    /// The steps that go in one turn, up to the first that waits for turns to run.
    function takeSteps() {
        const c = root.cases[root.at]
        while (root.left.length > 0) {
            const step = root.left.shift()
            const kind = step[0]
            if (kind === "lapse") {
                // The steps go on once the lapse is told and through, not inside its telling: the product's idle timer
                // is still cancelling the count there (`HoldDriver.cancel`), and a hand's press comes in a turn of its
                // own.
                root.whenSo(root.part.drive, "countChanged", () => root.part.drive.count === 0,
                            () => Qt.callLater(root.nextStep))
                return
            }
            if (kind === "frame") {
                root.frameThen(() => root.nextStep())
                return
            }
            if (kind === "hold")
                hand.hold(step[1])
            else if (kind === "aim")
                root.part.target = c.name + ":" + step[1]
            else if (kind === "presses")
                root.part.presses = step[1]
            else if (kind === "blur")
                elsewhere.forceActiveFocus()
            else if (kind === "focus")
                root.part.focusItem.forceActiveFocus()
            else if (kind === "leave")
                hand.moveTo(root.away.x, root.away.y, root.start + step[1])
            else if (kind === "slide")
                root.slideOff(step[1])
            else if (kind === "off")
                root.pressOff(step[1])
            else if (kind === "back")
                root.pressBack(c.by, step[1])
            else if (kind === "elsewhere")
                root.pressElsewhere(step[2] === undefined ? c.by : step[2], step[1])
            else if (kind === "run")
                root.part.run()
            else if (kind === "fdown")
                root.fingerDown(step[1])
            else if (kind === "fmove" || kind === "fup")
                root.fingerTo(kind === "fup", step[1], step[2])
            else if (kind === "mdown")
                root.mouseDown(step[1])
            else if (kind === "mmove" || kind === "mup")
                root.mouseTo(kind === "mup", step[1], step[2])
            else if (kind === "held")
                root.heldAt = root.heldAt.concat([root.part.drive.pressed])
            else if (kind === "relay")
                root.part.item.y += root.part.hit.height
            else if (kind === "sample")
                root.seen = root.seen.concat([root.part.drive.count])
            else if (kind === "at")
                root.pressAt(step[2] === undefined ? c.by : step[2], step[1])
            else
                root.keyStep(kind, step[1], step[2])
        }
        // A press that answered says so once its floor has passed; one that did not has nothing left to come.
        if (root.finishedAt.length > 0)
            root.whenSo(root, "landedChanged", () => root.landed >= root.finishedAt.length, () => root.sayCase())
        else
            root.sayCase()
    }
    /// When a step `ms` into the case was made on the window system's clock: 0, which no window system stamps, for
    /// "none" — a press whose time cannot be read.
    function madeAt(ms) {
        return ms === "none" ? 0 : root.start + ms
    }
    /// A key by name: its code, its character, the modifiers it holds as it goes down, and whether it goes in through
    /// the window system's road (`system`), where the window's shortcuts are tried first.
    function keyOf(name) {
        const keys = {
            "enter": { "code": Qt.Key_Enter, "text": 13 },
            "return": { "code": Qt.Key_Return, "text": 13 },
            "a": { "code": Qt.Key_A, "text": 97 },
            "tab": { "code": Qt.Key_Tab, "text": 9 },
            "shift": { "code": Qt.Key_Shift, "mods": Qt.ShiftModifier },
            "control": { "code": Qt.Key_Control, "mods": Qt.ControlModifier },
            "alt": { "code": Qt.Key_Alt, "mods": Qt.AltModifier },
            "meta": { "code": Qt.Key_Meta, "mods": Qt.MetaModifier },
            "shortcut": { "code": Qt.Key_K, "mods": Qt.ControlModifier, "system": true }
        }
        const key = keys[name] === undefined ? { "code": Qt.Key_Space, "text": 32 } : keys[name]
        return { "code": key.code, "text": key.text === undefined ? 0 : key.text,
                 "mods": key.mods === undefined ? 0 : key.mods, "system": key.system === true }
    }
    function pressAt(by, ms) {
        root.seen = root.seen.concat([root.part.drive.count])
        root.pressAtPoint(by, ms, root.part.where())
    }
    /// A press of `by` made `ms` into the case at `p` in the window, let go there 10 ms later.
    function pressAtPoint(by, ms, p) {
        const made = root.madeAt(ms)
        const letGo = made === 0 ? 0 : made + 10
        if (by === "touch") {
            hand.touch(true, p.x, p.y, made)
            hand.touch(false, p.x, p.y, letGo)
            return
        }
        // The hand comes onto the control first, as a hand does.
        if (by === "system") {
            hand.systemMove(p.x, p.y, made, 0)
            hand.systemPress(p.x, p.y, made, Qt.LeftButton, 0)
            hand.systemRelease(p.x, p.y, letGo, Qt.LeftButton, 0)
            return
        }
        if (by === "mouse") {
            hand.moveTo(p.x, p.y, made)
            hand.press(p.x, p.y, made)
            hand.release(p.x, p.y, letGo)
            return
        }
        const key = root.keyOf(by === "key" ? "space" : by)
        root.focusFor()
        hand.key(true, key.code, made, 0, key.text, false)
        hand.key(false, key.code, letGo, 0, key.text, false)
    }
    /// A press of `by` off every control, where the pointer leaves for: no press of the control's.
    function pressElsewhere(by, ms) {
        root.pressAtPoint(by, ms, root.away)
    }
    /// A finger put down on the control `ms` into the case, carried off it to where the pointer leaves for and lifted
    /// there.
    function slideOff(ms) {
        const p = root.part.where()
        const made = root.madeAt(ms)
        root.seen = root.seen.concat([root.part.drive.count])
        hand.touch(true, p.x, p.y, made)
        hand.slide(root.away.x, root.away.y, made + 5)
        hand.touch(false, root.away.x, root.away.y, made + 10)
    }
    /// The same of the mouse: pressed on the control, carried off it held down, let go there.
    function pressOff(ms) {
        const p = root.part.where()
        const made = root.madeAt(ms)
        root.seen = root.seen.concat([root.part.drive.count])
        hand.moveTo(p.x, p.y, made)
        hand.press(p.x, p.y, made)
        hand.moveTo(root.away.x, root.away.y, made + 5)
        hand.release(root.away.x, root.away.y, made + 10)
    }
    /// `by` — the mouse, through either road, or a finger — pressed on the control, carried off it held down and back,
    /// let go on it: one press.
    function pressBack(by, ms) {
        const p = root.part.where()
        const made = root.madeAt(ms)
        root.seen = root.seen.concat([root.part.drive.count])
        if (by === "touch") {
            hand.touch(true, p.x, p.y, made)
            hand.slide(root.away.x, root.away.y, made + 5)
            hand.slide(p.x, p.y, made + 10)
            hand.touch(false, p.x, p.y, made + 15)
            return
        }
        if (by === "system") {
            hand.systemMove(p.x, p.y, made, 0)
            hand.systemPress(p.x, p.y, made, Qt.LeftButton, 0)
            hand.systemMove(root.away.x, root.away.y, made + 5, 0)
            hand.systemMove(p.x, p.y, made + 10, 0)
            hand.systemRelease(p.x, p.y, made + 15, Qt.LeftButton, 0)
            return
        }
        hand.moveTo(p.x, p.y, made)
        hand.press(p.x, p.y, made)
        hand.moveTo(root.away.x, root.away.y, made + 5)
        hand.moveTo(p.x, p.y, made + 10)
        hand.release(p.x, p.y, made + 15)
    }
    /// The focus for a key going down: given to the control, unless the case gave it before its first input — then it
    /// stays where it stands. Whether the control holds it is kept either way.
    function focusFor() {
        if (!root.cases[root.at].focused)
            root.part.focusItem.forceActiveFocus()
        root.focusAtKeys = root.focusAtKeys.concat([root.part.focusItem.activeFocus])
    }
    function keyStep(kind, ms, name) {
        const key = root.keyOf(name)
        if (kind === "down") {
            root.seen = root.seen.concat([root.part.drive.count])
            root.focusFor()
        }
        const down = kind === "down" || kind === "repeat"
        const repeat = kind === "repeat" || kind === "repeatUp"
        // Where the focus stands once a key is up: a key that moves it has done so.
        if (kind === "up")
            root.focusAfterKey = root.part.focusItem.activeFocus ? "control" : "elsewhere"
        // A modifier's own release no longer holds it.
        const mods = down ? key.mods : 0
        if (key.system)
            hand.systemKey(down, key.code, root.madeAt(ms), mods, key.text, repeat)
        else
            hand.key(down, key.code, root.madeAt(ms), mods, key.text, repeat)
    }
    /// Where the pointer down goes on its way, fixed as it went down — a hand does not follow a control a frame lays
    /// out anew — on whole pixels, which the hand presses: `middle`, where it went down; `inside`, a quarter of the
    /// control's width on, over it; `nudge`, a pixel on; `off`, half the control's height above its top edge; and the
    /// edge spots (`edgeCases`) on the middle's lines, the corners at the edges' own: at each edge the first whole
    /// pixel Qt Quick reads on the control (its left and top edges) or off it (its right and bottom edges) — the edge's
    /// own line where it lies on a whole pixel (`edgeWhole`) —, the pixel before it and the pixel after it.
    property var way: ({})
    /// Whether Qt Quick reads the case's edge spot on the control, and whether the control's edges are whole pixels.
    property bool edgeOn: false
    property bool edgeWhole: false
    function wayFrom(p) {
        const hit = root.part.hit
        const at = hit.mapToItem(null, 0, 0)
        const left = Math.ceil(at.x)
        const top = Math.ceil(at.y)
        const right = Math.ceil(at.x + hit.width)
        const bottom = Math.ceil(at.y + hit.height)
        root.way = {
            "middle": p, "inside": Qt.point(Math.round(p.x + hit.width / 4), p.y), "nudge": Qt.point(p.x + 1, p.y),
            "off": Qt.point(p.x, Math.round(p.y - hit.height)),
            "left-on": Qt.point(left, p.y), "left-in": Qt.point(left + 1, p.y), "left-out": Qt.point(left - 1, p.y),
            "top-on": Qt.point(p.x, top), "top-in": Qt.point(p.x, top + 1), "top-out": Qt.point(p.x, top - 1),
            "right-on": Qt.point(right, p.y), "right-in": Qt.point(right - 1, p.y),
            "right-out": Qt.point(right + 1, p.y),
            "bottom-on": Qt.point(p.x, bottom), "bottom-in": Qt.point(p.x, bottom - 1),
            "bottom-out": Qt.point(p.x, bottom + 1),
            "top-left": Qt.point(left, top), "top-right": Qt.point(right, top), "bottom-left": Qt.point(left, bottom),
            "bottom-right": Qt.point(right, bottom)
        }
        const edge = root.cases[root.at].edge
        if (edge === undefined)
            return
        const spot = root.way[edge]
        root.edgeOn = hit.contains(hit.mapFromItem(null, spot.x, spot.y))
        root.edgeWhole = [at.x, at.y, hit.width, hit.height].every(n => Number.isInteger(n))
    }
    /// Where a hand presses the control: its middle (`where`) on the whole pixel nearest it.
    function middle() {
        const p = root.part.where()
        return Qt.point(Math.round(p.x), Math.round(p.y))
    }
    /// A finger put down on the control's middle `ms` into the case.
    function fingerDown(ms) {
        const p = root.middle()
        root.wayFrom(p)
        root.seen = root.seen.concat([root.part.drive.count])
        hand.touch(true, p.x, p.y, root.madeAt(ms))
    }
    /// The mouse pressed on the control's middle `ms` into the case and held, sent to the window.
    function mouseDown(ms) {
        const p = root.middle()
        root.wayFrom(p)
        root.seen = root.seen.concat([root.part.drive.count])
        hand.moveTo(p.x, p.y, root.madeAt(ms))
        hand.press(p.x, p.y, root.madeAt(ms))
    }
    /// The mouse held down carried to `spot` of its way, or let go there.
    function mouseTo(lift, ms, spot) {
        const p = root.way[spot]
        if (lift)
            hand.release(p.x, p.y, root.madeAt(ms))
        else
            hand.moveTo(p.x, p.y, root.madeAt(ms))
    }
    /// The finger down carried to `spot` of its way `ms` into the case, or lifted there.
    function fingerTo(lift, ms, spot) {
        const p = root.way[spot]
        if (lift)
            hand.touch(false, p.x, p.y, root.madeAt(ms))
        else
            hand.slide(p.x, p.y, root.madeAt(ms))
    }
    /// The steps after the next frame: asked of the window (`update`) and drawn — the turns run until it is on the
    /// screen (`frameSwapped`). Qt Quick deals what it held of a finger's moves before it draws a frame
    /// (`flushFrameSynchronousEvents`).
    property var afterFrame: null
    function frameThen(next) {
        root.afterFrame = next
        root.update()
    }
    onFrameSwapped: {
        if (root.afterFrame === null)
            return
        const next = root.afterFrame
        root.afterFrame = null
        Qt.callLater(next)
    }
    function sayCase() {
        const c = root.cases[root.at]
        const drive = root.part.drive
        hand.say(c.name, "finished[" + root.finishedAt.join(",") + "] landed[" + root.landed + "] acted["
                 + root.actedAt.join(",") + "] told[" + root.told + "] clicked[" + root.clicked + "] seen["
                 + root.seen.join(" ") + "] count[" + drive.count + "] down[" + (drive.pressed || root.part.down())
                 + "]")
        // What a key between did besides: the window's shortcut run, and where the focus stood once it was up.
        hand.say(c.name + "/keys", "shortcut[" + root.shortcutRan + "] focus[" + root.focusAfterKey + "]")
        if (c.focused)
            hand.say(c.name + "/focus", "keys[" + root.focusAtKeys.join(" ") + "]")
        if (root.heldAt.length > 0)
            hand.say(c.name + "/held", "held[" + root.heldAt.join(" ") + "]")
        if (c.edge !== undefined)
            hand.say(c.name + "/edge", "contains[" + root.edgeOn + "] whole[" + root.edgeWhole + "]")
        root.nextCase()
    }
    function runAll() {
        root.ran = true
        root.nextCase()
    }

    onShownChanged: {
        if (root.shown && !root.ran)
            root.runAll()
    }

    PressHand {
        id: hand
    }
    /// A shortcut of the window's own, run by its key wherever the focus is, the focus left where it was.
    Shortcut {
        sequence: "Ctrl+K"
        onActivated: root.shortcutRan += 1
    }

    /// Where the focus goes when a case takes it off the control.
    Item {
        id: elsewhere
        x: root.width - 40
        y: 0
        width: 10
        height: 10
        activeFocusOnTab: true
    }

    /// Every part answers alike: `item` the control, `drive` its count, `presses` and `target` what it is given,
    /// `acted` / `told` / `clicked` its own signals as the header names them, `aimedAt()` what the control stands
    /// aimed at — read off the control —, `down()` whether the control itself is down, `run()` its automation,
    /// `where()` the middle a hand presses in window coordinates, `hit` the part a hand presses, `ready` once it can
    /// be pressed.
    Component {
        id: buttonMaker
        QtObject {
            id: part
            property int presses: 0
            property string target: ""
            readonly property bool ready: true
            signal acted()
            signal told()
            signal clicked()
            readonly property Item item: ActionButton {
                parent: root.contentItem
                x: 20
                y: 20
                width: 160
                height: 32
                words: "Delete"
                holdPresses: part.presses
                premise: part.target
                onHeld: part.acted()
                onLanded: part.told()
                onActivated: part.clicked()
            }
            readonly property HoldDriver drive: part.item.holdDrive
            readonly property Item focusItem: part.item
            readonly property Item hit: part.item
            function aimedAt() {
                return part.item.premise
            }
            function down() {
                return part.item.down
            }
            function run() {
                part.item.completeHold()
            }
            function where() {
                return part.item.mapToItem(null, part.item.width / 2, part.item.height / 2)
            }
        }
    }
    Component {
        id: exitMaker
        QtObject {
            id: part
            property int presses: 0
            property string target: ""
            readonly property bool ready: true
            signal acted()
            signal told()
            signal clicked()
            readonly property Item item: OpExitRow {
                parent: root.contentItem
                x: 20
                y: 80
                width: 340
                code: "--skip"
                text: "Leave this commit out"
                holdPresses: part.presses
                premise: part.target
                onPicked: part.acted()
            }
            readonly property HoldDriver drive: part.item.holdDrive
            readonly property Item focusItem: part.item
            readonly property Item hit: part.item
            function aimedAt() {
                return part.item.premise
            }
            function down() {
                return false
            }
            function run() {
                part.item.completeHold()
            }
            function where() {
                return part.item.mapToItem(null, 40, part.item.height / 2)
            }
        }
    }
    Component {
        id: askMaker
        QtObject {
            id: part
            property int presses: 0
            property string target: ""
            readonly property bool ready: part.item.settled && part.item.pill !== null
            signal acted()
            signal told()
            signal clicked()
            readonly property Item item: AskBar {
                parent: root.contentItem
                y: 160
                width: 400
                label: "Undo it and go?"
                code: "rebase --abort"
                danger: true
                hold: part.presses > 0
                plainHold: part.presses === Metrics.holdPressesPlain
                premise: part.target
                open: true
                onConfirmed: part.acted()
            }
            readonly property HoldDriver drive: part.item.holdDrive
            /// The pill takes the keys, as it takes the focus once the question stands.
            readonly property Item focusItem: part.item.pill
            readonly property Item hit: part.item.pill
            function aimedAt() {
                return part.item.premise
            }
            function down() {
                return false
            }
            function run() {
                part.item.completeHold()
            }
            function where() {
                const pill = part.item.pill
                return pill.mapToItem(null, pill.width / 2, pill.height / 2)
            }
        }
    }
    Component {
        id: menuMaker
        QtObject {
            id: part
            property int presses: 0
            property string target: ""
            readonly property bool ready: part.item.opened
            signal acted()
            signal told()
            signal clicked()
            readonly property QtObject item: AppMenu {
                id: menu
                /// The rows pressed through, noted as each goes through (`AppMenu.notePressed`): told once per note.
                property int noted: 0
                parent: root.contentItem
                x: 20
                y: 260
                onPressedWordsChanged: {
                    if (menu.pressedWords.length > menu.noted)
                        part.told()
                    menu.noted = menu.pressedWords.length
                }
                AppMenuItem {
                    id: row
                    // As a desktop platform has it (`QStyleHints::useHoverEffects`), which the offscreen one does
                    // not: the row's `hovered` is what the hand leaving it is heard by.
                    hoverEnabled: true
                    word: "delete"
                    code: "branch -D"
                    words: "topic"
                    holdPresses: part.presses
                    premise: part.target
                    onHeld: part.acted()
                    onTriggered: part.clicked()
                }
            }
            readonly property HoldDriver drive: row.holdDrive
            readonly property Item focusItem: row
            readonly property Item hit: row
            function aimedAt() {
                return row.premise
            }
            function down() {
                return row.down
            }
            function run() {
                row.completeHold()
            }
            function where() {
                return row.mapToItem(null, row.width / 2, row.height / 2)
            }
            Component.onCompleted: part.item.offerHere()
        }
    }
}
