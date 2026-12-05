pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui
import platitude.ui.words

/// Rewriting what is already committed: squash, reword, drop, cherry-pick, revert, merge, rebase and reset —
/// and the menus that offer them. Built by `AutoActDriver`.
// An `Item` only because `QtObject` has no default property to hold the timers below.
Item {
    id: acts

    /// `var` because naming its type would be a circle: the driver is the file that builds this one.
    required property var driver

    readonly property var page: driver.page
    readonly property var repoTab: driver.repoTab
    readonly property var worktree: driver.worktree
    readonly property var graphModel: driver.graphModel
    readonly property var branchesModel: driver.branchesModel
    readonly property var tagsModel: driver.tagsModel
    readonly property var stashesModel: driver.stashesModel
    readonly property var remotesModel: driver.remotesModel
    readonly property var refRebaseItem: driver.refRebaseItem
    readonly property var refPullItem: driver.refPullItem
    readonly property var refMenu: driver.refMenu
    readonly property var refRowMenu: driver.refRowMenu
    readonly property var graphPane: driver.graphPane
    readonly property var detailsPane: driver.detailsPane
    readonly property var wipPane: driver.wipPane
    readonly property var fileRowMenu: driver.fileRowMenu
    readonly property var fileMenu: driver.fileMenu
    readonly property var commitMenuState: driver.commitMenuState
    readonly property var commitMenu: driver.commitMenu
    readonly property var stashMenu: driver.stashMenu
    readonly property var dropCommitItem: driver.dropCommitItem
    readonly property var resetMenu: driver.resetMenu
    readonly property var commitBranchCard: driver.commitBranchCard
    readonly property var commitTagCard: driver.commitTagCard
    readonly property var hardResetItem: driver.hardResetItem
    readonly property var writeBarrier: driver.barrierWrite

    /// Runs `act` if it is one of this family's, and says whether it was (`AutoActDriver` asks each family in turn).
    function run(act, arg) {
        if (act === "squash" || act === "fold-first-commit") {
            // The fold, and the one refusal a window is still asked for (`report::fold_first_commit`); the other
            // refusal shapes take the same road and are held by `repo_tab::tests::drain_report` and
            // `tst_reportdress.qml`.
            // Opened first: the fold is a replay that stashes the work while it runs, and whether a graph pass
            // catches it half-way (reader lands on a commit) or not (reader stays on the worktree row) is the
            // scheduler's. Started from the commit, both end on a commit's page (`followVanishedCommit`).
            const foldOid = driver.autoActOid(arg)
            acts.readCommit(foldOid)
            page.openRowMenu(foldOid)
            page.squashCommit(foldOid)
            if (act !== "squash")
                driver.barrierNotice.start()
        } else if (act === "reword" || act === "edit-message"
                   || act === "edit-message-leave" || act === "edit-message-refused"
                   || act === "edit-message-focus" || act === "edit-message-away") {
            // HEAD's own: the only row that takes typing (`offers::message_edit`), branch or not.
            // The typing forms type their argument. `reword` has no default: with none it sends an empty subject,
            // nothing is written and the run waits out the watchdog. A registered line is split on spaces (and so is
            // `gate --verb`), so what is typed is one word.
            page.jumpToRef(worktree.headOid)
            rewordTimer.order = act === "edit-message-focus" ? ["focused"]
                              : act === "edit-message-away" ? ["focused", "away"]
                              : act === "reword" ? ["typed", "saved"]
                              : act === "edit-message-leave" ? ["typed", "left"]
                              : ["typed"]
            rewordTimer.start()
        } else if (act === "amend-again") {
            // HEAD's own commit left for the one below and opened again, over a stage that takes back all HEAD
            // changed (`--preset undone`): the amend comes back into view while git's last answer still says it
            // empties. That answer is taken down as the watch starts (`RepoTab.watchAmend`), inside the change of
            // the bindings that say an amend is in view (`RepoPage.amendInView` / `messageEdit`); told on the whole
            // tab's notify, it would run them again while they are being written — binding loops, which
            // `verify::loops` reads.
            page.jumpToRef(worktree.headOid)
            amendAgainTimer.start()
        } else if (act === "cherry-pick" || act === "cherry-pick-stops") {
            const pickOid = driver.autoActOid(arg)
            const pickRow = graphModel.rowOf(pickOid)
            if (pickRow >= 0) {
                graphPane.jumpToRow(pickRow)
                page.activateRow(pickOid)
            }
            // Through → answers at the tip; stopped → answers in the worktree
            // (規約 §履歴を合流させる / §進行中の操作から出る). Revert and merge land the same way.
            if (act === "cherry-pick-stops")
                opStoppedTimer.start()
            else
                tipLandedTimer.start()
            repoTab.cherryPick(pickOid)
        } else if (act === "reset-soft" || act === "reset-mixed") {
            const backTo = acts.resetTarget(arg)
            acts.readCommit(backTo)
            page.openRowMenu(backTo)
            const mode = act === "reset-soft" ? "soft" : "mixed"
            resetLandedTimer.begin(backTo, mode)
            page.moveBranchHere(mode)
        } else if (act === "reset-hard" || act === "reset-hard-confirm") {
            // "-confirm" stops with the held row on screen; "reset-hard" runs the hold to its end.
            const wipeTo = acts.resetTarget(arg)
            acts.readCommit(wipeTo)
            page.openRowMenu(wipeTo)
            resetMenu.offer()
            if (act === "reset-hard") {
                // Read before the hold runs out: the reset takes the files the row counts. Said beside the landing.
                driver.act.witness("resetRow", acts.resetRow())
                driver.reportAtCompletion(() => driver.act.witnessed("resetRow"))
                resetLandedTimer.begin(wipeTo, "hard")
                hardResetItem.completeHold()
            } else {
                driver.reportAtCompletion(() => acts.resetRow())
            }
        } else if (act === "menu-wait") {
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
        } else if (act === "commit-menu" || act === "reset-menu"
                   || act === "branch-card" || act === "tag-card") {
            // With no row named, the row under HEAD's: most of this menu is about a commit the branch is not on, and
            // the rows above HEAD belong to whatever else the graph is showing. A row named is a branch's or a remote
            // branch's commit (`autoActOid`). The BRANCH card's own case is HEAD's row aimed at the branch the tree is
            // on: the card holds a local branch's upstream rows, and a remote-tracking chip — what the row under HEAD
            // often draws — has no card (`RefBranchMenu.applies`).
            let menuOid = arg === "" ? "" : driver.autoActOid(arg)
            if (menuOid === "" && act === "branch-card") {
                page.openRowMenu(worktree.headOid, { "kind": "branch", "name": worktree.branch })
            } else {
                if (menuOid === "")
                    menuOid = graphModel.oidAt(graphModel.rowOf(worktree.headOid) + 1)
                page.openRowMenu(menuOid)
            }
            if (act === "reset-menu")
                resetMenu.offer()
            else if (act === "branch-card")
                commitMenu.openSub(commitBranchCard)
            else if (act === "tag-card")
                commitMenu.openSub(commitTagCard)
            // `greyed=` the first level's rows out for a reason of their own — a stopped operation's, all of them —,
            // `reset_greyed=` the RESET card's the same way, on its title's card. `rebase_warning=` whether the
            // `rebase` row wears its warning, read off the row as drawn — the page's wiring from
            // `CommitMenuState.menuRebasePublished` to the menu included. `merge_why=` / `rebase_why=` / `pick_why=`
            // why the type greys those rows (`menu::Why::word`), empty where they can be pressed — how the branch
            // HEAD is on has the commit, read off the graph as drawn (`GraphModel.historyOf`).
            driver.reportAtCompletion(() => {
                const whyOf = code => {
                    for (let i = 0; i < commitMenu.count; i++) {
                        const row = commitMenu.itemAt(i)
                        if (row && row.code === code && row.offered)
                            return row.why
                    }
                    return "-"
                }
                const greyedIn = card => {
                    let greyed = 0
                    for (let i = 0; i < card.count; i++) {
                        const row = card.itemAt(i)
                        if (row && row.codeColSeat !== undefined && row.offered && !row.subMenu
                                && row.ownBlocked)
                            greyed++
                    }
                    return greyed
                }
                let rebaseWarning = false
                for (let i = 0; i < commitMenu.count; i++) {
                    const row = commitMenu.itemAt(i)
                    if (row && row.code === "rebase" && row.offered)
                        rebaseWarning = row.tag !== ""
                }
                return "commit_menu rows=" + commitMenu.offeredRows
                       + " greyed=" + greyedIn(commitMenu)
                       + " reset_rows=" + resetMenu.offeredRows
                       + " reset_greyed=" + greyedIn(resetMenu)
                       + " merge_why=" + whyOf("merge")
                       + " rebase_why=" + whyOf("rebase")
                       + " pick_why=" + whyOf("cherry-pick")
                       + " rebase_warning=" + rebaseWarning
            })
        } else if (act === "drop-commit" || act === "drop-commit-go" || act === "drop-stops"
                   || act === "drop-last-commit") {
            dropTimer.begin(act, driver.autoActOid(arg))
        } else if (act === "wip-landing-stopped") {
            // The stop's worktree landing, read in a pass that carries every other worktree's row and none of
            // this window's. The run is started into that arrangement (`xtask::verify::child`, `harness::faults`)
            // because which of the walk and the status arrives first is otherwise the scheduler's. The press needs a
            // clean tree: a replay is refused over uncommitted work.
            const clash = arg === "" ? "side/clash" : arg
            page.openRefMenu("branch", clash, clash, branchesModel.oidOfName(clash))
            stoppedLandingTimer.start()
            repoTab.rebase(clash, "")
        } else if (act === "integrate-menu") {
            acts.openIntegrateMenu(arg)
        } else if (act === "pull-go" || act === "pull-ahead") {
            // Through the row's own `triggered`, the handler a click runs (verify-ui §壊れない動詞の実装と反復).
            // `pull-go` brings the far side in (`--preset behind`); `pull-ahead` gets nothing (`--preset basic`). A
            // divergence is not this row's: the row is out before the press (`pull-blocked`).
            // The press waits for an idle tick: a pull queued behind the opening fetch would be judged on its answer.
            pullPressTimer.verb = act
            pullPressTimer.branch = ""
            pullPressTimer.start()
        } else if (act === "pull-branch-go") {
            // The same row on a branch the worktree is not on (`--preset others-behind`'s `release`): the press
            // fast-forwards that branch and nothing this worktree stands on.
            pullPressTimer.verb = act
            pullPressTimer.branch = arg
            pullPressTimer.start()
        } else if (act === "merge-branch" || act === "merge-stops" || act === "rebase-onto"
                   || act === "rebase-stops" || act === "replay-running" || act === "revert-commit"
                   || act === "revert-stops") {
            if (act === "revert-commit" || act === "revert-stops") {
                // A right-click selects the row too (GraphRowDelegate), so both steps are taken.
                // `onscreen=` is a test only over a tall history: in a tree that fits the pane it holds from the start.
                // Stack some 40 commits on `demo-repo co-authors --at <dir>`, pass it with `--repo` and aim deep
                // (`row:44`). A tree handed to the container needs `git config commit.gpgsign false` first: that
                // preset's signing key is a Windows absolute path, unreadable from `/work`, and `git revert` exits 128.
                // Throw a failed run's tree away (or `reset --hard`): a stopped revert leaves staged changes and the
                // next run fails on `your local changes would be overwritten`. On `--preset deep` the revert comes out
                // empty — a right landing with nothing new on the tip, so the picture is the one from before, and the
                // line says `op=revert follows=true` all the same.
                const oidHex = driver.autoActOid(arg)
                graphPane.jumpToRow(graphModel.rowOf(oidHex))
                page.activateRow(oidHex)
                page.openRowMenu(oidHex)
                if (act === "revert-stops")
                    opStoppedTimer.start()
                else
                    tipLandedTimer.start()
                repoTab.revert(oidHex)
            } else {
                // Raised as a right-click on that name raises it: a remote-tracking branch's menu is the `remote`
                // one, a tag's the `tag` one. Raised as a local branch's, the name finds no commit as the write ends
                // and the menu closes (`RefRowMenu.standAgain`), out of the picture.
                const local = branchesModel.oidOfName(arg)
                const remote = local === "" ? remotesModel.oidOfName(arg) : ""
                if (local !== "")
                    page.openRefMenu("branch", arg, arg, local)
                else if (remote !== "")
                    page.openRefMenu("remote", arg, arg, remote)
                else
                    page.openRefMenu("tag", arg, arg, tagsModel.oidOfName(arg))
                if (act === "merge-branch" || act === "merge-stops") {
                    if (act === "merge-stops")
                        mergeStoppedTimer.start()
                    else
                        tipLandedTimer.start()
                    repoTab.merge(arg, false, false, "")
                } else if (act === "rebase-onto" || act === "rebase-stops" || act === "replay-running") {
                    // `rebase-stops` answers in the worktree (`RepoPage.pendingWipSelect`); `replay-running`
                    // answers nowhere — its subject is the screen while git is out.
                    if (act === "rebase-stops") {
                        opStoppedTimer.start()
                    } else if (act === "replay-running") {
                        replayRunningTimer.start()
                        // What a click does next; the other two land long after the menu is gone, this one does not.
                        refMenu.close()
                    }
                    repoTab.rebase(arg, "")
                }
            }
        } else {
            return false
        }
        return true
    }
    /// The ref menu left standing on what a merge or a rebase would bring in — a branch by bare name, a tag with
    /// `:tag` after it, a remote-tracking branch with `:remote`. `pushed=` is the `rebase` row's warning as the row
    /// wears it (`tag`), which must be on the row as the card is measured; a photograph cannot tell it from one a frame
    /// late (規約 §メニュー). Both values are runs of their own: either alone passes an implementation that always
    /// answers the same. `greyed=` counts the rows that would start something of their own — `Create branch here…`,
    /// merge, rebase, `Create tag here…` — standing greyed: all four under a stopped operation, merge and rebase on a
    /// ref already in HEAD's history, none otherwise; `says=` is the rebase row's reason. Read as the card is
    /// measured, in the turn it opens, and handed to the completion as read.
    function openIntegrateMenu(arg) {
        const kind = arg.endsWith(":tag") ? "tag" : arg.endsWith(":remote") ? "remote" : "branch"
        const name = kind === "branch" ? arg : arg.substring(0, arg.lastIndexOf(":"))
        const oid = (kind === "tag" ? tagsModel : kind === "remote" ? remotesModel : branchesModel).oidOfName(name)
        page.openRefMenu(kind, name, name, oid)
        const starts = [refRowMenu.branchHereItem, refRowMenu.mergeItem, refRebaseItem, refRowMenu.tagHereItem]
        driver.act.witness("integrate", "integrate_menu ref=" + name
                                        + " offered=" + refRebaseItem.offered
                                        + " pushed=" + (refRebaseItem.tag !== "")
                                        + " greyed=" + starts.filter(item => item.offered && item.blocked).length
                                        + " says=" + refRebaseItem.blockedReason)
        driver.reportAtCompletion(() => driver.act.witnessed("integrate"))
    }

    /// The `--hard` row of the reset card. `tagged=`: on a row that can be pressed, the tag is there exactly when
    /// there is something to lose, so it holds on a clean fixture and a dirty one alike (a greyed row warns of
    /// nothing). `warning=` carries spaces, so it goes last.
    function resetRow() {
        return "reset_row tagged=" + ((hardResetItem.tag !== "") === (worktree.hardResetTakes > 0))
               + " files=" + worktree.hardResetTakes
               + " untracked=" + worktree.untrackedCount
               + " warning=" + hardResetItem.tag
    }

    /// Which commit the reset verbs take the branch back to. With nothing given, the row under HEAD's: a reset to
    /// where the branch already stands moves nothing, so its landing would never come.
    function resetTarget(arg) {
        return arg === "" ? graphModel.oidAt(graphModel.rowOf(worktree.headOid) + 1)
                          : driver.autoActOid(arg)
    }

    /// Opens the commit these verbs are about (rules-refs/app-ui.md「コミットの詳細を読む動詞は自分でその行を開く」).
    function readCommit(oidHex) {
        const row = graphModel.rowOf(oidHex)
        if (row >= 0)
            page.activateRow(oidHex, row)
    }

    // The drop row is a count of presses or a click by whether anything else holds the branch tip, read once as the
    // menu opens (`CommitMenuState.standRow`). Before that answer is in, its `false` is no answer, and which of the two
    // controls a run pressed would be the scheduler's — so the menu goes up once it is in (`WorktreeModel`'s
    // `headReachKnown`) and nothing is out that would raise the menu greyed. The presses come past the dispatch, so the
    // write barrier starts behind them: armed earlier, a write asked meanwhile would open it.
    //
    // The commit is an object name or `row:<n>` (`autoActOid`; over a dirty tree row 0 is the worktree's): a branch
    // name is not resolved, as `plan_edit` takes none. Both forms of the row: `--preset diverged` is the hold, `basic`
    // the click; for the form a tag alone decides, `git tag` on a `diverged` repository and pass it with `--repo`.
    // Over uncommitted work core goes round through the stash (デザイン規約 §未コミット変更がある状態で履歴を書き換える):
    // `--preset drop-collides` is that detour landing on a conflict as the work comes back, `drop-stops` the replay
    // itself stopping. A detour that succeeds opens no log; to picture it, pass the `--config-dir` a `state change`
    // run opened the log in (`rebase --interactive` → `stash push` → `rebase --interactive` → `stash pop --index`).
    PageStage {
        id: dropTimer
        name: "drop_row"
        property string act: ""
        property string oid: ""
        function begin(act, oid) {
            dropTimer.act = act
            dropTimer.oid = oid
            // The bare menu ends on its row; the others press it and hand on.
            dropTimer.order = act === "drop-commit" ? ["opened"] : ["opened", "pressed"]
            dropTimer.start()
        }
        function line() {
            return "drop_row " + dropCommitItem.code
                   + " " + dropCommitItem.words
                   + " oid=" + commitMenuState.menuOid.substring(0, 8)
                   + " hold=" + (dropCommitItem.holdPresses > 0)
                   + " reached=" + worktree.headReachedElsewhere
        }
        /// The row's press, held to its end or clicked. Answers whether it went in.
        function press() {
            if (dropCommitItem.holdPresses > 0)
                return driver.holdToEnd(dropCommitItem)
            // The item's own click takes the menu down before the write (`CommitRowMenu` `dropCommitItem.onHeld`);
            // fired past it, whether the menu goes before the census walk is the scheduler's. So it goes here, and
            // completion waits until it is gone (`AutoActDriver.menuGoing`).
            commitMenu.dismiss()
            driver.menuLeaving(commitMenu)
            return driver.pressWrite("drop", () => {
                page.dropCommit(commitMenuState.menuOid)
                return true
            })
        }
        onTriggered: {
            const op = dropTimer
            if (op.at("start")) {
                if (!Awaited.all("drop_row", { "reach": worktree.headReachKnown, "live": driver.menusLive() }))
                    return
                // Opened first where a replay follows, for the fold's reason. The bare menu stays where the page
                // opened: nothing after it moves the reader, and a read started here would race the picture.
                const open = () => {
                    if (op.act !== "drop-commit")
                        acts.readCommit(op.oid)
                    page.openRowMenu(op.oid)
                }
                if (op.act === "drop-commit") {
                    op.input("opened", open)
                    op.complete({ "name": "drop_row_opened", "when": () => ({}), "report": () => op.line() })
                    return
                }
                // Read as the menu opens, before the press takes it down.
                op.input("opened", open, () => op.line())
            }
            if (!op.input("pressed", () => op.press()))
                return
            op.stop()
            // "drop-stops" stops with the work still in the stash it took (`write_stopped stashes=`).
            if (op.act === "drop-stops")
                opStoppedTimer.start()
            else if (op.act === "drop-commit-go")
                writeBarrier.start()
            // Nowhere to land: the refusal's bar is the shot.
            else
                driver.barrierNotice.start()
        }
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

    // `replay-running`: the screen while git is out — the step badge, the doors held down, the ring beside the hand,
    // and the worktree's row the replay stands up (`replayRow`, the one read this asks for). The preset's hook holds
    // the replay after its first step until the app is on its way out (`demo::deep::replay`), so the screen stands for
    // the completion and the picture alike, and the page settles under it. The count ticks on the page's own clock
    // (`Metrics.opProgressMs`), so a build whose tick never reaches the badge waits out the watchdog. No `order`: a
    // replay gone before its completion — a preset that does not hold it — ends the run on saying so, rather than
    // wait out the watchdog.
    PageStage {
        id: replayRunningTimer
        name: "replay_running"
        /// The screen as the replay stands.
        function line() {
            // That a range is being counted at all, not which step: the step is whatever git had reached.
            const counted = worktree.opStep > 0 && worktree.opStep <= worktree.opSteps
                            && worktree.opSteps > 1
            return "replay_running op=" + worktree.opText + " counted=" + counted
                   + " ring=" + page.Window.window.waitRingShown
                   + " held=" + page.replayRunning
                   + " step=" + worktree.opStep + " steps=" + worktree.opSteps
        }
        onTriggered: {
            const op = replayRunningTimer
            // Queued is not out: git writes nothing to count until it is actually replaying.
            const counting = repoTab.replaying && worktree.opSteps !== 0 && worktree.opStep !== 0
            if (op.at("start")) {
                if (!Awaited.all("replay_running_counting", { "counting": counting }))
                    return
                op.advance("counting")
            }
            if (!repoTab.replaying) {
                op.complete({ "name": "replay_running_missed", "when": () => ({ "ended": !repoTab.replaying }),
                              "report": () => "replay_running_missed the replay ended before its completion" })
                return
            }
            if (op.at("hand")) {
                op.complete({ "name": "replay_running_held",
                              "when": () => Object.assign({ "out": repoTab.replaying }, driver.replayRow()),
                              "report": () => op.line() })
                return
            }
            if (op.at("counting") && !op.input("row_asked", () => driver.askReplayRow()))
                return
            const row = driver.replayRow()
            if (!Awaited.all("replay_running_row", { "counting": counting, "status": row.status, "row": row.row,
                                                     "details": row.details, "rows": row.rows }))
                return
            // Hover cannot be injected (offscreen's hand sits at the window's corner), so the run places the hand the
            // ring reads (`Main.holdWaitHand`): over the rewritten pane, clear of row text a ring would hide.
            op.input("hand", () => page.Window.window.holdWaitHand(
                         graphPane.mapToItem(null, Qt.point(graphPane.width / 6, graphPane.height / 3))))
        }
    }
    // Both moments of the stop's landing in one line, since neither means anything alone: `owed=` / `early=` are the
    // page after a pass that beat the status was offered the landing and turned it down; `wip=` is the pass carrying
    // ours landing on this window's tree. Every worktree's row is uncommitted work, so taking "uncommitted on top" for
    // ours lands the press on another worktree's. No `order`: a run not started with the hold up (both harness calls
    // answer whether it was) ends on whichever call said so. On `--preset carried-clashing`: `clashing` stands on
    // `side/clash`, where the replay stops, so the pass leads with its row (`otherTop`); under another preset the run
    // waits silently to the watchdog. `op=REBASING` is the stopped operation still standing.
    PageStage {
        id: stoppedLandingTimer
        name: "wip_stop_landing"
        // Witnessed by the presses: `held` / `heldThrough`, whether the hold was up, as each harness call answered;
        // `owedAt`, `finishCount` when the pass was asked for — the landing is only offered passes that finish after
        // it was armed (`RepoPage.onStatsChanged` → `tryPendingWipSelect`), so an earlier reading answers nothing;
        // `owed` / `early` / `earlyWorktree`, the page as that pass left it.
        onTriggered: {
            const op = stoppedLandingTimer
            if (op.at("start")) {
                // First the stop: answered, an operation standing with its status in, the landing armed.
                if (!Awaited.all("wip_stop_landing_stopped", { "idle": repoTab.busyCount === 0,
                                                               "op": worktree.opText !== "",
                                                               "row": worktree.wipRowStands,
                                                               "walked": !graphModel.loading,
                                                               "landing": page.pageLanding }))
                    return
                // Ask for the pass: under the hold nothing else brings one (our row appearing normally does, and a
                // stopped replay moves no branch). It lands with every other worktree's row and none of ours — the
                // pass the landing has to turn down.
                const asked = op.input("asked", () => {
                    op.witness("held", graphModel.walkAgainWhileHeld())
                    op.witness("owedAt", graphModel.finishCount)
                })
                if (asked && !op.witnessed("held"))
                    op.complete({ "name": "wip_stop_landing_unheld", "when": () => ({}),
                                  "report": () => "wip_stop_landing held=false" })
                return
            }
            if (op.at("asked")) {
                // Then that pass, led by a neighbour worktree's row (`GraphModel.keyAt`); a pass without one on top
                // cannot catch the misreading, so it is read past.
                const top = graphModel.keyAt(0)
                if (!Awaited.all("wip_stop_landing_pass", { "walked": !graphModel.loading,
                                                            "after": graphModel.finishCount > op.witnessed("owedAt"),
                                                            "carried": !graphModel.wipRow && top !== undefined
                                                                       && top.kind === "worktree" }))
                    return
                const through = op.input("let_through", () => {
                    op.witness("owed", page.pageLanding)
                    op.witness("early", page.wipShown)
                    op.witness("earlyWorktree", page.carriedPath !== "")
                    op.witness("heldThrough", graphModel.letTheWorktreeRowThrough())
                })
                if (through && !op.witnessed("heldThrough"))
                    op.complete({ "name": "wip_stop_landing_unheld", "when": () => ({}),
                                  "report": () => "wip_stop_landing held=false" })
                return
            }
            op.complete({
                "name": "wip_stop_landing_landed",
                "when": () => ({ "row": graphModel.wipRow, "page": PageSettled.settled(page) }),
                "report": () => "wip_stop_landing held=true otherTop=true owed=" + op.witnessed("owed")
                                + " early=" + op.witnessed("early")
                                + " earlyWorktree=" + op.witnessed("earlyWorktree")
                                + " wip=" + page.wipShown
                                + " worktree=" + (page.carriedPath !== "")
                                + " op=" + worktree.opText
                                // This landing moves the highlight without activating a row (`tryPendingWipSelect`).
                                + " lit=" + graphPane.view.currentIndex })
        }
    }

    /// The press behind `pull-go` / `pull-ahead` / `pull-branch-go`. A pull answers at the tip
    /// (`RepoTab::settle_write`), so `pull-go` finishes on `tipLandedTimer`; the other two on what they read back.
    PageStage {
        id: pullPressTimer
        name: "pull_press"
        order: ["opened", "pressed"]
        property string verb: "pull-go"
        /// The row's branch: the worktree's own where empty.
        property string branch: ""
        onTriggered: {
            const op = pullPressTimer
            const branch = op.branch === "" ? worktree.branch : op.branch
            if (op.at("start")) {
                if (!Awaited.all("pull_press_live", { "live": driver.menusLive() }))
                    return
                // Raised each beat until it is up.
                if (!op.input("opened", () => {
                    page.openRefMenu("branch", branch, branch, branchesModel.oidOfName(branch))
                    return refMenu.opened
                }))
                    return
            }
            if (!Awaited.all("pull_press_ready", { "live": driver.menusLive(),
                                                   "opened": refMenu.opened,
                                                   "offered": refPullItem.offered }))
                return
            op.input("pressed", () => {
                // Read back as `moved=` / `head=` (`headBefore`): a picture cannot say whether a graph was redrawn or
                // never touched.
                op.witness("headBefore", worktree.headOid)
                if (op.verb === "pull-go")
                    tipLandedTimer.start()
                driver.pressWrite(op.verb, () => {
                    refPullItem.triggered()
                    return true
                })
                // A hand's press takes the card down; this one must be told, and completion waits out its exit
                // (`menuGoing` — the census walks what is visible).
                driver.menuLeaving(refMenu)
                refMenu.close()
            })
            op.stop()
            if (op.verb === "pull-ahead")
                pullAheadTimer.start()
            if (op.verb === "pull-branch-go")
                pullBranchTimer.start()
        }
    }
    /// `pull-branch-go`: the branch level with the commit its upstream stands on, read off one listing — before the
    /// press the two differ, and nothing but the fast-forward makes them meet — with the write answered first, so a
    /// refusal reads as one. The picture: the branch's chip moved onto the new tip, the selection where it was.
    PageStage {
        id: pullBranchTimer
        name: "pull_branch"
        /// Whether the branch stands level with its upstream. A name the listing lost has no tip and no reading, which
        /// must not read as level.
        function level() {
            const tip = branchesModel.oidOfName(pullPressTimer.branch)
            const read = branchesModel.readingOf(pullPressTimer.branch)
            return tip !== "" && read !== undefined && tip === read.upstreamOid
        }
        onTriggered: pullBranchTimer.complete({
            "name": "pull_branch_ready",
            "when": () => ({ "ready": !(repoTab.busyCount !== 0 || repoTab.writeSeq === driver.writeSeqBefore),
                             "level": pullBranchTimer.level() || repoTab.writeRefused }),
            "report": () => "pull_branch refused=" + repoTab.writeRefused
                            + " level=" + pullBranchTimer.level()
                            + " behind=" + branchesModel.countsOf(pullPressTimer.branch).behind
                            + " head=" + (worktree.headOid !== pullPressTimer.witnessed("headBefore")) })
    }
    /// `pull-ahead`: git brings nothing (`Already up to date.`) and nothing on screen changes, so the command panel is
    /// opened — its row is the only sign the press went anywhere.
    PageStage {
        id: pullAheadTimer
        name: "pull_ahead"
        order: ["logged"]
        /// The write answered and nothing out.
        function ready() {
            return !(repoTab.busyCount !== 0 || repoTab.writeSeq === driver.writeSeqBefore)
        }
        onTriggered: {
            const op = pullAheadTimer
            if (op.at("start")) {
                if (!Awaited.all("pull_ahead_ready", { "ready": op.ready(), "page": PageSettled.settled(page) }))
                    return
                op.input("logged", () => {
                    if (!page.commandsShown)
                        page.toggleCommands()
                })
                return
            }
            op.complete({
                "name": "pull_ahead_logged",
                "when": () => ({ "ready": op.ready(), "page": PageSettled.settled(page), "log": page.commandsShown,
                                 "idle": !page.pageCommands.running }),
                "report": () => "pull_ahead refused=" + repoTab.writeRefused
                                + " log=" + page.commandsShown
                                + " moved=" + (worktree.headOid !== pullPressTimer.witnessed("headBefore")) })
        }
    }
    // Where `merge-branch` / `cherry-pick` / `revert-commit` / `pull-go` leave the reader: the selection on the new
    // tip, its row on screen. This sampler alone completes them (`AutoActCompletion.defersCompletion`): the write
    // barrier, first right after the answer, would end the run on a picture of the write's edge with no line.
    PageStage {
        id: tipLandedTimer
        name: "tip_landed"
        /// The op name this run's own write answered by, latched by the `Connections` below: a fetch's answer moves
        /// the counter too. Empty until then, and that is the arm: with the selection already at the tip (a merge from
        /// a ref row, a revert of HEAD) every other reading below holds before git has done anything.
        property string answeredOp: ""
        /// `pendingHeadSelect`: right after the answer the refs are still old, so `selected === headOid` holds
        /// vacuously until it resolves. `cardSettled`: until its round trip returns, the right pane still shows the
        /// commit selected before the press — for a merge from a ref row, the old tip. `settling`: the refs publish
        /// ahead of the status, the rebuilt graph and the sidebar, and a fast-forward lands on a row the graph
        /// already has (the upstream's), so every other gate here opens while the WIP row still leashes the old tip
        /// and the counts still say behind — a merge that makes a commit only looks whole because its row appears
        /// after the graph is rebuilt.
        function ready() {
            const row = graphModel.rowOf(page.selectedOid)
            return {
                "answered": tipLandedTimer.answeredOp !== "",
                "landed": !page.pendingHeadSelect,
                "idle": repoTab.busyCount === 0 && !repoTab.settling,
                "row": row >= 0 && graphPane.rowOnScreen(row),
                "head": page.selectedOid === worktree.headOid,
                "card": driver.cardSettled }
        }
        onTriggered: tipLandedTimer.complete({
            "name": "tip_landed_ready",
            "when": () => tipLandedTimer.ready(),
            "report": () => {
                const landed = graphModel.rowOf(page.selectedOid)
                return "tip_landed follows="
                       + (page.selectedOid !== "" && page.selectedOid === worktree.headOid)
                       + " onscreen=" + (landed >= 0 && graphPane.rowOnScreen(landed))
                       // Right after the pair above: `must_say` reads the three as one string.
                       + " op=" + tipLandedTimer.answeredOp
                       + " head=" + worktree.headOid.substring(0, 8)
                       + " selected=" + page.selectedOid.substring(0, 8)
                       + " row=" + landed
            } })
    }
    /// Latches the answers `tipLandedTimer` and `resetLandedTimer` wait on, on the notify and out of every answer it
    /// carried: one drain notifies once for the whole queue (`RepoTab::write_answers`), and a later answer (a fetch,
    /// most often) rewrites the group (rules-refs/app-ui.md「一瞬だけ立つ状態は signal で観測して latch する」). The
    /// floor is `writeSeqBefore`, not a rise of `busyCount`: a write that begins and ends between two looks shows
    /// none. `writeAnswerAtTip` is the bridge's "landed at the tip, did not stop" (`RepoTab::settle_write`).
    Connections {
        target: driver.repoTab
        function onWriteSeqChanged() {
            const tab = driver.repoTab
            if (resetLandedTimer.running && resetLandedTimer.armed === 0) {
                for (let i = 0; i < tab.writeAnswerCount(); i++) {
                    if (tab.writeAnswerSeq(i) > driver.writeSeqBefore && tab.writeAnswerOp(i) === "reset") {
                        resetLandedTimer.armed = tab.writeAnswerHeadSeq(i)
                        break
                    }
                }
            }
            if (!tipLandedTimer.running || tipLandedTimer.answeredOp !== "")
                return
            for (let i = 0; i < tab.writeAnswerCount(); i++) {
                if (tab.writeAnswerSeq(i) <= driver.writeSeqBefore || !tab.writeAnswerAtTip(i))
                    continue
                tipLandedTimer.answeredOp = tab.writeAnswerOp(i)
                return
            }
        }
    }
    // Where a reset leaves the reader. No commit is written, so the claim is the name arriving on the commit asked
    // for, waited for by identity: the write answers before its refs are published (`session::write::run_write`), so
    // the write barrier would photograph the branch where it stood. `files=` tells the modes apart: `--soft` /
    // `--mixed` put the commits' changes back, `--hard` writes over them.
    PageStage {
        id: resetLandedTimer
        name: "reset_landed"
        /// What this verb asked for, not read back from git — that git did it is what is being checked.
        property string target: ""
        property string mode: ""
        /// The number the reset's answer named for the first report of HEAD after it (`writeAnswerHeadSeq`),
        /// latched on the notify; 0 until the answer lands.
        property int armed: 0
        function begin(oidHex, flag) {
            resetLandedTimer.target = oidHex
            resetLandedTimer.mode = flag
            resetLandedTimer.start()
        }
        // The write's own status, by the number its answer named (`WorktreeModel.statusSeq`): the refs read moves HEAD
        // ahead of the status that follows (`session::write::run_write`), and `--hard` is judged on the tree. A status
        // counted before the write cannot reach that number. No `moved=`: the wait is that claim, and a field read off
        // the same condition could never be false. Beside it, what the dispatch handed (`reset-hard`'s row).
        onTriggered: resetLandedTimer.complete({
            "name": "reset_landed_ready",
            "when": () => ({
                "ready": !(repoTab.busyCount !== 0 || resetLandedTimer.armed === 0
                    || worktree.headOid !== resetLandedTimer.target || worktree.statusSeq < resetLandedTimer.armed),
                "page": PageSettled.settled(page),
                "row": graphModel.rowOf(resetLandedTimer.target) >= 0,
                "card": driver.cardSettled }),
            "report": () => ["reset_landed mode=" + resetLandedTimer.mode
                             + " files=" + worktree.hardResetTakes
                             + " untracked=" + worktree.untrackedCount
                             + " head=" + worktree.headOid.substring(0, 8)
                             + " row=" + graphModel.rowOf(resetLandedTimer.target)
                             + " rows=" + graphModel.rowTotal].concat(driver.verbReport()) })
    }
    // Where a merge that stopped on conflicts left the reader: the worktree, its conflicted rows on screen, and
    // nothing calling it a failure (デザイン規約 §進行中の操作から出る) — no commit added, no error band, the command
    // log not raised; `error=` / `log=` are the claims no picture answers, `op=` / `files=` ride along. Needs
    // `--preset clashing`: the other conflict presets are built already stopped, so the press's answer never shows.
    PageStage {
        id: mergeStoppedTimer
        name: "merge_stopped"
        onTriggered: mergeStoppedTimer.complete({
            "name": "merge_stopped_ready",
            "when": () => ({
                "idle": repoTab.busyCount === 0,
                "wip": page.wipShown,
                "conflicts": worktree.conflictCount > 0 }),
            "report": () => "merge_stopped wip=" + page.wipShown
                + " conflicts=" + (worktree.conflictCount > 0)
                + " error=" + (repoTab.lastError !== "")
                + " log=" + page.commandsOpen
                // The box holds what the merge will record; the button under it stays the only door (`cont=false`).
                + " msg=" + (worktree.opSubject !== "" && wipPane.subjectText === worktree.opSubject)
                + " cont=" + wipPane.offersOpExit("--continue")
                + " op=" + worktree.opText
                + " files=" + worktree.conflictCount })
    }
    // `mergeStoppedTimer`'s twin for the operations that step (cherry-pick, revert, rebase, a stopped drop): the same
    // checks, plus the `--continue` row the merge does not have — for these it is a step onward
    // (規約 §進行中の操作から出る).
    // Each needs a preset not stopped yet: `cherry-pick-stops feature/clash --preset clashing`,
    // `revert-stops row:1 --preset revert-clashes`, `rebase-stops main --preset rebase-clashes`,
    // `drop-stops row:2 --preset drop-stops`. One built already stopped (`cherry-pick-conflict`, `rebase-conflict`)
    // cannot show what the press answers. A failed run's tree is thrown away: the stopped operation left in it fails
    // the next run for another reason.
    PageStage {
        id: opStoppedTimer
        name: "op_stopped"
        // The whole write barrier: the stash and worktree listings are reads of their own, landing apart from the
        // status that says the stop, and only the write's settle says both are in (`session::write::settle_after`).
        onTriggered: opStoppedTimer.complete({
            "name": "op_stopped_ready",
            "when": () => ({
                "written": driver.wroteAndSettled(),
                "wip": page.wipShown,
                "conflicts": worktree.conflictCount > 0 }),
            "report": () => "write_stopped wip=" + page.wipShown
                + " conflicts=" + (worktree.conflictCount > 0)
                + " error=" + (repoTab.lastError !== "")
                + " log=" + page.commandsOpen
                + " cont=" + wipPane.offersOpExit("--continue")
                // A replay stops on no branch, and the main worktree's WORKTREES row is named by its folder
                // (デザイン規約 §左メニューの所作); a pick or a revert stops on the branch.
                + " home=" + driver.navProbe.homeWorktreeName()
                // Where carried work went: git's words are not raised over the stop, so only the count and the
                // stash row say it (規約 §未コミット変更がある状態で履歴を書き換える).
                + " stashes=" + stashesModel.total
                + " op=" + worktree.opText
                + " files=" + worktree.conflictCount })
    }
    // The message has to arrive before it can be typed over; the boxes are read-only until then (`cardSettled`). The
    // inputs of each form go in in one beat.
    PageStage {
        id: rewordTimer
        name: "reword"
        onTriggered: {
            const op = rewordTimer
            if (!Awaited.all("reword_ready", { "ready": driver.cardSettled, "page": PageSettled.settled(page) }))
                return
            // "edit-message-focus" types nothing: the caret is photographed over the commit's own body, so HEAD needs
            // one (`--preset co-authors`); its resting side is `co-authors 0` on the same preset, read as a pair.
            // `color=` is what is read (`textPrimary` against the resting `textSecondary`). Focus, unlike hover, can
            // be injected: `forceActiveFocus()` takes offscreen.
            if (Harness.autoAct === "edit-message-focus") {
                op.input("focused", () => {
                    detailsPane.focusDescription()
                })
                op.complete({ "name": "reword_focused", "when": () => ({}),
                              "report": () => "message_focus pane=details focused=" + detailsPane.descriptionFocused
                                              + " color=" + detailsPane.descriptionColor })
                return
            }
            // "edit-message-away" puts the caret in the same way, then presses on the pane's band through the window's
            // own watcher: the save row that stood for the caret comes down with it (デザイン規約 §コミットメッセージの
            // 2 つの枠). `stood=` says the caret was in first — whether the save row stood before the press away,
            // witnessed there; `page=` that the page itself holds the keyboard after (left in a list or a scroll, it
            // would eat the arrows). The press enters `FocusRelease.pressedAt` (`Main.caretHand`), the function a real
            // press passes through; Qt's delivery order — the press reaching the watcher before the field — is not
            // reproduced here, `tst_pagerelease` / `tst_fieldrelease` hold it with a real pointer.
            if (Harness.autoAct === "edit-message-away") {
                op.input("focused", () => {
                    detailsPane.focusDescription()
                })
                op.input("away", () => {
                    op.witness("stood", detailsPane.saveRowShown)
                    page.Window.window.caretHand.pressedAt(
                        detailsPane.mapToItem(null, Qt.point(detailsPane.width / 2, 2)))
                })
                op.complete({ "name": "reword_away", "when": () => ({}),
                              "report": () => "message_away stood=" + op.witnessed("stood")
                                              + " row=" + detailsPane.saveRowShown
                                              + " caret=" + detailsPane.descriptionFocused
                                              + " page=" + (page.Window.window.activeFocusItem === page) })
                return
            }
            op.input("typed", () => {
                detailsPane.setMessageText(Harness.autoActArg, "")
            })
            // "edit-message-refused" waits for the save to turn the amend down (`--preset undone`) and reads its tip.
            if (Harness.autoAct === "edit-message-refused") {
                op.stop()
                saveRefusedTimer.start()
                return
            }
            if (Harness.autoAct === "reword") {
                if (!op.input("saved", () => driver.pressWrite("reword", () => {
                    detailsPane.submitMessage()
                    return true
                })))
                    return
                op.stop()
                writeBarrier.start()
                return
            }
            // "edit-message-leave" walks away from the unsaved text: nothing asks, and the shot is the next commit's
            // own message. "edit-message" stops here, with the save row on screen.
            if (Harness.autoAct === "edit-message-leave") {
                op.input("left", () => {
                    const below = graphModel.rowOf(page.selectedOid) + 1
                    page.activateRow(graphModel.oidAt(below), below)
                })
            }
            op.complete({ "name": "reword_typed", "when": () => ({}), "report": () => "" })
        }
    }
    // The save of HEAD's message over a stage that takes back all HEAD changed: git's answer about the amend is what
    // greys it, and the run waits on the button's tip alone — pointed at once the save row stands, the tip comes up
    // only on a button that refuses, with the words the reader gets.
    PageStage {
        id: saveRefusedTimer
        name: "save_refused"
        order: ["pointed"]
        onTriggered: {
            const op = saveRefusedTimer
            if (op.at("start")) {
                if (!Awaited.all("save_refused_ready", { "ready": detailsPane.saveRowShown }))
                    return
                op.input("pointed", () => {
                    detailsPane.savePointedAt = true
                })
            }
            op.complete({
                "name": "save_refused_tip",
                "when": () => ({ "ready": detailsPane.saveRowShown, "tip": detailsPane.saveTip.shown }),
                "report": () => "save_refused enabled=" + detailsPane.saveEnabled
                                + " tip=" + detailsPane.saveTip.shown
                                + " why=" + detailsPane.saveTip.words })
        }
    }
    // `amend-again`: away once git has said the amend empties, back once the amend is out of view. `kept=` is that
    // answer still standing as the run comes back — the state the return is about; `empties=` is git's answer again
    // for the amend back in view.
    PageStage {
        id: amendAgainTimer
        name: "amend_again"
        order: ["away", "back"]
        onTriggered: {
            const op = amendAgainTimer
            if (op.at("start")) {
                if (!Awaited.all("amend_again_empties", { "card": driver.cardSettled, "inView": page.amendInView,
                                                          "empties": repoTab.amendEmpties }))
                    return
                op.input("away", () => {
                    const below = graphModel.rowOf(page.selectedOid) + 1
                    page.activateRow(graphModel.oidAt(below), below)
                })
            }
            if (op.at("away")) {
                if (!Awaited.all("amend_again_out", { "card": driver.cardSettled, "out": !page.amendInView }))
                    return
                op.input("back", () => {
                    op.witness("kept", repoTab.amendEmpties)
                    page.jumpToRef(worktree.headOid)
                })
            }
            op.complete({
                "name": "amend_again_back",
                "when": () => ({ "card": driver.cardSettled, "inView": page.amendInView,
                                 "empties": repoTab.amendEmpties }),
                "report": () => "amend_again kept=" + op.witnessed("kept") + " in_view=" + page.amendInView
                                + " empties=" + repoTab.amendEmpties })
        }
    }
}
