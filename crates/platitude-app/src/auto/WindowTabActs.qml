pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Window
import platitude
import platitude.ui
import platitude.ui.hover

/// The tab strip's half of the window's _PGG_AUTO_ACT harness: opening a path that is already open, closing a
/// tab from the middle button, and every way a tab is carried along the strip or measured on it.
// `Item`, not `QtObject`: rules-refs/app-ui.md「ドライバの root は `Item`」.
Item {
    id: acts

    required property var window
    required property TabsModel tabsModel
    required property Repeater pageRepeater
    required property TopBar topBar
    required property TabProbe tabProbe
    required property Item mainUi
    required property Item gate

    /// The branch the worktree at `path` has out, as `page`'s WORKTREES section lists it; empty for none.
    function branchOf(page, path) {
        const facts = page.pageSidebar.worktreesModel.worktreeFacts("" + path)
        return facts === undefined ? "" : facts.branch
    }

    /// The page before the switch and its graph's counters — the half no picture holds: standing the tab elsewhere
    /// must keep the page (デザイン規約 §タブの所作), and a rebuilt one frames the same. With them the command log's
    /// rows as the page was left: a switch must not take the window's log away (`CommandMsg`). Read before the press
    /// that switches, and kept as the operation's witness `stand` once that press went in.
    function standOf(page) {
        return { "page": page, "finished": page.pageGraph.finishCount, "reset": page.pageGraph.resetCount,
                 "logged": page.pageCommands.rowsHeld() }
    }
    /// Whether a graph pass landed after the press. Reported, not waited on: two worktrees whose rows agree send no
    /// pass (`platitude_core::session::DrawnGraph`); the run waits on `PageSettled`.
    function standDrew(op, page) {
        return page.pageGraph.finishCount > op.witnessed("stand").finished
    }
    /// …and over that graph, not in place of it: the same page, and a stream that never restarted
    /// (`GraphModel.resetCount`).
    function standKept(op, page) {
        const stand = op.witnessed("stand")
        return page === stand.page && page.pageGraph.resetCount === stand.reset
    }
    /// …and the log with it. `> 0`: an empty log would pass whatever the switch did.
    function standLogKept(op, page) {
        const logged = op.witnessed("stand").logged
        return logged > 0 && page.pageCommands.rowsHeld() >= logged
    }
    /// Lays the strip out for the model as it stands (`TabProbe.settleStrip`), as a press: answers whether every row
    /// has an item standing for it, and is pressed again on the next beat while not.
    function laidStrip() {
        tabProbe.settleStrip()
        return tabProbe.tabItemCount() === pageRepeater.count
    }

    // What remains after a middle-click. The two tabs are a precondition of the press only: read again after it, the
    // verb's own answer (one tab fewer) becomes a wait nothing can end. The tabs come from `--preset` (or `--repo`)
    // given twice, e.g. `--preset basic --preset stashes`. The argument is the tab's index, default the first; a tab
    // closed left of the active one moves `active=` one to the left, which is right.
    WindowStage {
        id: middleCloseTimer
        name: "middle_close"
        /// The tab clicked, then the strip laid out for the model that lost it.
        order: ["clicked", "laid"]
        running: Harness.autoAct === "middle-close"
        onTriggered: {
            const op = middleCloseTimer
            if (op.at("start")) {
                if (pageRepeater.count < 2)
                    return
                // The strip's answer is the press's: a row the model just gained has no item until the next layout.
                op.input("clicked", () => {
                    op.witness("beforeCount", pageRepeater.count)
                    const at = Number(Harness.autoActArg)
                    op.witness("closedPath", tabProbe.tabPathAt(at))
                    return topBar.middleClickTab(at)
                })
                return
            }
            // The strip must be laid out before it is read back: until then its items answer by their old indices,
            // and index 0 is the closed tab's own item (`TabProbe.settleStrip`).
            if (op.at("clicked")) {
                if (pageRepeater.count >= op.witnessed("beforeCount"))
                    return
                if (!op.input("laid", () => acts.laidStrip()))
                    return
            }
            // And the tab left in front showing its repository: a page still opening frames the same whether it
            // survived the close or never opened (`AutoActDriver`'s baseline).
            // `gone=` leads: a count that merely fell would pass with the wrong tab closed.
            op.complete({
                "name": "middle_close_landed",
                "when": () => {
                    const kept = window.curPage
                    return { "laid": tabProbe.tabItemCount() === pageRepeater.count,
                             "open": kept !== null && kept.pageTab.state === "open",
                             "page": kept !== null && PageSettled.settled(kept) }
                },
                "report": () => "middle_close gone=" + !tabProbe.hasTabPath(op.witnessed("closedPath"))
                                + " tabs=" + pageRepeater.count
                                + " active=" + tabsModel.currentIndex
                                + " open=" + tabProbe.tabPaths() })
        }
    }

    // The strip's order after a tab was carried across it, read off the items (the drag settles against where the
    // tabs actually sit). The tabs it needs are a precondition of the carry, read in that stage alone. `active=` is
    // right when it equals `to`. Run both ways (`3:1` left, `0:3` right): one judgement, but the edge-against-centre
    // comparisons are written per direction. Only with `tab-hold` does it mean anything — alone, its picture cannot
    // tell a carry from a tab that only jumped seats.
    WindowStage {
        id: tabDragTimer
        name: "tab_drag"
        order: ["carried"]
        running: Harness.autoAct === "tab-drag"
        /// `<from>:<to>`, the strip indices the tab is carried between.
        readonly property int from: Number((Harness.autoActArg || "3:1").split(":")[0])
        readonly property int to: Number((Harness.autoActArg || "3:1").split(":")[1])
        onTriggered: {
            const op = tabDragTimer
            if (op.at("start")) {
                // Every row laid out: the carry measures against the tabs' own places.
                if (pageRepeater.count < 2 || tabProbe.tabItemCount() !== pageRepeater.count)
                    return
                // And the page under the strip settled — here only: the carry moves to the tab it takes up, whose
                // page then has to open.
                const front = window.curPage
                if (front === null || !PageSettled.settled(front))
                    return
                // The strip's answer is the press's, as the middle click's is: a carry that found no tab never
                // happened.
                op.input("carried", () => {
                    op.witness("before", tabProbe.tabPaths())
                    return topBar.dragTabTo(op.from, op.to)
                })
                return
            }
            // `moved=` leads: an order that merely changed would pass with any two tabs swapped.
            op.complete({
                "name": "tab_drag_landed",
                "when": () => ({ "moved": tabProbe.tabPaths() !== op.witnessed("before"),
                                 "laid": tabProbe.tabItemCount() === pageRepeater.count,
                                 "page": PageSettled.settledUnder(window) }),
                "report": () => {
                    const paths = tabProbe.tabPaths()
                    const was = op.witnessed("before").split(",")
                    return "tab_drag moved=" + (paths.split(",")[op.to] === was[op.from])
                           + " from=" + op.from
                           + " to=" + op.to
                           + " tabs=" + pageRepeater.count
                           + " active=" + tabsModel.currentIndex
                           + " open=" + paths
                } })
        }
    }

    // A tab drawn off its row while the hand is still on it. A settled strip frames the same whether the tab was drawn
    // under the hand or only jumped, so the transform's offset is reported — the tab's own (`shift=`), not the one
    // asked for, which stays green with the binding cut. An empty page in the picture is right: tab 0 is an `empty`
    // repository with no history.
    WindowStage {
        id: tabHoldTimer
        name: "tab_hold"
        order: ["lifted"]
        running: Harness.autoAct === "tab-hold"
        onTriggered: {
            if (tabHoldTimer.at("start")) {
                if (pageRepeater.count < 2 || tabProbe.tabItemCount() !== pageRepeater.count)
                    return
                const front = window.curPage
                if (front === null || !PageSettled.settled(front))
                    return
                tabHoldTimer.input("lifted", () => topBar.holdTabAt(Number(Harness.autoActArg || 0)))
                return
            }
            // Nothing after the lift is waited for but the page the hand is over: a hand that has not let go is
            // the whole state, and the page under it is in the picture.
            tabHoldTimer.complete({
                "name": "tab_hold_lifted",
                "when": () => ({ "shift": topBar.heldTabShift() !== 0,
                                 "page": PageSettled.settledUnder(window) }),
                "report": () => "tab_hold lifted=true at=" + (Harness.autoActArg || 0)
                                + " shift=" + topBar.heldTabShift()
                                + " active=" + tabsModel.currentIndex
                                + " open=" + tabProbe.tabPaths() })
        }
    }

    // The strip travelling under a tab held past its end. The window goes down to its floor first: whether N tabs
    // overflow depends on the installed fonts (`tab-widths` differs per OS), and this needs overflow on every machine.
    // The tab is let go once the run has reached the end, and the picture is of the strip it was dropped on.
    WindowStage {
        id: tabEdgeTimer
        name: "tab_edge"
        order: ["floored", "carried", "dropped"]
        running: Harness.autoAct === "tab-edge"
        /// The strip index of the tab carried.
        readonly property int from: Number(Harness.autoActArg || 0)
        onTriggered: {
            const op = tabEdgeTimer
            if (op.at("start") || op.at("floored")) {
                if (pageRepeater.count < 2 || tabProbe.tabItemCount() !== pageRepeater.count)
                    return
                const front = window.curPage
                if (front === null || !PageSettled.settled(front))
                    return
                if (op.at("start")) {
                    op.input("floored", () => {
                        window.width = Math.ceil(window.floorWidth)
                    })
                    return
                }
                // Waited on the strip's own word that it scrolls: which width crowds it cannot be assumed.
                if (!topBar.bandTabScrolls) {
                    // Still uncrowded once the floor has laid out (the band's numbers standing across a polish
                    // pass): this staging cannot carry it. Said with the band's numbers to choose the tab count
                    // against.
                    const band = "tab_edge crowded=false tabs=" + pageRepeater.count
                                 + " content=" + Math.round(topBar.bandTabContent)
                                 + " view=" + Math.round(topBar.bandTabsWidth)
                                 + " windowW=" + Math.round(window.width)
                                 + " floorW=" + Math.ceil(window.floorWidth)
                    if (op.still("band", band))
                        op.note(band)
                    return
                }
                op.input("carried", () => topBar.carryTabPastEnd(op.from))
                return
            }
            if (op.at("carried")) {
                if (!Awaited.all("tab_edge_landed", { "end": topBar.runAtEnd(),
                                                      "held": topBar.heldTabIndex() === pageRepeater.count - 1,
                                                      "page": PageSettled.windowSettled(window) }))
                    return
                if (!op.input("dropped", () => topBar.dropCarriedTab()))
                    return
            }
            // The picture is of the strip the tab was dropped on: what the run reached is read off it, the page
            // waited for by the completion's hold.
            op.complete({
                "name": "tab_edge_dropped",
                "when": () => ({}),
                "report": () => "tab_edge landed=true from=" + op.from
                                + " run=" + topBar.runOffset()
                                + " content=" + Math.round(topBar.bandTabContent)
                                + " view=" + Math.round(topBar.bandTabsWidth)
                                + " tabs=" + pageRepeater.count
                                + " active=" + tabsModel.currentIndex
                                + " open=" + tabProbe.tabPaths() })
        }
    }

    // Another worktree's uncommitted row, double-clicked, stands this tab in that worktree (デザイン規約 §タブの所作).
    // Window-level because the landing is the strip's answer: the page stays. `--preset carried` is required: it is the
    // only preset whose graph draws another worktree's row.
    WindowStage {
        id: carriedOpenTimer
        name: "carried_open"
        order: ["asked"]
        running: Harness.autoAct === "carried-open"
        /// The first row of another worktree's uncommitted work, or -1. Off the model: a row off screen has no
        /// delegate.
        function carriedRow(graph) {
            for (let row = 0; row < graph.rowTotal; row++) {
                if (graph.carriedAt(row) !== undefined)
                    return row
            }
            return -1
        }
        onTriggered: {
            const op = carriedOpenTimer
            if (op.at("start")) {
                const page = window.curPage
                if (!Awaited.all("carried_open_ready", {
                    "open": page !== null && page.pageTab.state === "open",
                    "walked": page !== null && page.pageGraph.finishCount > 0 }))
                    return
                const row = op.carriedRow(page.pageGraph)
                if (row < 0)
                    return
                // Through the row's own handler: calling the page would go green with the row's decision never
                // taken (verify-ui implement.md §壊れない動詞の実装と反復).
                const item = page.pageGraphPane.view.itemAtIndex(row)
                if (item === null)
                    return
                // The row's answer is the press's: a double-click it did not take is pressed again.
                // What stood before it is read first, and kept once the row took it. Both presses, as a hand's: the
                // first puts the pane and the current row on the worktree's row, which the arrival takes away.
                op.input("asked", () => {
                    const wanted = page.pageGraph.carriedAt(row).path
                    const beforeCount = pageRepeater.count
                    const stand = acts.standOf(page)
                    item.leftClick(Qt.NoModifier)
                    if (item.doubleClick(Qt.NoModifier) !== true)
                        return false
                    op.witness("wanted", wanted)
                    op.witness("beforeCount", beforeCount)
                    op.witness("stand", stand)
                })
                return
            }
            // The strip did not grow, and the page in front reads the asked worktree — neither shows in a picture.
            // `rows`: the graph no longer draws the arrived worktree as another's (`GraphModel.rowOfKey`) —
            // settled cannot see it, as both worktrees are dirty in this preset.
            op.complete({
                "name": "carried_open_landed",
                "when": () => {
                    const front = window.curPage
                    const wanted = op.witnessed("wanted")
                    return { "tabs": pageRepeater.count === op.witnessed("beforeCount"),
                             "open": front !== null && front.pageTab.state === "open",
                             "page": front !== null && PageSettled.settled(front),
                             "stood": front !== null && WorktreeStand.standsIn(front, wanted),
                             "rows": front !== null
                                     && front.pageGraph.rowOfKey(GitFacts.worktreeKey(wanted)) < 0 }
                },
                "report": () => {
                    const front = window.curPage
                    return "carried_open tabs=" + pageRepeater.count
                           + " grew=" + (pageRepeater.count !== op.witnessed("beforeCount"))
                           + " stood=" + WorktreeStand.standsIn(front, op.witnessed("wanted"))
                           + " drew=" + acts.standDrew(op, front)
                           + " kept=" + acts.standKept(op, front)
                           + " lit=" + WorktreeStand.lightsTheRead(front)
                           + " wanted=" + op.witnessed("wanted")
                           + " where=" + front.pageTab.repoPath
                } })
        }
    }

    // A WORKTREES row stands this tab in that worktree — the carried row's landing, by the left menu's door
    // (デザイン規約 §左メニューの所作). Window-level for the reason above. The default row, `detached`, stands on no
    // branch: the tab arrives and that worktree switches to a new branch under its folder's name (`WorktreeBranchFlow`,
    // as every road there does), so the run ends with it on one (`branch=`).
    WindowStage {
        id: worktreeStandTimer
        name: "worktree_stand"
        order: ["log_asked", "asked"]
        running: Harness.autoAct === "worktree-stand"
        onTriggered: {
            const op = worktreeStandTimer
            const page = window.curPage
            if (!op.at("asked")) {
                if (!Awaited.all("worktree_stand_ready", {
                    "open": page !== null && page.pageTab.state === "open",
                    "walked": page !== null && page.pageGraph.finishCount > 0 }))
                    return
                // `log=` needs rows before the switch. An opening's reads are not logged (`Recording::UserOnly`), so
                // a log with none turns background reads on and asks for one (`refreshQuick`), once.
                if (op.at("start")) {
                    op.input("log_asked", () => {
                        if (page.pageCommands.rowsHeld() !== 0)
                            return
                        page.pageCommands.setBackgroundReads(true)
                        page.pageTab.refreshQuick()
                    })
                }
                if (page.pageCommands.rowsHeld() === 0)
                    return
                // The argument is a WORKTREES row, default 1 = the first linked worktree (row 0 is the worktree
                // stood in).
                const trees = page.pageSidebar.worktreesModel
                const row = Harness.autoActArg === "" ? 1 : Number(Harness.autoActArg)
                if (trees.shown() <= row)
                    return
                const full = trees.fullAt(row)
                if (full === "" || WorktreeStand.standsIn(page, full))
                    return
                op.input("asked", () => {
                    op.witness("wanted", full)
                    op.witness("beforeCount", pageRepeater.count)
                    op.witness("stand", acts.standOf(page))
                    return WorktreeStand.standIn(page, full)
                })
                return
            }
            op.complete({
                "name": "worktree_stand_landed",
                "when": () => {
                    const front = window.curPage
                    return { "tabs": pageRepeater.count === op.witnessed("beforeCount"),
                             "open": front !== null && front.pageTab.state === "open",
                             "page": front !== null && PageSettled.settled(front),
                             "stood": front !== null && WorktreeStand.standsIn(front, op.witnessed("wanted")),
                             "branched": front !== null && acts.branchOf(front, op.witnessed("wanted")) !== "" }
                },
                "report": () => {
                    const front = window.curPage
                    return "worktree_stand tabs=" + pageRepeater.count
                           + " grew=" + (pageRepeater.count !== op.witnessed("beforeCount"))
                           + " stood=" + WorktreeStand.standsIn(front, op.witnessed("wanted"))
                           + " drew=" + acts.standDrew(op, front)
                           + " kept=" + acts.standKept(op, front)
                           + " log=" + acts.standLogKept(op, front)
                           + " branch=" + acts.branchOf(front, op.witnessed("wanted"))
                           + " wanted=" + op.witnessed("wanted")
                           + " where=" + front.pageTab.repoPath
                } })
        }
    }

    // A worktree made from a menu stands this tab in it (デザイン規約 §worktree を作る): the page presses
    // (`AutoActWorktreeVerbs`) and the landing is read here, the page being stood elsewhere by it — the move folds the
    // page's watch over its writes (`restand::forget_the_worktree`). The tab is taken as
    // it first settles — the page's press comes several beats after its dispatch, and the move behind it takes git's
    // answer and two more processes.
    WindowStage {
        id: worktreeMadeTimer
        name: "worktree_made"
        order: ["stand_held"]
        running: Harness.autoAct === "worktree-new" || Harness.autoAct === "worktree-add"
        /// The kind of the report the press's answer raised, latched off the page's signal (`Connections` below): a
        /// worktree made over a failed `post-checkout` reports and moves too, so the bar alone does not end the run.
        property string reported: ""
        /// Whether the tab goes on to the worktree all the same (`WorktreeAddAnswer.opens`), off the answer the report
        /// came with.
        property bool opens: false
        onTriggered: {
            const op = worktreeMadeTimer
            const page = window.curPage
            if (op.at("start")) {
                // Settled, as the page's own verb waits to be before it presses: the opening's graph still landing
                // would count as the graph thrown away (`standKept`).
                if (!Awaited.all("worktree_made_ready", {
                    "open": page !== null && page.pageTab.state === "open",
                    "page": PageSettled.settledUnder(window) }))
                    return
                op.witness("from", page.pageTab.repoPath)
                op.witness("stand", acts.standOf(page))
                op.advance("stand_held")
                return
            }
            // Answered with a report instead (a preset whose git says no after the press): the tab stays, and the bar
            // is the run's subject once it is down.
            if (page === null || page.pageTab.state !== "open")
                return
            const refused = op.reported !== "" && !op.opens
            if (refused && WorktreeStand.standsIn(page, op.witnessed("from"))) {
                op.complete({
                    "name": "worktree_refused_ready",
                    "when": () => {
                        const page = window.curPage
                        return { "bar": page !== null && page.noticeCard.settled,
                                 "page": page !== null && PageSettled.settled(page) }
                    },
                    "report": () => {
                        const page = window.curPage
                        return "worktree_refused stood=false said=" + page.noticeCard.label
                               + " place=" + page.noticeCard.detailPlace
                               + " says=" + page.noticeCard.detail
                    } })
                return
            }
            op.complete({
                "name": "worktree_made_landed",
                "when": () => {
                    const page = window.curPage
                    return { "stood": page !== null && !WorktreeStand.standsIn(page, op.witnessed("from")),
                             "page": page !== null && PageSettled.settled(page),
                             "branch": page !== null && page.pageWorktree.branch !== "",
                             "notice": op.reported === "" || (page !== null && page.noticeCard.settled) }
                },
                "report": () => {
                    const page = window.curPage
                    const where = page.pageTab.repoPath
                    // A made worktree's report (`postcheckout`) is the page's, which stood anew: the bar came along.
                    const said = op.reported === "" ? ""
                        : " said=" + page.noticeCard.label + " place=" + page.noticeCard.detailPlace
                          + " says=" + page.noticeCard.detail
                    return "worktree_made stood=" + !WorktreeStand.standsIn(page, op.witnessed("from"))
                           + " worktree=" + GitFacts.pathLeaf(where)
                           + " branch=" + page.pageWorktree.branch
                           + " tabs=" + pageRepeater.count
                           + " kept=" + acts.standKept(op, page)
                           + " log=" + page.commandsOpen
                           + said
                           + " where=" + where
                } })
        }
    }
    Connections {
        target: worktreeMadeTimer.running ? window.curPage : null
        function onWriteReported(report) {
            worktreeMadeTimer.reported = report.kind
            const made = window.curPage.pageTab.worktreeAnswer()
            worktreeMadeTimer.opens = made !== undefined && made.opens
        }
    }

    // …and away and back: unsent words are filed under the worktree they were written in
    // (`Hub`'s `Tab::drafts`). `kept=` (one page
    // throughout) is what makes `back=` a put-back rather than never taken away. The presses left waiting in the
    // worktree left go with it on the tab (`ops::Answers::stand_elsewhere`), where no run can stand one up.
    //
    // Two forms press a commit in the worktree between, so the way back finds the graph's current row on it: `lit=` is
    // that row come to the tree the pane reads (`RepoPage.lightOwnTree`), each form by one of the two halves that bring
    // it. `hidden --preset carried`, the status: the other worktrees' rows taken off the graph first, so the two trees,
    // dirty at one commit, draw the same rows and a stand sends no pass — but where its walk beat the status and left
    // this tree's row off, which `drew=` says (`standDrew`) and the judgement leaves alone. `dirtied`, the pass: the
    // words come back on a clean tree, which draws no row (`bare=`), and a file saved outside brings one — the status
    // that says it stands comes ahead of the pass that draws it. The second commit drawn is the one pressed: the row
    // that pass puts on top takes the first one's place, and a current row left behind there would pass for moved.
    WindowStage {
        id: worktreeDraftTimer
        name: "worktree_draft"
        /// Write and leave, then read the other worktree's empty box and come back, then read the words again.
        order: (worktreeDraftTimer.hides ? ["hidden"] : []).concat(
                   ["left", "returned"], worktreeDraftTimer.dirties ? ["dirtied"] : [])
        readonly property bool hides: Harness.autoActArg === "hidden"
        readonly property bool dirties: Harness.autoActArg === "dirtied"
        running: Harness.autoAct === "worktree-draft"
        /// Words no repository can produce.
        readonly property string typed: "chore: words written in one worktree"
        onTriggered: {
            const op = worktreeDraftTimer
            const page = window.curPage
            if (op.at("start") || op.at("hidden")) {
                if (!Awaited.all("worktree_draft_ready", {
                    "open": page !== null && page.pageTab.state === "open" && !page.pageTab.standing,
                    "loaded": page !== null && page.pageWorktree.loaded,
                    "walked": page !== null && page.pageGraph.finishCount > 0 }))
                    return
                const trees = page.pageSidebar.worktreesModel
                if (trees.shown() < 2)
                    return
                const full = trees.fullAt(1)
                if (full === "" || WorktreeStand.standsIn(page, full))
                    return
                const drawn = page.pageGraph.rowOfKey(GitFacts.worktreeKey(full)) >= 0
                if (op.hides && op.at("start")) {
                    // The section's own eye (`NavSections`), once the row it takes off is there.
                    if (Awaited.all("worktree_draft_drawn", { "drawn": drawn, "page": PageSettled.settled(page) }))
                        op.input("hidden", () => trees.toggleGraph("", true))
                    return
                }
                if (op.hides && !Awaited.all("worktree_draft_hidden", { "gone": !drawn,
                                                                        "page": PageSettled.settled(page) }))
                    return
                // The row's answer is the press's: a row not listed yet stands nothing, and is asked again. The
                // worktree the words were written in, and the one stood in between, kept once it went in.
                op.input("left", () => {
                    const home = page.pageTab.repoPath
                    page.pageWip.setMessage(op.typed, "")
                    const stand = acts.standOf(page)
                    if (!WorktreeStand.standIn(page, full))
                        return false
                    op.witness("home", home)
                    op.witness("away", full)
                    op.witness("stand", stand)
                })
                return
            }
            if (op.at("left")) {
                if (!Awaited.all("worktree_draft_away", {
                    "stood": WorktreeStand.arrived(page, op.witnessed("away")),
                    "page": page !== null && PageSettled.settled(page) }))
                    return
                // The box in the worktree arrived at — read before the way back.
                op.input("returned", () => {
                    const awayEmpty = page.pageWip.subjectText === "" && page.pageWip.bodyText === ""
                    if (op.hides || op.dirties) {
                        const second = page.pageGraph.oidsBetween(0, page.pageGraph.rowTotal - 1)[1]
                        page.pageGraphPane.view.itemAtIndex(page.pageGraph.rowOf(second)).leftClick(Qt.NoModifier)
                    }
                    if (!WorktreeStand.standIn(page, op.witnessed("home")))
                        return false
                    op.witness("awayEmpty", awayEmpty)
                })
                return
            }
            if (op.dirties && op.at("returned")) {
                if (!Awaited.all("worktree_draft_back", {
                    "stood": WorktreeStand.arrived(page, op.witnessed("home")),
                    "page": page !== null && PageSettled.settled(page) }))
                    return
                op.input("dirtied", () => {
                    op.witness("bare", page.pageGraph.rowOfKey(GitFacts.hereKey()) < 0)
                    const why = Harness.writeFile(op.witnessed("home") + "/saved-outside.txt", "saved outside\n")
                    page.pageTab.pollNow()
                    return why === ""
                })
                return
            }
            op.complete({
                "name": "worktree_draft_home",
                "when": () => {
                    const page = window.curPage
                    return { "stood": WorktreeStand.arrived(page, op.witnessed("home")),
                             "drawn": !op.dirties || (page !== null && page.pageWorktree.wipRowStands
                                                      && page.pageGraph.rowOfKey(GitFacts.hereKey()) >= 0),
                             "page": page !== null && PageSettled.settled(page) }
                },
                "report": () => {
                    const page = window.curPage
                    return "worktree_draft empty=" + op.witnessed("awayEmpty")
                           + " back=" + (page.pageWip.subjectText === op.typed)
                           // …and the pane holding them is the one on screen, the same half `tab-carry` reads.
                           + " wip=" + page.wipShown
                           + " kept=" + acts.standKept(op, page)
                           + " lit=" + WorktreeStand.lightsTheRead(page)
                           + (op.dirties ? " bare=" + op.witnessed("bare") : "")
                           + " drew=" + acts.standDrew(op, page)
                           + " away=" + op.witnessed("away")
                } })
        }
    }

    // A push still out as the tab stands in another worktree, turned down by git after it (`--preset prepush-held`,
    // whose `pre-push` hook holds the push until the run lets it go, then says no): the page arrived at says so with
    // the report's bar, as for a refusal nobody pressed for there (`TabMsg::LeftAnswered`, told among the refusals;
    // user decision — ask before changing). Ended on that bar: the tab's watch cannot hold the push — standing in
    // another worktree starts it over (`RepoTab::restand`) — so the bar is shut as git is let go and its opening is the
    // answer told; `said=` / `says=` are its two lines.
    WindowStage {
        id: pushLeftTimer
        name: "push_left"
        /// Push, stand in the other worktree with the push held, then let git answer it.
        order: ["pushed", "left", "refused"]
        after: ["page/act/dispatched"]
        running: Harness.autoAct === "push-left"
        onTriggered: {
            const op = pushLeftTimer
            const page = window.curPage
            if (op.at("start")) {
                if (!Awaited.all("push_left_ready", {
                    "joined": op.joined(),
                    "open": page !== null && page.pageTab.state === "open" && !page.pageTab.standing,
                    "loaded": page !== null && page.pageWorktree.loaded,
                    "walked": page !== null && page.pageGraph.finishCount > 0 }))
                    return
                const away = WorktreeStand.elsewhere(page)
                if (away === "")
                    return
                op.input("pushed", () => {
                    op.witness("away", away)
                    return op.pressWrite(page.pageTab, "push", () => {
                        page.pushNow()
                        return true
                    })
                })
                return
            }
            if (op.at("pushed")) {
                if (!Awaited.all("push_left_out", { "pushing": page.pageTab.pushing }))
                    return
                op.input("left", () => WorktreeStand.standIn(page, op.witnessed("away")))
                return
            }
            if (op.at("left")) {
                if (!Awaited.all("push_left_away", { "stood": WorktreeStand.arrived(page, op.witnessed("away")),
                                                     "shut": page !== null && !page.noticeCard.open }))
                    return
                op.input("refused", () => {
                    Harness.letHookGo()
                })
                return
            }
            op.complete({
                "name": "push_left_refused",
                "when": () => {
                    const page = window.curPage
                    return { "stood": WorktreeStand.arrived(page, op.witnessed("away")),
                             "told": page !== null && page.noticeCard.open,
                             "page": page !== null && PageSettled.settled(page) }
                },
                "report": () => {
                    const page = window.curPage
                    return "push_left stood=" + WorktreeStand.arrived(page, op.witnessed("away"))
                           + " notice=" + page.noticeCard.open
                           + " said=" + page.noticeCard.label
                           + " says=" + page.noticeCard.detail
                } })
        }
    }

    // The worktree this tab stands in, its folder renamed: the session stands down for git, and the tab stands in the
    // new folder on a session of its own, the page and the words written there kept (デザイン規約 §タブの所作).
    // The argument is `<folder>=<new name>`; the tab is stood in `<folder>` first, by its WORKTREES row. The rename goes
    // in through the left menu's box door (`SidebarPane.beginRename` — the gesture is `worktree-rename`'s to judge).
    WindowStage {
        id: worktreeFollowTimer
        name: "worktree_follow"
        /// Stand in the folder, then write the words and send the rename, then read where the tab stands.
        order: ["stood_in", "renamed"]
        /// The rename is the run's write, pressed once the page's dispatch has armed the watch for it; no stage moves
        /// before that dispatch.
        after: ["page/act/dispatched"]
        running: Harness.autoAct === "worktree-rename-stand"
        readonly property string typed: "chore: words written before the rename"
        readonly property string folder: Harness.autoActArg.split("=")[0]
        readonly property string renamed: Harness.autoActArg.split("=")[1] || ""
        onTriggered: {
            const op = worktreeFollowTimer
            const page = window.curPage
            if (page === null)
                return
            const trees = page.pageSidebar.worktreesModel
            if (op.at("start")) {
                if (!Awaited.all("worktree_follow_ready", {
                    "joined": op.joined(),
                    "ready": !(page.pageTab.state !== "open" || page.pageTab.standing
                        || !page.pageWorktree.loaded || page.pageGraph.finishCount === 0) }))
                    return
                // The worktree's row, named by its folder, is the press's answer: a worktree not listed yet stands
                // nothing, and is asked again. The last row of that name is the one stood in, kept as `from`.
                op.input("stood_in", () => {
                    let found = false
                    let from = ""
                    for (let row = 0; row < trees.shown(); row++) {
                        if (trees.nameAt(row) !== op.folder)
                            continue
                        from = trees.fullAt(row)
                        if (!WorktreeStand.standsIn(page, from))
                            WorktreeStand.standIn(page, from)
                        found = true
                    }
                    if (found)
                        op.witness("from", from)
                    return found
                })
                return
            }
            if (op.at("stood_in")) {
                const from = op.witnessed("from")
                if (!Awaited.all("worktree_follow_stood", {
                    "stood": WorktreeStand.arrived(page, from),
                    "page": PageSettled.settled(page) }))
                    return
                const place = trees.renamedWorktreeFor(from, op.renamed)
                if (place === undefined)
                    return
                op.input("renamed", () => {
                    op.witness("to", place.path)
                    op.witness("beforeCount", pageRepeater.count)
                    page.pageWip.setMessage(op.typed, "")
                    op.witness("stand", acts.standOf(page))
                    return op.pressWrite(page.pageTab, "worktree-move", () => {
                        page.pageSidebar.beginRename("worktreeFolder", from, op.folder)
                        page.pageSidebar.submitEdit(op.renamed)
                        return true
                    })
                })
                return
            }
            op.complete({
                "name": "worktree_follow_landed",
                "when": () => {
                    const page = window.curPage
                    return { "stood": WorktreeStand.arrived(page, op.witnessed("to")),
                             "page": page !== null && PageSettled.settled(page) }
                },
                "report": () => {
                    const page = window.curPage
                    return "worktree_follow stood=" + WorktreeStand.standsIn(page, op.witnessed("to"))
                           + " tabs=" + pageRepeater.count
                           + " grew=" + (pageRepeater.count !== op.witnessed("beforeCount"))
                           + " kept=" + acts.standKept(op, page)
                           + " draft=" + (page.pageWip.subjectText === op.typed)
                           + " box=" + (page.pageSidebar.editKey !== "")
                           + " gone=" + (page.pageSidebar.worktreesModel.worktreeFacts(op.witnessed("from"))
                                         === undefined)
                           + " where=" + page.pageTab.repoPath
                } })
        }
    }

    // The hover over a tab standing in a linked worktree says that worktree's path, not the repository's
    // (デザイン規約 §hover のツールチップ). The argument is the WORKTREES row, as `worktree-stand`'s; the tip is in
    // overlay.png.
    WindowStage {
        id: worktreeTipTimer
        name: "worktree_tip"
        /// Stand this tab in a linked worktree, then put the hand on it, then read what came out.
        order: ["stood_in", "pointed"]
        running: Harness.autoAct === "worktree-tip"
        onTriggered: {
            const op = worktreeTipTimer
            const page = window.curPage
            if (op.at("start")) {
                if (!Awaited.all("worktree_tip_ready", {
                    "open": page !== null && page.pageTab.state === "open",
                    "walked": page !== null && page.pageGraph.finishCount > 0 }))
                    return
                const trees = page.pageSidebar.worktreesModel
                const row = Harness.autoActArg === "" ? 1 : Number(Harness.autoActArg)
                if (trees.shown() <= row)
                    return
                const full = trees.fullAt(row)
                if (full === "" || WorktreeStand.standsIn(page, full))
                    return
                op.input("stood_in", () => {
                    op.witness("wanted", full)
                    return WorktreeStand.standIn(page, full)
                })
                return
            }
            if (op.at("stood_in")) {
                // The tab item as well as the page: it arrives with the next layout, and a hand on nothing waits
                // forever.
                if (!Awaited.all("worktree_tip_stood", {
                    "stood": page !== null && WorktreeStand.standsIn(page, op.witnessed("wanted")),
                    "tabs": tabProbe.tabItemCount() > 0,
                    "page": page !== null && PageSettled.settled(page) }))
                    return
                op.input("pointed", () => tabProbe.pointAtTab(0))
                return
            }
            // The tip is on a delay, so this waits it out.
            // `worktree=` is the claim; `native=` is the spelling, read as `tab-name` reads it.
            op.complete({
                "name": "worktree_tip_shown",
                "when": () => ({ "tip": Tips.box.visible,
                                 "slid": tabProbe.namesAtRest(),
                                 "page": PageSettled.windowSettled(window) }),
                "report": () => {
                    const tip = Tips.box
                    return "worktree_tip tip=" + tip.visible
                           + " worktree=" + GitFacts.samePath(tip.text, op.witnessed("wanted"))
                           + " native=" + tip.text.includes("\\")
                           + " said=" + tip.text
                } })
        }
    }

    // The worktree-name run on a tab stays with it, and coming back stands the reader in that worktree again
    // (デザイン規約 §タブの所作). The argument picks the landing: `away` (the tab not in front) or `back` (default).
    // At `away` the tab left behind has no page (`Hub::release_tab`), so the strip's row answers (`TabProbe.tabTrees`).
    // The picture at `away`: the worktree's name still on the tab not in front, its green gone; back, both return and
    // the tab stands where it was left. `says=` is every tab's name, for checking the picture by eye.
    //
    // Two repositories, the linked worktrees in front: `--preset basic --preset worktrees`.
    WindowStage {
        id: worktreeKeptTimer
        name: "worktree_kept"
        /// Stand this tab in a linked worktree, then leave it, then (unless the run stops away) come back to it; then
        /// the strip laid out for the landing.
        order: (Harness.autoActArg || "").indexOf("away") < 0 ? ["stood_in", "left", "returned", "laid"]
                                                               : ["stood_in", "left", "laid"]
        running: Harness.autoAct === "worktree-kept"
        /// `[<row>][:away]` — the WORKTREES row to stand in (default the first linked worktree), and whether to stop
        /// away. A long-named worktree (`8`) makes the strip cut the run.
        readonly property int row: {
            const named = Number((Harness.autoActArg || "").split(":")[0])
            return Number.isInteger(named) && named > 0 ? named : 1
        }
        readonly property bool comesBack: (Harness.autoActArg || "").indexOf("away") < 0
        function whole(page) {
            return page !== null && page.pageTab.state === "open"
                   && page.pageWorktree.loaded && page.pageGraph.finishCount > 0
        }
        /// The run's line, read as it completes.
        function line() {
            const page = window.curPage
            const seat = worktreeKeptTimer.witnessed("seat")
            const trees = tabProbe.tabTrees().split(",")
            return "worktree_kept tabs=" + pageRepeater.count
                   + " kept=" + (trees[seat] !== undefined && trees[seat] !== "")
                   + " front=" + (tabsModel.currentIndex === seat)
                   + " stood=" + WorktreeStand.standsIn(page, worktreeKeptTimer.witnessed("wanted"))
                   // `kept=` is off the model, which names the worktree even after the strip gave the run up for
                   // room; 0 here is that (`TabShare`'s order, step 2).
                   + " wide=" + tabProbe.tabTreeWidths()
                   + " says=" + tabProbe.tabTrees()
                   + " wanted=" + worktreeKeptTimer.witnessed("wanted")
        }
        /// What the landing stands on, read now: away from the tab that was stood, or back on it and stood again.
        function landing() {
            const page = window.curPage
            const seat = worktreeKeptTimer.witnessed("seat")
            if (!worktreeKeptTimer.comesBack)
                return { "away": tabsModel.currentIndex !== seat,
                         "page": page !== null && PageSettled.settled(page) }
            return { "front": tabsModel.currentIndex === seat,
                     "stood": page !== null && WorktreeStand.standsIn(page, worktreeKeptTimer.witnessed("wanted")),
                     "page": page !== null && PageSettled.settled(page) }
        }
        onTriggered: {
            const op = worktreeKeptTimer
            const page = window.curPage
            if (!op.whole(page))
                return
            if (op.at("start")) {
                // Two tabs — read in this stage alone, as the verb then moves the strip.
                if (!Awaited.all("worktree_kept_ready", { "tabs": pageRepeater.count >= 2,
                                                          "page": PageSettled.settled(page) }))
                    return
                const trees = page.pageSidebar.worktreesModel
                const row = op.row
                if (trees.shown() <= row)
                    return
                const full = trees.fullAt(row)
                if (full === "" || WorktreeStand.standsIn(page, full))
                    return
                op.input("stood_in", () => {
                    op.witness("wanted", full)
                    op.witness("seat", tabsModel.currentIndex)
                    return WorktreeStand.standIn(page, full)
                })
                return
            }
            if (op.at("stood_in")) {
                if (!Awaited.all("worktree_kept_stood", { "stood": WorktreeStand.standsIn(page, op.witnessed("wanted")),
                                                          "page": PageSettled.settled(page) }))
                    return
                op.input("left", () => tabsModel.setCurrentIndex(op.witnessed("seat") === 0 ? 1 : 0))
                return
            }
            if (op.at("left") && op.comesBack) {
                if (!Awaited.all("worktree_kept_away", { "away": tabsModel.currentIndex !== op.witnessed("seat"),
                                                         "page": PageSettled.settled(page) }))
                    return
                op.input("returned", () => tabsModel.setCurrentIndex(op.witnessed("seat")))
                return
            }
            // The strip answers for the model as it stands before its rows are read (`TabProbe.settleStrip`).
            if (op.at("left") || op.at("returned")) {
                if (!Awaited.all(op.comesBack ? "worktree_kept_back" : "worktree_kept_away", op.landing()))
                    return
                if (!op.input("laid", () => acts.laidStrip()))
                    return
            }
            op.complete({
                "name": "worktree_kept_landed",
                "when": () => op.landing(),
                "report": () => op.line() })
        }
    }

    // Reopening an existing path selects the tab it already has. Read as a pair: with no argument on
    // `--preset basic --preset stashes`, the move (`active=1` at start, `tabs=2 active=0` after); with git's spelling
    // as the argument, the same folder under another spelling — `--repo` handed the 8.3 short form
    // (`C:\Users\WRONGW~1\…`) and the argument `git worktree list`'s (`C:/Users/<name>/…`), answered `tabs=1`. Only
    // the second is the subject: a plain string comparison passes the first. The WORKTREES row's door is
    // `nav-dbl worktree:<git's spelling>`, judged by a single `opened repository tab` log line; a restore holding the
    // same path twice is `state --restore` over a `--config-dir` whose `state.toml` lists it twice in `[tabs] paths`
    // (`restored tab dropped: already open` per drop, `state tabs= active=` for what is left).
    WindowStage {
        id: openAgainTimer
        name: "open_again"
        order: ["asked"]
        running: Harness.autoAct === "open-again"
        /// The tab the ask should bring to the front; -1 when the run named its own path, whose spelling does not say
        /// which tab holds it.
        readonly property int wantIndex: Harness.autoActArg !== "" ? -1 : 0
        onTriggered: {
            const op = openAgainTimer
            if (op.at("start")) {
                if (pageRepeater.count === 0)
                    return
                // With no argument, the strip's own spelling of tab 0 — "" until the next layout, and asking with ""
                // opens nothing, which passes for this verb's completion.
                const path = Harness.autoActArg !== "" ? Harness.autoActArg : tabProbe.tabPathAt(0)
                if (path === "")
                    return
                op.input("asked", () => {
                    op.witness("asked", path)
                    op.witness("beforeCount", pageRepeater.count)
                    tabsModel.openRepositoryPath(path)
                })
                return
            }
            // Tab 0 asked from a strip standing on another has somewhere to arrive (`front`); else "went to its tab"
            // and "did nothing" report the same. The strip is read back by the report, and the front tab shows its
            // repository (`middle-close` above, same baseline).
            op.complete({
                "name": "open_again_landed",
                "when": () => {
                    const front = window.curPage
                    return { "count": pageRepeater.count === op.witnessed("beforeCount"),
                             "front": tabsModel.currentIndex >= 0
                                      && (op.wantIndex < 0 || tabsModel.currentIndex === op.wantIndex),
                             "strip": tabProbe.tabItemCount() === pageRepeater.count,
                             "open": front !== null && front.pageTab.state === "open",
                             "page": front !== null && PageSettled.settled(front) }
                },
                "report": () => "open_again tabs=" + pageRepeater.count
                                + " active=" + tabsModel.currentIndex
                                + " asked=" + op.witnessed("asked")
                                + " open=" + tabProbe.tabPaths() })
        }
    }

    // What a tab switch carries and what it drops, in three landings: mark the front tab, read the other, come back.
    // Each landing waits for a whole page — a page still opening answers like an emptied one. Waited on the page's own
    // `tab_id`, not the row (rows renumber). The page is a different object at each landing (built and taken down with
    // its tab), so nothing but the words and the id may be held across one. The picture reads best over a dirty tree
    // (`--preset basic --preset rebase-conflict`): the tab comes back onto the worktree's row, and the reread brings
    // the `REBASING` band back with it.
    //
    // `diff` (`--preset stashes --preset basic`: the tab in front is the last preset's, and holds the file read) leaves
    // the list folded by a diff open over the first tab rather than by a hand (`left=`, the fold as the tab was left):
    // that fold is the page's own and goes with it (`RepoPage.keptCollapsed`).
    WindowStage {
        id: tabCarryTimer
        name: "tab_carry"
        /// Mark the first tab and leave it, then read the second and come back, then read the first again.
        order: tabCarryTimer.byDiff ? ["diffed", "away", "back"] : ["away", "back"]
        running: Harness.autoAct === "tab-carry"
        readonly property bool byDiff: Harness.autoActArg === "diff"
        /// Words no repository can produce.
        readonly property string typed: "chore: words that outlived a tab switch"
        /// A layout nobody starts in, so "it followed" cannot be read off a page that was already like this. The tab
        /// the mark was left on is kept.
        function leave() {
            const page = window.curPage
            if (!tabCarryTimer.byDiff)
                page.foldByHand(true)
            page.commandsOpen = true
            page.pageWip.setMessage(tabCarryTimer.typed, "")
            tabCarryTimer.witness("left", page.sidebarCollapsed)
            tabCarryTimer.witness("firstTab", page.tab_id)
            tabsModel.setCurrentIndex(tabsModel.currentIndex === 0 ? 1 : 0)
        }
        function whole(page) {
            return page !== null && page.pageTab.state === "open"
                   && page.pageWorktree.loaded && page.pageGraph.finishCount > 0
        }
        onTriggered: {
            const op = tabCarryTimer
            const page = window.curPage
            if (!Awaited.all("tab_carry_ready", { "ready": op.whole(page),
                                                  "page": PageSettled.windowSettled(window) }))
                return
            if (op.at("start")) {
                // Two tabs — read at the first landing alone, as the verb then moves the strip.
                if (!Awaited.all("tab_carry_tabs", { "tabs": pageRepeater.count >= 2 }))
                    return
                if (op.byDiff)
                    op.input("diffed", () => window.curPage.openDiff("unstaged", "docs/guide.md", ""))
                else
                    op.input("away", () => op.leave())
                return
            }
            // The diff's rows landed too (`DiffPane.diffSettled`): the tab is left from a file being read.
            if (op.at("diffed")) {
                if (!Awaited.all("tab_carry_diffed", { "diff": page.diffShown,
                                                       "rows": page.pageDiff.diffSettled()
                                                               && page.pageDiff.view.count > 0 }))
                    return
                op.input("away", () => op.leave())
                return
            }
            if (op.at("away")) {
                if (!Awaited.all("tab_carry_moved", { "moved": page.tab_id !== op.witnessed("firstTab") }))
                    return
                // Read at the second landing and reported at the third: the layout followed the reader, the words did
                // not.
                op.input("back", () => {
                    op.witness("folded", page.sidebarCollapsed)
                    op.witness("log", page.commandsOpen)
                    op.witness("otherEmpty", page.pageWip.subjectText === "" && page.pageWip.bodyText === "")
                    tabsModel.setCurrentIndex(tabsModel.currentIndex === 0 ? 1 : 0)
                })
                return
            }
            // `sessions=` is the release: two tabs in the strip, one repository in memory.
            op.complete({
                "name": "tab_carry_back",
                "when": () => ({ "back": window.curPage !== null && window.curPage.tab_id === op.witnessed("firstTab"),
                                 "ready": op.whole(window.curPage) }),
                "report": () => {
                    const page = window.curPage
                    return "tab_carry tabs=" + pageRepeater.count
                           + " left=" + op.witnessed("left")
                           + " sessions=" + Harness.openSessionCount()
                           + " folded=" + op.witnessed("folded")
                           + " log=" + op.witnessed("log")
                           + " empty=" + op.witnessed("otherEmpty")
                           + " back=" + (page.pageWip.subjectText === op.typed)
                           // …and the pane holding them is the one on screen: words put back behind the commit
                           // details are only half of them being kept.
                           + " wip=" + page.wipShown
                           + " lit=" + WorktreeStand.lightsTheRead(page)
                } })
        }
    }

    // _PGG_AUTO_ACT=tab-widths: numbers, since a strip that narrowed the wrong tabs frames like one that got it right.
    // `ease=` is the width the easing stops at (`TabMetrics.titleEaseChars` letters). `crushed=` is what the widths
    // cannot say — a name drawn away to nothing (`TabProbe.tabNamesCrushed`).
    //
    // Reading the line: `widths=` is the body, read by its shape — the short names keep theirs, the ones giving way
    // share one width, `content` ≤ `view`. A short tab is not its name's width: below `ease=` a name is given half the
    // difference as air. `max=` is the ceiling (`TabShare.ceiling`); `max=` above `cap=` means the band has nothing
    // left over, the two equal that the names reached the ceiling with room to spare. The count where narrowing
    // starts, and the floor, differ per OS, so numbers are read per OS. The arithmetic is
    // `tests/qml/tst_tabwidths.qml`'s — conditions are added there, not by more counts here; this verb holds only that
    // a real font's widths reach real tabs and that this OS reached the state. A bare count is a diagnostic for
    // choosing the two strips again, never registered.
    WindowStage {
        id: tabWidthActTimer
        name: "tab_width_act"
        running: Harness.autoAct === "tab-widths"
        onTriggered: {
            // Every row laid out: both readings walk the view's items, and a just-gained row has none until the next
            // layout.
            tabWidthActTimer.complete({
                "name": "tab_width_act_ready",
                "when": () => ({ "ready": !(topBar.bandTabCount <= 0 || topBar.bandTabRun <= 0
                                            || tabProbe.tabItemCount() !== topBar.bandTabCount),
                                 "page": PageSettled.settledUnder(window) }),
                "report": () => "tab_widths crushed=" + tabProbe.tabNamesCrushed()
                    // The state reached, judged with the crush count: how many tabs crowd the band is the platform's
                    // answer (`TabStrip.tabNamesCut`).
                    + " cut=" + topBar.tabNamesCut
                    + " tabs=" + topBar.bandTabCount
                    + " run=" + Math.round(topBar.bandTabRun)
                    + " cap=" + Math.round(topBar.tabTitleCap)
                    + " floor=" + topBar.tabTitleMinW
                    + " ease=" + Math.round(topBar.tabTitleEaseW)
                    + " max=" + topBar.tabTitleMaxW
                    + " content=" + Math.round(topBar.bandTabContent)
                    + " view=" + Math.round(topBar.bandTabsWidth)
                    + " scrolls=" + topBar.bandTabScrolls
                    + " widths=" + tabProbe.tabWidths() })
        }
    }

    // _PGG_AUTO_ACT=tab-mark <index>: the tab the hand is on. `marks=` is each `✕`'s own opacity: 1 only on the tab
    // under the hand, the tab in front 0 like the rest — a rule only hover answers, which no other verb checks. The
    // pointed tab's name slides out of the mark's way (`TabItemDelegate.slide`), which `slid` waits out before the
    // picture.
    WindowStage {
        id: tabMarkActTimer
        name: "tab_mark_act"
        order: ["pointed"]
        running: Harness.autoAct === "tab-mark"
        /// The strip index of the tab the hand is put on.
        readonly property int pointed: Number(Harness.autoActArg || 1)
        onTriggered: {
            const op = tabMarkActTimer
            if (topBar.bandTabCount < op.pointed)
                return
            if (op.at("start")) {
                op.input("pointed", () => {
                    op.witness("beforeMarks", tabProbe.tabMarks())
                    tabProbe.pointAtTab(op.pointed)
                })
                return
            }
            // The marks, and the pointed tab's path, which comes up a rest after the hand (`TabItemDelegate`): ended
            // before it, the picture holds the box or not by the machine's pace. The box is the shared one, so it is
            // read as that tab's by its target.
            op.complete({
                "name": "tab_marks",
                "when": () => {
                    const tip = Tips.box
                    return { "marks": tabProbe.tabMarks() !== op.witnessed("beforeMarks"),
                             "tip": tip.visible && tip.parent === tabProbe.view.itemAtIndex(op.pointed),
                             "slid": tabProbe.namesAtRest(),
                             "page": PageSettled.windowSettled(window) }
                },
                "report": () => "tab_marks tabs=" + topBar.bandTabCount
                                + " current=" + tabsModel.currentIndex
                                + " pointed=" + op.pointed
                                + " marks=" + tabProbe.tabMarks() })
        }
    }

    // _PGG_AUTO_ACT=tab-name <index>: the names a strip of namesakes settled on, and the hover's whole path for the
    // pointed tab — one question, asked of the strip and of the hover (デザイン規約 §タブの所作 / §hover のツールチップ).
    WindowStage {
        id: tabNameActTimer
        name: "tab_name_act"
        order: ["pointed"]
        running: Harness.autoAct === "tab-name"
        readonly property int pointed: Number(Harness.autoActArg || 0)
        onTriggered: {
            const op = tabNameActTimer
            // Every row laid out first: an unreached row answers "", which reads like a blank name.
            if (!Awaited.all("tab_name_act_ready", {
                "ready": !(topBar.bandTabCount === 0 || tabProbe.tabItemCount() < topBar.bandTabCount),
                "page": PageSettled.windowSettled(window) }))
                return
            if (op.at("start")) {
                op.input("pointed", () => tabProbe.pointAtTab(op.pointed))
                return
            }
            // `unique=`: no two tabs read alike. `native=`: a backslash in a name or its hover is Windows' own
            // spelling leaking through (規約 §パスの区切り). `titles=` is for checking by eye
            // (`foo/repo,bar/repo,1/deep/repo,2/deep/repo,solo`); `said=` comes last, the one value a path can put a
            // space in. The tip is in overlay.png.
            op.complete({
                "name": "tab_name_tip",
                "when": () => ({ "tip": Tips.box.visible, "slid": tabProbe.namesAtRest() }),
                "report": () => {
                    const tip = Tips.box
                    const titles = tabProbe.tabTitles()
                    const names = titles.split(",")
                    return "tab_names tabs=" + topBar.bandTabCount
                           + " pointed=" + op.pointed
                           + " unique=" + names.every((name, at) => names.indexOf(name) === at)
                           + " native=" + (names.some(name => name.includes("\\")) || tip.text.includes("\\"))
                           + " tip=" + tip.visible
                           + " titles=" + titles
                           + " said=" + tip.text
                } })
        }
    }

    // _PGG_AUTO_ACT=solo: the harness holds the real lock on the config directory before starting this process, so the
    // picture is of the mechanism. `share=`: its store is never read, so this is the window that opens unsized — each
    // side at `Metrics.firstWindowShare` of its screen (`WindowShape.builtLength`), or at the floor where that is short
    // of it, which a sentinel lost on the way from the store would not give. On the offscreen 800x800 screen the floor
    // covers the width, so the height is the side that says it.
    WindowStage {
        id: soloActTimer
        name: "solo_act"
        running: Harness.autoAct === "solo"
        function atShare() {
            return window.width === Math.max(Math.round(Screen.width * Metrics.firstWindowShare),
                                             Math.ceil(window.floorWidth))
                && window.height === Math.max(Math.round(Screen.height * Metrics.firstWindowShare),
                                              Math.ceil(window.floorHeight))
        }
        onTriggered: {
            soloActTimer.complete({
                "name": "solo_act_ready",
                "when": () => ({ "ready": !(!AppBackend.alreadyRunning || !gate.visible),
                                 "page": PageSettled.windowSettled(window) }),
                "report": () => "solo blocked=" + AppBackend.alreadyRunning
                                + " share=" + soloActTimer.atShare()
                                + " held=" + (AppBackend.heldElsewhere !== "")
                                + " gate=" + gate.visible
                                + " main=" + mainUi.visible })
        }
    }
}
