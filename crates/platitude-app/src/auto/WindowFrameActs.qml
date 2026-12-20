pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import QtQuick.Window
import platitude
import platitude.ui

/// The window frame's half of the _PGG_AUTO_ACT harness: the width and height it can be taken to, the floor it
/// refuses to go under, and the state file it comes back to.
// An `Item` only because `QtObject` has no default property to hold the timers; it is sizeless.
Item {
    id: acts

    required property var window
    required property TabsModel tabsModel
    required property Repeater pageRepeater
    required property TopBar topBar
    required property Item mainUi
    required property WindowShape windowShape
    /// The blank page has stood in this run (`WindowHarness.blankStood`).
    required property bool blankStood

    // _PGG_AUTO_ACT=window-fill: whether the contents reach all four edges while maximised. Numbers, because a
    // maximised app leaves no desktop beside it to show a gap against. Windowed again for the shot, as `state minimize`
    // ends: the maximised window is read in the press that puts it back, the one moment it still stands. Offscreen
    // maximises to 800×800, so the right line is `at=0,0 size=800x800` on both OSes (a FAIL still says
    // `screenshot saved=true`). Whether the window's edge lands off the screen is not headless's to judge: the edge
    // rule rests on pixels measured in a real window (rules-refs/app-ui.md).
    //
    // `log`: the log raised on the page first, and the window left maximised for the shot — the picture is the
    // question. Over a `--screen` lower than the window's floor this is how a maximise on a small work area stands
    // the window under its floor, which no size the app sets itself reaches (`WindowShape.holdFloor`); the line then
    // reads the split off the window (`splitLine`).
    //
    // `narrow`, `narrow-open`, `narrow-back`: the same over a `--screen` narrower than the window's floor, where the
    // list folds to its rail for the room (`PageLayout.listCrowded`), the reader's own fold untouched. `narrow` is
    // photographed maximised and reads the three panes across the window (`widthLine`); `narrow-open` then asks the
    // list open as the rail's block does, which holds it open with the middle giving way. `narrow-back` first stands
    // the window just over its floor, where the split squeezes the list under the reader's width, then maximises it,
    // puts it back and widens it: the list has to come back at the reader's width, not the squeezed one (`backLine`).
    // So does the right pane, squeezed to its floor in the maximised window, and what the page saves there for the
    // next page and the next start is the reader's width too (`PageLayout.reportLayout`, read back at once as
    // `AppBackend.startDetailsWidth`).
    // `narrow-right`: a `--screen` a little over the window's floor: the right pane gives way down to its floor before
    // the list folds (`PageLayout.rightFloorWidth`), so the list still stands open. One screen for every OS: over the
    // floor the widest face sets, and short of the narrowest's plus what the list gives way, past which the right pane
    // stands wider than its floor. `narrow-diff`: `narrow`'s window, then a file's diff opened — its fold is the
    // diff's, not the reader's, so the right pane keeps the width it had (`PageLayout.foldedForOther`; `rightKept=`,
    // off the width read as the diff was asked, which is the pane's floor — `fromMin=`, the width a fold that handed
    // the room back would move it from). `narrow-open-diff` asks the same over `narrow-open`'s list held open,
    // `narrow-right-diff` over `narrow-right`'s window, where the right pane stands squeezed beside the open list.
    // `openBefore=` is the list as the diff was asked: folded for the room already, the diff's fold moves nothing.
    WindowStage {
        id: fillActTimer
        name: "window_fill"
        order: Harness.autoActArg === "log" || Harness.autoActArg === "narrow" || Harness.autoActArg === "narrow-right"
             ? ["maximized", "filled"]
             : Harness.autoActArg === "narrow-open" ? ["maximized", "filled", "opened"]
             : Harness.autoActArg === "narrow-open-diff" ? ["maximized", "filled", "opened", "diffed"]
             : Harness.autoActArg === "narrow-diff" || Harness.autoActArg === "narrow-right-diff"
               ? ["maximized", "filled", "diffed"]
             : Harness.autoActArg === "narrow-back" ? ["squeezed", "maximized", "filled", "windowed", "widened"]
             : ["maximized", "filled", "windowed"]
        running: Harness.autoAct === "window-fill" && Harness.autoActArg !== "fold-drag"
                 && Harness.autoActArg !== "drag-tab"
        /// The diff the `-diff` forms open, the list and the right pane's width read as it is asked (`openBefore=`;
        /// `rightKept=`, `fromMin=`).
        function openDiff() {
            fillActTimer.witness("openBefore", !window.curPage.pageSidebar.collapsed)
            fillActTimer.witness("rightBefore", acts.widthReading().rightW)
            window.curPage.openDiff("unstaged", "docs/guide.md", "")
        }
        onTriggered: {
            const op = fillActTimer
            const arg = Harness.autoActArg
            const logs = arg === "log"
            // The forms that read the page's split, so wait for a page.
            const reads = logs || arg.startsWith("narrow")
            if (op.at("start") || op.at("squeezed")) {
                // The log is the page's, so a run raising it waits for one.
                if (reads && !Awaited.all("window_fill_page", {
                        "page": window.curPage !== null && PageSettled.settledUnder(window) }))
                    return
                if (arg === "narrow-back" && op.at("start")) {
                    op.input("squeezed", () => {
                        window.width = Math.ceil(window.floorWidth) + 10
                    })
                    return
                }
                if (op.at("squeezed") && !Awaited.all("window_fill_squeezed", {
                        "squeezed": window.curPage.pageSidebar.width < window.curPage.pageSidebar.openWidth - 1,
                        "laid": op.still("squeeze_laid", acts.layoutKey()) }))
                    return
                op.input("maximized", () => {
                    if (logs)
                        window.curPage.commandsOpen = true
                    op.witness("readerWidth", reads ? window.curPage.pageSidebar.openWidth : 0)
                    op.witness("readerRight", reads ? window.curPage.pageLayout.rightPane.SplitView.preferredWidth : 0)
                    window.visibility = Window.Maximized
                })
                return
            }
            if (op.at("maximized")) {
                if (!Awaited.all("window_fill_maximized", {
                        "maximized": window.visibility === Window.Maximized,
                        "filled": mainUi.width === window.width && mainUi.height === window.height,
                        "log": !logs || window.curPage.commandsShown }))
                    return
                op.advance("filled")
                return
            }
            // Read back once the state and the layout inside the new size have both landed. In scene coordinates: a
            // margin that misses is what this looks for. The maximised window as it was read before it was put back
            // (`fillLine`) is kept, and is the run's line. The split lays out on polish, so its edges are read once
            // they have stood across a polish pass.
            if (op.at("filled")) {
                const at = mainUi.mapToItem(null, Qt.point(0, 0))
                if (!Awaited.all("window_fill_report_ready", {
                        "placed": at.x === 0 && at.y === 0,
                        "filled": mainUi.width === window.width && mainUi.height === window.height,
                        "page": PageSettled.windowSettled(window),
                        "laid": !reads || op.still("split_laid", acts.layoutKey()) }))
                    return
                if (logs || arg === "narrow" || arg === "narrow-right") {
                    op.complete({ "name": "window_fill_" + arg,
                                  "when": () => ({ "maximized": window.visibility === Window.Maximized,
                                                   "log": Harness.autoActArg !== "log"
                                                          || window.curPage.commandsShown }),
                                  "report": () => acts.fillLine() })
                    return
                }
                if (arg === "narrow-open" || arg === "narrow-open-diff") {
                    op.input("opened", () => {
                        window.curPage.pageSidebar.foldRequested(false)
                    })
                    return
                }
                if (arg === "narrow-diff" || arg === "narrow-right-diff") {
                    op.input("diffed", () => fillActTimer.openDiff())
                    return
                }
                if (!op.input("windowed", () => {
                        op.witness("filledLine", acts.fillLine())
                        op.witness("narrowFolded", reads && window.curPage.pageSidebar.collapsed
                                                   && !window.curPage.sidebarCollapsed)
                        if (arg === "narrow-back") {
                            // Saved while squeezed, as the window's timer saves it, and read back at once: the
                            // timer saves again before the completion, past the widening.
                            op.witness("rightSqueezed", acts.widthReading().rightW)
                            window.curPage.reportLayout()
                            op.witness("rightSaved", AppBackend.startDetailsWidth())
                        }
                        window.visibility = Window.Windowed
                    }))
                    return
            }
            if (op.at("opened")) {
                if (!Awaited.all("window_fill_opened", {
                        "open": !window.curPage.pageSidebar.collapsed,
                        "laid": op.still("open_laid", acts.layoutKey()) }))
                    return
                if (arg === "narrow-open-diff") {
                    op.input("diffed", () => fillActTimer.openDiff())
                    return
                }
                op.complete({ "name": "window_fill_narrow_open",
                              "when": () => ({ "maximized": window.visibility === Window.Maximized,
                                               "open": !window.curPage.pageSidebar.collapsed }),
                              "report": () => acts.fillLine() })
                return
            }
            // The diff's rows landed too (`DiffPane.diffSettled`), so the picture is of the diff it asked for.
            if (op.at("diffed")) {
                const diff = window.curPage.pageDiff
                if (!Awaited.all("window_fill_diffed", {
                        "diff": window.curPage.diffShown,
                        "rows": diff.diffSettled() && diff.picturesSettled,
                        "laid": op.still("diff_laid", acts.layoutKey()) }))
                    return
                op.complete({ "name": "window_fill_narrow_diff",
                              "when": () => ({ "diff": window.curPage.diffShown,
                                               "rows": window.curPage.pageDiff.diffSettled() }),
                              "report": () => acts.fillLine() + " diff=" + window.curPage.diffShown
                                              + " openBefore=" + op.witnessed("openBefore")
                                              + " fromMin=" + (Math.abs(op.witnessed("rightBefore")
                                                                        - window.curPage.pageLayout.rightFloorWidth)
                                                               < 1)
                                              + " rightKept=" + (Math.abs(acts.widthReading().rightW
                                                                          - op.witnessed("rightBefore")) < 1) })
                return
            }
            // Put back, the window comes back at the squeezed width it was maximised from: widened past it, the list
            // has room for the reader's width again.
            if (arg === "narrow-back" && op.at("windowed")) {
                if (!Awaited.all("window_fill_windowed", { "windowed": window.visibility === Window.Windowed }))
                    return
                op.input("widened", () => {
                    window.width = 1440
                })
                return
            }
            if (arg === "narrow-back") {
                if (!Awaited.all("window_fill_back", {
                        "wide": window.width === 1440,
                        "open": !window.curPage.pageSidebar.collapsed,
                        "laid": op.still("back_laid", acts.layoutKey()) }))
                    return
                op.complete({ "name": "window_fill_back",
                              "when": () => ({ "open": !window.curPage.pageSidebar.collapsed }),
                              "report": () => acts.backLine() })
                return
            }
            op.complete({ "name": "window_fill_windowed", "when": () => ({}),
                          "report": () => op.witnessed("filledLine") })
        }
    }
    // `fold-drag`: a window just over its floor, as `narrow-back` squeezes it, and a diff's fold, where the right pane
    // stands at its width beside the open list, under the reader's (`squeezed=`). A hand on the right pane's bar, as
    // its own press comes (`PageLayout.holdSplitBar`, through the page) — no input reaches a `SplitView`'s handle
    // headless, so the drag is what the split's own writes, the pane's `preferredWidth`. A press let go without a move
    // leaves the reader's width (`clickKept=`); a drag as far as the middle's floor widens the pane (`widened=`), which
    // stands where it was let go (`kept=`); the window then narrowed to its floor — the rail's, the diff's fold being
    // the list's — takes the pane in, the middle held at its own (`floored=`, `gave=`). The middle is read off the
    // diff, which fills it: out of sight under a diff the graph stands at its own width. The diff's fold is its page's
    // own, so the width is not handed to the next tab (`carried=false`) — until the window, at the rail's floor, has
    // no room for the list either (`roomCarried=`; `drag-tab` has the next tab's page take it up); and it goes with the
    // fold as the diff closes (`dropped=`).
    WindowStage {
        id: foldDragTimer
        name: "fold_drag"
        order: ["shaped", "diffed", "clicked", "pressed", "dragged", "released", "narrowed", "closed"]
        running: Harness.autoAct === "window-fill" && Harness.autoActArg === "fold-drag"
        onTriggered: {
            const op = foldDragTimer
            const page = window.curPage
            if (op.at("start")) {
                if (!Awaited.all("fold_drag_page", { "page": page !== null && PageSettled.settledUnder(window) }))
                    return
                op.input("shaped", () => {
                    window.width = op.witness("wide", Math.ceil(window.floorWidth) + 10)
                })
                return
            }
            const layout = page.pageLayout
            const r = acts.widthReading()
            if (op.at("shaped")) {
                if (!Awaited.all("fold_drag_shaped", {
                        "wide": window.width === op.witnessed("wide"),
                        "laid": op.still("shaped_laid", acts.layoutKey()) }))
                    return
                op.input("diffed", () => {
                    op.witness("reader", layout.rightPane.SplitView.preferredWidth)
                    page.openDiff("unstaged", "docs/guide.md", "")
                })
                return
            }
            if (op.at("diffed")) {
                if (!Awaited.all("fold_drag_diffed", {
                        "diff": page.diffShown && page.pageDiff.diffSettled(),
                        "folded": page.pageSidebar.collapsed,
                        "laid": op.still("diffed_laid", acts.layoutKey()) }))
                    return
                op.input("clicked", () => {
                    const bar = acts.rightBar()
                    if (bar === null)
                        return false
                    op.witness("held", r.rightW)
                    page.holdSplitBar(bar, true)
                    page.holdSplitBar(bar, false)
                })
                return
            }
            if (op.at("clicked")) {
                if (!Awaited.all("fold_drag_clicked", { "laid": op.still("clicked_laid", acts.layoutKey()) }))
                    return
                op.input("pressed", () => {
                    op.witness("clickReader", layout.rightPane.SplitView.preferredWidth)
                    page.holdSplitBar(acts.rightBar(), true)
                })
                return
            }
            if (op.at("pressed")) {
                if (!Awaited.all("fold_drag_pressed", { "laid": op.still("pressed_laid", acts.layoutKey()) }))
                    return
                op.input("dragged", () => {
                    layout.rightPane.SplitView.preferredWidth = r.rightW + page.pageDiff.width - layout.centreMinWidth
                })
                return
            }
            if (op.at("dragged")) {
                if (!Awaited.all("fold_drag_dragged", { "laid": op.still("dragged_laid", acts.layoutKey()) }))
                    return
                op.input("released", () => {
                    op.witness("dragged", r.rightW)
                    page.holdSplitBar(layout.rightBarInHand, false)
                    page.reportLayout()
                    op.witness("carried", AppBackend.startRightDraggedWidth())
                })
                return
            }
            if (op.at("released")) {
                if (!Awaited.all("fold_drag_released", { "laid": op.still("released_laid", acts.layoutKey()) }))
                    return
                op.input("narrowed", () => {
                    op.witness("kept", r.rightW)
                    window.width = op.witness("narrow", Math.ceil(window.floorWidth))
                })
                return
            }
            if (op.at("narrowed")) {
                if (!Awaited.all("fold_drag_narrowed", {
                        "narrow": window.width === op.witnessed("narrow"),
                        "laid": op.still("narrowed_laid", acts.layoutKey()) }))
                    return
                op.input("closed", () => {
                    op.witness("narrowedRight", r.rightW)
                    op.witness("narrowedCentre", page.pageDiff.width)
                    op.witness("crowded", layout.listCrowded)
                    page.reportLayout()
                    op.witness("roomCarried", AppBackend.startRightDraggedWidth())
                    page.closeDiff()
                })
                return
            }
            if (!Awaited.all("fold_drag_closed", {
                    "closed": !page.diffShown,
                    "open": !page.pageSidebar.collapsed,
                    "laid": op.still("closed_laid", acts.layoutKey()) }))
                return
            op.complete({ "name": "fold_drag",
                          "when": () => ({ "closed": !window.curPage.diffShown }),
                          "report": () => acts.dragLine() })
        }
    }
    // `drag-tab`: two tabs in `narrow`'s window, the list on its rail for the room alone. The right pane's bar is
    // dragged as `fold-drag` drags it, as far as the middle's floor (`widened=`), and the tab left for the other: the
    // width is handed over as the tab is left and taken up by the page that comes (`PageLayout.reportLayout` /
    // `applySavedLayout`), which stands in the same window on the same fold — `nextTab=`, read off its pane. Maximised,
    // as a window put at that width by hand is lifted for the list the next page has open (`WindowShape.holdFloor`).
    WindowStage {
        id: dragTabTimer
        name: "drag_tab"
        order: ["maximized", "pressed", "dragged", "released", "left"]
        running: Harness.autoAct === "window-fill" && Harness.autoActArg === "drag-tab"
        onTriggered: {
            const op = dragTabTimer
            const page = window.curPage
            if (!Awaited.all("drag_tab_page", { "page": page !== null && PageSettled.windowSettled(window) }))
                return
            const layout = page.pageLayout
            if (op.at("start")) {
                if (Awaited.all("drag_tab_tabs", { "tabs": pageRepeater.count === 2 }))
                    op.input("maximized", () => {
                        window.visibility = Window.Maximized
                    })
                return
            }
            if (op.at("maximized")) {
                if (!Awaited.all("drag_tab_folded", { "crowded": layout.listCrowded,
                                                      "folded": page.pageSidebar.collapsed,
                                                      "laid": op.still("folded_laid", acts.layoutKey()) }))
                    return
                op.input("pressed", () => {
                    const bar = acts.rightBar()
                    if (bar === null)
                        return false
                    op.witness("held", acts.widthReading().rightW)
                    page.holdSplitBar(bar, true)
                })
                return
            }
            if (op.at("pressed")) {
                if (!Awaited.all("drag_tab_pressed", { "laid": op.still("pressed_laid", acts.layoutKey()) }))
                    return
                op.input("dragged", () => {
                    const r = acts.widthReading()
                    layout.rightPane.SplitView.preferredWidth = r.rightW + r.centreW - layout.centreMinWidth
                })
                return
            }
            if (op.at("dragged")) {
                if (!Awaited.all("drag_tab_dragged", { "laid": op.still("dragged_laid", acts.layoutKey()) }))
                    return
                op.input("released", () => {
                    op.witness("dragged", acts.widthReading().rightW)
                    page.holdSplitBar(layout.rightBarInHand, false)
                })
                return
            }
            if (op.at("released")) {
                op.input("left", () => {
                    op.witness("firstTab", page.tab_id)
                    tabsModel.setCurrentIndex(tabsModel.currentIndex === 0 ? 1 : 0)
                })
                return
            }
            op.complete({
                "name": "drag_tab_next",
                "when": () => ({ "moved": window.curPage !== null
                                          && window.curPage.tab_id !== op.witnessed("firstTab"),
                                 "page": PageSettled.windowSettled(window),
                                 "folded": window.curPage !== null && window.curPage.pageSidebar.collapsed }),
                "report": () => {
                    const dragged = op.witnessed("dragged")
                    const now = acts.widthReading().rightW
                    return "window_fill drag=true widened=" + (dragged > op.witnessed("held") + 1)
                           + " nextTab=" + (Math.abs(now - dragged) < 1)
                           + " held=" + op.witnessed("held") + " dragged=" + dragged + " now=" + now
                } })
        }
    }
    /// The bar on the right pane's left edge, among the panes' split's: the split parents its bars to itself and its
    /// items to its content item, so the bar stands beside the pane's parent or under it.
    function rightBar() {
        const pane = window.curPage.pageLayout.rightPane
        for (const seat of [pane.parent, pane.parent.parent]) {
            for (const bar of seat.children) {
                if (bar.sideways === true && bar.visible && Math.abs(bar.mapToItem(pane, bar.width, 0).x) < 1)
                    return bar
            }
        }
        return null
    }
    /// `fold-drag`, read once the diff closed.
    function dragLine() {
        const op = foldDragTimer
        const layout = window.curPage.pageLayout
        const reader = op.witnessed("reader")
        const held = op.witnessed("held")
        const dragged = op.witnessed("dragged")
        return "window_fill drag=true"
            + " squeezed=" + (held < reader - 1)
            + " clickKept=" + (Math.abs(op.witnessed("clickReader") - reader) < 1)
            + " widened=" + (dragged > held + 1)
            + " kept=" + (Math.abs(op.witnessed("kept") - dragged) < 1)
            + " floored=" + (op.witnessed("narrowedCentre") >= layout.centreMinWidth - 1)
            + " gave=" + (op.witnessed("narrowedRight") < dragged - 1)
            + " carried=" + (op.witnessed("carried") > 0)
            + " roomCarried=" + (op.witnessed("crowded") && Math.abs(op.witnessed("roomCarried") - dragged) < 1)
            + " dropped=" + (layout.rightDraggedWidth === 0)
            + " reader=" + reader + " held=" + held + " dragged=" + dragged
            + " narrowedRight=" + op.witnessed("narrowedRight") + " narrowedCentre=" + op.witnessed("narrowedCentre")
            + " centreFloor=" + layout.centreMinWidth + " window=" + window.width + "x" + window.height
    }

    /// What has to stand across a polish pass before a form reads its split.
    function layoutKey() {
        return JSON.stringify(Harness.autoActArg === "log" ? acts.splitReading() : acts.widthReading())
    }
    /// The maximised window: whether its contents reach the four edges, in scene coordinates.
    function fillLine() {
        const at = mainUi.mapToItem(null, Qt.point(0, 0))
        return "window_fill fills=" + (at.x === 0 && at.y === 0
                                       && mainUi.width === window.width
                                       && mainUi.height === window.height)
            // The verdict's neighbours: `must_say` catches only one substring.
            + (Harness.autoActArg === "log" ? acts.splitLine()
               : Harness.autoActArg.startsWith("narrow") ? acts.widthLine() : "")
            + " maximized=" + (window.visibility === Window.Maximized)
            + " at=" + at.x + "," + at.y
            + " size=" + mainUi.width + "x" + mainUi.height
            + " window=" + window.width + "x" + window.height
    }
    /// The page's vertical split read off the window: the three panes' row (the left menu stands its whole height)
    /// and the log under it, in the body's coordinates.
    function splitReading() {
        const page = window.curPage
        const panes = page.pageSidebar
        const log = page.commandsPane
        const pageTop = page.mapToItem(mainUi, 0, 0).y
        const panesTop = panes.mapToItem(mainUi, 0, 0).y
        const logTop = log !== null ? log.mapToItem(mainUi, 0, 0).y : 0
        return { "pageEnd": pageTop + page.height, "panesEnd": panesTop + panes.height, "panesH": panes.height,
                 "logTop": logTop, "logEnd": logTop + (log !== null ? log.height : 0),
                 "logH": log !== null ? log.height : 0 }
    }
    /// `under=`: the window below its own floor. `inside=`: the panes end above the log, the log above the page's
    /// foot and the page inside the window — past its floor the split lays its items out under its own bottom, where
    /// nothing scrolls. `order=`: the panes stand under their floor only once the log is down to its least.
    function splitLine() {
        const page = window.curPage
        const layout = page.pageLayout
        const r = acts.splitReading()
        return " log=" + page.commandsShown
            + " under=" + (window.height < window.floorHeight)
            + " inside=" + (r.panesEnd <= r.logTop && r.logEnd <= r.pageEnd && r.pageEnd <= mainUi.height)
            + " order=" + (r.panesH >= layout.panesFloorHeight || r.logH <= layout.commandsLeastHeight)
            + " floorH=" + Math.ceil(window.floorHeight)
            + " panesH=" + r.panesH + " panesFloor=" + layout.panesFloorHeight
            + " logH=" + r.logH + " logFloor=" + layout.commandsMinHeight + " logLeast=" + layout.commandsLeastHeight
            + " logEnd=" + r.logEnd + " pageEnd=" + r.pageEnd
    }
    /// The three panes read across the window: the left menu, the middle (the graph stands its width) and the right
    /// pane (the worktree pane fills it whichever face shows), in the body's coordinates.
    function widthReading() {
        const page = window.curPage
        const right = page.pageWip
        return { "sideW": page.pageSidebar.width, "centreW": page.pageGraphPane.width, "rightW": right.width,
                 "rightEnd": right.mapToItem(mainUi, 0, 0).x + right.width,
                 "pageEnd": page.mapToItem(mainUi, 0, 0).x + page.width }
    }
    /// `under=`: the window narrower than its own floor. `inside=`: the right pane ends inside the page and the page
    /// inside the window — past its floor the split lays its items out past its own right edge. `folded=` is the list
    /// on its rail, `kept=` the reader's own fold untouched by it, `held=` the reader's unfold holding it open.
    /// `rightMin=`: the right pane at its minimum in the split, its floor (`PageLayout.rightFloorWidth`) — it gives way
    /// before the list folds, and the room a fold frees goes to the middle, not back to it. `headed=`: there, the
    /// heading still reads its first word (`WipPane.headingReads`, the floor the heading answers).
    function widthLine() {
        const page = window.curPage
        const layout = page.pageLayout
        const side = page.pageSidebar
        const r = acts.widthReading()
        return " narrow=true"
            + " under=" + (window.width < window.floorWidth)
            + " inside=" + (r.rightEnd <= r.pageEnd && r.pageEnd <= mainUi.width)
            + " folded=" + side.collapsed
            + " kept=" + !page.sidebarCollapsed
            + " held=" + (page.listHeldOpen === true)
            + " rightMin=" + (Math.abs(r.rightW - layout.rightFloorWidth) < 1)
            + " headed=" + page.pageWip.headingReads
            + " floorW=" + Math.ceil(window.floorWidth)
            + " sideW=" + r.sideW + " centreW=" + r.centreW + " centreFloor=" + layout.centreMinWidth
            + " rightW=" + r.rightW + " rightMinW=" + layout.rightFloorWidth
            + " rightEnd=" + r.rightEnd + " pageEnd=" + r.pageEnd
    }
    /// `narrow-back`, read once the window is back: `folded=` is the list as it stood maximised, `open=` it back on
    /// screen, `width=` at the width it had before the window went narrow, `kept=` the reader's fold untouched.
    function backLine() {
        const page = window.curPage
        const side = page.pageSidebar
        const before = fillActTimer.witnessed("readerWidth")
        const readerRight = fillActTimer.witnessed("readerRight")
        return "window_fill back=" + (window.visibility === Window.Windowed)
            + " folded=" + fillActTimer.witnessed("narrowFolded")
            + " open=" + !side.collapsed
            + " width=" + (Math.abs(side.width - before) < 1)
            + " kept=" + !page.sidebarCollapsed
            + " rightSqueezed=" + (fillActTimer.witnessed("rightSqueezed") < readerRight - 1)
            + " rightBack=" + (Math.abs(acts.widthReading().rightW - readerRight) < 1)
            + " rightSaved=" + (Math.abs(fillActTimer.witnessed("rightSaved") - readerRight) < 1)
            + " sideW=" + side.width + " before=" + before + " rightBefore=" + readerRight
            + " window=" + window.width + "x" + window.height
    }

    // _PGG_AUTO_ACT=window-floor [blank|fold|log|wip|rail] (six forms, the bare one among them). With no argument the
    // saved shape is xtask's 320x240, under every floor (the app cannot make itself smaller than its floor); `blank` is
    // the same window with no tab (the run names no repository, `verify::repos::Route::NoTab`): the floor is the blank
    // page's, which is up as the saved shape is settled and lifts it in between (`WindowShape.applySavedWindow`) —
    // `slop=` what that left over the size asked for, nothing here, as no frame stands around an offscreen window.
    // `blank=` is the blank page having stood at all: under a folder on its way none does. `fold` /
    // `log` stand the window on its floor, then put the list back / open the log — the width's floor rises under a
    // window already standing on it, the height's holds still, folded or not (デザイン規約 §窓の床). `rail` folds,
    // stands on the floor and opens the log: the log comes up as far as the panes let it, over the rail's last cell
    // unless they hold it. `wip` turns the right pane to the worktree first and wants `--preset rebase-conflict`:
    // `wip=true` is the face standing with its exit card on it, `wipScrolls=` whether the card needs the scroll to be
    // reached. Only the forms that ask for it answer `wip=`; the others land on the default selection, which is the
    // OS's.
    //
    // Related floors are read elsewhere: a band carrying a state badge by `badges`'s `bandW=`; the details pane by
    // `details-fit`'s unjudged `overH=` (`--preset edges` row 7 in a window held at the floor — a `--config-dir` whose
    // `state.toml` is under the floor, which startup raises to it).
    //
    // The stages: the face asked for (`shaped`), the window stood on its floor (`shrunk`) and the menu read there
    // (`floored`), then the floor moved under it (`raised`, landed as `risen`); `wip` moves nothing after the menu's
    // reading. With no argument, and `blank`, the floor is read where it stands (`stood`).
    WindowStage {
        id: floorActTimer
        name: "window_floor"
        /// The forms that read the window as it opened.
        readonly property bool asOpened: Harness.autoActArg === "" || Harness.autoActArg === "blank"
        order: floorActTimer.asOpened ? ["stood"]
             : Harness.autoActArg === "wip" ? ["shaped", "shrunk", "floored"]
             : ["shaped", "shrunk", "floored", "raised", "risen"]
        running: Harness.autoAct === "window-floor"
        onTriggered: {
            const op = floorActTimer
            const arg = Harness.autoActArg
            const folds = arg === "fold" || arg === "rail"
            const logs = arg === "log" || arg === "rail"
            const floorPage = window.floorPage
            if (op.at("start") && op.asOpened) {
                // The band's marks come off the page's tree (`BandStateGroup`), so a floor read before it is an
                // empty band's. `blank` has no tree to wait for.
                if (!Awaited.all("window_floor_stood", {
                        "floorPage": floorPage !== null,
                        "page": arg === "blank" || PageSettled.settledUnder(window),
                        "floor": window.width >= window.floorWidth && window.height >= window.floorHeight }))
                    return
                // Through the report stage like the other forms: the band's floor is `bandRow.Layout.minimumWidth`,
                // written in the layout's own pass, so a mark just put up is not in it yet.
                op.advance("stood")
                return
            }
            if (op.at("start") || op.at("shaped")) {
                // Asked of a real page: until a tab opens, `window.floorPage` is null — or, in a window that stood with
                // none, the blank one, lost when the real page arrives (`WindowBody.floorPage`). Its tree read too, or
                // the face stands at four zeroes and `wipScrolls=` answers for an empty pane.
                const shaped = op.at("shaped")
                if (!Awaited.all("window_floor_page", {
                        "floorPage": floorPage !== null,
                        "page": PageSettled.settledUnder(window),
                        "folded": !shaped || !folds || (floorPage !== null && floorPage.sidebarCollapsed),
                        "wip": !shaped || arg !== "wip" || (floorPage !== null && floorPage.wipShown) }))
                    return
                if (!shaped) {
                    op.input("shaped", () => {
                        if (folds)
                            floorPage.sidebarCollapsed = true
                        else if (arg === "wip")
                            floorPage.showWip()
                    })
                    return
                }
                // The face asked for stands: the window goes down to its floor, as far as a hand could drag it. Where
                // it stood then is kept: one that came back up otherwise looks never let down.
                op.input("shrunk", () => {
                    if (arg !== "wip" && !floorPage.sidebarCollapsed && arg !== "log")
                        return false
                    window.width = Math.ceil(window.floorWidth)
                    window.height = Math.ceil(window.floorHeight)
                    op.witness("floorStoodAt", window.width + "x" + window.height)
                    return true
                })
                return
            }
            if (op.at("shrunk")) {
                // On the floor, before it moves: a folded window's rail is only ever read here in `fold`, and the
                // reading is kept.
                const standing = window.width >= window.floorWidth && window.height >= window.floorHeight
                if (!Awaited.all("window_floor_shrunk", {
                        "floor": standing,
                        "laid": acts.menuStood(op, standing) && standing }))
                    return
                op.witness("menuFloored", acts.menuReading())
                op.advance("floored")
                return
            }
            if (op.at("floored") && arg !== "wip") {
                op.input("raised", () => {
                    if (arg === "fold")
                        window.floorPage.sidebarCollapsed = false
                    else if (logs)
                        window.floorPage.commandsOpen = true
                })
                return
            }
            if (op.at("raised")) {
                if (!Awaited.all("window_floor_raised", {
                        "unfolded": arg !== "fold" || !window.floorPage.sidebarCollapsed,
                        "log": !logs || window.floorPage.commandsOpen }))
                    return
                op.advance("risen")
                return
            }
            // The report's reading: `stood`, `risen`, or `floored` for `wip`. The block scrolls even when not shown,
            // so only `wipShown` catches a face taken away behind the run (`RepoPage.leaveWipWhenDone`).
            const terms = acts.floorLanded()
            terms["laid"] = acts.menuStood(op, terms["floor"]) && terms["floor"]
            if (!Awaited.all("window_floor_landed", terms))
                return
            op.complete({ "name": "window_floor_read", "when": () => acts.floorLanded(),
                          "report": () => acts.floorLine() })
        }
    }
    /// What the report's reading stands on, read now: the window on its floor with the face the argument asked for.
    function floorLanded() {
        const arg = Harness.autoActArg
        const logs = arg === "log" || arg === "rail"
        return { "floor": window.width >= Math.ceil(window.floorWidth)
                          && window.height >= Math.ceil(window.floorHeight)
                          && !(arg === "fold" && window.floorPage.sidebarCollapsed),
                 "log": !logs || window.floorPage.commandsOpen,
                 "wip": arg !== "wip" || window.floorPage.wipShown,
                 "page": PageSettled.windowSettled(window) }
    }

    // ---- whether the left menu stands whole in the room the page gives it ----
    // Read off the layout itself (`PageLayout.panesFloorHeight`): the floor's own sum would agree with
    // itself whatever the rail drew. A `SplitView` and a `Column` lay out on polish, so a reading is taken once the
    // menu's numbers have stood across a polish pass — one taken before the polish answers for the shape before it.
    /// The menu's end and the room the page gives it, read off the layout now.
    function menuReading() {
        const pane = window.floorPage.pageSidebar
        if (pane.collapsed) {
            const rail = pane.autoRail
            // The rail's one child is the column of the fold block and the cells. It fills the rail, and what it laid
            // out runs past it when the rail is shorter — the rail does not clip.
            const column = rail.children[0]
            return { "end": column.childrenRect.y + column.childrenRect.height, "room": rail.height }
        }
        // The list's last band, at its own height: the layout gives a band no minimum, so a short list squeezes the
        // bands rather than pushing the last one out.
        const last = pane.autoSections.headOf("tag")
        return { "end": last.y + last.implicitHeight, "room": pane.autoSections.height }
    }
    /// Whether the menu's reading has stood across a polish pass in `op`'s stage (`StageTimer.still`), asked every
    /// beat: while the window is not `ready` for it the asked value is none, so a reading that turned back waits
    /// again.
    function menuStood(op, ready) {
        const reading = ready ? acts.menuReading() : null
        return op.still("menu_laid", reading === null ? "" : reading.end + "/" + reading.room)
    }
    /// `fits=` is the whole verdict: reporting the floor alone would pass with the window nowhere near it. `menu=` is
    /// every reading held: the one kept on the floor before it moved, and the one read now, whose numbers are said.
    function floorLine() {
        const floorW = Math.ceil(window.floorWidth)
        const floorH = Math.ceil(window.floorHeight)
        const floored = floorActTimer.asOpened ? null : floorActTimer.witnessed("menuFloored")
        const menu = acts.menuReading()
        const held = (floored === null || floored.end <= floored.room) && menu.end <= menu.room
        return (
            // The verdict leads: `must_say` catches only neighbours in one substring.
            "window_floor fits="
            + (window.width >= floorW && window.height >= floorH)
            // Beside `fits=`: a floor summed short passes that one, the window standing on it.
            + " menu=" + held + " blank=" + acts.blankStood
            + " slop=" + acts.windowShape.widthSlop + "x" + acts.windowShape.heightSlop
            + " menuEnd=" + menu.end + " menuRoom=" + menu.room
            + " floorW=" + floorW + " floorH=" + floorH
            // `floorW` is the larger of these two plus the edge's two columns (`Main.floorWidth`). Folding lowers
            // `pageW` only. Today `pageW` is the larger in every shape, on either OS, so the number of state badges
            // does not move the window's floor — read `bandW=` anyway: adding to the band or the panel is what would.
            // `bandW=` is the floor of what the band and panel held in this run: the run always seeds an identity, so
            // no `SET IDENTITY` stands in it. `edge=` is 1 in a Windows window, 0 on Linux.
            + " bandW=" + Math.ceil(topBar.floorWidth)
            + " pageW=" + (window.floorPage !== null
                           ? Math.ceil(window.floorPage.floorWidth) : 0)
            + " edge=" + window.edgeInset
            + " w=" + window.width + " h=" + window.height
            // Where the window stood before the floor moved: one that came back up otherwise looks never let down.
            + " from=" + (floorActTimer.asOpened ? "-" : floorActTimer.witnessed("floorStoodAt"))
            // `tabs=0`: the floor was read off the blank page.
            + " tabs=" + pageRepeater.count
            + " folded=" + (window.floorPage !== null
                            && window.floorPage.sidebarCollapsed)
            + " log=" + (window.floorPage !== null && window.floorPage.commandsOpen)
            // Which face the right pane shows, for the two numbers after it.
            + " wip=" + (window.floorPage !== null && window.floorPage.wipShown)
            // A height the pane cannot hold should scroll, and a headless run cannot see a scroll bar.
            + " wipScrolls=" + (window.floorPage !== null
                                && window.floorPage.wipBlockScrolls)
            + " detailsOver=" + (window.floorPage !== null
                                 ? window.floorPage.detailsOverHeight : 0))
    }

    // _PGG_AUTO_ACT=state: two runs sharing one --config-dir are what actually tests this — a single run can only ever
    // agree with itself. The second adds `--restore`, the road where the app opens the tabs it remembers; the line
    // agreeing across the two is the round trip. The first is given a `--repo` that outlives it (`demo-repo`): a run
    // that passes takes its own demo repository away, and a tab whose folder is gone is dropped. The tabs' lazy load
    // is read off the log instead: three tabs restored, one `opened repository tab` line.
    //
    // A restored tab's road through `WindowShape.settleSavedWindow` is read here too, the store's `[window]` written by
    // hand before the second run: a size under the floor comes out at the floor (`windowW=` / `windowH=`), and
    // `maximized = true` as `maximized=true` — on Windows only under `--system-title-bar`, as the merged caption
    // maximises through the native window, which an offscreen run has none of.
    //
    // `minimize`: passing is `windowMax=true` with `windowW` / `windowH` still the size from before maximising. The
    // report made while maximised is what makes it a test: without it a cut wiring passes.
    WindowStage {
        id: stateActTimer
        name: "state"
        order: ["asked", "landed", "stored"]
        running: Harness.autoAct === "state"
        onTriggered: {
            const op = stateActTimer
            const minimize = Harness.autoActArg === "minimize"
            if (op.at("start") || op.at("asked")) {
                if (!Awaited.all("state_open", {
                        "open": window.curPage !== null && window.curPage.pageTab.state === "open",
                        "maximized": op.at("start") || !minimize || window.visibility === Window.Maximized }))
                    return
                if (op.at("asked")) {
                    op.advance("landed")
                    return
                }
                op.input("asked", () => {
                    if (Harness.autoActArg === "change") {
                        window.curPage.sidebarCollapsed = true
                        window.curPage.commandsOpen = true
                        window.curPage.setDetailsWidth(520)
                        window.curPage.setGraphColumns(190, 300)
                        AppBackend.setAutoFetchMinutes(7)
                        AppBackend.setInitialCommits(3000)
                    }
                    if (minimize)
                        window.visibility = Window.Maximized
                })
                return
            }
            // Read back once the splitters have taken the new sizes.
            if (op.at("landed")) {
                const page = window.curPage
                if (!Awaited.all("state_report_ready", {
                        "ready": !(minimize && window.visibility !== Window.Maximized),
                        "page": PageSettled.windowSettled(window),
                        "changed": Harness.autoActArg !== "change"
                            || (page !== null && page.sidebarCollapsed && page.commandsOpen && page.commandsShown
                                && Math.abs(page.stateDetailsWidth - 520) < 1) }))
                    return
                // Reported up, then down: the file must hold the same once the window is down, which one report
                // cannot show. Then back up for the shot (`grabToImage` gets nothing from a window that is down), and
                // windowed: the offscreen platform maximises to its own 800x800 screen. The line, read in the press
                // that stores the window — for `minimize`, while it is still down — is kept, and is the run's line.
                if (!op.input("stored", () => {
                        if (minimize) {
                            window.reportState()
                            window.visibility = Window.Minimized
                        }
                        window.reportState()
                        op.witness("storedLine", acts.stateLine())
                        if (minimize)
                            window.visibility = Window.Windowed
                    }))
                    return
            }
            op.complete({ "name": "state_stored", "when": () => ({}), "report": () => op.witnessed("storedLine") })
        }
    }
    function stateLine() {
        return "state tabs=" + pageRepeater.count
            + " active=" + tabsModel.currentIndex
            + " opened=" + (window.curPage !== null ? window.curPage.pageTab.state : "-")
            + " collapsed=" + (window.curPage !== null ? window.curPage.sidebarCollapsed : "-")
            + " sidebar=" + AppBackend.startSidebarWidth()
            + " details=" + AppBackend.startDetailsWidth()
            + " graphLabels=" + AppBackend.startGraphLabelsWidth()
            + " graphLanes=" + AppBackend.startGraphLanesWidth()
            + " commands=" + AppBackend.startCommandsShown()
            + " maximized=" + (window.visibility === Window.Maximized)
            // Read back from the store the next launch comes back to, so a minimised run that said nothing is
            // told apart.
            + " windowW=" + AppBackend.startWindowWidth()
            + " windowH=" + AppBackend.startWindowHeight()
            + " windowMax=" + AppBackend.startWindowMaximized()
            + " autoFetch=" + AppBackend.autoFetchMinutes
            // 0 is the whole history (`settings.toml` writes it as `initial_commits = 0`).
            + " initialCommits=" + AppBackend.initialCommits
    }
}
