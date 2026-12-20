pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui

/// Moving HEAD, and what a branch is measured against: switching to a ref, the questions a switch can stop on,
/// and setting an upstream. Built by `AutoActDriver` only when a verb was given.
AutoActPart {
    id: acts

    readonly property var refUpstreamItem: driver.refUpstreamItem
    readonly property var refSwitchItem: driver.refSwitchItem
    readonly property var upstreamFlow: driver.upstreamFlow

    function run(act, arg) {
        if (act === "switch") {
            // Over a stopped operation or a tree with conflicts nothing is written, and the run waits out the
            // watchdog: those two trees are `switch-stopped` / `switch-conflicted`'s.
            // A branch the press sends no checkout for (the one HEAD is on) sends nothing here either.
            const lead = page.refFacts.leadOf("branch", arg, "")
            const move = GitFacts.switchMove(lead, worktree.standing).checkout
            if (move !== undefined)
                page.switchTo(move)
        } else if (act === "move-ask") {
            // The question a move raises landing on a remote branch whose local one holds commits of its own. Its
            // answer goes back through `RepoTab.checkoutMovingBranch` (`RepoPage.moveAgreed`), pressed by
            // `ask-over-notice`'s `:answered`; `move-branch` goes by `RepoTab.checkout`, another road. Waited on at
            // `AskBar.settled` like `switch-stopped`: `dbl-remote` completes before the bar has opened.
            page.switchToRef("remote", arg)
            moveAskTimer.start()
        } else if (act === "ask-over-notice" && arg.endsWith(":answered")) {
            // `<remote ref>:answered`: the other way round — the report comes while the question is being answered.
            page.switchToRef("remote", arg.substring(0, arg.lastIndexOf(":")))
            askAnsweredTimer.start()
        } else if (act === "ask-over-notice") {
            // A question asked while a report stands (デザイン規約 §答えの要らない報せ): it waits its turn behind the report, which
            // keeps Escape, and takes its place once the report is gone (`AskBar.held`, `BarTravel`). The report goes
            // up first, the order a hand meets them in (`RepoPage.startRowAsk` leaves a standing report where it is);
            // which report it is does not matter.
            page.showReport({ "kind": "update-rule", "remote": "origin", "name": "main", "fact": "" })
            askOverNoticeTimer.ref = arg === "" ? "origin/main" : arg
            askOverNoticeTimer.start()
        } else if (act === "question-waits") {
            // The question git's answer raises (`Move <branch> to <remote branch>?`) while the person is in another:
            // the graph's name box with a name typed (`box`), or the upstream question with one (`question`). It waits
            // its turn and comes down once that one is closed (`RepoPage.askInTurn`). `<remote ref>:<box|question>`;
            // needs `--preset diverged`, where the move raises the question as it does for `move-ask`.
            const parts = arg.split(":")
            questionWaitsTimer.ref = parts[0] === "" ? "origin/main" : parts[0]
            questionWaitsTimer.stands = parts.length > 1 ? parts[1] : "box"
            questionWaitsTimer.start()
        } else if (act === "ask-sweep") {
            // The `move-ask` question, swept: while the bar stands over the list it is the only place its branch,
            // remote or folder is written (規約 §右のペインの字は掴める). Needs `--preset diverged`, where the question
            // rises as it does for `move-ask`.
            page.switchToRef("remote", arg === "" ? "origin/main" : arg)
            askSweepTimer.start()
        } else if (act === "switch-lands") {
            // A move photographed where it comes to rest. `switch` ends on the write barrier, which core answers
            // before the rebuild it asks for (`AfterWrite::Graph`), so its picture is of the branch being left.
            // The argument is `<branch>[:<stashes>[:<path>]]`: the stash list is read on its own after the move and
            // arrives last, so its count is waited for too. With an unstaged `path` the move is pressed under that
            // file's diff, which it closes (`diff=`) — whatever failed behind it, as `feature/topic-a:2:docs/guide.md
            // --preset postcheckout` has the hook do.
            const landing = arg.split(":")
            switchLandsTimer.branch = landing[0]
            switchLandsTimer.stashes = landing.length > 1 ? Number(landing[1]) : -1
            switchLandsTimer.path = landing.length > 2 ? landing[2] : ""
            if (switchLandsTimer.path !== "")
                page.openDiff("unstaged", switchLandsTimer.path, "")
            switchLandsTimer.start()
        } else if (act === "switch-held") {
            // A branch another worktree holds: the press stands the tab in that worktree and raises nothing
            // (`offers::SwitchAction::OpenHolder`). The worktree is read before the press — after it this page is
            // that worktree and would answer with itself. Entered by `switchToRef`: the claim is that this road ends
            // in no bar. Needs `--preset worktrees`: on a tree where no worktree holds the branch it simply moves. No
            // `-go` — nothing moves; the row's words (`Open <mark><worktree>`) are `switch-mark`'s
            // (`<branch>:plain --preset worktrees`).
            // `side/here:busy --preset slowhook-beside`: the same press while this window's commit is out, held by the
            // preset's hook until the app is on its way out, then the press back on the branch the commit runs on.
            // Neither writes anything where it is made, and a commit puts no worktree on another branch, so no road
            // waits for it (`doors::Door::OpenHolder`, `menu::decide`'s `Reach`): before each press the left menu's
            // row is raised and its `Open` read. Turned away, the run ends where the tab stood.
            const want = arg.split(":")
            switchHeldTimer.branch = want[0]
            switchHeldTimer.busy = want.length > 1 && want[1] === "busy"
            switchHeldTimer.wanted = sidebarPane.worktreesModel.worktreeHolding(want[0])
            switchHeldTimer.home = worktree.branch
            switchHeldTimer.homePath = repoTab.repoPath
            switchHeldTimer.start()
        } else if (act === "switch-stopped" || act === "switch-stopped-go"
                   || act === "switch-conflicted" || act === "switch-conflicted-go") {
            // The question a move raises when something is in its way (an operation standing, or an unmerged index),
            // and with "-go" the gesture that answers it; only the bar differs. Entered by `switchToRef`, where a
            // hand arrives — a build that gates only `switchTo` fails here. The argument is `<branch>[:<stashes>]`, as
            // for `switch-lands`, and required. Read as a pair, the bar's two shapes: `feature/clash:1 --preset
            // cherry-pick-conflict` (`--quit` and a stash: warning, a click, chip `stash`, landing with one stash) and
            // `main --preset rebase-conflict` (`--abort`: danger, a hold, chip `rebase --abort`). On a preset with no
            // operation standing the switch just moves. `switch-conflicted[-go]` is the third shape:
            // `feature/clash[:1] --preset cherry-pick-quit`, no operation, the index unmerged. The bar's line says
            // only that it came down; whether the operation went and the move followed is the landing's line, and
            // `log=false` (no error raised) is only in the lines. `switch-conflicted main` presses the branch already
            // out: a move never sent asks nothing, so the press is turned away (`pressed=false`) and no bar comes.
            switchStoppedTimer.go = act.endsWith("-go")
            // "-go" says the bar as it stopped, then answers it.
            switchStoppedTimer.order = switchStoppedTimer.go ? ["stopped", "answered"] : []
            switchStoppedTimer.pressed = page.switchToRef("branch", arg.split(":")[0]) === true
            switchStoppedTimer.start()
        } else if (act === "switch-cleared") {
            // The question a blocked move raised, the way cleared under it by a press of this window that does not walk
            // away from it, and the same bar asking the plain switch (`LeaveFlow`). `<branch>:resolve --preset
            // cherry-pick-quit` marks the unmerged index resolved and the uncommitted row stays; `<branch>:abort
            // --preset rebase-conflict` holds the exit card's `--abort` to its end, the tree empties and the page lands
            // on HEAD by itself (`RepoPage.activateRow`'s `followsTree`) — the bar has to stand past that landing.
            const want = arg.split(":")
            switchClearedTimer.how = want.length > 1 ? want[1] : ""
            switchClearedTimer.order = ["asked", "cleared"]
            // The exit card is the uncommitted face's: the run reads from it, as a hand reaches it.
            page.showWip()
            switchClearedTimer.pressed = page.switchToRef("branch", want[0]) === true
            switchClearedTimer.start()
        } else if (act === "switch-remote-turned") {
            // The question a press on a remote branch raises over a stopped operation, and that reading turned under it
            // to one no remote fetches into — its remote's fetch refspecs taken away from outside. The pill then makes
            // the move the press named: the local branch git names for the reading, whoever owns it
            // (`remote::Owners::local_of`). `origin/release --preset others-merging`: `release` is there, behind its
            // remote branch, and moves onto it once the merge is put down.
            switchTurnedTimer.ref = arg
            switchTurnedTimer.from = worktree.branch
            switchTurnedTimer.pressed = page.switchToRef("remote", arg) === true
            switchTurnedTimer.start()
        } else if (act === "switch-remote") {
            // A press on a remote branch with no local one of its name makes that branch at the commit the row shows
            // and lands on it (`RepoPage.switchToRef`); where git then sets it to track nothing — a reading no remote,
            // or two, fetch into —, the bar the page brings down says so (`tellNotTracking`). The run completes on
            // the landing, with that bar fully down where one came. The lines name rows whose local branch is not
            // there: one that is raises `move-ask`'s question, and the run waits its watchdog out.
            switchRemoteTimer.branch = page.refFacts.leadOf("remote", arg, "").local
            driver.pressWrite("switch-remote", () => page.switchToRef("remote", arg) === true)
            switchRemoteTimer.start()
        } else if (act === "switch-remote-twice") {
            // The same chip pressed twice: ungated, the second `switch --create` is refused (the branch exists).
            // Both presses go out in one turn — `busyCount` only rises once the queue starts the write, so a tick
            // between them would be turned away by the busy gate and prove nothing. The argument is a remote branch
            // with no local one (`origin/feature/remote-only` on `basic`).
            switchTwiceTimer.branch = page.refFacts.leadOf("remote", arg, "").local
            switchTwiceTimer.writesBefore = repoTab.writeSeq
            page.switchToRef("remote", arg)
            // `switchToRef` answers whether the press did anything; an ungated build says it did.
            switchTwiceTimer.held = page.switchToRef("remote", arg) === false
            switchTwiceTimer.start()
        } else if (act === "rename-local-upstream" || act === "rename-local-upstream-go"
                   || act === "rename-local-upstream-tip") {
            // What the remote does with the new name. The bar comes down once git says the local rename landed, so
            // the run completes on the bar settling — at the write barrier its height is still nothing.
            // Argument `<新しい名前>[:<選ぶ答え>]` (`replace` / `add` / `leave`; none = as it opens). "-go" answers it.
            // `gone` picks nothing: once the bar stands, the old upstream's remote-tracking ref is taken away from
            // outside, as a prune takes it, and the bar is read as it turned (`RenameCarryFlow.gone`) — "-go" then
            // answers with what it offers first, the upstream's setting alone. `open` picks nothing either and puts
            // the chooser's list down, for the rows as they are offered — a name the remote turns down as a folder
            // (`main/x` beside `origin/main`) lists two of them refused (`RenameCarryFlow.refused`). `published` picks
            // nothing either: the branch, tracking nothing yet, is sent for the first time in the turn of the rename,
            // so the push is still out as the box sends it (`--preset unpublished`).
            const want = arg.split(":")
            const goes = act.endsWith("-go")
            const gone = want.length > 1 && want[1] === "gone"
            const opens = want.length > 1 && want[1] === "open"
            const published = want.length > 1 && want[1] === "published"
            const picks = want.length > 1 && !opens && !published
            // "-go" with no answer named takes `add`: `replace` would delete the remote's HEAD branch, which git
            // refuses (that write is `replace-remote-go`'s). "-tip" points at the pill; only `replace` has a tip.
            const points = act.endsWith("-tip")
            localUpstreamAskTimer.pick = points ? "replace" : picks ? want[1] : (goes ? "add" : "")
            localUpstreamAskTimer.answers = goes
            localUpstreamAskTimer.points = points
            localUpstreamAskTimer.gone = gone
            localUpstreamAskTimer.opens = opens
            // The pick, then the hand on the pill and its tip standing, then the bar said as it stands and answered —
            // each where asked.
            localUpstreamAskTimer.order = (gone ? ["removed", "reread", "turned"]
                                           : opens ? ["opened"]
                                           : localUpstreamAskTimer.pick !== "" ? ["picked"] : [])
                .concat(points ? ["pointed", "tipped"] : [])
                .concat(goes ? ["said", "answered"] : [])
            const local = worktree.branch
            // Read before the rename, as `RepoPage.renameRow` reads its own: afterwards the row answers to the new
            // name.
            const read = branchesModel.readingOf(local)
            const remote = read !== undefined && !read.gone && !read.upstreamHere
            localUpstreamAskTimer.spokenFor = remote ? read.upstream : ""
            localUpstreamAskTimer.lost = read !== undefined && read.gone
            localUpstreamAskTimer.comes = !gone ? ""
                : remotesModel.remoteRefBeside(localUpstreamAskTimer.spokenFor, want[0])
            // What the first push's question sends as it is answered (`PublishFlow.answerPublish`).
            if (published)
                repoTab.publishBranch(local, "origin", local, "")
            sidebarPane.beginRename("branch", local, local)
            sidebarPane.submitEdit(want[0])
            localUpstreamAskTimer.start()
        } else if (act === "set-upstream" || act === "set-upstream-go" || act === "set-upstream-list"
                   || act === "set-upstream-enter") {
            // `<branch>[:<name to answer with>]` (`:` cannot be in a ref name); without a name the question stands
            // as it opened. A `:` with nothing after it empties the name box.
            const want = arg.split(":")
            const on = want[0]
            upstreamAskTimer.types = want.length > 1
            upstreamAskTimer.wantName = want.length > 1 ? want[1] : ""
            upstreamAskTimer.answers = act === "set-upstream-go" || act === "set-upstream-enter"
            upstreamAskTimer.byKey = act === "set-upstream-enter"
            upstreamAskTimer.lists = act === "set-upstream-list"
            // The name typed, then the list dropped, then the bar said as it stands and answered — each where asked.
            upstreamAskTimer.order = (upstreamAskTimer.types ? ["typed"] : [])
                .concat(upstreamAskTimer.lists ? ["dropped"] : [])
                .concat(upstreamAskTimer.answers ? ["said", "answered"] : [])
            // Through the row itself, so a build whose row stopped reaching the question stalls here.
            page.openRefMenu("branch", on, on, branchesModel.oidOfName(on))
            refMenu.openSub(refBranchCard)
            if (driver.pressRowOnce(refUpstreamItem))
                upstreamAskTimer.start()
        } else if (act === "unset-upstream" || act === "unset-upstream-go") {
            // The BRANCH card's row that takes the upstream off. `[chip:]<branch>`: bare is the sidebar's entrance,
            // `chip:` the graph row's — one card behind two doors, so only a run through each says both are wired.
            unsetUpstreamTimer.onChip = arg.startsWith("chip:")
            unsetUpstreamTimer.branch = unsetUpstreamTimer.onChip ? arg.slice("chip:".length) : arg
            unsetUpstreamTimer.goes = act === "unset-upstream-go"
            unsetUpstreamTimer.start()
        } else if (act === "switch-mark") {
            // The mark the `switch` row wears when its press would raise a question. Argument `<branch>:asks|plain`
            // (required: it names the side expected); the report judges it — a 16px mark in a full window is not for
            // the picture (verify-ui「目視は等倍以上で」). `asks` needs an operation standing: `feature/clash:asks
            // --preset cherry-pick-conflict` (a branch held by a worktree wears no mark, so not `worktrees`);
            // `plain` is `feature/topic-a:plain --preset basic`, and on `--preset worktrees` the third look — the row
            // says `Open <mark><worktree>`, `indent=false`.
            const want = arg.split(":")
            switchMarkTimer.want = want.length > 1 ? want[1] : ""
            // The sidebar's menu; the graph's `switch` row belongs to the commit menu (`chip-menu`).
            page.openRefMenu("branch", want[0], want[0], branchesModel.oidOfName(want[0]))
            switchMarkTimer.start()
        } else if (act === "dbl-local" || act === "dbl-remote") {
            // The chip as drawn (`encode::Chip`); only its kind and name are read on this road.
            page.activateChip({ "kind": act === "dbl-local" ? "branch" : "remote", "name": arg })
        } else {
            return false
        }
        return true
    }
    PageStage {
        id: moveAskTimer
        name: "move_ask"
        // `code=` empty is part of the claim: git has no single word for this move (規約 §git 用語のコード表記).
        // `says=`: the bar's line as it stands — the count core read, judged where it lands; last, being words.
        onTriggered: moveAskTimer.complete({
            "name": "move_ask_ready",
            "when": () => ({ "ready": graphPane.askCard.settled }),
            "report": () => "move_ask hold=" + graphPane.askHold
                            + " code=" + graphPane.askCode
                            + " branch=" + worktree.branch
                            + " says=" + graphPane.askDetail })
    }
    /// Three beats, each on bars that have stopped moving: the report settled before the question is raised (a bar
    /// on its way has no Escape shortcut yet — `open` enables it), the question standing behind it all the way up,
    /// and both after the press — the report gone and the question all the way down. The picture cannot tell one
    /// live Escape from two, nor a question waiting from none, nor one standing in the report's place at its height
    /// (`in_place`), so the claims are in the line.
    PageStage {
        id: askOverNoticeTimer
        name: "ask_over_notice"
        order: ["asked", "escaped"]
        /// The remote ref the question is raised on, as `move-ask` takes it.
        property string ref: ""
        // What was read at the press is its witnesses — which bars were on screen (`askShown`, `noticeStood`), whether
        // the question stood off screen (`askHeld`), and which held Escape (`askEsc`, `noticeEsc`) — kept because the
        // press is what takes the report away.
        function naming(ask, notice) {
            return ask && notice ? "both" : ask ? "question" : notice ? "notice" : "none"
        }
        /// A bar is read only at one of its ends; mid-flight is a frame nobody sees.
        function moving(card) {
            return !card.settled && !card.shut
        }
        /// The bars as the press found them, and as they stand.
        function line() {
            const op = askOverNoticeTimer
            const askStood = op.witnessed("askShown") || op.witnessed("askHeld")
            const noticeStood = op.witnessed("noticeStood")
            return "ask_over_notice shown=" + op.naming(op.witnessed("askShown"), noticeStood)
                   + " waiting=" + op.naming(op.witnessed("askHeld"), false)
                   + " holds=" + op.naming(op.witnessed("askEsc"), op.witnessed("noticeEsc"))
                   + " went=" + op.naming(askStood && !graphPane.askCard.open, noticeStood && !page.noticeCard.open)
                   + " then=" + op.naming(graphPane.askCard.settled, page.noticeCard.open)
                   + " in_place=" + op.witnessed("inPlace")
        }
        onTriggered: {
            const op = askOverNoticeTimer
            // Each bar is waited for only inside the beat that needs it (app-ui.md §UI 自動化): the press takes one
            // away, so a `settled` read on every tick would wait out the watchdog.
            if (op.at("start")) {
                if (!Awaited.all("ask_over_notice_report", { "notice": page.noticeCard.settled }))
                    return
                op.input("asked", () => {
                    page.switchToRef("remote", op.ref)
                })
                return
            }
            if (op.at("asked")) {
                // Standing, and still all the way up: a build that let it down over the report is caught at the press.
                if (!Awaited.all("ask_over_notice_question", { "question": graphPane.askCard.open
                                                                           && !op.moving(graphPane.askCard) }))
                    return
                op.input("escaped", () => {
                    op.witness("askShown", graphPane.askCard.shown)
                    op.witness("askHeld", graphPane.askCard.open && graphPane.askCard.held)
                    op.witness("noticeStood", page.noticeCard.open)
                    const askEsc = op.witness("askEsc", graphPane.askCard.escapes)
                    const noticeEsc = op.witness("noticeEsc", page.noticeCard.escapes)
                    const noticeHeight = page.noticeCard.height
                    // What Escape itself runs, on whichever bar holds it: a build that handed it to the wrong bar is
                    // judged on what that bar did, and one that handed it to neither presses nothing.
                    if (askEsc)
                        graphPane.askCard.dismiss()
                    else if (noticeEsc)
                        page.noticeCard.dismiss()
                    // Read in the press's own turn, as the frame it draws will stand: the question at the report's
                    // height, and the graph's place kept through the swap (`RepoPage.hideNotice`, `PlaceKeep`).
                    op.witness("inPlace", graphPane.askCard.implicitHeight === noticeHeight
                                          && graphPane.view.placeKeep.keeping)
                })
                return
            }
            op.complete({
                "name": "ask_over_notice_still",
                "when": () => ({ "question": !op.moving(graphPane.askCard), "notice": !op.moving(page.noticeCard) }),
                "report": () => op.line() })
        }
    }
    /// `ask-over-notice <remote ref>:answered`: the question's pill pressed through as a hand presses it — counted, its
    /// full fill standing for its floor (`HoldDriver`; a run's `completeHold` waits out none) — with a report raised
    /// at the first press. `waits=` says it is not on screen at that press, nor on the full fill; `in_place=` that it
    /// comes as the floor passes, in the frame the question goes, at its height and over a graph kept where it was;
    /// and `then=` which of the two is left standing once the move has landed.
    PageStage {
        id: askAnsweredTimer
        name: "ask_answered"
        order: ["pressed"]
        /// The report dressed and kept off screen by the answer under way.
        function waiting() {
            return page.noticeWaits && !page.noticeCard.open && graphPane.askCard.standing
        }
        onTriggered: {
            const op = askAnsweredTimer
            const card = graphPane.askCard
            if (op.at("start")) {
                if (Awaited.all("ask_answered_question", { "question": card.settled, "counted": card.holdPresses > 1,
                                                           "live": driver.menusLive() }))
                    op.input("pressed", () => driver.pressWrite("hold", () => {
                        const hold = card.holdDrive
                        const presses = card.holdPresses
                        for (let i = 0; i < presses; i++) {
                            hold.begin()
                            hold.letUp()
                            if (i === 0) {
                                page.showReport({ "kind": "update-rule", "remote": "origin", "name": "main",
                                                  "fact": "" })
                                op.witness("counting", op.waiting())
                            }
                        }
                        op.witness("filled", op.waiting() && card.onFloor)
                        return true
                    }))
                return
            }
            op.complete({
                "name": "ask_answered_landed",
                "when": () => ({ "handed": op.kept("inPlace"), "notice": page.noticeCard.settled,
                                 "written": driver.wroteAndSettled(), "page": PageSettled.settled(page) }),
                "report": () => "ask_over_notice waits=" + op.witnessed("counting") + "," + op.witnessed("filled")
                                + " in_place=" + op.witnessed("inPlace")
                                + " then=" + askOverNoticeTimer.naming(card.shown, page.noticeCard.open) })
        }
    }
    Connections {
        target: askAnsweredTimer.running ? acts.graphPane.askCard : null
        // After the page's own handler, which brings the report in (`RepoPage.askHandsOver`).
        function onHandingOver(height) {
            askAnsweredTimer.witness("inPlace", acts.page.noticeCard.open
                                                && acts.page.noticeCard.implicitHeight === height
                                                && acts.graphPane.view.placeKeep.keeping)
        }
    }
    /// Three beats: what stands — a name box or a question — open with a name typed in it; the move pressed and its
    /// answer heard while that one stands; that one closed. The picture shows only the last, so the claims are in the
    /// line: what stood kept with its name and no move question in its place when the answer came (`kept`), the move's
    /// question waiting its turn then (`waiting` — the fixture half: an answer not yet heard would keep everything
    /// too), and standing once the other is gone (`raised`).
    PageStage {
        id: questionWaitsTimer
        name: "question_waits"
        order: ["opened", "asked", "closed"]
        /// The remote ref the move lands on, as `move-ask` takes it, and what stands meanwhile: `box` or `question`.
        property string ref: ""
        property string stands: ""
        readonly property string typed: "kept-name"
        /// What the run opened, standing with the name typed in it.
        function standing() {
            return questionWaitsTimer.stands === "box"
                ? graphPane.namingOid !== "" && graphPane.view.namingText === questionWaitsTimer.typed
                : upstreamFlow.asking && upstreamFlow.branchName === questionWaitsTimer.typed
        }
        onTriggered: {
            const op = questionWaitsTimer
            if (op.at("start")) {
                op.input("opened", () => {
                    if (op.stands === "box") {
                        graphPane.startTagging(graphModel.headRowOid)
                        graphPane.view.namingText = op.typed
                    } else {
                        page.startUpstreamAsk(worktree.branch, "", false)
                        upstreamFlow.branchName = op.typed
                    }
                })
                return
            }
            if (op.at("opened")) {
                if (!Awaited.all("question_waits_opened", { "standing": op.standing() }))
                    return
                op.input("asked", () => {
                    op.witness("seenAtPress", page.seenMoveAskSeq)
                    page.switchToRef("remote", op.ref)
                })
                return
            }
            if (op.at("asked")) {
                if (!Awaited.all("question_waits_answer",
                                 { "answered": page.seenMoveAskSeq > op.witnessed("seenAtPress") }))
                    return
                op.input("closed", () => {
                    op.witness("kept", op.standing() && page.moveAsk === null)
                    op.witness("waiting", page.answerAsks.length)
                    if (op.stands === "box")
                        graphPane.stopNaming()
                    else
                        page.stopRowAsk()
                })
                return
            }
            // Down with the move's question standing, or with nothing left to raise and no bar: a build that let the
            // move's question take the other's place closed it above, and is judged on its line, not the watchdog.
            op.complete({
                "name": "question_waits_raised",
                "when": () => ({ "ready": graphPane.askCard.settled && page.moveAsk !== null
                                          || graphPane.askCard.shut && page.answerAsks.length === 0 }),
                "report": () => "question_waits kept=" + op.witnessed("kept")
                                + " waiting=" + op.witnessed("waiting")
                                + " raised=" + (page.moveAsk === null ? "" : page.moveAsk.local) })
        }
    }
    // The carry-the-upstream question, read once the bar has settled. A run that answers it claims the bar as it stood
    // when answered (`bar`, kept before the answer takes it down), said by whichever completes the run: the write
    // barrier, or this operation where `leave` writes nothing.
    PageStage {
        id: localUpstreamAskTimer
        name: "local_upstream_ask"
        /// Which of the three answers the run picks — or `gone`, which picks none —, empty for the bar as it comes
        /// down.
        property string pick: ""
        /// Whether the picked answer is then given to the bar.
        property bool answers: false
        /// Whether a hand goes on the pill (`-tip`) — a beat after the pick, so the tip sits against the picked word.
        property bool points: false
        /// Whether the old upstream's row is taken away while the bar stands (`:gone`), and that row's name.
        property bool gone: false
        /// Whether the chooser's list is put down (`:open`).
        property bool opens: false
        property string spokenFor: ""
        /// Whether that upstream was gone from the list before the rename (`--preset gone-out`): the bar comes down
        /// on the two answers.
        property bool lost: false
        /// …and the remote branch the new name would be (`:gone`).
        property string comes: ""
        /// What the answer to the turned bar wrote, read off the listing behind it: the upstream the branch names
        /// now — no row answers to it, so it is the gone one's seat —, and whether anything went up.
        function written() {
            if (!localUpstreamAskTimer.gone)
                return ""
            const read = branchesModel.readingOf(worktree.branch)
            return " upstream=" + (read !== undefined && read.gone ? read.upstream : "")
                   + " sent=" + (acts.remotesModel.oidOfName(localUpstreamAskTimer.comes) !== "")
        }
        function line() {
            return driver.carryWords("branch", localUpstreamAskTimer.pick)
                   + (localUpstreamAskTimer.points ? " tip=" + graphPane.askCard.tipStanding : "")
                   // The line under the heading is the gone pair's own, and the refused rows': `rows=` alone could be
                   // a list not yet in.
                   + (localUpstreamAskTimer.gone || localUpstreamAskTimer.lost || driver.carryRefused() > 0
                      ? " line=" + (graphPane.askDetail !== "") : "")
                   + (localUpstreamAskTimer.opens ? " open=" + localUpstreamAskTimer.listDown() : "")
        }
        /// The chooser's list standing, read off the popup itself.
        function listDown() {
            const field = graphPane.askForm ? graphPane.askForm.pick : null
            return Boolean(field && field.popup.visible)
        }
        /// The bar settled, the tip up for a run that points at the pill, and the list down for one that opens it.
        function standing() {
            return { "bar": graphPane.askCard.settled,
                     "tip": !localUpstreamAskTimer.points || graphPane.askCard.tipStanding,
                     "open": !localUpstreamAskTimer.opens || localUpstreamAskTimer.listDown() }
        }
        onTriggered: {
            const op = localUpstreamAskTimer
            if (op.at("answered")) {
                // `leave` writes nothing: the end is the bar going back up, not a barrier.
                op.complete({ "name": "local_upstream_shut", "when": () => ({ "shut": graphPane.askCard.shut }),
                              "report": () => driver.verbReport() })
                return
            }
            if (!op.at("said")) {
                if (!Awaited.all("local_upstream_ask_ready", { "bar": graphPane.askCard.settled }))
                    return
                if (op.gone && op.at("start")) {
                    // As a terminal would, with nothing of the window's asked: the ref the old upstream's row is.
                    op.input("removed", () => Harness.runGit(
                        repoTab.repoPath,
                        ["update-ref", "-d", "refs/remotes/" + op.spokenFor].join("\n")).startsWith("0 "))
                    return
                }
                if (op.gone && op.at("removed")) {
                    // The read that notices it, asked for once: nothing of the window's wrote.
                    op.input("reread", () => {
                        repoTab.refreshQuick()
                        return true
                    })
                    return
                }
                if (op.gone && op.at("reread")) {
                    // The row out of the list, and the bar turned with it and at rest again.
                    if (!Awaited.all("local_upstream_gone", {
                        "row": acts.remotesModel.oidOfName(op.spokenFor) === "",
                        "line": graphPane.askDetail !== "",
                        "bar": graphPane.askCard.settled })
                        || !op.advance("turned", () => "rename_carry step=turned gone=" + op.spokenFor))
                        return
                }
                if (op.opens && op.at("start")) {
                    // Through the field's own door (`AppCombo.pressField`), which a press on it takes; once only, as
                    // the door opens and shuts. The form's `Loader` is a frame behind the bar, so it is asked again
                    // until it is there.
                    op.input("opened", () => {
                        const field = graphPane.askForm ? graphPane.askForm.pick : null
                        if (!field)
                            return false
                        field.pressField()
                        return true
                    })
                    return
                }
                if (op.pick !== "" && !op.gone && op.at("start")) {
                    // Through the field's own door (`RenameCarryFlow.pickChoice` — no injected click opens a popup
                    // offscreen), re-applied until it takes: the form's `Loader` is a frame behind the bar. The beats
                    // after it are the bar re-dressing around the choice.
                    op.input("picked", () => page.pickCarryChoice(driver.carryChoiceIndex(op.pick)))
                    return
                }
                if (op.points && (op.at("start") || op.at("picked"))) {
                    // For a run that stalls at the tip: `pill=` is the answer worn, `words=` whether it has a tip.
                    op.input("pointed", () => {
                        graphPane.askCard.pointedAt = true
                    }, () => "rename_carry step=pointed pill=" + graphPane.askCard.accept
                             + " words=" + (graphPane.askCard.tip !== ""))
                    return
                }
                // Put back on every beat until the tip stands: it is the hand the tip opens for.
                if (op.points && op.at("pointed") && !op.input("tipped", () => {
                    graphPane.askCard.pointedAt = true
                    return graphPane.askCard.tipStanding
                }))
                    return
                if (!op.answers) {
                    op.complete({ "name": "local_upstream_ask_ready", "when": () => op.standing(),
                                  "report": () => op.line() })
                    return
                }
                // The bar as it stands, before the answer takes it down.
                if (!Awaited.all("local_upstream_ask_ready", op.standing()) || !op.advance("said", () => op.line()))
                    return
                op.witness("bar", op.line())
                driver.reportAtCompletion(() => localUpstreamAskTimer.witnessed("bar")
                                                + localUpstreamAskTimer.written())
            }
            // Held or clicked, as the bar asks; a press that did not take is pressed again on the next beat.
            const held = graphPane.askHold
            if (!op.input("answered", () => {
                    if (held)
                        return driver.holdToEnd(graphPane)
                    if (op.pick === "leave") {
                        page.answerRowAsk()
                        return true
                    }
                    return driver.pressWrite("answer-ask", () => { page.answerRowAsk(); return true })
                }))
                return
            // `leave` writes nothing: the beats above wait for the bar to go back up, not for a barrier.
            if (!held && op.pick === "leave")
                return
            op.stop()
            writeBarrier.start()
        }
    }
    // Swept only once settled — on its way down the bar's words are at another width. `words=` keeps a green run
    // on an empty bar from passing for one on a question.
    PageStage {
        id: askSweepTimer
        name: "ask_sweep"
        onTriggered: {
            const op = askSweepTimer
            if (op.at("start")) {
                if (!Awaited.all("ask_sweep_ready", { "ready": graphPane.askCard.settled }))
                    return
                // The sweep is the run's input — a hand's gesture from every point of the bar's air — and what it came
                // away with is its witness (`swept`).
                op.input("swept", () => {
                    op.witness("swept", graphPane.askCard.pad.sweepAir(7, "words=" + (graphPane.askCard.label !== "")))
                })
            }
            op.complete({ "name": "ask_sweep_ready", "when": () => ({ "ready": graphPane.askCard.settled }),
                          "report": () => "ask_sweep " + op.witnessed("swept") })
        }
    }
    PageStage {
        id: switchLandsTimer
        name: "switch_lands"
        order: ["pressed"]
        property string branch: ""
        property int stashes: -1
        /// The unstaged file whose diff stands over the graph as the move is pressed; `""` for none.
        property string path: ""
        // `conflicts=` is the status the write's settle brings (`session::write::settle_after`): a pop that conflicted
        // leaves its entry, and the entry lands with the refs before the status does. `log=`: a refused move raises
        // the command log (デザイン規約 §git が言ったことを読む場所), and a shut panel frames like one never raised.
        onTriggered: {
            const op = switchLandsTimer
            if (op.at("start")) {
                if (!Awaited.all("switch_lands_press", {
                        "diff": op.path === "" || (page.diffPath === op.path && diffPane.diffSettled()) }))
                    return
                // Through the write barrier: the landing is the status the write's settle brings.
                op.input("pressed", () => driver.pressWrite("switch-lands",
                                                            () => page.switchToRef("branch", op.branch) === true))
                return
            }
            op.complete({
                "name": "switch_lands_ready",
                "when": () => ({
                    "written": driver.wroteAndSettled(),
                    "branch": worktree.branch === op.branch,
                    "stashes": op.stashes < 0 || stashesModel.total === op.stashes,
                    "bar": !page.noticeCard.open || page.noticeCard.settled,
                    "page": PageSettled.settled(page) }),
                "report": () => "switch_landed branch=" + worktree.branch
                                + " stashes=" + stashesModel.total
                                + " wanted=" + op.stashes
                                + " conflicts=" + worktree.conflictCount
                                + " log=" + page.commandsOpen
                                + " diff=" + page.diffShown })
        }
    }
    // `landed=` first, then the bar as it stands (`noticeLine`): `open=false` where git set the branch to track the
    // reading, the bar's words where it did not.
    PageStage {
        id: switchRemoteTimer
        name: "switch_remote"
        /// The local branch the press lands on (`RowReach::local`).
        property string branch: ""
        onTriggered: switchRemoteTimer.complete({
            "name": "switch_remote_ready",
            "when": () => ({
                "written": driver.wroteAndSettled(),
                "branch": worktree.branch === switchRemoteTimer.branch,
                "bar": !page.noticeCard.open || page.noticeCard.settled,
                "page": PageSettled.settled(page) }),
            "report": () => "switch_remote landed=" + (worktree.branch === switchRemoteTimer.branch)
                            + " " + driver.noticeLine() })
    }
    // The claim is `held=` (the second press turned away): gated and ungated builds frame alike. `writes=` counts the
    // same claim from the write side, read once the tree has settled.
    PageStage {
        id: switchTwiceTimer
        name: "switch_twice"
        property string branch: ""
        property bool held: false
        property int writesBefore: 0
        onTriggered: switchTwiceTimer.complete({
            "name": "switch_twice_ready",
            "when": () => ({
                "ready": !(repoTab.busyCount !== 0 || worktree.branch !== switchTwiceTimer.branch),
                "page": PageSettled.settled(page) }),
            "report": () => "switch_twice held=" + switchTwiceTimer.held
                            + " writes=" + (repoTab.writeSeq - switchTwiceTimer.writesBefore)
                            + " branch=" + worktree.branch
                            + " log=" + page.commandsOpen })
    }
    // The page stays through the restand (`Hub::restand_tab`), so this driver reads the answer. Any end ends the run: a
    // build that raised a bar instead never moves the tab, and `bar=` is what it fails on; a press turned away
    // (`went=false`, `back=false`) moves nothing either.
    PageStage {
        id: switchHeldTimer
        name: "switch_held"
        property string branch: ""
        property string wanted: ""
        /// The branch out where the run starts, and that worktree: where the press back goes.
        property string home: ""
        property string homePath: ""
        /// The presses made under this window's held commit, there and back.
        property bool busy: false
        /// What the page goes on owing at the end: back where the commit runs, the look at that worktree's branch the
        /// arrival is owed waits for the commit (`WorktreeBranchFlow.doorOpen`); nothing drawn waits with it.
        readonly property var owed: switchHeldTimer.busy ? ["landing"] : []
        function standsAt(path) {
            return path !== "" && GitFacts.samePath(repoTab.repoPath, path)
        }
        /// What a press answered, or the row raised before it said: false too where the run ended before it.
        function said(fact) {
            return switchHeldTimer.kept(fact) && switchHeldTimer.witnessed(fact)
        }
        function turnedAway() {
            const op = switchHeldTimer
            return graphPane.askCard.settled || ["went", "back"].some(press => op.kept(press) && !op.witnessed(press))
        }
        function raiseRow(stage, branch) {
            switchHeldTimer.input(stage, () => page.openRefMenu("branch", branch, branch,
                                                                branchesModel.oidOfName(branch)))
        }
        /// The press on `branch`, kept as `fact`: the graph's double-click, or under the commit its row in the menu
        /// standing, what the row says kept first. A row's press has no answer, and one the page turns away is told at
        /// once (`RepoPage.pressHeld`).
        function pressBranch(fact, branch) {
            const op = switchHeldTimer
            op.input(fact, () => {
                if (!op.busy) {
                    op.witness(fact, page.switchToRef("branch", branch) === true)
                    return
                }
                op.witness(fact + "_live", !refSwitchItem.blocked)
                op.witness(fact, driver.pressRow(refSwitchItem) && !page.noticeCard.open)
            })
        }
        /// The commit put out, then there and back under it, each by its row raised and its press.
        function roundUnderCommit() {
            const op = switchHeldTimer
            if (op.at("start")) {
                if (Awaited.all("switch_held_idle", { "live": driver.menusLive(), "page": PageSettled.settled(page) }))
                    op.input("sent", () => driver.pressCommitSaying("chore: held by a hook"))
            } else if (op.at("sent")) {
                if (Awaited.all("switch_held_out", { "out": repoTab.busyCount !== 0 }))
                    op.raiseRow("raised", op.branch)
            } else if (op.at("went")) {
                if (Awaited.all("switch_held_there", { "stood": op.standsAt(op.wanted),
                                                       "page": PageSettled.settled(page) }))
                    op.raiseRow("raised_back", op.home)
            } else if (Awaited.all("switch_held_menu", { "menu": refMenu.opened })) {
                if (op.at("raised"))
                    op.pressBranch("went", op.branch)
                else
                    op.pressBranch("back", op.home)
            }
        }
        onTriggered: {
            const op = switchHeldTimer
            const last = op.busy ? "back" : "went"
            if (!op.at(last) && !op.turnedAway()) {
                if (op.busy)
                    op.roundUnderCommit()
                else
                    op.pressBranch("went", op.branch)
                return
            }
            op.complete({
                "name": "switch_held_ended",
                "when": () => ({
                    "ended": op.turnedAway() || (op.standsAt(op.busy ? op.homePath : op.wanted)
                                                 && PageSettled.missing(page).every(read => op.owed.includes(read))) }),
                "report": () => "switch_held stood=" + (op.said("back") || op.standsAt(op.wanted))
                                + " bar=" + graphPane.askCard.settled
                                + " went=" + op.said("went")
                                + (op.busy ? " live=" + op.said("went_live")
                                             + " back=" + op.said("back")
                                             + " back_live=" + op.said("back_live")
                                             + " home=" + op.standsAt(op.homePath)
                                             + " out=" + (repoTab.writesOutIds().length > 0)
                                             + " lit=" + WorktreeStand.lightsTheRead(page) : "")
                                + " wanted=" + op.wanted
                                + " where=" + repoTab.repoPath,
                "arriving": op.owed })
        }
    }
    // Waited on all the way down (`AskBar.settled`): while it opens, the bar is a red line with no words in it.
    PageStage {
        id: switchStoppedTimer
        name: "switch_stopped"
        property bool go: false
        /// The press's own answer (`switchToRef`): false is a press turned away, which raised no bar to wait for.
        property bool pressed: false
        function line() {
            return "switch_stopped code=" + graphPane.askCode
                   + " accept=" + graphPane.askCard.accept
                   + " hold=" + graphPane.askHold
                   + " bang=" + graphPane.askAlert
                   + " op=" + worktree.opCommand
                   + " branch=" + worktree.branch
                   + " log=" + page.commandsOpen
                   + " pressed=" + switchStoppedTimer.pressed
                   // `open`, raised as the question is asked (`GraphPane.startAsking`), not `settled`: a bar on its way
                   // down still reads unsettled.
                   + " bar=" + graphPane.askCard.open
        }
        onTriggered: {
            const op = switchStoppedTimer
            if (op.at("start")) {
                if (!op.go) {
                    op.complete({ "name": "switch_stopped_ready",
                                  "when": () => ({ "ready": !op.pressed || graphPane.askCard.settled }),
                                  "report": () => op.line() })
                    return
                }
                if (!Awaited.all("switch_stopped_ready", { "ready": graphPane.askCard.settled }))
                    return
                // The bar as it stopped, before the answer takes it down.
                if (!op.advance("stopped", () => op.line()))
                    return
            }
            // Held or clicked, as the bar asks — a held pill ignores a click, a click pill has no hold. Each way in
            // arms its own watch; a press that did not take is pressed again on the next beat.
            if (!op.input("answered", () => {
                    if (graphPane.askHold)
                        return driver.holdToEnd(graphPane)
                    return driver.pressWrite("answer-ask", () => {
                        page.answerRowAsk()
                        return true
                    })
                }))
                return
            op.stop()
            switchStoppedLandedTimer.start()
        }
    }
    // The way cleared under the standing question from this window (`switch-cleared`): the bar as it stands once
    // nothing is in the way, read past the write and past the landing an emptied tree makes.
    PageStage {
        id: switchClearedTimer
        name: "switch_cleared"
        /// `resolve` (the bucket's `Mark all resolved`) or `abort` (the exit card's `--abort`).
        property string how: ""
        /// The press's own answer (`switchToRef`): false is a press turned away, which raised no bar.
        property bool pressed: false
        function line() {
            return "switch_cleared bar=" + graphPane.askCard.open
                   + " code=" + graphPane.askCode
                   + " neutral=" + graphPane.askNeutral
                   + " hold=" + graphPane.askHold
                   + " op=" + worktree.opCommand
                   + " detail=" + graphPane.askDetail
        }
        onTriggered: {
            const op = switchClearedTimer
            if (op.at("start")) {
                if (!Awaited.all("switch_cleared_asked", { "asked": op.pressed && graphPane.askCard.settled }))
                    return
                // The bar as the move raised it, before the way clears.
                if (!op.advance("asked", () => op.line()))
                    return
            }
            if (op.at("asked")) {
                if (!op.input("cleared", () => driver.pressWrite("switch-cleared", () => {
                        if (op.how === "abort")
                            return wipPane.completeOpExit("--abort")
                        repoTab.stageConflicted()
                        return true
                    })))
                    return
            }
            op.complete({
                "name": "switch_cleared_ready",
                "when": () => ({
                    "written": driver.wroteAndSettled(),
                    "clear": !worktree.movesBlocked,
                    "landed": !page.pageLanding && (op.how !== "abort" || !worktree.wipRowStands),
                    "bar": !graphPane.askCard.open || graphPane.askCard.settled,
                    "page": PageSettled.settled(page) }),
                "report": () => op.line() })
        }
    }
    // The reading turned under the standing question (`switch-remote-turned`): the bar as the press raised it, the
    // refspecs taken away from outside and read back as no one's, and the pill pressed — the move it sends read past
    // its write, wherever it landed.
    PageStage {
        id: switchTurnedTimer
        name: "switch_turned"
        order: ["asked", "unowned", "reread", "turned", "answered"]
        /// The remote branch pressed, `<remote>/<branch>`.
        property string ref: ""
        /// The branch HEAD was on at the press: the move lands off it.
        property string from: ""
        /// The press's own answer (`switchToRef`): false is a press turned away, which raised no bar.
        property bool pressed: false
        readonly property string remote: switchTurnedTimer.ref.split("/")[0]
        function owning() {
            return remotesModel.reachOf("remote", switchTurnedTimer.ref).owning
        }
        function line() {
            return "switch_turned bar=" + graphPane.askCard.open
                   + " owning=" + switchTurnedTimer.owning()
                   + " op=" + worktree.opCommand
                   + " branch=" + worktree.branch
        }
        onTriggered: {
            const op = switchTurnedTimer
            if (op.at("start")) {
                if (!Awaited.all("switch_turned_asked", { "asked": op.pressed && graphPane.askCard.settled })
                    || !op.advance("asked", () => op.line() + " code=" + graphPane.askCode))
                    return
            }
            if (op.at("asked")) {
                // As a terminal would, with nothing of the window's asked: the remote keeps its name and URL, and
                // fetches nothing into its readings any more.
                op.input("unowned", () => Harness.runGit(
                    repoTab.repoPath,
                    ["config", "--unset-all", "remote." + op.remote + ".fetch"].join("\n")).startsWith("0 "))
                return
            }
            if (op.at("unowned")) {
                // The read that notices it (the config file's stamp), asked for once: nothing of the window's wrote.
                op.input("reread", () => {
                    repoTab.refreshQuick()
                    return true
                })
                return
            }
            if (op.at("reread")) {
                if (!Awaited.all("switch_turned_unowned", {
                        "turned": op.owning() === "nobody",
                        "bar": graphPane.askCard.settled,
                        "open": graphPane.askAnswerable })
                    || !op.advance("turned", () => op.line()))
                    return
            }
            // Held or clicked, as the bar asks (`switch-stopped-go`'s answer).
            if (op.at("turned") && !op.input("answered", () => {
                    if (graphPane.askHold)
                        return driver.holdToEnd(graphPane)
                    return driver.pressWrite("answer-ask", () => {
                        page.answerRowAsk()
                        return true
                    })
                }))
                return
            op.complete({
                "name": "switch_turned_ready",
                "when": () => ({
                    "written": driver.wroteAndSettled(),
                    "done": worktree.opCommand === "",
                    "shut": graphPane.askCard.shut,
                    "moved": worktree.branch !== op.from,
                    "bar": !page.noticeCard.open || page.noticeCard.settled,
                    "page": PageSettled.settled(page) }),
                "report": () => op.line() + " " + driver.noticeLine() })
        }
    }
    // Where the answer put the reader: past the write's answer, and the stash count waited for (`switch-lands`).
    PageStage {
        id: switchStoppedLandedTimer
        name: "switch_stopped_landed"
        /// The stash count waited for, off the run's `<branch>[:<stashes>]`; -1 where none is named.
        readonly property int stashes: {
            const leave = Harness.autoActArg.split(":")
            const ours = ["switch-stopped-go", "switch-conflicted-go"].indexOf(Harness.autoAct) >= 0
            return ours && leave.length > 1 ? Number(leave[1]) : -1
        }
        onTriggered: switchStoppedLandedTimer.complete({
            "name": "switch_stopped_landed_ready",
            "when": () => ({
                "written": driver.wroteAndSettled(),
                "done": worktree.opCommand === "",
                "shut": graphPane.askCard.shut,
                "stashes": switchStoppedLandedTimer.stashes < 0
                    || stashesModel.total === switchStoppedLandedTimer.stashes,
                "page": PageSettled.settled(page) }),
            "report": () => "switch_stopped_landed branch=" + worktree.branch
                            + " op=" + worktree.opCommand
                            + " conflicts=" + worktree.conflictCount
                            + " stashes=" + stashesModel.total
                            + " wanted=" + switchStoppedLandedTimer.stashes
                            + " log=" + page.commandsOpen })
    }
    PageStage {
        id: switchMarkTimer
        name: "switch_mark"
        property string want: ""
        // `indent=`: without the menu's row-head seat the `!` draws over the menu's edge (`AppMenu.leadSeat`).
        onTriggered: switchMarkTimer.complete({
            "name": "switch_mark_ready",
            "when": () => ({ "ready": refMenu.opened }),
            "report": () => "switch_mark offered=" + refSwitchItem.offered
                            + " asks=" + refSwitchItem.asks
                            + " want=" + switchMarkTimer.want
                            + " indent=" + (refMenu.leadSeat > 0) })
    }
    /// `set-upstream…` (`UpstreamFlow`): the form loads as the bar opens, so nothing is answered before
    /// `AskBar.settled`.
    ///
    /// The forms. Bare `set-upstream <branch>` is the question as it opens; its claim (`there=true`) needs a branch
    /// whose counterpart is here (`feature/topic-a`) — `feature/new-thing` opens on the default remote and its own
    /// name, `there=false`. `:missing` types a name not here, answerable all the same: only the line changes, frame and
    /// pill stay plain. `-list` drops the box's list (what it holds is overlay.png's); the remote the question opens on
    /// needs fetched branches, or `open=true` never comes and the run waits out its watchdog. `-go` answers once
    /// answerable (`set-upstream-go 'feature/new-thing:carried' --preset unpublished`); `-enter` gives the same answer
    /// with Enter in the box (デザイン規約 §立っている質問は 1 か所で聞く). A bare trailing `:` empties the box: on a
    /// branch with an upstream (`feature/mine: --preset others-behind`) the question turns into `Unset`, which `-go`
    /// holds through its two presses (the picture: the row's ↑ and cloud gone); on one without (`scratch` / `scratch:`)
    /// it stays the `Set` question, unpressable once emptied — read the pair.
    PageStage {
        id: upstreamAskTimer
        name: "upstream_ask"
        property bool answers: false
        /// Answers with Enter in the name box instead of the pill (`UpstreamFlow.enterBranch` raises the box's
        /// `accepted`; that a real Enter raises it is `tst_appcombo`'s), so the write barrier is the whole claim.
        property bool byKey: false
        /// Drops the name box's list first, through the press's own door (`UpstreamFlow.openBranches`) — no
        /// injected click reaches a popup offscreen.
        property bool lists: false
        /// Whether the run writes a name into the box at all — `wantName` may be the empty one.
        property bool types: false
        property string wantName: ""
        // `there=` is whether the answered name exists here — it drives the bar's line, not the pill (a name not here
        // is an answer: `UpstreamFlow.targetIsThere`). `unsetting=` / `pill=`: an emptied name turns the
        // question into taking the upstream off, the pill read off the bar itself; `presses=` its count (0 = a click).
        // `rows=` (the chosen remote's branches held here) / `open=`: an empty list and an unplumbed one frame alike.
        // `says=`: the bar's line, read off the bar too — last, being words.
        function line() {
            return "upstream branch=" + upstreamFlow.branch
                   + " remote=" + upstreamFlow.remote
                   + " rows=" + upstreamFlow.branches.length
                   + " open=" + upstreamFlow.branchesOpen()
                   + " name=" + upstreamFlow.branchName
                   + " there=" + upstreamFlow.targetIsThere
                   + " answerable=" + graphPane.askAnswerable
                   + " unsetting=" + upstreamFlow.unsetting
                   + " pill=" + graphPane.askCard.accept
                   + " presses=" + graphPane.askCard.holdPresses
                   + " says=" + graphPane.askCard.detail
        }
        /// The bar settled with what the run asked of it. The popup opens a turn after the press
        /// (`AppCombo.pressField`), so the popup itself is read.
        function asked() {
            return {
                "ready": graphPane.askCard.settled,
                "open": !upstreamAskTimer.lists || upstreamFlow.branchesOpen(),
                "answerable": !upstreamAskTimer.answers || graphPane.askAnswerable }
        }
        onTriggered: {
            const op = upstreamAskTimer
            if (!op.at("said")) {
                if (!Awaited.all("upstream_ask_ready", { "ready": graphPane.askCard.settled }))
                    return
                if (op.types && op.at("start")) {
                    op.input("typed", () => {
                        upstreamFlow.setBranchName(op.wantName)
                    })
                    return
                }
                if (op.lists && !op.at("dropped")) {
                    // Gone in only if the door was there; a form without its name box yet is asked again next tick.
                    op.input("dropped", () => upstreamFlow.openBranches())
                    return
                }
                if (!op.answers) {
                    op.complete({ "name": "upstream_ask_set", "when": () => op.asked(), "report": () => op.line() })
                    return
                }
                if (!Awaited.all("upstream_ask_set", op.asked()))
                    return
                // The bar as it stands, before the answer takes it down: the run's claim, kept for the write barrier
                // that completes it (judged before the press — whether the question was answerable when answered).
                if (!op.advance("said", () => op.line()))
                    return
                op.witness("bar", op.line())
                driver.reportAtCompletion(() => upstreamAskTimer.witnessed("bar"))
            }
            // The gesture a person is given: a held pill is not answered by a click, nor by a key (a run of `-enter`
            // on one waits out the watchdog by rule). A press that did not take is pressed again on the next beat.
            if (!op.input("answered", () => {
                    if (graphPane.askHold && !op.byKey)
                        return driver.holdToEnd(graphPane)
                    return driver.pressWrite("answer-ask", () => {
                        if (op.byKey)
                            return upstreamFlow.enterBranch()
                        page.answerRowAsk()
                        return true
                    })
                }))
                return
            op.stop()
            upstreamShutTimer.start()
        }
    }
    // The bar goes back up as the question is answered: the write barrier is waited from there, so the picture is not
    // of the bar half way up (`AskBar.shut`).
    PageStage {
        id: upstreamShutTimer
        name: "upstream_shut"
        order: ["shut"]
        onTriggered: {
            if (!Awaited.all("upstream_shut_ready", { "shut": graphPane.askCard.shut }))
                return
            if (!upstreamShutTimer.advance("shut"))
                return
            upstreamShutTimer.stop()
            writeBarrier.start()
        }
    }
    /// `unset-upstream[-go]`: the card goes up once nothing is out (a card raised under a write greys its rows), the
    /// row is read off it, and `-go` presses it through to the listing the write's refresh publishes. A gone upstream
    /// (`[gone]`, `release-1.2 --preset gone`) is taken off the same way; the picture is the row's warning cloud gone.
    PageStage {
        id: unsetUpstreamTimer
        name: "unset_upstream"
        order: ["opened"]
        property string branch: ""
        property bool onChip: false
        property bool goes: false
        /// The card the run stands up: the entrance's own BRANCH card.
        function card() {
            return unsetUpstreamTimer.onChip ? commitBranchCard : refBranchCard
        }
        /// The upstream the listing names for the branch now, listed or gone; empty for none.
        function upstream() {
            return branchesModel.cardOf("branch", unsetUpstreamTimer.branch, "", "").upstream
        }
        // The shape is fixed as the card opens: seat, chip, what it names, the plain delete's presses and ink.
        function line() {
            const row = unsetUpstreamTimer.card().unsetUpstreamItem
            return "unset_upstream where=" + (unsetUpstreamTimer.onChip ? "chip" : "row")
                   + " offered=" + row.offered
                   + " code=" + row.code
                   + " presses=" + row.holdPresses
                   + " plain=" + (row.holdTone === Theme.textPrimary)
                   + " words=" + row.words
        }
        onTriggered: {
            const op = unsetUpstreamTimer
            if (op.at("start")) {
                // The precondition is read here and nowhere else (app-ui.md §UI 自動化).
                if (!Awaited.all("unset_upstream_live", { "live": driver.menusLive() }))
                    return
                op.input("opened", () => {
                    const oid = branchesModel.oidOfName(op.branch)
                    if (op.onChip) {
                        page.openRowMenu(oid, { "kind": "branch", "name": op.branch })
                        commitMenu.openSub(commitBranchCard)
                    } else {
                        page.openRefMenu("branch", op.branch, op.branch, oid)
                        refMenu.openSub(refBranchCard)
                    }
                })
                return
            }
            // Read a beat after the card went up.
            if (!op.goes || !op.card().unsetUpstreamItem.offered) {
                op.complete({ "name": "unset_upstream_card", "when": () => ({}), "report": () => op.line() })
                return
            }
            // Said before the press, which closes the card (`RefBranchMenu`'s `onHeld`); the landing presses it.
            op.say(() => op.line())
            op.stop()
            unsetLandedTimer.start()
        }
    }
    // The row's press, then git's answer, judged on the branch's own row: the listing the write's refresh publishes
    // names no upstream for it, listed or gone (`NavSectionModel.cardOf`'s `upstream`).
    PageStage {
        id: unsetLandedTimer
        name: "unset_landed"
        order: ["pressed"]
        onTriggered: {
            const op = unsetLandedTimer
            if (op.at("start")) {
                op.input("pressed", () => driver.pressWrite("unset-upstream", () => driver.pressRow(
                    unsetUpstreamTimer.card().unsetUpstreamItem)))
                return
            }
            op.complete({
                "name": "unset_landed_ready",
                "when": () => ({
                    "ready": driver.wroteAndSettled(),
                    "page": PageSettled.settled(page),
                    "unnamed": unsetUpstreamTimer.upstream() === "" || driver.wroteRefused() }),
                "report": () => "unset_upstream_landed refused=" + driver.wroteRefused()
                                + " upstream=" + unsetUpstreamTimer.upstream() })
        }
    }
}
