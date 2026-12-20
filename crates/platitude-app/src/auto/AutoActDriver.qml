pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import platitude
import platitude.ui
import platitude.ui.hover

/// _PGG_AUTO_ACT runs one operation — a write, or a surface left standing for the overlay shot — through the code
/// path a click takes, so the wiring can be proven headlessly. `PageHarness` builds this only when a verb was given.
// `Item` because `QtObject` has no default property to hold the timers below.
Item {
    id: driver

    property Item page

    property RepoTab repoTab
    property WorktreeModel worktree
    property GraphModel graphModel
    property DetailsModel detailsModel
    property NavSectionModel branchesModel
    property NavSectionModel remotesModel
    property NavSectionModel unstagedModel
    /// The worktrees (WORKTREES).
    property NavSectionModel worktreesModel
    property NavSectionModel stashesModel
    property NavSectionModel tagsModel

    property GraphPane graphPane
    property SidebarPane sidebarPane
    property DetailsPane detailsPane
    property DiffPane diffPane
    property WipPane wipPane
    property CarriedPane carriedPane
    property RebasePlanPane planPane
    property GitVersionCorner gitCorner

    property AppMenu refMenu
    /// The cards the ref menu's rows hang behind. A verb photographing a row opens its card first
    /// (`refMenu.openSub`): the row answers either way, but the picture should show the card a reader sees.
    property AppMenu refBranchCard
    property AppMenu refTagCard
    property AppMenuItem refDeleteItem
    property AppMenuItem refUpstreamItem
    property AppMenuItem refStashDropItem
    property AppMenuItem refSwitchItem
    property AppMenuItem refPullItem
    property AppMenuItem refRebaseItem
    property AppMenuItem refPushTagItem
    property AppMenuItem refTagHereItem
    property AppMenuItem refTagDeleteItem
    property AppMenuItem refRemoteTagDeleteItem
    property AppMenuItem refTagBothDeleteItem
    property RefRowMenu refRowMenu
    property FileRowMenu fileRowMenu
    property AppMenu fileMenu
    property AppMenuItem fileDiscardItem
    property DiffRowMenu diffRowMenu
    /// What reached the clipboard, which the clipboard itself will not say (`ClipboardHelper.lastCopied`).
    property ClipboardHelper clipboard
    property CommitMenuState commitMenuState
    /// The graph row's menus, whole.
    property CommitRowMenu commitRowMenu
    property AppMenu commitMenu
    property AppMenu stashMenu
    property AppMenuItem squashCommitItem
    property AppMenuItem dropCommitItem
    property AppMenuItem tagHereCommitItem
    property AppMenuItem stashDeleteItem
    /// The menu on another worktree's uncommitted row and its two rows (`CommitRowMenu.carriedRowMenu`).
    property AppMenu carriedMenu
    property AppMenuItem carriedOpenItem
    property AppMenuItem carriedApplyItem
    property AppMenu resetMenu
    property AppMenu commitBranchCard
    property AppMenu commitTagCard
    property AppMenuItem commitDeleteItem
    property AppMenuItem switchCommitItem
    property AppMenuItem pullCommitItem
    property AppMenuItem softResetItem
    property AppMenuItem mixedResetItem
    property AppMenuItem hardResetItem
    property PublishFlow publishFlow
    property UpstreamFlow upstreamFlow
    property RemoteDialog remoteDialog
    property AppMenu remoteMenu
    /// The REMOTES row's menu and the one on a commit's changed file, whole.
    property RemoteRowMenu remoteRowMenu
    property CommitFileMenu commitFileMenu
    /// The WORKTREE card in each of the two menus that carry it: the ref menu and the graph row's, on every row with a
    /// commit.
    property RefWorktreeMenu refWorktreeCard
    property RefWorktreeMenu commitWorktreeCard
    /// The ref menu's GITHUB card, whose links a menu that stopped applying greys (`menu-follow`'s `links=`).
    property GitHubMenu refGithubCard
    /// The two rows that make a worktree, on each of those two cards (`AutoActWorktreeVerbs`).
    property AppMenuItem refWorktreeHereItem
    property AppMenuItem refWorktreeAddItem
    property AppMenuItem commitWorktreeHereItem
    property AppMenuItem commitWorktreeAddItem
    property RefListPopup refList
    property CommitHoverCard rowCard
    property RowHoverHost rowHost

    /// The details card has caught up with a real selection. The sha comparison alone is vacuously true while
    /// nothing is selected — a sampler copying it without the first half photographs a stale card.
    readonly property bool cardSettled: page.selectedOid !== "" && detailsModel.shaHex === page.selectedOid

    /// Opens the folded folders the remote row `name` is hidden under in REMOTES as it is laid out now, outermost first
    /// (`NavSectionModel.foldsOver`): a remote's root starts closed, and a filter groups the rows another way.
    function openFoldsOver(name) {
        for (const folder of driver.remotesModel.foldsOver(name))
            driver.remotesModel.toggleFolder(folder)
    }

    /// The graph row another worktree's uncommitted work stands on, or -1 while the graph holds none of it.
    /// Asked of the model by the worktree's name (`GraphModel.carriedAt`): a row off screen has no delegate, and the
    /// runs name a worktree by its name, not its path.
    function rowOfWorktree(name) {
        for (let row = 0; row < graphModel.rowTotal; row++) {
            const carried = graphModel.carriedAt(row)
            if (carried !== undefined && carried.name === name)
                return row
        }
        return -1
    }
    /// That row's six tallies (`GraphModel.carriedAt`), undefined while the graph holds none of it.
    function tallyOfWorktree(name) {
        const carried = graphModel.carriedAt(driver.rowOfWorktree(name))
        return carried !== undefined ? carried.tally : undefined
    }
    /// That row's delegate, laid out — null while the graph holds none of it or the view has not built the row.
    function carriedItem(name) {
        const row = driver.rowOfWorktree(name)
        return row < 0 ? null : graphPane.view.itemAtIndex(row)
    }
    /// How many rows draw themselves chosen, counted to a little past `last` (the last row pressed or stood on) so a
    /// row lit that should not be is counted too.
    function litRowsTo(last) {
        let lit = 0
        for (let i = 0; i < Math.min(graphModel.rowTotal, last + 3); i++) {
            const item = graphPane.view.itemAtIndex(i)
            if (item && item.selected)
                lit++
        }
        return lit
    }
    /// Whether the window's tip stands clear of its target sideways — beside the row rather than over the rows
    /// above and below it (規約 §hover のツールチップ「行の的は、行の横に立つ」). Read off the instance's drawn seat, not the rule.
    function tipAside(tip) {
        const at = tip.parent
        if (at === null || !tip.visible)
            return false
        return tip.x + tip.width <= 0 || tip.x >= at.width
    }
    /// Asks for the line-ending card of the file row `path` names (`[<bucket>:]<path>`) as a hand on its mark asks
    /// (`WipPane.pointEol`), and answers whether the card is up.
    function pointEolCard(path) {
        wipPane.pointEol(path)
        return wipPane.eolCardOpen
    }
    /// Ticks the amend box without the request for HEAD's message a hand's tick makes (`RepoPage.amendToggled`): for a
    /// run that supplies its own message, which HEAD's would land on top of.
    function tickAmendQuietly() {
        wipPane.setAmendChecked(true)
        page.amending = true
    }
    /// Forces a menu row's tooltip through the property the real hover writes (`AppMenuItem.tipForced`), and says
    /// whether it stands where a hand's would: up, beside the row. One that came out before the menu stood where the
    /// hand would have raised it keeps the seat read off the row then (`TipSeat.targetAt`), so it is taken down
    /// to come out again. True at once for a row that `wants` none.
    // reach(press)
    function rowTipStood(row, wants) {
        const tip = Tips.box
        if (row.tipForced && tip.visible && !driver.tipAside(tip)) {
            row.tipForced = false
            return false
        }
        row.tipForced = wants
        return !wants || (row.tip.shown && driver.tipAside(tip))
    }
    // A menu row's words take their widths from a `RowLayout` on polish, so a cut name (`AppMenuItem.nameCut`) read in
    // the beat its card opens answers for the row before that layout ran — whole, as if it fit. Under load the
    // sampler's beat lands there. A reading waits for a polish pass begun after the first time `op` asks for a card in
    // its stage (`StageTimer.laidOutSince`).
    /// The card last asked about, and a serial that moves with it: a card asked about after another starts a wait of
    /// its own.
    property var askedCard: null
    property int askedCardSerial: 0
    /// Whether `card`'s rows have been laid out since `op` first asked about it: false until a polish pass begun after
    /// the ask.
    // reach(beat)
    function cardLaidOut(op, card) {
        if (driver.askedCard !== card) {
            driver.askedCard = card
            driver.askedCardSerial++
        }
        return op.laidOutSince("card_laid_out#" + driver.askedCardSerial)
    }
    /// Where a TAG card's rows reach, in the one report line both entrances' verbs say it with
    /// (`AutoActRefVerbs.reachWords`).
    function tagReachWords(card) {
        return refVerbs.reachWords(card)
    }
    /// What a path card stands on (`CopyPathMenu`), in the lines its three entrances' verbs say it with
    /// (`file-path-card` / `commit-path-card` / `diff-path-card`, and `carried-path-card` on another worktree's
    /// diff): whether it opened, and each row on show with what its press puts on the clipboard — by the form the row
    /// names, so a row copying another row's form reads wrong.
    /// The absolute path is the machine's own, so it goes on a line of its own that nothing judges.
    function pathCardLines(card) {
        const rows = []
        let absolute = ""
        for (let i = 0; i < card.count; i++) {
            const row = card.itemAt(i)
            if (!row || !row.present)
                continue
            const copied = JSON.stringify(card.copied(row.form))
            if (row.form === "absolute")
                absolute = copied
            rows.push(row.form === "absolute" ? row.words : row.words + "=" + copied)
        }
        return ["path_card opened=" + card.opened + " rows=[" + rows.join("|") + "]",
                "path_card_absolute " + absolute]
    }

    /// How far down a diff's reader is taken before the rebuild (`keep-place`) or the colour swap (`colour-place`);
    /// both are judged on getting exactly this back.
    readonly property real readY: 400
    // The diff's reach as one string (measured, drawn, widest row), held until it stands across a polish pass:
    // delegates are built a layout after the jump, and a `Text` answers at the family's advance until its fallback
    // font resolves (`DiffTextMetrics`). The row is in it so a width filed under the wrong row shows as movement.
    function diffReach() {
        return Math.round(diffPane.codeMeasured) + "," + Math.round(diffPane.codeDrawn)
                + "," + diffPane.codeWidestRow
    }
    /// Reads the branch's tip — or, on no branch, the top row, by its row: an uncommitted row names no commit.
    function readBranchTip() {
        if (worktree.branchOid !== "")
            page.activateRow(worktree.branchOid)
        else
            page.activateRow(graphModel.oidAt(0), 0)
    }
    /// A details argument, `[<row>][:<width>]`: reads the commit on that graph row (row 0 when it is left out), the
    /// pane at that width — `min` asks for nothing, which the split view holds at the pane's floor.
    function readRowAt(arg) {
        const widthAt = arg.indexOf(":")
        const row = Number(widthAt >= 0 ? arg.substring(0, widthAt) : arg)
        page.activateRow(graphModel.oidAt(row), row)
        if (widthAt >= 0) {
            const width = arg.substring(widthAt + 1)
            page.setDetailsWidth(width === "min" ? 0 : Number(width))
        }
    }

    /// The page starts this once its models are attached: a verb run before them would act on a repository nothing
    /// has read yet.
    function begin() {
        autoActTimer.start()
    }
    /// The page's operation that claims the run and dispatches the verb (`autoActTimer`): the one a verb completing in
    /// the dispatching turn completes from.
    readonly property alias act: autoActTimer

    /// The report of a verb whose completion one of the barriers below makes (`dispatchFinished`, `barrierWrite`,
    /// `barrierNotice`): handed over unread as the verb dispatches or presses, and read by whichever operation
    /// completes — once the completion's hold has passed (`CompletionRoute`). Handed once.
    property var owedReport: null
    // reach(beat, press; 0=read)
    function reportAtCompletion(report) {
        if (driver.owedReport !== null) {
            Awaited.breach(autoActTimer, "handed a second report for the completion")
            return
        }
        driver.owedReport = report
    }
    /// The lines of `owedReport`, for a completing operation's report to read with its own.
    // reach(read)
    function verbReport() {
        if (driver.owedReport === null)
            return []
        const answer = driver.owedReport()
        return Array.isArray(answer) ? answer : [answer]
    }

    // A read-only verb completes on a rendered surface. A write also waits out its own answer: its request leaving
    // this item says nothing about the repository.
    property bool completionDeferred: false
    property bool writeExpected: false
    /// Whether this run's picture is of the page the status behind its write leaves
    /// (`AutoActCompletion.owesStatus`).
    property bool statusOwed: false
    /// The report of HEAD the owed status is read from: the run's own answer's (`RepoTab.watchedAnswer`), 0 until
    /// there is one — `commit`'s is the commit's, the watch armed again for it once the staging is through
    /// (`AutoActWipVerbs`' `commitAfterStage`). A report number, not a count: a status counted before the write cannot
    /// reach it, and the poll's own tick moves a count too.
    function owedStatusFrom() {
        const answer = repoTab.watchedAnswer()
        return answer ? answer.headSeq : 0
    }
    /// Whether everything a [`statusOwed`] run waits for is in: the status its write asked for, the graph holding
    /// where it put HEAD, and the page that pair leaves behind.
    ///
    /// The graph is waited on the row, not a pass: a pass finishes for work nobody here asked for, and the rebuild
    /// is skipped where nothing moved. `PageSettled` asks for that row only where the reader lands on what the write
    /// made.
    function owedStatusLanded() {
        const from = driver.owedStatusFrom()
        return from !== 0
            && worktree.statusSeq >= from
            && graphModel.rowOf(worktree.headOid) >= 0
            && PageSettled.settled(page)
    }
    /// The worktree row this run's write takes out of its bucket, as `<bucket>:<path>` — or "" for the verbs the
    /// write barrier alone answers for. The write barrier already has the model re-read (the tab lets the write go
    /// behind the models' drains, `RepoTab::settle_heard`), but a settle also comes for a write git refused (one whose
    /// re-read failed settles at the next read that lands, `SessionEvent::WriteUnseen`): the row leaving is what says
    /// this write landed — a refusal leaves it for the watchdog to diagnose, a failed re-read until the next read. Read
    /// off the row (verify-ui verbs.md「は着地まで待って撮る」), not a counter: a counter also moves for statuses
    /// nobody here asked for.
    property string treeGoneRow: ""
    /// The graph row this run's write takes off the graph, by its key (`GraphModel.keyAt` — a stash's commit, or
    /// this window's uncommitted row), or undefined for the verbs the write barrier alone answers for.
    /// Until the row is gone from the model, rows can wear each other's marks (a popped stash's box on the
    /// worktree row); a pass counter would also move for passes nobody here asked for. The write barrier's settle
    /// is no proof the row went: it also comes for a refused write and a failed re-read (see `treeGoneRow`).
    ///
    /// **Stash verbs only as it stands**: `graphBarrier` also holds for the stash total moving, so a non-stash write
    /// that set this would wait out the watchdog. Widen the barrier before pointing a new verb at it.
    property var graphGoneKey: undefined
    /// How many entries the stash list held before that write. The list is read after the rebuild, so a shot taken
    /// when the graph settles can frame a sidebar still counting the old entries.
    property int stashTotalBefore: -1
    /// The name the newest stash carried before this run's write, or "" for a run that asks nothing of it: what a
    /// pop that lands puts in the empty commit box. `back=` says whether it is there — true for a pop, false for a
    /// drop or a pop turned down.
    property string stashNameBefore: ""

    // What a verb hands the barriers that finish its run — each the condition a barrier starts on, named once
    // where the verb knows it (in its dispatch or its press).
    // reach(beat, press)
    function awaitTreeGone(row) {
        driver.treeGoneRow = row
    }
    // reach(beat, press)
    function awaitGraphGone(key) {
        driver.graphGoneKey = key
    }
    /// Ahead of the press: the entry is gone by the time the write answers.
    // reach(beat, press)
    function keepStashName() {
        driver.stashNameBefore = driver.stashLabel()
    }
    /// The verb completes from an operation of its own: the dispatch hands it no completion.
    // reach(beat, press)
    function deferCompletion() {
        driver.completionDeferred = true
    }
    /// The notice barrier's line says `plan=` too.
    // reach(beat, press)
    function noticeSaysPlan() {
        noticeBarrier.saysPlan = true
    }
    /// The acts that name rows of the WIP lists — run only once those rows are walkable (`fileRowsTimer`).
    readonly property var fileRowActs: [
        "stage-many", "stage-many-go", "discard-many", "discard-many-go",
        "file-menu", "file-menu-untracked", "file-menu-staged", "file-menu-conflict", "file-path-card",
        "stash-file", "stash-blocked-tip",
        "take-side-ours", "take-side-theirs", "open-mergetool",
        "discard-file", "discard-file-go", "delete-file", "delete-file-go",
        "discard-staged", "discard-staged-go"
    ]

    // reach(beat)
    function prepareCompletion(act) {
        driver.completionDeferred = completion.defersCompletion(act)
        driver.writeExpected = completion.isWriteAct(act)
        driver.statusOwed = completion.owesStatus(act)
        // Armed before the dispatch, which is itself the press for a verb that writes inside `run()`. A verb that
        // presses later from a sampler re-arms there (`pressWrite`) — allowed over a watch that caught nothing.
        driver.beginWrite(act)
        driver.treeGoneRow = ""
        driver.graphGoneKey = undefined
        driver.stashTotalBefore = stashesModel.total
        driver.stashNameBefore = ""
        driver.owedReport = null
    }

    /// The name somebody gave the newest stash entry, out of the reflog subject git wrote — empty for git's own
    /// `WIP on …` (`stash::label_in`).
    function stashLabel() {
        return GitFacts.stashLabel(stashesModel.nameAt(0))
    }

    function stashCameBack() {
        return driver.stashNameBefore !== "" && wipPane.subjectText === driver.stashNameBefore
    }

    /// What the graph's leading row is, for the runs that are about the mark it wears — the row's own key
    /// (`GraphModel.keyAt`).
    function graphTopKind() {
        const key = graphModel.keyAt(0)
        if (key === undefined)
            return "none"
        if (key.kind === "here")
            return "wip"
        if (key.kind === "worktree")
            return "carried"
        return graphModel.stashRefOf(key.oid) !== "" ? "stash" : "commit"
    }

    /// The row a word names in the rename's remote chooser while it offers its three answers
    /// (`RenameCarryFlow.answers`): `replace` makes one name and takes the other away, `add` leaves the other, `leave`
    /// writes nothing.
    function carryChoiceIndex(word) {
        return word === "replace" ? 0 : word === "add" ? 1 : word === "leave" ? 2 : -1
    }
    /// What that bar is saying, for the two runs that raise it. Read off the control and the bar, not the flow that
    /// dressed them, so a pick that never reached the form answers `shown=false`. `pick=` says which dressing was
    /// expected: one of the three answers', or `gone`, the bar turned by its old remote branch leaving.
    function carryWords(kind, pick) {
        const field = driver.graphPane.askForm ? driver.graphPane.askForm.pick : null
        return "rename_carry kind=" + kind
            + " rows=" + (field ? field.count : -1)
            + " pick=" + (pick === "" ? "none" : pick)
            + " shown=" + Boolean(field && field.wanted !== "")
            + " answerable=" + driver.graphPane.askAnswerable
            + " hold=" + driver.graphPane.askHold
            + " neutral=" + driver.graphPane.askNeutral
            // Read off the bar: the pill's word follows the chooser, and a binding that stopped would show here.
            + " pill=" + driver.graphPane.askCard.accept
            // The rows the chooser lists but will not take (`AppCombo.refusedRows`), said only where there are any.
            + (driver.carryRefused() > 0 ? " refused=" + driver.carryRefused() : "")
    }
    /// How many of that chooser's rows it will not take, read off the field: the rows it lists that it refuses.
    function carryRefused() {
        const field = driver.graphPane.askForm ? driver.graphPane.askForm.pick : null
        if (!field)
            return 0
        let refused = 0
        for (let i = 0; i < field.count; i++)
            refused += field.refuses(i) ? 1 : 0
        return refused
    }

    /// The end of a verb's dispatch, in the beat of `op` — the operation that dispatched it (`act`, or the one that
    /// waited out its rows): a verb that owns no completion completes here on the report it handed over
    /// (`reportAtCompletion`) — what it set going (the row it selected being read) is the page's, and the completion's
    /// hold waits the page out before the report is read — or a write verb's barrier takes over. A verb that left an
    /// operation of the page's going owns its completion and is not on the list that says so
    /// (`AutoActCompletion.defersCompletion`): completed here, its pictures would be of the page before it acted.
    // reach(beat)
    function dispatchFinished(op) {
        // Completed in the dispatch itself (`act.complete`).
        if (op.at("complete"))
            return
        // A press the dispatch made by itself goes in on the arm it was given (`prepareCompletion`), past the question
        // `pressWrite` puts to every other.
        if (!WriteContract.taken(repoTab))
            return
        if (driver.completionDeferred)
            return
        if (driver.writeExpected) {
            writeBarrier.start()
            return
        }
        const going = Awaited.besides(op)
        if (going.length > 0) {
            Awaited.breach(op, "completes at the dispatch with " + going.join(",")
                               + " going, which `AutoActCompletion.defersCompletion` does not name")
            return
        }
        // Nothing of the verb's own to stand on at the completion but the page, which the route holds for.
        op.complete({ "when": () => ({}), "report": () => driver.verbReport() })
    }

    /// Sweeps a selection from nine starts, three across an empty stretch by three down it, each a share of its size,
    /// and answers what each came to, in order. `sweep(x, y)` clears the board, sweeps from there and answers what it
    /// reads: read once at the end, the board is the last start's alone, and one start in the middle hides an edge
    /// that does not answer.
    // reach(press; 1=press)
    function sweepStarts(across, sweep) {
        const swept = []
        for (const x of across) {
            for (const y of [0.05, 0.5, 0.95])
                swept.push(sweep(x, y))
        }
        return swept
    }

    /// **The one way a page verb makes a write**, on this page's tab, as the contract says it (`WriteContract.press`):
    /// `what` names the press for the lines a failure and a watchdog leave; `press` is the product's own input path,
    /// answering `true` where it took the input. Answers the same. A write another model sends (a plan's run, a
    /// restore) goes through here too: its id reaches the watch a drain later (`TabMsg::Pressed`).
    // reach(press; 1=press)
    function pressWrite(what, press) {
        return WriteContract.press(repoTab, what, press)
    }
    /// The editor's commit pressed through the page (`RepoPage.commitNow`) as the write `what` names (`commit`, or
    /// `amend` with the box ticked). Answers as `pressWrite` does.
    function pressCommitNow(what) {
        return driver.pressWrite(what, () => {
            page.commitNow()
            return true
        })
    }
    /// This window's commit put out from wherever the page stands: the working tree shown, `subject` typed, the commit
    /// pressed. Answers as `pressWrite` does.
    function pressCommitSaying(subject) {
        page.showWip()
        wipPane.setMessage(subject, "")
        return driver.pressCommitNow("commit")
    }
    /// A fetch of every remote pressed as this run's write (`fetch`), so the run can wait on it by its ask's id.
    /// Answers as `pressWrite` does.
    function pressFetch() {
        return driver.pressWrite("fetch", () => {
            repoTab.fetch("")
            return true
        })
    }

    /// **A write whose input takes time** — a hold to run out, a dialog to answer, a row to appear. Arms; the ask the
    /// input produces is caught whenever it comes (`WriteContract.arm`). Answers whether the arm took; a breach ends
    /// the run.
    // reach(press)
    function beginWrite(what) {
        return WriteContract.arm(repoTab, what)
    }

    /// The input this run put in has gone (a press returned, a hold ran out, a dialog was answered): `went` is `true`
    /// where the input path took it and `false` where the verb tries again; anything else is a breach
    /// (`WriteContract.went`).
    // reach(press)
    function inputWent(went) {
        return WriteContract.went(repoTab, went)
    }

    /// This run moves on from its pressed write without waiting it out — said out loud, since forgetting to wait
    /// looks the same.
    // reach(beat, press)
    function letWriteGo() {
        repoTab.letWriteGo()
    }

    /// Whether this run's own write has been through its boundaries (`RepoTab.wroteThrough`, matched by id) and
    /// nothing else it started is in flight — **the whole write barrier**; a verb with a sub-barrier asks this.
    function wroteAndSettled() {
        return repoTab.wroteThrough() && repoTab.busyCount === 0
    }
    /// Whether git answered this run's own write (`RepoTab.watchedAnswer`) and the tab has no write running
    /// (`busyCount`) — the reads behind the answer may still be out (`wroteAndSettled` waits those too).
    function answeredIdle() {
        return !!repoTab.watchedAnswer() && repoTab.busyCount === 0
    }
    /// Whether git turned this run's own write down (`RepoTab.watchedAnswer`): false until it answered, and read off
    /// that answer whenever asked — not off a notify's answers, which the next notify empties.
    function wroteRefused() {
        const answer = repoTab.watchedAnswer()
        return !!answer && !answer.landed
    }
    /// Whether a menu raised now opens with no row waiting: nothing this window asked git for is out, its reading
    /// included (`RepoTab.writesOutIds`), and the doors are not held. One raised before then has the rows that rely on
    /// what the writes out may change waiting (`MenuLines`, core's `menu::Why::Running`) — the precondition of every
    /// run that raises a menu to read or press its rows; `busyCount` falls ahead of it.
    function menusLive() {
        return repoTab.writesOutIds().length === 0 && page.doorsHeldWhy === ""
    }
    /// Runs a control's presses to their end as this run's write: a button, the question bar's pill, and of a menu's
    /// rows the one that keeps its menu up for git's answer (`BranchDeleteRow`) — a row that takes its menu down goes
    /// through `pressRow`. Armed with the press (`pressWrite`), so a write the run asked before it, the plain delete a
    /// `-D` follows, is not the one waited for. Automated presses wait out no floor (`HoldDriver.runOut`), so the
    /// handler runs inside `completeHold()` and its ask has gone in when the call returns.
    // reach(press)
    function holdToEnd(held) {
        // A button waiting on git, or a menu row out of reach, answers false (`ActionButton.completeHold`,
        // `AppMenuItem.completeHold`) — no press. A control with no such gate (the question bar's pill) answers
        // nothing, which is a press that went in.
        return driver.pressWrite("hold", () => held.completeHold() !== false)
    }
    /// A menu's row pressed as a hand presses it, run to its end — every press of a row that counts them, the click of
    /// one that does not —, and only where a hand could (`AppMenuItem.completeHold`): its menu goes down with the
    /// press, every level of it. The row that keeps its menu up for git's answer (`BranchDeleteRow`) goes through
    /// `holdToEnd`. Answers whether it went in. A row out of a hand's reach takes nothing, its menu stays, and the line
    /// names it: a sampler presses again on its next beat, a verb that presses once ends there (`pressRowOnce`). A
    /// write goes in through `pressWrite`, with this as its press.
    // reach(press)
    function pressRow(row) {
        if (row.completeHold())
            return true
        Awaited.noteAt(Awaited.pressingOp, driver.outOfReach(row))
        return false
    }
    /// `pressRow` for a press made once, its menu raised in the same turn with nothing out that a row waits for: out of
    /// reach there, the row stays so, and the run ends on the line that names it. The dispatch is such a turn — the
    /// opening fetch may still be out, which no row waits for (`ops::Outs`) —, and has armed the write's watch already
    /// (`prepareCompletion`).
    // reach(press)
    function pressRowOnce(row) {
        if (driver.pressRow(row))
            return true
        Awaited.breach(Awaited.pressingOp, "a press on a row no hand could press: " + driver.outOfReach(row))
        return false
    }
    /// What keeps a hand off `row`: the words it goes by last, being a sentence.
    function outOfReach(row) {
        return "menu_row out_of_reach present=" + row.present + " greyed=" + row.greyed
               + " menu=" + row.menu.visible
               + " row=" + (row.word !== "" ? row.word : row.words)
               + " why=" + row.blockedWhy
    }
    /// A hold on a button that may be waiting on git: pressed again each tick until it takes (`holdToEnd`), then
    /// `then` runs.
    // reach(beat; 1=beat)
    function holdWhenLive(held, then) {
        holdRetry.held = held
        holdRetry.then = then
        holdRetry.start()
    }
    PageStage {
        id: holdRetry
        name: "hold_retry"
        property var held: null
        property var then: null
        onTriggered: {
            // The press is its own reading: a button waiting on git answers false, and nothing moved.
            if (!holdRetry.input("pressed", () => driver.holdToEnd(holdRetry.held)))
                return
            holdRetry.stop()
            holdRetry.then()
        }
    }
    /// Past the end of any fixture line: both models clamp a selection's ends to their line, so a drag "to the end of
    /// the row" need not measure it.
    readonly property int pastLineEnd: 9999

    /// What the write barrier says of the write: `mine=false` passed without a write of its own; `settled=` the last
    /// boundary that write reached. A write a verb pressed that came back as a report says so the way the notice verbs
    /// do, for a run of that verb over a preset that refuses it (`verify/verbs`'s `WithPreset` rows).
    function writeLines() {
        return ["write_barrier mine=" + (repoTab.watchedWriteId() !== 0)
                + " settled=" + (repoTab.writeWatchStage() === "settled"),
                page.noticeCard.open ? driver.noticeLine() : ""]
    }
    // The run's own write through all its boundaries (`wroteAndSettled`). Never wait for busy to *rise*: the answer
    // can be absorbed before this sampler sees the flag up. A [`statusOwed`] verb also waits `owedStatusLanded`.
    // Completes the run where no later barrier is owed; otherwise hands on to the one that is.
    PageStage {
        id: writeBarrier
        name: "write_barrier"
        /// Every write verb's: its write answered and read back, the status its answer named in, and the report a
        /// refusal raised standing still — a refused write brings its bar down on the answer, and the bar grows into
        /// place (`NoticeBar` の `Behavior`): shot on the answer, it is half open.
        function settled() {
            return {
                "written": driver.wroteAndSettled(),
                "status": !driver.statusOwed || driver.owedStatusLanded(),
                "notice": !(page.noticeCard.open && !page.noticeCard.settled),
                "page": PageSettled.settled(page) }
        }
        onTriggered: {
            if (driver.treeGoneRow === "" && driver.graphGoneKey === undefined) {
                writeBarrier.complete({ "name": "write_settled", "when": () => writeBarrier.settled(),
                                        "report": () => driver.writeLines().concat(driver.verbReport()) })
                return
            }
            if (!Awaited.all("write_settled", writeBarrier.settled()))
                return
            writeBarrier.advance("settled", () => driver.writeLines())
            writeBarrier.stop()
            if (driver.treeGoneRow !== "")
                treeBarrier.start()
            else
                graphBarrier.start()
        }
    }
    readonly property alias barrierWrite: writeBarrier
    /// The bar a write that did not happen comes down in, waited on until fully down (`NoticeBar.settled`): a picture
    /// taken on the answer catches the words written and the height still nothing. One barrier for every kind of
    /// report (`ReportWords.writeReported`) — each run claims the same things, read off one line (`noticeLine`).
    PageStage {
        id: noticeBarrier
        name: "notice_barrier"
        /// Whether the line also says `plan=` — only for the verbs whose bar comes up instead of a plan
        /// (`AutoActPlanVerbs`); on the others it would always read the same.
        property bool saysPlan: false
        onTriggered: {
            // And the page: a diff the verb opened under the bar (`notice-over-diff`) is a git subprocess away, and a
            // refusal's reread lands after its bar.
            noticeBarrier.complete({
                "name": "notice_barrier_ready",
                "when": () => ({ "bar": page.noticeCard.settled, "page": PageSettled.settled(page) }),
                "report": () => [driver.noticeLine(noticeBarrier.saysPlan)].concat(driver.verbReport()) })
        }
    }
    readonly property alias barrierNotice: noticeBarrier
    /// What a standing report says, for a run to be judged on: `log=` / `wrong=` that no error was raised beside the
    /// bar, which no picture can say (デザイン規約 §答えの要らない報せ); `plan=` only where asked (`saysPlan`). Read
    /// the same for every notice verb: `said=` is the heading built from core's classification; `says=` the second
    /// line, the app's own sentence — never git's, a hook's or the far side's raw words; `place=GIT COMMANDS` the word
    /// of it that can be pressed; `clears=` the middle pane standing under the bar.
    function noticeLine(withPlan) {
        return "write_notice open=" + page.noticeCard.open
               + " clears=" + page.noticeClears
               + " why=" + (page.noticeCard.detail !== "")
               + " tone=" + (page.noticeCard.tone === "" ? "none" : page.noticeCard.tone)
               + " log=" + page.commandsOpen
               + " wrong=" + page.commandsWrong
               + (withPlan === true ? " plan=" + page.planActive : "")
               // The heading, a sentence: after it only what follows from it.
               + " said=" + page.noticeCard.label
               // …for a heading that names a worktree: whether its first mark found the name
               // (`NoticeBar.namesWorktree`). Absent elsewhere, so no other line moves.
               + (page.noticeCard.namesWorktree ? " mark=" + page.noticeCard.markShown : "")
               // The second line, ours always, and the word of it that goes to the log (`NoticeBar.detailPlace`).
               + " place=" + page.noticeCard.detailPlace
               + " says=" + page.noticeCard.detail
    }
    /// The diff's first heading lit as under a pointer (`hunk-tools`), waited on until its row is built. `level=` is
    /// its two words on one line, `caption=` the band's caption and path on one, and `stage=` the caption and
    /// `Stage file`. Each is a label beside something built otherwise (a word beside its hold mark, a field, a
    /// button), and whether the pair shares a baseline is what the face answers for a line — a few pixels apart reads
    /// in a picture as the words' own setting. `fits=` is the two words' buttons inside their row: the wash covers the
    /// button, and no picture lights it (hover cannot be injected). The distances ride along for a run that came out
    /// false.
    PageStage {
        id: headingBarrier
        name: "heading_barrier"
        onTriggered: {
            // -1: the heading's row is not built yet.
            headingBarrier.complete({
                "name": "heading_barrier_ready",
                "when": () => ({ "row": diffPane.hunkWordsApart() >= 0, "page": PageSettled.settled(page) }),
                "report": () => {
                    const words = diffPane.hunkWordsApart()
                    const caption = diffPane.captionApart()
                    const stage = diffPane.stageApart()
                    const spill = diffPane.hunkToolsSpill()
                    return ["hunk_tools level=" + (words < 1) + " caption=" + (caption < 1) + " stage=" + (stage < 1)
                            + " fits=" + (spill === 0) + " words=" + words + " head=" + caption + " file=" + stage
                            + " spill=" + spill].concat(driver.verbReport())
                } })
        }
    }
    readonly property alias barrierHeading: headingBarrier
    // Waits `treeGoneRow` out of the bucket it was named in. A write git refused leaves the row, and the run to the
    // watchdog — which is the diagnosis.
    PageStage {
        id: treeBarrier
        name: "tree_barrier"
        /// `landed=` tells a file resolved into the index from one discarded out of the tree ("" = nowhere).
        function settledLine() {
            const gone = GitFacts.fileOfKey(driver.treeGoneRow)
            return "tree_settled from=" + gone.bucket
                   + " landed=" + unstagedModel.bucketOf(gone.path)
                   + " conflicts=" + worktree.conflictCount
                   + " staged=" + worktree.stagedCount
                   + " unstaged=" + (worktree.unstagedCount + worktree.untrackedCount)
        }
        /// The row gone from the bucket it was named in.
        function gone() {
            const gone = GitFacts.fileOfKey(driver.treeGoneRow)
            return { "ready": !unstagedModel.holdsPath(gone.bucket, gone.path) }
        }
        onTriggered: {
            if (driver.graphGoneKey === undefined) {
                treeBarrier.complete({ "name": "tree_barrier_ready", "when": () => treeBarrier.gone(),
                                       "report": () => [treeBarrier.settledLine()].concat(driver.verbReport()) })
                return
            }
            if (!Awaited.all("tree_barrier_ready", treeBarrier.gone()))
                return
            treeBarrier.advance("settled", () => treeBarrier.settledLine())
            treeBarrier.stop()
            graphBarrier.start()
        }
    }
    // Waits `graphGoneKey` off the graph and the stash total off its old value (see `graphGoneKey`).
    PageStage {
        id: graphBarrier
        name: "graph_barrier"
        /// `label=` only where a stash leads the graph: the newest entry's, the one a stash just made or the one a drop
        /// left leading. `back=` only where this run set up what it reads (`stashNameBefore`): unset, it says `false`
        /// whatever the write did, a claim no run could fail.
        function settledLine() {
            const top = driver.graphTopKind()
            return "graph_settled gone=true top=" + top
                   + (top === "stash" ? " label=" + driver.stashLabel() : "")
                   + (driver.stashNameBefore === "" ? "" : " back=" + driver.stashCameBack())
                   + " rows=" + graphModel.rowTotal
                   + " stashes=" + stashesModel.total
        }
        /// The row off the graph and the stash total off its old value.
        function gone() {
            return { "ready": !(graphModel.rowOfKey(driver.graphGoneKey) >= 0
                                || stashesModel.total === driver.stashTotalBefore) }
        }
        onTriggered: {
            if (Harness.autoAct !== "stash-lands") {
                graphBarrier.complete({ "name": "graph_barrier_ready", "when": () => graphBarrier.gone(),
                                        "report": () => [graphBarrier.settledLine()].concat(driver.verbReport()) })
                return
            }
            if (!Awaited.all("graph_barrier_ready", graphBarrier.gone()))
                return
            graphBarrier.advance("settled", () => graphBarrier.settledLine())
            graphBarrier.stop()
            driver.awaitStashLanding()
        }
    }
    /// The two landings a press can have — where the write put the reader (`AutoActLandings`).
    AutoActLandings { id: landings; driver: driver }
    /// The page wiring's edges as report lines — none is a state a later reading could recover (`PageReports`).
    PageReports { driver: driver }
    /// Arms the stash landing — called once the graph the row went out of has settled.
    // reach(beat, press)
    function awaitStashLanding() {
        landings.awaitStash()
    }
    /// Arms the stopped-operation landing — called right after the press that puts the operation down.
    // reach(beat, press)
    function awaitOpExitLanding() {
        landings.awaitOpExit()
    }

    /// Claims the run for this page and dispatches the verb once the page it acts on has arrived.
    PageStage {
        id: autoActTimer
        name: "act"
        order: ["claimed", "dispatched"]
        onTriggered: {
            // A window's act completed the run while this page was still arriving: nothing is left to dispatch, and a
            // stage reached now would be one after the completion.
            if (Awaited.done) {
                autoActTimer.stop()
                return
            }
            // Tabs are constructed before their active index settles. The page that becomes current claims the one
            // process-wide verb; pages opened by that verb can never replay it. The claim is its own reading: it
            // answers false for every page but the one that took it.
            if (autoActTimer.at("start")
                    && !autoActTimer.input("claimed", () => page.pageCurrent
                                                            && page.Window.window.claimAutoPageAct()))
                return
            // `open` only means the path was accepted; the baseline is HEAD known and `PageSettled` — without the rows
            // agreeing with the status, a verb naming rows by number (`3:5:6`) presses one row off. A run holding the
            // worktree row back on purpose (`:row-late`, `AutoActCardFlowVerbs`) starts on the page that hold keeps
            // from settling, and lets the row through itself.
            const holdsTheRow = Harness.autoActArg.endsWith(":row-late")
            if (!Awaited.all("page_ready", {
                "open": repoTab.state === "open",
                "head": worktree.headKnown,
                "settled": PageSettled.settled(page) || holdsTheRow }))
                return
            // The dispatch is the run's first input: the verb's family presses what it presses and starts the
            // operations that wait for it (`runAutoAct`). Whether a family took the verb is the press's own answer,
            // kept as this generation's, and read only where the input went in (`inputThen`): a press that broke the
            // run (`Awaited.endBroken`) kept nothing, and the dispatch ends there without a word more.
            if (Harness.autoAct !== "perf")
                driver.prepareCompletion(Harness.autoAct)
            autoActTimer.inputThen("dispatched", () => {
                autoActTimer.witness("taken", driver.runAutoAct())
            }, () => {
                // The file-row verbs are still waiting on their rows; `fileRowsTimer` finishes their dispatch.
                if (autoActTimer.witnessed("taken") && driver.fileRowActs.indexOf(Harness.autoAct) < 0)
                    driver.dispatchFinished(autoActTimer)
            })
            // A verb that completed stopped this already.
            autoActTimer.stop()
        }
    }

    // The commit an argument names: an object name, "row:<n>" off the graph, a branch's or a remote branch's name
    // — the commit the sections list it on —, or HEAD when empty: the demo repository is built fresh every run, so
    // its object names cannot be spelled ahead, and the writes take object names alone (`RepoTab.cherryPick`).
    function autoActOid(arg) {
        if (arg === "")
            return worktree.headOid
        if (arg.indexOf("row:") === 0)
            return graphModel.oidAt(Number(arg.substring(4)))
        const local = driver.branchesModel.oidOfName(arg)
        if (local !== "")
            return local
        const remote = driver.remotesModel.oidOfName(arg)
        return remote !== "" ? remote : arg
    }

    /// The press that has the repository read again (`RepoTab.pollNow`) while `come` says that what the run waits for
    /// is not in yet; answers what `come` says. Pressed each beat until it is in: what nobody in this window wrote — a
    /// git outside, a replay's steps — is heard only by reading again.
    function askReadUntil(come) {
        if (come())
            return true
        repoTab.pollNow()
        return false
    }
    /// Takes the worktree at `path` off the repository as a terminal would (`git worktree remove`, `force` over the
    /// work in it), and says whether it is off. Read off git's list, not off the removal's own answer: one that could
    /// not empty the folder — a read of the app's stands in it, on Windows — fails having taken the worktree off all
    /// the same, and asked for again finds no working tree there.
    function removeWorktree(path, force) {
        const repo = repoTab.repoPath
        Harness.runGit(repo, ["worktree", "remove"].concat(force ? ["--force"] : [], [path]).join("\n"))
        const list = Harness.runGit(repo, ["worktree", "list", "--porcelain"].join("\n"))
        return list.startsWith("0 ") && list.indexOf("worktree " + path + "\n") < 0
    }

    /// What a run under a replay waits on before it presses or photographs: the worktree's row standing for it — the
    /// status saying so (`status`), and the graph's rows carrying it (`row`). The reads go on under a replay
    /// (`RepoSession::begin_poll`) and the first one stands the row up for the operation at whatever moment the pace
    /// gives it, so a run on the rewrite, and the census walked after it, wait for that read rather than race it.
    /// Asked for each beat until the status has the row (`askReplayRow`). With it the selected row's own read
    /// (`details`) and the rows the lists show (`PageSettled.rowsBuilt`): a replay keeps the page's reads coming, so
    /// the run is held to these, not to the page settling.
    function replayRow() {
        return { "status": worktree.wipRowStands, "row": graphModel.wipRow,
                 "details": page.pageDetailsSettled, "rows": PageSettled.rowsBuilt(page) }
    }
    /// The press that asks for that read while the status has no row for the replay (`askReadUntil`).
    function askReplayRow() {
        return driver.askReadUntil(() => worktree.wipRowStands)
    }

    // Which verbs write, defer their completion or are owed a status: three lists, read only from `prepareCompletion`.
    readonly property AutoActCompletion completion: AutoActCompletion { id: completion }

    /// The verbs, grouped by what they act on (`AutoActPart`). A family's `run(act, arg)` runs `act` if it is one of
    /// the family's, and says whether it was.
    AutoActWipVerbs { id: wipVerbs; driver: driver }
    AutoActEolVerbs { id: eolVerbs; driver: driver }
    AutoActFileRowVerbs { id: fileRowVerbs; driver: driver }
    /// One for the nav families, so a peek one of them opened is the peek the others read.
    readonly property NavProbe navProbe: NavProbe {
        id: navProbe
        sidebar: driver.sidebarPane
    }

    AutoActNavVerbs { id: navVerbs; driver: driver }
    AutoActNavBoxVerbs { id: navBoxVerbs; driver: driver }
    AutoActNavEyeVerbs { id: navEyeVerbs; driver: driver }
    AutoActNavOpenVerbs { id: navOpenVerbs; driver: driver }
    AutoActRefVerbs { id: refVerbs; driver: driver }
    AutoActSwitchVerbs { id: switchVerbs; driver: driver }
    AutoActPublishVerbs { id: publishVerbs; driver: driver }
    AutoActGraphRowVerbs { id: graphRowVerbs; driver: driver }
    AutoActChooseVerbs { id: chooseVerbs; driver: driver }
    AutoActRowMenuVerbs { id: rowMenuVerbs; driver: driver }
    AutoActCardFlowVerbs { id: cardFlowVerbs; driver: driver }
    AutoActHoverHoldVerbs { id: hoverHoldVerbs; driver: driver }
    AutoActHoverGoneVerbs { id: hoverGoneVerbs; driver: driver }
    AutoActRereadVerbs { id: rereadVerbs; driver: driver }
    AutoActGraphReclickVerbs { id: graphReclickVerbs; driver: driver }
    AutoActStepVerbs { id: stepVerbs; driver: driver }
    AutoActKeyMenuVerbs { id: keyMenuVerbs; driver: driver }
    AutoActPaneVerbs { id: paneVerbs; driver: driver }
    AutoActTipVerbs { id: tipVerbs; driver: driver }
    AutoActDetailsVerbs { id: detailsVerbs; driver: driver }
    AutoActHistoryVerbs { id: historyVerbs; driver: driver }
    AutoActPlanVerbs { id: planVerbs; driver: driver }
    AutoActFindVerbs { id: findVerbs; driver: driver }
    AutoActCommandsVerbs { id: commandsVerbs; driver: driver }
    AutoActDialogVerbs { id: dialogVerbs; driver: driver }
    AutoActAvatarVerbs { id: avatarVerbs; driver: driver }
    AutoActDiffVerbs { id: diffVerbs; driver: driver }
    AutoActSplitVerbs { id: splitVerbs; driver: driver }
    AutoActGapVerbs { id: gapVerbs; driver: driver }
    AutoActColourVerbs { id: colourVerbs; driver: driver }
    AutoActDiffFindVerbs { id: diffFindVerbs; driver: driver }
    AutoActDiffRunVerbs { id: diffRunVerbs; driver: driver }
    AutoActHandVerbs { id: handVerbs; driver: driver }
    AutoActWorktreeVerbs { id: worktreeVerbs; driver: driver }
    AutoActRecoverVerbs { id: recoverVerbs; driver: driver }
    AutoActBranchPushVerbs { id: branchPushVerbs; driver: driver }
    AutoActGithubVerbs { id: githubVerbs; driver: driver }
    AutoActSilenceVerbs { id: silenceVerbs; driver: driver }
    AutoActMenuFollowVerbs { id: menuFollowVerbs; driver: driver }
    AutoActMenuWaitVerbs { id: menuWaitVerbs; driver: driver }

    /// The dispatch, pressed as `act`'s input: the family that knows the verb presses it and starts what waits for
    /// it. Answers whether the run goes on from here — a verb no family and no ledger knows is nobody's, and ends
    /// the run. A verb whose report is read at once hands it over (`reportAtCompletion`) and completes from
    /// `act` when the dispatch is through (`dispatchFinished`).
    function runAutoAct() {
        const act = Harness.autoAct
        const arg = Harness.autoActArg
        if (act === "perf") return false // WindowPerfDriver owns this verb's causal completion.
        // First family to know the verb runs it; each verb is named by exactly one — a verb named twice would give
        // this order a meaning, which the split into families breaks. Every family built above is asked here, and
        // only here (one road to a verb). One left out (`cargo xtask verbs` names it) comes back, for a verb on the
        // completion ledger, as `auto_act ran=<verb>` below and the watchdog's silence a ceiling later — which reads
        // as proof the verb ran.
        const known =
            wipVerbs.run(act, arg)
            || eolVerbs.run(act, arg)
            || fileRowVerbs.run(act, arg)
            || navVerbs.run(act, arg)
            || navBoxVerbs.run(act, arg)
            || navEyeVerbs.run(act, arg)
            || navOpenVerbs.run(act, arg)
            || refVerbs.run(act, arg)
            || switchVerbs.run(act, arg)
            || publishVerbs.run(act, arg)
            || graphRowVerbs.run(act, arg)
            || chooseVerbs.run(act, arg)
            || rowMenuVerbs.run(act, arg)
            || cardFlowVerbs.run(act, arg)
            || hoverHoldVerbs.run(act, arg)
            || hoverGoneVerbs.run(act, arg)
            || rereadVerbs.run(act, arg)
            || graphReclickVerbs.run(act, arg)
            || stepVerbs.run(act, arg)
            || keyMenuVerbs.run(act, arg)
            || paneVerbs.run(act, arg)
            || tipVerbs.run(act, arg)
            || detailsVerbs.run(act, arg)
            || historyVerbs.run(act, arg)
            || menuWaitVerbs.run(act, arg)
            || planVerbs.run(act, arg)
            || findVerbs.run(act, arg)
            || commandsVerbs.run(act, arg)
            || dialogVerbs.run(act, arg)
            || avatarVerbs.run(act, arg)
            || diffVerbs.run(act, arg)
            || splitVerbs.run(act, arg)
            || gapVerbs.run(act, arg)
            || colourVerbs.run(act, arg)
            || diffFindVerbs.run(act, arg)
            || diffRunVerbs.run(act, arg)
            || handVerbs.run(act, arg)
            || worktreeVerbs.run(act, arg)
            || recoverVerbs.run(act, arg)
            || branchPushVerbs.run(act, arg)
            || githubVerbs.run(act, arg)
            || silenceVerbs.run(act, arg)
            || menuFollowVerbs.run(act, arg)
        if (!known && !driver.completionDeferred && !driver.writeExpected) {
            // Nobody's: no family took it, and every other verb the window answers (`perf` left above) is on the
            // completion ledger (`cargo xtask verbs` holds it there) — a misspelling, and the run ends on this line
            // (`xtask::verify::child`).
            Harness.report("auto_act unknown=" + act)
            return false
        }
        // No `inputWent` here: a verb that presses from a sampler has not put its input in yet, and claiming it
        // would make its later arm read as a second write over an unfinished first.
        Harness.report("auto_act ran=" + act)
        return true
    }
}
