pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui

/// The waits a road off the window or off the tab in front stands up while git is at the writes asked there
/// (`WindowQuitGate`, `WindowLeaveGate`, both on `GitWaitDialog`).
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
    // `front=` says whether the tab that pushed is still the one in front; `tabs=` counts the strip.
    WindowStage {
        id: gitWaitTimer
        name: "git_wait"
        readonly property string road: Harness.autoActArg.split(":")[0]
        readonly property string end: Harness.autoActArg.split(":")[1] || ""
        readonly property var dialog: gitWaitTimer.road === "quit" ? acts.quitWaitDialog : acts.leaveWaitDialog
        order: gitWaitTimer.end === "wait" ? ["pushed", "asked"] : ["pushed", "asked", "answered"]
        running: Harness.autoAct === "git-wait"

        /// Whether the tab that pushed is still the one in front.
        function frontKept(op) {
            return acts.window.curPage !== null && acts.window.curPage.tab_id === op.witnessed("front")
        }

        onTriggered: {
            const op = gitWaitTimer
            const page = acts.window.curPage
            if (op.at("start")) {
                if (!Awaited.all("git_wait_ready", {
                    "tabs": acts.tabsModel.openRepos.length === 2,
                    "open": page !== null && page.pageTab.state === "open" && !page.pageTab.standing,
                    "loaded": page !== null && page.pageWorktree.loaded,
                    "walked": page !== null && page.pageGraph.finishCount > 0 }))
                    return
                op.input("pushed", () => {
                    op.witness("front", page.tab_id)
                    page.pushNow()
                })
                return
            }
            if (op.at("pushed")) {
                if (!Awaited.all("git_wait_out", { "pushing": page !== null && page.pageTab.pushing }))
                    return
                // Asked once: the road may be taken on the spot, and asked again it would be a second road.
                op.input("asked", () => {
                    if (op.road === "switch")
                        acts.tabsModel.setCurrentIndex(1 - acts.tabsModel.currentIndex)
                    else if (op.road === "close")
                        acts.tabsModel.closeTab(op.witnessed("front"))
                    else
                        acts.window.close()
                })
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
                if (!Awaited.all("git_wait_up", { "dialog": op.dialog.opened }))
                    return
                if (op.end === "refused") {
                    op.input("answered", () => {
                        op.witness("seq", page.pageTab.writeSeq)
                        return Harness.letHookGo() === ""
                    })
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
                    const told = op.end !== "refused"
                        || (page !== null && page.pageTab.writeSeq > op.witnessed("seq"))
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
}
