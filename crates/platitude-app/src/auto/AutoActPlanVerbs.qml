pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui

/// The interactive-rebase plan: opening one over a row, dressing its rows with verbs, running it, the stop a run
/// asks for, and what the right pane's boxes do while a plan owns them or just after one lets go.
AutoActPart {
    id: acts

    readonly property var planPane: driver.planPane

    /// The plan's run, pressed: whether it went in. `run_plan` turns a run away without a word (a locked or clean
    /// plan, no tip to pin, the gate), and a run it takes closes the plan.
    function runPlan() {
        const plan = page.rebasePlan
        const open = plan.active
        plan.runPlan()
        return open && !plan.active
    }

    function run(act, arg) {
        if (act === "rebase-plan" || act === "rebase-plan-run" || act === "rebase-edit-stop"
            || act === "rebase-edit-stop-out" || act === "plan-reword-verb"
            || act === "plan-reword-out" || act === "plan-reword-ask" || act === "plan-loading"
            || act === "plan-details-held" || act === "plan-fold-carry"
            || act === "plan-escape" || act === "plan-escape-held" || act === "plan-menu"
            || act === "plan-standing") {
            // The menu entry and its handler, then the menu dismissed as the click does. Each verb opens the smallest
            // plan it needs: the box verbs only the newest commit (the plan selects it), the carry three rows — the
            // fold, the oldest to carry it over, and one above. `plan-menu`'s argument names a step, not the commit
            // the plan opens from.
            const back = act === "rebase-plan" || act === "plan-escape"
                         || act === "plan-escape-held" || act === "plan-menu" ? 3
                       : act === "rebase-plan-run" || act === "plan-fold-carry" ? 2
                       // HEAD's own row: the row under it in `--preset clashing` is the other branch's.
                       : act === "plan-standing" ? 0
                       : 1
            const fromOid = arg !== "" && act !== "plan-menu" && act !== "rebase-plan-run" ? driver.autoActOid(arg)
                          : graphModel.oidAt(graphModel.rowOf(worktree.headOid) + back)
            page.openRowMenu(fromOid)
            page.startRebasePlan(fromOid)
            commitMenu.close()
            if (act === "plan-loading") {
                planLoadingTimer.start()
            } else {
                // What the open does once the plan stands: the overview, the reword walks, the carry and Escape dress
                // it; the runs run it; the details walk hands on with nothing done.
                planOpenTimer.act = act
                planOpenTimer.order = act === "rebase-plan" || act.startsWith("plan-reword") ? ["dressed"]
                                    : act === "plan-fold-carry" ? ["carried"]
                                    : act === "plan-standing" ? ["merged"]
                                    : act === "plan-escape" || act === "plan-escape-held" ? ["escaped"]
                                    : act === "plan-menu" ? ["raised"]
                                    : act === "plan-details-held" ? []
                                    : ["ran"]
                planOpenTimer.start()
            }
        } else if (act === "plan-off-branch") {
            // A commit off the history of HEAD's branch: the menu greys the row that opens a plan on it
            // (`menu::Why::OffBranch`, said as `row=`), and the plan asked for past the row — as `rebase-plan` asks it
            // — is turned down by the preview all the same (`PlanRefusal`), the guard behind the grey: no plan comes
            // back, so the notice barrier finishes the run.
            //
            // One run covers the three refusal shapes: they share this road and differ only in the heading, which
            // `tst_reportdress.qml` reads; the shapes are pinned by `integrate_integration/plan.rs` and
            // `rebase_plan::tests::drain`. The row has to be named (`row:0`): the commit no branch of `one-commit`
            // sees is not under the tip, and opened from the tip the plan simply opens. No `--allow-write-failure`:
            // the preview refuses, and nothing enters the write's road. The `rewrite-merge` / `shallow` presets stay
            // for shooting the other two shapes by hand.
            const refusedOid = arg !== "" ? driver.autoActOid(arg)
                             : graphModel.oidAt(graphModel.rowOf(worktree.headOid) + 1)
            page.openRowMenu(refusedOid)
            page.startRebasePlan(refusedOid)
            commitMenu.close()
            // `plan=`: a window that opened a plan and put it away frames like one that never opened it. `row=` is
            // read at the completion: the row keeps what the menu's stand on this commit drew, and a menu down stands
            // nowhere again (`MenuLines.again`).
            driver.noticeSaysPlan()
            driver.reportAtCompletion(() => "plan_off_branch row=" + commitRowMenu.rebaseInteractiveItem.why
                                             + " " + driver.noticeLine(true))
            noticeBarrier.start()
        } else if (act === "plan-reword-face") {
            // A plan opened from the row the argument names, that row its oldest (`planFaceTimer`).
            planFaceTimer.from = driver.autoActOid(arg)
            planFaceTimer.start()
        } else if (act === "plan-amend-kept") {
            // A half-written amend, then a plan opened from HEAD's own row (`planAmendTimer`). `--preset plan`.
            const tip = worktree.headOid
            page.jumpToRef(tip)
            planAmendTimer.tip = tip
            planAmendTimer.start()
        } else {
            return false
        }
        return true
    }
    // ---- the face the press puts up before any of that -----------------
    // The waiting face, held from the edge that raised it (`RepoPage.planLoadHeld`): rows can land while the grab is
    // out (verify-ui implement.md「中間状態は実 edge を latch する」). The edge is caught on the model's own signal — a
    // small range answers before the next tick, so a sampler would miss it.
    Connections {
        target: Harness.autoAct === "plan-loading" ? page.rebasePlan : null
        function onChanged() {
            const plan = page.rebasePlan
            if (page.planLoadHeld || !plan.loading || plan.active)
                return
            planLoadingTimer.sawRows = plan.stepCount
            planLoadingTimer.sawOnto = plan.ontoRef !== "" || plan.ontoOid !== ""
            page.planLoadHeld = true
        }
    }
    // Completed off the page's own answer. The line carries what an empty pane cannot: whether a read is out, was
    // refused, or was never asked. The picture: the band with the one word `Rebasing` and `Discard`, the busy ring
    // in the middle of the rows' area, no onto row. The face is latched whole, so the run bar and the freeze are not
    // in it.
    PageStage {
        id: planLoadingTimer
        name: "plan_loading"
        /// What the edge saw: read later they would be the plan's, as the model keeps filling while the face is held.
        property int sawRows: -1
        property bool sawOnto: false
        onTriggered: planLoadingTimer.complete({
            "name": "plan_loading_ready",
            "when": () => ({ "held": page.planLoadHeld, "shown": page.planShown, "inactive": !page.planActive }),
            "report": () => "plan_loading held=true shown=true standing=" + page.planActive
                            + " rows=" + planLoadingTimer.sawRows
                            + " onto=" + planLoadingTimer.sawOnto })
    }
    // The open: rows arrive through the feed, so the verbs wait for the plan to stand; the overview also waits for the
    // publish answer, half of what its picture claims. The carried row's verb half way through the trip
    // (`plan-fold-carry`) and whether Escape was taken (`plan-escape`) are the press's witnesses (`underHand`, `took`).
    PageStage {
        id: planOpenTimer
        name: "plan_open"
        property string act: ""
        onTriggered: {
            const op = planOpenTimer
            const plan = page.rebasePlan
            if (!Awaited.all("plan_open_ready", { "active": plan.active, "loaded": !plan.loading,
                                                  "steps": plan.stepCount > 0,
                                                  "pushed": op.act !== "rebase-plan" || page.planPushed !== 0 }))
                return
            if (op.act === "rebase-plan") {
                // One of each look: a fold and a drop. `selected=` is the model's own (`RebasePlanModel::take`): the
                // row highlight reads `page.selectedOid`, which `activateRow` below sets, so a model that opened with
                // nothing selected photographs the same. The picture holds the whole plan mode at once: the sidebar
                // frozen, push / stash dimmed, the run button at the right pane's foot and the amber `already pushed`.
                op.input("dressed", () => {
                    plan.setAction(1, "squash")
                    plan.setAction(2, "drop")
                    page.activateRow(worktree.headOid)
                })
                op.complete({ "when": () => ({}), "report": () => {
                    const dressed = page.rebasePlan
                    return "rebase_plan rows=" + dressed.stepCount + " dirty=" + dressed.dirty
                           + " drops=" + dressed.dropCount + " onto=" + (dressed.ontoRef !== "")
                           + " pushed=" + page.planPushed + " selected=" + dressed.selectedRow
                } })
            } else if (op.act === "rebase-plan-run") {
                // The barrier is the old head's row going and the new one standing, not the dropped row — origin
                // still reaches it, so its old column stays on the graph (規約 §履歴を合流させる). The landing waits
                // only once the run went in: one turned away is pressed again on the next beat.
                //
                // A row of the plan is being read as it runs, through the two halves a click on it moves
                // (`RebasePlanPane`): origin's own newest, whose old row stays drawn — or, under `drawn`, the tip,
                // whose old row goes and leaves another commit standing at its number. Every form but the plain one
                // lays the tip one lower, so the branch ends on the other of the two.
                const ran = op.input("ran", () => {
                    plan.setAction(plan.stepCount - 1, "drop")
                    if (planRanTimer.form !== "" && plan.rowOf(worktree.headOid) === 0)
                        plan.moveStep(0, 1)
                    plan.selectRow(planRanTimer.owedFirst ? 0 : 1)
                    page.activateRow(plan.selectedOid)
                    op.witness("headBefore", worktree.headOid)
                    op.witness("read", page.selectedOid)
                    // The plan's door tells the tab the write's id a drain later (`TabMsg::Pressed`), where the watch
                    // takes it as the run's.
                    return driver.pressWrite(op.act, () => acts.runPlan())
                })
                if (!ran)
                    return
                planRanTimer.begin(op.witnessed("headBefore"), op.witnessed("read"))
                op.stop()
            } else if (op.act === "plan-standing") {
                // An operation started outside while the plan stands, as a terminal starts one: a merge that stops on
                // its conflict (`--preset clashing`'s `feature/clash`). The plan is put away and the bar says so
                // (`RepoPage`'s `onStandingOp`); `plan=false` is the put-away half.
                op.input("merged", () => {
                    Harness.runGit(repoTab.repoPath, ["merge", "--no-edit", "feature/clash"].join("\n"))
                })
                op.stop()
                driver.noticeSaysPlan()
                noticeBarrier.start()
            } else if (op.act === "plan-details-held") {
                // The walk starts from the screen a reader gets: the opened row selected and the right pane on it
                // (`RepoPage.onPlanActiveChanged`), no verb dressed.
                op.stop()
                planHeldTimer.start()
            } else if (op.act === "plan-escape" || op.act === "plan-escape-held") {
                // Escape against `Discard`'s two states (`RebasePlanPane`, `discards`): with nothing
                // composed it is the press; with a verb set it would need a hold, so `held=true` (the plan still
                // standing) is the claim. Entered at `escapePressed`, the one line `Keys.onEscapePressed` calls.
                op.input("escaped", () => {
                    if (op.act === "plan-escape-held")
                        plan.setAction(1, "squash")
                    op.witness("took", page.escapePressed())
                })
                op.complete({ "when": () => ({}),
                              "report": () => "plan_escape discards=" + page.planDiscards
                                              + " took=" + op.witnessed("took")
                                              + " held=" + page.planShown
                                              + " dirty=" + page.rebasePlan.dirty })
            } else if (op.act === "plan-menu") {
                // The verb menu on the step the argument names — `<n>` from the newest, `last` the oldest —, raised
                // through the pane's own door, the one a right-click on the row takes. `:dropped` sets every step
                // below it to `drop` first, which leaves a fold nowhere to land. `why=` is core's word for the fold
                // rows' grey (`menu::Why::word`), which the picture tells from a live row by shade alone.
                op.input("raised", () => {
                    const parts = Harness.autoActArg.split(":")
                    const row = parts[0] === "last" ? plan.stepCount - 1 : Number(parts[0])
                    if (parts[1] === "dropped")
                        for (let below = row + 1; below < plan.stepCount; below++)
                            plan.setAction(below, "drop")
                    planPane.verbMenu.openFor(row)
                })
                op.complete({ "when": () => ({ "open": planPane.verbMenu.opened }), "report": () => {
                    const menu = planPane.verbMenu
                    return "plan_menu row=" + menu.forRow + " rows=" + menu.offeredRows
                           + " greyed=" + (menu.offeredRows - menu.liveRows)
                           + " fold=" + menu.lines.has("step-squash")
                           + " why=" + menu.lines.why("step-squash")
                } })
            } else if (op.act === "plan-fold-carry") {
                // A fold carried down over the oldest place (where no fold can stand) and back, through the functions
                // the row's `MouseArea` calls (`RebasePlanRow`), so the fold rule's two brackets are under test. Moves
                // answer inside the call, so the trip is one turn — a demotion on the way would escape a sampler too.
                // The carried row is selected first so `selectedAction` is its verb throughout (the reorder remaps
                // the selection); a chip redrawn as `pick` photographs like a row that was never a fold.
                op.input("carried", () => {
                    const carried = plan.stepCount - 2
                    plan.setAction(carried, "squash")
                    plan.selectRow(carried)
                    planPane.view.moveBegan()
                    planPane.view.moveRequested(carried, carried + 1)
                    op.witness("underHand", plan.selectedAction)
                    planPane.view.moveRequested(carried + 1, carried)
                    planPane.view.moveEnded()
                })
                op.complete({ "when": () => ({}), "report": () => {
                    const carried = page.rebasePlan
                    return "plan_fold_carry carried=" + op.witnessed("underHand")
                           + " landed=" + carried.selectedAction
                           + " row=" + carried.selectedRow + " rows=" + carried.stepCount
                           + " dirty=" + carried.dirty
                } })
            } else if (op.act.startsWith("plan-reword")) {
                // The newest row is already selected with the right pane on it; the verb makes the boxes the row's.
                op.input("dressed", () => {
                    plan.setAction(0, "reword")
                })
                op.stop()
                planRewordTimer.start()
            } else {
                // `-out`'s own press arms over this one once the stop is through (`planEditStopTimer.stood`). The stop
                // is waited for only once the run went in.
                const ran = op.input("ran", () => {
                    plan.setAction(plan.stepCount - 1, "edit")
                    return driver.pressWrite(op.act, () => acts.runPlan())
                })
                if (!ran)
                    return
                planEditStopTimer.start()
                op.stop()
            }
        }
    }
    // The run's landing: the plan away, the write answered, the old head's row gone and the new one drawn,
    // and the status the write asked for in (`headSeq`, the report number its answer named — a status read while
    // the rebase was out stands the worktree row up for the operation, and a picture taken on the answer alone is of
    // that row, which the status after the write takes away). `wip=` is the row at the picture, so the claim is
    // read, not inferred from what stood around it (`Awaited.claim`, re-said at each picture as `verify::verbs::CLAIMS`
    // asks). To make that order and check it: `--slow-git status:1500:quiet` (statuses under the rebase at their own
    // pace, the one after it late).
    //
    // `read=` is the commit the right pane reads by then and `rewritten=` that it is its new self: a rewrite keeps the
    // reader on the commit being read (規約 §履歴を合流させる). `drawn` has the new line on screen ahead of git's
    // answer, as a poll under a replay can draw it: what the commit became is still to be told, and the pass that let
    // it go waits for that (`RepoPage.onStatsChanged`). The read the answer stands behind is held
    // (`verify::run::slow_git_for`) until the poll's read has drawn the line, then let go. A tag's box goes up in
    // between on a commit the plan left alone, and a key into it: `box=` is what it holds past the landing, which
    // follows the tree (`RepoPage.activateRow`'s `followsTree`).
    //
    // `away` and `chosen` press a row once the answer is in and the new line not yet drawn — the walk behind the
    // write held the same way, let go after the press —, and the landing owed by then gives way to the hand
    // (`RepoPage.dropLandings`): `read=` is the commit of the left menu's `base` row clicked, or `chosen=` the two
    // commits held by a Ctrl click on that commit's own row, the one being read still the old one (`rewritten=false`).
    PageStage {
        id: planRanTimer
        name: "rebase_plan_ran"
        readonly property string form: Harness.autoAct === "rebase-plan-run" ? Harness.autoActArg : ""
        readonly property bool drawnFirst: planRanTimer.form === "drawn"
        readonly property bool owedFirst: planRanTimer.form === "away" || planRanTimer.form === "chosen"
        order: planRanTimer.drawnFirst ? ["drawn", "boxed", "released"]
             : planRanTimer.owedFirst ? ["pressed", "released"] : []
        property string headBefore: ""
        property string readBefore: ""
        function begin(head, read) {
            planRanTimer.headBefore = head
            planRanTimer.readBefore = read
            planRanTimer.start()
        }
        /// The new line as a poll draws it while the write is still out, its pass done.
        function drawnEarly() {
            return repoTab.busyCount > 0 && worktree.headOid !== planRanTimer.headBefore
                && graphModel.rowOf(worktree.headOid) >= 0 && graphModel.rowOf(planRanTimer.headBefore) < 0
                && !graphModel.loading
        }
        /// The press on `base`'s row in the left menu, as a hand's click takes it. False while the row is not built.
        function clickBase() {
            const list = navProbe.listOf("branch")
            if (!list)
                return false
            for (let at = 0; at < list.count; at++)
                if (list.rowFullNameAt(at) === "base")
                    return list.clickRow(at)
            return false
        }
        /// The Ctrl click on that commit's row of the graph. False while the row is not built.
        function chooseBase() {
            const row = graphPane.view.itemAtIndex(graphModel.rowOf(branchesModel.oidOfName("base")))
            if (row === null)
                return false
            row.leftClick(Qt.ControlModifier)
            return true
        }
        /// The rebase's own answer (`RepoTab.watchedAnswer`), `undefined` until git gave it.
        function answer() {
            return repoTab.watchedAnswer()
        }
        function landed() {
            const answer = planRanTimer.answer()
            return {
                "written": driver.wroteAndSettled(),
                "closed": !page.rebasePlan.active,
                "moved": worktree.headOid !== planRanTimer.headBefore && worktree.headOid !== "",
                "drawn": graphModel.rowOf(worktree.headOid) >= 0,
                "gone": graphModel.rowOf(planRanTimer.headBefore) < 0,
                "status": !!answer && answer.headSeq !== 0 && worktree.statusSeq >= answer.headSeq,
                "settled": PageSettled.settled(page)
            }
        }
        onTriggered: {
            const op = planRanTimer
            if (op.drawnFirst && op.at("start")) {
                // Asked for each beat until it stands, as `AutoActDriver.askReplayRow` asks.
                op.input("drawn", () => {
                    if (op.drawnEarly())
                        return true
                    repoTab.pollNow()
                    return false
                })
                return
            }
            if (op.at("drawn")) {
                op.input("boxed", () => {
                    graphPane.startTagging(branchesModel.oidOfName("base"))
                    Harness.clickKey(Qt.Key_V, Qt.NoModifier, "v")
                })
                return
            }
            if (op.owedFirst && op.at("start")) {
                if (!Awaited.all("rebase_plan_owed", { "answered": !!op.answer(), "owed": page.pageLanding,
                                                       "undrawn": graphModel.rowOf(worktree.headOid) < 0 }))
                    return
                op.input("pressed", () => op.form === "away" ? op.clickBase() : op.chooseBase())
                return
            }
            if (op.at("boxed") || op.at("pressed")) {
                op.input("released", () => Harness.letHookGo(), why => why === "" ? "" : "rebase_plan let go " + why)
                return
            }
            Awaited.claim("rebase_plan_ran", () => !graphModel.wipRow && graphModel.rowOf(worktree.headOid) >= 0)
            op.complete({
                "name": "rebase_plan_ran",
                "when": () => planRanTimer.landed(),
                "report": () => "rebase_plan_ran op=" + planRanTimer.answer().op
                                + " moved=" + (worktree.headOid !== planRanTimer.headBefore)
                                + " gone=" + (graphModel.rowOf(planRanTimer.headBefore) < 0)
                                + " stopped=" + planRanTimer.answer().stopped
                                + " plan=" + page.rebasePlan.active
                                + " error=" + !planRanTimer.answer().landed
                                + " wip=" + graphModel.wipRow
                                + " read=" + detailsModel.messageSubject
                                + " rewritten=" + (page.selectedOid !== planRanTimer.readBefore)
                                + " chosen=" + page.chosenCount
                                + " box=" + graphPane.namingText })
        }
    }
    // The asked-for stop, on a clean tree: the report carries what the picture cannot — git's edit marker, the skip's
    // cost and the exit card's rows (デザイン規約 §進行中の操作から出る; the uncommitted row's words, `GraphRowDelegate`).
    // The picture: the WIP row, the exit card's head row (the `edit` chip and `Stopped at <sha8> — amend it above`,
    // wrapped whole) and `--skip` back to a count of presses. `-out` continues it: a clean stop moves no file row, so
    // nothing on that side announces the way out (`RepoPage.leaveWipWhenDone`).
    //
    // Also waited out: the write through all its boundaries, and the walk behind it. The WORKTREES listing is a read
    // of its own, landing apart from the status that raises the edit marker (`session::write::settle_after`), so a
    // shot on the status alone can name the main worktree by the branch the stop left; the write is through once that
    // listing too is in the models (`RepoTab::settle_heard`). The walk comes after both, and draws the worktree row the
    // standing operation holds open (`PageSettled`).
    PageStage {
        id: planEditStopTimer
        name: "edit_stop"
        order: Harness.autoAct === "rebase-edit-stop-out" ? ["stopped", "continued"] : []
        /// The stop standing: the write through and nothing running, the edit marker up on the WIP face, and the page
        /// settled.
        function stood() {
            return {
                "written": driver.wroteAndSettled(),
                "wip": page.wipShown,
                "editing": worktree.opEditing,
                "page": PageSettled.settled(page)
            }
        }
        function line() {
            return "edit_stop editing=" + worktree.opEditing
                   + " skipfree=" + worktree.opSkipFree
                   + " oid=" + (worktree.opEditOid !== "")
                   + " cont=" + wipPane.offersOpExit("--continue")
                   + " skip=" + wipPane.offersOpExit("--skip")
                   // The one stepping stop that keeps the message boxes and the commit button: amending is what it
                   // stops for (デザイン規約 §進行中の操作から出る). Read off the drawn items.
                   + " box=" + wipPane.commitBlock.messageSeat.visible
                   + " button=" + wipPane.commitBlock.commitSeat.visible
                   // The stop leaves HEAD on no branch, so the main worktree's WORKTREES row is named by its folder
                   // again (デザイン規約 §左メニューの所作) — once the listing behind the write is in.
                   + " home=" + navProbe.homeWorktreeName()
                   + " op=" + worktree.opText
        }
        onTriggered: {
            const op = planEditStopTimer
            if (planOpenTimer.act !== "rebase-edit-stop-out") {
                op.complete({ "name": "edit_stop", "when": () => op.stood(), "report": () => op.line() })
                return
            }
            if (op.at("start")) {
                if (!Awaited.all("edit_stop", op.stood()))
                    return
                // The stop as it stood, said before the continuation takes it down; where that leaves the reader is
                // the landing's (`AutoActDriver.awaitOpExitLanding`).
                if (!op.advance("stopped", () => op.line()))
                    return
            }
            // The row takes no press until what the rebase left has been read again (`OpExitCard.commandOut`), which
            // `stood` does not wait for: a press turned away is pressed again on the next beat. Whether the
            // continuation's press went in is its own answer, kept as it went.
            if (!op.input("continued",
                          () => op.witness("exitHeld", driver.pressWrite(
                                               "op-exit", () => wipPane.completeOpExit("--continue"))),
                          () => "op_exit_held " + op.witnessed("exitHeld")))
                return
            op.stop()
            driver.awaitOpExitLanding()
        }
    }

    // The right pane's boxes under a plan: a `reword` row types into the amend's two boxes, so every way the plan lets
    // go has to hand them back — and none moves the commit on screen, the pane's only own refill cue
    // (`DetailsPane.syncMessage`). A discarded plan's text left in the plain amend's boxes is a history rewrite one
    // press away. `-verb` walks the row's verb out of `reword` and back; `-out` / `-ask` cancel the plan with the
    // typing unsaved, and `-ask` types again for the question the closed plan was refusing to ask. `published=false`
    // is right on `--preset plan`, whose tip origin lacks; for the amber label, pass a repository whose tip is
    // published (`--repo`).
    PageStage {
        id: planRewordTimer
        name: "plan_reword"
        readonly property string act: Harness.autoAct
        order: planRewordTimer.act === "plan-reword-verb" ? ["typed", "saved", "picked", "back"]
             : planRewordTimer.act === "plan-reword-ask" ? ["typed", "cancelled", "gone", "retyped"]
             : ["typed", "cancelled"]
        /// Typed into the reword row, then into the boxes after the plan is gone — neither the commit's message nor
        /// each other.
        readonly property string typed: "planned"
        readonly property string retyped: "retyped"
        /// Whether the boxes rest on the commit's own message again (`dirty=` says whether the boxes moved off it).
        readonly property bool restored: detailsPane.baseSubject === detailsModel.messageSubject
                                         && detailsPane.baseBody === detailsModel.messageBody
        function outLine() {
            return "plan_reword_out plan=" + page.rebasePlan.active
                   + " restored=" + planRewordTimer.restored
                   + " dirty=" + detailsPane.messageDirty
                   + " editable=" + detailsPane.editable
        }
        onTriggered: {
            const op = planRewordTimer
            const plan = page.rebasePlan
            if (op.at("start")) {
                // The boxes take typing once routed at the verb's row (`RepoPage.planReword`), after its details.
                if (!Awaited.all("plan_reword_editable", { "editable": detailsPane.editable }))
                    return
                op.input("typed", () => {
                    detailsPane.setMessageText(op.typed, "")
                })
                // Only the round trip saves the draft; the other two leave it unsaved on purpose — that is what a
                // closing plan must not hand to the amend.
                if (op.act === "plan-reword-verb") {
                    op.input("saved", () => {
                        detailsPane.submitMessage()
                    })
                    return
                }
                op.input("cancelled", () => {
                    plan.cancelPlan()
                })
                return
            }
            if (op.at("saved")) {
                if (!Awaited.all("plan_reword_held", { "held": plan.selectedMsgSubject === op.typed }))
                    return
                op.input("picked", () => {
                    plan.setAction(0, "pick")
                })
                return
            }
            if (op.at("picked")) {
                // `pick` took the draft with it (`RebasePlanModel::set_action`); `reword` again is where a draft
                // left resting in the boxes would read as unchanged and refuse the next save.
                if (!Awaited.all("plan_reword_picked", { "pick": plan.selectedAction === "pick" }))
                    return
                op.input("back", () => {
                    plan.setAction(0, "reword")
                })
                return
            }
            if (op.at("back")) {
                op.complete({
                    "name": "plan_reword_back",
                    "when": () => ({ "editable": detailsPane.editable }),
                    "report": () => {
                        const back = page.rebasePlan
                        return "plan_reword_verb verb=" + back.selectedAction
                               + " restored=" + op.restored
                               + " dirty=" + detailsPane.messageDirty
                               + " editable=" + detailsPane.editable
                               + " draft=" + (back.selectedMsgSubject === "")
                    } })
                return
            }
            if (op.at("cancelled")) {
                if (op.act !== "plan-reword-ask") {
                    op.complete({ "name": "plan_reword_gone", "when": () => ({ "gone": !page.rebasePlan.active }),
                                  "report": () => op.outLine() })
                    return
                }
                if (!Awaited.all("plan_reword_gone", { "gone": !plan.active }))
                    return
                // Read before the boxes are typed into again. Published-ness is HEAD's own answer
                // (`WorktreeModel.headPublished`), so the plan cannot have spent it; type again and read the warning
                // with the boxes dirty.
                op.advance("gone", () => op.outLine())
                op.input("retyped", () => {
                    detailsPane.setMessageText(op.retyped, "")
                })
                return
            }
            // The picture waits out the rev-list only the retyping asks for.
            op.complete({ "name": "plan_reword_retyped", "when": () => ({ "page": PageSettled.settled(page) }),
                          "report": () => "plan_reword_ask dirty=" + detailsPane.messageDirty
                                          + " onhead=" + (page.selectedOid === worktree.headOid)
                                          + " published=" + page.selectedPublished })
        }
    }
    // Whose face the save stacks over the committer's on a plan's `reword` row (`DetailsPane.saveKeptFace`): the author
    // of the commit that row rewrites, where that is someone else. `--preset authorship`, whose HEAD is another's: that
    // author is read before the plan opens, since the tab holds it whatever row is reworded
    // (`RepoTab.headAuthorAvatar`) and a face taken from there would be HEAD's. `row:2` is the reader's own commit,
    // `row:1` a third person's.
    PageStage {
        id: planFaceTimer
        name: "plan_face"
        order: ["opened", "dressed", "typed"]
        property string from: ""
        /// The face stacked: `none`, the shown commit's author's (`author`), or another's (`other`).
        function kept() {
            const face = detailsPane.saveKeptFace
            return face < 0 ? "none" : face === detailsModel.avatar ? "author" : "other"
        }
        onTriggered: {
            const op = planFaceTimer
            const plan = page.rebasePlan
            if (op.at("start")) {
                if (!Awaited.all("plan_face_head", { "author": repoTab.headAuthorName !== "",
                                                     "identity": repoTab.identityRead }))
                    return
                op.input("opened", () => {
                    page.openRowMenu(op.from)
                    page.startRebasePlan(op.from)
                    commitMenu.close()
                })
                return
            }
            if (op.at("opened")) {
                if (!Awaited.all("plan_face_stood", { "standing": page.planActive, "steps": plan.stepCount > 0 }))
                    return
                op.input("dressed", () => {
                    plan.setAction(plan.stepCount - 1, "reword")
                    planPane.view.rowPicked(plan.stepCount - 1, op.from)
                })
                return
            }
            if (op.at("dressed")) {
                // The boxes are the row's once its own details are on the pane (`RepoPage.planReword`).
                if (!Awaited.all("plan_face_routed", { "reword": page.planReword, "editable": detailsPane.editable }))
                    return
                op.input("typed", () => {
                    detailsPane.setMessageText("planned", "")
                })
                return
            }
            op.complete({
                "name": "plan_face_typed",
                "when": () => ({ "row": detailsPane.saveRowShown, "page": PageSettled.settled(page) }),
                "report": () => "plan_reword_face kept=" + op.kept() + " author=" + detailsModel.authorName
                                + " head=" + repoTab.headAuthorName })
        }
    }
    // A plain amend half written before any plan: typed, then a plan opened from HEAD's own row and cancelled — the one
    // order in which only the plan could have taken the text (a right-click further down moves the selection, and
    // walking off an unsaved message drops it either way, `graph-step-dirty`). Only the report can tell: kept text and
    // the commit's own differ by wording alone.
    PageStage {
        id: planAmendTimer
        name: "plan_amend"
        order: ["typed", "opened", "cancelled"]
        /// The commit the boxes are about; the plan opens on it, so `DetailsPane.syncMessage` never runs.
        property string tip: ""
        /// What is typed into the boxes: neither the commit's own message nor anything a plan would put there.
        readonly property string typed: "typed by hand"
        /// Whether the boxes rest on the commit's own message, as the closed plan must leave them (the text unsaved).
        readonly property bool restored: detailsPane.baseSubject === detailsModel.messageSubject
                                         && detailsPane.baseBody === detailsModel.messageBody
        // What `Discard` wore at the press (`RepoPage.planDiscards`) is the press's witness (`guard`). False is the
        // claim: this text is not the plan's, so the press costs nothing.
        onTriggered: {
            const op = planAmendTimer
            if (op.at("start")) {
                // The plain amend, which only HEAD's own row offers (`offers::message_edit`) and only once that
                // commit's own details are the ones on screen.
                if (!Awaited.all("plan_amend_editable", { "editable": detailsPane.editable }))
                    return
                op.input("typed", () => {
                    detailsPane.setMessageText(op.typed, "")
                })
                return
            }
            if (op.at("typed")) {
                if (!Awaited.all("plan_amend_typed", { "typed": detailsPane.boxSubject === op.typed }))
                    return
                op.input("opened", () => {
                    page.openRowMenu(op.tip)
                    page.startRebasePlan(op.tip)
                    commitMenu.close()
                })
                return
            }
            if (op.at("opened")) {
                if (!Awaited.all("plan_amend_stood", { "standing": page.planActive }))
                    return
                op.input("cancelled", () => {
                    op.witness("guard", page.planDiscards)
                    page.rebasePlan.cancelPlan()
                })
                return
            }
            op.complete({ "name": "plan_amend_gone", "when": () => ({ "gone": !page.planActive }),
                          "report": () => "plan_amend_kept kept="
                                          + (detailsPane.boxSubject === op.typed)
                                          + " restored=" + op.restored
                                          + " dirty=" + detailsPane.messageDirty
                                          + " editable=" + detailsPane.editable
                                          + " guard=" + op.witnessed("guard") })
        }
    }
    // The right pane's other doors while a plan stands. Neither writes, but both reach past the pane to where the
    // reader cannot see (デザイン規約 §フル interactive rebase「右の詳細ペインがそのまま生きる」): the parent hash (a walk
    // down the plan, which must take the model's row along), the base's hash (a walk out, with no row to land on) and
    // a file row (a diff under the plan); then `Discard`. All four are reported — the picture shows none of them.
    PageStage {
        id: planHeldTimer
        name: "plan_details_held"
        order: ["walked", "outside", "pressed", "cancelled"]
        // The witnesses: the commit the in-range hash pointed at (`wantOid`), kept so the stages after it can say the
        // selection reached it, and what each press did (`sawRow`, `sawOid`, `sawOutside`, `sawDiff`), read where it
        // happened — at the end they would be the cancelled screen's.
        /// The pane has settled on the page's selection, so its parent hash and file rows are this commit's.
        readonly property bool paneSettled: !detailsModel.loading && page.selectedOid !== ""
                                            && detailsModel.shaHex === page.selectedOid
        /// The first built file row, or null — a press aimed at nothing latches a wait that never ends. Folder rows
        /// have no walk name, and each `plan` commit puts its one file under one.
        function fileRow() {
            const view = detailsPane.filesWalk.view
            for (let i = 0; i < view.count; i++) {
                const row = view.itemAtIndex(i)
                if (row && row.walkKey !== "")
                    return row
            }
            return null
        }
        onTriggered: {
            const op = planHeldTimer
            const plan = page.rebasePlan
            if (op.at("start")) {
                // The parent hash is the plan's next row down.
                if (!Awaited.all("plan_details_parent", { "pane": op.paneSettled,
                                                          "parent": detailsModel.parentHex !== "" }))
                    return
                op.input("walked", () => {
                    page.jumpToRef(op.witness("wantOid", detailsModel.parentHex))
                })
                return
            }
            if (op.at("walked")) {
                // Both halves of the walk down; the page's goes the long way, through `activateRow` and its details.
                if (!Awaited.all("plan_details_walked", { "selected": page.selectedOid === op.witnessed("wantOid"),
                                                          "pane": op.paneSettled }))
                    return
                op.input("outside", () => {
                    op.witness("sawRow", plan.selectedRow)
                    op.witness("sawOid", plan.selectedOid === page.selectedOid)
                    // The walk out: the base is no row of the plan, refused on the spot, so it reads in the same beat.
                    page.jumpToRef(plan.ontoOid)
                    op.witness("sawOutside", page.selectedOid === op.witnessed("wantOid"))
                })
                return
            }
            if (op.at("outside")) {
                const row = op.fileRow()
                if (!Awaited.all("plan_details_file", { "row": !!row, "pane": op.paneSettled }))
                    return
                // The row's own press, arriving at the held door (`RepoPage.openDiff`) the whole way round; `diffShown`
                // is written inside the call, so an unheld door is open by the next line.
                op.input("pressed", () => {
                    row.press()
                    op.witness("sawDiff", page.diffShown)
                })
                op.input("cancelled", () => {
                    plan.cancelPlan()
                })
                return
            }
            op.complete({
                "name": "plan_details_gone",
                "when": () => ({ "gone": !(page.rebasePlan.active || page.planShown) }),
                "report": () => "plan_details_held row=" + op.witnessed("sawRow")
                                + " oid=" + op.witnessed("sawOid")
                                + " outside=" + op.witnessed("sawOutside")
                                + " diff=" + op.witnessed("sawDiff")
                                + " centre=" + (page.planShown ? "plan" : page.diffShown ? "diff" : "graph") })
        }
    }
}
