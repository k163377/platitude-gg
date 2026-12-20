pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui

/// The gesture that names a graph row: the two clicks at a row, the same pair put in through the strip over the lane
/// column, the pair with a press elsewhere and a step through the history between them, and the pair (with the
/// double-clicks that move beside it — to a branch, or to the worktree holding one) put in at a row of the card a chip
/// unfolds into; and the name a row with no branch is given — asked in the bar over the graph by its double-click or
/// by the commit menu's `Create branch here…`.
AutoActPart {
    id: acts

    function run(act, arg) {
        if (act === "graph-reclick-lanes") {
            // The argument is the row the presses land on.
            laneClickTimer.row = Number(arg === "" ? "0" : arg)
            laneClickTimer.start()
        } else if (act === "graph-reclick-elsewhere") {
            // The argument is the row the presses land on.
            elsewhereClickTimer.row = Number(arg === "" ? "0" : arg)
            elsewhereClickTimer.start()
        } else if (act === "graph-reclick" || act === "graph-rename"
                   || act === "graph-reclick-scrolled" || act === "graph-reclick-mark"
                   || act === "graph-reclick-still") {
            // The argument is `<行>[:<付ける名前>]` (row 0 by default); `graph-rename` carries the gesture to git.
            // Rows by kind: `--preset tags` row 0 is `main` (`kind=branch`); `--preset basic` row 4 is `origin/main`
            // (`kind=remote`, the box holding `main` alone) and row 5 `feature/topic-a`; `--preset orphan` row 4 is
            // `gone/main`, which no one remote owns (no box; the notice bar says why: `noticed=`). `-scrolled`
            // runs on `--preset deep`, whose history has 200 rows to scroll away. `-mark`'s mark is one `bgHover`
            // layer: read it cut out NEAREST at 3× or more, or on the board at a whole multiple — a full view loses it.
            const renameCut = arg.indexOf(":")
            reclickGraphTimer.row = Number(renameCut < 0 ? (arg === "" ? "0" : arg) : arg.substring(0, renameCut))
            reclickGraphTimer.naming = renameCut < 0 ? "" : arg.substring(renameCut + 1)
            reclickGraphTimer.scrolls = act === "graph-reclick-scrolled"
            reclickGraphTimer.marks = act === "graph-reclick-mark"
            reclickGraphTimer.points = act === "graph-reclick-still"
            reclickGraphTimer.fits = false
            // The rename keeps the box before it goes through to git; the rested hand leaves the chip before the end.
            reclickGraphTimer.order = act === "graph-rename" ? ["first_click", "second_click", "box", "submitted"]
                                    : act === "graph-reclick-still" ? ["first_click", "second_click", "hand_left"]
                                    : ["first_click", "second_click"]
            // The submit is ticks away: armed now, the watch catches the ask whenever it comes
            // (`AutoActDriver.beginWrite`).
            if (act === "graph-rename")
                driver.beginWrite("graph-rename")
            reclickGraphTimer.start()
        } else if (act === "graph-rename-fit") {
            // The same gesture, stopped at the box with words in it: `<行>[:<列幅>[/<レーン列幅>][:<打つ文>]]`, a
            // column left at its width where its part is empty — the lanes squeezed below what they need raise the
            // strip over them (`GraphLanePan`). Without the last part the box holds the name it opened with; with it
            // empty, the box is rubbed out (`0::`, the placeholder its floor). To show a box growing as it is typed
            // into, run the same row once per text, each the one before with more after it.
            const fitParts = arg.split(":")
            reclickGraphTimer.row = fitParts[0] === "" ? 0 : Number(fitParts[0])
            if (fitParts.length > 1 && fitParts[1] !== "") {
                const widths = fitParts[1].split("/")
                page.setGraphColumns(widths[0] === "" ? graphPane.labelW : Number(widths[0]),
                                     widths.length > 1 && widths[1] !== "" ? Number(widths[1])
                                                                           : graphPane.graphColWManual)
            }
            reclickGraphTimer.puts = fitParts.length > 2
            reclickGraphTimer.typed = fitParts.slice(2).join(":")
            reclickGraphTimer.naming = ""
            reclickGraphTimer.scrolls = false
            reclickGraphTimer.marks = false
            reclickGraphTimer.points = false
            reclickGraphTimer.fits = true
            reclickGraphTimer.order = reclickGraphTimer.puts ? ["first_click", "second_click", "typed"]
                                                             : ["first_click", "second_click"]
            reclickGraphTimer.start()
        } else if (act === "graph-reclick-list" || act === "graph-reclick-across" || act === "ref-list-pick") {
            // At the card the chip unfolds into; the argument `<行>[:<カードの行>]` defaults to the card's first row.
            // `--preset basic`'s `5:0` (`feature/topic-a`) for `-across` and `ref-list-pick`: the pick needs a row
            // with somewhere to go — on `--preset tags` row 0's card rows all go nowhere, so nothing moves and the run
            // sits to the watchdog.
            const listParts = arg.split(":")
            reclickListTimer.row = listParts[0] === "" ? 0 : Number(listParts[0])
            reclickListTimer.card = listParts.length > 1 ? Number(listParts[1]) : 0
            reclickListTimer.picks = act === "ref-list-pick"
            reclickListTimer.across = act === "graph-reclick-across"
            // The pick's double-click hands the run to the write barrier; across, the row's click was the first.
            reclickListTimer.order = reclickListTimer.picks ? ["expanded", "picked"]
                                   : reclickListTimer.across ? ["expanded", "named"]
                                   : ["expanded", "first_click", "named"]
            if (reclickListTimer.picks)
                driver.beginWrite("ref-list-pick")
            reclickListTimer.start()
        } else if (act === "ref-list-held") {
            // The double-click on a card row naming a branch another worktree has out: the tab goes and stands in
            // that worktree, as the graph row's own double-click does. Argument `<行>:<カードの行>` and
            // `--preset worktrees`, both required: `1:0` is `feature/topic-a`, held by `topic`; `1:1` is `topic-twin`,
            // a worktree with no branch — no held branch, so the run presses nothing (its double-click makes a branch
            // under that name: `worktree-branch-go`).
            const heldParts = arg.split(":")
            listHeldTimer.row = Number(heldParts[0])
            listHeldTimer.card = heldParts.length > 1 ? Number(heldParts[1]) : 0
            listHeldTimer.start()
        } else if (act === "worktree-branch" || act === "worktree-branch-go" || act === "worktree-branch-stopped"
                   || act === "worktree-branch-cleared" || act === "worktree-branch-branched"
                   || act === "worktree-branch-gone" || act === "worktree-branch-spent") {
            // Argument `<行>[:<カードの行>]`, required (`worktreeBranchTimer`). `-go` takes `=<名前>` after it, the
            // name typed into the question where one stands, and `:busy` behind that (no branch's name holds a `:`),
            // this window's commit out under the presses; or `<先に押す行>,` ahead of it, a row pressed first.
            const under = arg.endsWith(":busy")
            const aim = under ? arg.slice(0, -":busy".length) : arg
            const named = aim.indexOf("=")
            const rows = (named < 0 ? aim : aim.substring(0, named)).split(",")
            const branchParts = rows[rows.length - 1].split(":")
            worktreeBranchTimer.ahead = rows.length > 1 ? Number(rows[0]) : -1
            worktreeBranchTimer.row = Number(branchParts[0])
            worktreeBranchTimer.card = branchParts.length > 1 ? Number(branchParts[1]) : -1
            worktreeBranchTimer.passes = act === "worktree-branch-spent"
            worktreeBranchTimer.busy = under || worktreeBranchTimer.passes
            worktreeBranchTimer.outside = act === "worktree-branch-cleared" ? "cleared"
                                        : act === "worktree-branch-branched" ? "branched"
                                        : act === "worktree-branch-gone" ? "gone" : ""
            worktreeBranchTimer.stopped = act === "worktree-branch-stopped"
            worktreeBranchTimer.answers = act === "worktree-branch-go" || worktreeBranchTimer.stopped
            worktreeBranchTimer.naming = named < 0 ? "" : aim.substring(named + 1)
            worktreeBranchTimer.start()
        } else if (act === "commit-branch" || act === "commit-branch-go" || act === "commit-branch-refused") {
            // Argument `<行>` (`commit-branch`), `<行>=<名前>` (`-go`, `-refused`), all required (`commitBranchTimer`).
            const named = arg.indexOf("=")
            commitBranchTimer.row = Number(named < 0 ? arg : arg.substring(0, named))
            commitBranchTimer.naming = named < 0 ? "" : arg.substring(named + 1)
            commitBranchTimer.fromMenu = false
            commitBranchTimer.refuses = act === "commit-branch-refused"
            // The Enter is ticks away: armed now, the watch catches the ask whenever it comes
            // (`AutoActDriver.beginWrite`).
            if (act === "commit-branch-go")
                driver.beginWrite("commit-branch-go")
            commitBranchTimer.start()
        } else if (act === "name-branch") {
            // The same question raised by the commit menu's `Create branch here…` on the top row, and the name — the
            // argument — entered: the seat that watches the write barrier every write verb passes through
            // (`--preset deep`: on a preset with a worktree row, `basic`, git refuses the top row with `unable to read
            // tree`).
            commitBranchTimer.row = 0
            commitBranchTimer.naming = arg
            commitBranchTimer.fromMenu = true
            commitBranchTimer.refuses = false
            driver.beginWrite("name-branch")
            commitBranchTimer.start()
        } else {
            return false
        }
        return true
    }
    // Every stage waits for its own answer: the row before its click, the card before its rows, and the double-click
    // window before a second click counts as a second.
    PageStage {
        id: reclickGraphTimer
        name: "reclick_graph"
        order: ["first_click", "second_click"]
        property int row: 0
        /// The name to type once the box is open (`graph-rename`); empty for the runs that stop at the box.
        property string naming: ""
        /// Whether the history scrolls away between the second click and the box: the delegate is pooled, the
        /// gesture survives it (`ReclickGesture`), and the box has to be sent back into view.
        property bool scrolls: false
        /// Whether the run ends inside the wait, on the mark the chip wears while it runs.
        property bool marks: false
        /// Whether the pointer rests on the chip first, so a card's rest is running under the wait — which the
        /// gesture has to hold still.
        property bool points: false
        /// Whether the run reports where the box stands and how wide it came out (`graph-rename-fit`), after putting
        /// `typed` in it when `puts` — otherwise the box holds the name it opened with.
        property bool fits: false
        property bool puts: false
        property string typed: ""
        /// The box open where one was armed — or the notice bar, where it renames nothing — and its row sent back
        /// into view, a beat after it opens (`RepoPage.startRename`).
        function boxStands() {
            return {
                "row": !!graphPane.view.itemAtIndex(reclickGraphTimer.row),
                "box": !reclickGraphTimer.witnessed("armed") || graphPane.namingOid !== "" || page.noticeCard.open,
                "shown": !reclickGraphTimer.scrolls || graphPane.rowOnScreen(reclickGraphTimer.row)
            }
        }
        /// The gesture's line. Witnessed at the second click: whether it armed the rename (`armed`), and when it went
        /// in (`secondAt`), for `wait=` — a diagnosis, judged by nothing.
        function line() {
            return "graph_reclick row=" + reclickGraphTimer.row
                // The notice bar's heading where the gesture renames nothing over there, empty for none.
                + " noticed=" + (page.noticeCard.open ? page.noticeCard.label : "")
                + " armed=" + reclickGraphTimer.witnessed("armed")
                + " box=" + (graphPane.namingOid !== "")
                // Nothing hover opened or closed under the wait (`GraphList.renameWaiting`).
                + " list=" + refList.opened
                + " card=" + rowCard.opened
                + " mode=" + graphPane.namingMode
                + " kind=" + graphPane.namingKind
                + " typed=" + graphPane.namingText
                // The tree did not move — the gesture was not a double-click, which a picture cannot say.
                + " branch=" + worktree.branch
                // The scrolled run's whole claim.
                + " shown=" + graphPane.rowOnScreen(reclickGraphTimer.row)
                // Includes the sampler's beat and the completion's hold, so read as "about the window".
                // waits(measured): printed beside the window it is read against, and judged by nothing
                + " wait=" + (Date.now() - reclickGraphTimer.witnessed("secondAt"))
                + " window=" + Application.styleHints.mouseDoubleClickInterval
        }
        /// What a press at `x` along the row lands on, asked of the areas themselves: the lane strip over the list and
        /// the row's own area both hand it to the row (`GraphLanePan.pressLanded`); past them it is the box's, or
        /// nothing's.
        function landsAt(item, x) {
            const at = Qt.point(x, item.height / 2)
            const strip = graphPane.lanePan
            if (strip.visible && strip.contains(strip.mapFromItem(item, at)))
                return "row"
            if (item.pressArea.contains(item.pressArea.mapFromItem(item, at)))
                return "row"
            return at.x >= item.nameBoxX && at.x < item.nameBoxX + item.nameBoxWidth ? "box" : "none"
        }
        /// Two places within half a pixel.
        function near(a, b) {
            return Math.abs(a - b) < 0.5
        }
        /// The box's seat and width (`graph-rename-fit`), read off the row as it stands when it is called.
        function fitLine() {
            const item = graphPane.view.itemAtIndex(reclickGraphTimer.row)
            // The column's frame; the column stands at the row's left.
            const boxX = item.nameBoxX
            const right = boxX + item.nameBoxWidth
            const chipRight = item.labelsW - Theme.spaceXs
            const reach = item.width - Theme.spaceXxl
            const atHead = reclickGraphTimer.near(boxX, Theme.spaceXs)
            const atChip = reclickGraphTimer.near(right, chipRight)
            // Where the box stands (`GraphRowChips.nameSeat`): ending where the chip ended with its head inside the
            // column, the column's room exactly, its head at the column's and past the column, or stopped at the
            // reach.
            const stands = atHead && reclickGraphTimer.near(right, reach) ? "capped"
                         : atChip && boxX > Theme.spaceXs + 0.5 ? "right"
                         : atChip && atHead ? "full"
                         : atHead && right > chipRight && right < reach ? "head" : "other"
            // Three presses along the row, asked of what takes them: left of the box, on it — on its part under the
            // lane strip where the strip stands over it — and past it.
            const strip = graphPane.lanePan
            const underL = strip.visible ? Math.max(boxX, strip.mapToItem(item, Qt.point(0, 0)).x) : 0
            const underR = strip.visible ? Math.min(right, strip.mapToItem(item, Qt.point(strip.width, 0)).x) : 0
            const onBox = underR - underL > 2 ? (underL + underR) / 2 : boxX + item.nameBoxWidth / 2
            const probes = [boxX / 2, onBox, (right + item.width) / 2]
            return "graph_rename_fit row=" + reclickGraphTimer.row
                   + " armed=" + reclickGraphTimer.witnessed("armed")
                   + " box=" + (graphPane.namingOid !== "")
                   + " mode=" + graphPane.namingMode
                   + " hits=" + probes.map(x => reclickGraphTimer.landsAt(item, x)).join("/")
                   // What a rest beside the box opens: nothing, the column being the box's (`GraphRowDelegate.partAt`).
                   + " rest_left=" + (item.partAt(probes[0]) || "none")
                   + " stands=" + stands
                   + " selected=" + item.nameBoxSelected
                   + " strip=" + graphPane.lanePan.visible
                   + " typed=" + graphPane.namingText
                   + " opened=" + graphPane.namingOpenedWith
                   + " label_w=" + Math.round(item.labelsW)
                   + " box_x=" + Math.round(boxX)
                   + " box_w=" + Math.round(item.nameBoxWidth)
                   + " right=" + Math.round(right)
                   + " chip_right=" + Math.round(chipRight)
                   + " reach=" + Math.round(reach)
        }
        onTriggered: {
            const item = graphPane.view.itemAtIndex(reclickGraphTimer.row)
            // Each stage asks for the row itself: not laid out yet, a click would wait for an answer to a question
            // nobody put, and the scroll pools the row until the box's return rebuilds it.
            if (reclickGraphTimer.at("start")) {
                if (!Awaited.all("reclick_graph_row", { "row": !!item }))
                    return
                reclickGraphTimer.input("first_click", () => {
                    // Written where a real pointer writes it, so the row makes every decision after that itself
                    // (`GraphRowDelegate.settlePointed`).
                    if (reclickGraphTimer.points)
                        item.pointerRowX = item.labelsW - 2
                    item.leftClick(Qt.NoModifier)
                })
                return
            }
            if (reclickGraphTimer.at("first_click")) {
                // Inside the double-click window a second click would be half a double-click; and the details the
                // first click asked for land first, or `-mark` completes over that read.
                if (!Awaited.all("reclick_graph_second", { "row": !!item,
                                                           "window": !!item && !item.clickGuarded,
                                                           "details": page.pageDetailsSettled }))
                    return
                reclickGraphTimer.input("second_click", () => {
                    // waits(measured): the origin of the `wait=` below, which the report prints and nothing here reads
                    reclickGraphTimer.witness("secondAt", Date.now())
                    // The mark is the picture's: the wait it stands for is held past its window, which a completion
                    // and a grab on a loaded machine outlast (`ReclickGesture.holdWait`).
                    if (reclickGraphTimer.marks)
                        graphPane.view.reclick.holdWait = true
                    item.leftClick(Qt.NoModifier)
                    // Read where it is set: the wait is short and the box is what it turns into.
                    reclickGraphTimer.witness("armed", item.renameArmed)
                    // Far enough that the clicked row is pooled, well outside the view's buffer.
                    if (reclickGraphTimer.scrolls)
                        graphPane.view.positionViewAtIndex(reclickGraphTimer.row + 200, ListView.Beginning)
                })
                // Ends inside the wait, in the turn the second click went in where the page owes nothing: `mark=` is
                // the chip's (`RefChip.waiting`), which the held wait keeps up through the picture.
                if (reclickGraphTimer.marks) {
                    reclickGraphTimer.complete({ "name": "reclick_graph_mark", "when": () => ({}), "report": () => {
                        const row = graphPane.view.itemAtIndex(reclickGraphTimer.row)
                        return "graph_reclick_mark row=" + reclickGraphTimer.row
                               + " armed=" + reclickGraphTimer.witnessed("armed")
                               + " mark=" + (row !== null && row.chipWaiting)
                               + " box=" + (graphPane.namingOid !== "")
                               + " window=" + Application.styleHints.mouseDoubleClickInterval
                    } })
                }
                return
            }
            if (reclickGraphTimer.fits) {
                if (reclickGraphTimer.puts && reclickGraphTimer.at("second_click")) {
                    if (!Awaited.all("reclick_graph_box", reclickGraphTimer.boxStands()))
                        return
                    // In the way a recycled delegate puts it back (`GraphRowDelegate.takeNamingFocus`), so the box on
                    // screen holds what the run says.
                    reclickGraphTimer.input("typed", () => {
                        graphPane.view.namingText = reclickGraphTimer.typed
                        item.takeNamingFocus()
                    })
                }
                reclickGraphTimer.complete({ "name": "reclick_graph_box", "when": () => reclickGraphTimer.boxStands(),
                                             "report": () => reclickGraphTimer.fitLine() })
                return
            }
            // The hand leaves the chip it rested on: the wait over, the row's card would come up on its rest after the
            // report, and whether the picture and the census caught it would be the machine's pace.
            if (reclickGraphTimer.points && reclickGraphTimer.at("second_click")) {
                if (!Awaited.all("reclick_graph_box", reclickGraphTimer.boxStands()))
                    return
                reclickGraphTimer.input("hand_left", () => {
                    item.pointerRowX = -1
                })
            }
            if (reclickGraphTimer.naming === "") {
                reclickGraphTimer.complete({ "name": "reclick_graph_box", "when": () => reclickGraphTimer.boxStands(),
                                             "report": () => reclickGraphTimer.line() })
                return
            }
            if (!Awaited.all("reclick_graph_box", reclickGraphTimer.boxStands()))
                return
            // The box as the gesture left it, kept before the name goes through to git by the path the field's own
            // Enter takes; the write barrier completes this one, on that line.
            reclickGraphTimer.advance("box")
            reclickGraphTimer.witness("box", reclickGraphTimer.line())
            driver.reportAtCompletion(() => reclickGraphTimer.witnessed("box"))
            reclickGraphTimer.input("submitted", () => {
                graphPane.view.namingSubmitted(graphModel.oidAt(reclickGraphTimer.row),
                                               reclickGraphTimer.naming, graphPane.namingMode)
                driver.inputWent(true)
            })
            reclickGraphTimer.stop()
        }
    }
    // _PGG_AUTO_ACT=graph-reclick-lanes: the same gesture through the strip over the lane column, which takes presses
    // of its own wherever the lanes overflow their column (`GraphLanePan`).
    PageStage {
        id: laneClickTimer
        name: "lane_click"
        order: ["squeezed", "first_strike", "second_strike"]
        property int row: 0
        /// A click in the strip's own frame, over `item`'s row — the strip works out which row that is.
        function strike(item) {
            const strip = graphPane.lanePan
            return strip.clickAt(Qt.point(1, item.mapToItem(strip, Qt.point(0, item.height / 2)).y))
        }
        onTriggered: {
            const item = graphPane.view.itemAtIndex(laneClickTimer.row)
            if (laneClickTimer.at("start")) {
                if (!Awaited.all("lane_click_row", { "row": !!item }))
                    return
                // The strip is only up while the lanes overflow, so the column is squeezed to its floor first.
                laneClickTimer.input("squeezed", () => page.setGraphColumns(graphPane.labelW, 0))
            } else if (laneClickTimer.at("squeezed")) {
                if (!Awaited.all("lane_click_first", { "strip": !!item && graphPane.lanePan.visible }))
                    return
                laneClickTimer.input("first_strike", () => laneClickTimer.strike(item))
            } else if (laneClickTimer.at("first_strike")) {
                // Inside the double-click window a second click would be half a double-click.
                if (!Awaited.all("lane_click_second", { "window": !!item && !graphPane.view.clickGuarded }))
                    return
                // `armed`: whether the second strike armed the rename, read at that strike.
                laneClickTimer.input("second_strike", () => {
                    if (!laneClickTimer.strike(item))
                        return false
                    laneClickTimer.witness("armed", item.renameArmed)
                    return true
                })
            } else {
                laneClickTimer.complete({
                    "name": "lane_click_box",
                    "when": () => ({ "box": !laneClickTimer.witnessed("armed") || graphPane.namingOid !== "" }),
                    "report": () => "graph_reclick_lanes row=" + laneClickTimer.row
                                    + " strip=" + graphPane.lanePan.visible
                                    + " armed=" + laneClickTimer.witnessed("armed")
                                    + " box=" + (graphPane.namingOid !== "")
                                    + " typed=" + graphPane.namingText
                                    + " branch=" + worktree.branch })
            }
        }
    }
    // _PGG_AUTO_ACT=graph-reclick-elsewhere: the two clicks with something between them, twice — a press on the details
    // pane (`pane=`), then a step down the history and back up (`step=`) — each time the click back is a first one;
    // the next one names (`armed=` / `box=`; `ReclickGesture`'s header). Every press goes in as
    // a hand's does, the window's watcher first (`FocusRelease.pressedAt`), and the steps where the arrows enter
    // (`GraphPane.stepRow`). `pane=false` alone passes a dead gesture too, so it is read with `armed=` / `box=`. A
    // press inside a card never reaches the window's watcher: that road is `tests/qml/tst_reclickaway.qml`'s (the
    // card's face hears it).
    PageStage {
        id: elsewhereClickTimer
        name: "reclick_elsewhere"
        order: ["first_click", "pane_press", "back_click", "step_down", "step_up", "stepped_click", "naming_click"]
        property int row: 0
        // Witnessed at each click back on the row, as the row reads it then: `pane` after the press on the pane,
        // `stepped` after the steps, `armed` at the click that names.
        function press(item) {
            page.Window.window.caretHand.pressedAt(item.mapToItem(null, Qt.point(2, item.height / 2)))
            item.leftClick(Qt.NoModifier)
        }
        onTriggered: {
            const op = elsewhereClickTimer
            if (op.at("naming_click")) {
                // The box up, and the reads the steps set going in: the step back asks the row's details again and
                // puts the row in place, and a report before they land is of a page still arriving (`PageSettled`).
                op.complete({
                    "name": "elsewhere_named",
                    "when": () => ({ "box": !op.witnessed("armed") || graphPane.namingOid !== "",
                                     "page": PageSettled.settled(page) }),
                    "report": () => "graph_reclick_elsewhere row=" + op.row
                                    + " pane=" + op.witnessed("pane")
                                    + " step=" + op.witnessed("stepped")
                                    + " armed=" + op.witnessed("armed")
                                    + " box=" + (graphPane.namingOid !== "")
                                    + " typed=" + graphPane.namingText
                                    + " branch=" + worktree.branch })
                return
            }
            const item = graphPane.view.itemAtIndex(op.row)
            // Spaced from the click before: inside its window the next press would be half a double-click.
            const afterClick = op.at("first_click") || op.at("back_click") || op.at("stepped_click")
            if (!Awaited.all("elsewhere_click_ready", { "ready": item,
                                                        "spaced": !!item && (!afterClick || !item.clickGuarded),
                                                        "stepped": !op.at("step_up") || !graphPane.stepSettling }))
                return
            if (op.at("start")) {
                op.input("first_click", () => op.press(item))
            } else if (op.at("first_click")) {
                op.input("pane_press", () => page.Window.window.caretHand.pressedAt(
                             detailsPane.mapToItem(null, Qt.point(detailsPane.width / 2, detailsPane.height / 2))))
            } else if (op.at("pane_press")) {
                // A beat after: the gesture settles an input once it is through (`ReclickGesture.settle`).
                op.input("back_click", () => {
                    op.press(item)
                    op.witness("pane", item.renameArmed)
                })
            } else if (op.at("back_click")) {
                op.input("step_down", () => graphPane.stepRow(1))
            } else if (op.at("step_down")) {
                op.input("step_up", () => graphPane.stepRow(-1))
            } else if (op.at("step_up")) {
                // Back on the row once the step is read (`GraphRowWalk.noteStep`): read later, it would land after
                // the click and come between this click and the next.
                op.input("stepped_click", () => {
                    op.press(item)
                    op.witness("stepped", item.renameArmed)
                })
            } else {
                op.input("naming_click", () => {
                    op.press(item)
                    op.witness("armed", item.renameArmed)
                })
            }
        }
    }
    PageStage {
        id: reclickListTimer
        name: "reclick_list"
        property int row: 0
        property int card: 0
        /// Whether this run is the double-click that moves or the two clicks that name.
        property bool picks: false
        /// Whether the first click goes to the row and the second to the card its chip opens — what a reader does
        /// unawares, since the card comes up on the chip's own seat after a rest.
        property bool across: false
        // `armed`: whether the click that names armed the rename, witnessed at that click.
        onTriggered: {
            const op = reclickListTimer
            if (op.at("start")) {
                const item = graphPane.view.itemAtIndex(op.row)
                if (!Awaited.all("reclick_list_row", { "row": item !== null }))
                    return
                // Hover cannot be injected, so this enters where the row's own rest timer would (`ref-list`).
                op.input("expanded", () => {
                    if (op.across)
                        item.leftClick(Qt.NoModifier)
                    graphPane.view.chipExpandRequested(item.oid_hex, op.row, item.chipItem.records, item.chipItem)
                })
            } else if (op.at("expanded")) {
                // The card lays its rows out as it is shown; until it is up there is no row to click.
                if (!Awaited.all("reclick_list_open", { "list": refList.opened }))
                    return
                if (op.picks) {
                    // The write barrier completes this one.
                    if (op.input("picked", () => driver.inputWent(refList.doubleClickRow(op.card)),
                                 () => "ref_list_pick row=" + op.row + " card=" + op.card + " list=" + refList.opened))
                        op.stop()
                    return
                }
                // Inside the window the row's click opened, a click here is the other half of a double-click.
                if (!Awaited.all("reclick_list_first", { "window": !op.across || !refList.rowGuarded(op.card) }))
                    return
                // The row's click was the first, across: one click on the card is already the second.
                op.input(op.across ? "named" : "first_click", () => {
                    if (!refList.clickRow(op.card))
                        return false
                    if (op.across)
                        op.witness("armed", refList.rowArmed(op.card))
                    return true
                })
            } else if (op.at("first_click")) {
                if (!Awaited.all("reclick_list_second", { "window": !refList.rowGuarded(op.card) }))
                    return
                op.input("named", () => {
                    if (!refList.clickRow(op.card))
                        return false
                    op.witness("armed", refList.rowArmed(op.card))
                    return true
                })
            } else {
                op.complete({
                    "name": "reclick_list_box",
                    "when": () => ({ "box": !op.witnessed("armed") || graphPane.namingOid !== "" }),
                    "report": () => "graph_reclick_list row=" + op.row
                                    + " card=" + op.card
                                    + " armed=" + op.witnessed("armed")
                                    + " box=" + (graphPane.namingOid !== "")
                                    // The card came down for the box — it stood on the column the box opens in.
                                    + " list=" + refList.opened
                                    + " mode=" + graphPane.namingMode
                                    + " kind=" + graphPane.namingKind
                                    + " typed=" + graphPane.namingText
                                    + " branch=" + worktree.branch })
            }
        }
    }
    // Where that double-click lands: this tab, standing in the worktree holding the branch. **The page stays** — that
    // is what the landing is (`Hub::restand_tab`) — so this very driver reads the answer.
    //
    // **Every end ends the run**, each named on the line: a row that is no held branch (`held=false`, said before any
    // press), a row that turned the double-click away (the card stays up: `list=true`), and a page that took the
    // press and asked for no worktree (`asked=` empty — the whole road from the press to that ask runs inside the
    // press). Waiting only for the worktree, any of them would sit out the ceiling saying nothing about why.
    // No order: a row that is no held branch completes at the card, before any press (`held=false`).
    PageStage {
        id: listHeldTimer
        name: "ref_list_held"
        property int row: 0
        property int card: 0
        /// What the page asked to open on the press (`RepoPage.openWorktreeRequested`), latched.
        property string asked: ""
        // Witnessed at the card: `held`, whether the row names a branch another worktree holds; and at the press,
        // `wanted`, that worktree — read before the press: after it this page reads that worktree, and would answer
        // with itself.
        function line(stood) {
            const held = listHeldTimer.witnessed("held")
            return "ref_list_held stood=" + stood
                   + " list=" + refList.opened
                   + " held=" + held
                   + " row=" + listHeldTimer.row
                   + " card=" + listHeldTimer.card
                   + " asked=" + listHeldTimer.asked
                   + " wanted=" + (held ? listHeldTimer.witnessed("wanted") : "")
                   + " where=" + repoTab.repoPath
        }
        function stood() {
            return GitFacts.samePath(repoTab.repoPath, listHeldTimer.witnessed("wanted"))
        }
        onTriggered: {
            const op = listHeldTimer
            if (op.at("start")) {
                const item = graphPane.view.itemAtIndex(op.row)
                if (!Awaited.all("ref_list_held_row", { "row": item !== null }))
                    return
                // Hover cannot be injected, so this enters where the row's own rest timer would (`ref-list`).
                op.input("expanded", () => graphPane.view.chipExpandRequested(item.oid_hex, op.row,
                                                                               item.chipItem.records, item.chipItem))
            } else if (op.at("expanded")) {
                if (!Awaited.all("ref_list_held_open", { "list": refList.opened }))
                    return
                // The card is up, so its records are this run's answer: a row that is no held branch never will be.
                const rec = refList.records[op.card]
                if (!(rec !== undefined && rec.kind === "branch" && rec.held)) {
                    op.witness("held", false)
                    op.complete({ "name": "ref_list_held_none", "when": () => ({}), "report": () => op.line(false) })
                    return
                }
                // The chip's mark rides the ref joins; the listing the page asks may land a tick apart.
                if (!Awaited.all("ref_list_held_press", {
                        "wanted": sidebarPane.worktreesModel.worktreeHolding(rec.name) !== "" }))
                    return
                op.input("pressed", () => {
                    const wanted = sidebarPane.worktreesModel.worktreeHolding(rec.name)
                    if (!refList.doubleClickRow(op.card))
                        return false
                    op.witness("held", true)
                    op.witness("wanted", wanted)
                    return true
                })
            } else {
                // The landing: turned away (the card up), or asked for nothing, or stood in the worktree it holds.
                op.complete({
                    "name": "ref_list_held_landing",
                    "when": () => ({ "ended": refList.opened || op.asked === ""
                                              || (op.stood() && PageSettled.settled(page)) }),
                    "report": () => op.line(op.stood()) })
            }
        }
    }
    Connections {
        target: listHeldTimer.running ? page : null
        function onOpenWorktreeRequested(path) {
            listHeldTimer.asked = path
        }
    }
    /// _PGG_AUTO_ACT=worktree-branch / -go / -spent / -stopped / -cleared / -branched / -gone: the double-click on
    /// another worktree with no branch, which stands the tab in it and switches it to a new branch under its folder's
    /// name, or asks for another name in the bar over the graph where that one is turned down (`WorktreeBranchFlow`).
    /// `<行>:<カードの行>` goes in at that row of the card the chip unfolds into (`RefListPopup.doubleClickRow`); `<行>`
    /// alone at the graph row's own double-click (`GraphRowDelegate.doubleClick`), where that worktree's is the name
    /// the row draws. `worktree-branch` ends on the question standing (`--preset worktree-taken`: `1:0` and `1` are
    /// `spike`, a branch's name; `--preset worktree-loose`: `2` is the repository's own, `trunk`, the tab standing in
    /// a linked one). `-go` ends with the tab in that worktree and the worktree on the branch: unasked where the name
    /// is free (`--preset worktrees`: `1:1` is `topic-twin`, behind `feature/topic-a` on its row, and `2` is
    /// `vaulted`, its row's only name); with `=<名前>` the question stands first, and the name is typed into it and
    /// entered. The write comes once the tab stands there, in a session the press's write watch does not reach
    /// (`RepoTab.forget_the_worktree`), so the run waits for what the write leaves, not for a barrier.
    ///
    /// `-go …:busy` (`--preset worktree-loose`) makes the presses while this window's commit is out, held by the
    /// preset's hook to the run's end: a new branch's door here waits for it (`waits=`), and the branch is made in the
    /// other worktree, through that one's, so no name is turned down for it (`NameVerdict.throughThisDoor`).
    /// `-go <先>,<行>` (`--preset worktrees`: `1,2`, `topic` and `vaulted`) presses another worktree's row first in
    /// the same turn (`asks=2`): the strip stands the tab in the two in that order, and the first stand, under way
    /// with the second press already in, leaves that press owed. `-spent <行>` (`--preset worktree-loose`: `3`,
    /// `idle`) goes there unasked under the held commit, as `-go …:busy` does, and then, in one turn, presses back on
    /// the worktree left — whose door the commit holds, so its arrival stays owed — and takes the road a worktree just
    /// made goes by (`RepoPage.absorbWorktreeAnswer`), to the third: the stand there, after the one that press began,
    /// spends it, so the page owes nothing and the worktree passed by is on no branch. `-stopped` ends
    /// with the tab in a worktree an operation stopped in, nothing asked and no branch made — a rebase keeping its
    /// branch (`--preset worktree-places`), or a cherry-pick on no branch whose folder's name a branch already has
    /// (`--preset worktree-picking`): once that worktree's operation is read in (`blocked=`), the page is on its ways
    /// out (`wip=`) and the tab is idle — a `switch -c` sent there would be refused, a write failure. `-cleared` /
    /// `-branched` / `-gone` stand the question as `worktree-branch` does, then — as a terminal would — delete the
    /// branch the name clashed with, switch the worktree to a branch of its own, or remove the worktree, and end once
    /// the question has followed: the box no longer refused and the pill open; the heading naming the branch, the box
    /// still asking; the question put away and the notice saying so.
    PageStage {
        id: worktreeBranchTimer
        name: "worktree_branch"
        property int row: 0
        /// The card's row, -1 for the graph row's own double-click.
        property int card: -1
        /// The row pressed ahead of it in the same turn, -1 for none.
        property int ahead: -1
        /// Whether this window's commit is out under the presses.
        property bool busy: false
        /// Whether the run goes back and is passed by (`-spent`).
        property bool passes: false
        /// How often the page asked to stand the tab elsewhere (`RepoPage.openWorktreeRequested`).
        property int asks: 0
        /// What the run does outside under the standing question: `cleared`, `branched`, `gone` (above), or nothing.
        property string outside: ""
        /// Whether the run goes on into the worktree (`worktree-branch-go`, `-stopped`), and the name it types into
        /// the question first (empty: the double-click alone goes).
        property bool answers: false
        property string naming: ""
        /// The worktree aimed at is stopped part-way through an operation, and stays on no branch (`-stopped`).
        property bool stopped: false
        readonly property bool pressGoes: (worktreeBranchTimer.answers || worktreeBranchTimer.passes)
                                          && worktreeBranchTimer.naming === ""
        /// The branch the worktree was switched to outside (`-branched`).
        readonly property string ownBranch: "spike-own"
        function trees() {
            return page.pageSidebar.worktreesModel
        }
        /// Witnessed at the press: the record aimed at (`aimed`, `kind:name`), the worktree's path (`path`) and the
        /// branch the run expects it on (`expect`) — none for a stopped one.
        function aimAt(kind, name, oidHex) {
            const op = worktreeBranchTimer
            op.witness("aimed", kind + ":" + name)
            op.witness("path", kind === "worktree" ? op.trees().worktreeAt(name, oidHex) : "")
            op.witness("expect", op.stopped ? "" : op.naming !== "" ? op.naming : name)
        }
        /// Witnessed at the press that sends the tab off, the double-click or the question's Enter: the worktree it
        /// leaves (`left`), and whether a new branch's door there waits for a write out (`waits`).
        function leaveFrom() {
            worktreeBranchTimer.witness("left", repoTab.repoPath)
            worktreeBranchTimer.witness("waits", page.doorWaits("branch-name", ""))
        }
        /// The listed worktree the run neither left nor went to; empty where there is none.
        function third() {
            const op = worktreeBranchTimer
            for (let row = 0; row < op.trees().shown(); row++) {
                const path = op.trees().fullAt(row)
                if (!["left", "path"].some(known => GitFacts.samePath(path, op.witnessed(known))))
                    return path
            }
            return ""
        }
        function field() {
            const form = graphPane.askForm
            return form && form.nameField ? form.nameField : null
        }
        /// Enter in the question's box, raised as the box's own `accepted` (no key reaches it offscreen).
        function enter() {
            const field = worktreeBranchTimer.field()
            if (field === null)
                return false
            field.accepted()
            return true
        }
        /// The worktree as the list reads it now.
        function facts() {
            return worktreeBranchTimer.trees().worktreeFacts("" + worktreeBranchTimer.witnessed("path"))
        }
        // Where the run pressed first, then what is judged, the words last. `ask=`: the question stands with its form.
        // `typing=`: its box is up. `box=false`: the row's own name box did not open instead. `held=`: the question's
        // box holds the name of the record aimed at, a worktree's. `selected=`: whole, to be typed over. `refused=` /
        // `answerable=`: the name turned down, which is why the question stands. `neutral=`: the warning is the box's
        // alone, the bar keeping its accent. `marks=`: the marks ahead of the names in the heading, in their order.
        // `heading=` / `line=`: the bar's two lines.
        function line() {
            const aimed = "" + worktreeBranchTimer.witnessed("aimed")
            const field = worktreeBranchTimer.field()
            const typed = field === null ? "" : field.text
            return "worktree_branch row=" + worktreeBranchTimer.row
                   + " card=" + worktreeBranchTimer.card
                   + " aimed=" + aimed
                   + " list=" + refList.opened
                   + " ask=" + (graphPane.asking && field !== null)
                   + " typing=" + (field !== null && field.visible)
                   + " box=" + (graphPane.namingOid !== "")
                   + " held=" + (aimed.startsWith("worktree:") && "worktree:" + typed === aimed)
                   + " selected=" + (typed !== "" && field.selectedText === typed)
                   + " refused=" + (field !== null && field.refused)
                   + " answerable=" + graphPane.askAnswerable
                   + " neutral=" + graphPane.askNeutral
                   + " marks=" + graphPane.askLabelMarks.map(mark => mark[1]).join(",")
                   + " heading=" + graphPane.askLabel
                   + " line=" + graphPane.askDetail
        }
        // `asks=`: how often the page asked to go elsewhere. `waits=`: what the press that went found (`leaveFrom`).
        // `stood=`: the tab stands in the worktree aimed at. `named=`: that worktree is on the branch the run named.
        // `blocked=`: an operation stands where the tab stands (`WorktreeModel.movesBlocked`). `wip=`: the page is on
        // the worktree's own row, a stopped operation's ways out (`RepoPage.wipShown`). `branch=` is last but one, so
        // an empty one reads `branch= where=`.
        function wentLine() {
            const op = worktreeBranchTimer
            const facts = op.facts()
            const branch = facts === undefined ? "" : facts.branch
            return "worktree_branch_went asks=" + op.asks
                   + " waits=" + op.witnessed("waits")
                   + " stood=" + GitFacts.samePath(repoTab.repoPath, "" + op.witnessed("path"))
                   + " named=" + (branch !== "" && branch === op.witnessed("expect"))
                   + " ask=" + graphPane.asking
                   + " blocked=" + worktree.movesBlocked
                   + " wip=" + page.wipShown
                   + " branch=" + branch
                   + " where=" + repoTab.repoPath
        }
        /// The tab there, and the worktree as the run wants it.
        function landed() {
            const op = worktreeBranchTimer
            const facts = op.facts()
            return { "stood": GitFacts.samePath(repoTab.repoPath, op.witnessed("path")),
                     "open": repoTab.state === "open",
                     "named": facts !== undefined && facts.branch === op.witnessed("expect"),
                     "read": !op.stopped || worktree.movesBlocked,
                     "landed": !op.stopped || page.wipShown,
                     "idle": repoTab.busyCount === 0 && !repoTab.settling }
        }
        function went() {
            const op = worktreeBranchTimer
            op.complete({ "name": "worktree_branch_went", "when": () => op.landed(), "report": () => op.wentLine() })
        }
        // `owed=`: the page still owes a landing (`RepoPage.pageLanding`) — one left standing makes the branch at some
        // later arrival there. `made=`: the worktree passed by is on a branch.
        function spentLine() {
            const op = worktreeBranchTimer
            return "worktree_branch_spent waits=" + op.witnessed("waits")
                   + " stood=" + GitFacts.samePath(repoTab.repoPath, op.witnessed("onward"))
                   + " owed=" + page.pageLanding
                   + " made=" + (op.trees().worktreeFacts(op.witnessed("left")).branch !== "")
                   + " ask=" + graphPane.asking
                   + " where=" + repoTab.repoPath
        }
        /// `-spent`: there unasked, then back and past it in one turn.
        function spend() {
            const op = worktreeBranchTimer
            if (op.at("pressed")) {
                if (!Awaited.all("worktree_branch_went", op.landed()) || !op.advance("landed", () => op.wentLine()))
                    return
            }
            if (op.at("landed")) {
                op.input("passed", () => {
                    op.witness("onward", op.third())
                    if (!WorktreeStand.standIn(page, op.witnessed("left")))
                        return false
                    page.openWorktreeRequested(op.witnessed("onward"))
                    return true
                })
                return
            }
            op.complete({
                "name": "worktree_branch_spent",
                "when": () => ({ "stood": GitFacts.samePath(repoTab.repoPath, op.witnessed("onward")),
                                 "open": repoTab.state === "open" }),
                "report": () => op.spentLine() })
        }
        /// This window's commit put out, for a run that presses under it.
        function commit() {
            if (Awaited.all("worktree_branch_idle", { "page": PageSettled.settled(page) }))
                worktreeBranchTimer.input("sent", () => {
                    page.showWip()
                    wipPane.setMessage("chore: held by a hook", "")
                    return driver.pressCommitNow("commit")
                })
        }
        /// What the run does outside, as a terminal would: nothing of the window's writes. Says whether it is done.
        function disturb() {
            const path = "" + worktreeBranchTimer.witnessed("path")
            if (worktreeBranchTimer.outside === "gone")
                return driver.removeWorktree(path, true)
            const branched = worktreeBranchTimer.outside === "branched"
            const args = branched ? ["switch", "-q", "-c", worktreeBranchTimer.ownBranch]
                                  : ["branch", "-D", worktreeBranchTimer.field().text]
            return Harness.runGit(branched ? path : repoTab.repoPath, args.join("\n")).startsWith("0 ")
        }
        /// Where the question has followed what was done outside.
        function followed() {
            const field = worktreeBranchTimer.field()
            if (worktreeBranchTimer.outside === "gone")
                return { "down": !graphPane.asking, "notice": page.noticeCard.open }
            if (worktreeBranchTimer.outside === "branched") {
                const facts = worktreeBranchTimer.facts()
                return { "ask": graphPane.askCard.settled, "form": field !== null && field.visible,
                         "branched": facts !== undefined && facts.branch === worktreeBranchTimer.ownBranch
                                     && graphPane.askLabel.indexOf(worktreeBranchTimer.ownBranch) >= 0 }
            }
            return { "ask": graphPane.askCard.settled, "form": field !== null,
                     "cleared": field !== null && !field.refused && graphPane.askAnswerable }
        }
        onTriggered: {
            const op = worktreeBranchTimer
            if (op.busy && op.at("start")) {
                op.commit()
                return
            }
            if (op.at("start") || op.at("sent")) {
                const item = graphPane.view.itemAtIndex(op.row)
                const ahead = op.ahead < 0 ? null : graphPane.view.itemAtIndex(op.ahead)
                if (!Awaited.all("worktree_branch_row", {
                        "row": item !== null,
                        "ahead": op.ahead < 0 || ahead !== null,
                        "out": !op.busy || page.doorWaits("branch-name", "") }))
                    return
                if (op.card < 0) {
                    op.input("pressed", () => {
                        const chip = item.primaryChip
                        if (chip !== null)
                            op.aimAt(chip.kind, chip.name, item.oid_hex)
                        if (op.naming === "")
                            op.leaveFrom()
                        if (ahead !== null && !ahead.doubleClick(Qt.NoModifier))
                            return false
                        return item.doubleClick(Qt.NoModifier)
                    })
                    return
                }
                // Hover cannot be injected, so this enters where the row's own rest timer would (`ref-list`).
                op.input("expanded", () => graphPane.view.chipExpandRequested(item.oid_hex, op.row,
                                                                               item.chipItem.records, item.chipItem))
            } else if (op.at("expanded")) {
                if (!Awaited.all("worktree_branch_open", { "list": refList.opened }))
                    return
                const oidHex = graphPane.view.itemAtIndex(op.row).oid_hex
                op.input("pressed", () => {
                    const rec = refList.records[op.card]
                    if (rec !== undefined)
                        op.aimAt(rec.kind, rec.name, oidHex)
                    if (op.naming === "")
                        op.leaveFrom()
                    return refList.doubleClickRow(op.card)
                })
            } else if (op.passes) {
                op.spend()
            } else if (op.pressGoes) {
                op.went()
            } else if (op.answers) {
                if (op.at("answered")) {
                    op.went()
                    return
                }
                if (!Awaited.all("worktree_branch_asked", { "ask": graphPane.askCard.settled,
                                                           "form": op.field() !== null }))
                    return
                // Typed as the box reports typing (`BranchNameForm.nameEdited`): no key reaches it offscreen.
                if (op.at("pressed")) {
                    op.input("typed", () => graphPane.askForm.nameEdited(op.naming))
                    return
                }
                if (!Awaited.all("worktree_branch_answerable", { "answerable": graphPane.askAnswerable }))
                    return
                op.input("answered", () => {
                    op.leaveFrom()
                    return op.enter()
                }, () => op.line())
            } else if (op.outside !== "") {
                if (op.at("pressed")) {
                    // The question standing on its refused name, before anything is done outside.
                    const refused = op.field() !== null && op.field().refused
                    if (!Awaited.all("worktree_branch_refused", { "ask": graphPane.askCard.settled,
                                                                 "refused": refused }))
                        return
                    op.input("changed", () => op.disturb())
                    return
                }
                if (op.at("changed")) {
                    // The read that notices it, asked for once.
                    op.input("reread", () => {
                        repoTab.refreshQuick()
                        return true
                    })
                    return
                }
                op.complete({
                    "name": "worktree_branch_followed",
                    "when": () => op.followed(),
                    "report": () => op.outside === "gone" ? "worktree_branch_gone ask=" + graphPane.asking
                                                             + " " + driver.noticeLine()
                                  : op.line() })
            } else {
                // The bar stopped moving, its form built: what the picture shows is the question as it stands.
                op.complete({
                    "name": "worktree_branch_asked",
                    "when": () => ({ "list": !refList.opened, "ask": graphPane.askCard.settled,
                                     "form": op.field() !== null }),
                    "report": () => op.line() })
            }
        }
    }
    Connections {
        target: worktreeBranchTimer.running ? page : null
        function onOpenWorktreeRequested() {
            worktreeBranchTimer.asks++
        }
    }
    /// _PGG_AUTO_ACT=commit-branch / -refused / -go / name-branch: the double-click on a graph row that leads to no
    /// branch — none on it, or a tag alone — which asks in the bar over the graph for the name of a branch to make
    /// there and switch to (`CommitBranchFlow`). `commit-branch <行>` ends on the question standing, its box empty and
    /// the pill shut; `-refused <行>=<名前>` types a name the box turns down and ends on its reason up in the tooltip;
    /// `-go <行>=<名前>` types the name, enters it as the box's own Enter does, and the write barrier completes it on
    /// the question's line as it stood at the Enter, then where HEAD went. `--preset tags`: row 2 is the first commit,
    /// with no name; `main` is a name already there. `name-branch <名前>` raises the same question by the commit menu's
    /// `Create branch here…` on the top row, and goes on as `-go`.
    PageStage {
        id: commitBranchTimer
        name: "commit_branch"
        property int row: 0
        /// The name typed into the question before its Enter (`-go`), or the one it turns down (`-refused`); empty for
        /// the run that stops at the question.
        property string naming: ""
        /// Raised by the commit menu's row, not by the row's double-click.
        property bool fromMenu: false
        /// Ends on the name turned down, its reason up (`-refused`).
        property bool refuses: false
        function field() {
            const form = graphPane.askForm
            return form && form.nameField ? form.nameField : null
        }
        // `ask=`: the question stands with its form. `typing=`: its box is up. `box=false`: no name box is open on the
        // row. `typed=`: what the box holds. `refused=` / `answerable=`: the name turned down, and whether the pill can
        // be pressed. `neutral=`: the bar's accent. `marked=`: the row pressed is the row the question marks. `named=`:
        // the heading names that commit by its 8-character id. `tip=` / `why=`: the box's refusal up in the tooltip,
        // and its words. `line=` / `heading=`: the bar's two lines, the heading last — its id is the fixture's.
        function line() {
            const field = commitBranchTimer.field()
            const form = graphPane.askForm
            const oidHex = "" + commitBranchTimer.witnessed("oid")
            return "commit_branch row=" + commitBranchTimer.row
                   + " ask=" + (graphPane.asking && field !== null)
                   + " typing=" + (field !== null && field.visible)
                   + " box=" + (graphPane.namingOid !== "")
                   + " typed=" + (field === null ? "" : field.text)
                   + " refused=" + (field !== null && field.refused)
                   + " tip=" + (field !== null && form.tipShown)
                   + " why=" + (field === null ? "" : form.refusedWhy)
                   + " answerable=" + graphPane.askAnswerable
                   + " neutral=" + graphPane.askNeutral
                   + " marked=" + (oidHex !== "" && graphPane.askOid === oidHex)
                   + " named=" + (oidHex !== "" && graphPane.askLabel.indexOf(oidHex.substring(0, 8)) >= 0)
                   + " line=" + graphPane.askDetail
                   + " heading=" + graphPane.askLabel
        }
        /// The question up, its bar settled and its form built.
        function asked() {
            return { "ask": graphPane.askCard.settled, "form": commitBranchTimer.field() !== null }
        }
        onTriggered: {
            const op = commitBranchTimer
            const item = graphPane.view.itemAtIndex(op.row)
            // The double-click's first press is a click, which picks the row: the details come to the commit the
            // question names, as under a hand.
            if (op.at("start")) {
                if (!Awaited.all("commit_branch_row", { "row": item !== null }))
                    return
                if (op.fromMenu) {
                    op.input("menu", () => {
                        op.witness("oid", item.oid_hex)
                        page.openRowMenu(item.oid_hex)
                    })
                    return
                }
                op.input("clicked", () => {
                    op.witness("oid", item.oid_hex)
                    item.leftClick(Qt.NoModifier)
                })
                return
            }
            if (op.at("clicked")) {
                if (!Awaited.all("commit_branch_picked", {
                        "row": item !== null,
                        "picked": page.selectedOid === op.witnessed("oid"),
                        "details": page.pageDetailsSettled }))
                    return
                op.input("pressed", () => item.doubleClick(Qt.NoModifier))
                return
            }
            if (op.at("menu")) {
                const menu = commitRowMenu
                if (!Awaited.all("commit_branch_menu", { "menu": menu !== null && menu.showing }))
                    return
                op.input("pressed", () => driver.pressRow(menu.branchHereItem))
                return
            }
            if (op.naming === "") {
                op.complete({ "name": "commit_branch_asked", "when": () => op.asked(), "report": () => op.line() })
                return
            }
            if (!Awaited.all("commit_branch_asked", op.asked()))
                return
            // Typed as the box reports typing (`BranchNameForm.nameEdited`): no key reaches it offscreen.
            if (op.at("pressed")) {
                op.input("typed", () => graphPane.askForm.nameEdited(op.naming))
                return
            }
            if (op.refuses) {
                op.complete({
                    "name": "commit_branch_refused",
                    "when": () => Object.assign(op.asked(), { "tip": graphPane.askForm.tipShown }),
                    "report": () => op.line() })
                return
            }
            if (!Awaited.all("commit_branch_answerable", { "answerable": graphPane.askAnswerable }))
                return
            // The question as the Enter found it, which the write barrier reports on (`graph-rename`), then where the
            // write left HEAD: `branch=` the name typed, `at=` on the commit pressed, `ask=` the question down.
            op.witness("asked", op.line())
            driver.reportAtCompletion(() => [op.witnessed("asked"),
                                             "commit_branch_went ask=" + graphPane.asking
                                             + " at=" + (worktree.headOid === op.witnessed("oid"))
                                             + " branch=" + worktree.branch])
            // Enter in the question's box, raised as the box's own `accepted` (no key reaches it offscreen).
            op.input("entered", () => {
                op.field().accepted()
                driver.inputWent(true)
            })
            op.stop()
        }
    }
}
