pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui.hover

/// The things that stand over a page: the find bar, the command log, the settings dialog and
/// the avatar store.
// `Item` because `QtObject` has no default property to hold the timers below.
Item {
    id: acts

    /// `var`: typing it `AutoActDriver` would be circular — that file builds this one.
    required property var driver

    // The driver's own names, read once so the verbs can name them bare.
    readonly property var page: driver.page
    readonly property var repoTab: driver.repoTab
    readonly property var graphModel: driver.graphModel
    readonly property var detailsModel: driver.detailsModel
    readonly property var graphPane: driver.graphPane
    readonly property var detailsPane: driver.detailsPane
    // The command log's ground under its last row (`_PGG_AUTO_ACT=commands-sweep`), read off the panel while it is up.
    readonly property bool commandsHasGround: page.commandsPane !== null && page.commandsPane.hasGround
    readonly property real commandsGroundTop: page.commandsPane !== null ? page.commandsPane.groundTop : 0

    /// Runs `act` if it is one of this family's, and says whether it was.
    function run(act, arg) {
        if (act === "open-picker") {
            page.openRepositoryPicker()
        } else if (act === "settings") {
            page.settingsDialogRequested()
            AppBackend.setAutoFetchMinutes(Number(arg))
        } else if (act === "settings-git") {
            // The screen's other category, entered by the door the conflict menu and the app menu both use.
            page.gitSettingsRequested()
        } else if (act === "avatar-rest" || act === "avatar-hover"
                   || act === "avatar-assign" || act === "avatar-badge"
                   || act === "avatar-tip") {
            // The first ordinary commit — row 0 is WIP. `avatar-rest` is the identicon; `-hover` the pen badge
            // (`DetailsPane.avatarPointedAt`); `-badge` the badge pressed, opening the settings card with that author
            // in the box and the focus on `Choose avatar…`.
            page.activateRow(graphModel.oidAt(1), 1)
            if (act === "avatar-assign") {
                detailsPane.avatarPointedAt = true
                avatarAssignTimer.start()
            } else if (act === "avatar-badge") {
                avatarBadgeTimer.start()
            } else if (act === "avatar-tip") {
                avatarTipTimer.start()
            } else {
                // The details pane arrives a git subprocess later; a shot at the ask frames it loading.
                avatarShownTimer.hovers = act === "avatar-hover"
                avatarShownTimer.order = avatarShownTimer.hovers ? ["pointed"] : []
                avatarShownTimer.start()
            }
        } else if (act === "avatar-settings" || act === "avatar-combo"
                   || act === "avatar-row-lit" || act === "avatar-remove"
                   || act === "avatar-enter") {
            // The store starts empty each run, so the argument is filed first. The card and its completion are the
            // window's (`WindowAutoActDriver`).
            //
            // The argument (here and `avatar-assign`'s) is the picture's path, made a `file:` URL whole by the
            // product's own conversion (`Harness.fileUrl` = `urlpath::file_url`) and handed to `assignAvatar` as the
            // file picker's answer is. A path given by hand is one OS's (the container sees only `/work` and `/out`;
            // Git Bash rewrites `/work/…` into a Windows path — spell it `//work/…`), so such a run is no registered
            // line; xtask makes the picture when the argument is left out (`verify::repos`).
            page.activateRow(graphModel.oidAt(1), 1)
            if (arg !== "")
                avatarSeedTimer.start()
            else
                page.settingsDialogRequested()
        } else if (act === "find" || act === "find-next" || act === "find-prev") {
            // The key cannot be pressed from here; assigning the text runs the same search a keystroke runs.
            page.startFind()
            if (arg !== "")
                graphPane.findCard.query = arg
            if (act === "find-next")
                graphPane.findNext()
            else if (act === "find-prev")
                graphPane.findPrevious()
            // `width` / `cap`: the card may grow, but stops at a subject's first character — `cap` is the distance
            // to it, `width` must stay `spaceXs + spaceLg` inside it (`GraphPane`'s `maxWidth`). Read with the card
            // settled, by the completion `findSettled` makes. The width moves only for a long query (~70 characters);
            // a long one that matches needs long subjects — `demo-repo basic --at <path>`, two such commits, `--repo`.
            // `-prev` wraps: from the first match it answers the last; `-next` on a single match comes back to its
            // row (-1 fails). `clears=` (whether the graph steps down) and `find_settled shift=` (how far) are read
            // as a pair: `signed --preset co-authors` steps (`clears=true`, `shift=32`); `readme` on the same preset
            // and `feat --preset basic` do not. A query matching nothing dims every row and counts `0 / 0`, the frame
            // in no state colour, the card as wide as with matches. `150 --preset deep` dims HEAD's stand-in;
            // `find-prev 102 --preset deep` is the cut window's fade starting from a last row that missed (the
            // footer's line starts at that row's dimness). No spaces in the argument: a registered line is replayed
            // word by word.
            driver.reportAtCompletion(() => "find open=" + graphPane.findCard.open
                                             + " query=" + graphPane.findCard.query
                                             + " matches=" + graphPane.findCard.matches
                                             + " at=" + graphPane.findCard.atMatch
                                             + " row=" + graphPane.view.currentIndex
                                             + " selected=" + page.selectedOid.substring(0, 7)
                                             + " width=" + Math.round(graphPane.findCard.width)
                                             + " cap=" + Math.round(graphPane.width - graphPane.subjectTextX)
                                             + " clears=" + graphPane.findCard.findClears)
            findSettled.restart()
        } else if (act === "find-hint" || act === "find-hint-key") {
            // The note under the card waits for the typing to stop; `-key` holds the line's last character back and
            // presses it after the stop. `head:<n>` is the first n characters of HEAD's id — a fixture's ids differ
            // between the two OSes, and from one day to the next (its dates are counted back from the day it is
            // built). What those letters happen to match is no part of a line's promise: held back to two, an id
            // that starts `dd` finds every `add` among the subjects and the search takes the selection to one —
            // the row then shows a commit's files (`FileRowDelegate`), on that day alone.
            const line = arg.startsWith("head:")
                         ? graphModel.oidAt(graphModel.headRow).substring(0, Number(arg.slice(5)))
                         : arg
            page.startFind()
            findHinted.key = act === "find-hint-key" ? line.slice(-1) : ""
            findHinted.order = findHinted.key === "" ? [] : ["keyed"]
            graphPane.findCard.query = line.slice(0, line.length - findHinted.key.length)
            findHinted.start()
        } else if (act === "find-further") {
            // The note's press on a window that is cut, through the entrance the link takes (`FindBar.actOnNote`),
            // once the note stands; done when the step has landed and the search ran again.
            page.startFind()
            graphPane.findCard.query = arg
            findFurther.start()
        } else if (act === "find-scroll") {
            // The search drawn, then the list scrolled: rows come in on delegates handed on from rows just drawn
            // dimmed or lit, where one row's ink can carry into the next. `find` draws each row only once.
            page.startFind()
            graphPane.findCard.query = arg
            findScrolled.start()
        } else if (act === "band-find") {
            // Pressed at the mark itself (`TopBar.findNow`), not `RepoPage.startFind`, so a mark wired to nothing
            // fails. The mark is down while a plan stands over the graph: no press, nothing to latch.
            if (!driver.inputWent(page.pageBand.findNow()))
                return
            driver.reportAtCompletion(() => "band_find open=" + graphPane.findCard.open)
            findSettled.restart()
        } else if (act === "find-drop") {
            // A press landing elsewhere, entered where `FocusRelease.pressedAway` enters, with no place of its own
            // (= on none of ours). The argument is typed first: empty, the card goes with the press; a query, it
            // stays (規約 §コミットを探す).
            page.startFind()
            if (arg !== "")
                graphPane.findCard.query = arg
            page.releasePressedAway(null)
            findDropSettled.restart()
        } else if (act === "commands" || act === "commands-select" || act === "commands-copy"
                   || act === "commands-sweep" || act === "commands-word") {
            // Stage and unstage so the log has something in it (`commandsFillTimer`).
            page.showWip()
            page.toggleCommands()
            commandsFillTimer.start()
        } else if (act === "commands-fail" || act === "commands-clear" || act === "commands-fail-shut"
                   || act === "commands-escape") {
            // A real refusal in git's own words, which raises the panel by itself. `commands-fail-shut fold` folds the
            // left menu first: the folded seat's red is pictured that way (each of the `>_`'s seats shows its error
            // mode only through this verb).
            if (act === "commands-fail-shut" && arg === "fold")
                page.foldByHand(true)
            const nowhere = page.refFacts.leadOf("branch", "pgg-no-such-branch", "")
            repoTab.checkout(GitFacts.switchMove(nowhere, driver.worktree.standing, true).checkout, false)
            if (act === "commands-fail-shut")
                commandsShutTimer.start()
            else if (act === "commands-escape")
                commandsEscapeTimer.start()
        } else {
            return false
        }
        return true
    }
    /// The hand that drags over the log, and the key that takes what it picked
    /// (`_PGG_AUTO_ACT=commands-select` / `commands-copy`).
    function pickCommandText(fromRow, fromAt, toRow, toAt) {
        if (page.commandsPane !== null)
            page.commandsPane.pickText(fromRow, fromAt, toRow, toAt)
    }
    /// ...and the same hand started on the ground under the last row (`_PGG_AUTO_ACT=commands-sweep`).
    function sweepCommandGround(fraction) {
        return page.commandsPane !== null && page.commandsPane.sweepGround(fraction)
    }
    /// How much of the log is actually wearing the wash the drag left (`CommandsPane.washTally`) — the half of
    /// `commands-select` the picture cannot be judged on.
    function commandWashTally() {
        return page.commandsPane === null ? "worn=false rows=0 washed=0" : page.commandsPane.washTally()
    }
    function copyCommandText() {
        return page.commandsPane !== null && page.commandsPane.copySelection()
    }
    /// `commands-word` (規約 §右のペインの字は掴める): double-clicks on the log's newest two rows, by pixel through the
    /// calls the hand's handlers make, in the order Qt hands them over (`tst_textdoubleclick`): a press and its
    /// release, the second press (`takeAt`), the double behind it (`wordAt`), a drag (`followAt`), the release
    /// (`releaseText`). Each is read off the model's selection:
    ///
    ///  - `word=` one three quarters into the `t` of the older row's `git` takes `git`: a point on a character's right
    ///    half is still that character's (`LineRuler.unitAt`), where the nearest boundary would name the space after it.
    ///  - `hour=` one three quarters into the clock's second digit takes the two: a word stops at `:`, which the
    ///    nearest boundary would name.
    ///  - `gap=` one on the gap between the clock and the command takes nothing — its tab wears no wash.
    ///  - `run=` one on that `git` dragged into the newer row's `git` takes the older row from `git` on and the newer
    ///    up to its `git`, held against the rows' own columns joined as a copy joins them.
    ///
    /// The run is left standing for the picture.
    function commandWordTally() {
        const hand = page.commandsPane.textHand
        const model = page.pageCommands
        const older = model.rowsHeld() - 2
        const first = hand.view.itemAtIndex(older)
        const second = hand.view.itemAtIndex(older + 1)
        if (!first || !second)
            return "commands_word rows=" + model.rowsHeld()
        const middle = item => item.y - hand.view.contentY + item.lineHeight / 2
        // Three quarters across the character at `place` of `column` of row `row`.
        const into = (row, item, column, place) => {
            hand.ruler.hold(model.columnText(row, column), false)
            return Qt.point(hand.columnX(item, column) + (hand.ruler.xOf(place) + 3 * hand.ruler.xOf(place + 1)) / 4,
                            middle(item))
        }
        const doubled = (point, dragTo) => {
            hand.takeAt(point)
            hand.releaseText()
            hand.takeAt(point)
            hand.wordAt(point)
            if (dragTo)
                hand.followAt(dragTo)
            hand.releaseText()
            return model.selectionText()
        }
        const clock = model.columnText(older, hand.atClock)
        const out = model.columnText(older, hand.atOut)
        const want = model.columnText(older, hand.atCmd) + (out === "" ? "" : "\t" + out)
                     + "\n" + model.columnText(older + 1, hand.atClock) + "\tgit"
        const word = doubled(into(older, first, hand.atCmd, 2), null)
        const hour = doubled(into(older, first, hand.atClock, 1), null)
        const gap = doubled(Qt.point((first.clockEnd + first.cmdX) / 2, middle(first)), null)
        const run = doubled(into(older, first, hand.atCmd, 1), into(older + 1, second, hand.atCmd, 1))
        return "commands_word word=" + (word === "git")
               + " hour=" + (hour.length === 2 && hour === clock.slice(0, 2))
               + " gap=" + (gap === "")
               + " run=" + (run === want)
               + " rows=" + model.rowsHeld() + " took=" + JSON.stringify(run)
    }
    // The hover mark goes on once the face it marks is there.
    PageStage {
        id: avatarShownTimer
        name: "avatar_shown"
        property bool hovers: false
        onTriggered: {
            if (avatarShownTimer.hovers && avatarShownTimer.at("start")) {
                if (!Awaited.all("avatar_shown_ready", { "card": driver.cardSettled }))
                    return
                avatarShownTimer.input("pointed", () => {
                    detailsPane.avatarPointedAt = true
                })
            }
            avatarShownTimer.complete({ "name": "avatar_shown_ready", "when": () => ({ "card": driver.cardSettled }),
                                        "report": () => driver.verbReport() })
        }
    }
    // The badge's sentence, up only after `Metrics.tipDelayMs`. Read off the shared instance: the address it names
    // arrives late (`%1`), and a picture cannot tell a filled sentence from an empty one.
    PageStage {
        id: avatarTipTimer
        name: "avatar_tip"
        order: ["pointed"]
        onTriggered: {
            if (avatarTipTimer.at("start")) {
                if (!Awaited.all("avatar_tip_ready", { "card": driver.cardSettled }))
                    return
                avatarTipTimer.input("pointed", () => {
                    detailsPane.avatarPointedAt = true
                })
                return
            }
            avatarTipTimer.complete({
                "name": "avatar_tip_report_ready",
                "when": () => ({ "ready": Tips.box.visible }),
                "report": () => {
                    const tip = Tips.box
                    return "avatar_tip tip=" + tip.visible
                           + " named=" + (detailsModel.authorEmail !== ""
                                          && tip.text.indexOf(detailsModel.authorEmail) >= 0)
                           + " text=" + tip.text
                } })
        }
    }
    // The picture is filed against the details' author, so the details land first. It is read off disk
    // asynchronously, a beat after the write. The badge's sentence too (`avatar-tip`): the hand is on the face from the
    // start, the sentence comes up a rest after the face can take a picture (the author's address), and a write that
    // lands inside that rest would end the run before it. Read off the shared instance as `avatar-tip` reads it:
    // nothing else in this run asks for a tip.
    PageStage {
        id: avatarAssignTimer
        name: "avatar_assign"
        order: ["assigned"]
        onTriggered: {
            if (avatarAssignTimer.at("start")) {
                if (!Awaited.all("avatar_assign_ready", { "author": detailsModel.authorEmail !== "" }))
                    return
                avatarAssignTimer.input("assigned", () => {
                    AppBackend.assignAvatar(detailsModel.authorEmail,
                                            detailsModel.authorName,
                                            Harness.fileUrl(Harness.autoActArg))
                })
                return
            }
            avatarAssignTimer.complete({
                "name": "avatar",
                "when": () => ({ "picture": detailsModel.avatarUrl !== "" || AppBackend.avatarErrorKind !== "",
                                 "tip": Tips.box.visible }),
                "report": () => "avatar email=" + detailsModel.authorEmail
                                + " details=" + (detailsModel.avatarUrl !== "")
                                + " rows=" + graphModel.avatarRowCount()
                                + " error=" + AppBackend.avatarErrorKind })
        }
    }
    PageStage {
        id: avatarBadgeTimer
        name: "avatar_badge"
        order: ["clicked"]
        onTriggered: {
            if (avatarBadgeTimer.at("start")) {
                if (!Awaited.all("avatar_badge_ready", { "card": driver.cardSettled }))
                    return
                avatarBadgeTimer.input("clicked", () => {
                    detailsPane.avatarClicked()
                })
            }
            avatarBadgeTimer.complete({ "when": () => ({}), "report": () => driver.verbReport() })
        }
    }
    // Read once the card has faded in and the graph's step out from under it has landed: both are animated, and a shot
    // before the fade ends shows the row beneath through the card. `pin=` is HEAD's stand-in once the jump sent HEAD's
    // row off — `none`, `lit` or `dim`; one left lit photographs exactly like a match.
    PageStage {
        id: findSettled
        name: "find_settled"
        /// The card faded in and the graph stepped out from under it.
        function settled() {
            const card = graphPane.findCard
            return {
                "ready": !(!card.open || card.opacity < 1
                    || graphPane.findShift !== (card.findClears ? card.height : 0)),
                "page": PageSettled.settled(page) }
        }
        // After the dispatch's own line, as it was handed over.
        onTriggered: findSettled.complete({
            "name": "find_settled_ready",
            "when": () => findSettled.settled(),
            "report": () => {
                const pin = graphPane.headPin
                return driver.verbReport().concat([
                    "find_settled shift=" + Math.round(graphPane.findShift)
                    + " pin=" + (!pin.visible ? "none" : pin.wordsOpacity < 1 ? "dim" : "lit")])
            } })
    }
    // _PGG_AUTO_ACT=find-scroll: the scroll waits for the grab callback of the frame that drew the search
    // (rules/app-ui.md §UI 自動化). `grabbed=` says it did — otherwise the scroll lands in the same turn as the query
    // and the run is `find` again. Two screens: a jump builds the incoming rows before letting go of the outgoing
    // ones, so drawn delegates are handed on only on the second. Registered as `5 --preset deep`. The picture is read
    // at the lanes: dim on rows that missed, bright only where they pass a match (`GraphRowDelegate.dimmed`), and no
    // lane showing through a dimmed face — a lane lit on a miss, or dim on a match, is Canvas state leaking across
    // paints.
    //
    // Witnessed on the way: `grabbed`, whether the grab could be asked; `drawn`, kept by its callback when the frame
    // that drew the search is drawn — it answers in a later turn, past the press, while the generation still runs;
    // `moved`, whether the scroll moved the view.
    PageStage {
        id: findScrolled
        name: "find_scrolled"
        order: ["grab_asked", "scrolled"]
        onTriggered: {
            const op = findScrolled
            if (op.at("start")) {
                if (!Awaited.all("find_scrolled_ready", { "open": graphPane.findCard.open,
                                                          "searching": graphModel.searching }))
                    return
                op.input("grab_asked", () => {
                    op.witness("grabbed", graphPane.view.grabToImage(() => {
                        if (op.running)
                            op.witness("drawn", true)
                    }))
                })
                return
            }
            // A view that could not be grabbed scrolls without waiting for a frame, and says so (`grabbed=false`).
            if (!Awaited.all("find_scrolled_drawn", { "drawn": !op.witnessed("grabbed") || op.kept("drawn") }))
                return
            op.input("scrolled", () => {
                const view = graphPane.view
                const before = view.contentY
                view.contentY = before + view.height
                view.contentY = before + 2 * view.height
                op.witness("moved", view.contentY > before)
            })
            op.complete({
                "when": () => ({}),
                "report": () => {
                    const pin = graphPane.headPin
                    return "find_scroll grabbed=" + op.witnessed("grabbed") + " moved=" + op.witnessed("moved")
                           + " pin=" + (!pin.visible ? "none" : pin.wordsOpacity < 1 ? "dim" : "lit")
                           + " matches=" + graphPane.findCard.matches
                } })
        }
    }
    // _PGG_AUTO_ACT=find-hint / find-hint-key: waits on the card's own word that the typing stopped (`typingStopped`),
    // which a line with no note reaches all the same. `-key` then presses the held-back character, and the picture is
    // of that keystroke's frame — the note it took down (規約 §コミットを探す). The typing would stop again a tooltip's
    // wait later and the note come back, which a completion and a grab on a loaded machine outlast: the keystroke's
    // state is held to the picture (`FindBar.holdTyping`), the completion waits on it as it stands, and every picture
    // says it held (`find_hint_key_down`). `note=` is `FindBar.note`: the id's note first, else the no-results
    // sentence, in the same one-line seat. Picture-only arguments: `feat` (seven matches; the card's width) and `add`
    // (three matches beside the note — a word that reads as hex).
    PageStage {
        id: findHinted
        name: "find_hinted"
        property string key: ""
        /// The note taken down by the keystroke and the typing not stopped since.
        function keyedDown() {
            const card = graphPane.findCard
            return !card.noteShown && !card.typingStopped
        }
        /// The keystroke's line: whether the note stood when the held-back character went in (`before`, witnessed as
        /// it went in), and the card as it stands.
        function keyLine() {
            const card = graphPane.findCard
            return "find_hint_key before=" + findHinted.witnessed("before") + " after=" + card.noteShown
                   + " stopped=" + card.typingStopped + " query=" + card.query
        }
        onTriggered: {
            const op = findHinted
            if (op.at("start")) {
                if (op.key === "") {
                    op.complete({
                        "name": "find_hinted_ready",
                        "when": () => ({ "ready": graphPane.findCard.typingStopped }),
                        "report": () => {
                            const shown = graphPane.findCard
                            return "find_hint stopped=true shown=" + shown.noteShown + " matches=" + shown.matches
                                   + " query=" + shown.query + " note=" + shown.note
                        } })
                    return
                }
                if (!Awaited.all("find_hinted_ready", { "ready": graphPane.findCard.typingStopped }))
                    return
                op.input("keyed", () => {
                    const card = graphPane.findCard
                    op.witness("before", card.noteShown)
                    card.holdTyping = true
                    card.query = card.query + op.key
                    Awaited.claim("find_hint_key_down", () => op.keyedDown())
                })
                return
            }
            op.complete({ "name": "find_hint_key_settled",
                          "when": () => ({ "page": PageSettled.settled(page), "down": op.keyedDown() }),
                          "report": () => op.keyLine() })
        }
    }
    // _PGG_AUTO_ACT=find-further: the press waits for the note to stand with its acting words, then for the step it
    // asked for to land and the search to run again (`GraphFind.furtherFrom` going down). `before=` / `after=` are the
    // rows loaded either side of it — `before` witnessed as the press went in.
    PageStage {
        id: findFurther
        name: "find_further"
        order: ["acted"]
        /// The step landed and the search ran again.
        function landed() {
            const card = graphPane.findCard
            return {
                "grown": !graphModel.growing,
                "stepped": card.furtherFrom < 0,
                "typed": card.typingStopped,
                "page": PageSettled.settled(page) }
        }
        onTriggered: {
            const op = findFurther
            if (op.at("start")) {
                const card = graphPane.findCard
                if (!Awaited.all("find_further_note", { "note": card.noteShown, "acting": card.noteAction !== "" }))
                    return
                op.input("acted", () => {
                    op.witness("before", graphModel.rowTotal)
                    card.actOnNote()
                })
                return
            }
            // `focus=`: the caret stayed in the box; `at=`: the search went to what it found (0 where it stands on no
            // match).
            op.complete({
                "name": "find_further_landed",
                "when": () => op.landed(),
                "report": () => {
                    const landed = graphPane.findCard
                    return "find_further before=" + op.witnessed("before") + " after=" + graphModel.rowTotal
                           + " focus=" + landed.boxFocused + " truncated=" + graphModel.truncated
                           + " matches=" + landed.matches + " at=" + landed.atMatch + " note=" + landed.note
                } })
        }
    }
    // Shot at one end of the card's fade: caught in between, the card that stayed and the one leaving frame the same.
    PageStage {
        id: findDropSettled
        name: "find_drop_settled"
        onTriggered: findDropSettled.complete({
            "name": "find_drop_settled_ready",
            "when": () => ({ "ready": !(graphPane.findCard.opacity > 0 && graphPane.findCard.opacity < 1),
                             "page": PageSettled.settled(page) }),
            "report": () => "find_drop open=" + graphPane.findCard.open
                            + " shown=" + (graphPane.findCard.opacity > 0)
                            + " query=" + graphPane.findCard.query })
    }
    // The picture is filed against the details' author, so the details land first; the window completes the run.
    PageStage {
        id: avatarSeedTimer
        name: "avatar_seed"
        order: ["seeded"]
        onTriggered: {
            if (!Awaited.all("avatar_seed_ready", { "author": detailsModel.authorEmail !== "" }))
                return
            avatarSeedTimer.input("seeded", () => {
                AppBackend.assignAvatar(detailsModel.authorEmail,
                                        detailsModel.authorName,
                                        Harness.fileUrl(Harness.autoActArg))
                page.settingsDialogRequested()
            })
            avatarSeedTimer.stop()
        }
    }
    // _PGG_AUTO_ACT=commands-fail-shut: the red mark with the panel out of the way, which no other verb photographs.
    // Pressed at the `>_`'s own function, so a build where that press stopped reaching the page waits here.
    PageStage {
        id: commandsShutTimer
        name: "commands_shut"
        order: ["toggled"]
        onTriggered: {
            // Read only before the press: the panel going away is this verb's own answer (rules/app-ui.md §UI 自動化).
            if (commandsShutTimer.at("start")) {
                if (!Awaited.all("commands_shut_ready", { "wrong": page.commandsWrong, "shown": page.commandsShown }))
                    return
                commandsShutTimer.input("toggled", () => {
                    page.toggleCommands()
                })
                return
            }
            commandsShutTimer.complete({ "name": "commands_shut_shut", "when": () => ({ "shut": !page.commandsShown }),
                                         "report": () => "commands_shut wrong=" + page.commandsWrong
                                                         + " open=" + page.commandsShown
                                                         + " folded=" + page.sidebarCollapsed
                                                         + " mark=" + page.commandsMarkColor })
        }
    }
    // _PGG_AUTO_ACT=commands-escape: Esc on the panel a refusal raised (its fourth way out, `RepoPage.escapePressed`),
    // entered at `escapePressed` where `Keys.onEscapePressed` enters. **`took=` is the claim**: a key that fell
    // through to nobody would frame exactly like this — witnessed as the key went in.
    PageStage {
        id: commandsEscapeTimer
        name: "commands_escape"
        order: ["escaped"]
        onTriggered: {
            if (commandsEscapeTimer.at("start")) {
                if (!Awaited.all("commands_escape_ready", { "wrong": page.commandsWrong,
                                                            "shown": page.commandsShown }))
                    return
                commandsEscapeTimer.input("escaped", () => {
                    commandsEscapeTimer.witness("took", page.escapePressed())
                })
                return
            }
            // The mark goes with its panel; a red left behind is what a picture of the shut window cannot show.
            commandsEscapeTimer.complete({
                "name": "commands_escape_shut",
                "when": () => ({ "shut": !page.commandsShown, "page": PageSettled.settled(page) }),
                "report": () => "commands_escape took=" + commandsEscapeTimer.witnessed("took")
                                + " open=" + page.commandsShown
                                + " wrong=" + page.commandsWrong
                                + " mark=" + page.commandsMarkColor })
        }
    }
    // _PGG_AUTO_ACT=commands / commands-select / commands-copy / commands-sweep / commands-word: the log filled as a
    // hand fills it —
    // the unstaged heading's `Stage all`, then, once that press is through and the status after it drawn, the staged
    // heading's `Unstage all` (`WipPane.moveBucket`, the bands themselves: one a standing press holds down takes no
    // press). `commands` is pictured once both are in.
    PageStage {
        id: commandsFillTimer
        name: "commands_fill"
        order: ["staged", "unstaged"]
        onTriggered: {
            const op = commandsFillTimer
            if (op.at("start")) {
                // Pressed until the band takes it: it is not there before the rows are, nor live while the opening
                // fetch runs.
                op.input("staged", () => driver.pressWrite("stage-all", () => wipPane.moveBucket("unstaged")))
                return
            }
            if (!Awaited.all("commands_fill_through", { "written": driver.wroteAndSettled(),
                                                        "drawn": !repoTab.stagingUnseen }))
                return
            if (op.at("staged")) {
                op.input("unstaged", () => driver.pressWrite("unstage-all", () => wipPane.moveBucket("staged")))
                return
            }
            const act = Harness.autoAct
            if (act === "commands") {
                op.complete({ "when": () => ({ "page": PageSettled.settled(page) }),
                              "report": () => "commands_filled rows=" + page.pageCommands.rowsHeld() })
                return
            }
            op.stop()
            if (act === "commands-sweep") {
                commandsSweepTimer.start()
                return
            }
            if (act === "commands-word") {
                commandsWordTimer.start()
                return
            }
            commandsPickTimer.order = act === "commands-copy" ? ["stashed", "picked", "copied"] : ["stashed", "picked"]
            commandsPickTimer.start()
        }
    }
    // _PGG_AUTO_ACT=commands-select / commands-copy: a drag from the head of the first row to the end of the last —
    // all three columns and more than one row — then, for `-copy`, Ctrl+C. The picture after the press is the one
    // before it, so the report line is the whole judgment. **`perRow=` is the claim**: one clipboard
    // line per row. Tab-led lines are not counted: they are git's words under a failure, and which commands fail is
    // not the run's (a container reading the tree's real worktree gets `not a git repository`). One of the rows is a
    // command whose argument spans lines — a stash message of two paragraphs — and it copies as one line like any
    // other; that it is drawn as one is the picture's to show. `commands-select` stops with the wash standing: its
    // picture's point is the wash filling the gaps between the columns too, and `rows=` / `washed=` (rows built, rows
    // wearing the wash) are diagnosis. Neither needs `--allow-write-failure`.
    //
    // Started once the two writes that fill the log are through (`commandsFillTimer`). The stash goes in once the
    // band's own `stash` would take a press (`TopBar.stashLive` — down while a stage press stands,
    // `Words.stagingWait`, and until what a write left is read again): the slot behind it, with a message of two
    // paragraphs no box can type, and the watch armed for it holds it in turn. Everything is read in the branch that
    // acts (rules/app-ui.md §UI 自動化).
    //
    // `rows`, witnessed at the drag: the rows the drag spans, read off the model — the panel's `(N)` is the view's, a
    // frame behind in the tick a press lands in.
    PageStage {
        id: commandsPickTimer
        name: "commands_pick"
        onTriggered: {
            const op = commandsPickTimer
            // Two rows: the write barrier alone can let a tick through while an opening read is the only row.
            if (!Awaited.all("commands_pick", { "written": driver.wroteAndSettled(),
                                                "stashable": !op.at("start") || page.pageBand.stashLive,
                                                "shown": page.commandsShown,
                                                "idle": !page.pageCommands.running,
                                                "rows": page.pageCommands.rowsHeld() >= 2 }))
                return
            if (op.at("start")) {
                op.input("stashed", () => driver.pressWrite("stash", () => {
                    repoTab.pushStash("Two paragraphs\n\nin one row of the log")
                    return true
                }))
                return
            }
            op.input("picked", () => {
                const rows = op.witness("rows", page.pageCommands.rowsHeld())
                acts.pickCommandText(0, 0, rows - 1, driver.pastLineEnd)
            })
            if (Harness.autoAct === "commands-select") {
                // `holds=` is the model's selection, `worn=` what the rows draw of it (`CommandsPane.washTally`) —
                // either alone passes a broken run.
                op.complete({ "when": () => ({}),
                              "report": () => "commands_pick holds=" + (page.pageCommands.selectionText() !== "")
                                              + " " + acts.commandWashTally() + " held=" + op.witnessed("rows") })
                return
            }
            op.input("copied", () => {
                acts.copyCommandText()
            })
            op.complete({
                "when": () => ({}),
                "report": () => {
                    const rows = op.witnessed("rows")
                    const text = driver.clipboard.lastCopied
                    const lines = text === "" ? [] : text.split("\n")
                    const said = lines.filter(line => !line.startsWith("\t")).length
                    return "commands_copy perRow=" + (rows > 0 && said === rows)
                           + " rows=" + rows + " said=" + said + " lines=" + lines.length
                } })
        }
    }
    // _PGG_AUTO_ACT=commands-sweep: the same drag, started on the ground under the last row
    // (`CommandsTextSelect`). Nine starts, each judged over a cleared selection: a reach that works from one
    // spot hides at the middle, and one read at the end would report only the last try. `reach` / `tries`: how many of
    // the starts reached a row, and of how many, counted at the sweep. Set up as `commands-select` without the stash;
    // the drag runs from the ground up to the first row. Taking out `onRows`' two-step clamp (`TextPick`)
    // drops it to `reach=0/9`.
    PageStage {
        id: commandsSweepTimer
        name: "commands_sweep"
        order: ["swept"]
        onTriggered: {
            const op = commandsSweepTimer
            if (!Awaited.all("commands_sweep_ready", { "ready": driver.wroteAndSettled(),
                                                       "page": PageSettled.settled(page),
                                                       "shown": page.commandsShown,
                                                       "idle": !page.pageCommands.running,
                                                       "rows": page.pageCommands.rowsHeld() >= 2 }))
                return
            // The layout has to be still: rows arrive a frame ahead of the view, and a sweep aimed at ground about
            // to be a row lands on neither.
            const geom = Math.round(acts.commandsGroundTop) + "," + page.pageCommands.rowsHeld()
            if (!op.still("commands_sweep_geom", geom))
                return
            op.input("swept", () => {
                let reach = 0
                let tries = 0
                const across = [0.05, 0.5, 0.95]
                const down = [0.05, 0.5, 0.95]
                for (let i = 0; i < across.length; i++) {
                    for (let j = 0; j < down.length; j++) {
                        tries++
                        page.pageCommands.clearSelect()
                        if (acts.sweepCommandGround(Qt.point(across[i], down[j]))
                            && page.pageCommands.selectionText() !== "")
                            reach++
                    }
                }
                op.witness("reach", reach)
                op.witness("tries", tries)
            })
            // `ground=false`: the log fills the panel, and `reach=0/9` then says nothing.
            op.complete({ "when": () => ({}),
                          "report": () => "commands_sweep reach=" + op.witnessed("reach") + "/" + op.witnessed("tries")
                                          + " ground=" + acts.commandsHasGround
                                          + " rows=" + page.pageCommands.rowsHeld() })
        }
    }
    // _PGG_AUTO_ACT=commands-word: double-clicks on the log's newest two rows (`commandWordTally`), set up as
    // `commands-sweep` is. The picture is the run left standing: the wash from the older row's `git` to the newer's.
    PageStage {
        id: commandsWordTimer
        name: "commands_word"
        order: ["doubled"]
        onTriggered: {
            const op = commandsWordTimer
            if (!Awaited.all("commands_word_ready", { "ready": driver.wroteAndSettled(),
                                                      "page": PageSettled.settled(page),
                                                      "shown": page.commandsShown,
                                                      "idle": !page.pageCommands.running,
                                                      "rows": page.pageCommands.rowsHeld() >= 2 }))
                return
            // The rows have to be laid out and still: they arrive a frame ahead of the view.
            const geom = page.pageCommands.rowsHeld() + "," + Math.round(acts.commandsGroundTop)
            if (!op.still("commands_word_geom", geom))
                return
            op.input("doubled", () => {
                op.witness("doubled", acts.commandWordTally())
            })
            op.complete({ "when": () => ({}), "report": () => op.witnessed("doubled") })
        }
    }
}
