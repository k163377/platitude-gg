pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui
import platitude.ui.hover
import platitude.ui.input

/// The worktree's own verbs: what a commit is made of and what it is called — the message boxes, the amend row, the
/// commit button's face, stashing, the seat a stopped merge is finished from, the report bar a refused write brings
/// down, the graph's uncommitted row, and another worktree's read in this window. The line-ending card is
/// `AutoActEolVerbs`'. Built by `AutoActDriver` only when a verb was given.
// An `Item` only because `QtObject` has no default property to hold the timers below.
Item {
    id: acts

    /// `var`, because naming the driver's type would be a circle: it is the file that builds this one.
    required property var driver

    readonly property var page: driver.page
    readonly property var repoTab: driver.repoTab
    readonly property var worktree: driver.worktree
    readonly property var graphModel: driver.graphModel
    readonly property var detailsModel: driver.detailsModel
    readonly property var branchesModel: driver.branchesModel
    readonly property var unstagedModel: driver.unstagedModel
    readonly property var stashesModel: driver.stashesModel
    readonly property var graphPane: driver.graphPane
    readonly property var wipPane: driver.wipPane
    readonly property var gitCorner: driver.gitCorner
    readonly property var diffPane: driver.diffPane
    readonly property var commitMenuState: driver.commitMenuState
    readonly property var stashDeleteItem: driver.stashDeleteItem

    /// The commit's landing, read at every picture (`landed_on_head`, `verify::verbs::CLAIMS`): the tree emptied,
    /// the WIP face left and HEAD's row selected — HEAD as the write left it, not the row the report in hand named
    /// (`RepoPage.leaveWipWhenDone`); a tree with files left keeps the face.
    function claimLanding() {
        Awaited.claim("landed_on_head", () => page.treeClean
            ? (!page.wipShown && page.selectedOid === worktree.headOid)
            : page.wipShown)
    }
    /// What the bar a stash's landing or refusal brought down says, for the runs whose answer it is: the hairline, the
    /// heading and the line under it (`RepoPage.absorbTold` / `showReport`).
    function stashNotice() {
        return " tone=" + page.noticeCard.tone + " said=" + page.noticeCard.label + " says=" + page.noticeCard.detail
    }
    /// Whether the graph has finished a pass over a loaded worktree: before that no other worktree's row is looked for.
    function graphRead() {
        return graphModel.finishCount !== 0 && worktree.loaded
    }
    /// The worktree the run's argument names, ahead of the form a `:` adds.
    readonly property string worktreeAsked: Harness.autoActArg.split(":")[0]
    /// Presses the uncommitted row of the worktree the run's argument names, through the row itself, so the row's own
    /// decision is the one taken (verify-ui §壊れない動詞の実装と反復). False while the row is not laid out.
    function pressCarriedRow() {
        const item = driver.carriedItem(acts.worktreeAsked)
        if (item === null)
            return false
        item.leftClick(Qt.NoModifier)
        return true
    }
    /// Whether the worktree's own files are in: until they arrive the lists hold this window's.
    function carriedFilesIn() {
        const files = page.wipUnstaged
        return page.carriedPath !== "" && files.carriedAt === page.carriedPath && files.total !== 0
    }
    /// Presses that worktree's first file, on the row, so what is read is what the row makes of the model — handing
    /// the model's answer to `openDiff` would skip that (verify-ui §壊れない動詞の実装と反復). False until the list
    /// builds the row.
    function pressCarriedFile() {
        const files = page.wipUnstaged
        // The pane's own numbering — one run, and a folder row in the tree view answers with no key at all.
        let key = ""
        for (let i = 0; key === "" && i < files.shownRows; i++)
            key = files.fileKeyAt(i)
        if (key === "")
            return false
        const file = GitFacts.fileOfKey(key)
        const row = driver.carriedPane.filesWalk.rowFor(file.bucket, file.path)
        if (row === null)
            return false
        row.press()
        return true
    }
    /// Whether HEAD has moved off `was` and the graph holds the commit it moved to.
    function headLandedFrom(was) {
        return worktree.headOid !== was && graphModel.rowOf(worktree.headOid) >= 0
    }
    /// Ticks the amend box as a hand ticks it (`RepoPage.amendToggled`): HEAD's commit is asked for, to fill the box.
    function tickAmend() {
        wipPane.setAmendChecked(true)
        page.amendToggled(true)
    }

    /// Runs `act` if it is this family's and says whether it was; each verb belongs to one family (`AutoActDriver`).
    function run(act, arg) {
        if (act === "commit") {
            // A default message, as git refuses an empty one (amend needs none: empty there means `--no-edit`).
            repoTab.stageAll()
            wipPane.setMessage(arg === "" ? "chore: commit from the headless run" : arg, "")
            acts.claimLanding()
            commitAfterStage.start()
        } else if (act === "commit-refused" || act === "notice-over-diff") {
            // Against a `pre-commit` hook that says no (`--preset hooked`): its words come down as a report
            // (デザイン規約 §答えの要らない報せ). `notice-over-diff` has a diff open in the middle, the one arrangement
            // where a bar over the page differs from one inside the graph.
            repoTab.stageAll()
            wipPane.setMessage("chore: something the hook will not have", "")
            if (act === "notice-over-diff")
                page.openDiff("staged", arg, "")
            commitAfterStage.start()
        } else if (act === "stale-part") {
            // The diff marks' own press with a fingerprint the bytes cannot match, answered by a report
            // (デザイン規約 §答えの要らない報せ). The argument names the file (`FileArg`). No git runs, yet the refused write is
            // logged as a failed write, so the run needs `--allow-write-failure`.
            const file = FileArg.read(arg)
            stalePartTimer.bucket = file.bucket
            stalePartTimer.path = file.path
            page.openDiff(stalePartTimer.bucket, stalePartTimer.path, "")
            stalePartTimer.start()
        } else if (act === "notice-link") {
            // A report whose own line names the command log (`Words.reportPlace`), raised through the page's door as
            // `report-tone` raises one — the log holds no row for it. `push` (`--preset prepush`) is one git was run
            // for: its link goes to its row.
            if (arg !== "push")
                page.showReport({ "kind": "carried-refused", "remote": "", "name": "topic", "fact": "" })
            noticeLinkTimer.start()
        } else if (act === "notice-stack") {
            // What went part of the way twice, then one refusal twice: the first two are two, the last two are one
            // (`Words.reportDidNothing`), so two wait behind the one in front.
            for (const kind of ["half-rename", "half-rename", "pre-push", "pre-push"])
                page.showReport({ "kind": kind, "remote": "origin", "name": "main", "fact": "" })
            noticeStackTimer.start()
        } else if (act === "report-tone") {
            // Through the page's door (`showReport`) with the kind, and the fact `<kind>:<fact>` hands — the one thing
            // the lines name beside the names (`op-standing:merge`) —, the name `=<name>` hands (`main` for none; `=`
            // alone is no name) and the files `@<file>,<file>…` hands, for the reports that name files: each kind's
            // dress is proven in `tests/qml/tst_reportdress.qml`, and this proves the door carries it through to the
            // bar.
            const at = ("" + arg).indexOf("@")
            const head = at < 0 ? "" + arg : ("" + arg).slice(0, at)
            const named = head.indexOf("=")
            const what = named < 0 ? head : head.slice(0, named)
            const cut = what.indexOf(":")
            page.showReport({ "kind": cut < 0 ? what : what.slice(0, cut), "remote": "origin",
                              "name": named < 0 ? "main" : head.slice(named + 1),
                              "fact": cut < 0 ? "" : what.slice(cut + 1),
                              "files": at < 0 ? [] : ("" + arg).slice(at + 1).split(",") })
            driver.barrierNotice.start()
        } else if (act === "amend") {
            // `--preset marker`: HEAD is an `--allow-empty` marker commit, the one tree where a message-only amend has
            // to land with `--allow-empty` too.
            driver.tickAmendQuietly()
            wipPane.setMessage(arg, "")
            acts.claimLanding()
            page.commitNow()
        } else if (act === "amend-reset-author") {
            // Toggled, as the authorship offer needs HEAD read first. The argument is `amend`'s (empty = `--no-edit`).
            // Only `--preset authorship` pictures the take-over — the one preset whose HEAD author differs from the
            // identity: `head_author differs=true name=Yuki Tanaka`, then `author=Demo User`. On `basic`, `shown=`
            // naming the commit from before the amend is right (one row more).
            acts.tickAmend()
            resetAuthorTimer.start()
        } else if (act === "stash" || act === "stash-lands") {
            // Through the band's button with the WIP pane left alone — the button does not need it
            // (デザイン規約 §変更を退避する). `stash-lands` opens it: where the reader stands is its subject, shot on
            // `--preset conflict-staged` — a stopped merge, the one shape whose commit box git filled. The worktree
            // row going is the rebuild's edge (`graphGoneKey`). `named` leaves a summary in the commit box to name the
            // entry; the words are this file's, as the argument cannot carry spaces.
            if (arg === "named")
                wipPane.setMessage("feat: write the summary", "")
            // Armed now, ticks before the press, so a fetch answering in between is not taken for it.
            driver.beginWrite(act)
            stashPressTimer.fromWip = act === "stash-lands"
            stashPressTimer.start()
        } else if (act === "amend-author") {
            // The boxes are in the commit editor, on screen only while the uncommitted row is selected.
            page.showWip()
            const widthAt = arg.indexOf(":")
            if (widthAt >= 0) {
                const width = arg.substring(widthAt + 1)
                page.setDetailsWidth(width === "min" ? 0 : Number(width))
            }
            acts.tickAmend()
            amendAuthorTimer.start()
        } else if (act === "stash-menu" || act === "delete-stash-row") {
            // The row menu on the first stash's row, left standing; the argument "go" (`delete-stash-row` only) holds
            // the delete row down through its presses.
            const menuOid = stashesModel.oidOfName(stashesModel.nameAt(0))
            page.openRowMenu(menuOid)
            // Read as the menu opens: under `go` the drop takes the entry, and the menu with it, before the completion.
            driver.act.witness("menuStash", commitMenuState.menuStashRef)
            driver.reportAtCompletion(() => "row_menu stash=" + driver.act.witnessed("menuStash"))
            if (act === "delete-stash-row" && arg === "go") {
                // The drop takes this row off the graph — the same edge stash-pop-row waits on.
                driver.awaitGraphGone(GitFacts.commitKey(menuOid))
                stashDeleteItem.completeHold()
            }
        } else if (act === "stash-apply-row" || act === "stash-pop-row") {
            // The first stash's graph row, applied or popped by its commit, down the road the details pane's band
            // and the row's menu both take from the page on (`page.applyStash` / `page.popStash`); the menu's rows
            // hand the commit up to it (tst_commitrowmenu).
            const stashOid = stashesModel.oidOfName(stashesModel.nameAt(0))
            if (act === "stash-apply-row") {
                // `told`: an apply that landed with something to tell (`--preset stash-left-out`: a new file left
                // out where a file stands), the entry still listed.
                if (arg === "told")
                    driver.reportAtCompletion(() => "stash_told listed=" + stashesModel.total + acts.stashNotice())
                page.applyStash(stashOid)
            } else if (arg === "kept") {
                // A pop whose entry stays (it conflicts): the row does not leave, so the plain write barrier ends
                // the run; `listed=` counts the entries still there, and `back=` says the pop landed — its name in the
                // empty box, as a pop that took its entry gives it.
                driver.expectPopBack(GitFacts.stashLabel(stashesModel.nameAt(0)))
                driver.reportAtCompletion(() => "stash_kept listed=" + stashesModel.total
                                                 + " back=" + driver.stashCameBack() + acts.stashNotice())
                page.popStash(stashOid)
            } else if (arg === "refused") {
                // A pop turned down with nothing written (`--preset stash-over-work`: it would conflict in files
                // holding work here): the row stays, so the plain write barrier ends the run, and the entry's name
                // stays out of the box — `back=false`, read against the name a landed pop would bring.
                driver.expectPopBack(GitFacts.stashLabel(stashesModel.nameAt(0)))
                driver.reportAtCompletion(() => "stash_refused listed=" + stashesModel.total
                                                 + " back=" + driver.stashCameBack() + acts.stashNotice())
                page.popStash(stashOid)
            } else {
                // A pop's row leaves the graph, the rebuild's edge; an apply keeps the plain write barrier.
                driver.awaitGraphGone(GitFacts.commitKey(stashOid))
                // Through the page, the details pane's road, which reads the entry's name before it goes (`popStash`);
                // `back=` checks the box at the barrier — no picture answers it. Fired with the box empty: a
                // sentence already in it is kept over the name. Every stash of `--preset stashes` / `basic` is named,
                // so `back=true` is right there. `--preset stashes` is the subject: the row leaving is the top one,
                // so whether it hands the top mark on shows in the picture.
                driver.expectPopBack(GitFacts.stashLabel(stashesModel.nameAt(0)))
                page.popStash(stashOid)
            }
        } else if (act === "wip-embedded") {
            // An embedded repository's row, whose pane answers with a sentence (core `details::embedded`). The
            // argument is its `<path>/`, trailing slash included — without it no row matches and the run goes to the
            // watchdog. `--preset embedded`: `vendor/nest/` holds a commit, `vendor/fresh/` none yet.
            page.showWip()
            embeddedTimer.path = arg === "" ? "vendor/nest/" : arg
            embeddedTimer.start()
        } else if (act === "wip") {
            page.showWip()
        } else if (act === "wip-lanes") {
            wipLanesTimer.start()
        } else if (act === "carried-read") {
            // The argument is the worktree: in one an untracked file has no pieces to stage anyway, so only the staged
            // edit makes "no hunk puts a seat out" a claim about this pane.
            carriedReadTimer.start()
        } else if (act === "carried-stand") {
            // The same pane with nothing read yet — the argument is the worktree, as above.
            carriedStandTimer.start()
        } else if (act === "carried-path-card") {
            carriedCardTimer.start()
        } else if (act === "carried-gone") {
            // That pane with its worktree taken away outside — the argument is the worktree, as above, and `:orphan`
            // after it leaves the folder, on a branch with no commits.
            carriedGoneTimer.start()
        } else if (act === "carried-menu" || act === "carried-apply" || act === "carried-apply-refused") {
            // The menu on that worktree's uncommitted row — the argument is the worktree, as above — and, for the
            // two that apply, its work brought here.
            carriedMenuTimer.applying = act !== "carried-menu"
            carriedMenuTimer.order = carriedMenuTimer.applying ? ["up", "armed", "pressed"]
                                   : carriedMenuTimer.change !== "" ? ["up", "changed", "read"] : ["up"]
            carriedMenuTimer.start()
        } else if (act === "wip-tally") {
            // The kinds must add up to `rows` (`status::Kinds` counts rows); a drift means two statuses were read.
            // No must-say: the numbers are in the picture. No preset has all four kinds at once — build one with
            // `demo-repo basic --at <path>`, then `git rm` / `git mv` / `git add`, and pass it with `--repo`; the
            // conflicted side is `--preset conflict`.
            page.showWip()
            driver.reportAtCompletion(() => "wip_tally added=" + graphPane.view.wipAdded
                                            + " modified=" + graphPane.view.wipModified
                                            + " deleted=" + graphPane.view.wipDeleted
                                            + " renamed=" + graphPane.view.wipRenamed
                                            + " copied=" + graphPane.view.wipCopied
                                            + " conflicted=" + graphPane.view.wipConflicted
                                            + " rows=" + unstagedModel.total)
        } else if (act === "wip-commit-half") {
            // Commits the staged half of `--preset dirty`, so the uncommitted row survives and is redrawn above the
            // new HEAD — staged as found, as staging everything would leave no row.
            page.showWip()
            wipPane.setMessage("feat: record the staged half", "")
            // HEAD as the write finds it: `during` stops with the write out and HEAD unmoved, the far side waits for
            // it to move.
            driver.act.witness("headBefore", worktree.headOid)
            if (arg === "during")
                halfDuringTimer.start()
            else
                halfSettledTimer.start()
            driver.pressCommitNow("commit")
        } else if (act === "wip-message" || act === "wip-message-focus") {
            // A body is typed because an empty box has no text to take a colour. Read the pair: only the caret differs.
            page.showWip()
            wipPane.setMessage("feat: write the summary", arg === "" ? "And the description under it." : arg)
            if (act === "wip-message-focus")
                wipPane.focusDescription()
            driver.reportAtCompletion(() => "message_focus pane=wip focused=" + wipPane.descriptionFocused
                                            + " lit=" + Qt.colorEqual(wipPane.descriptionColor, Theme.textPrimary)
                                            + " color=" + wipPane.descriptionColor)
        } else if (act === "merge-commit") {
            // Emptied first: the claim is that an empty box still records the merge's own message
            // (デザイン規約 §進行中の操作から出る). `kept=`: the recorded subject is the `MERGE_MSG` the box held.
            // Needs `--preset conflict-staged`, one of the two presets whose commit button is live; the other,
            // `conflict-ours`, writes the merge from the same button with `status` empty — shoot "the list is empty but
            // the button presses" there.
            page.showWip()
            wipPane.clearMessage()
            mergeCommitTimer.wanted = worktree.opSubject
            mergeCommitTimer.headWas = worktree.headOid
            // Read now: the landing clears the editor, so afterwards every run would say the boxes were empty.
            mergeCommitTimer.typed = wipPane.subjectText !== "" || wipPane.bodyText !== ""
            mergeCommitTimer.start()
            // The press's own answer, read by the completion `mergeCommitTimer` makes.
            driver.act.witness("commitPressed", wipPane.pressCommit())
            driver.reportAtCompletion(() => "merge_commit pressed=" + driver.act.witnessed("commitPressed"))
        } else if (act === "merge-standing") {
            // The boxes emptied under a stopped merge and left so: the message standing behind them shows as the
            // placeholder (デザイン規約 §進行中の操作から出る). The picture is the claim — the words are the repository's
            // and are drawn as written (`SummaryArea.placeholder`). `--preset conflict-staged`, or a `--repo` whose
            // merge has stopped; nothing is written.
            page.showWip()
            wipPane.clearMessage()
            driver.reportAtCompletion(() => "merge_standing merging=" + worktree.opMerging
                                            + " empty=" + (wipPane.subjectText === "" && wipPane.bodyText === ""))
        } else if (act === "op-exit" || act === "op-exit-go") {
            // "-go" runs the named row to its end (`OpExitRow.completeHold`). The argument is the bare word, as the
            // option parser turns away a positional starting with `--` (`verify::options`). Required: without it
            // nothing matches and the line says `op_exit_held false` — no press went in, so the write boundary is
            // waited on until the watchdog. The preset is the stop that offers the row: `continue` on
            // `rebase-staged`, `skip` on `rebase-empty`, `quit` / `abort` on `rebase-conflict`. `op-exit` itself
            // shows every stop on `rebase-conflict` / `rebase-staged` / `rebase-empty` / `cherry-pick-conflict` /
            // `conflict`; an `edit` stop keeping the boxes is `rebase-edit-stop`'s `box= button=`.
            page.showWip()
            if (act === "op-exit-go") {
                driver.act.witness("held", wipPane.completeOpExit("--" + arg))
                driver.reportAtCompletion(() => "op_exit_held " + driver.act.witnessed("held"))
            } else {
                opExitTimer.start()
            }
        } else if (act === "op-exit-lands") {
            // "-go" followed to where it puts the reader, a status later than the write's own answer
            // (`AutoActDriver.awaitOpExitLanding`). The bare word as above, defaulting to `continue`.
            page.showWip()
            driver.act.witness("held", driver.pressWrite("op-exit", () => wipPane.completeOpExit(
                "--" + (arg === "" ? "continue" : arg))))
            // Handed to the completion the landing makes (`AutoActLandings.opExitLandTimer`).
            driver.reportAtCompletion(() => "op_exit_held " + driver.act.witnessed("held"))
            driver.awaitOpExitLanding()
        } else if (act === "amend-row") {
            // Whether the amend row stands over this tree — a stopped merge takes it away
            // (`WipCommitBlock.amendBarred`, `--preset conflict-staged`). With a branch for the argument
            // (`--preset clashing`), the box is ticked as a hand ticks it and then that branch is merged, to stop on
            // its conflict: the stop takes the tick away with the row, or the button would still send `--amend`
            // (`WipCommitBlock.onAmendBarredChanged`).
            page.showWip()
            if (arg !== "") {
                acts.tickAmend()
                amendRowTimer.merged = arg
                repoTab.merge("branch", arg, branchesModel.oidOfName(arg), false, false, "")
            }
            amendRowTimer.start()
        } else if (act === "amend-tip") {
            // The commit button's refusal with the amend box ticked over a stage that takes back all HEAD changed
            // (`--preset undone`). Ticked as a hand ticks it, so HEAD's message is asked for too (`amendTipTimer`).
            // With `again`, once that answer stands the box is unticked and ticked again: the watch begun with the
            // last answer still standing takes it down inside the page's `amendInView` change (`RepoTab.watchAmend`),
            // which a notify that binding reads would turn into a binding loop.
            page.showWip()
            acts.tickAmend()
            amendTipTimer.retick = arg === "again"
            amendTipTimer.start()
        } else if (act === "commit-face") {
            // The signing tick's tip on the commit button's face; writes what a real pointer writes (`AvatarButton`).
            page.showWip()
            wipPane.setMessage("feat: something", "")
            wipPane.signingPointedAt = true
            commitFaceTimer.start()
        } else {
            return false
        }
        return true
    }
    /// The editor's own answer, latched off its edge (`RepoPage.commitAnswered`), ends `commit` and `amend`. `empty=` /
    /// `amend=` are read off the pane at the answer — the boxes let go and the amend row with them — kept as witnesses
    /// of the write barrier this starts, and said by the completion it makes.
    Connections {
        target: acts.page
        enabled: commitAnswer.armed
        function onCommitAnswered(landed) {
            commitAnswer.answered = true
            // Completed behind the status the commit's own answer asks for, the one the watch holds
            // (`AutoActDriver.owedStatusFrom`) — not the staging's, which answers first with a status that predates
            // the commit.
            const barrier = driver.barrierWrite
            barrier.start()
            barrier.witness("landed", landed)
            barrier.witness("emptied", wipPane.subjectText === "" && wipPane.bodyText === "")
            barrier.witness("amend", page.amending)
            driver.reportAtCompletion(() => "commit_answered landed=" + driver.barrierWrite.witnessed("landed")
                                      + " empty=" + driver.barrierWrite.witnessed("emptied")
                                      + " amend=" + driver.barrierWrite.witnessed("amend"))
        }
    }
    // `commit` / `commit-refused` / `notice-over-diff`: the whole tree staged, then Commit pressed once it takes a
    // press — Commit waits while a stage press stands, until the status after it is drawn
    // (デザイン規約 §バケツごとの一覧と、ペインの分け方), as a hand pressing it would. The staging is through by then,
    // so the watch is armed again for the commit (`pressWrite`). The commit's answer completes `commit`
    // (`commitAnswer`); the bar a refusal brings down completes the other two.
    PageStage {
        id: commitAfterStage
        name: "commit_after_stage"
        order: ["committed"]
        onTriggered: {
            const op = commitAfterStage
            if (op.at("start")) {
                if (!Awaited.all("commit_after_stage", { "staged": driver.wroteAndSettled(),
                                                         "open": wipPane.commitBlock.commitEnabled }))
                    return
                op.input("committed", () => driver.pressWrite("commit", () => wipPane.pressCommit()))
                return
            }
            if (Harness.autoAct !== "commit")
                driver.barrierNotice.start()
            op.stop()
        }
    }
    readonly property QtObject commitAnswer: QtObject {
        id: commitAnswer
        readonly property bool armed: (Harness.autoAct === "commit" || Harness.autoAct === "amend")
                                      && !commitAnswer.answered
        property bool answered: false
    }
    // The row is chosen through its own signal, where a click lands — it is not there until the status arrives. Then
    // the pane's answer about this path is waited for (`DiffPane.diffSettled`).
    PageStage {
        id: embeddedTimer
        name: "wip_embedded"
        order: ["clicked"]
        property string path: ""
        onTriggered: {
            if (embeddedTimer.at("start")) {
                // No row yet is no click: the beat after asks again.
                embeddedTimer.input("clicked", () => {
                    const row = wipPane.filesWalk.rowFor("untracked", embeddedTimer.path)
                    if (!row)
                        return false
                    row.fileClicked("untracked", embeddedTimer.path, "", Qt.NoModifier)
                    return true
                })
                return
            }
            // `sha8=`: the commit a stage would point at, empty where that repository has none — the pane's two
            // sentences for this row.
            embeddedTimer.complete({
                "name": "wip_embedded_read",
                "when": () => ({ "shown": page.diffShown,
                                 "path": page.diffPath === embeddedTimer.path,
                                 "settled": diffPane.diffSettled() }),
                "report": () => "wip_embedded path=" + page.diffPath
                                + " embedded=" + diffPane.diffModel.embedded
                                + " rows=" + diffPane.view.count
                                + " sha8=" + diffPane.diffModel.embeddedSha8 })
        }
    }
    // The press has to land on rows that are on screen, so the diff is read first.
    PageStage {
        id: stalePartTimer
        name: "stale_part"
        order: ["pressed"]
        property string bucket: ""
        property string path: ""
        onTriggered: {
            if (!Awaited.all("stale_part_ready", { "shown": page.diffShown,
                                                   "loaded": !driver.diffPane.diffModel.loading }))
                return
            const pressed = stalePartTimer.input("pressed", () => {
                driver.pressWrite("stage-selection", () => {
                    // The page's own press on the diff it opened, but for bytes no read has.
                    const stale = { "fingerprint": "1", "whole": false }
                    repoTab.stageSelection(Object.assign(page.partPress(0, -1), stale))
                    return true
                })
            })
            if (!pressed)
                return
            stalePartTimer.stop()
            driver.barrierNotice.start()
        }
    }
    // Another worktree's uncommitted row read in this window, with every writing control down (`RepoPage.wipWritable`).
    // Every field is read off the output side — built from `writable`, each would go green with the disabling unwired
    // (app-ui.md §UI 自動化).
    PageStage {
        id: carriedReadTimer
        name: "carried_read"
        order: ["asked", "opened", "pointed", "walked"]
        /// The run's line, read once the step has landed: the walk's witnesses (what the pane showed before the step,
        /// and whether it moved) beside the pane as it stands.
        function line() {
            const op = carriedReadTimer
            const files = page.wipUnstaged
            // The preset's worktree holds one path staged and written again, so `files=1` and a `tally=` of one
            // are the fold (per side both would be two). `cut=`/`tip=`: the band cuts the long name, its hover
            // carries it. `lines=` goes last, past the stretch of the line the table claims
            // (`verify::contract::says`). The tally is in the order the row draws it.
            const carried = graphModel.carriedAt(page.selectedRow)
            const tally = carried !== undefined ? carried.tally : undefined
            const counts = tally ? [tally.added, tally.modified, tally.deleted,
                                    tally.renamed, tally.copied, tally.conflicted] : []
            return "carried_read worktree=" + files.carriedName
                   + " files=" + files.total
                   + " tally=" + counts.join(",")
                   + " lit=" + op.witnessed("lit")
                   + " litRows=" + op.witnessed("litRows")
                   + " cut=" + driver.carriedPane.nameCut
                   + " tip=" + driver.carriedPane.nameTipShown
                   + " stepped=" + op.witnessed("moved")
                   + " stageFile=" + driver.diffPane.stageOffered
                   + " pieces=" + driver.diffPane.piecesOffered
                   + " lines=" + op.witnessed("lines")
        }
        onTriggered: {
            const op = carriedReadTimer
            if (!Awaited.all("carried_read_ready", { "ready": acts.graphRead() }))
                return
            if (op.at("start")) {
                op.input("asked", () => acts.pressCarriedRow())
                return
            }
            if (!Awaited.all("carried_read_files", { "files": acts.carriedFilesIn() }))
                return
            if (op.at("asked")) {
                op.input("opened", () => acts.pressCarriedFile())
                return
            }
            if (!Awaited.all("carried_read_diff", { "diff": driver.diffPane.diffSettled() }))
                return
            // A cut name is whole only in its hover tip, which waits out `tipDelayMs`; a name that fits has none.
            if (op.at("opened"))
                op.input("pointed", () => {
                    driver.carriedPane.namePointedAt = true
                })
            if (!Awaited.all("carried_read_tip", {
                    "tip": !(driver.carriedPane.nameCut && !driver.carriedPane.nameTipShown) }))
                return
            if (op.at("walked")) {
                // The run ends on the file the step asked for — a pane still reading it photographs empty, and its
                // rows are built a polish after the read (`PageSettled`). A step that moved nothing — a one-file
                // worktree steps and stays — has no second read to wait for.
                op.complete({
                    "name": "carried_read_landed",
                    "when": () => ({
                        "moved": !op.witnessed("moved")
                                 || (page.diffShown && page.diffPath !== op.witnessed("leftPath")),
                        "page": PageSettled.settled(page) }),
                    "report": () => op.line() })
                return
            }
            op.input("walked", () => {
                // Read before the step below, which opens another file.
                op.witness("lines", driver.diffPane.view.count)
                // `lit=` is only the first lit row (as `file_step` reads it), so a list lighting every row still
                // passes it; `litRows=` counts them (`FileRowWalk.litRows`).
                op.witness("lit", driver.carriedPane.filesWalk.litPath() === page.diffPath)
                op.witness("litRows", driver.carriedPane.filesWalk.litRows())
                // One arrow step through the pane's own walk. Rows are found by the side their bytes are on even in
                // this one list — handed the run's name for the bucket, the walk starts from nowhere and stays put.
                op.witness("leftPath", page.diffPath)
                op.witness("moved", driver.carriedPane.filesWalk.stepFile(1, false))
            })
        }
    }
    // The same pane at rest, nothing read: `litRows=` must be 0 here, which `carried-read` cannot show. The corner is
    // claimed here too — `corner` cannot reach another worktree's pane.
    PageStage {
        id: carriedStandTimer
        name: "carried_stand"
        order: ["asked"]
        /// The first folder row's path, empty where every path is at the root. This model folds by `<run>:<path>`, so
        /// a row handed the fold key as its path says `whole:src` (`FileRowDelegate.foldKey`).
        function folderPath() {
            const view = driver.carriedPane.view
            for (let i = 0; i < view.count; i++) {
                const row = view.itemAtIndex(i)
                if (row && row.isFolder === true)
                    return row.pathText
            }
            return ""
        }
        /// `corner=` is the label's own visibility; the room it was handed would go green with the binding cut.
        function line() {
            return "carried_stand worktree=" + page.wipUnstaged.carriedName
                   + " files=" + page.wipUnstaged.total
                   + " litRows=" + driver.carriedPane.filesWalk.litRows()
                   + " reading=" + page.diffShown
                   + " corner=" + gitCorner.visible
                   + " folderPath=" + carriedStandTimer.folderPath()
                   + " room=" + Math.round(gitCorner.roomLeft)
        }
        onTriggered: {
            if (!Awaited.all("carried_stand_ready", { "ready": acts.graphRead() }))
                return
            if (carriedStandTimer.at("start")) {
                carriedStandTimer.input("asked", () => acts.pressCarriedRow())
                return
            }
            // The worktree's own files arrived and their rows built: until then nothing is lit or bare.
            if (!Awaited.all("carried_stand_files", { "files": acts.carriedFilesIn() }))
                return
            // `folderPath=` and `litRows=` are read off the rows as built (`Awaited.built`).
            carriedStandTimer.complete({
                "name": "carried_stand_rows",
                "when": () => ({
                    "rows": driver.carriedPane.view.count > 0 && Awaited.built(driver.carriedPane.view),
                    "corner": gitCorner.width > 0 }),
                "report": () => carriedStandTimer.line() })
        }
    }
    // The path card off the right-click on the diff of another worktree's file (`RepoPage.openCodeMenu`), the file
    // opened as `carried-read` opens it. The tab stands in one worktree and the file lies in the other: `theirs=` says
    // the `Absolute path` row copies the file the band over the diff names. As a word — the path itself is the
    // machine's (`AutoActDriver.pathCardLines`).
    PageStage {
        id: carriedCardTimer
        name: "carried_card"
        order: ["asked", "opened", "picked"]
        function line() {
            // Back to the spelling the page holds: the row copies the platform's.
            const copied = driver.diffRowMenu.copyCard.copied("absolute").replace(/\\/g, "/")
            return "carried_path_card worktree=" + page.carriedName
                   + " theirs=" + (copied === page.carriedPath + "/" + page.diffPath)
        }
        onTriggered: {
            const op = carriedCardTimer
            if (!Awaited.all("carried_card_ready", { "ready": acts.graphRead() }))
                return
            if (op.at("start")) {
                op.input("asked", () => acts.pressCarriedRow())
                return
            }
            if (!Awaited.all("carried_card_files", { "files": acts.carriedFilesIn() }))
                return
            if (op.at("asked")) {
                op.input("opened", () => acts.pressCarriedFile())
                return
            }
            if (!Awaited.all("carried_card_diff", { "diff": diffPane.diffSettled() }))
                return
            // With nothing selected the right-click takes the row it is on; then the card off the menu, as a hand
            // resting on its title opens it (`AppMenu.openSub`).
            if (op.at("opened"))
                op.input("picked", () => {
                    diffPane.askCodeMenu(0, diffPane.view.count - 1, 0)
                    driver.diffRowMenu.menu.openSub(driver.diffRowMenu.copyCard)
                })
            op.complete({
                "when": () => ({ "menu": driver.diffRowMenu.showing, "card": driver.diffRowMenu.copyCard.opened }),
                "report": () => [op.line()].concat(driver.pathCardLines(driver.diffRowMenu.copyCard)) })
        }
    }
    // The worktree being read taken away outside: removed, or — `:orphan` — put on a branch with no commits, its folder
    // emptied. The listing then gives it no commit to land on, and the reader lands on the one its row stood on
    // (`RepoPage.settleCarriedAfterPass`): `landed=` that commit chosen, `wip=` the pane left.
    PageStage {
        id: carriedGoneTimer
        name: "carried_gone"
        order: ["asked", "taken", "read"]
        readonly property bool orphaned: Harness.autoActArg.endsWith(":orphan")
        /// Takes the worktree away as a terminal would, and says whether it is: read off git, as a removal that could
        /// not empty the folder (a read over there holds it on Windows) has taken the worktree off the repository all
        /// the same and can not be asked for again.
        function take() {
            const at = page.carriedPath
            if (carriedGoneTimer.orphaned)
                return Harness.runGit(at, ["switch", "-q", "--discard-changes", "--orphan", "fresh"].join("\n"))
                              .startsWith("0 ")
            Harness.runGit(repoTab.repoPath, ["worktree", "remove", "--force", at].join("\n"))
            return Harness.runGit(repoTab.repoPath, ["worktree", "list", "--porcelain"].join("\n"))
                          .indexOf("worktree " + at + "\n") < 0
        }
        /// The listing read again with no commit for that worktree, and the row it had let go of.
        function gone() {
            return page.carriedPath === ""
                   && driver.worktreesModel.headOfWorktree(carriedGoneTimer.witnessed("at")) === ""
        }
        onTriggered: {
            const op = carriedGoneTimer
            if (op.at("start")) {
                if (Awaited.all("carried_gone_ready", { "ready": acts.graphRead() }))
                    op.input("asked", () => acts.pressCarriedRow())
                return
            }
            if (op.at("asked")) {
                if (!Awaited.all("carried_gone_files", { "files": acts.carriedFilesIn(),
                                                         "page": PageSettled.settled(page) }))
                    return
                op.input("taken", () => {
                    const at = page.carriedPath
                    const on = graphModel.carriedAt(page.selectedRow)
                    if (on === undefined || !carriedGoneTimer.take())
                        return false
                    op.witness("at", at)
                    op.witness("on", on.head)
                })
                return
            }
            if (op.at("taken")) {
                // Asked for each beat until it has come, as `AutoActDriver.askReplayRow` asks.
                op.input("read", () => {
                    if (carriedGoneTimer.gone())
                        return true
                    repoTab.pollNow()
                    return false
                })
                return
            }
            op.complete({
                "name": "carried_gone_landed",
                "when": () => ({ "gone": carriedGoneTimer.gone(), "page": PageSettled.settled(page),
                                 "card": page.wipShown || driver.cardSettled }),
                "report": () => "carried_gone landed=" + (page.selectedOid === op.witnessed("on"))
                                + " wip=" + page.wipShown
                                + " notice=" + page.noticeCard.open
                                + " row=" + page.selectedRow })
        }
    }
    // _PGG_AUTO_ACT=notice-link: the notice bar's place word pressed, and the panel it names coming up marked
    // (デザイン規約 §hover のツールチップ「送った先は名乗る」) — as `fetch-tip-link` presses a tip's. The panel is down
    // before the press, and `open=` is the press's own doing. `row=` is the failed row standing in the frame, on
    // screen: `push` alone has one.
    PageStage {
        id: noticeLinkTimer
        name: "notice_link"
        readonly property bool pushes: Harness.autoActArg === "push"
        order: noticeLinkTimer.pushes ? ["sent", "pressed"] : ["pressed"]
        onTriggered: {
            const op = noticeLinkTimer
            if (op.at("start") && op.pushes) {
                op.input("sent", () => driver.pressWrite("notice-link", () => {
                    page.pushNow()
                    return true
                }))
                return
            }
            if (op.at("start") || op.at("sent")) {
                if (!Awaited.all("notice_link_bar", { "bar": page.noticeCard.settled,
                                                      "write": !op.pushes || driver.wroteAndSettled() }))
                    return
                // Kept at the press: whether the panel stood before it, and whether the place word took it (the press's
                // own answer).
                const pressed = op.input("pressed", () => {
                    op.witness("openBefore", page.commandsOpen)
                    op.witness("took", page.noticeCard.pressDetailLink())
                })
                // A word that took no press ends the run on it.
                if (pressed && !op.witnessed("took"))
                    op.complete({ "when": () => ({}), "report": () => "notice_link pressed=false" })
                return
            }
            // The panel is built as it is raised (`RepoPage.commandsSeat`), so wait for it to exist.
            op.complete({
                "name": "notice_link_log",
                "when": () => ({ "log": page.commandsOpen, "pane": page.commandsPane !== null }),
                "report": () => "notice_link pressed=true before=" + op.witnessed("openBefore")
                                + " open=" + page.commandsShown
                                + " lit=" + page.commandsPane.attention
                                + " row=" + page.commandsPane.sentRowShows()
                                + " bar=" + page.noticeCard.open })
        }
    }
    // _PGG_AUTO_ACT=notice-stack: the notices nobody has read, one in front and the rest counted behind it
    // (デザイン規約 §答えの要らない報せ), and the `OK` that brings the next one forward. `stood=` / `left=` are the count
    // before and after it; the picture is of the second.
    PageStage {
        id: noticeStackTimer
        name: "notice_stack"
        order: ["read"]
        onTriggered: {
            const op = noticeStackTimer
            if (op.at("start")) {
                if (!Awaited.all("notice_stack_bar", { "bar": page.noticeCard.settled }))
                    return
                op.input("read", () => {
                    op.witness("stood", page.noticeCard.behind)
                    op.witness("front", page.noticeCard.label)
                    page.noticeCard.dismiss()
                })
                return
            }
            op.complete({
                "name": "notice_stack_next",
                "when": () => ({ "bar": page.noticeCard.settled }),
                "report": () => "notice_stack stood=" + op.witnessed("stood") + " left=" + page.noticeCard.behind
                                + " front=" + op.witnessed("front") + " then=" + page.noticeCard.label })
        }
    }
    // Another worktree's uncommitted row right-clicked through the row itself (`GraphRowDelegate.askMenu`), its menu
    // waited for up; the apply verbs then press the menu's row as a click does (`AppMenuItem.triggered`) and wait for
    // what that leaves — this tree read again, or the bar a refusal comes down in (`barrierNotice`).
    //
    // `carried-menu here:cleaned` / `here:settled`: that worktree changed outside under the menu, as a terminal would,
    // and the menu follows the reading (`CommitMenuState.standAgain`). `cleaned` takes its files away: the row goes
    // off the graph, and the menu down with it (`open=false`). `settled`, over `--preset carried-conflicted`, gives
    // up the merge stopped there: its other files keep the row, and the apply, greyed for the conflict as the menu went
    // up (`was=`), can be pressed (`held=false`).
    PageStage {
        id: carriedMenuTimer
        name: "carried_menu"
        order: ["up", "armed", "pressed"]
        property bool applying: false
        readonly property string change: Harness.autoActArg.split(":")[1] || ""
        /// The change in the graph's rows, and no stand of the menu on it still to come (`MenuLines.followDue`).
        function followed() {
            const tally = driver.tallyOfWorktree(acts.worktreeAsked)
            const there = carriedMenuTimer.change === "cleaned" ? tally === undefined
                                                                : tally !== undefined && tally.conflicted === 0
            return there && !commitMenuState.lines.followDue
        }
        /// The six tallies a row draws, in the order it draws them (`GraphModel.carriedAt`'s `tally`).
        function tally(counts) {
            return counts ? [counts.added, counts.modified, counts.deleted,
                             counts.renamed, counts.copied, counts.conflicted].join(",") : ""
        }
        onTriggered: {
            const op = carriedMenuTimer
            if (!Awaited.all("carried_menu_graph", { "graph": acts.graphRead() }))
                return
            if (op.at("changed")) {
                // The row pressed is the worktree the pane stands on, whose reading comes with this tree's: asked for
                // each beat until it has come, as `AutoActDriver.askReplayRow` asks.
                op.input("read", () => {
                    if (op.followed())
                        return true
                    repoTab.pollNow()
                    return false
                })
                return
            }
            if (op.at("read")) {
                op.complete({
                    "name": "carried_menu_followed",
                    "when": () => ({ "followed": op.followed(), "page": PageSettled.settled(page) }),
                    "report": () => "carried_menu_follow form=" + op.change
                                    + " open=" + driver.carriedMenu.visible
                                    + " was=" + op.witnessed("was")
                                    + " held=" + driver.carriedApplyItem.blocked })
                return
            }
            if (!op.at("pressed")) {
                // Asked again every beat until it stands: the row can arrive, or be rebuilt, after the first ask.
                if (op.at("start") && !op.input("up", () => {
                        if (!driver.carriedMenu.visible) {
                            const item = driver.carriedItem(acts.worktreeAsked)
                            // Through the menu key's door (`GraphRowWalk.menuFromKeys`), which stands the menu at the
                            // row: a run has no pointer, and `popup()` would put it in the window's corner.
                            if (item !== null)
                                KeyMenu.ask(item.mapToItem(null, Qt.point(0, Theme.graphRowHeight)),
                                            () => item.askMenu())
                        }
                        return driver.carriedMenu.visible
                    }))
                    return
                if (!Awaited.all("carried_menu_up", { "row": driver.carriedMenu.visible,
                                                      "menu": driver.carriedMenu.opened }))
                    return
                if (op.change !== "") {
                    op.input("changed", () => {
                        op.witness("was", driver.carriedApplyItem.blocked)
                        const args = op.change === "cleaned" ? ["clean", "-fdq"] : ["merge", "--abort"]
                        return Harness.runGit(commitMenuState.menu.carriedPath, args.join("\n")).startsWith("0 ")
                    })
                    return
                }
                if (!op.applying) {
                    // The pane behind the menu has its rows (`PageSettled`'s carried and rows terms). Read off the
                    // rows as drawn: `apply=false` is the row taken off, `held=true` greyed, `says=` why.
                    op.complete({
                        "name": "carried_menu_pane",
                        "when": () => ({ "page": PageSettled.settled(page) }),
                        "report": () => "carried_menu open=" + driver.carriedOpenItem.visible
                                        + " apply=" + driver.carriedApplyItem.visible
                                        + " held=" + driver.carriedApplyItem.blocked
                                        + " name=" + driver.carriedOpenItem.codeName
                                        + " says=" + driver.carriedApplyItem.blockedWhy })
                    return
                }
                if (op.at("up") && !op.input("armed", () => driver.beginWrite(Harness.autoAct)))
                    return
                // Pressed only where a hand could: the row there and not greyed (`AppMenuItem.blocked`).
                const pressed = op.input("pressed", () => {
                    const row = driver.carriedApplyItem
                    return driver.inputWent(row.visible && !row.blocked && (row.triggered(), true))
                })
                if (pressed && Harness.autoAct === "carried-apply-refused") {
                    op.stop()
                    driver.barrierNotice.start()
                }
                return
            }
            // `here=` is this tree's own row after the apply, `there=` the row the work came from — still drawn, with
            // what it had.
            op.complete({
                "name": "carried_menu_landing",
                "when": () => ({
                    "written": driver.wroteAndSettled(),
                    "notice": !(page.noticeCard.open && !page.noticeCard.settled) }),
                "report": () => "carried_apply notice=" + page.noticeCard.open
                                + " here=" + [graphPane.view.wipAdded, graphPane.view.wipModified,
                                              graphPane.view.wipDeleted, graphPane.view.wipRenamed,
                                              graphPane.view.wipCopied, graphPane.view.wipConflicted].join(",")
                                + " there=" + op.tally(driver.tallyOfWorktree(Harness.autoActArg))
                                + " conflicts=" + worktree.conflictCount })
        }
    }
    // The lanes the uncommitted row leashes, in the delegate's own draw tokens — one lane and two barely differ in a
    // picture. Waits for that row to lead the graph (`graphTopKind`): `finishCount` moving alone can still have a
    // commit on top. A tree with no merge standing gives `O0.0`. `--preset conflict-ours` is the other real case:
    // `status` is empty, yet the row stands with the same two lanes — `O0.0` there, or no row, is a clean tree
    // dropping the row.
    PageStage {
        id: wipLanesTimer
        name: "wip_lanes"
        onTriggered: wipLanesTimer.complete({
            "name": "wip_lanes_ready",
            "when": () => ({ "ready": !(driver.graphTopKind() !== "wip") }),
            "report": () => "wip_lanes geometry=" + graphModel.geometryAt(0) + " lanes=" + graphModel.maxLanes })
    }
    // Waits for HEAD's author and the identity; until both arrive the offer to take the authorship over, and the face
    // stacked for it, are not in the picture. `differs=true` wants a HEAD authored by someone other than the identity
    // (`--preset authorship`). The argument is `[kept|ticked][:<width>|:min]`: `ticked` ticks the author's box too,
    // once it stands, and a width sets the right pane's, as `readRowAt` does (`min` = its floor). The report says what
    // the commit button makes of it: `kept=` the kept author's face stacked over the committer's
    // (`WipCommitBlock.phraseKeptFace`), `reset=` the chip naming `--reset-author`.
    PageStage {
        id: amendAuthorTimer
        name: "amend_author"
        onTriggered: {
            if (Harness.autoActArg.split(":")[0] === "ticked" && !amendAuthorTimer.at("ticked")) {
                if (Awaited.all("amend_author_offered", { "offered": wipPane.authorOffered }))
                    amendAuthorTimer.input("ticked", () => {
                        wipPane.setResetAuthorChecked(true)
                        return wipPane.resetAuthor
                    })
                return
            }
            amendAuthorTimer.complete({
                "name": "amend_author_ready",
                "when": () => ({ "ready": !(repoTab.headAuthorName === ""), "identity": repoTab.identityRead }),
                "report": () => "amend_author differs=" + repoTab.headAuthorDiffers + " name=" + repoTab.headAuthorName
                                + " ticked=" + wipPane.resetAuthor + " kept=" + (wipPane.commitKeptFace >= 0)
                                + " reset=" + wipPane.commitHead.endsWith("--reset-author") })
        }
    }
    // The write out and nothing moved: the run's git holds the commit until the app is on its way out
    // (`verify::run::slow_git_for`), so the page stands with the write out and HEAD unmoved for the picture as for the
    // report, both read at the completion. The run moves on without waiting the write out, said out loud.
    PageStage {
        id: halfDuringTimer
        name: "half_during"
        order: ["let"]
        onTriggered: {
            const op = halfDuringTimer
            if (op.at("start")) {
                if (!Awaited.all("half_during_out", { "out": repoTab.writeWatchStage() === "held" }))
                    return
                op.input("let", () => driver.letWriteGo())
                return
            }
            op.complete({
                "name": "half_during_ready",
                "when": () => ({ "out": repoTab.writeWatchStage() === "held" }),
                "report": () => "wip_half stage=during busy=" + (repoTab.busyCount > 0)
                                + " moved=" + (worktree.headOid !== driver.act.witnessed("headBefore"))
                                + " wipRow=" + graphModel.wipRow
                                + " rows=" + unstagedModel.total })
        }
    }
    // The far side: the write settled, the graph holding the new HEAD, and the row drawn again above it.
    PageStage {
        id: halfSettledTimer
        name: "half_settled"
        onTriggered: halfSettledTimer.complete({
            "name": "half_settled_ready",
            "when": () => ({
                "ready": driver.wroteAndSettled() && acts.headLandedFrom(driver.act.witnessed("headBefore"))
                    && graphModel.wipRow }),
            "report": () => "wip_half stage=after busy=false"
                            + " moved=" + (worktree.headOid !== driver.act.witnessed("headBefore"))
                            + " wipRow=" + graphModel.wipRow
                            + " rows=" + unstagedModel.total })
    }
    // Waits for HEAD's author, before which there is no offer to tick.
    PageStage {
        id: resetAuthorTimer
        name: "reset_author"
        order: ["committed"]
        onTriggered: {
            if (!Awaited.all("reset_author_ready", { "ready": !(repoTab.headAuthorName === "") }))
                return
            // HEAD's author as the commit below finds it.
            resetAuthorTimer.say(() => "head_author differs=" + repoTab.headAuthorDiffers
                                        + " name=" + repoTab.headAuthorName)
            const committed = resetAuthorTimer.input("committed", () => {
                wipPane.setResetAuthorChecked(true)
                wipPane.setMessage(Harness.autoActArg, "")
                // A deferred run: nothing raises its barrier, so the commit is sent and waited out here — off HEAD as
                // the commit finds it, read at the press itself (`resetAuthorLandedTimer`).
                resetAuthorTimer.witness("headBefore", worktree.headOid)
                driver.pressCommitNow("commit")
            })
            if (!committed)
                return
            resetAuthorTimer.stop()
            resetAuthorLandedTimer.start()
        }
    }
    // Past the write barrier: the amend answers before the rebuild, so the barrier frames the replaced commit. The
    // edge is the graph holding the new HEAD — not the old one going, which a stash on top keeps drawn. Where the
    // selection lands differs by repository, so the pane is waited for and `shown=` says whose author is pictured.
    PageStage {
        id: resetAuthorLandedTimer
        name: "reset_author_landed"
        onTriggered: resetAuthorLandedTimer.complete({
            "name": "reset_author_landed_ready",
            "when": () => ({
                "ready": driver.wroteAndSettled() && acts.headLandedFrom(resetAuthorTimer.witnessed("headBefore"))
                    && driver.cardSettled }),
            "report": () => "reset_author was=" + resetAuthorTimer.witnessed("headBefore").substring(0, 8)
                            + " head=" + worktree.headOid.substring(0, 8)
                            + " shown=" + detailsModel.shaHex.substring(0, 8)
                            + " author=" + detailsModel.authorName
                            + " committer=" + detailsModel.committerName })
    }
    // What stands beside the exit card (デザイン規約 §進行中の操作から出る): a stopped rebase, pick or revert hides the
    // message boxes and the commit button, a stopped merge keeps them — its `--continue` is that button. Read off the
    // drawn items (an item's `visible` is false under a hidden parent), once the card stands on the worktree face.
    PageStage {
        id: opExitTimer
        name: "op_exit"
        onTriggered: opExitTimer.complete({
            "name": "op_exit_ready",
            "when": () => ({ "ready": !(!page.wipShown || !wipPane.offersOpExit("--abort")) }),
            "report": () => "op_exit card=" + wipPane.offersOpExit("--abort")
                            + " box=" + wipPane.commitBlock.messageSeat.visible
                            + " button=" + wipPane.commitBlock.commitSeat.visible
                            + " op=" + worktree.opText })
    }
    // The row is read once the status has landed and HEAD is known (the row stands only over a commit), and — after a
    // merge this verb pressed — once that merge's stop has reached the pane: the tick has to have met it.
    PageStage {
        id: amendRowTimer
        name: "amend_row"
        /// The branch this run merged to stop on, `""` for a run that reads the tree as it opened.
        property string merged: ""
        onTriggered: amendRowTimer.complete({
            "name": "amend_row_ready",
            "when": () => ({ "ready": !(!worktree.loaded || !worktree.headKnown),
                             "page": PageSettled.settled(page),
                             "merged": !(amendRowTimer.merged !== "" && !worktree.opMerging) }),
            "report": () => "amend_row shown=" + wipPane.commitBlock.amendRowShown
                            + " barred=" + wipPane.commitBlock.amendBarred
                            + " op=" + worktree.opText
                            + " ticked=" + wipPane.commitBlock.amendChecked
                            + " amending=" + page.amending })
    }
    // Two things land apart: HEAD's message into the box and git's answer about the amend. The pointer goes on once
    // the message is in, and the tip comes up only on a button that refuses — git's answer is what greys it, and the
    // run waits on the tip, never on the answer it reports (`empties=` is read, not waited for). The tip's own words
    // are read too: a refusal for anything else names that instead.
    // `again` (`retick`): the first answer standing, the box is unticked — which lets HEAD's words go — and, the amend
    // out of view, ticked again; the run then waits on the watch's new answer as well as the tip, since the tip of the
    // first can still stand. `watching=` is the amend back in view as the second tick went in.
    PageStage {
        id: amendTipTimer
        name: "amend_tip"
        /// Untick and tick the box again once the first answer stands (`amend-tip again`).
        property bool retick: false
        onTriggered: {
            if (!Awaited.all("amend_tip_ready", { "ready": amendTipTimer.at("unticked")
                                                           || !(wipPane.subjectText === "") }))
                return
            if (amendTipTimer.at("start"))
                amendTipTimer.input("pointed", () => {
                    wipPane.pointAtCommit = true
                })
            if (amendTipTimer.retick && !amendTipTimer.at("reticked")) {
                if (amendTipTimer.at("pointed")) {
                    if (Awaited.all("amend_tip_first", { "answered": repoTab.amendEmpties, "tip": Tips.box.visible }))
                        amendTipTimer.input("unticked", () => {
                            wipPane.setAmendChecked(false)
                            page.amendToggled(false)
                        })
                } else if (amendTipTimer.at("unticked")) {
                    if (Awaited.all("amend_tip_out", { "out": !page.amendInView }))
                        amendTipTimer.input("reticked", () => {
                            acts.tickAmend()
                            amendTipTimer.witness("watching", page.amendInView)
                        })
                }
                return
            }
            amendTipTimer.complete({
                "name": "amend_tip_shown",
                "when": () => amendTipTimer.retick ? { "tip": Tips.box.visible, "answered": repoTab.amendEmpties }
                                                   : { "tip": Tips.box.visible },
                "report": () => "amend_tip empties=" + repoTab.amendEmpties
                                + " enabled=" + wipPane.commitBlock.commitEnabled
                                + " tip=" + Tips.box.visible
                                + (amendTipTimer.retick ? " watching=" + amendTipTimer.witnessed("watching") : "")
                                + " why=" + Tips.box.text })
        }
    }
    // The tick's tip comes out on the shared delay, so the setting being on is not yet the tip being up. `tip=` is the
    // window's box standing on the tick (`TipAsk.shown`), pictured in overlay.png. Only a tree that signs shows the
    // tick: `--preset signed`.
    PageStage {
        id: commitFaceTimer
        name: "commit_face"
        onTriggered: commitFaceTimer.complete({
            "name": "commit_face_ready",
            "when": () => ({ "ready": wipPane.signingTipShown }),
            "report": () => "commit_face signs=" + repoTab.signsCommits + " tip=" + wipPane.signingTipShown })
    }
    // The band's Stash button, pressed until it takes: it is down while the opening fetch keeps the tab busy, and
    // until what the fetch left is read again (`BandStashButton.enabled`). The row that has to go is read here, once
    // the worktree row leads — it can arrive after the graph's first pass (a stopped merge), and read earlier the verb
    // would wait on the newest commit.
    PageStage {
        id: stashPressTimer
        name: "stash_press"
        order: ["pressed"]
        /// `stash-lands`: pressed from the worktree row with its pane open, taken here so the row is there.
        property bool fromWip: false
        onTriggered: {
            if (!Awaited.all("stash_press_ready", { "wip": driver.graphTopKind() === "wip",
                                                    "band": page.pageBand !== null }))
                return
            const pressed = stashPressTimer.input("pressed", () => {
                const going = graphModel.keyAt(0)
                if (stashPressTimer.fromWip) {
                    graphPane.setCurrentRow(0)
                    page.showWip()
                }
                if (!driver.inputWent(page.pageBand.stashNow()))
                    return false
                driver.awaitGraphGone(going)
                return true
            })
            if (pressed)
                stashPressTimer.stop()
        }
    }
    // Two waits: the write lands, then HEAD's own message comes back — only the new commit can say the empty box
    // committed the merge's words.
    PageStage {
        id: mergeCommitTimer
        name: "merge_commit"
        order: ["asked"]
        property string wanted: ""
        property bool typed: false
        property string headWas: ""
        onTriggered: {
            const op = mergeCommitTimer
            // The graph holding the commit, checked against the id HEAD moved from: refs and the walk arrive behind
            // the write and each other, so the old tip would pass.
            if (!Awaited.all("merge_commit_ready", { "ready": driver.wroteAndSettled(),
                                                     "page": PageSettled.settled(page),
                                                     "head": worktree.headKnown && acts.headLandedFrom(op.headWas)
                                                             && driver.graphTopKind() !== "wip" }))
                return
            if (op.at("start")) {
                op.input("asked", () => {
                    // HEAD's message answers so far, as it is asked for again.
                    op.witness("seenHead", repoTab.headMessageSeq)
                    repoTab.requestHeadMessage()
                })
                return
            }
            op.complete({
                "name": "merge_commit_answered",
                "when": () => ({ "answered": repoTab.headMessageSeq !== op.witnessed("seenHead") }),
                "report": () => driver.verbReport().concat([
                    "merge_committed merging=" + worktree.opStanding
                    + " kept=" + (op.wanted !== "" && repoTab.headSubject === op.wanted)
                    + " typed=" + op.typed
                    + " head=" + repoTab.headSubject]) })
        }
    }
}
