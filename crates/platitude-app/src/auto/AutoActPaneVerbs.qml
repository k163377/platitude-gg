pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui
import platitude.ui.input

/// The furniture around the panes: the bar between columns, the lane bar, the head pin, the tail footer, and the
/// box a name is typed into.
// `Item` because `QtObject` has no default property to hold the timers below.
Item {
    id: acts

    /// `var`: typing it `AutoActDriver` would be circular — that file builds this one.
    required property var driver

    readonly property var page: driver.page
    readonly property var worktree: driver.worktree
    readonly property var graphModel: driver.graphModel
    readonly property var detailsModel: driver.detailsModel
    readonly property var graphPane: driver.graphPane
    readonly property var detailsPane: driver.detailsPane

    /// The name verbs' argument, `<行>[:<…>]`: the row the box opens on, and what follows the `:` ("" for none).
    function nameRow() {
        const arg = Harness.autoActArg
        const cut = arg.indexOf(":")
        return Number(cut < 0 ? arg : arg.substring(0, cut))
    }
    function nameRest() {
        const arg = Harness.autoActArg
        const cut = arg.indexOf(":")
        return cut < 0 ? "" : arg.substring(cut + 1)
    }

    /// Runs `act` if it is this family's and says whether it was; `AutoActDriver` asks each family in turn.
    function run(act, arg) {
        if (act === "name-box") {
            // The argument is `<行>[:<列幅>]`: the chip column dragged to that width (`0` = its floor, since the
            // metrics clamp a drag), or left at its default. `box_w` − (`label_w` − 2 × `spaceXs`) is how far the box
            // runs past the column into the graph — the box's floor (the whole placeholder) at work. The new tag's
            // box (`Tag name`) fits even the column's floor, so `0` overhangs by 0 here; the floor tells on a
            // rename box opened on a name longer than the column. `box_w=-1` is a run with no delegate on that row,
            // whose picture is no witness either.
            if (arg.indexOf(":") >= 0)
                page.setGraphColumns(Number(acts.nameRest()), graphPane.graphColWManual)
            graphPane.startTagging(graphModel.oidAt(acts.nameRow()))
            driver.reportAtCompletion(() => {
                const boxItem = graphPane.view.itemAtIndex(acts.nameRow())
                return "name_box row=" + acts.nameRow()
                       + " label_w=" + Math.round(graphPane.labelW)
                       + " box_w=" + (boxItem ? Math.round(boxItem.nameBoxWidth) : -1)
            })
        } else if (act === "name-box-drop") {
            // The same box, and a press landing elsewhere while it stands; argument `<行>[:<打つ名前>]`, the row 1 or
            // more (row 0 is WIP). Empty, the box goes with the press; with a name in it, it stays. The name goes in
            // the way a recycled delegate puts it back (`GraphRowDelegate.takeNamingFocus`), so the box on screen
            // holds what the run says.
            graphPane.startTagging(graphModel.oidAt(acts.nameRow()))
            if (acts.nameRest() !== "") {
                graphPane.view.namingText = acts.nameRest()
                const nameItem = graphPane.view.itemAtIndex(acts.nameRow())
                if (nameItem)
                    nameItem.takeNamingFocus()
            }
            page.releasePressedAway(null)
            driver.reportAtCompletion(() => "name_drop box=" + (graphPane.view.namingOid !== "")
                                             + " row=" + acts.nameRow()
                                             + " typed=" + acts.nameRest())
        } else if (act === "graph-tail") {
            graphTailTimer.start()
        } else if (act === "graph-tail-more") {
            tailMoreTimer.start()
        } else if (act === "graph-head" || act === "graph-head-below"
                   || act === "graph-head-back" || act === "graph-head-go"
                   || act === "graph-head-lit") {
            // The runs about a reader elsewhere stand aside from HEAD's row first; then the view goes to the run's
            // edge; the press, the scroll back and the hand are the move after the stand-in is up.
            graphHeadTimer.order = (graphHeadTimer.standsAside ? ["stood_aside"] : []).concat(["edged"])
                .concat(act === "graph-head" || act === "graph-head-below" ? [] : ["moved"])
            graphHeadTimer.start()
        } else if (act === "middle-scroll-exit") {
            middleExitTimer.start()
        } else if (act === "graph-bar" || act === "graph-bar-away"
                   || act === "middle-scroll") {
            // Both want lanes overflowing their column, and no demo repository has that many — so the divider is
            // pulled in.
            page.setGraphColumns(graphPane.labelWManual,
                                 Metrics.laneInset + 2 * Metrics.laneW)
            // `middle-scroll` hands the run on once the drift is in; `-away` takes the pointer off after the send.
            graphPanTimer.order = act === "middle-scroll" ? ["scrolled"]
                                : act === "graph-bar-away" ? ["sent", "left"] : ["sent"]
            graphPanTimer.start()
        } else if (act === "graph-node-reveal") {
            // Lanes overflowing their column, pulled in as for `graph-bar`.
            page.setGraphColumns(graphPane.labelWManual,
                                 Metrics.laneInset + 2 * Metrics.laneW)
            nodeRevealTimer.start()
        } else if (act === "pane-bar" || act === "pane-bar-away") {
            // The details pane's bar, which a page opened on a dirty tree is not showing (`RepoPage.trySelectDefault`);
            // HEAD is the commit `--preset long` gives its eighty files.
            page.activateRow(worktree.headOid)
            paneBarTimer.order = act === "pane-bar-away" ? ["sent", "lit", "left"] : ["sent", "lit"]
            paneBarTimer.start()
        } else if (act === "bar-track") {
            // The file list `--preset long` gives HEAD eighty files for, as `bar-arrow`.
            page.activateRow(worktree.headOid)
            barTrackTimer.start()
        } else if (act === "bar-arrow") {
            // The file list `--preset long` gives HEAD eighty files for, as `pane-bar`.
            page.activateRow(worktree.headOid)
            barArrowTimer.start()
        } else if (act === "text-bar" || act === "text-bar-away") {
            // The argument picks a commit whose body runs past the box — one that fits never moves, and the run waits
            // out its watchdog.
            page.activateRow(graphModel.oidAt(Number(arg)), Number(arg))
            textBarTimer.order = act === "text-bar-away" ? ["rolled", "lit", "left"] : ["rolled", "lit"]
            textBarTimer.start()
        } else if (act === "graph-min") {
            // Pulled past the floor so the clamp answers (the floor is lane 0's co-author badge kept whole). Shot on
            // `--preset co-authors`: the picture holds under a pixel between the tick and the badge, so zoom in and
            // check the badge's outline is not cut.
            page.setGraphColumns(graphPane.labelWManual, 0)
            driver.reportAtCompletion(() => "graph_min w=" + graphPane.graphColW
                                             + " min=" + graphPane.graphColWMin)
        } else if (act === "graph-divider") {
            // `pin-lit` selects the newest commit before the stand-in can light under the hand; both `pin` runs put
            // the stand-in up before the rest.
            graphDividerTimer.order = arg === "pin-lit" ? ["stood_aside", "pinned", "rested"]
                                    : arg === "pin" ? ["pinned", "rested"] : ["rested"]
            graphDividerTimer.start()
        } else if (act === "divider-double") {
            // The log's bar has no geometry while the log is shut.
            if (arg.split(":")[0] === "log")
                page.commandsOpen = true
            dividerDoubleTimer.order = arg.indexOf(":") >= 0 ? ["set", "moved", "doubled"] : ["moved", "doubled"]
            dividerDoubleTimer.start()
        } else {
            return false
        }
        return true
    }
    /// Whether the graph's far-end footer stands on screen whole: `positionViewAtEnd` puts the last *row* at the edge,
    /// and the pane keeps a run-out below.
    function footerShown() {
        const tail = graphPane.view.footerItem
        return {
            "footer": tail !== null && tail.height > 0,
            "whole": tail !== null && tail.y + tail.height <= graphPane.view.contentY + graphPane.view.height + 0.5 }
    }
    /// A ListView builds only near its viewport, so the footer is asked for until it is there (`footerShown`): the
    /// press of the stage that brings it, answering whether it stands.
    function showFooter() {
        const shown = acts.footerShown()
        if (shown.footer && shown.whole)
            return true
        graphPane.view.positionViewAtEnd()
        return false
    }
    // The window cut: the walk stops at a round number of commits and only the footer says so. Waits: the walk having
    // answered (`truncated` starts false = "not asked yet" — app-ui.md §UI 自動化), the footer having a height, and the
    // view having arrived — read off the footer's own place, since `positionViewAtEnd()` is only the ask.
    //
    // `--preset deep` only: the walk stops at `session::DEFAULT_LOG_LIMIT` (2000), which no other preset reaches. The
    // picture: the lanes run on faintly one row past the last node, and the subject column holds the count's line.
    // With `--preset deep-detached` HEAD's stand-in (`graph-head`) and the cut share one frame.
    PageStage {
        id: graphTailTimer
        name: "graph_tail"
        onTriggered: {
            const op = graphTailTimer
            if (!Awaited.all("graph_tail_ready", { "ready": !(graphModel.loading || graphModel.rowTotal === 0) }))
                return
            // The far-end footer asked for, then looked for — on screen whole.
            if (op.at("start") && !op.input("shown", () => acts.showFooter()))
                return
            // The verdict leads with its two halves adjacent: a graph that never cut and a footer that failed to draw
            // frame alike.
            op.complete({
                "name": "graph_tail_shown",
                "when": () => acts.footerShown(),
                "report": () => {
                    const footer = graphPane.view.footerItem
                    return "graph_tail truncated=" + graphModel.truncated
                           + " shown=" + (footer !== null && footer.visible)
                           + " walked=" + graphModel.walkedTotal
                           + " rows=" + graphPane.view.count
                           + " height=" + (footer !== null ? Math.round(footer.height) : -1)
                           + " lanes=" + graphModel.tailGeometry.length
                } })
        }
    }
    // The press on that cut (`GraphTailFooter.loadMore`, the MouseArea handler's one line — verify-ui スキル
    // 「注入はハンドラ本体そのものへ入れる」). The new rows must arrive under the ones being read: a window regrown by
    // restarting the stream lands the same count, so `restarted=` / `held=` compare with the state before the press,
    // taken on the press's own frame. `--preset deep` only; the picture has no footer at the end and every lane closed
    // by the last row.
    PageStage {
        id: tailMoreTimer
        name: "graph_tail_more"
        order: ["shown", "pressed"]
        onTriggered: {
            const op = tailMoreTimer
            if (op.at("start")) {
                // The footer is read only up to the press: this preset's step reaches the end of history, so it goes.
                if (!Awaited.all("graph_tail_more_ready", {
                        "ready": !(graphModel.loading || graphModel.rowTotal === 0) }))
                    return
                // Asked for, then looked for (as in `graph-tail`).
                if (!op.input("shown", () => acts.showFooter()))
                    return
            }
            if (op.at("shown")) {
                const tail = graphPane.view.footerItem
                if (!op.input("pressed", () => {
                        op.witness("walked", graphModel.walkedTotal)
                        op.witness("resets", graphModel.resetCount)
                        op.witness("row", graphPane.view.firstVisibleRow())
                        const taken = op.witness("taken", tail.loadMore())
                        // The ring, read on the press's frame: it and the footer are gone by the time of the picture.
                        op.witness("waiting", taken && tail.waiting)
                    }))
                    return
            }
            if (!op.witnessed("taken")) {
                op.complete({ "when": () => ({}), "report": () => "graph_tail_more taken=false" })
                return
            }
            // The wider walk lands as one replacement: rows and the footer's number arrive as `growing` comes off.
            op.complete({
                "name": "graph_tail_more_grown",
                "when": () => ({ "grown": !graphModel.growing,
                                 "walked": graphModel.walkedTotal !== op.witnessed("walked") }),
                "report": () => "graph_tail_more taken=true"
                                + " waiting=" + op.witnessed("waiting")
                                + " restarted=" + (graphModel.resetCount !== op.witnessed("resets"))
                                + " held=" + (graphPane.view.firstVisibleRow() === op.witnessed("row"))
                                + " truncated=" + graphModel.truncated
                                + " step=" + graphModel.windowStep
                                + " walked=" + graphModel.walkedTotal
                                + " was=" + op.witnessed("walked")
                                + " rows=" + graphPane.view.count })
        }
    }
    // The stand-in for a HEAD scrolled off the graph (`GraphHeadPin`): each run sends the view to an edge, then reads
    // the stand-in itself. `headRow` is -1 until the walk answers, and the chips arrive a pass behind the rows.
    PageStage {
        id: graphHeadTimer
        name: "graph_head"
        /// Whether this run is moved off HEAD's row first. While HEAD is selected the stand-in wears the selection's
        /// ground (`picked=`) and does not light under the pointer, so the runs about a reader elsewhere select the
        /// newest commit first — the page opens on HEAD's (`RepoPage.trySelectDefault`). These three want
        /// `--preset deep-detached`, whose HEAD is not the newest commit: under `deep` HEAD is row 0, the row the page
        /// opens on, so `-go`'s `landed=true` holds with the press unwired and `-lit` has nothing to light. `-below`
        /// is the one form on the bottom edge. `graph-head` / `-back` run on `deep`, the stand-in wearing the
        /// selection.
        readonly property bool standsAside: Harness.autoAct === "graph-head-below"
                                            || Harness.autoAct === "graph-head-go"
                                            || Harness.autoAct === "graph-head-lit"
        readonly property bool below: Harness.autoAct === "graph-head-below"
        function line() {
            const row = graphModel.headRow
            // The judged answers lead, adjacent and in the longest `must_say`'s order: each claims one unbroken
            // stretch of the line, word for word (`verify::contract::says`), and the shorter stop after fewer words.
            return "graph_head shown=" + graphPane.headPin.visible
                   + " above=" + graphPane.headPin.rowAbove
                   + " onScreen=" + graphPane.view.rowOnScreen(row)
                   + " lit=" + graphPane.headPin.lit
                   + " landed=" + (graphPane.view.currentIndex === row)
                   // The stand-in carrying the selection, read off its ground; with `landed=` it checks the wiring.
                   + " picked=" + graphPane.headPin.picked
                   // The list's top sliver it keeps above itself — same-coloured ground a picture barely shows.
                   + " room=" + Math.round(graphPane.headPin.topRoom)
                   + " row=" + row
                   + " at=" + graphPane.view.currentIndex
                   // What it leaves the list's scroll bar (a picture cannot say); zero would make the trough answer
                   // with a jump to HEAD.
                   + " bar=" + Math.round(graphPane.headPin.barRoom)
        }
        /// Whether the stand-in is up on this run's edge.
        function edge() {
            return graphPane.headPin.visible && graphPane.headPin.rowAbove !== graphHeadTimer.below
        }
        /// The view sent to this run's edge, asked again each beat until the stand-in is up there on a settled page:
        /// one told to go to its end before laying its rows out stops at the end it knows, and a read landing after
        /// it (the landing's anchor, which centres the current row) takes the view off the edge again. Taken on an
        /// unsettled page, the input is in and the edge it waits on is gone for good.
        function sendToEdge() {
            if (graphHeadTimer.edge())
                return PageSettled.settled(page)
            if (graphHeadTimer.below)
                graphPane.view.positionViewAtBeginning()
            else
                graphPane.view.positionViewAtEnd()
            return false
        }
        /// The move of `graph-head-back` / `graph-head-go`, made again while it has not taken: asked once and lost,
        /// nothing else brings HEAD's row back. Answers whether the stand-in stepped aside for the row.
        function moveBack() {
            if (Harness.autoAct === "graph-head-go") {
                if (graphPane.headPin.visible)
                    graphPane.headPin.activated(graphPane.headPin.headRow, Qt.NoModifier)
                return !graphPane.headPin.visible
            }
            if (!graphPane.view.rowOnScreen(graphModel.headRow))
                graphPane.view.positionViewAtBeginning()
            return graphPane.view.rowOnScreen(graphModel.headRow)
        }
        onTriggered: {
            const op = graphHeadTimer
            const act = Harness.autoAct
            if (!Awaited.all("graph_head_rows", { "rows": !(graphModel.loading || graphModel.rowTotal === 0),
                                                  "head": graphModel.headRow >= 0,
                                                  "chips": graphModel.headLabels.length > 0 }))
                return
            if (op.at("start") && op.standsAside) {
                if (!op.input("stood_aside", () => {
                        const top = graphModel.newestCommitRow()
                        if (top >= 0 && top !== graphModel.headRow)
                            page.activateRow(graphModel.oidAt(top), top)
                    }))
                    return
            }
            // The stand-in has to be up on this run's edge first: the runs about it going would call an empty band a
            // success, and a preset whose HEAD starts off the bottom hands the others one nobody scrolled for.
            if ((op.at("start") || op.at("stood_aside")) && !op.input("edged", () => op.sendToEdge()))
                return
            if (op.at("edged")) {
                // The row stood aside to and the view's move are the page's reads: waited for before the run moves
                // on or answers, since the forms that end here (`below`, `lit`) have no later wait of their own.
                if (!Awaited.all("graph_head_page", { "page": PageSettled.settled(page) }))
                    return
                if (act === "graph-head-lit") {
                    // Hover cannot be injected, so the hand is put where the pointer's own arrival would put it: on
                    // the pane's hand (`HandWatch.stir`), over the stand-in's words, which the stand-in reads it off.
                    if (!op.input("moved", () => {
                            const pin = graphPane.headPin
                            const words = pin.mapToItem(
                                null, Qt.point(pin.labelWidth + pin.graphColWidth + Theme.spaceLg, pin.rowMidY))
                            graphPane.hand.stir(words)
                        }))
                        return
                } else if (act === "graph-head-back" || act === "graph-head-go") {
                    if (!op.input("moved", () => op.moveBack()))
                        return
                }
            }
            if (act === "graph-head-back" || act === "graph-head-go") {
                // Both are judged on the row being on screen (the stand-in stepped aside); a press also on the
                // selection, whose read is the page's (`PageSettled`).
                op.complete({
                    "name": "graph_head_landed",
                    "when": () => ({
                        "pin": !graphPane.headPin.visible,
                        "row": graphPane.view.rowOnScreen(graphModel.headRow),
                        "picked": Harness.autoAct !== "graph-head-go"
                                  || graphPane.view.currentIndex === graphModel.headRow,
                        "page": PageSettled.settled(page) }),
                    "report": () => op.line() })
                return
            }
            op.complete({
                "name": "graph_head_page",
                "when": () => ({ "edge": op.edge(), "page": PageSettled.settled(page) }),
                "report": () => op.line() })
        }
    }
    // A double-click on a boundary, as a hand does it (`Harness.doubleClickLeft`) at the boundary's middle: a split
    // bar's presses reach the bar through the window's watcher and the page's wiring (`SplitBarWatch.pressOn`; when
    // they make a double is the app's `presses::split` test's), a graph divider's reach its own area, which Qt Gui
    // hands the double-click event it makes of them (`ColumnDivider`; the app's `presses::double`). The page's own
    // handlers take it from there (the `clicked` witness says the presses went in). The argument is the boundary, and
    // after a `:` what the page is set to first: `rail` folds the left menu by hand, `wide` widens the right pane a
    // step — what the reader may have done to the room before double-clicking (not on `sidebar`, whose bar the fold
    // takes away). The window's own size and whether it is maximised come from `--screen` and a `--config-dir` whose
    // state.toml says so. A boundary standing where the double-click would put it is then moved off, through the
    // setters the headless checks use: a side pane a step past its default, the log a step short of it, the chip column
    // at its widest, the lanes at their floor. One standing elsewhere already — the room has it there, as a narrow
    // window holds a side pane under its default — stays, since a window may have no room for the step. Either way it
    // is read there (`was=`). A window at its floor holds the side panes where its room has them, past what the rule
    // asks, so its double-click changes nothing there: no line runs one.
    //
    // `fits=` is the boundary moved and laid out where this run works the rule out for itself, the share included: a
    // first launch's size scaled by how much of a maximised window this one has (`share=`, read off the screen and the
    // window here — `PageLayout`'s shares are not asked), down to the floor; the lanes no wider than the graph's. The
    // default window is under no screen of its own (the platform's is 800 wide), so `share=1`; `--screen 1920x1080`
    // stands it at three quarters of one. `sidebar` / `details` / `log` on `--preset basic`, `label` on `--preset
    // longnames` (names past a first launch's width), `graph` on `--preset stashes` (three lanes: the graph's own stop).
    PageStage {
        id: dividerDoubleTimer
        name: "divider_double"
        /// The boundary the argument names, and what the page is set to first.
        readonly property string place: Harness.autoActArg.split(":")[0]
        readonly property string setUp: Harness.autoActArg.indexOf(":") >= 0 ? Harness.autoActArg.split(":")[1] : ""
        readonly property bool split: place === "sidebar" || place === "details" || place === "log"
        /// How far a split bar's pane is moved off its default: any step the default window has room for.
        readonly property real off: 80
        /// How much `wide` adds to the right pane: a step the default window has room for beside the graph's floor.
        readonly property real widen: 240
        /// The boundary's measure as laid out: the pane's width, the log's height, or the graph column's width.
        function measure() {
            const place = dividerDoubleTimer.place
            return Math.round(place === "sidebar" ? driver.sidebarPane.width
                              : place === "details" ? page.stateDetailsWidth
                              : place === "log" ? (page.commandsPane !== null ? page.commandsPane.height : 0)
                              : place === "label" ? graphPane.labelW : graphPane.graphColW)
        }
        /// A first launch's size for a split bar's pane.
        function defaultOf() {
            const place = dividerDoubleTimer.place
            return place === "sidebar" ? AppBackend.defaultSidebarWidth()
                   : place === "details" ? AppBackend.defaultDetailsWidth() : AppBackend.defaultCommandsHeight()
        }
        /// Whether the page stands as `setUp` asks.
        function setStands() {
            const op = dividerDoubleTimer
            return op.setUp === "rail" ? page.listFolded
                : op.setUp === "wide" ? page.stateDetailsWidth === AppBackend.defaultDetailsWidth() + op.widen
                : true
        }
        function setPage() {
            const op = dividerDoubleTimer
            if (op.setUp === "rail")
                page.foldByHand(true)
            else if (op.setUp === "wide")
                page.setDetailsWidth(AppBackend.defaultDetailsWidth() + op.widen)
        }
        /// Where the move leaves the boundary.
        function movedTo() {
            const op = dividerDoubleTimer
            if (op.place === "log")
                return op.defaultOf() - op.off
            if (op.split)
                return op.defaultOf() + op.off
            return Math.round(op.place === "label" ? graphPane.metrics.labelColWMax : graphPane.graphColWMin)
        }
        /// Moves the boundary off where the double-click puts it, unless the room has it elsewhere already.
        function moveOff() {
            const op = dividerDoubleTimer
            op.witness("stoodOff", op.measure() !== op.want())
            if (op.witnessed("stoodOff"))
                return
            if (op.place === "sidebar")
                page.setSidebarWidth(op.movedTo())
            else if (op.place === "details")
                page.setDetailsWidth(op.movedTo())
            else if (op.place === "log")
                page.setCommandsHeight(op.movedTo())
            else if (op.place === "label")
                page.setGraphColumns(graphPane.metrics.labelColWMax, graphPane.graphColWManual)
            else
                page.setGraphColumns(graphPane.labelWManual, 0)
        }
        /// The boundary's middle, in the window: a split bar's, or a graph divider's grab, which stands half the
        /// splitter's width either side of where the column ends (`GraphColumnDividers.labelX` / `graphDividerX`).
        function middle() {
            const op = dividerDoubleTimer
            if (op.split) {
                const bar = page.splitBarFor(op.place)
                return bar.mapToItem(null, bar.width / 2, bar.height / 2)
            }
            const dividers = graphPane.columnDividers
            const x = (op.place === "label" ? dividers.labelX : dividers.graphDividerX) + Theme.splitterWidth / 2
            return dividers.mapToItem(null, x, dividers.height / 2)
        }
        function doubleClick() {
            const at = dividerDoubleTimer.middle()
            dividerDoubleTimer.witness("clicked", Harness.doubleClickLeft(Math.round(at.x), Math.round(at.y)))
        }
        /// How much of a maximised window this one has, worked out here: the screen's work area where it is the one
        /// screen, else the screen; the page itself in a window maximised; the graph's against the graph pane of a
        /// maximised window with the side panes at a first launch's widths, the list on the fold it stands on.
        function share() {
            const op = dividerDoubleTimer
            const shown = page.Window.visibility
            const maximised = shown === Window.Maximized || shown === Window.FullScreen
            const one = Qt.application.screens.length === 1
            const roomW = one ? page.Screen.desktopAvailableWidth : page.Screen.width
            const roomH = one ? page.Screen.desktopAvailableHeight : page.Screen.height
            const fullW = maximised ? page.width : roomW - (page.Window.width - page.width)
            const fullH = maximised ? page.height : roomH - (page.Window.height - page.height)
            if (op.place === "log")
                return fullH > 0 ? Math.min(1, page.height / fullH) : 1
            if (op.split)
                return fullW > 0 ? Math.min(1, page.width / fullW) : 1
            const graphW = fullW - (page.sidebarCollapsed ? Theme.railWidth : AppBackend.defaultSidebarWidth())
                           - AppBackend.defaultDetailsWidth() - 2 * Theme.splitterWidth
            return graphW > 0 ? Math.min(1, graphPane.width / graphW) : 1
        }
        /// Where the rule puts the boundary: a first launch's size scaled by `share`, down to the floor; the chips no
        /// wider than the pane leaves them, the lanes no wider than the graph's.
        function want() {
            const op = dividerDoubleTimer
            const share = op.share()
            const columns = graphPane.metrics
            if (op.place === "label")
                return Math.round(Math.max(columns.labelColWMin,
                                           Math.min(columns.labelColW * share, columns.labelColWMax)))
            if (op.place === "graph")
                return Math.round(Math.max(columns.graphColWMin,
                    Math.min((Metrics.laneInset + Metrics.graphDefaultLanes * Metrics.laneW + Theme.spaceSm) * share,
                             columns.graphFullW, graphPane.width - graphPane.labelW - Metrics.messageMinW)))
            const floor = op.place === "sidebar" ? driver.sidebarPane.minOpenWidth
                                                 : page.boundaryFloor(op.place === "log")
            return Math.max(floor, Math.round(op.defaultOf() * share))
        }
        /// The double-click, with what it starts from and where the rule says it lands, read in the same breath.
        function doubleWitnessed() {
            const op = dividerDoubleTimer
            op.witness("was", op.measure())
            op.witness("share", op.share())
            op.witness("want", op.want())
            op.doubleClick()
        }
        function line() {
            const op = dividerDoubleTimer
            const now = op.measure()
            const was = op.witnessed("was")
            const want = op.witnessed("want")
            return "divider_double case=" + Harness.autoActArg + " was=" + was + " now=" + now
                   + " share=" + op.witnessed("share").toFixed(2) + " want=" + want
                   + " clicked=" + op.witnessed("clicked") + " fits=" + (now === want && was !== want)
        }
        onTriggered: {
            const op = dividerDoubleTimer
            if (op.at("start")) {
                if (!Awaited.all("divider_double_ready", {
                        "rows": !(graphModel.loading || graphModel.rowTotal < 2),
                        "laid": op.measure() > 0,
                        "bar": !op.split || page.splitBarFor(op.place) !== null }))
                    return
                if (op.setUp !== "")
                    op.input("set", () => op.setPage())
                else
                    op.input("moved", () => op.moveOff())
                return
            }
            if (op.at("set")) {
                if (!Awaited.all("divider_double_set", { "set": op.setStands(), "page": PageSettled.settled(page) }))
                    return
                op.input("moved", () => op.moveOff())
                return
            }
            if (op.at("moved")) {
                if (!Awaited.all("divider_double_moved", {
                        "moved": op.witnessed("stoodOff") || op.measure() === op.movedTo(),
                        "page": PageSettled.settled(page) }))
                    return
                op.input("doubled", () => op.doubleWitnessed())
                return
            }
            // Laid out once it has moved, or at once where the rule leaves it where the move did — `fits=` says no.
            op.complete({
                "when": () => ({ "taken": op.measure() !== op.witnessed("was")
                                          || op.witnessed("want") === op.witnessed("was"),
                                 "page": PageSettled.settled(page) }),
                "report": () => op.line() })
        }
    }
    // The pointer resting on the graph divider, and the pane's hand with it. The hand rests on the row under the
    // selection, so a picked ground and a lit one both stand under the line; with `pin` it rests on HEAD's
    // stand-in instead, which a view sent to its end puts up at the top edge (`--preset deep`). `pin-lit` selects the
    // newest commit first, so the stand-in lights under the hand rather than wearing the selection — HEAD has to be
    // another commit (`--preset deep-detached`). The divider's pointer rests over its row once: the row's seat decides
    // on its card after the rest, and the run ends on that decision (`PageSettled`), not inside it. `pin`'s `ruled=` is
    // the line the stand-in draws over its own ground (`GraphHeadPin.lines`); the rest of its band cutting the line is
    // right.
    //
    // The narrowing side moves with a single lane too: `--preset noremote` (one) and `basic` (two) both answer
    // `line=true refuses=false`, `max=` less `min=` being the room. `refuses=true` comes only from a window that
    // crushes the max onto the floor, never the default one — a resting pointer shows no ring by design
    // (規約 §掴める境界は答える「輪はドラッグで出す」); the drag that hits the max is `divider-refuse graph-max`. `shown=` is
    // the MouseArea being there: the OS cursor is in no PNG, so how it overlaps is for a real window.
    PageStage {
        id: graphDividerTimer
        name: "graph_divider"
        /// The rows on screen wearing a highlight ground, and how many of them draw the graph divider's line again over
        /// it (`GraphRowDelegate.groundLines`) — the line as drawn, not its conditions.
        function ruledRows() {
            const view = graphPane.view
            let grounds = 0
            let ruled = 0
            for (let row = view.firstVisibleRow(); row < graphModel.rowTotal; row++) {
                const item = view.itemAtIndex(row)
                if (item === null || item.y >= view.contentY + view.height)
                    break
                if (!item.selected && !item.lit && !item.marked)
                    continue
                grounds++
                if (item.groundLines !== null && item.groundLines.graphShown)
                    ruled++
            }
            return " grounds=" + grounds + " ruled=" + ruled
        }
        /// Whether HEAD's stand-in is up at the top edge.
        function pinUp() {
            return graphPane.headPin.visible && graphPane.headPin.rowAbove
        }
        onTriggered: {
            const op = graphDividerTimer
            if (!Awaited.all("graph_divider_rows", { "rows": !(graphModel.loading || graphModel.rowTotal < 2) }))
                return
            const pin = graphPane.headPin
            const arg = Harness.autoActArg
            if (arg === "pin" || arg === "pin-lit") {
                if (arg === "pin-lit" && op.at("start")) {
                    // HEAD's row is known before the stand-in can stand, so the newest commit is told apart from it —
                    // once, or the view would never stay at its end.
                    if (!Awaited.all("graph_divider_head", { "head": graphModel.headRow >= 0 }))
                        return
                    if (!op.input("stood_aside", () => {
                            const top = graphModel.newestCommitRow()
                            if (top >= 0 && top !== graphModel.headRow)
                                page.activateRow(graphModel.oidAt(top), top)
                        }))
                        return
                }
                // The view sent to its end, asked again each beat until the stand-in is up at the top edge.
                if ((op.at("start") || op.at("stood_aside")) && !op.input("pinned", () => {
                        if (op.pinUp())
                            return true
                        graphPane.view.positionViewAtEnd()
                        return false
                    }))
                    return
                // The row `pin-lit` selected has its read and the view its place (`PageSettled`).
                if (op.at("pinned")) {
                    if (!Awaited.all("graph_divider_pin_page", { "page": PageSettled.settled(page) }))
                        return
                    op.input("rested", () => {
                        graphPane.restDividerPointer(true, pin.y + pin.rowMidY)
                    })
                    return
                }
                op.complete({
                    "name": "graph_divider_pin_landed",
                    "when": () => ({ "pin": op.pinUp(), "page": PageSettled.settled(page) }),
                    "report": () => "graph_divider_pin shown=" + graphPane.headPin.visible
                                    + " ruled=" + graphPane.headPin.lines.graphShown
                                    + " line=" + graphPane.graphDividerLineShown
                                    + " picked=" + graphPane.headPin.picked
                                    + " lit=" + graphPane.headPin.lit })
                return
            }
            const below = graphPane.view.itemAtIndex(graphPane.view.currentIndex + 1)
            if (!Awaited.all("graph_divider_row", { "row": below !== null }))
                return
            if (!op.at("rested")) {
                if (!Awaited.all("graph_divider_row_page", { "page": PageSettled.settled(page) }))
                    return
                op.input("rested", () => {
                    graphPane.restDividerPointer(true, below.mapToItem(graphPane, Qt.point(0, below.height / 2)).y)
                })
                return
            }
            op.complete({
                "name": "graph_divider_row_landed",
                "when": () => ({ "page": PageSettled.settled(page) }),
                "report": () => "graph_divider shown=" + graphPane.graphDividerShown
                                + " line=" + graphPane.graphDividerLineShown
                                + " refuses=" + graphPane.graphDividerRefuses
                                + " lanes=" + graphModel.maxLanes
                                + " max=" + Math.round(graphPane.graphColWMax)
                                + " min=" + Math.round(graphPane.graphColWMin)
                                + op.ruledRows() })
        }
    }
    // The lane column has to have taken its narrower width before there is anywhere to pan to, or a bar worth wanting.
    // The bar is also bright while the hand is on it, which the headless hand never is (`Hand.away`). `middle-scroll`
    // shoots on `--preset stashes`: three lanes give a thumb at six tenths, which a picture can read.
    PageStage {
        id: graphPanTimer
        name: "graph_pan"
        onTriggered: {
            const op = graphPanTimer
            if (!Awaited.all("graph_pan_ready", { "ready": !(graphPane.graphXMax <= 0) }))
                return
            // The pointer is what puts this bar on screen (`GraphLaneBar`), rested on the pane with the
            // first press; `-away` checks it goes too.
            if (Harness.autoAct === "middle-scroll") {
                // The middle click, then a sideways drift. The argument is the column clicked — only the lanes take the
                // drift (`GraphPane`'s `MiddleAutoScroll`).
                if (!op.input("scrolled", () => {
                        graphPane.restPointer(true)
                        const y = graphPane.height / 2
                        const x = Harness.autoActArg === "message"
                                ? graphPane.labelW + graphPane.graphColW + Theme.spaceXl
                                : graphPane.labelW + Theme.spaceSm
                        graphPane.startAutoScroll(Qt.point(x, y))
                        graphPane.driftPointer(Qt.point(x + graphPane.width, y))
                    }))
                    return
                op.stop()
                middleScrollTimer.start()
                return
            }
            // Sending the lanes brings the bar to full ink (デザイン規約 §QML 実装ルール のバーの明るさ).
            if (op.at("start")) {
                op.input("sent", () => {
                    graphPane.restPointer(true)
                    graphPane.metrics.panTo(graphPane.graphXMax / 2)
                })
                return
            }
            if (Harness.autoAct === "graph-bar-away" && op.at("sent")) {
                if (!op.input("left", () => {
                        graphPane.restPointer(false)
                    }))
                    return
            }
            // The rise is animated, so the tick the send landed on would report the way there.
            op.complete({
                "name": "graph_pan_lit",
                "when": () => ({ "ink": Harness.autoAct !== "graph-bar" || graphPane.laneBarInk >= 1 }),
                "report": () => "graph_bar shown=" + graphPane.laneBarShown
                                + " ink=" + Math.round(graphPane.laneBarInk * 100) / 100
                                + " overflow=" + Math.round(graphPane.graphXMax) })
        }
    }
    // _PGG_AUTO_ACT=graph-node-reveal [lanes|keys|right|menukey|jump|chosen|find]: a commit clicked, stepped onto or
    // jumped to whose node lies past the lane column's edge dashes the lanes to it (`GraphColumnMetrics.revealLane`)
    // — the row's own press (`GraphRowDelegate.leftClick`); with `lanes` the lane strip's click, a press and a release
    // that did not travel (`GraphLanePan.clickAt`); with `keys` an arrow press onto the row from the one above it, or
    // below for the first (`GraphPane.stepRow`, the step the arrows' handlers take — the row it steps from is put down
    // without a move, `setCurrentRow`); with `right` the row's right-click (`GraphRowDelegate.askMenu`, the handler's
    // body) and with `menukey` the menu key on it (`GraphPane.menuFromKeys`), each menu put away before the next
    // (`CommitRowMenu.dismiss`, as the second press would close it); with `jump` the door the left panel, a card's name
    // and a parent's link share (`RepoPage.jumpToRef`); with `chosen` a click in the right pane's list of held commits
    // (`RepoPage.showChosen`); with `find` the row's subject typed into the find card (`GraphFind.goToMatch`). The lanes
    // go to the far end first, so the first lands on a lane-0 row past the left edge (back to rest) and the second on
    // a row of the farthest lane past the right edge (out to the end again): both edges, and the picture is the lanes
    // panned with that row's node whole. `--preset stashes` has three lanes, one past the two the column is pulled in
    // to. `*_was` is witnessed before each, `*_dashes` in its press (on its way, not there yet), `*_shown` / `*_x` once
    // the dash is over (`GraphPane.placing`).
    PageStage {
        id: nodeRevealTimer
        name: "node_reveal"
        order: ["panned", "near", "far"]
        readonly property string via: Harness.autoActArg === "" ? "row" : Harness.autoActArg
        /// The farthest lane the history draws.
        function farLane() {
            return graphModel.maxLanes - 1
        }
        /// The first commit row on screen whose node stands on `lane`, or null.
        function rowOnLane(lane) {
            const view = graphPane.view
            for (let i = 0; i < view.count; i++) {
                const item = view.itemAtIndex(i)
                if (item && !item.isWip && !item.carried && item.node_lane === lane)
                    return item
            }
            return null
        }
        /// Whether the node on `lane` lies whole in the lane column as the lanes stand — `GraphLaneCell`'s node.
        function nodeWhole(lane) {
            const mid = Metrics.laneInset + lane * Metrics.laneW + Metrics.laneW / 2 - graphPane.graphX
            return mid - Metrics.nodeIcon / 2 >= 0 && mid + Metrics.nodeIcon / 2 <= graphPane.graphColW
        }
        function click(item) {
            if (nodeRevealTimer.via === "keys") {
                const from = item.index > 0 ? item.index - 1 : item.index + 1
                graphPane.setCurrentRow(from)
                return graphPane.stepRow(item.index - from, false)
            }
            if (nodeRevealTimer.via === "lanes") {
                const strip = graphPane.lanePan
                return strip.clickAt(Qt.point(1, item.mapToItem(strip, Qt.point(0, item.height / 2)).y))
            }
            if (nodeRevealTimer.via === "right" || nodeRevealTimer.via === "menukey") {
                if (acts.driver.commitMenu.visible)
                    acts.driver.commitMenu.dismiss()
                if (nodeRevealTimer.via === "right") {
                    item.askMenu()
                    return true
                }
                graphPane.view.takeKeyboard()
                graphPane.setCurrentRow(item.index)
                return graphPane.menuFromKeys()
            }
            if (nodeRevealTimer.via === "jump")
                page.jumpToRef(item.oid_hex)
            else if (nodeRevealTimer.via === "chosen")
                page.showChosen(item.oid_hex)
            else if (nodeRevealTimer.via === "find") {
                // Assigning the text runs the search a keystroke runs (the `find` verb).
                page.startFind()
                graphPane.findCard.query = item.subject
            } else
                item.leftClick(Qt.NoModifier)
            return true
        }
        onTriggered: {
            const op = nodeRevealTimer
            const near = op.rowOnLane(0)
            const far = op.rowOnLane(op.farLane())
            if (op.at("start")) {
                if (!Awaited.all("node_reveal_ready", {
                    "overflow": graphPane.graphXMax > 0,
                    "rows": !!near && !!far && op.farLane() > 1,
                    "page": PageSettled.settled(page) }))
                    return
                op.input("panned", () => {
                    graphPane.metrics.panTo(graphPane.graphXMax)
                })
                return
            }
            if (op.at("panned")) {
                if (!Awaited.all("node_reveal_near", { "row": !!near }))
                    return
                if (!op.kept("near_was"))
                    op.witness("near_was", op.nodeWhole(0))
                op.input("near", () => {
                    if (!op.click(near))
                        return false
                    op.witness("near_dashes", graphPane.metrics.lanesDashing)
                    return true
                })
                return
            }
            if (op.at("near")) {
                // Inside the double-click window a second click would be half a double-click; inside the arrows'
                // settle a second step would be read only once the settle ran out (`GraphRowWalk.noteStep`); the
                // near node is read once its dash is over.
                if (!Awaited.all("node_reveal_far", {
                    "row": !!far,
                    "window": !graphPane.view.clickGuarded,
                    "settle": !graphPane.stepSettling,
                    "dashed": !graphPane.placing }))
                    return
                if (!op.kept("near_shown")) {
                    op.witness("near_shown", op.nodeWhole(0))
                    op.witness("near_x", Math.round(graphPane.graphX))
                    op.witness("far_was", op.nodeWhole(op.farLane()))
                }
                op.input("far", () => {
                    if (!op.click(far))
                        return false
                    op.witness("far_dashes", graphPane.metrics.lanesDashing)
                    return true
                })
                return
            }
            // `page` holds the dash too (`GraphPane.placing`): `far_shown` is read where it landed.
            op.complete({
                "name": "node_reveal_landed",
                "when": () => ({ "page": PageSettled.settled(page), "settle": !graphPane.stepSettling }),
                "report": () => "graph_node_reveal via=" + op.via
                                + " near_was=" + op.witnessed("near_was")
                                + " near_dashes=" + op.witnessed("near_dashes")
                                + " near_shown=" + op.witnessed("near_shown")
                                + " near_x=" + op.witnessed("near_x")
                                + " far_was=" + op.witnessed("far_was")
                                + " far_dashes=" + op.witnessed("far_dashes")
                                + " far_shown=" + op.nodeWhole(op.farLane())
                                + " at_end=" + (Math.round(graphPane.graphX) === Math.round(graphPane.graphXMax))
                                + " lane=" + op.farLane()
                                + " x=" + Math.round(graphPane.graphX)
                                + " max=" + Math.round(graphPane.graphXMax) })
        }
    }
    // The panels' own bar (`PaneScrollBar`): bright while the reader sends the list, back to the divider ink once they
    // leave (デザイン規約 §QML 実装ルール のバーの明るさ) — the pair is the claim, in order: sent, then seen at full ink —
    // a slab that dims without having been bright proves nothing. The send is a plain `contentY` write (`changes-step`
    // owns the arrows).
    PageStage {
        id: paneBarTimer
        name: "pane_bar"
        onTriggered: {
            const op = paneBarTimer
            const view = detailsPane.filesWalk.view
            const bar = detailsPane.filesBar
            // Laid out and with somewhere to go, or the run would go green on no bar at all.
            if (!Awaited.all("pane_bar_ready", {
                "rows": !!view && view.count > 0,
                "sized": !!view && view.height > 0,
                "overflows": !!view && view.contentHeight > view.height + 1 }))
                return
            if (op.at("start")) {
                // Brightness wants the reader inside and the range sent; hover cannot be injected, so the property a
                // real pointer writes is set (`AutoScrollBar.inArea`).
                op.input("sent", () => {
                    bar.inArea = true
                    view.contentY = (view.contentHeight - view.height) / 2
                })
                return
            }
            if (op.at("sent")) {
                if (!Awaited.all("pane_bar_lit", { "lit": Qt.colorEqual(bar.slabColor, Theme.borderDefault) }))
                    return
                op.advance("lit")
                // Only the reader leaving puts the slab back down.
                if (Harness.autoAct === "pane-bar-away" && !op.input("left", () => {
                        bar.inArea = false
                    }))
                    return
            }
            // The slab as the claim has it: still at full ink, or for `-away` back down.
            const away = Harness.autoAct === "pane-bar-away"
            op.complete({
                "name": away ? "pane_bar_dim" : "pane_bar_lit",
                "when": () => Harness.autoAct === "pane-bar-away"
                              ? ({ "dim": Qt.colorEqual(detailsPane.filesBar.slabColor, Theme.bgElevated) })
                              : ({ "lit": Qt.colorEqual(detailsPane.filesBar.slabColor, Theme.borderDefault) }),
                "report": () => "pane_bar ink=" + detailsPane.filesBar.slabColor
                                + " at=" + Math.round(detailsPane.filesWalk.view.contentY)
                                + " rows=" + detailsPane.filesWalk.view.count })
        }
    }
    // The description box's see-through bar (デザイン規約 §色 スクロールバー), read as a pair: the two ink steps are a
    // quarter apart, which a picture answers badly. The box is a `ScrollView` whose flickable never calls itself
    // moving, so the notch goes in the way the wheel's does (`DescriptionBox.rollBy`).
    PageStage {
        id: textBarTimer
        name: "text_bar"
        onTriggered: {
            const op = textBarTimer
            // The commit has to have arrived, or the box holds no text.
            if (!Awaited.all("text_bar_ready", {
                "ready": !(detailsModel.loading || detailsModel.shaHex !== page.selectedOid) }))
                return
            if (op.at("start")) {
                // The reader in the box, then one notch down, repeated until the box has moved.
                op.input("rolled", () => {
                    detailsPane.holdDescriptionBar(true)
                    detailsPane.rollDescription(-120)
                    return detailsPane.descriptionAt > 0
                })
                return
            }
            if (op.at("rolled")) {
                if (!Awaited.all("text_bar_lit", { "lit": detailsPane.descriptionBarInk >= 1 }))
                    return
                op.advance("lit")
                // Only the reader leaving puts the ink back down.
                if (Harness.autoAct === "text-bar-away" && !op.input("left", () => {
                        detailsPane.holdDescriptionBar(false)
                    }))
                    return
            }
            // All the way down to the idle step (0.3 — デザイン規約 §QML 実装ルール のバーの明るさ); a tick inside the
            // fall reports the descent. Without `-away`, the ink still at full.
            const away = Harness.autoAct === "text-bar-away"
            op.complete({
                "name": away ? "text_bar_dim" : "text_bar_lit",
                "when": () => Harness.autoAct === "text-bar-away"
                              ? ({ "dim": detailsPane.descriptionBarInk <= 0.305 })
                              : ({ "lit": detailsPane.descriptionBarInk >= 1 }),
                "report": () => "text_bar ink=" + Math.round(detailsPane.descriptionBarInk * 100) / 100
                                + " at=" + Math.round(detailsPane.descriptionAt) })
        }
    }
    // _PGG_AUTO_ACT=middle-scroll-exit: the two ways a middle-click gesture ends (`MiddleAutoScroll`), put in at
    // the pane's own press / move / release. `held` leaves the dead zone before letting go (the drift ends with the
    // hand); `click` never leaves it (the drift stays for the next press). The ticker has to have run before either
    // is read — no movement cannot say whether anything asked. The dead zone is proved by `travelled=false`, not
    // `sent=false`: with the dead zone gone `sent=` still reads false. `--preset deep`: on a history the window holds,
    // `sent=` is false for both and `click`'s "nothing moved" passes on nothing. No picture can judge it.
    PageStage {
        id: middleExitTimer
        name: "middle_exit"
        order: ["started", "let_go"]
        onTriggered: {
            const op = middleExitTimer
            if (op.at("start")) {
                if (!Awaited.all("middle_exit_rows", { "rows": graphPane.view.count > 0 }))
                    return
                op.input("started", () => {
                    const y = graphPane.height / 2
                    // The subject column: a press on the lanes would mix the sideways drift into the answer.
                    const x = graphPane.labelW + graphPane.graphColW + Theme.spaceXl
                    op.witness("fromY", graphPane.view.contentY)
                    graphPane.startAutoScroll(Qt.point(x, y))
                    // Past the pad for `held`, well inside it for `click`.
                    graphPane.driftPointer(Qt.point(x, y + (Harness.autoActArg === "click"
                                                            ? Metrics.middleScrollDeadZone - 5 : 200)))
                })
                return
            }
            if (op.at("started")) {
                if (!Awaited.all("middle_exit_ticked", { "ticked": graphPane.autoTicks >= 2 }))
                    return
                if (!op.input("let_go", () => {
                        // Whether the view moved under the drift, read as the hand lets go.
                        op.witness("sent", Math.abs(graphPane.view.contentY - op.witnessed("fromY")) > 0.5)
                        graphPane.letGoAutoScroll()
                    }))
                    return
            }
            op.complete({
                "when": () => ({}),
                "report": () => "middle_scroll_exit case=" + (Harness.autoActArg === "click" ? "click" : "held")
                                + " travelled=" + graphPane.autoTravelled
                                + " scrolling=" + graphPane.autoScrolling
                                + " sent=" + op.witnessed("sent")
                                + " ticks=" + graphPane.autoTicks })
        }
    }
    // Waits on where the lanes ended up: a carrying gesture runs `graphX` to its maximum (the pointer is a pane's width
    // out), one that does not carry has `autoPanning` false from `MiddleAutoScroll.start`. The flag holds for the whole
    // gesture (`MiddleAutoScroll.panning`), so a wait for it to fall never ends.
    PageStage {
        id: middleScrollTimer
        name: "middle_scroll"
        onTriggered: {
            middleScrollTimer.complete({
                "name": "middle_scroll_ready",
                "when": () => ({ "ready": !(graphPane.autoPanning && graphPane.graphX < graphPane.graphXMax - 0.5) }),
                "report": () => "middle_scroll lanes=" + graphPane.autoPanning
                                + " x=" + Math.round(graphPane.graphX)
                                + " max=" + Math.round(graphPane.graphXMax) })
        }
    }
    // _PGG_AUTO_ACT=bar-track: the track of the right panel's file list (`PaneScrollBar`; デザイン規約 §スクロールバーの
    // 矢印), pressed through the functions its handler calls. A click below the thumb sends one page; a hold runs on and
    // stops with the thumb's far end on the hand; a hand slid off before the pause ends keeps the run from starting;
    // letting go gives the bar back. Each stage waits on the view or the bar's own state, never on a clock; what each
    // says is read at the press that ends it. `page=` holds the click's move against the page as pressed (`sent=`):
    // against the `trackPage` read at the report it goes red only under load. A run stuck at
    // `bar_track_laid waiting=room` has a list its window holds — the wrong preset (`--preset long`).
    PageStage {
        id: barTrackTimer
        name: "bar_track"
        order: ["clicked", "holding", "slid_off", "released"]
        onTriggered: {
            const op = barTrackTimer
            const view = detailsPane.filesWalk.view
            const bar = detailsPane.filesBar
            if (op.at("start")) {
                if (!Awaited.all("bar_track_laid", {
                        "rows": !!view && view.count > 0,
                        "room": !!view && view.contentHeight > view.height + 1,
                        "arrows": bar.arrowEnd > 0
                    }))
                    return
                op.input("clicked", () => {
                    view.contentY = bar.limitY(view.originY - view.topMargin)
                    op.witness("from", view.contentY)
                    // The page of the view as pressed: the rows and the message come in one answer, and the block
                    // above the list takes its height on the next polish, so the view the step lands in may be
                    // another height.
                    op.witness("sent", bar.trackPage)
                    bar.pressTrack(bar.height - bar.arrowEnd - 2)
                    bar.releaseTrack()
                })
            } else if (op.at("clicked")) {
                if (!Awaited.all("bar_track_click", { "stepped": !bar.stepping }))
                    return
                op.input("holding", () => {
                    op.witness("moved", Math.round(view.contentY - op.witnessed("from")))
                    view.contentY = bar.limitY(view.originY - view.topMargin)
                    // Well below the thumb, short of the end: the run has pages to go before it reaches the hand.
                    bar.pressTrack(op.witness("hand", bar.arrowEnd + (bar.height - 2 * bar.arrowEnd) * 0.8))
                    op.witness("held", Hand.heldBar === bar)
                })
            } else if (op.at("holding")) {
                if (!Awaited.all("bar_track_hold", {
                        "run_over": !(bar.trackWaiting || bar.trackRunning || bar.stepping) }))
                    return
                op.input("slid_off", () => {
                    op.witness("reached", Math.abs(bar.thumbBottom() - op.witnessed("hand")) <= 1)
                    bar.releaseTrack()
                    view.contentY = bar.limitY(view.originY - view.topMargin)
                    bar.pressTrack(bar.height - bar.arrowEnd - 2)
                    bar.pointerOnTrack(false, 0)
                })
            } else if (op.at("slid_off")) {
                if (!Awaited.all("bar_track_off", { "stepped": !bar.stepping }))
                    return
                if (!op.input("released", () => {
                        op.witness("left", bar.trackHeld === 1 && !bar.trackWaiting && !bar.trackRunning)
                        bar.releaseTrack()
                        op.witness("stopped", Hand.heldBar !== bar)
                    }))
                    return
            }
            if (!op.at("released"))
                return
            op.complete({
                "when": () => ({}),
                "report": () => "bar_track page=" + (op.witnessed("moved") === op.witnessed("sent"))
                                + " reached=" + op.witnessed("reached")
                                + " held=" + op.witnessed("held") + " left=" + op.witnessed("left")
                                + " stopped=" + op.witnessed("stopped") + " sent=" + op.witnessed("sent")
                                + " moved=" + op.witnessed("moved")
                                + " at=" + Math.round(detailsPane.filesWalk.view.contentY) })
        }
    }
    // _PGG_AUTO_ACT=bar-arrow: the arrows of the right panel's file list (`PaneScrollBar`; デザイン規約 §スクロールバーの矢印),
    // pressed through the functions their handlers call. A click sends one step; a hold runs on past it; sliding off
    // stops the run with the hand still down; letting go stops it and gives the bar back. No clock is read: a run's
    // start is waited for on the view having gone past the press's step, its stop read off the bar's own state (only a
    // running arrow moves the view), so a slow machine takes longer and says the same. `end=` is the arrow's length
    // (12 = not shrunk) and `at=` where the view stopped; neither is judged. A run stuck at
    // `bar_arrow_laid waiting=room` has a list its window holds — the wrong preset (`--preset long`).
    PageStage {
        id: barArrowTimer
        name: "bar_arrow"
        order: ["clicked", "holding", "again", "released"]
        onTriggered: {
            const op = barArrowTimer
            const view = detailsPane.filesWalk.view
            const bar = detailsPane.filesBar
            // Where the view stood as each press went in: the click's, then each hold's.
            if (op.at("start")) {
                // Laid out, with somewhere to go and arrows to press.
                if (!Awaited.all("bar_arrow_laid", {
                        "rows": !!view && view.count > 0,
                        "room": !!view && view.contentHeight > view.height + 1,
                        "arrows": bar.arrowEnd > 0
                    }))
                    return
                op.input("clicked", () => {
                    view.contentY = bar.limitY(view.originY - view.topMargin)
                    op.witness("clickFrom", view.contentY)
                    bar.pressArrow(1)
                    bar.releaseArrow()
                })
            } else if (op.at("clicked")) {
                if (!Awaited.all("bar_arrow_click", { "stepped": !bar.stepping }))
                    return
                op.input("holding", () => {
                    op.witness("click", Math.round(view.contentY - op.witnessed("clickFrom")))
                    op.witness("holdFrom", view.contentY)
                    bar.pressArrow(1)
                    op.witness("held", Hand.heldBar === bar)
                })
            } else if (op.at("holding")) {
                // Past the press's own step: the run has started.
                if (!Awaited.all("bar_arrow_hold", {
                        "running": view.contentY > op.witnessed("holdFrom") + Metrics.arrowStep + 1 }))
                    return
                op.input("again", () => {
                    bar.pointerOnArrow(false)
                    op.witness("left", bar.arrowHeld === 1 && !bar.arrowRunning)
                    bar.releaseArrow()
                    // Back to the start: the second hold has room to run, wherever the first one got to.
                    view.contentY = bar.limitY(view.originY - view.topMargin)
                    op.witness("againFrom", view.contentY)
                    bar.pressArrow(1)
                })
            } else if (op.at("again")) {
                if (!Awaited.all("bar_arrow_again", {
                        "running": view.contentY > op.witnessed("againFrom") + Metrics.arrowStep + 1 }))
                    return
                if (!op.input("released", () => {
                        bar.releaseArrow()
                        op.witness("stopped", !bar.arrowRunning && Hand.heldBar !== bar)
                    }))
                    return
            }
            if (!op.at("released"))
                return
            op.complete({
                "when": () => ({}),
                "report": () => "bar_arrow click=" + op.witnessed("click") + " held=" + op.witnessed("held")
                                + " left=" + op.witnessed("left") + " stopped=" + op.witnessed("stopped")
                                + " end=" + detailsPane.filesBar.arrowEnd
                                + " at=" + Math.round(detailsPane.filesWalk.view.contentY) })
        }
    }
}
