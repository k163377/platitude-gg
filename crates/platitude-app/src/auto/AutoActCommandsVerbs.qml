pragma ComponentBehavior: Bound

import QtQuick
import platitude

/// The command log (`CommandsPane`, デザイン規約 §git が言ったことを読む場所): the log filled, the refusal that raises it
/// and the ways it goes down again — `commands-clear`'s press is the window's (`WindowAutoActDriver`) —, and the text
/// picked out of it.
// `Item` because `QtObject` has no default property to hold the timers below.
Item {
    id: acts

    /// `var`: typing it `AutoActDriver` would be circular — that file builds this one.
    required property var driver

    // The driver's own names, read once so the verbs can name them bare.
    readonly property var page: driver.page
    readonly property var repoTab: driver.repoTab
    readonly property var wipPane: driver.wipPane
    // The command log's ground under its last row (`_PGG_AUTO_ACT=commands-sweep`), read off the panel while it is up.
    readonly property bool commandsHasGround: page.commandsPane !== null && page.commandsPane.hasGround
    readonly property real commandsGroundTop: page.commandsPane !== null ? page.commandsPane.groundTop : 0

    /// Runs `act` if it is one of this family's, and says whether it was.
    function run(act, arg) {
        if (act === "commands" || act === "commands-select" || act === "commands-copy"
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
            repoTab.checkout(GitFacts.switchMove(nowhere, driver.worktree.standing).checkout, false)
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
    ///  - `word=` one three quarters into the `t` of the older row's `git` takes `git`: a point on a character's
    ///    right half is still that character's (`LineRuler.unitAt`), where the nearest boundary would name the space
    ///    after it.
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
    // hand fills it — the unstaged heading's `Stage all`, then, once that press is through and the status after it
    // drawn, the staged heading's `Unstage all` (`WipPane.moveBucket`, the bands themselves: one a standing press
    // holds down takes no press). `commands` is pictured once both are in.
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
    // _PGG_AUTO_ACT=commands-sweep: the same drag, started on the ground under the last row (`CommandsTextSelect`),
    // from nine starts (`AutoActDriver.sweepStarts`), each judged over a cleared selection. Set up as
    // `commands-select` without the stash; the drag runs from the ground up to the first row. Taking out `onRows`'
    // two-step clamp (`TextPick`) drops it to `reach=0/9`.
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
                op.witness("reached", driver.sweepStarts([0.05, 0.5, 0.95], (x, y) => {
                    page.pageCommands.clearSelect()
                    return acts.sweepCommandGround(Qt.point(x, y)) && page.pageCommands.selectionText() !== ""
                }))
            })
            // `ground=false`: the log fills the panel, and `reach=0/9` then says nothing.
            op.complete({ "when": () => ({}),
                          "report": () => {
                              const reached = op.witnessed("reached")
                              return "commands_sweep reach=" + reached.filter(Boolean).length + "/" + reached.length
                                     + " ground=" + acts.commandsHasGround
                                     + " rows=" + page.pageCommands.rowsHeld()
                          } })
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
