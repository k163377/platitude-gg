import QtQuick

// The cases `ReclickPresses` runs, in order (`all`): each a `name`, what stands over the rows before its first press
// (`show`) and its `steps`. Steps: `["click", spot, at, opts]` a press made `at` into the case and its release
// (`opts.held` later, 10 by default; `opts.mods` held; `opts.button`; `opts.stamped` for the stamped road; `opts.dx` /
// `opts.dy` pixels off the spot), `["down", spot, at, opts]` / `["up", spot, at, opts]` the two apart, `["move", spot,
// at, opts]` the hand carried there, `["touch", spot, at, opts]` a finger down and up there (`opts.dx` / `opts.dy`
// pixels off the spot; `opts.slide` pixels it is carried along before it lifts; `opts.held` ms down, 10 by default),
// `["fdown", spot, at]` a finger put down there, `["fmove", at, dx]` / `["fup", at, dx]` carried or lifted `dx` pixels
// sideways of where it went down, `["frame"]` turns run until a frame is drawn, `["drawn"]` a frame drawn in the turn
// (`PressHand.drawFrame`), `["run", spot]` a row clicked by a run, with no input behind it (`leftClick`), `["hold",
// ms]` the window held still, `["wait", what]` turns run until `what` (`waits`), `["key", at]` an arrow taking the
// history elsewhere, `["letter", at, how]` a letter's key where the keyboard is, which moves no history (`tap`, `down`
// held, `repeat` the held key repeating), `["shortcut", at]` Escape, which the window's own shortcut takes, `["acted"]`
// the history moving with no input of the hand's, `["show", what]` what stands over the rows before the case's first
// press (the scene's `shows`).
QtObject {
    id: cases

    /// The platform's double-click window, and how far a hand may move between its presses inside it.
    required property int interval
    required property int distance
    /// How far a finger's second tap may land from its first and still pair with it.
    required property int tapDistance
    /// How far a pointer handler's point may go from where it went down and still be a tap (its default drag
    /// threshold).
    required property int dragDistance
    /// How long a pointer handler's point may stay down and still be a tap (its default long press).
    required property int pressAndHold

    /// Every case, in the order they run.
    readonly property var all: [
        // The graph's rows: two clicks made apart are two clicks however they are dealt; a double-click is one.
        { name: "row-apart", steps: [["click", "row0", 0], ["click", "row0", cases.interval + 1]] },
        { name: "row-edge", steps: [["click", "row0", 0], ["click", "row0", cases.interval]] },
        { name: "row-double", steps: [["click", "row0", 0], ["click", "row0", 20]] },
        { name: "row-double-late", steps: [["click", "row0", 0], ["hold", cases.interval + 100],
                                            ["click", "row0", 20]] },
        { name: "row-apart-stamped", steps: [["click", "row0", 0, { stamped: true }],
                                              ["click", "row0", cases.interval + 1, { stamped: true }]] },
        { name: "row-ctrl-double", steps: [["click", "row0", 0, { mods: Qt.ControlModifier }],
                                            ["click", "row0", 20, { mods: Qt.ControlModifier }]] },
        { name: "row-shift-double", steps: [["click", "row0", 0, { mods: Qt.ShiftModifier }],
                                             ["click", "row0", 20, { mods: Qt.ShiftModifier }]] },
        { name: "row-then-other", steps: [["click", "row0", 0], ["move", "row1", 10], ["click", "row1", 20]] },
        { name: "row-held-long", steps: [["click", "row0", 0, { held: 300 }], ["click", "row0", 350]] },
        // The lane column's strip hands each press to the row under it.
        { name: "lane-apart", steps: [["click", "lane0", 0], ["click", "lane0", cases.interval + 1]] },
        { name: "lane-double", steps: [["click", "lane0", 0], ["click", "lane0", 20]] },
        { name: "lane-double-late", steps: [["click", "lane0", 0], ["hold", cases.interval + 100],
                                             ["click", "lane0", 20]] },
        // The card's rows are the graph row's own target; its double-tap is counted release to release.
        { name: "card-double", show: "card", steps: [["click", "card0", 0],
                                                      ["click", "card0", 20]] },
        { name: "card-edge", show: "card", steps: [["click", "card0", 0],
                                                    ["click", "card0", cases.interval]] },
        { name: "card-apart", show: "card", steps: [["click", "card0", 0],
                                                     ["click", "card0", cases.interval + 1]] },
        { name: "card-first-held", show: "card",
          steps: [["click", "card0", 0, { held: 300 }],
                  ["click", "card0", cases.interval - 50]] },
        { name: "card-second-held", show: "card",
          steps: [["click", "card0", 0],
                  ["click", "card0", cases.interval - 50, { held: 300 }]] },
        // HEAD's stand-in goes at its press, its row brought on; the second press of that double-click lands on the
        // rows under it.
        { name: "pin-double", show: "pin", steps: [["click", "pin", 0], ["click", "pin", 20]] },
        { name: "pin-double-late", show: "pin", steps: [["click", "pin", 0], ["wait", "hush"],
                                                         ["click", "pin", 20]] },
        { name: "pin-apart", show: "pin", steps: [["click", "pin", 0], ["click", "pin", cases.interval + 1]] },
        { name: "pin-third", show: "pin", steps: [["click", "pin", 0], ["click", "pin", 20],
                                                   ["click", "pin", 40]] },
        { name: "pin-double-ctrl", show: "pin", steps: [["click", "pin", 0], ["click", "pin", 20,
                                                                              { mods: Qt.ControlModifier }]] },
        { name: "pin-over-carried", show: "pinCarried", steps: [["click", "pin", 0], ["click", "pin", 20]] },
        { name: "pin-over-carried-late", show: "pinCarried", steps: [["click", "pin", 0], ["wait", "hush"],
                                                                      ["click", "pin", 20]] },
        // The stand-in's card: a press on it is the stand-in's.
        { name: "pin-card-double", show: "pinCard", steps: [["click", "card0", 0], ["click", "card0", 20]] },
        { name: "pin-card-double-late", show: "pinCard", steps: [["click", "card0", 0], ["wait", "hush"],
                                                                  ["click", "card0", 20]] },
        { name: "pin-card-apart", show: "pinCard", steps: [["click", "card0", 0],
                                                           ["click", "card0", cases.interval + 1]] },
        // The line under a name in the card goes to the place it names, and the card goes with the click.
        { name: "mate-double", show: "mateCard", steps: [["click", "mate", 0], ["click", "mate", 20]] },
        { name: "mate-double-late", show: "mateCard", steps: [["click", "mate", 0], ["wait", "hush"],
                                                               ["click", "mate", 20]] },
        { name: "mate-apart", show: "mateCard", steps: [["click", "mate", 0], ["click", "mate", cases.interval + 1]] },
        // The left menu's rows answer at the release, timed by their presses.
        { name: "nav-apart", steps: [["click", "nav", 0], ["click", "nav", cases.interval + 1]] },
        { name: "nav-edge", steps: [["click", "nav", 0], ["click", "nav", cases.interval]] },
        { name: "nav-double", steps: [["click", "nav", 0], ["click", "nav", 20]] },
        { name: "nav-double-late", steps: [["click", "nav", 0], ["hold", cases.interval + 100], ["click", "nav", 20]] },
        { name: "nav-held-long", steps: [["click", "nav", 0, { held: cases.interval + 50 }],
                                         ["click", "nav", cases.interval + 100]] },
        // Anything between two clicks on one target, dealt in the same turn as both: the next is a first click.
        { name: "nav-alone", steps: [["click", "nav", 0], ["click", "nav", 1000]] },
        { name: "nav-pane-nav", steps: [["click", "nav", 0], ["move", "pane", 500], ["click", "pane", 510],
                                        ["move", "nav", 900], ["click", "nav", 1000]] },
        { name: "nav-card-nav", show: "card", steps: [["click", "nav", 0], ["move", "card1", 500],
                                                      ["click", "card1", 510], ["move", "nav", 900],
                                                      ["click", "nav", 1000]] },
        { name: "nav-right-nav", steps: [["click", "nav", 0], ["click", "nav", 500, { button: Qt.RightButton }],
                                         ["click", "nav", 1000]] },
        { name: "nav-ctrl-nav", steps: [["click", "nav", 0], ["click", "nav", 500, { mods: Qt.ControlModifier }],
                                        ["click", "nav", 1000]] },
        { name: "nav-drag-nav", steps: [["click", "nav", 0], ["down", "nav", 500], ["move", "pane", 520],
                                        ["up", "pane", 540], ["move", "nav", 900], ["click", "nav", 1000]] },
        { name: "nav-key-nav", steps: [["click", "nav", 0], ["key", 500], ["click", "nav", 1000]] },
        { name: "nav-acted-nav", steps: [["click", "nav", 0], ["acted"], ["click", "nav", 1000]] },
        { name: "nav-other-nav", steps: [["click", "nav", 0], ["move", "nav2", 500], ["click", "nav2", 510],
                                         ["move", "nav", 900], ["click", "nav", 1000]] },
        // A row clicked once a while ago; then, in one turn, its second click (which arms the name box), a press
        // elsewhere, and a click on it again — a first click, which takes the wait down.
        { name: "nav-second-pane-nav", steps: [["click", "nav", 0], ["wait", "navGuard"], ["click", "nav", 1000],
                                               ["move", "pane", 1500], ["click", "pane", 1510], ["move", "nav", 1900],
                                               ["click", "nav", 2000]] },
        { name: "row-second-pane-row", steps: [["click", "row0", 0], ["wait", "graphGuard"],
                                               ["click", "row0", 1000], ["move", "pane", 1500],
                                               ["click", "pane", 1510], ["move", "row0", 1900],
                                               ["click", "row0", 2000]] },
        { name: "row-alone", steps: [["click", "row0", 0], ["click", "row0", 1000]] },
        { name: "row-pane-row", steps: [["click", "row0", 0], ["move", "pane", 500], ["click", "pane", 510],
                                        ["move", "row0", 900], ["click", "row0", 1000]] },
        { name: "row-card-row", show: "card", steps: [["click", "row0", 0], ["move", "card1", 500],
                                                      ["click", "card1", 510],
                                                      ["move", "row0", 900], ["click", "row0", 1000]] },
        { name: "row-right-row", steps: [["click", "row0", 0], ["click", "row0", 500, { button: Qt.RightButton }],
                                         ["click", "row0", 1000]] },
        { name: "row-ctrl-row", steps: [["click", "row0", 0], ["click", "row0", 500, { mods: Qt.ControlModifier }],
                                        ["click", "row0", 1000]] },
        { name: "row-key-row", steps: [["click", "row0", 0], ["key", 500], ["click", "row0", 1000]] },
        { name: "card-alone", show: "card", steps: [["click", "card0", 0],
                                                    ["click", "card0", 1000]] },
        { name: "card-pane-card", show: "card", steps: [["click", "card0", 0],
                                                        ["move", "pane", 500], ["click", "pane", 510],
                                                        ["move", "card0", 900],
                                                        ["click", "card0", 1000]] }
    ].concat(cases.deviceCases, cases.movedCases, cases.unlabeledCases, cases.wayCases, cases.thirdCases,
             cases.cardCases, cases.factsCases, cases.missCases, cases.pinAfterCases, cases.dividerCases,
             cases.floorCases, cases.tornCases, cases.dragCases, cases.waitCases)

    /// The lines an open row of the left menu puts out: one going somewhere of its own (`goes`), whose double-click is
    /// two presses of it and leads the row nowhere, and one going nowhere (`nowhere`), the row's own to click and
    /// double-click — by the mouse, and by a finger's taps.
    readonly property var factsCases: [
        { name: "facts-goes-double", steps: [["click", "goes", 0], ["click", "goes", 20]] },
        { name: "facts-goes-apart", steps: [["click", "goes", 0], ["click", "goes", cases.interval + 1]] },
        { name: "facts-goes-taps", steps: [["touch", "goes", 0], ["touch", "goes", 60]] },
        { name: "facts-nowhere-double", steps: [["click", "nowhere", 0], ["click", "nowhere", 20]] },
        { name: "facts-nowhere-apart", steps: [["click", "nowhere", 0], ["click", "nowhere", cases.interval + 1]] },
        { name: "facts-nowhere-taps", steps: [["touch", "nowhere", 0], ["touch", "nowhere", 60]] }
    ]

    /// A finger's press elsewhere between the two presses of a double-click begun over the rows: Qt Gui still pairs
    /// the mouse's two presses, and the second is still the rest of that double-click — whatever stood there, before
    /// or after the hush's own timer. A mouse press elsewhere between them pairs with neither.
    readonly property var deviceCases: [
        { name: "touch-pin", show: "pin", steps: [["click", "pin", 0], ["touch", "pane", 35], ["click", "pin", 180]] },
        { name: "touch-pin-late", show: "pin", steps: [["click", "pin", 0], ["touch", "pane", 35], ["wait", "hush"],
                                                       ["click", "pin", 180]] },
        { name: "touch-pin-back", show: "pin", steps: [["click", "pin", 0], ["touch", "pane", 35],
                                                       ["move", "pin", 120], ["click", "pin", 180]] },
        { name: "touch-carried", show: "pinCarried", steps: [["click", "pin", 0], ["touch", "pane", 35],
                                                             ["click", "pin", 180]] },
        { name: "touch-carried-late", show: "pinCarried", steps: [["click", "pin", 0], ["touch", "pane", 35],
                                                                  ["wait", "hush"], ["click", "pin", 180]] },
        { name: "touch-pin-card", show: "pinCard", steps: [["click", "card0", 0], ["touch", "pane", 35],
                                                           ["click", "card0", 180]] },
        { name: "touch-pin-card-late", show: "pinCard", steps: [["click", "card0", 0], ["touch", "pane", 35],
                                                                ["wait", "hush"], ["click", "card0", 180]] },
        { name: "touch-mate", show: "mateCard", steps: [["click", "mate", 0], ["touch", "pane", 35],
                                                        ["click", "mate", 180]] },
        { name: "touch-mate-late", show: "mateCard", steps: [["click", "mate", 0], ["touch", "pane", 35],
                                                             ["wait", "hush"], ["click", "mate", 180]] },
        { name: "touch-row", steps: [["click", "row0", 0], ["touch", "pane", 35], ["click", "row0", 180]] },
        { name: "pin-pane-pin", show: "pin", steps: [["click", "pin", 0], ["move", "pane", 30], ["click", "pane", 35],
                                                     ["move", "pin", 120], ["click", "pin", 180]] },
        // A finger's double-tap on the stand-in, as Qt Quick reads one: inside the interval and the tap distance its
        // second tap is the rest of it; past either, or after the first tap was carried past the distance, a tap of
        // its own on the row behind.
        { name: "pin-finger-double", show: "pin", steps: [["touch", "pin", 0], ["touch", "pin", 60]] },
        { name: "pin-finger-far", show: "pin", steps: [["touch", "pin", 0],
                                                       ["touch", "pin", 60, { dx: cases.tapDistance }]] },
        { name: "pin-finger-late", show: "pin", steps: [["touch", "pin", 0], ["touch", "pin", cases.interval]] },
        { name: "pin-finger-carried", show: "pin", steps: [["touch", "pin", 0, { slide: cases.tapDistance }],
                                                           ["touch", "pin", 60]] }
    ]

    /// The hand carried off between the stand-in's press and the next: past Qt's distance the next press is a click
    /// of its own, on whatever row it lands on, held or not, dealt in time or late; inside it, the rest of the double.
    readonly property var movedCases: [
        { name: "pin-moved-row", show: "pin", steps: [["click", "pin", 0], ["move", "row1", 100],
                                                      ["click", "row1", 160]] },
        { name: "pin-moved-row-ctrl", show: "pin", steps: [["click", "pin", 0], ["move", "row1", 100],
                                                           ["click", "row1", 160, { mods: Qt.ControlModifier }]] },
        { name: "pin-moved-row-shift", show: "pin", steps: [["click", "pin", 0], ["move", "row1", 100],
                                                            ["click", "row1", 160, { mods: Qt.ShiftModifier }]] },
        { name: "pin-moved-row-late", show: "pin", steps: [["click", "pin", 0], ["move", "row1", 100],
                                                           ["wait", "hush"], ["click", "row1", 160]] },
        { name: "pin-moved-row-held", show: "pin", steps: [["click", "pin", 0], ["move", "row1", 100],
                                                           ["hold", cases.interval + 100], ["click", "row1", 160]] },
        { name: "pin-moved-carried", show: "pin", steps: [["click", "pin", 0], ["move", "carried", 100],
                                                          ["click", "carried", 160]] },
        { name: "pin-moved-lane", show: "pin", steps: [["click", "pin", 0], ["move", "lane0", 100],
                                                       ["click", "lane0", 160]] },
        { name: "pin-within", show: "pin", steps: [["click", "pin", 0], ["move", "pin", 100, { dx: cases.distance }],
                                                  ["click", "pin", 160, { dx: cases.distance }]] },
        { name: "pin-beyond", show: "pin", steps: [["click", "pin", 0],
                                                  ["move", "pin", 100, { dx: cases.distance + 1 }],
                                                  ["click", "pin", 160, { dx: cases.distance + 1 }]] },
        { name: "pin-away-back", show: "pin", steps: [["click", "pin", 0], ["move", "row1", 60], ["move", "pin", 120],
                                                      ["click", "pin", 160]] },
        { name: "pin-still-shift", show: "pin", steps: [["click", "pin", 0],
                                                        ["click", "pin", 20, { mods: Qt.ShiftModifier }]] }
    ]

    /// Rows with no name are targets of their own, each its commit: a quick click on another one is its click, by a
    /// hand or by a run, a double-click Qt Gui reads across their shared edge included; two on the same one are a
    /// double-click or two clicks, and no name box comes up on them.
    readonly property var unlabeledCases: [
        { name: "unlabeled-other", steps: [["click", "row3", 0], ["move", "row4", 10], ["click", "row4", 20]] },
        { name: "unlabeled-other-held", steps: [["click", "row3", 0], ["move", "row4", 10],
                                                ["hold", cases.interval + 100], ["click", "row4", 20]] },
        { name: "unlabeled-other-guard", steps: [["click", "row3", 0], ["wait", "graphGuard"], ["move", "row4", 100],
                                                 ["click", "row4", 160]] },
        { name: "unlabeled-other-apart", steps: [["click", "row3", 0], ["click", "row4", cases.interval + 1]] },
        { name: "unlabeled-other-ctrl", steps: [["click", "row3", 0], ["move", "row4", 10],
                                                ["click", "row4", 20, { mods: Qt.ControlModifier }]] },
        { name: "unlabeled-edge", steps: [["click", "row3-foot", 0], ["click", "row4-head", 20]] },
        { name: "unlabeled-edge-held", steps: [["click", "row3-foot", 0], ["hold", cases.interval + 100],
                                               ["click", "row4-head", 20]] },
        // A finger's taps across that edge, each held 60 ms: dealt in one turn, with a frame drawn between them, or
        // with the window held still past the interval between them.
        { name: "unlabeled-edge-taps", steps: [["touch", "row3-foot", 0, { held: 60 }],
                                               ["touch", "row4-head", 180, { held: 60 }]] },
        { name: "unlabeled-edge-taps-frame", steps: [["touch", "row3-foot", 0, { held: 60 }], ["frame"],
                                                     ["touch", "row4-head", 180, { held: 60 }]] },
        { name: "unlabeled-edge-taps-held", steps: [["touch", "row3-foot", 0, { held: 60 }],
                                                    ["hold", cases.interval + 100],
                                                    ["touch", "row4-head", 180, { held: 60 }]] },
        { name: "unlabeled-run", steps: [["run", "row3"], ["run", "row4"]] },
        { name: "unlabeled-same", steps: [["click", "row3", 0], ["click", "row3", 20]] },
        { name: "unlabeled-same-run", steps: [["run", "row3"], ["run", "row3"]] },
        { name: "unlabeled-same-apart", steps: [["click", "row3", 0], ["click", "row3", cases.interval + 1]] },
        { name: "labeled-unlabeled", steps: [["click", "row0", 0], ["move", "row3", 10], ["click", "row3", 20]] },
        { name: "labeled-unlabeled-run", steps: [["run", "row0"], ["run", "row3"]] },
        { name: "unlabeled-labeled", steps: [["click", "row3", 0], ["move", "row0", 10], ["click", "row0", 20]] },
        { name: "unlabeled-labeled-run", steps: [["run", "row3"], ["run", "row0"], ["wait", "graphGuard"],
                                                 ["run", "row0"]] }
    ]

    /// Where a finger went before its tap makes the next one the rest of a double-tap or a tap of its own: down on a
    /// target, carried inside the tap distance and lifted there (`near`), past it and lifted there (`far`), or past it
    /// and back (`back`), then a tap where it went down 230 ms in — its moves merged with its lift in the turn they
    /// come in (`turn`), or the move away dealt alone at a frame drawn before the rest (`frame`), which Qt Quick reads
    /// a double-tap off — drawn in the turn the finger is down in (`drawn`): one waited for would let a turn run with
    /// the finger down for as long as the machine takes to draw, and a card row's handler takes a tap held past its
    /// long press, a wall-clock timer, for one (`frame-held`, the window held still past that before the frame, keeps
    /// the card row's double-tap all the same); `late`, the tap dealt once the hush's own timer has run out; `double`,
    /// after the way back a double-tap of the hand's, the tap at 230 ms and one at 385 ms — the pair Qt Quick, which
    /// paired the first tap with the one at 230 ms where it was dealt no move away, has no tap left for. Each target
    /// over the rows — the stand-in over a commit's row or another worktree's, its card, the line under a name — and
    /// the rows themselves and their lane strip, a row of the left menu, which answers at the release, the line going
    /// nowhere an open one puts out (`facts`), and a row of the chip's own card (`list`), whose double-tap is its
    /// handler's.
    readonly property var wayCases: {
        const made = []
        const far = cases.tapDistance + 10
        const ways = {
            "near": [["fmove", 70, Math.floor(cases.tapDistance / 2)], ["fup", 145, Math.floor(cases.tapDistance / 2)]],
            "far": [["fmove", 70, far], ["fup", 145, far]],
            "back": [["fmove", 70, far], ["fmove", 135, 0], ["fup", 145, 0]]
        }
        const targets = [["pin", "pin", "pin"], ["carried", "pinCarried", "pin"], ["card", "pinCard", "card0"],
                         ["mate", "mateCard", "mate"], ["row", "", "row0"], ["lane", "", "lane0"], ["nav", "", "nav"],
                         ["facts", "", "nowhere"], ["list", "card", "card0"]]
        for (const target of targets) {
            const show = target[1] === "" ? undefined : target[1]
            for (const way of ["near", "far", "back"]) {
                for (const drawn of ["turn", "frame"]) {
                    const steps = ways[way].slice()
                    if (drawn === "frame")
                        steps.splice(1, 0, ["drawn"])
                    const first = [["fdown", target[2], 0]].concat(steps, [["touch", target[2], 230]])
                    made.push({ name: target[0] + "-finger-" + way + "-" + drawn, show: show, steps: first })
                    if (way === "back")
                        made.push({ name: target[0] + "-finger-back-" + drawn + "-double", show: show,
                                    steps: first.concat([["touch", target[2], 385]]) })
                }
            }
            if (target[0] === "list")
                made.push({ name: "list-finger-near-frame-held", show: show,
                            steps: [["fdown", target[2], 0], ways.near[0], ["hold", cases.pressAndHold + 100],
                                    ["drawn"], ways.near[1], ["touch", target[2], 230]] })
            // Something over the rows that went with the first tap hushes the rest of its double-tap.
            if (show !== undefined && target[0] !== "list")
                made.push({ name: target[0] + "-finger-back-late", show: show,
                            steps: [["fdown", target[2], 0]].concat(ways.back, [["wait", "hush"],
                                                                                 ["touch", target[2], 230]]) })
        }
        return made
    }

    /// Three taps in a row where something stood over the rows and went with the first, each held 60 ms (0, 155 and
    /// 330 ms in): the second is the rest of that double-tap, the third a tap of its own — it picks its row and moves
    /// nothing, though Qt Quick pairs it with the second where the first went to a part that takes the finger itself (a
    /// card's row: `tap` counts what Qt Quick sent). `hush`: the second dealt once the hush's own timer has run out.
    /// `then`: a double-tap after them, a while later, moves as one does. `click`: the same of the mouse.
    readonly property var thirdCases: {
        const made = []
        const tap = (spot, ms) => ["touch", spot, ms, { held: 60 }]
        const click = (spot, ms) => ["click", spot, ms, { held: 60 }]
        for (const target of [["pin", "pin", "pin"], ["carried", "pinCarried", "pin"], ["card", "pinCard", "card0"],
                              ["mate", "mateCard", "mate"]]) {
            const spot = target[2]
            made.push({ name: target[0] + "-tap-third", show: target[1],
                        steps: [tap(spot, 0), tap(spot, 155), tap(spot, 330)] },
                      { name: target[0] + "-tap-third-then", show: target[1],
                        steps: [tap(spot, 0), tap(spot, 155), tap(spot, 330), tap(spot, 1500), tap(spot, 1560)] },
                      { name: target[0] + "-click-third", show: target[1],
                        steps: [click(spot, 0), click(spot, 155), click(spot, 330)] })
        }
        return made.concat([{ name: "card-tap-third-hush", show: "pinCard",
                              steps: [tap("card0", 0), ["wait", "hush"], tap("card0", 155), tap("card0", 330)] }])
    }

    /// A row of the chip's own card under a finger's taps held for times of their own, its double-tap counted release
    /// to release as its handler counts one, whatever the presses' own times say: the first held long and the second
    /// quick after it (`first-held`), the second held long (`second-held`), the first held long and the second made
    /// past the interval of the first's press (`first-held-late`) — each dealt in one turn, or with a frame drawn
    /// between the taps. And a mouse's double-click held with Ctrl or Shift: two selection presses, no move.
    readonly property var cardCases: {
        const made = []
        const tap = (ms, held) => ["touch", "card0", ms, { held: held }]
        const holds = [["first-held", [tap(0, 300), tap(350, 10)]], ["second-held", [tap(0, 10), tap(150, 300)]],
                       ["first-held-late", [tap(0, 300), tap(450, 10)]]]
        for (const hold of holds) {
            for (const drawn of ["turn", "frame"]) {
                const steps = hold[1].slice()
                if (drawn === "frame")
                    steps.splice(1, 0, ["frame"])
                made.push({ name: "list-tap-" + hold[0] + "-" + drawn, show: "card", steps: steps })
            }
        }
        for (const held of [["ctrl", Qt.ControlModifier], ["shift", Qt.ShiftModifier]])
            made.push({ name: "list-" + held[0] + "-double", show: "card",
                        steps: [["click", "card0", 0, { mods: held[1] }], ["click", "card0", 20, { mods: held[1] }]] })
        return made
    }

    /// A finger's tap no part answering double-clicks took, then taps on a row 180 ms apart, each held 60 ms: the bare
    /// ground two pixels under the graph's last row and then two pixels inside its bottom edge (`graph`), the same
    /// under the left menu's last row (`nav`), and a row of a chip's card two pixels inside its right edge — the card's
    /// row takes the finger itself — and then the graph five pixels past that edge (`card`); one tap on the row
    /// (`miss`), or two (`miss-again`). Dealt in one turn (`turn`), with a frame drawn between the taps (`frame`), or
    /// with the window held still past the interval between them (`held`), the taps' own times kept.
    readonly property var missCases: {
        const made = []
        const tap = (spot, ms, dy) => ["touch", spot, ms, { held: 60, dy: dy }]
        const paths = [["graph", "", tap("row7-foot", 0, 3), ms => tap("row7-foot", ms, -1)],
                       ["nav", "", tap("navLast-foot", 0, 3), ms => tap("navLast-foot", ms, -1)],
                       ["card", "card", tap("card0-right", 0, 0), ms => tap("beside-card", ms, 0)]]
        const between = { "turn": [], "frame": [["frame"]], "held": [["hold", cases.interval + 100]] }
        for (const path of paths) {
            for (const drawn of ["turn", "frame", "held"]) {
                const show = path[1] === "" ? undefined : path[1]
                const once = [path[2]].concat(between[drawn], [path[3](180)])
                made.push({ name: path[0] + "-miss-" + drawn, show: show, steps: once },
                          { name: path[0] + "-miss-again-" + drawn, show: show,
                            steps: once.concat(between[drawn], [path[3](360)]) })
            }
        }
        return made
    }

    /// Taps over HEAD's stand-in, each held 60 ms, 300 ms apart, the first a tap no row takes: on the boundary between
    /// the graph column and the message column, then the stand-in four pixels right of it, then the row the stand-in
    /// left there (`pin-after-divider`); on the bare ground two pixels under the last row, then the stand-in over that
    /// row two pixels inside its edge, then the row (`pin-after-ground`). Dealt in one turn (`turn`), with a frame
    /// drawn between the taps (`frame`), with the window held still past the interval between them (`held`), or the
    /// last once the hush's own timer has run out (`late`), the taps' own times kept; a fourth tap on the row 300 ms
    /// after the third (`-then`); and the last made the interval after the stand-in's, dealt in one turn
    /// (`pin-after-divider-apart`).
    readonly property var pinAfterCases: {
        const made = []
        const tap = (spot, ms, opts) => ["touch", spot, ms, Object.assign({ held: 60 }, opts)]
        const paths = [["pin-after-divider", "pin", "divider", {}, { dx: 4 }],
                       ["pin-after-ground", "pinLast", "row7-foot", { dy: 3 }, { dy: -1 }]]
        const between = { "turn": [[], []], "frame": [[["frame"]], [["frame"]]],
                          "held": [[["hold", cases.interval + 100]], [["hold", cases.interval + 100]]],
                          "late": [[], [["wait", "hush"]]] }
        for (const path of paths) {
            for (const drawn of ["turn", "frame", "held", "late"]) {
                const steps = [tap(path[2], 0, path[3])].concat(between[drawn][0], [tap(path[2], 300, path[4])],
                                                                 between[drawn][1], [tap(path[2], 600, path[4])])
                made.push({ name: path[0] + "-" + drawn, show: path[1], steps: steps })
            }
        }
        for (const drawn of ["turn", "frame"]) {
            const steps = made.find(c => c.name === "pin-after-divider-" + drawn).steps
            made.push({ name: "pin-after-divider-" + drawn + "-then", show: "pin",
                        steps: steps.concat(between[drawn][1], [tap("divider", 900, { dx: 4 })]) })
        }
        made.push({ name: "pin-after-divider-apart", show: "pin",
                    steps: [tap("divider", 0, {}), tap("divider", 300, { dx: 4 }),
                            tap("divider", 300 + cases.interval, { dx: 4 })] })
        return made
    }
    /// Taps across the boundary between the graph column and the message column, each held 60 ms, 180 ms apart: the row
    /// four pixels right of it, the boundary, the row again (`divider-between`), and a fourth tap on the row
    /// (`divider-between-then`). Dealt in one turn (`turn`), with a frame drawn between the taps (`frame`), with the
    /// window held still past the interval between them (`held`), or the taps after the boundary's once the graph's own
    /// double-click window has run out (`late`), the taps' own times kept; and two taps on the boundary itself
    /// (`divider-taps`). And a mouse's double-click begun on the boundary, its second press 100 ms in carried four
    /// pixels off the boundary's middle — two past its edge, inside the double-click distance — onto the row beside it,
    /// the message's side (`right`) or the lanes' (`left`), dealt in one turn (`turn`) or with the window held still
    /// past the interval before it (`held`); then a double-click of the row's own after the interval
    /// (`divider-drift-…-then`). And the other way round: a mouse's double-click begun on the row four pixels off the
    /// boundary's middle, its second press 100 ms in on the boundary (`divider-onto-…`), dealt alike; then a
    /// double-click of the boundary's own after the interval (`divider-onto-…-then`).
    readonly property var dividerCases: {
        const made = []
        const tap = (ms, dx) => ["touch", "divider", ms, { held: 60, dx: dx }]
        const between = { "turn": [[], [], []], "frame": [[["frame"]], [["frame"]], [["frame"]]],
                          "held": [[["hold", cases.interval + 100]], [["hold", cases.interval + 100]],
                                   [["hold", cases.interval + 100]]],
                          "late": [[], [["wait", "graphGuard"]], []] }
        for (const drawn of ["turn", "frame", "held", "late"]) {
            const three = [tap(0, 4)].concat(between[drawn][0], [tap(180, 0)], between[drawn][1], [tap(360, 4)])
            made.push({ name: "divider-between-" + drawn, steps: three },
                      { name: "divider-between-" + drawn + "-then",
                        steps: three.concat(between[drawn][2], [tap(540, 4)]) })
        }
        made.push({ name: "divider-taps", steps: [tap(0, 0), tap(180, 0)] })
        for (const side of [["right", 4], ["left", -4]]) {
            for (const drawn of [["turn", []], ["held", [["hold", cases.interval + 100]]]]) {
                const drift = [["click", "divider", 0]].concat(drawn[1], [["click", "divider", 100, { dx: side[1] }]])
                const name = "divider-drift-" + side[0] + "-" + drawn[0]
                const again = 100 + cases.interval + 1
                made.push({ name: name, steps: drift },
                          { name: name + "-then", steps: drift.concat([["click", "divider", again, { dx: side[1] }],
                                                                       ["click", "divider", again + 20,
                                                                        { dx: side[1] }]]) })
                const onto = [["click", "divider", 0, { dx: side[1] }]].concat(drawn[1], [["click", "divider", 100]])
                const ontoName = "divider-onto-" + side[0] + "-" + drawn[0]
                made.push({ name: ontoName, steps: onto },
                          { name: ontoName + "-then", steps: onto.concat([["click", "divider", again],
                                                                          ["click", "divider", again + 20]]) })
            }
        }
        return made
    }
    /// Two clicks on one target, the hand carried the double-click distance and ten pixels more between them, so no
    /// double-click: the second made inside the interval (`short`, half of it), at it (`edge`) or past it (`long`,
    /// 80 ms more), and dealt in one turn (`turn`) or with the window held still past the interval before it
    /// (`held`), the presses' own times kept; then the wait for a name, if one stands, run out. On a graph row
    /// (`row`), a left menu row (`nav`), which answers at the release, and a row of the chip's card (`card`); and
    /// on an open row, its line going somewhere first, which makes the row the one last clicked, then its own line
    /// (`line`).
    readonly property var floorCases: {
        const made = []
        const far = cases.distance + 10
        const gaps = { "short": Math.floor(cases.interval / 2), "edge": cases.interval, "long": cases.interval + 80 }
        for (const target of [["row", "", "row0", "graphRename"], ["nav", "", "nav", "navRename"],
                              ["card", "card", "card0", "graphRename"], ["line", "", "goes", "navRename", "open"]]) {
            for (const gap of ["short", "edge", "long"]) {
                for (const drawn of ["turn", "held"]) {
                    const at = gaps[gap]
                    const held = drawn === "held" ? [["hold", cases.interval + 100]] : []
                    // The second on the target itself, or on the row whose line the first went to.
                    const second = target[4] === undefined ? [target[2], { dx: far }] : [target[4], {}]
                    const steps = [["click", target[2], 0], ["move", second[0], Math.floor(at / 2), second[1]]]
                        .concat(held, [["click", second[0], at, second[1]], ["wait", target[3]]])
                    made.push({ name: target[0] + "-far-" + gap + "-" + drawn,
                                show: target[1] === "" ? undefined : target[1], steps: steps })
                }
            }
        }
        return made
    }
    /// A wait for a name — a row clicked again past the interval — and 60 ms after that click, before the wait runs
    /// out, a press on the other pane (`pane`), an arrow taking the history elsewhere (`key`), the history moving with
    /// no input of the hand's (`acted`), a letter's key, which moves nothing (`letter`), or Escape, which a shortcut of
    /// the window's takes, as a notice's does, so the press reaches no window (`shortcut`). Dealt in one turn (`turn`),
    /// or with the window held still past the interval after the second click (`held`), the wait's timer due by the
    /// time what comes between is dealt. On a graph row (`row`) and a left menu row (`nav`), which answers at the
    /// release; the wait left alone (`alone`); and a letter's key held down from before the second click, repeating in
    /// the wait (`repeat`).
    readonly property var waitCases: {
        const made = []
        const second = cases.interval + 100
        for (const target of [["row", "row0", "graphRename"], ["nav", "nav", "navRename"]]) {
            const twice = [["click", target[1], 0], ["click", target[1], second]]
            made.push({ name: target[0] + "-wait-alone", steps: twice.concat([["wait", target[2]]]) })
            made.push({ name: target[0] + "-wait-repeat",
                        steps: [["click", target[1], 0], ["letter", second - 40, "down"], ["click", target[1], second],
                                ["letter", second + 60, "repeat"], ["wait", target[2]]] })
            for (const between of [["pane", ["click", "pane", second + 60]], ["key", ["key", second + 60]],
                                   ["acted", ["acted"]], ["letter", ["letter", second + 60, "tap"]],
                                   ["shortcut", ["shortcut", second + 60]]]) {
                for (const drawn of [["turn", []], ["held", [["hold", cases.interval + 100]]]]) {
                    made.push({ name: target[0] + "-wait-" + between[0] + "-" + drawn[0],
                                steps: twice.concat(drawn[1], [between[1], ["wait", target[2]]]) })
                }
            }
        }
        return made
    }
    /// A click on a card's row carried along before it lets go, then a second where it let go 60 ms after: carried the
    /// drag threshold and 0.4 pixels more, which Qt Quick rounds to the threshold — a tap, and the two a double-tap
    /// (`under`) —, or 0.5 more, which it rounds past (`over`).
    readonly property var dragCases: {
        const made = []
        for (const past of [["under", 0.4], ["over", 0.5]]) {
            const dx = cases.dragDistance + past[1]
            made.push({ name: "card-carried-" + past[0], show: "card",
                        steps: [["down", "card0", 0], ["move", "card0", 20, { dx: dx }],
                                ["up", "card0", 40, { dx: dx }], ["click", "card0", 100, { dx: dx }]] })
        }
        return made
    }
    /// A double-click (`double`) and a double-tap (`tap`) on parts that go as they lead (the scene's `torn`): a row
    /// of the left menu in a seat that goes with it (`torn-row`), the line going nowhere an open row puts out, which
    /// goes as a box comes up on the row (`torn-line`), and another worktree's row of a graph in such a seat
    /// (`torn-carried`).
    readonly property var tornCases: {
        const made = []
        for (const target of [["torn-row", "torn"], ["torn-line", "tornLine"], ["torn-carried", "tornCarried"]]) {
            made.push({ name: target[0] + "-double", show: "torn",
                        steps: [["click", target[1], 0], ["click", target[1], 20]] },
                      { name: target[0] + "-tap", show: "torn",
                        steps: [["touch", target[1], 0], ["touch", target[1], 150]] })
        }
        return made
    }
}
