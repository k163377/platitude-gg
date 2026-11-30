pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui
import platitude.ui.words

/// A menu raised while a write of the window's is out (`menu-wait`): which rows wait for it, and how the menu stands
/// again as it lands (デザイン規約 §メニュー). Built by `AutoActDriver`.
// An `Item` only because `QtObject` has no default property to hold the sampler below.
Item {
    id: acts

    /// `var` because naming its type would be a circle: the driver is the file that builds this one.
    required property var driver

    readonly property var page: driver.page
    readonly property var repoTab: driver.repoTab
    readonly property var worktree: driver.worktree
    readonly property var graphModel: driver.graphModel
    readonly property var branchesModel: driver.branchesModel
    readonly property var stashesModel: driver.stashesModel
    readonly property var remotesModel: driver.remotesModel
    readonly property var refRebaseItem: driver.refRebaseItem
    readonly property var refMenu: driver.refMenu
    readonly property var refRowMenu: driver.refRowMenu
    readonly property var graphPane: driver.graphPane
    readonly property var wipPane: driver.wipPane
    readonly property var fileRowMenu: driver.fileRowMenu
    readonly property var fileMenu: driver.fileMenu
    readonly property var commitMenuState: driver.commitMenuState
    readonly property var commitMenu: driver.commitMenu
    readonly property var stashMenu: driver.stashMenu
    readonly property var resetMenu: driver.resetMenu

    /// Runs `act` if it is this family's, and says whether it was (`AutoActDriver` asks each family in turn).
    function run(act, arg) {
        if (act !== "menu-wait")
            return false
        menuWaitTimer.mode = arg
        // The left menu's REMOTES row is in its remote's fold, which starts closed: opened once here, not in the
        // press that raises the menu, which is sent again until it takes.
        if (arg === "fetch-ref")
            remotesModel.toggleFolder(GitFacts.remoteBranchOf(menuWaitTimer.fetched, repoTab.remoteNames).remote)
        // The stash forms put their one input in and wait for the menu to stand again. The others can meet the
        // write landed first, and end on saying so from whichever stage it caught.
        menuWaitTimer.order = arg === "stash" || arg === "stash-ref" ? ["popped"]
                            : arg === "fetch" || arg === "fetch-ref" ? ["rewound", "fetched"] : []
        menuWaitTimer.start()
        return true
    }

    // `menu-wait` / `menu-wait after`, over `--preset slowhook`'s holding pre-commit hook: the graph row's menu raised
    // while that commit is out keeps the rows the same row offers with nothing running, every one greyed for it, and
    // gives them back once what the commit left is read — the same menu, still up, stood again on that reading
    // (デザイン規約 §メニュー). `same=` holds the rows to a count taken off the menu raised and put down on that row
    // before the commit; `held=` is how many of them grey, which a picture of grey rows next to a picture of missing
    // ones cannot say — `nothing` where no row is left to count, so `all` never stands for none.
    // `menu-wait stash`, over `--preset stashes`: the second entry's graph row menu, raised in the turn the first is
    // popped — the pop asked for and not started — waits for it all the same, and stands again on the selector the
    // entry answers to once the pop is read (`CommitMenuState.standAgain`): `was=` is the one it went up on,
    // `selector=` the one a press now acts on. `menu-wait stash-ref` is the same over the left menu's STASHES row
    // (`RefRowMenu.standAgain`).
    // `menu-wait replay`, over `--preset replay`: the plain form's line with a rebase out instead of the commit, the
    // menu raised once the rewrite shows mid-way, and photographed once its worktree row stands too (`replayRow`).
    // `named=` is the branch the `reset` card's title names — the one the rebase holds while HEAD is on none, read off
    // the tree as it is (`WorktreeModel.movedBranch`): drawn words, which no row count says.
    // `menu-wait replay-stop`, over `--preset replay-stop`: the same menu raised mid-replay, with the replay held after
    // its first step, then let go and stood again once the replay has stopped on its conflict — HEAD detached, and
    // the rows that move the branch the stopped rebase holds
    // stay, greyed for the operation (`menu::Why::StoppedOperation`), naming that branch
    // (`CommitMenuState.standAgain`). `menu-wait replay-stop-ref` is the same over the left menu's `base` row, whose
    // `rebase` row names it (`RefRowMenu.standAgain`). `stopped=` is the chips of the rows greyed for the operation, as
    // `withdrawn=` says them: a reason of their own, which `held=` leaves out, and one a row left live would drop.
    // `menu-wait conflict`, over `--preset conflict-kinds`: the plain form's line on the worktree's `both.txt` row,
    // whose menu is raised while that file is out to the merge editor — the run seeds a tool held as the presets'
    // hooks hold their commit, and git holds the write queue until it exits (`verify::repos::held_tool`). `ours=` /
    // `theirs=` are the names the two conflict rows draw and `lit=` the one tinted as the branch stood on
    // (`WorktreeModel.sideOurs` / `sideOursCurrent`; `refTint`, which the wait's greyed rows ink muted): the same
    // words and tints as the menu has with nothing running.
    // `menu-wait merge`, over `--preset slowmerge`: `side`'s graph row menu raised while `merge side` is out and its
    // commit held by a hook — `MERGE_HEAD` standing, the tree read as `MERGING` (`worktree.opText`). `why=` is what the
    // `cherry-pick` row's tooltip, forced, says: `wait` for the command running, `stopped` for an operation standing.
    // `menu-wait fetch`, over `--preset behind`: the graph row menu aimed at `origin/main`'s chip, raised in the turn
    // this window's fetch is asked, and that fetch moves `origin/main` — the page's own opening fetch answered first
    // and `origin/main` put back where `main` stands outside, so the fetch the form presses is the one that moves it
    // (`rewind`). The menu stays up and stands on where the remote branch is now (デザイン規約 §hover「外乱で閉じな
    // い」), its `push --delete` still leased to where it stood and greyed: `waited=` says the menu went up waiting for
    // the fetch, `moved=` that the fetch moved the branch, `withdrawn=` the rows that greyed where they stand.
    // `menu-wait fetch-ref` is the same over the left menu's REMOTES row (`RefRowMenu.standAgain`).
    PageStage {
        id: menuWaitTimer
        name: "menu_wait"
        /// `""`, `after`, `stash`, `stash-ref`, `replay`, `replay-stop`, `replay-stop-ref`, `conflict`, `merge`,
        /// `fetch` or `fetch-ref`, as above.
        property string mode: ""
        /// The forms whose write is a fetch, and the remote branch it moves.
        readonly property bool fetches: menuWaitTimer.mode === "fetch" || menuWaitTimer.mode === "fetch-ref"
        readonly property string fetched: "origin/main"
        /// A form that puts the rebase out rather than the commit.
        readonly property bool replays: menuWaitTimer.mode.startsWith("replay")
        /// The form that puts a merge out, held with `MERGE_HEAD` standing.
        readonly property bool merges: menuWaitTimer.mode === "merge"
        /// The merge form's `cherry-pick` row; null while the menu has none.
        function cherryPickRow() {
            for (let i = 0; i < acts.commitMenu.count; i++) {
                const row = acts.commitMenu.itemAt(i)
                if (row && row.present && row.code === "cherry-pick")
                    return row
            }
            return null
        }
        /// What that row's tooltip says it waits for.
        function why() {
            const row = menuWaitTimer.cherryPickRow()
            return row === null || !row.tip.shown ? "none"
                 : row.blockedWhy === Words.otherCommandRunning ? "wait"
                 : row.why === "standing" && row.blockedWhy === row.blockedReason ? "stopped" : "other"
        }
        /// The worktree row the conflict form raises its menu on, and hands to the merge editor.
        readonly property string conflicted: "both.txt"
        // Witnessed by the press that puts the write in: `row`, the row the menu is raised on — a commit's oid, or the
        // conflict form's path; `idleRows`, the rows it offered with nothing running; for the stash forms `raisedOn`,
        // the selector it went up on again.
        /// The level the menu opens as: a stash's graph row has its own, the left menu is another, and a worktree
        /// file's row another.
        readonly property var level: menuWaitTimer.mode === "stash" ? acts.stashMenu
                                   : menuWaitTimer.mode === "stash-ref" || menuWaitTimer.mode === "replay-stop-ref"
                                     || menuWaitTimer.mode === "fetch-ref"
                                     ? refMenu : menuWaitTimer.mode === "conflict" ? fileMenu : commitMenu
        /// What draws that level and says when it stands again: a menu up over a reading that moved follows it a turn
        /// later (`MenuLines.followDue`). Null while the level's opener is not built.
        readonly property var lines: {
            const opener = menuWaitTimer.level === refMenu ? refRowMenu
                         : menuWaitTimer.level === fileMenu ? fileRowMenu : commitMenuState
            return opener ? opener.lines : null
        }
        /// The selector the stash's menu acts on.
        readonly property string selector: menuWaitTimer.mode === "stash-ref" ? refRowMenu.refId
                                                                              : commitMenuState.menuStashRef
        /// The branch the menu's rows name: the `reset` card's title, or on the left menu the `rebase` row's.
        function named() {
            return menuWaitTimer.mode === "replay-stop-ref" ? refRebaseItem.refName : resetMenu.titleRef
        }
        /// What the two conflict rows name, and which of them is tinted as the current branch.
        function sides() {
            const oursLit = Qt.colorEqual(fileRowMenu.keepItem.refTint, Theme.textLink)
            const theirsLit = Qt.colorEqual(fileRowMenu.takeItem.refTint, Theme.textLink)
            return " ours=" + fileRowMenu.keepItem.refName + " theirs=" + fileRowMenu.takeItem.refName
                   + " lit=" + (oursLit && theirsLit ? "both" : oursLit ? "ours" : theirsLit ? "theirs" : "none")
        }
        /// The row's own right-click (`GraphRowDelegate.askMenu`) on the commit `row`, the left menu's door, or the
        /// right-click on the worktree's row of the conflicted file `row` (`NavItemDelegate.rowPressed`). False while
        /// the row has no delegate to answer.
        function raise(row) {
            if (menuWaitTimer.mode === "stash-ref")
                return page.openRefMenu("stash", stashesModel.nameAt(1), stashesModel.fullAt(1), row, true)
            if (menuWaitTimer.mode === "fetch-ref")
                return page.openRefMenu("remote", menuWaitTimer.fetched, menuWaitTimer.fetched, row, true)
            if (menuWaitTimer.mode === "fetch") {
                page.openRowMenu(row, { "kind": "remote", "name": menuWaitTimer.fetched })
                return menuWaitTimer.level.visible
            }
            if (menuWaitTimer.mode === "replay-stop-ref")
                return page.openRefMenu("branch", "base", "base", branchesModel.oidOfName("base"))
            if (menuWaitTimer.mode === "conflict") {
                const file = wipPane.rowIn("conflicts", row)
                if (file === null)
                    return false
                file.rowPressed(Qt.RightButton, Qt.NoModifier)
                return menuWaitTimer.level.visible
            }
            const item = graphPane.view.itemAtIndex(graphModel.rowOf(row))
            if (item === null)
                return false
            item.askMenu()
            return menuWaitTimer.level.visible
        }
        /// The rows that start git — every row on show but the cards' titles, which open their cards whatever the rows
        /// inside say, and a row that reads the screen alone (`AppMenuItem.startsCommand`: `Copy path`) — and how many
        /// of them grey. A row greyed for a reason of its own (`blockedReason`: the delete table's row on the branch
        /// the tree is on) greys whether or not anything runs, so it is not one the wait holds.
        function held() {
            const level = menuWaitTimer.level
            let rows = 0
            let greyed = 0
            for (let i = 0; i < level.count; i++) {
                const row = level.itemAt(i)
                if (!row || !row.present || row.codeColSeat === undefined || row.subMenu || !row.startsCommand)
                    continue
                if (row.ownBlocked && !row.withdrawn)
                    continue
                rows++
                if (row.blocked)
                    greyed++
            }
            return rows === 0 ? "nothing" : greyed === rows ? "all" : greyed === 0 ? "none" : greyed + "/" + rows
        }
        /// The chips of the rows on show that greyed where they stand, as `menu-follow` says them.
        function withdrawn() {
            const level = menuWaitTimer.level
            const chips = []
            for (let i = 0; i < level.count; i++) {
                const row = level.itemAt(i)
                if (row && row.present && row.withdrawn === true)
                    chips.push(menuWaitTimer.chipOf(row))
            }
            return chips.length === 0 ? "none" : chips.join(",")
        }
        /// The chips of the rows on show greyed for an operation stopped in the tree.
        function stopped() {
            const level = menuWaitTimer.level
            const chips = []
            for (let i = 0; i < level.count; i++) {
                const row = level.itemAt(i)
                if (row && row.present && !row.subMenu && row.blocked && row.why === "standing")
                    chips.push(menuWaitTimer.chipOf(row))
            }
            return chips.length === 0 ? "none" : chips.join(",")
        }
        /// A row's chip as these lines say it: its code, else its words, spaces dropped.
        function chipOf(row) {
            return (row.code !== "" ? row.code : row.words).replace(/ /g, "")
        }
        function line(stage) {
            const level = menuWaitTimer.level
            const stash = menuWaitTimer.mode === "stash" || menuWaitTimer.mode === "stash-ref"
            const was = stash ? menuWaitTimer.witnessed("raisedOn") : ""
            return "menu_wait stage=" + stage
                   + " same=" + (level.offeredRows === menuWaitTimer.witnessed("idleRows"))
                   + " held=" + menuWaitTimer.held()
                   + " open=" + level.visible
                   + (was !== "" ? " was=" + was + " selector=" + menuWaitTimer.selector : "")
                   + (menuWaitTimer.replays ? " named=" + menuWaitTimer.named() + " stopped=" + menuWaitTimer.stopped()
                                            : "")
                   + (menuWaitTimer.mode === "conflict" ? menuWaitTimer.sides() : "")
                   + (menuWaitTimer.merges ? " why=" + menuWaitTimer.why() : "")
                   + (menuWaitTimer.fetches
                      ? " waited=" + menuWaitTimer.witnessed("waited")
                        + " moved=" + (remotesModel.oidOfName(menuWaitTimer.fetched) !== menuWaitTimer.witnessed("row"))
                        + " withdrawn=" + menuWaitTimer.withdrawn()
                      : "")
                   + " rows=" + level.offeredRows + " busy=" + repoTab.busyCount
        }
        /// A write that landed before `what` left no moment to photograph, and says so rather than wait out the
        /// watchdog.
        function missed(what) {
            return "menu_wait_missed the write landed before " + what
        }
        /// The second stash's menu, counted and put down; then the first popped and the menu raised again in the same
        /// turn. False while the listing is not in.
        function popUnder() {
            if (stashesModel.fullAt(1) === "")
                return false
            const oid = stashesModel.oidOfName(stashesModel.nameAt(1))
            if (!menuWaitTimer.raise(oid))
                return false
            menuWaitTimer.witness("row", oid)
            menuWaitTimer.witness("idleRows", menuWaitTimer.level.offeredRows)
            menuWaitTimer.level.dismiss()
            const popped = stashesModel.fullAt(0)
            driver.pressWrite("stash-pop", () => {
                page.popStash(popped)
                return true
            })
            menuWaitTimer.raise(oid)
            menuWaitTimer.witness("raisedOn", menuWaitTimer.selector)
            return true
        }
        /// `origin/main` put back where `main` stands, as a terminal would (`git update-ref`): the far side is ahead of
        /// it again, so the fetch the forms press moves it. Says whether it was put.
        function rewind() {
            const args = ["update-ref", "refs/remotes/" + menuWaitTimer.fetched, "refs/heads/main"]
            return Harness.runGit(repoTab.repoPath, args.join("\n")).startsWith("0 ")
        }
        /// The remote branch's menu counted with nothing running and put down; then this window's fetch asked and the
        /// menu raised again in the same turn, so it waits for that fetch. False while the branch is not listed.
        function fetchUnder() {
            const oid = remotesModel.oidOfName(menuWaitTimer.fetched)
            if (oid === "")
                return false
            if (!menuWaitTimer.raise(oid))
                return false
            menuWaitTimer.witness("row", oid)
            menuWaitTimer.witness("idleRows", menuWaitTimer.level.offeredRows)
            menuWaitTimer.level.dismiss()
            driver.pressFetch()
            menuWaitTimer.raise(oid)
            // Raised with the fetch out, the menu waits for it: what the forms are about, and what a fetch landed
            // before the raise would leave untried.
            menuWaitTimer.witness("waited", menuWaitTimer.level.waiting === true)
            return true
        }
        /// The row's menu counted with nothing running and put down, then the write pressed under it: the replay
        /// forms' rebase, the conflict form's merge editor on the file the menu chose, or the commit. False while the
        /// row has no delegate to answer.
        function pressUnder() {
            if (menuWaitTimer.mode === "conflict") {
                if (!menuWaitTimer.raise(menuWaitTimer.conflicted))
                    return false
                menuWaitTimer.witness("row", menuWaitTimer.conflicted)
                menuWaitTimer.witness("idleRows", menuWaitTimer.level.offeredRows)
                menuWaitTimer.level.dismiss()
                return driver.pressWrite("mergetool", () => {
                    // Counted before the press, as `open-mergetool` counts: with nothing handed over no write goes.
                    const handed = fileRowMenu.chosenConflicts().length
                    fileRowMenu.openInMergeTool()
                    return handed > 0
                })
            }
            if (menuWaitTimer.merges) {
                const side = branchesModel.oidOfName("side")
                if (side === "" || !menuWaitTimer.raise(side))
                    return false
                menuWaitTimer.witness("row", side)
                menuWaitTimer.witness("idleRows", menuWaitTimer.level.offeredRows)
                menuWaitTimer.level.dismiss()
                return driver.pressWrite("merge", () => {
                    repoTab.merge("side", false, false, "")
                    return true
                })
            }
            // The row under HEAD's where there is one, as `commit-menu` takes; HEAD's own over a single commit.
            const below = graphModel.oidAt(graphModel.rowOf(worktree.headOid) + 1)
            const oid = below !== "" ? below : worktree.headOid
            if (!menuWaitTimer.raise(oid))
                return false
            menuWaitTimer.witness("row", oid)
            menuWaitTimer.witness("idleRows", menuWaitTimer.level.offeredRows)
            menuWaitTimer.level.dismiss()
            if (menuWaitTimer.replays) {
                return driver.pressWrite("rebase", () => {
                    // `--preset replay`'s other line, held after its first step by the preset's hook
                    // (`demo::deep::replay`) — until the app is on its way out, or for `replay-stop` until the run
                    // lets it go to its conflict.
                    repoTab.rebase("base", "")
                    return true
                })
            }
            page.showWip()
            wipPane.setMessage("chore: held by a hook", "")
            return driver.pressCommitNow("commit")
        }
        onTriggered: {
            const op = menuWaitTimer
            if (op.at("start")) {
                // The opening's own fetch, landing later, would move `origin/main` itself, ahead of the fetch the
                // forms press.
                if (!Awaited.all("menu_wait_idle", { "open": repoTab.state === "open",
                                                     "idle": repoTab.busyCount === 0,
                                                     "page": PageSettled.settled(page),
                                                     "opening": !op.fetches || PageSettled.openingFetchIn(repoTab) }))
                    return
                if (op.mode === "stash" || op.mode === "stash-ref")
                    op.input("popped", () => op.popUnder())
                else if (op.fetches)
                    op.input("rewound", () => op.rewind())
                else
                    op.input("pressed", () => op.pressUnder())
                return
            }
            if (op.at("rewound")) {
                // The window has read the far side's branch back where `main` stands.
                if (!Awaited.all("menu_wait_rewound", {
                    "rewound": remotesModel.oidOfName(op.fetched) === branchesModel.oidOfName("main"),
                    "page": PageSettled.settled(page) }))
                    return
                op.input("fetched", () => op.fetchUnder())
                return
            }
            // Read first at every stage under the write: a write that has landed ends the run on saying so. A
            // completion waits for the page settled, as any does. Under the hook or the tool this tree's polls stand
            // down (`RepoSession::begin_poll`) while the reads the press asked for land; under a merge or a replay
            // the polls go on, since they replay history, and the page settles between them — the replay held after
            // its first step reads the same each time.
            const landed = driver.wroteAndSettled()
            if (op.at("pressed")) {
                // A hook holds the commit of the plain form, `after` and the merge form, the seeded tool holds the
                // conflict form's file, and the preset's hook holds the replay after its first step, until the run
                // lets it go or the app is on its way out (`demo::remote::slowhook` / `slowmerge`,
                // `verify::repos::held_tool`, `demo::deep::replay`) — `after` and the replay's stop let go once the
                // menu is up, the others never — so it is still out when the menu goes up. One that has landed already
                // left no moment to raise it in. A replay's menu goes up once the rewrite shows mid-way — HEAD
                // detached, `REBASING` counted — which is what a menu standing on the worktree as it is would lose its
                // rows to (`RepoPage.treeAtAsk`).
                if (landed) {
                    op.complete({ "name": "menu_wait_out", "when": () => ({ "landed": driver.wroteAndSettled() }),
                                  "report": () => op.missed("the menu could go up under it") })
                    return
                }
                if (!Awaited.all("menu_wait_out", {
                    "out": repoTab.busyCount !== 0,
                    "down": !op.level.visible,
                    "rewriting": !(op.replays || op.merges) || worktree.opText !== "" }))
                    return
                op.input("raised", () => op.raise(op.witnessed("row")))
                return
            }
            if (op.mode === "" || op.mode === "conflict") {
                // The menu stands over the write still out; the reads the press invalidated (the selected commit's
                // own, the lists' rows) land while the hook holds the commit or the tool holds the file, and the
                // picture is of them landed.
                if (landed) {
                    op.complete({ "name": "menu_wait_during", "when": () => ({ "landed": driver.wroteAndSettled() }),
                                  "report": () => op.missed("its reads could settle under the menu") })
                    return
                }
                op.complete({ "name": "menu_wait_during", "when": () => ({ "menu": op.level.visible }),
                              "report": () => op.line("during") })
                return
            }
            if (op.merges) {
                // The menu over the merge still held by its hook, `MERGE_HEAD` standing: the cherry-pick row's
                // tooltip, forced (verify-ui §hover の絵の撮り方), says what the row waits for. `MERGING` comes in on
                // a status read and the worktree row it stands up on the walk behind it: the page settles once the
                // row is in (`PageSettled`'s `wipRow`), and the tooltip's delay can run out before then.
                if (landed) {
                    op.complete({ "name": "menu_wait_tip", "when": () => ({ "landed": driver.wroteAndSettled() }),
                                  "report": () => op.missed("its row's tooltip could be read") })
                    return
                }
                if (op.at("raised") && !op.input("tipped", () => {
                    const row = op.cherryPickRow()
                    if (row === null)
                        return false
                    row.tipForced = true
                    return true
                }))
                    return
                op.complete({ "name": "menu_wait_tip", "when": () => ({ "tip": op.why() !== "none" }),
                              "report": () => op.line("during") })
                return
            }
            if (op.mode === "replay") {
                // Raised before the row, not after: the rebuild that brings the row puts the commit replayed above the
                // one the menu was counted on.
                if (landed) {
                    op.complete({ "name": "menu_wait_row", "when": () => ({ "landed": driver.wroteAndSettled() }),
                                  "report": () => op.missed("its worktree row stood") })
                    return
                }
                if (op.at("raised") && !op.input("row_asked", () => driver.askReplayRow()))
                    return
                op.complete({ "name": "menu_wait_row", "when": () => driver.replayRow(),
                              "report": () => op.line("during") })
                return
            }
            if ((op.mode === "after" || op.mode.startsWith("replay-stop")) && op.at("raised")) {
                // The menu up over the commit, or over the replay held after its first step
                // (`demo::deep::replay_stop`), which only this lets go: the commit lands, or the replay runs on to its
                // stop, under the menu. A mark that could not be left is said with the stage.
                op.input("released", () => Harness.letHookGo(),
                         why => why === "" ? "" : "menu_wait let go " + why)
                return
            }
            // `after`, the stash forms and the replay's stop: the menu's own word that it stood again, beside the
            // write's. The menu waits on every command of the window's out, the doors a replay holds included
            // (`RepoPage.runningWhy`); the barrier answers for this run's write alone. The reads behind the write move
            // what the rows stand on, and the menu follows a turn after: its rows are read once no follow is due.
            op.complete({
                "name": "menu_wait_up",
                "when": () => ({ "written": driver.wroteAndSettled(), "stood": !op.level.waiting,
                                 "followed": op.lines !== null && !op.lines.followDue }),
                "report": () => op.line("after") })
        }
    }
}
