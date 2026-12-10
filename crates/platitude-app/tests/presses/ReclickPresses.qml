import QtQuick
import QtQuick.Controls.Fusion
import platitude
import platitude.ui
import platitude.ui.input
import QtQml.Models

// Clicks on the app's own rows under presses made at times of the run's own (`presses`, which says how and why not
// QML's `TestCase`): the graph's rows (`GraphList` of `GraphRowDelegate`s — a commit with a branch, another worktree's
// uncommitted row), the lane column's strip over them (`GraphLanePan`), HEAD's stand-in (`GraphHeadPin`), the card a
// chip unfolds into (`RefListPopup`) with the line under a name that goes elsewhere, the left menu's rows
// (`NavItemDelegate`, each surface with its `ReclickGesture`) and the lines an open one puts out (`NavRowFacts`), and
// the window's watcher (`FocusRelease`), wired as `Main`, `GraphPane` and `RowHoverHost` wire them, the uncommitted row
// and more commits below, the last with a branch over bare ground. A press goes in through the window system's road —
// Qt Gui reads it as a hand's, pairs it into a double-click as it does one, and sends its double-click event — unless a
// case sends it stamped to the window (`stamped`), past Qt Gui: no press there is ever half of a double-click. A case's
// inputs are dealt in one turn, however far apart they were made, unless it holds the window still (`hold`) or lets
// turns run until something has happened (`wait`).
Window {
    id: root
    width: 920
    height: 560
    visible: true

    /// The platform's double-click window, and how far a hand may move between its presses inside it.
    readonly property int interval: Application.styleHints.mouseDoubleClickInterval
    readonly property int distance: Application.styleHints.mouseDoubleClickDistance
    /// How far a finger's second tap may land from its first and still pair with it.
    readonly property int tapDistance: Application.styleHints.touchDoubleTapDistance

    /// Steps: `["click", spot, at, opts]` a press made `at` into the case and its release (`opts.held` later, 10 by
    /// default; `opts.mods` held; `opts.button`; `opts.stamped` for the stamped road; `opts.dx` / `opts.dy` pixels off
    /// the spot), `["down", spot, at, opts]` / `["up", spot, at, opts]` the two apart, `["move", spot, at, opts]` the
    /// hand carried there, `["touch", spot, at, opts]` a finger down and up there (`opts.dx` / `opts.dy` pixels off the
    /// spot; `opts.slide` pixels it is carried along before it lifts; `opts.held` ms down, 10 by default),
    /// `["fdown", spot, at]` a finger put down there, `["fmove", at, dx]` / `["fup", at, dx]` carried or lifted `dx`
    /// pixels sideways of where it went down, `["frame"]` turns run until a frame is drawn, `["run", spot]` a row
    /// clicked by a run, with no input behind it (`leftClick`), `["hold", ms]` the window held still, `["wait", what]`
    /// turns run until `what` (`waits`), `["key", at]` an arrow taking the history elsewhere, `["acted"]` the history
    /// moving with no input of the hand's, `["show", what]` what stands over the rows before the case's first press
    /// (`shows`). Each case says what the surfaces answered and, as cases of its own, how many double-click events Qt
    /// Gui sent, the graph's current row and the commit it last picked (`<name>/qt`), how many double-clicks Qt Quick
    /// made of a finger's taps (`<name>/tap`), and press by press (`pressed`): the earlier press of the case the app's
    /// clock paired it with as the hand's double-click's second, and the one it closes a double-click with on the parts
    /// where that is another, and what the surfaces answered from it until the next press, with the rename waits
    /// standing after it (`<name>/presses`), and the double-click events Qt sent with it, Qt Gui's and Qt Quick's
    /// (`<name>/qtpresses`).
    readonly property var cases: [
        // The graph's rows: two clicks made apart are two clicks however they are dealt; a double-click is one.
        { name: "row-apart", steps: [["click", "row0", 0], ["click", "row0", root.interval + 1]] },
        { name: "row-edge", steps: [["click", "row0", 0], ["click", "row0", root.interval]] },
        { name: "row-double", steps: [["click", "row0", 0], ["click", "row0", 20]] },
        { name: "row-double-late", steps: [["click", "row0", 0], ["hold", root.interval + 100],
                                            ["click", "row0", 20]] },
        { name: "row-apart-stamped", steps: [["click", "row0", 0, { stamped: true }],
                                              ["click", "row0", root.interval + 1, { stamped: true }]] },
        { name: "row-ctrl-double", steps: [["click", "row0", 0, { mods: Qt.ControlModifier }],
                                            ["click", "row0", 20, { mods: Qt.ControlModifier }]] },
        { name: "row-shift-double", steps: [["click", "row0", 0, { mods: Qt.ShiftModifier }],
                                             ["click", "row0", 20, { mods: Qt.ShiftModifier }]] },
        { name: "row-then-other", steps: [["click", "row0", 0], ["move", "row1", 10], ["click", "row1", 20]] },
        { name: "row-held-long", steps: [["click", "row0", 0, { held: 300 }], ["click", "row0", 350]] },
        // The lane column's strip hands each press to the row under it.
        { name: "lane-apart", steps: [["click", "lane0", 0], ["click", "lane0", root.interval + 1]] },
        { name: "lane-double", steps: [["click", "lane0", 0], ["click", "lane0", 20]] },
        { name: "lane-double-late", steps: [["click", "lane0", 0], ["hold", root.interval + 100],
                                             ["click", "lane0", 20]] },
        // The card's rows are the graph row's own target; its double-tap is counted release to release.
        { name: "card-double", show: "card", steps: [["click", "card0", 0],
                                                      ["click", "card0", 20]] },
        { name: "card-edge", show: "card", steps: [["click", "card0", 0],
                                                    ["click", "card0", root.interval]] },
        { name: "card-apart", show: "card", steps: [["click", "card0", 0],
                                                     ["click", "card0", root.interval + 1]] },
        { name: "card-first-held", show: "card",
          steps: [["click", "card0", 0, { held: 300 }],
                  ["click", "card0", root.interval - 50]] },
        { name: "card-second-held", show: "card",
          steps: [["click", "card0", 0],
                  ["click", "card0", root.interval - 50, { held: 300 }]] },
        // HEAD's stand-in goes at its press, its row brought on; the second press of that double-click lands on the
        // rows under it.
        { name: "pin-double", show: "pin", steps: [["click", "pin", 0], ["click", "pin", 20]] },
        { name: "pin-double-late", show: "pin", steps: [["click", "pin", 0], ["wait", "hush"],
                                                         ["click", "pin", 20]] },
        { name: "pin-apart", show: "pin", steps: [["click", "pin", 0], ["click", "pin", root.interval + 1]] },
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
                                                           ["click", "card0", root.interval + 1]] },
        // The line under a name in the card goes to the place it names, and the card goes with the click.
        { name: "mate-double", show: "mateCard", steps: [["click", "mate", 0], ["click", "mate", 20]] },
        { name: "mate-double-late", show: "mateCard", steps: [["click", "mate", 0], ["wait", "hush"],
                                                               ["click", "mate", 20]] },
        { name: "mate-apart", show: "mateCard", steps: [["click", "mate", 0], ["click", "mate", root.interval + 1]] },
        // The left menu's rows answer at the release, timed by their presses.
        { name: "nav-apart", steps: [["click", "nav", 0], ["click", "nav", root.interval + 1]] },
        { name: "nav-edge", steps: [["click", "nav", 0], ["click", "nav", root.interval]] },
        { name: "nav-double", steps: [["click", "nav", 0], ["click", "nav", 20]] },
        { name: "nav-double-late", steps: [["click", "nav", 0], ["hold", root.interval + 100], ["click", "nav", 20]] },
        { name: "nav-held-long", steps: [["click", "nav", 0, { held: root.interval + 50 }],
                                         ["click", "nav", root.interval + 100]] },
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
    ].concat(root.deviceCases, root.movedCases, root.unlabeledCases, root.wayCases, root.thirdCases, root.cardCases,
             root.factsCases, root.missCases)

    /// The lines an open row of the left menu puts out: one going somewhere of its own (`goes`), whose double-click is
    /// two presses of it and leads the row nowhere, and one going nowhere (`nowhere`), the row's own to click and
    /// double-click — by the mouse, and by a finger's taps.
    readonly property var factsCases: [
        { name: "facts-goes-double", steps: [["click", "goes", 0], ["click", "goes", 20]] },
        { name: "facts-goes-apart", steps: [["click", "goes", 0], ["click", "goes", root.interval + 1]] },
        { name: "facts-goes-taps", steps: [["touch", "goes", 0], ["touch", "goes", 60]] },
        { name: "facts-nowhere-double", steps: [["click", "nowhere", 0], ["click", "nowhere", 20]] },
        { name: "facts-nowhere-apart", steps: [["click", "nowhere", 0], ["click", "nowhere", root.interval + 1]] },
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
                                                       ["touch", "pin", 60, { dx: root.tapDistance }]] },
        { name: "pin-finger-late", show: "pin", steps: [["touch", "pin", 0], ["touch", "pin", root.interval]] },
        { name: "pin-finger-carried", show: "pin", steps: [["touch", "pin", 0, { slide: root.tapDistance }],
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
                                                           ["hold", root.interval + 100], ["click", "row1", 160]] },
        { name: "pin-moved-carried", show: "pin", steps: [["click", "pin", 0], ["move", "carried", 100],
                                                          ["click", "carried", 160]] },
        { name: "pin-moved-lane", show: "pin", steps: [["click", "pin", 0], ["move", "lane0", 100],
                                                       ["click", "lane0", 160]] },
        { name: "pin-within", show: "pin", steps: [["click", "pin", 0], ["move", "pin", 100, { dx: root.distance }],
                                                  ["click", "pin", 160, { dx: root.distance }]] },
        { name: "pin-beyond", show: "pin", steps: [["click", "pin", 0], ["move", "pin", 100, { dx: root.distance + 1 }],
                                                  ["click", "pin", 160, { dx: root.distance + 1 }]] },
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
                                                ["hold", root.interval + 100], ["click", "row4", 20]] },
        { name: "unlabeled-other-guard", steps: [["click", "row3", 0], ["wait", "graphGuard"], ["move", "row4", 100],
                                                 ["click", "row4", 160]] },
        { name: "unlabeled-other-apart", steps: [["click", "row3", 0], ["click", "row4", root.interval + 1]] },
        { name: "unlabeled-other-ctrl", steps: [["click", "row3", 0], ["move", "row4", 10],
                                                ["click", "row4", 20, { mods: Qt.ControlModifier }]] },
        { name: "unlabeled-edge", steps: [["click", "row3-foot", 0], ["click", "row4-head", 20]] },
        { name: "unlabeled-edge-held", steps: [["click", "row3-foot", 0], ["hold", root.interval + 100],
                                               ["click", "row4-head", 20]] },
        // A finger's taps across that edge, each held 60 ms: dealt in one turn, with a frame drawn between them, or
        // with the window held still past the interval between them.
        { name: "unlabeled-edge-taps", steps: [["touch", "row3-foot", 0, { held: 60 }],
                                               ["touch", "row4-head", 180, { held: 60 }]] },
        { name: "unlabeled-edge-taps-frame", steps: [["touch", "row3-foot", 0, { held: 60 }], ["frame"],
                                                     ["touch", "row4-head", 180, { held: 60 }]] },
        { name: "unlabeled-edge-taps-held", steps: [["touch", "row3-foot", 0, { held: 60 }],
                                                    ["hold", root.interval + 100],
                                                    ["touch", "row4-head", 180, { held: 60 }]] },
        { name: "unlabeled-run", steps: [["run", "row3"], ["run", "row4"]] },
        { name: "unlabeled-same", steps: [["click", "row3", 0], ["click", "row3", 20]] },
        { name: "unlabeled-same-run", steps: [["run", "row3"], ["run", "row3"]] },
        { name: "unlabeled-same-apart", steps: [["click", "row3", 0], ["click", "row3", root.interval + 1]] },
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
    /// a double-tap off; `late`, the tap dealt once the hush's own timer has run out; `double`, after the way back a
    /// double-tap of the hand's, the tap at 230 ms and one at 385 ms — the pair Qt Quick, which paired the first tap
    /// with the one at 230 ms where it was dealt no move away, has no tap left for. Each target over the rows — the
    /// stand-in over a commit's row or another worktree's, its card, the line under a name — and the rows themselves
    /// and their lane strip, a row of the left menu, which answers at the release, the line going nowhere an open one
    /// puts out (`facts`), and a row of the chip's own card (`list`), whose double-tap is its handler's.
    readonly property var wayCases: {
        const made = []
        const far = root.tapDistance + 10
        const ways = {
            "near": [["fmove", 70, Math.floor(root.tapDistance / 2)], ["fup", 145, Math.floor(root.tapDistance / 2)]],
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
                        steps.splice(1, 0, ["frame"])
                    const first = [["fdown", target[2], 0]].concat(steps, [["touch", target[2], 230]])
                    made.push({ name: target[0] + "-finger-" + way + "-" + drawn, show: show, steps: first })
                    if (way === "back")
                        made.push({ name: target[0] + "-finger-back-" + drawn + "-double", show: show,
                                    steps: first.concat([["touch", target[2], 385]]) })
                }
            }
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
        const between = { "turn": [], "frame": [["frame"]], "held": [["hold", root.interval + 100]] }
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

    /// What stands over the rows for a case, and how each spot is found (window coordinates).
    readonly property var shows: ["card", "pin", "pinCarried", "pinCard", "mateCard"]

    property int at: -1
    property var left: []
    property real start: 0
    property bool ran: false
    /// What the surfaces answered in the case under way.
    property int selected: 0
    property int switched: 0
    property int opened: 0
    property int picked: 0
    property int chose: 0
    property int followed: 0
    property int navClicks: 0
    property int navGone: 0
    property int pinPresses: 0
    /// The commit the graph last picked, and the double-click events Qt Gui and Qt Quick had sent as the case began.
    property string pickedOid: ""
    property int doublesBefore: 0
    property int tapsBefore: 0
    /// Where a hand's spot was last found: a spot on something the case takes away is pressed where it stood.
    property var spots: ({})
    /// The hand's presses in the case under way, each as a step put it in: the press it was dealt as, the earlier
    /// press the app's clock paired it with (`PressHand.stepPartner`), and what had been answered as it went in.
    property var pressed: []

    readonly property bool shown: root.active && root.contentItem.width > 0 && root.contentItem.height > 0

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

    /// A commit's record as the model hands one over.
    function commit(n, labels) {
        return {
            "oid_hex": "c" + n + "00000000000000000000000000000000000000", "author": "someone",
            "author_time": 1700000000 + n, "subject": "commit " + n, "body": "", "node_lane": 0, "node_color": 0,
            "avatar": 0, "avatar_url": "", "co_authors": [], "geometry": [], "labels": labels, "stash_ref": "",
            "matched": false
        }
    }
    function chip(kind, name, marks) {
        return Object.assign({ "kind": kind, "name": name, "isHead": false, "hasRemote": false, "hasPr": false,
                               "here": true, "held": false, "locked": false, "home": false, "remote": "",
                               "key": kind + ":" + name },
                             marks === undefined ? {} : marks)
    }
    /// The graph's rows: a commit with a branch, a commit with another, another worktree's uncommitted row, more
    /// commits, and a branch on the last, with bare ground under it.
    readonly property var graphRows: {
        const rows = [root.commit(0, [root.chip("branch", "topic")]), root.commit(1, [root.chip("branch", "other")]),
                      Object.assign(root.commit(2, []), { "oid_hex": "", "subject": "" })]
        for (let n = 3; n < 7; n++)
            rows.push(root.commit(n, []))
        rows.push(root.commit(7, [root.chip("branch", "last")]))
        return rows
    }
    /// The graph's model: the rows, and what the rows and the list ask of the model besides — a `DelegateModel`, which
    /// carries both (an array handed to the list straight would lose all but the rows). Its delegate is the list's own.
    DelegateModel {
        id: graphModel
        property int headRow: -1
        property var goneChips: []
        property bool provisionalOn: false
        property int provisionalFirst: -1
        property int provisionalLast: -1
        property int provisionalRevision: 0
        property int carriedRevision: 0
        property bool growing: false
        property bool truncated: false
        property int walkedTotal: root.graphRows.length
        property int windowStep: 0
        property var tailGeometry: []
        property bool tailMatched: false
        signal statsChanged()
        function carriedAt(i) {
            return i === 2 ? { "path": "C:/trees/other", "name": "other", "tally": undefined } : undefined
        }
        function provisionalMenuShutAt(i) {
            return false
        }
        function growWindow() {}
        model: root.graphRows
        delegate: GraphRowDelegate {}
    }

    /// The middle of row `i`'s words, of its lane strip, of the stand-in, of a card row, of the line under one.
    function spot(name) {
        // `rowN`, its foot (`rowN-foot`, its last line of pixels) or its head (`rowN-head`, its first).
        const rowSpot = /^row(\d)(-foot|-head)?$/.exec(name)
        if (rowSpot !== null || name === "carried") {
            const i = rowSpot !== null ? Number(rowSpot[1]) : 2
            graph.forceLayout()
            const row = graph.itemAtIndex(i)
            const edge = rowSpot === null ? undefined : rowSpot[2]
            const y = edge === "-foot" ? row.height - 1 : edge === "-head" ? 0 : row.height / 2
            return row.mapToItem(null, columns.labelW + columns.graphColW + 60, y)
        }
        if (name === "lane0") {
            graph.forceLayout()
            const row = graph.itemAtIndex(0)
            return row.mapToItem(null, columns.labelW + 10, row.height / 2)
        }
        if (name === "pin")
            return pinHolder.visible ? root.pinSpot() : root.spots.pin
        if (name === "card0-right" || name === "beside-card") {
            if (!card.visible)
                return root.spots[name]
            const row = card.rowAt(0)
            return row.mapToItem(null, name === "card0-right" ? row.width - 2 : row.width + 5, Theme.rowHeight / 2)
        }
        if (name === "card0" || name === "card1") {
            if (!card.visible)
                return root.spots[name]
            const row = card.rowAt(name === "card0" ? 0 : 1)
            return row.mapToItem(null, 30, Theme.rowHeight / 2)
        }
        if (name === "mate") {
            if (!card.visible)
                return root.spots.mate
            const chip = card.rowAt(0).chip
            return chip.mapToItem(null, chip.width / 2, chip.height - chip.mateRoom / 2 - Theme.borderWidth)
        }
        if (name === "nav" || name === "nav2") {
            const row = name === "nav" ? nav : nav2
            return row.mapToItem(null, 40, row.height / 2)
        }
        // The left menu's last row, its last line of pixels.
        if (name === "navLast-foot")
            return navLast.mapToItem(null, 40, navLast.height - 1)
        if (name === "goes" || name === "nowhere") {
            // Past the line's words, far enough from its end for a finger carried along it past the tap distance:
            // a carry takes none of the words, as a sweep would.
            const lines = navOpen.factsItem
            const words = lines.lineWordsMiddle(name === "goes" ? 1 : 0)
            return lines.mapToItem(null, lines.width - root.tapDistance - 20, words.y)
        }
        return pane.mapToItem(null, pane.width / 2, pane.height / 2)
    }
    function pinSpot() {
        return pin.mapToItem(null, columns.labelW + columns.graphColW + 60, pin.rowY + Theme.graphRowHeight / 2)
    }

    function nextCase() {
        root.at += 1
        if (root.at >= root.cases.length) {
            Qt.quit()
            return
        }
        const c = root.cases[root.at]
        root.selected = 0
        root.switched = 0
        root.opened = 0
        root.picked = 0
        root.chose = 0
        root.followed = 0
        root.navClicks = 0
        root.navGone = 0
        root.pinPresses = 0
        root.pressed = []
        root.pickedOid = ""
        root.doublesBefore = hand.doubles()
        root.tapsBefore = hand.fingerDoubles()
        graph.currentIndex = -1
        graph.forgetClicks()
        graph.reclick.broken = false
        navGesture.forget()
        navGesture.broken = false
        root.left = c.steps.slice()
        // Far from every other case's presses: Qt Gui pairs presses by time alone, whatever case they came from.
        root.start = 100000 * (root.at + 1)
        root.showFor(c.show === undefined ? "" : c.show, () => {
            // Every spot found while what the case takes away still stands.
            const found = {}
            for (const name of ["pin", "card0", "card1", "mate", "card0-right", "beside-card"])
                found[name] = root.visibleSpot(name)
            root.spots = found
            root.nextStep()
        })
    }
    function visibleSpot(name) {
        if (name === "pin")
            return pinHolder.visible ? root.pinSpot() : Qt.point(-1, -1)
        return card.visible ? root.spot(name) : Qt.point(-1, -1)
    }
    /// Puts up what the case wants over the rows, and nothing else, then goes on.
    function showFor(what, then) {
        pinHolder.visible = what === "pin" || what === "pinCarried" || what === "pinCard"
        pinHolder.over = what === "pinCarried" ? 2 : 0
        const wantCard = what === "card" || what === "pinCard" || what === "mateCard"
        card.onStandIn = what === "pinCard"
        card.mates = what === "mateCard" ? [root.mateGoing, null] : []
        if (!wantCard) {
            card.close()
            root.whenSo(card, "visibleChanged", () => !card.visible, then)
            return
        }
        card.close()
        root.whenSo(card, "visibleChanged", () => !card.visible, () => {
            const anchor = graph.itemAtIndex(0).mapToItem(graphArea, columns.labelW / 2, 0)
            card.x = anchor.x
            card.y = anchor.y
            card.listRoom = graphArea.height
            card.layOutRows()
            card.open()
            root.whenSo(card, "openedChanged", () => card.opened, then)
        })
    }
    readonly property var mateGoing: ({ "mark": "branch", "markTint": Theme.accent, "text": "main",
                                        "tone": Theme.textSecondary, "note": "", "to": { "key": "branch:main",
                                                                                          "oid": "abc" } })

    function nextStep() {
        while (root.left.length > 0) {
            const step = root.left.shift()
            const kind = step[0]
            if (kind === "wait") {
                root.waitFor(step[1])
                return
            }
            if (kind === "frame") {
                root.frameThen(() => root.nextStep())
                return
            }
            if (kind === "hold")
                hand.hold(step[1])
            else if (kind === "key")
                root.keyAt(root.start + step[1])
            else if (kind === "acted")
                Hand.acted()
            else if (kind === "run")
                root.runClick(step[1])
            else if (kind === "touch")
                root.pressing(() => root.touchAt(step[1], root.start + step[2], step[3] === undefined ? {} : step[3]))
            else if (kind === "fdown")
                root.pressing(() => root.fingerDown(step[1], root.start + step[2]))
            else if (kind === "fmove" || kind === "fup")
                root.fingerTo(kind === "fup", root.start + step[1], step[2])
            else if (kind === "click" || kind === "down")
                root.pressing(() => root.put(kind, step[1], root.start + step[2], step[3] === undefined ? {} : step[3]))
            else
                root.put(kind, step[1], root.start + step[2], step[3] === undefined ? {} : step[3])
        }
        root.sayCase()
    }
    /// What the surfaces have answered so far, the double-click events Qt has sent, and the rename waits standing.
    function answers() {
        return { "selected": root.selected, "switched": root.switched, "opened": root.opened, "picked": root.picked,
                 "chose": root.chose, "followed": root.followed, "nav": root.navClicks, "navGone": root.navGone,
                 "pin": root.pinPresses, "qt": hand.doubles() + hand.fingerDoubles(),
                 "graphArmed": graph.renameWaiting, "navArmed": navGesture.armed }
    }
    /// A step that presses (`put`), kept among the case's presses.
    function pressing(put) {
        const before = root.answers()
        put()
        root.pressed = root.pressed.concat([{ "before": before, "press": hand.stepPress(),
                                              "partner": hand.stepPartner(), "closes": hand.stepCloses() }])
    }
    /// Each press of the case: the press it was paired with (its place in the case, `-` for none) — and after a `/`
    /// the one it closes a double-click with on the parts, where that is another (`InputTimes.closesDouble`) — and
    /// what was answered from it until the next, the waits standing after it; and the double-click events Qt sent with
    /// it.
    function sayPresses(name) {
        const end = root.answers()
        const said = []
        const qt = []
        for (let i = 0; i < root.pressed.length; i++) {
            const press = root.pressed[i]
            const after = i + 1 < root.pressed.length ? root.pressed[i + 1].before : end
            const placeOf = earlier => {
                const at = root.pressed.findIndex(other => other.press === earlier)
                return earlier < 0 ? "-" : at < 0 ? "?" : String(at + 1)
            }
            const words = [placeOf(press.partner) + (press.closes === press.partner ? "" : "/" + placeOf(press.closes))]
            for (const what of ["selected", "switched", "opened", "picked", "chose", "followed", "nav", "navGone",
                                "pin"]) {
                const made = after[what] - press.before[what]
                if (made !== 0)
                    words.push(made === 1 ? what : what + ":" + made)
            }
            for (const what of ["graphArmed", "navArmed"]) {
                if (after[what])
                    words.push(what)
            }
            said.push((i + 1) + "[" + words.join(" ") + "]")
            qt.push((i + 1) + "[" + (after.qt - press.before.qt) + "]")
        }
        hand.say(name + "/presses", said.join(" "))
        hand.say(name + "/qtpresses", qt.join(" "))
    }
    /// `hush`: the hush's own timer has run out — what a second press dealt after it meets. `graphGuard` /
    /// `navGuard`: the double-click window a click opened has closed by its timer, as a while later.
    function waitFor(what) {
        const gesture = what === "navGuard" ? navGesture : graph.reclick
        const signal = what === "hush" ? "hushedChanged" : "guardedChanged"
        const over = what === "hush" ? () => !gesture.hushed : () => !gesture.guarded
        // The steps go on once the change is told, not inside its telling: a press there restarts the timer whose
        // stop is being told, under the binding still being written (a binding loop on `guarded`).
        root.whenSo(gesture, signal, over, () => Qt.callLater(root.nextStep))
    }
    function put(kind, name, made, opts) {
        const p = root.spot(name)
        const x = Math.round(p.x) + (opts.dx === undefined ? 0 : opts.dx)
        const y = Math.round(p.y) + (opts.dy === undefined ? 0 : opts.dy)
        const button = opts.button === undefined ? Qt.LeftButton : opts.button
        const mods = opts.mods === undefined ? 0 : opts.mods
        const held = opts.held === undefined ? 10 : opts.held
        if (kind === "move") {
            hand.systemMove(x, y, made, 0)
            return
        }
        if (kind === "click" || kind === "down") {
            if (opts.stamped)
                hand.pressWith(x, y, made, button, mods)
            else
                hand.systemPress(x, y, made, button, mods)
        }
        if (kind === "click" || kind === "up") {
            const at = kind === "click" ? made + held : made
            if (opts.stamped)
                hand.releaseWith(x, y, at, button, mods)
            else
                hand.systemRelease(x, y, at, button, mods)
        }
    }
    function touchAt(name, made, opts) {
        const p = root.spot(name)
        const x = Math.round(p.x) + (opts.dx === undefined ? 0 : opts.dx)
        const y = Math.round(p.y) + (opts.dy === undefined ? 0 : opts.dy)
        hand.touch(true, x, y, made)
        // Carried along before it lifts.
        const liftX = x + (opts.slide === undefined ? 0 : opts.slide)
        if (liftX !== x)
            hand.slide(liftX, y, made + 5)
        hand.touch(false, liftX, y, made + (opts.held === undefined ? 10 : opts.held))
    }
    /// Where the finger down went down: its way is counted from there, sideways, whatever a frame lays out anew.
    property point fingerAt: Qt.point(0, 0)
    function fingerDown(name, made) {
        const p = root.spot(name)
        root.fingerAt = Qt.point(Math.round(p.x), Math.round(p.y))
        hand.touch(true, root.fingerAt.x, root.fingerAt.y, made)
    }
    /// The finger down carried `dx` pixels sideways of where it went down, or lifted there.
    function fingerTo(lift, made, dx) {
        if (lift)
            hand.touch(false, root.fingerAt.x + dx, root.fingerAt.y, made)
        else
            hand.slide(root.fingerAt.x + dx, root.fingerAt.y, made)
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
    /// A graph row clicked as a run clicks one: its handler called, nothing dealt.
    function runClick(name) {
        graph.forceLayout()
        graph.itemAtIndex(Number(/^row(\d)$/.exec(name)[1])).leftClick(Qt.NoModifier)
    }
    function keyAt(made) {
        walker.forceActiveFocus()
        hand.key(true, Qt.Key_Down, made, 0, 0, false)
        hand.key(false, Qt.Key_Down, made + 10, 0, 0, false)
    }
    function sayCase() {
        const c = root.cases[root.at]
        hand.say(c.name, "selected[" + root.selected + "] switched[" + root.switched + "] opened[" + root.opened
                 + "] picked[" + root.picked + "] chose[" + root.chose + "] followed[" + root.followed
                 + "] pin[" + root.pinPresses + "] graphArmed[" + (graph.renameWaiting ? 1 : 0)
                 + "] nav[" + root.navClicks
                 + "] navGone[" + root.navGone + "] navArmed[" + (navGesture.armed ? 1 : 0) + "]")
        hand.say(c.name + "/qt", "double[" + (hand.doubles() - root.doublesBefore) + "] row[" + graph.currentIndex
                 + "] oid[" + root.pickedOid.slice(0, 2) + "]")
        // The double-clicks Qt Quick made of a finger's taps, which no window is sent.
        hand.say(c.name + "/tap", "tap[" + (hand.fingerDoubles() - root.tapsBefore) + "]")
        // Whether the open row's spots are on the lines they are named after.
        if (c.steps.some(step => step[1] === "goes" || step[1] === "nowhere"))
            hand.say(c.name + "/facts", "goes[" + root.goesFrom("goes") + "] nowhere[" + root.goesFrom("nowhere") + "]")
        root.sayPresses(c.name)
        Qt.callLater(root.nextCase)
    }
    function runAll() {
        root.ran = true
        // The open row reads its lines as it opens on a hand's rest, which no case makes: read once, laid out by the
        // frame after.
        navOpen.gatherFacts()
        root.frameThen(() => root.nextCase())
    }
    /// Whether a press at that spot of the open row's lines goes somewhere of its own.
    function goesFrom(name) {
        const p = root.spot(name)
        const lines = navOpen.factsItem
        return lines.goesAt(lines.mapFromItem(null, p.x, p.y)) !== null
    }

    onShownChanged: {
        if (root.shown && !root.ran)
            root.runAll()
    }

    PressHand {
        id: hand
    }

    // As `Main`: the window's watcher tells `Hand`.
    FocusRelease {
        window: root
        tellsHand: true
        onPressedAnywhere: Hand.acted()
    }
    /// Where the arrows take the history, as `RepoPage.activateRow` does: the landing tells `Hand`.
    Item {
        id: walker
        Keys.onPressed: event => {
            if (event.key === Qt.Key_Down)
                Hand.acted()
        }
    }

    /// The graph pane's columns, its dividers and its hand, as `GraphPane` hands them to the list: the lanes wider
    /// than their column, so the strip over them stands.
    QtObject {
        id: columns
        property real labelW: 160
        property real graphColW: 80
        property real graphFullW: 160
        property real graphX: 0
        property real graphXMax: 80
        property real laneBarRoom: 0
        property bool graphColWFixed: true
        property real graphColWMin: 80
        property real graphColWMax: 80
        property real labelColWMin: 160
        property real labelColWMax: 160
        property real graphColWManual: 80
        property real labelWManual: 160
        function revealLane(lane) {}
        function panTo(x) {}
    }
    GraphColumnDividers {
        id: dividers
        blank: true
        columns: columns
    }
    HandWatch {
        id: graphHand
    }
    QtObject {
        id: worktree
        property int wipAdded: 1
        property int wipModified: 0
        property int wipDeleted: 0
        property int wipRenamed: 0
        property int wipCopied: 0
        property int conflictCount: 0
    }

    Item {
        id: graphArea
        width: 600
        height: 300

        GraphList {
            id: graph
            anchors.fill: parent
            graphModel: graphModel
            worktree: worktree
            columns: columns
            dividers: dividers
            hand: graphHand
            onRowSelected: (oidHex, index, modifiers) => {
                root.selected += 1
                root.pickedOid = oidHex
            }
            onRowSwitchRequested: root.switched += 1
            onCarriedOpenRequested: root.opened += 1
        }
        GraphLanePan {
            columns: columns
            view: graph
        }
        // HEAD's stand-in, standing over row `over` with its row out of sight, as it stands at the list's edge; it
        // goes once pressed, as its row comes on (`GraphPane.pinPressed`).
        Item {
            id: pinHolder
            property int over: 0
            width: graphArea.width
            height: graphArea.height
            visible: false
            y: {
                const row = graph.itemAtIndex(pinHolder.over)
                return row ? row.mapToItem(graphArea, 0, 0).y - pin.rowY : 0
            }
            Item {
                id: pinView
                width: graphArea.width
                height: graphArea.height
                property real originY: 0
                property real contentY: 50 * Theme.graphRowHeight
                property real topMargin: 0
                property int currentIndex: -1
                property bool findOn: false
                property var dividers: dividers
            }
            QtObject {
                id: pinModel
                signal statsChanged()
                property int headRow: 40
                property string headRowOid: "a".repeat(40)
                property var headLabels: [root.chip("branch", "main", { "isHead": true })]
                property var goneChips: []
                property bool provisionalOn: false
                property int headColor: 0
                property bool headMatched: true
                property var headGeometry: []
                property int headLane: 0
                property int headAvatar: 0x7fff
                property string headAvatarUrl: ""
                property string headSubject: "the commit HEAD names"
            }
            HandWatch {
                id: pinHand
            }
            GraphHeadPin {
                id: pin
                graphModel: pinModel
                view: pinView
                labelWidth: columns.labelW
                graphColWidth: columns.graphColW
                graphFullWidth: columns.graphFullW
                graphXOffset: 0
                barRoom: 0
                hand: pinHand
                listKey: ""
                // As `GraphPane` wires it.
                onActivated: (row, modifiers) => {
                    graph.pressTaken()
                    root.pinPressed()
                }
            }
        }

        RefListPopup {
            id: card
            records: [root.chip("branch", "topic"), root.chip("tag", "v1")]
            chipRoom: 300
            rowClicks: rowClicks
            rowOid: root.graphRows[0].oid_hex
            onPicked: root.picked += 1
            onChose: root.chose += 1
            onStandInPressed: modifiers => root.pinPressed()
            // As `RowHoverHost` wires it.
            onFollowed: to => {
                graph.hushClicks()
                root.followed += 1
            }
        }
    }
    /// What `GraphPane.pinPressed` does to the rows: the rest of the gesture is not theirs, and the stand-in goes.
    function pinPressed() {
        root.pinPresses += 1
        graph.hushClicks()
        pinHolder.visible = false
    }
    /// How the graph's rows answer a click, for the card that stands on them (`GraphPane`).
    QtObject {
        id: rowClicks
        readonly property bool rowClickGuarded: graph.clickGuarded
        function noteRowClick(oidHex, chip) {
            return graph.noteClick(oidHex, chip)
        }
        function dropRowRename() {
            graph.dropRename()
        }
        function rowRenameArmed(chip) {
            return graph.renameArmed(chip)
        }
        function heldRowClick(oidHex, modifiers) {
            root.selected += 1
        }
    }

    // The left menu: three rows of one section, sharing the sidebar's gesture.
    ReclickGesture {
        id: navGesture
    }
    HandWatch {
        id: navHand
    }
    Column {
        x: 640
        y: 20
        width: 260
        NavItemDelegate {
            id: nav
            index: 0
            name: "main"
            full: "main"
            oid_hex: "b".repeat(40)
            change: ""
            bucket: ""
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: false
            has_pr: false
            depth: 0
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            listWidth: 260
            height: Theme.rowHeight
            paneHand: navHand
            kindHint: "branch"
            rowKey: "branch|main"
            reclick: navGesture
            onRowClicked: root.navClicks += 1
            onActivateRequested: root.navGone += 1
        }
        NavItemDelegate {
            id: nav2
            index: 1
            name: "side"
            full: "side"
            oid_hex: "d".repeat(40)
            change: ""
            bucket: ""
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: false
            has_pr: false
            depth: 0
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            listWidth: 260
            height: Theme.rowHeight
            paneHand: navHand
            kindHint: "branch"
            rowKey: "branch|side"
            reclick: navGesture
        }
        // The section's last row, bare ground under it.
        NavItemDelegate {
            id: navLast
            index: 2
            name: "last"
            full: "last"
            oid_hex: "9".repeat(40)
            change: ""
            bucket: ""
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: false
            has_pr: false
            depth: 0
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            listWidth: 260
            height: Theme.rowHeight
            paneHand: navHand
            kindHint: "branch"
            rowKey: "branch|last"
            reclick: navGesture
            onRowClicked: root.navClicks += 1
            onActivateRequested: root.navGone += 1
        }
    }
    // A third row of that section, open (`openKey`), with its lines under it (`NavRowFacts`): the worktree holding the
    // branch, which goes nowhere, and the reading the branch is measured against, which goes to that reading's commit.
    // Its models answer what the lines and the row's click ask of them (`NavFacts.answers`,
    // `NavItemDelegate.renameNames`).
    NavItemDelegate {
        id: navOpen
        x: 640
        y: 430
        width: 260
        index: 2
        name: "open"
        full: "open"
        oid_hex: "f".repeat(40)
        change: ""
        bucket: ""
        orig_path: ""
        orig_name: ""
        is_head: false
        has_remote: false
        only_remote: false
        has_pr: false
        depth: 0
        folder: false
        eol_mark: false
        counts: ({ "ahead": 0, "behind": 0, "level": true })
        listWidth: 260
        paneHand: navHand
        kindHint: "branch"
        rowKey: "branch|open"
        opensFacts: true
        openKey: "branch|open"
        reclick: navGesture
        sectionModel: QtObject {
            function readingOf(name) {
                return { "upstream": "origin/open", "gone": false, "upstreamHere": false,
                         "upstreamOid": "e".repeat(40) }
            }
            function branchThereWhy(kind, full) {
                return ""
            }
        }
        worktreesModel: QtObject {
            readonly property string homeBranch: ""
            function worktreeHolding(name) {
                return "C:/trees/open"
            }
            function headOfWorktree(path) {
                return ""
            }
        }
        onRowClicked: root.navClicks += 1
        onActivateRequested: root.navGone += 1
        onFactsFollowed: root.followed += 1
    }
    /// Another pane beside them, which takes its presses.
    MouseArea {
        id: pane
        x: 640
        y: 300
        width: 260
        height: 120
    }
}
