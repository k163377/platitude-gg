pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui
import platitude.ui.hover

/// The dialogs' half of the window's _PGG_AUTO_ACT harness: the platform picker, the clone box, the identity
/// question, and what each road in says of a folder that will not open. The settings screen's own verbs are
/// `WindowSettingsActs`.
// An `Item` only because `QtObject` has no default property to hold the timers; it is sizeless.
Item {
    id: acts

    required property var window
    required property TabsModel tabsModel
    required property Repeater pageRepeater
    required property TopBar topBar
    /// The window's own face, hidden while the startup screen stands (`Main`'s `mainUi`).
    required property Item mainUi
    /// The startup screen's seat, shown while the screen stands (`Main`'s `gate`); the screen itself is its `item`.
    required property Item gate
    required property OpenFailedDialog openFailedDialog
    required property IdentityDialog identityDialog
    required property CloneModel cloneModel
    required property CloneDialog cloneDialog
    required property var folderDialog
    required property var settingsDialog
    required property GitWaitDialog quitWaitDialog

    // `visible`, not `opened`: `FolderDialog` is `QtQuick.Dialogs`' own type and has no `opened`. The page's dispatch
    // puts the picker up (`AutoActDialogVerbs`); nothing here presses, so nothing waits on that dispatch but the
    // picker.
    WindowStage {
        id: pickerTimer
        name: "open_picker"
        running: Harness.autoAct === "open-picker"
        onTriggered: pickerTimer.complete({
            "name": "open_picker_ready",
            "when": () => ({ "shown": folderDialog.visible, "page": PageSettled.windowSettled(window) }),
            "report": () => acts.pickerLine() })
    }
    /// `folder=` names this machine, so `beside_worktree=` is what is judged: whether the picker came up in the folder
    /// holding the worktree the tab stands in (`RepoTab.picker_folder_url`; the cases are the `open-picker` row of
    /// `verify::verbs::window`).
    /// The worktree's folder is the product's own conversion's to find (`GitFacts.folderUrlOf`), not split here. No
    /// page, no worktree: `false`.
    function pickerLine() {
        return "picker beside_worktree=" + acts.pickerIsBesideWorktree()
                + " folder=" + folderDialog.currentFolder
    }
    function pickerIsBesideWorktree() {
        const page = window.curPage
        if (page === null || page.pageTab.repoPath === "")
            return false
        return acts.pickerIsAt(GitFacts.folderUrlOf(page.pageTab.repoPath))
    }
    /// Whether the picker points at the folder `url` names — compared as paths, not as text: a space arrives
    /// percent-encoded.
    function pickerIsAt(url) {
        return GitFacts.pickedPath(folderDialog.currentFolder.toString()) === GitFacts.pickedPath(url)
    }

    // _PGG_AUTO_ACT=clone-dialog / clone-go / clone-refused: entered through the ☰'s row (`TabStrip.clickCloneRow`) so
    // the relays from the row to the window run too. The source is the repository this run opened — a path works on
    // both OSes with no remote built. The folder name decides which: its own lands beside, the source's is refused.
    // An argument names another source (taken as the URL). The box is modal, so its picture is overlay.png's; only
    // `clone-go`, whose box has gone down, leaves the clone's graph in app.png.
    readonly property bool cloneAct: Harness.autoAct === "clone-dialog"
                                     || Harness.autoAct === "clone-go"
                                     || Harness.autoAct === "clone-refused"
    readonly property string cloneFrom: Harness.autoActArg !== ""
                                        ? Harness.autoActArg
                                        : Harness.autoOpen.split(";")[0]
    // The row pressed (`opened`) — nothing reads again what had to be true before it — then, past the bare dialog, the
    // clone asked for (`asked`).
    WindowStage {
        id: cloneTimer
        name: "clone"
        order: Harness.autoAct === "clone-dialog" ? ["opened"] : ["opened", "asked"]
        running: acts.cloneAct
        /// The dialog up, with the page behind it whole (`PageSettled`): it is in the picture too.
        function dialogTerms() {
            return { "dialog": cloneDialog.opened, "page": PageSettled.settled(window.curPage) }
        }
        onTriggered: {
            const op = cloneTimer
            const act = Harness.autoAct
            if (op.at("start")) {
                if (!Awaited.all("clone_open", { "open": window.curPage !== null
                                                         && window.curPage.pageTab.state === "open" }))
                    return
                op.input("opened", () => topBar.clickCloneRow())
                return
            }
            if (op.at("opened")) {
                if (act === "clone-dialog") {
                    op.complete({ "name": "clone_dialog_ready",
                                  "when": () => op.dialogTerms(),
                                  "report": () => acts.cloneLine() })
                    return
                }
                if (!Awaited.all("clone_dialog_ready", op.dialogTerms()))
                    return
                // Filled every beat until the box takes the fields: the submit goes once it can. The strip's count
                // as the clone was asked for is kept — a picture cannot show that a tab is new.
                op.input("asked", () => {
                    cloneDialog.setFields(acts.cloneFrom,
                                          act === "clone-go"
                                          ? "cloned-here" : GitFacts.cloneFolderName(acts.cloneFrom))
                    if (!cloneDialog.canSubmit)
                        return false
                    op.witness("tabsBefore", pageRepeater.count)
                    cloneDialog.submit()
                    return true
                })
                return
            }
            // git's answer: the refusal line, or the new tab with its page open (what the picture is of).
            op.complete({
                "name": "clone_landed",
                "when": () => ({ "done": !cloneModel.cloning,
                                 "answer": Harness.autoAct === "clone-refused"
                                           ? cloneDialog.refusal !== ""
                                           : pageRepeater.count > op.witnessed("tabsBefore"),
                                 "page": PageSettled.settledUnder(window) }),
                "report": () => acts.cloneLine() })
        }
    }
    /// Whether the write a run pressed on `tab` landed (`RepoTab.watchedAnswer`): false until it answered.
    function landed(tab) {
        const answer = tab.watchedAnswer()
        return !!answer && answer.landed
    }
    /// The judged fields lead, together: `must_say` matches a run of the line (verbs.md). The bare dialog asks for
    /// no clone, so nothing grew.
    function cloneLine() {
        return "clone dialog=" + cloneDialog.opened
            + " said=" + (cloneDialog.refusal !== "")
            + " cloning=" + cloneModel.cloning
            + " grew=" + (Harness.autoAct !== "clone-dialog"
                          && pageRepeater.count > cloneTimer.witnessed("tabsBefore"))
            + " folder=" + (cloneDialog.parentUrl !== "")
            + " tabs=" + pageRepeater.count
            + " name=" + cloneDialog.wantedName
    }

    // _PGG_AUTO_ACT=open-not-a-repo / open-bare / open-unreadable and the two ways back out. The picker is the
    // platform's own window, so the run enters where its answer lands — the path it accepted. With no argument xtask
    // makes the folder (`verify::repos::folder_for`; no preset can be one). `-retry` ends on the picker up again beside
    // the refused folder (`picker=near`), `-cancel` on the strip as it was and no picker (`picker=none`).
    readonly property bool pickAct: Harness.autoAct === "open-not-a-repo"
                                    || Harness.autoAct === "open-bare"
                                    || Harness.autoAct === "open-unreadable"
                                    || Harness.autoAct === "open-not-a-repo-retry"
                                    || Harness.autoAct === "open-not-a-repo-cancel"
                                    || Harness.autoAct === "open-dialog-sweep"
    readonly property bool pickAnswers: Harness.autoAct === "open-not-a-repo-retry"
                                        || Harness.autoAct === "open-not-a-repo-cancel"
    // The path put in (`picked`), then the dialog's words swept (`swept`) or one of the two ways back out taken
    // (`answered`).
    WindowStage {
        id: pickTimer
        name: "open_pick"
        order: Harness.autoAct === "open-dialog-sweep" ? ["picked", "swept"]
             : acts.pickAnswers ? ["picked", "answered"] : ["picked"]
        running: acts.pickAct
        /// The dialog up over the path put in, and the page behind it.
        function answerTerms() {
            return { "ready": openFailedDialog.opened, "page": PageSettled.windowSettled(window) }
        }
        onTriggered: {
            const op = pickTimer
            if (op.at("start")) {
                if (!Awaited.all("open_pick_ready", { "shown": window.visible }))
                    return
                op.input("picked", () => {
                    tabsModel.openPickedPath(Harness.autoActArg)
                })
                return
            }
            if (op.at("picked")) {
                if (Harness.autoAct !== "open-dialog-sweep" && !acts.pickAnswers) {
                    op.complete({ "name": "pick_answer_ready",
                                  "when": () => op.answerTerms(),
                                  "report": () => acts.pickLine() })
                    return
                }
                if (!Awaited.all("pick_answer_ready", op.answerTerms()))
                    return
                if (acts.pickAnswers) {
                    op.input("answered", () => {
                        if (Harness.autoAct === "open-not-a-repo-retry")
                            openFailedDialog.retry()
                        else
                            openFailedDialog.close()
                    })
                    return
                }
                // A modal has no seat for the command log, so its words are all a reader can take away
                // (規約 §右のペインの字は掴める). `kind=`: a dialog raised on `plain` has no line from git to sweep. What
                // the sweep came away with (`SweepPad.sweepAir`) is kept as it swept.
                if (!op.input("swept", () => {
                        op.witness("swept",
                                   openFailedDialog.background.pad.sweepAir(7, "kind=" + openFailedDialog.kind))
                    }))
                    return
            }
            if (op.at("swept")) {
                op.complete({ "name": "pick_swept",
                              "when": () => op.answerTerms(),
                              "report": () => "open_dialog_sweep " + op.witnessed("swept") })
                return
            }
            op.complete({
                "name": "pick_settle_ready",
                "when": () => ({ "ready": !(openFailedDialog.opened),
                                 "picker": Harness.autoAct !== "open-not-a-repo-retry" || folderDialog.visible,
                                 "page": PageSettled.windowSettled(window) }),
                "report": () => acts.pickLine() })
        }
    }

    // _PGG_AUTO_ACT=open-fail-tab / -bare / -unreadable / -log / open-fail-sweep: the road that keeps its tab. Nothing
    // checks the folder first, so the page says what failed (`kind=`). `-log` then opens the command log as the `>_`
    // there does: the log reaching that screen is the claim, and an empty panel is fine. `commands=` (like the
    // dialog's `dialog=`) is that window's own visibility. Kind `other` (git gave no answer) cannot be made from the
    // app: picturing it takes a throwaway patch that has `repo::open` return `TimedOut`.
    //
    // The failing tab stands (`tab`), then the log opened (`logged`) or the words swept (`swept`).
    WindowStage {
        id: failTabActTimer
        name: "fail_tab"
        order: Harness.autoAct === "open-fail-tab-log" ? ["tab", "logged"]
             : Harness.autoAct === "open-fail-sweep" ? ["tab", "swept"] : ["tab"]
        running: Harness.autoAct === "open-fail-tab"
                 || Harness.autoAct === "open-fail-tab-bare"
                 || Harness.autoAct === "open-fail-tab-unreadable"
                 || Harness.autoAct === "open-fail-tab-log"
                 || Harness.autoAct === "open-fail-sweep"
        /// The failed tab's screen standing, read now; `logged`: with the log it opened up.
        function terms(logged) {
            const page = window.curPage
            return { "ready": !(page === null || page.pageTab.state !== "error" || page.pageTab.errorKind === ""),
                     "page": PageSettled.windowSettled(window),
                     "log": !logged || (page !== null && page.commandsShown) }
        }
        onTriggered: {
            const op = failTabActTimer
            const page = window.curPage
            if (op.at("start")) {
                if (!Awaited.all("fail_tab_start", {
                        "page": page !== null,
                        "state": page !== null
                            && (page.pageTab.state === "open" || page.pageTab.state === "error") }))
                    return
                // A tab that failed as the window came up — a restored folder git now refuses, which
                // `--app-env GIT_TEST_ASSUME_DIFFERENT_OWNER=1` makes of any `--repo` — is already the
                // screen this verb reads: nothing else is opened.
                if (page.pageTab.state === "error") {
                    op.advance("tab")
                    return
                }
                op.input("tab", () => {
                    tabsModel.openRepositoryPath(Harness.autoActArg)
                })
                return
            }
            const logs = Harness.autoAct === "open-fail-tab-log"
            const sweeps = Harness.autoAct === "open-fail-sweep"
            if (op.at("tab") && (logs || sweeps)) {
                if (!Awaited.all("fail_tab_ready", op.terms(false)))
                    return
                if (logs) {
                    op.input("logged", () => {
                        page.toggleCommands()
                    })
                    return
                }
                // The log's seat is here but the folder is not, and a reader pastes it into a shell
                // (規約 §右のペインの字は掴める). `kind=`: three of the five screens have a line from git. What the
                // sweep came away with (`SweepPad.sweepAir`) is kept as it swept.
                if (!op.input("swept", () => {
                        op.witness("swept", page.openFailedHand.sweepAir(7, "kind=" + page.pageTab.errorKind))
                    }))
                    return
            }
            if (sweeps) {
                op.complete({ "name": "fail_tab_swept",
                              "when": () => op.terms(false),
                              "report": () => "open_fail_sweep " + op.witnessed("swept") })
                return
            }
            op.complete({
                "name": "fail_tab_ready",
                "when": () => op.terms(Harness.autoAct === "open-fail-tab-log"),
                "report": () => {
                    const failed = window.curPage
                    return "open_fail_tab tabs=" + pageRepeater.count
                        + " state=" + (failed !== null ? failed.pageTab.state : "-")
                        + " kind=" + (failed !== null ? failed.pageTab.errorKind : "-")
                        + " commands=" + (failed !== null ? failed.commandsShown : "-")
                } })
        }
    }
    // A WORKTREES row whose worktree will not open: the tab stays where it stands, none is added, the notice bar says
    // which worktree and what its folder is now (`RepoPage.refuseWorktree`; デザイン規約 §リポジトリを開く), and the row
    // wears the `!` from then on (`mark=`; `hub::refusals`). Window-level, as the answer is the strip's. The argument is
    // the row's folder. `gone` (`--preset worktrees`) has none on the disk, which its row says before the press.
    // `<folder>:broken` has its `.git` broken under the press, so the list knows of nothing and the road is the one a
    // worktree that opens takes: the landing the page owes (`WorktreeBranchFlow.owed`) is let go of, or the run never
    // settles. `<folder>:another` has it lead to another repository's, made under the press: git opens the folder, and
    // it is no worktree of this one. `:hover` behind either rests the hand on the row once it is marked, and `hover=`
    // holds what comes out against the notice — the picture then has the eye where the mark stood. A tab added ends
    // the run too, and the line says so (`grew=`).
    WindowStage {
        id: notOpenedTimer
        name: "worktree_not_opened"
        order: notOpenedTimer.hovers ? ["asked", "marked", "rested"] : ["asked", "marked"]
        running: Harness.autoAct === "worktree-not-opened"
        readonly property var asks: Harness.autoActArg.split(":")
        readonly property string folder: notOpenedTimer.asks[0]
        readonly property bool hovers: notOpenedTimer.asks.includes("hover")
        /// Puts the worktree at `full` out of git's reach as the argument has it, beside the repository at `home`.
        /// Answers whether that was done.
        function spoil(full, home) {
            if (notOpenedTimer.asks.includes("broken"))
                return Harness.writeFile(full + "/.git", "gitdir: nowhere\n") === ""
            if (notOpenedTimer.asks.includes("another"))
                return Harness.runGit(home, "init\n../another").startsWith("0 ")
                       && Harness.writeFile(full + "/.git", "gitdir: " + home + "/../another/.git\n") === ""
            return true
        }
        function grew() {
            return pageRepeater.count !== notOpenedTimer.witnessed("tabs")
        }
        /// The WORKTREES list of the page in front, and the row pressed in it.
        function trees() {
            return window.curPage.pageSidebar.autoSections.listOf("worktree")
        }
        function pressedRow() {
            return notOpenedTimer.trees().sectionModel.rowOfName(notOpenedTimer.witnessed("wanted"))
        }
        /// The path of the row named `folder`, empty before it is listed.
        function wantedIn(trees) {
            for (let row = 0; row < trees.shown(); row++) {
                const facts = trees.worktreeFacts(trees.fullAt(row))
                if (facts !== undefined && facts.name === notOpenedTimer.folder)
                    return facts.full
            }
            return ""
        }
        onTriggered: {
            const op = notOpenedTimer
            const page = window.curPage
            if (op.at("start")) {
                const full = page === null ? "" : op.wantedIn(page.pageSidebar.worktreesModel)
                if (!Awaited.all("worktree_not_opened_ready", {
                    "open": page !== null && page.pageTab.state === "open",
                    "page": PageSettled.settledUnder(window),
                    "listed": full !== "" }))
                    return
                op.input("asked", () => {
                    op.witness("wanted", full)
                    op.witness("home", page.pageTab.repoPath)
                    op.witness("page", page)
                    op.witness("tabs", pageRepeater.count)
                    return op.spoil(full, page.pageTab.repoPath) && WorktreeStand.standIn(page, full)
                })
                return
            }
            if (op.at("asked")) {
                // The mark is read ahead of the hand, which puts the row's eye in its place.
                const front = window.curPage
                const mark = front === null ? "" : op.trees().rowStateAt(op.pressedRow())
                if (!Awaited.all("worktree_not_opened_marked", {
                    "said": op.grew() || front !== null && front.noticeCard.settled,
                    "mark": op.grew() || mark === "bang" }))
                    return
                op.witness("mark", mark)
                op.advance("marked")
                return
            }
            if (op.at("marked") && op.hovers) {
                if (op.grew())
                    op.advance("rested")
                else
                    op.input("rested", () => {
                        op.trees().pointedTipRow = op.pressedRow()
                        return Tips.box.visible
                    })
                return
            }
            op.complete({
                "name": "worktree_not_opened_said",
                "when": () => ({ "said": op.grew() || window.curPage.noticeCard.settled,
                                 "tip": !op.hovers || op.grew() || Tips.box.visible,
                                 "page": PageSettled.settledUnder(window) }),
                "report": () => {
                    const front = window.curPage
                    const card = front.noticeCard
                    return "worktree_not_opened tabs=" + pageRepeater.count
                           + " grew=" + (pageRepeater.count !== op.witnessed("tabs"))
                           + " home=" + WorktreeStand.standsIn(front, op.witnessed("home"))
                           + " kept=" + (front === op.witnessed("page"))
                           + " tone=" + card.tone
                           + " mark=" + op.witnessed("mark")
                           + (op.hovers ? " hover=" + (Tips.box.visible && Tips.box.text === card.detail) : "")
                           + " path=" + card.detail.endsWith(" — " + op.witnessed("wanted"))
                           + " said=" + card.label
                           + " says=" + card.detail
                } })
        }
    }
    /// `dialog=` is the dialog's own `opened` — what was asked of it would pass with the binding cut. `tabs=` says the
    /// refused folder never became a tab. `picker=`: the picker is not up, up at the folder beside the refused one
    /// (`OpenFailedDialog.near`, spelled after it), or up somewhere else.
    function pickLine() {
        return "open_failed kind=" + openFailedDialog.kind
            + " dialog=" + openFailedDialog.opened
            + " tabs=" + pageRepeater.count
            + " active=" + tabsModel.currentIndex
            + " picker=" + (!folderDialog.visible ? "none"
                            : acts.pickerIsAt(openFailedDialog.near) ? "near" : "elsewhere")
            + " near=" + openFailedDialog.near
    }
    // _PGG_AUTO_ACT=identity / identity-half: which half landed is a pair of booleans — a dialog left open because the
    // save did not take looks like one nobody has answered.
    WindowStage {
        id: identityTimer
        name: "identity"
        running: Harness.autoAct === "identity" || Harness.autoAct === "identity-half"
        /// The dialog up over the half the verb is about: nothing saved, or the name saved and the address not.
        function ready() {
            const wholeReady = Harness.autoAct === "identity"
                               && AppBackend.identityState === "missing"
                               && identityDialog.opened
            const halfReady = Harness.autoAct === "identity-half"
                              && AppBackend.identityState === "ready"
                              && AppBackend.identityUnsaved
                              && identityDialog.opened
            return wholeReady || halfReady
        }
        onTriggered: identityTimer.complete({
            "name": "identity_ready",
            "when": () => ({ "ready": identityTimer.ready(), "page": PageSettled.windowSettled(window) }),
            "report": () => "identity state=" + AppBackend.identityState
                            + " dialog=" + identityDialog.opened
                            + " nameSaved=" + AppBackend.identityNameSaved
                            + " emailSaved=" + AppBackend.identityEmailSaved
                            + " unsaved=" + AppBackend.identityUnsaved
                            + " badge=" + topBar.identityBadgeShown
                            + " said=" + (AppBackend.identityError !== "") })
    }

    // _PGG_AUTO_ACT=identity-included: the start over a repository whose identity only an `includeIf "gitdir:"` gives
    // (`--included-identity`, which the verb implies): the window's own read, asked where no repository is, finds none;
    // the tab's, asked in the repository, finds one, and a commit there works. Completes once both answers are in and
    // the page has settled: the gate and the band's mark stand or not on them in the turn the last lands
    // (`IdentityGate.identityWanted`, `BandStateGroup`), so `dialog=` and `badge=` are their verdicts, not a moment
    // before them. `tab=` is the tab's own answer, which the run needs to have found the included identity for the two
    // to say anything: a read that failed is an answer too, and asks nothing and marks nothing as one that found the
    // identity does — `unread`, apart from `ready` (git can record both people) and `missing`.
    WindowStage {
        id: identityIncludedTimer
        name: "identity_included"
        running: Harness.autoAct === "identity-included"
        /// The tab's answer in one word, once it has one.
        function tabAnswer() {
            const tab = window.curPage === null ? null : window.curPage.pageTab
            return tab === null || !tab.identityRead ? "-"
                 : tab.identityUnread ? "unread"
                 : tab.identityMissing ? "missing"
                 : tab.identityReady ? "ready" : "?"
        }
        onTriggered: identityIncludedTimer.complete({
            "name": "identity_included",
            "when": () => ({
                "window": AppBackend.identityState === "ready" || AppBackend.identityState === "missing",
                "tab": window.curPage !== null && window.curPage.pageTab.identityRead,
                "page": PageSettled.settledUnder(window) }),
            "report": () => "identity_included window=" + AppBackend.identityState
                            + " tab=" + identityIncludedTimer.tabAnswer()
                            + " dialog=" + identityDialog.opened
                            + " badge=" + topBar.identityBadgeShown })
    }

    // _PGG_AUTO_ACT=identity-no-tab: the start with no tab to open (the run names no repository and the fresh config
    // directory remembers none) over a configuration with no identity in it. No repository has answered, so nothing
    // says whether a commit would work anywhere: the question and the band's mark wait for a tab. Completes once the
    // window's own read has answered and the strip has settled empty — the gate stood or not on that answer in the turn
    // it landed.
    WindowStage {
        id: identityNoTabTimer
        name: "identity_no_tab"
        running: Harness.autoAct === "identity-no-tab"
        onTriggered: identityNoTabTimer.complete({
            "name": "identity_no_tab",
            "when": () => ({
                "window": AppBackend.identityState === "ready" || AppBackend.identityState === "missing",
                "strip": !tabsModel.opening && pageRepeater.count === 0,
                "page": PageSettled.windowSettled(window) }),
            "report": () => "identity_no_tab window=" + AppBackend.identityState
                            + " tabs=" + pageRepeater.count
                            + " dialog=" + identityDialog.opened
                            + " badge=" + topBar.identityBadgeShown })
    }

    // _PGG_AUTO_ACT=identity-tip: the mark's reason, read where the pointer cannot go. `badge=` is the group in
    // whichever shape the width left it — the mark alone would fail a band saying what it should. Dismissal waits on
    // `identityUnsaved`, the save's answer: dismissed as soon as it stands, the run overtakes git's two subprocesses,
    // photographs the mid-write `missing` and goes green.
    //
    // Each hop says itself (`step=`) so a run that stalls says where; a line carries only what could have come out the
    // other way. `step=` lines stand apart: `must_say` matches a run of the last line (verbs.md). Which lines are
    // missing splits the cause: none = the question never stood or the save did not half-land; up to `dismissed` = the
    // dialog does not close; up to `pointed` = the card does not come up (that line's `badge=` / `placed=` name the
    // rest of `asking`). A green run ends two ticks after `dismissed`, so a run at the ceiling points at step one, the
    // half save, first.
    WindowStage {
        id: identityTipTimer
        name: "identity_tip"
        order: ["dismissed", "pointed"]
        running: Harness.autoAct === "identity-tip"
        onTriggered: {
            const op = identityTipTimer
            if (op.at("start")) {
                if (!Awaited.all("identity_tip_dismiss_ready", { "dialog": identityDialog.opened,
                                                                 "unsaved": AppBackend.identityUnsaved,
                                                                 "page": PageSettled.windowSettled(window) }))
                    return
                // Whether the answer took the dialog down in the same call; the guard's two cannot have changed.
                op.input("dismissed", () => {
                    window.dismissIdentity()
                }, () => "identity_tip step=dismissed dialog=" + identityDialog.opened)
                return
            }
            if (op.at("dismissed")) {
                // `!opened` is the dialog off the screen: `close()` drops `opened` and `visible` in one call, so no
                // "still closing" stands between the dismissal, the pointer and the card.
                if (!Awaited.all("identity_tip_ready", { "ready": !(identityDialog.opened),
                                                         "page": PageSettled.windowSettled(window) }))
                    return
                // The rest of what the card waits on: the group standing, and placed (`BandStateGroup.asking`).
                op.input("pointed", () => {
                    topBar.statePointedAt = true
                }, () => "identity_tip step=pointed"
                         + " badge=" + (topBar.stateWordsShown || topBar.stateMarkShown)
                         + " placed=" + topBar.statePlaced)
                return
            }
            // The card opens after its tip delay.
            // `rows=` is read without waiting for the card's layout (unlike `badges-hover`): one row cannot come out of
            // order, so `laidOut=` only says whether the picture has the card at full height.
            op.complete({
                "name": "identity_tip_report_ready",
                "when": () => ({ "ready": topBar.stateCardOpen, "page": PageSettled.windowSettled(window) }),
                "report": () => ["identity_tip step=carded laidOut=" + topBar.stateCardLaidOut,
                                 "identity_tip unsaved=" + AppBackend.identityUnsaved
                                 + " badge=" + (topBar.stateWordsShown || topBar.stateMarkShown)
                                 + " tip=" + topBar.stateCardOpen
                                 + " rows=" + topBar.stateCardRows] })
        }
    }

    // _PGG_AUTO_ACT=walk-silent-quit (`--preset dirty`, its git held as `walk-silent`'s): the close pressed once git
    // has answered a commit and the walk its reading asked for is held (`AutoActSilenceVerbs`) — no git writing, the
    // reading still out. `busy=false reading=true` is that state under the photograph.
    WindowStage {
        id: silentQuitTimer
        name: "silent_quit"
        order: ["committed", "closed"]
        after: ["page/act/dispatched"]
        running: Harness.autoAct === "walk-silent-quit"
        onTriggered: {
            const op = silentQuitTimer
            const page = window.curPage
            const tab = page !== null ? page.pageTab : null
            if (op.at("start")) {
                if (!Awaited.all("silent_quit_ready", { "joined": op.joined(),
                                                        "ready": !(page === null),
                                                        "open": tab !== null && tab.state === "open",
                                                        "page": page !== null && PageSettled.settled(page) }))
                    return
                op.input("committed", () => op.pressWrite(tab, "commit", () => {
                    tab.commit("chore: commit under a silent walk", "", false, false)
                    return true
                }))
                return
            }
            if (op.at("committed")) {
                if (!Awaited.all("silent_quit_answered", {
                    "ready": !(page === null),
                    "answered": tab !== null && !!tab.watchedAnswer() && tab.busyCount === 0,
                    "reading": tab !== null && tab.settling }))
                    return
                // The gate asked first, as the close asks it (`WindowQuitGate`): where it would let the window go, the
                // close is not pressed — the run would end with it, unphotographed — and `ready=true` says so.
                op.input("closed", () => {
                    if (!op.witness("ready", AppBackend.readyToQuit()))
                        window.close()
                })
                return
            }
            op.complete({
                "name": "silent_quit_dialog",
                "when": () => ({ "ready": !(window.curPage === null),
                                 "dialog": op.witnessed("ready") || quitWaitDialog.opened }),
                "report": () => "silent_quit ready=" + op.witnessed("ready")
                    + " dialog=" + quitWaitDialog.opened
                    + " window=" + window.visible
                    + " busy=" + (window.curPage.pageTab.busyCount !== 0)
                    + " reading=" + window.curPage.pageTab.settling,
                "arriving": ["*", "readings"] })
        }
    }

    // _PGG_AUTO_ACT=walk-silent-card (`--preset dirty`, its git held as `walk-silent`'s): the same commit, the walk
    // behind it held past its silence budget (`RepoSession::walk_went_silent`), and the band's `STALE GRAPH` card
    // opened the way `graph-stale` opens it — the pointer on the badge until the card stands. The budget is the
    // product's own, so the run spends it in real time.
    WindowStage {
        id: silentCardTimer
        name: "silent_card"
        order: ["committed", "silent", "pointed"]
        after: ["page/act/dispatched"]
        running: Harness.autoAct === "walk-silent-card"
        onTriggered: {
            const op = silentCardTimer
            const page = window.curPage
            const tab = page !== null ? page.pageTab : null
            if (op.at("start")) {
                if (!Awaited.all("silent_card_ready", { "joined": op.joined(),
                                                        "ready": !(page === null),
                                                        "open": tab !== null && tab.state === "open",
                                                        "page": page !== null && PageSettled.settled(page) }))
                    return
                op.input("committed", () => op.pressWrite(tab, "commit", () => {
                    tab.commit("chore: commit under a silent walk", "", false, false)
                    return true
                }))
                return
            }
            if (op.at("committed")) {
                if (!Awaited.all("silent_card_badge", { "ready": !(page === null),
                                                        "silent": page !== null && page.pageGraph.silent,
                                                        "badge": topBar.staleBadgeShown }))
                    return
                op.advance("silent", () => "silent_card step=silent")
            }
            if (op.at("silent")) {
                if (!op.input("pointed", () => {
                        topBar.statePointedAt = true
                        return topBar.stateCardOpen
                    }))
                    return
            }
            op.complete({
                "name": "silent_card_open",
                "when": () => ({ "badge": topBar.staleBadgeShown, "card": topBar.stateCardOpen }),
                "report": () => "silent_card badge=" + topBar.staleBadgeShown
                    + " silent=" + (window.curPage !== null && window.curPage.pageGraph.silent)
                    + " card=" + topBar.stateCardOpen
                    + " rows=" + topBar.stateCardRows,
                "arriving": ["*", "readings"] })
        }
    }

    // _PGG_AUTO_ACT=quit-waits / quit-locked: the close while git is still writing — the commit is held by the
    // pre-commit hook of `--preset slowhook`, so the gate turns the close away and stands the wait dialog up. The hook
    // holds until the run lets it go or the app is on its way out (`demo::remote::slowhook`).
    // `quit-waits` photographs that — the loading shape with no buttons, the dialog in overlay.png and its seat over
    // the window in scene.png — and never lets it go; `quit-locked` closes a second time, lets the hook go, then
    // watches the held write land.
    //
    // The first close goes through `window.close()`, as the ✕ and Quit do; the second through
    // `AppBackend.exitRequested`, as a stop from outside does (`console.rs`, `signals.rs`). Once the modal stands
    // these are the only roads left (the modal seals the pointer and `Shortcut`s — `GitWaitDialog.qml`). A handler
    // called from QML would run whatever the modal covers, so no verb can say the pointer side is sealed: that is Qt's
    // modal itself. Under automation the dialog's own close (settled → the window closes itself) is not fired; its
    // wiring is `WindowQuitGate.qml`'s `onSettled` (→ `gate.window.close()`), which no verb covers.
    //
    // The page is settled before the commit through the dispatch the press joins (`AutoActDriver`'s `page_ready`), and
    // not read again here: the commit moves it, and the landing reads it settled by name.
    WindowStage {
        id: quitTimer
        name: "quit"
        order: Harness.autoAct === "quit-locked" ? ["committed", "closed", "retried", "released"]
                                                 : ["committed", "closed"]
        after: ["page/act/dispatched"]
        running: Harness.autoAct === "quit-waits" || Harness.autoAct === "quit-locked"
        onTriggered: {
            const op = quitTimer
            const page = window.curPage
            const tab = page !== null ? page.pageTab : null
            if (op.at("start")) {
                if (!Awaited.all("quit_ready", { "joined": op.joined(),
                                                 "ready": !(page === null),
                                                 "open": tab !== null && tab.state === "open" }))
                    return
                // The commit pressed as the run's write: the held write's answer is the one its watch holds.
                op.input("committed", () => op.pressWrite(tab, "commit", () => {
                    tab.commit("chore: asked before the close", "", false, false)
                    return true
                }))
                return
            }
            if (op.at("committed")) {
                // Only while the hook holds the write: nothing lets it go before the close, so a risen busy count is
                // still up when the close lands.
                if (!Awaited.all("quit_held", { "ready": !(page === null),
                                                "held": tab !== null && tab.busyCount !== 0 }))
                    return
                op.input("closed", () => {
                    window.close()
                })
                return
            }
            if (Harness.autoAct === "quit-waits") {
                op.complete({
                    "name": "quit_wait_landed",
                    "when": () => ({ "ready": !(window.curPage === null),
                                     "dialog": quitWaitDialog.opened,
                                     "page": PageSettled.windowSettled(window) }),
                    "report": () => "quit_wait dialog=" + quitWaitDialog.opened
                        + " window=" + window.visible
                        + " busy=" + (window.curPage.pageTab.busyCount !== 0) })
                return
            }
            if (op.at("closed")) {
                // The same guard: a close after the hook let go is rightly let through.
                if (!Awaited.all("quit_lock_held", { "ready": !(page === null),
                                                     "dialog": quitWaitDialog.opened,
                                                     "held": tab !== null && tab.busyCount !== 0 }))
                    return
                op.input("retried", () => {
                    AppBackend.exitRequested()
                })
                return
            }
            if (op.at("retried")) {
                // The second close in with the write still held, which only this lets go: the write lands under the
                // lock. A mark that could not be left is said with the stage.
                op.input("released", () => Harness.letHookGo(),
                         why => why === "" ? "" : "quit_lock let go " + why)
                return
            }
            // The held write answered under the lock (`RepoTab.watchedAnswer`), busy at zero the queue done with it.
            // And reached the screen: the answer comes before the status is read again (`session::write::run_write`),
            // and this commit takes the worktree row off: ending on the answer flips `WipTallyRow` in the census.
            op.complete({
                "name": "quit_lock_landed",
                "when": () => {
                    const page = window.curPage
                    const tab = page !== null ? page.pageTab : null
                    return { "ready": !(page === null),
                             "dialog": quitWaitDialog.opened,
                             "idle": tab !== null && tab.busyCount === 0,
                             "answered": tab !== null && !!tab.watchedAnswer(),
                             "row": page !== null && !page.pageWorktree.wipRowStands,
                             "page": PageSettled.settled(page) }
                },
                "report": () => "quit_lock dialog=" + quitWaitDialog.opened
                    + " window=" + window.visible
                    + " escape=" + quitWaitDialog.escapes
                    + " vetoes=" + quitWaitDialog.vetoes
                    + " landed=" + acts.landed(window.curPage.pageTab) })
        }
    }

    // _PGG_AUTO_ACT=quit-save-held: the close while the app's own config save is out — the identity
    // `WindowIdentityActs` submitted, held by `--fault-hold-save` until the shutdown joins it. No session carries it,
    // so the gate's clause for the hub's saves turns the close away (`Hub::writes_settled`). After the picture the
    // run exits through the gate's yield (`WindowQuitGate`), the hold lets go at `writes-joining`, and xtask reads
    // the run's gitconfig afterwards (`verify::outcome`).
    WindowStage {
        id: quitSaveTimer
        name: "quit_save"
        order: ["closed"]
        running: Harness.autoAct === "quit-save-held"
        onTriggered: {
            const op = quitSaveTimer
            if (op.at("start")) {
                if (!Awaited.all("quit_save_held", { "busy": AppBackend.identityBusy,
                                                     "held": Harness.heldSaves() !== 0 }))
                    return
                op.input("closed", () => {
                    window.close()
                })
                return
            }
            op.complete({
                "name": "quit_save_ready",
                "when": () => ({ "dialog": quitWaitDialog.opened, "page": PageSettled.windowSettled(window) }),
                "report": () => "quit_save dialog=" + quitWaitDialog.opened
                    + " window=" + window.visible
                    + " vetoes=" + quitWaitDialog.vetoes
                    + " busy=" + AppBackend.identityBusy
                    + " held=" + Harness.heldSaves() })
        }
    }

    // _PGG_AUTO_ACT=gate-sweep: the `solo` screen, its words taken from the air (規約 §右のペインの字は掴める) — before
    // any repository opens there is no log to reach. Run in `solo`'s state (the harness holds the real lock), the one
    // where the path shows; the other gate, a git that will not answer, needs a PATH without git and has no verb — a
    // run's PATH is xtask's (`path_with_qt`). Shoot that one by starting the binary directly on a PATH without git
    // (on Windows, Qt's bin alone: its libraries load from there).
    WindowStage {
        id: gateSweepTimer
        name: "gate_sweep"
        order: ["swept"]
        running: Harness.autoAct === "gate-sweep"
        /// The gate up over the lock held elsewhere, and the page.
        function terms() {
            return { "running": AppBackend.alreadyRunning,
                     "gate": gate.visible,
                     "held": AppBackend.heldElsewhere !== "",
                     "page": PageSettled.windowSettled(window) }
        }
        onTriggered: {
            if (gateSweepTimer.at("start")) {
                if (!Awaited.all("gate_sweep_ready", gateSweepTimer.terms()))
                    return
                // `held=`: an empty gate has air and no fields. What the sweep came away with (`SweepPad.sweepAir`)
                // is kept as it swept.
                if (!gateSweepTimer.input("swept", () => {
                        // The seat's screen: standing, since `gate` above is the seat shown with it.
                        gateSweepTimer.witness("swept",
                                               gate.item.pad.sweepAir(7, "held=" + (AppBackend.heldElsewhere !== "")))
                    }))
                    return
            }
            gateSweepTimer.complete({
                "name": "gate_sweep_swept",
                "when": () => gateSweepTimer.terms(),
                "report": () => "gate_sweep " + gateSweepTimer.witnessed("swept") })
        }
    }

    // _PGG_AUTO_ACT=gate-checking: the gate while the git on PATH is asked its version — the name and the busy ring
    // under it, before any window of a repository stands (`StartupGate`). The ask is held past the pictures
    // (`verify::run::slow_git_for`): it lands within a beat and takes the gate down. The app's own timeout on the ask
    // (`platitude_core::version::detect`) still runs, and answers it as failed on a run slower than that: the run
    // completes on whichever comes first, the gate standing or the ask answered, so an ask answered first ends it
    // at once with its state named (`state=`), not at the watchdog.
    WindowStage {
        id: gateCheckingTimer
        name: "gate_checking"
        running: Harness.autoAct === "gate-checking"
        onTriggered: {
            gateCheckingTimer.complete({
                "name": "gate_checking_ready",
                "when": () => ({ "stood_or_answered": AppBackend.gitState !== "checking" || gate.visible,
                                 "page": PageSettled.windowSettled(window) }),
                "report": () => "gate_checking state=" + AppBackend.gitState
                                + " gate=" + gate.visible
                                + " main=" + mainUi.visible })
        }
    }
}
