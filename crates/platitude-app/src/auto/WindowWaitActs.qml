pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui

/// The waits a road off the window or off the tab in front stands up while git is at the writes asked there
/// (`WindowQuitGate`, `WindowLeaveGate`, both on `GitWaitDialog`), and what those writes leave on the page where the
/// tab moves to another worktree instead, which no wait holds.
// An `Item` only because `QtObject` has no default property to hold the timers; it is sizeless.
Item {
    id: acts

    required property var window
    required property TabsModel tabsModel
    required property GitWaitDialog quitWaitDialog
    required property GitWaitDialog leaveWaitDialog

    // _PGG_AUTO_ACT=git-wait <road>:<end> (`--preset basic --preset prepush-held`: the tab in front pushes, its
    // `pre-push` hook holding the push until the run lets it go and then saying no, the other tab beside it). With the
    // push out the road is asked — `switch` presses the other tab, `close` the front tab's ✕, `quit` the window's
    // close — and the wait stands up: `wait` photographs it. Then git answers with its refusal (`refused`: the road is
    // dropped and the page in front says why), or the discard is pressed through (`discard`: the push is given up and
    // the road taken), or the `✕` is pressed (`cancel`: the road dropped, the push still out — Escape shares its body
    // only through Qt's own `closePolicy`). `quit:wait` is no run — `quit-waits` photographs the same dialog —, nor
    // `quit:discard`: the window would go before its picture.
    //
    // A third word behind `refused` or `discard`, `<road>:<end>:moved`, stands the tab in the preset's linked worktree
    // between the push and the road: the page stays through the move, and the road waits on the push the tab asked
    // before it (`Hub::tab_writes`) — its refusal told by the page arrived at, its discard reaching the session left.
    //
    // `front=` says whether the tab that pushed is still the one in front; `tabs=` counts the strip.
    WindowStage {
        id: gitWaitTimer
        name: "git_wait"
        readonly property string road: Harness.autoActArg.split(":")[0]
        readonly property string end: Harness.autoActArg.split(":")[1] || ""
        readonly property bool moved: Harness.autoActArg.split(":")[2] === "moved"
        readonly property var dialog: gitWaitTimer.road === "quit" ? acts.quitWaitDialog : acts.leaveWaitDialog
        order: gitWaitTimer.moved ? ["pushed", "moved", "asked", "answered"]
             : gitWaitTimer.end === "wait" ? ["pushed", "asked"]
             : ["pushed", "asked", "answered"]
        running: Harness.autoAct === "git-wait"

        /// Whether the tab that pushed is still the one in front.
        function frontKept(op) {
            return acts.window.curPage !== null && acts.window.curPage.tab_id === op.witnessed("front")
        }
        /// Asks the road, once: it may be taken on the spot, and asked again it would be a second road.
        function askRoad(op) {
            op.input("asked", () => {
                if (op.road === "switch")
                    acts.tabsModel.setCurrentIndex(1 - acts.tabsModel.currentIndex)
                else if (op.road === "close")
                    acts.tabsModel.closeTab(op.witnessed("front"))
                else
                    acts.window.close()
            })
        }

        onTriggered: {
            const op = gitWaitTimer
            const page = acts.window.curPage
            if (op.at("start")) {
                if (!Awaited.all("git_wait_ready", {
                    "tabs": acts.tabsModel.openRepos.length === 2,
                    "open": page !== null && page.pageTab.state === "open" && !page.pageTab.standing,
                    "loaded": page !== null && page.pageWorktree.loaded,
                    "walked": page !== null && page.pageGraph.finishCount > 0,
                    "away": !op.moved || (page !== null && WorktreeStand.elsewhere(page) !== "") }))
                    return
                op.input("pushed", () => {
                    op.witness("front", page.tab_id)
                    if (op.moved)
                        op.witness("away", WorktreeStand.elsewhere(page))
                    // Bare, not `pressWrite` (`WindowStage`): no dispatch to join here.
                    page.pushNow()
                })
                return
            }
            if (op.at("pushed")) {
                if (!Awaited.all("git_wait_out", { "pushing": page !== null && page.pageTab.pushing }))
                    return
                if (!op.moved) {
                    op.askRoad(op)
                    return
                }
                op.input("moved", () => WorktreeStand.standIn(page, op.witnessed("away")))
                return
            }
            if (op.at("moved")) {
                if (!Awaited.all("git_wait_moved", { "stood": WorktreeStand.arrived(page, op.witnessed("away")) }))
                    return
                op.askRoad(op)
                return
            }
            if (op.end === "wait") {
                op.complete({
                    "name": "git_wait_up",
                    "when": () => ({ "dialog": op.dialog.opened, "page": PageSettled.windowSettled(acts.window) }),
                    "report": () => "git_wait road=" + op.road
                        + " dialog=" + op.dialog.opened
                        + " purpose=" + op.dialog.purpose
                        + " front=" + op.frontKept(op)
                        + " pushing=" + (acts.window.curPage !== null && acts.window.curPage.pageTab.pushing) })
                return
            }
            if (op.at("asked")) {
                // The refusal is told by the page in front's bar (`told`), so it is shut as git is let go. Not the
                // tab's watch: a `moved` run's push is the session it left (`RepoTab::restand`).
                const shut = op.end !== "refused" || (page !== null && !page.noticeCard.open)
                if (!Awaited.all("git_wait_up", { "dialog": op.dialog.opened, "shut": shut }))
                    return
                if (op.end === "refused") {
                    op.input("answered", () => Harness.letGitGo() === "")
                } else if (op.end === "cancel") {
                    // Through the `✕` itself: its wiring is the run's to hold.
                    op.input("answered", () => op.dialog.stayMark.click())
                } else {
                    op.input("answered", () => op.dialog.wayOut.completeHold())
                }
                return
            }
            op.complete({
                "name": "git_wait_answered",
                "when": () => {
                    const page = acts.window.curPage
                    const told = op.end !== "refused" || (page !== null && page.noticeCard.open)
                    return { "shut": !op.dialog.opened,
                             "told": told,
                             "page": page !== null && PageSettled.settled(page) }
                },
                "report": () => {
                    const page = acts.window.curPage
                    const told = op.end === "cancel" ? " pushing=" + page.pageTab.pushing
                                                     : " notice=" + page.noticeCard.open
                                                       + " said=" + page.noticeCard.label
                    return "git_wait road=" + op.road
                        + " dialog=" + op.dialog.opened
                        + " front=" + op.frontKept(op)
                        + " tabs=" + acts.tabsModel.openRepos.length
                        + " window=" + acts.window.visible
                        + told
                } })
        }
    }

    // _PGG_AUTO_ACT=write-left <delete|delete:refused|commit|rebase|rebase:stops> (`--preset slowhook-beside`, whose
    // hooks hold the commit and the push until the run lets them go, and take them; the rebases over `replay-beside` /
    // `replay-stop-beside`, held after the first step): the write still out as the tab stands in the linked worktree.
    // `delete`: the row of a branch `origin` alone has, taken off at the press, stays off there (`hidden=`) though the
    // listing the next session read has the branch (`listed=`), and so does the commit only it holds (`drawn=`, its row
    // on the graph); the list lets go of the row once git has deleted the branch and that session has read again for it
    // (`after=`; `ops::StandIn`), and the commit is not drawn back (`redrawn=`; `session::leaving`). `delete:refused`:
    // `origin` keeps the branch, and its row and its commit come back with the refusal told there. `commit`: the words
    // it went out with are put back as the tab returns before git's answer (`back=`), and go at its landing (`after=`;
    // `Hub::commit_landed`). `rebase`: the tab comes back on the commit it stood on elsewhere and stays there (`kept=`)
    // — what the rebase has standing half-way is no operation to land on (`WorktreeBranchFlow.operationRuns`), and it
    // ends with none; `rebase:stops` ends on a conflict, whose ways out the page lands on (`wip=`).
    WindowStage {
        id: writeLeftTimer
        name: "write_left"
        readonly property bool rebases: Harness.autoActArg.split(":")[0] === "rebase"
        readonly property bool deletes: Harness.autoActArg !== "commit" && !writeLeftTimer.rebases
        /// The branch deleted: the one `origin` lets go, or the one it keeps.
        readonly property string far: Harness.autoActArg === "delete:refused" ? "origin/feature/kept"
                                                                             : "origin/feature/far"
        /// Words no repository can produce.
        readonly property string typed: "chore: sent before the tab moved"
        order: writeLeftTimer.deletes ? ["sent", "left", "answered"] : ["sent", "left", "returned", "answered"]
        after: ["page/act/dispatched"]
        running: Harness.autoAct === "write-left"

        /// Whether the graph has a row for the commit `oid`.
        function draws(page, oid) {
            return page.pageGraph.rowOfKey(GitFacts.commitKey(oid)) >= 0
        }
        /// Whether the branch deleted is listed and its commit drawn — what the press takes off.
        function stands(op, page) {
            const tip = page.pageSidebar.remotesModel.oidOfName(op.far)
            return tip !== "" && op.draws(page, tip)
        }
        /// Sends the write: the commit as its button does, the delete and the rebase past the rows that send them —
        /// each is there to be out as the tab leaves, and the presses are `delete-remote-go`'s and `rebase-stops`'s.
        /// Answers whether it went in.
        function send(op, page) {
            if (op.deletes) {
                const tip = page.pageSidebar.remotesModel.oidOfName(op.far)
                op.witness("tip", tip)
                return op.pressWrite(page.pageTab, "push", () => {
                    page.pageTab.deleteRemoteBranch(op.far, tip)
                    return true
                })
            }
            if (op.rebases) {
                const onto = page.pageSidebar.branchesModel.oidOfName("base")
                return op.pressWrite(page.pageTab, "rebase", () => {
                    page.pageTab.rebase("branch", "base", onto, "")
                    return true
                })
            }
            page.showWip()
            page.pageWip.setMessage(op.typed, "")
            return op.pressWrite(page.pageTab, "commit", () => {
                page.commitNow()
                return true
            })
        }

        onTriggered: {
            const op = writeLeftTimer
            const page = acts.window.curPage
            if (op.at("start")) {
                if (!Awaited.all("write_left_ready", {
                    "joined": op.joined(),
                    "open": page !== null && page.pageTab.state === "open" && !page.pageTab.standing,
                    "loaded": page !== null && page.pageWorktree.loaded,
                    "walked": page !== null && page.pageGraph.finishCount > 0,
                    "away": page !== null && WorktreeStand.elsewhere(page) !== "",
                    "stands": page !== null && (!op.deletes || op.stands(op, page)) }))
                    return
                op.input("sent", () => {
                    op.witness("home", page.pageTab.repoPath)
                    op.witness("away", WorktreeStand.elsewhere(page))
                    return op.send(op, page)
                })
                return
            }
            if (op.at("sent")) {
                // The rebase out and read half-way there, as it is when the tab comes back to it.
                if (!Awaited.all("write_left_out", { "out": page.pageTab.busyCount > 0,
                                                     "half": !op.rebases || page.pageWorktree.movesBlocked }))
                    return
                op.input("left", () => WorktreeStand.standIn(page, op.witnessed("away")))
                return
            }
            if (op.at("left")) {
                // A push is paced elsewhere, and takes the slot it shares with the background reads — the only one in a
                // pool of four (`process::Limits::of`) — so under the delete this session's reads of the other
                // worktrees wait for the push the run holds: the page owes them (`readings`) until it is let go.
                const owedLater = op.deletes ? ["readings"] : []
                if (!Awaited.all("write_left_away", {
                    "stood": WorktreeStand.arrived(page, op.witnessed("away")),
                    "page": page !== null && PageSettled.missing(page).every(read => owedLater.includes(read)) }))
                    return
                if (!op.deletes) {
                    op.input("returned", () => {
                        op.witness("stood", page.selectedOid)
                        return WorktreeStand.standIn(page, op.witnessed("home"))
                    })
                    return
                }
                op.input("answered", () => {
                    op.witness("listed", page.pageSidebar.remotesModel.oidOfName(op.far) !== "")
                    op.witness("hidden", page.pageTab.goneRemote.includes(op.far))
                    op.witness("drawn", op.draws(page, op.witnessed("tip")))
                    return Harness.letGitGo() === ""
                })
                return
            }
            if (op.at("returned")) {
                // Under the rebase the page goes on owing what the arrival settles on (`WorktreeBranchFlow.owed`).
                const landing = op.rebases ? ["landing"] : []
                if (!Awaited.all("write_left_home", {
                    "stood": WorktreeStand.arrived(page, op.witnessed("home")),
                    "half": !op.rebases || page.pageWorktree.movesBlocked,
                    "page": page !== null && PageSettled.missing(page).every(read => landing.includes(read)) }))
                    return
                op.input("answered", () => {
                    if (!op.rebases)
                        op.witness("back", page.pageWip.subjectText === op.typed)
                    return Harness.letGitGo() === ""
                })
                return
            }
            // Off the writes out once the session standing has read for it, git's answer told before that.
            op.complete({
                "name": "write_left_read",
                "when": () => {
                    const page = acts.window.curPage
                    return { "read": page !== null && page.pageTab.writesOutIds().length === 0,
                             "page": page !== null && PageSettled.settled(page) }
                },
                "report": () => {
                    const page = acts.window.curPage
                    if (op.deletes)
                        return "write_left write=" + Harness.autoActArg
                            + " listed=" + op.witnessed("listed")
                            + " hidden=" + op.witnessed("hidden")
                            + " drawn=" + op.witnessed("drawn")
                            + " after=" + (page.pageTab.goneRemote.length > 0 ? "hidden"
                                           : page.pageSidebar.remotesModel.oidOfName(op.far) !== "" ? "listed" : "gone")
                            + " redrawn=" + op.draws(page, op.witnessed("tip"))
                    if (op.rebases)
                        return "write_left write=" + Harness.autoActArg
                            + " kept=" + (op.witnessed("stood") !== "" && page.selectedOid === op.witnessed("stood"))
                            + " stops=" + page.pageWorktree.movesBlocked
                            + " wip=" + page.wipShown
                    return "write_left write=commit back=" + op.witnessed("back")
                        + " after=" + (page.pageWip.subjectText === "" ? "empty" : "words")
                } })
        }
    }
}
