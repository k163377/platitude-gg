pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui

/// The discard log's seat and its list, put on screen for a picture — an entry picked from it, on the
/// graph under the band that tells it, the row a rest on an entry opens, what a press on the band's `Restore` leaves,
/// what the rows answer a hand with while the entry is on the graph, and Esc on it.
///
/// The list reads the reflogs and the record's ref (`refs/pgg/discards`) as it opens, so the fixture is a preset:
/// `--preset discards` holds every kind of entry under forty commits (numbered in `xtask::demo::discards`),
/// `--preset discards-deep` one entry past the graph's window, `--preset discards-ceilings` the entries that reach
/// what the band can hold (numbered in the same place). The loading ring and how a row opens are
/// `tests/qml/tst_recoverpane.qml`'s, the words `tst_recoverwords.qml`'s.
// `Item` because `QtObject` has no default property to hold the samplers below.
Item {
    id: acts

    /// `var`: typing it `AutoActDriver` would be circular — that file builds this one.
    required property var driver

    readonly property var page: driver.page
    readonly property var sidebarPane: driver.sidebarPane

    /// Whether the run is this family's, and whether it opens the list.
    readonly property bool ours: Harness.autoAct === "recover" || Harness.autoAct === "recover-open"
    readonly property bool opens: Harness.autoAct === "recover-open"
    /// The run's argument, a comma list of looks: `fold` folds the left menu, `lit` lights the seat and holds it lit
    /// for the picture, `blink` blinks it as a discard does and frames it once the blink is over; for `recover-open`
    /// (the list is built by its first standing, `SidebarPane.recoverLog`, so `recover` has none to read)
    /// `filter:<words>` types into the list's filter (no comma: it splits the looks), a number picks that entry, by
    /// its place in the whole list (0 when none is named), `none` picks none, `open` rests a hand on the first entry
    /// the list shows (`open:<n>` on the nth), none picked, and its row opens, `unfold` and `width:<px>` stand the
    /// folds and the left panel as the run says where it reads them, and `restore` / `part:<n>` press the band's
    /// `Restore` for the whole entry / its part n once it is on the graph — a refused press frames the band still
    /// standing.
    /// `close` presses the band's `✕` once the list is read, with `none` and nothing picked, rested on or pressed: with
    /// `fold`, the list the log unfolded goes back to the rail (`RepoPage.recoverOwesFold`) — `folded=` says so.
    /// `short` stands the window at its floor, where a fold's rows overflow its list — with every fold open
    /// (`unfold`), the older fold's (the preset's entries 7 to 18) —, and `scroll:<rows>` then scrolls the picked
    /// entry's fold that far down: what the picked entry's stand-in rides an edge over
    /// (`RecoverPane.FoldSection.pinPlace`).
    /// `<gesture>:<row>` puts a hand on a row of the entry on the graph: `menu` right-clicks it and, where that opens
    /// nothing, double-clicks it and puts the same two in from its chip's list; `dbl` double-clicks it; `again` clicks
    /// it twice, spaced as a rename's two clicks are, then a dim named row at once. `tip` is the entry's tip, `list` the
    /// same row from its chip's list (`dbl` only), `passed` the first row built that it leaves dim with a name on it.
    /// `away`, with `dbl`, then walks away from the question the double-click raised over the band, and raises a report
    /// over the band and reads it: `swapped=` is each of the four — the question, the band back, the report, the band
    /// back — taking the place of the bar before it, at its height in the press's own frame (`RepoPage.startRowAsk`,
    /// `askHandsOver`, `raiseNotice`, `hideNotice`), the graph's place kept where the question is one of the two: it
    /// reaches the list in another pass than the page's bars (`PlaceKeep`).
    /// `floor` stands the window on its floor, both ways, with the log up once the entry is on the graph: the shortest
    /// column there is, and the graph at its narrowest. `notice` or `askform` raises there what comes over the band,
    /// the push refused or the first push's question, about a 49-character name with `long`: one bar stands at a time,
    /// the report, then the question, then the band (`RepoPage.centreColumn`), each giving way inside itself.
    /// `graphKept=` is whether the rows are left under it.
    /// `first` frames the list on its first answer alone — the first fold's entries, read ahead of the rest
    /// (`DiscardModel.look`): the run's git holds the whole read's reflogs until the app is on its way out
    /// (`xtask::verify::run::slow_git_for`), so the folds past the first stand unread under the picture (`unread=`),
    /// an entry picked there or none. With `whole` the run then lets that read go (`Harness.letHookGo`) and frames
    /// the whole answer: `unreadWas=` is what the entry was picked under, `kept=` whether it is still the one picked.
    /// The held git stands inside the read's own timeout (`platitude_core::process::DEFAULT_TIMEOUT`), which would
    /// answer the ask as failed.
    /// `reread` takes something away above the entry picked once it is on the graph — a tag made and deleted, which
    /// the log reads in at its top — and frames the list read again: `picked=` is the entry's number as it was picked
    /// and as the read left it, `kept=` whether it names the same entry.
    /// `first` goes with a number or `none`, `whole` and `reread` with a number, and none of the three with a look
    /// that presses, rests or sizes after the pick (`restore`, `part:`, `open`, `close`, `floor`, `scroll:`, a
    /// gesture): each of those is a stage of its own, and these wait on the read between the stages.
    readonly property var looks: Harness.autoActArg === "" ? [] : Harness.autoActArg.split(",")
    readonly property var parts: acts.looks.filter(look => look.startsWith("part:"))
    readonly property var hand: {
        const named = acts.looks.filter(look => /^(menu|dbl|again):/.test(look))
        return named.length > 0 ? named[0].split(":") : ["", ""]
    }
    readonly property string gesture: acts.hand[0]
    /// That row as it stands now: null until the graph has built it.
    function handItem() {
        const graph = page.pageGraph
        return acts.hand[1] !== "passed"
            ? (graph.provisionalTipRow >= 0 ? acts.driver.graphPane.view.itemAtIndex(graph.provisionalTipRow) : null)
            : acts.passedItem()
    }
    /// The first row built that the entry leaves dim with a name on it, null until there is one.
    function passedItem() {
        const graph = page.pageGraph
        const view = acts.driver.graphPane.view
        for (let row = 0; row < view.count; row++) {
            const item = view.itemAtIndex(row)
            if (item !== null && !graph.provisionalAt(row) && item.nameChip !== null)
                return item
        }
        return null
    }
    /// What the hand left: whether the row draws a name (what a rename or a menu's card could reach), what its presses
    /// answered, whether a name box stands and whether a question does (a new branch's, `CommitBranchFlow`) — and for
    /// a right-click whether a menu does, with which rows, whether the selection stayed where the press found it, and
    /// whether a move to the row's branch went out. The menu's seat is empty on a run no menu ever opened in.
    function handLine() {
        const view = acts.driver.graphPane.view
        const box = " box=" + (view.namingOid !== "") + " ask=" + acts.driver.graphPane.asking
        const named = " named=" + recoverTimer.witnessed("named")
        if (acts.gesture === "again")
            return named + " armed=" + recoverTimer.witnessed("armed")
                   + " quick=" + recoverTimer.witnessed("quick") + box
        if (acts.gesture === "dbl")
            return named + " dbl=" + recoverTimer.witnessed("dbl") + box
                   + (acts.awayWanted
                      ? " swapped=" + ["asked", "askLeft", "told", "toldLeft"]
                                      .map(swap => recoverTimer.witnessed(swap)).join(",") : "")
        const held = driver.commitRowMenu
        const standing = held !== null && held.showing
        const words = []
        for (let i = 0; standing && i < held.menu.count; i++) {
            const row = held.menu.itemAt(i)
            if (row && row.present && row.codeColSeat !== undefined)
                words.push((row.code !== "" ? row.code : row.words).replace("…", ""))
        }
        return named + " menu=" + standing
               + " rows=" + (standing ? held.menu.offeredRows : 0)
               + " offered=" + words.join("|")
               + " dbl=" + recoverTimer.witnessed("dbl") + box
               + " stayed=" + (view.currentIndex === recoverTimer.witnessed("rowBefore"))
               + " moved=" + (recoverTimer.kept("moved") ? recoverTimer.witnessed("moved") : "-")
    }
    /// Whether this run walks away from the question its double-click raised.
    readonly property bool awayWanted: acts.gesture === "dbl" && acts.looks.indexOf("away") >= 0
    /// Whether `bar` stands at `height` with the one before it `gone`.
    function swapped(bar, height, gone) {
        return bar.visible && bar.implicitHeight === height && gone
    }
    /// Whether the graph's place is kept through the frame being drawn.
    function graphKept() {
        return acts.driver.graphPane.view.placeKeep.keeping
    }
    /// Whether this run frames the first answer, the whole read held — and whether it then lets the whole land.
    readonly property bool firstWanted: acts.opens && acts.looks.indexOf("first") >= 0
    readonly property bool wholeWanted: acts.firstWanted && acts.looks.indexOf("whole") >= 0
    /// Whether this run has the log read again under the entry picked, something taken away above it.
    readonly property bool rereadWanted: acts.opens && acts.looks.indexOf("reread") >= 0
    /// Whether the entry picked is the one the run witnessed (`keyWas`).
    function pickKept() {
        return page.recoverPicked !== null && page.recoverPicked.key === recoverTimer.witnessed("keyWas")
    }
    /// What the run asked about the read under the entry picked: what the first answer left unread and whether the
    /// whole one kept the entry (`first`, `whole`), or where a read again left it (`reread`).
    function readLine() {
        if (acts.rereadWanted)
            return " picked=" + recoverTimer.witnessed("pickWas") + "->" + page.recoverPick + " kept=" + acts.pickKept()
        if (!acts.firstWanted)
            return ""
        const unread = " unread=" + page.recoverRestUnread
        return acts.wholeWanted
            ? unread + " unreadWas=" + recoverTimer.witnessed("unreadWas") + " kept=" + acts.pickKept() : unread
    }
    /// The fold by hand this run puts on first: the log up unfolds the list to stand in it, and its `✕`
    /// (`closeWanted`) gives the fold back.
    readonly property bool foldWanted: acts.looks.indexOf("fold") >= 0
    readonly property bool closeWanted: acts.opens && acts.looks.indexOf("close") >= 0
    /// The entry this run picks, -1 for none.
    readonly property int pickWanted: {
        if (!acts.opens || acts.looks.indexOf("none") >= 0 || acts.openWanted)
            return -1
        const named = acts.looks.filter(look => /^\d+$/.test(look))
        return named.length > 0 ? Number(named[0]) : 0
    }
    /// Whether this run rests a hand on the first entry the list shows, so the picture holds its row open.
    readonly property bool openWanted: acts.opens
                                       && acts.looks.some(look => look === "open" || look.startsWith("open:"))
    /// `open:<n>` rests on the nth entry the list shows (the first by default).
    readonly property int openAt: {
        const named = acts.looks.filter(look => look.startsWith("open:"))
        return named.length > 0 ? Number(named[0].substring("open:".length)) : 0
    }
    /// Whether this run stands the window on its floor once the entry is on the graph.
    readonly property bool floorWanted: acts.opens && acts.looks.indexOf("floor") >= 0
    /// The part this run brings back from the picked entry — -1 for all of it — and whether it presses at all.
    readonly property bool restoreWanted: acts.opens && (acts.looks.indexOf("restore") >= 0 || acts.parts.length > 0)
    readonly property int restorePart: acts.parts.length > 0 ? Number(acts.parts[0].substring("part:".length)) : -1
    /// Whether this run blinks the seat as a discard does, and how many times the seat lit since — nothing lights it
    /// before the dispatch blinks it.
    readonly property bool blinkWanted: acts.ours && acts.looks.indexOf("blink") >= 0
    property int blinks: 0
    /// How many times the band was told an entry's commits are not on the graph (`RepoPage.recoverReach`, the yellow
    /// `Not loaded on the graph yet`) — never, on a graph that holds them, whatever walks under it.
    property int notLoaded: 0
    /// The window at its floor, and how many rows down this run scrolls the list (-1 for none).
    readonly property bool shortWanted: acts.opens && acts.looks.indexOf("short") >= 0
    readonly property var scrolls: acts.opens ? acts.looks.filter(look => look.startsWith("scroll:")) : []
    readonly property int scrollRows: acts.scrolls.length > 0 ? Number(acts.scrolls[0].substring("scroll:".length)) : -1

    /// Runs `act` if it is this family's and says whether it was; `AutoActDriver` asks each family in turn.
    function run(act, arg) {
        if (act === "recover-escape") {
            page.toggleRecover()
            escapeTimer.start()
            return true
        }
        if (act !== "recover" && act !== "recover-open")
            return false
        page.recoverLit = acts.looks.indexOf("lit") >= 0
        if (acts.blinkWanted)
            page.blinkRecover()
        if (acts.foldWanted)
            page.foldByHand(true)
        // `unfold` opens every fold of the list, as a reader's presses on their headings would.
        if (acts.looks.indexOf("unfold") >= 0)
            page.recoverFolds = ({ "day": true, "days3": true, "week": true, "older": true })
        // `width:<px>` stands the left panel that wide, as a drag of its edge would (the floor holds, `minOpenWidth`).
        const widths = acts.looks.filter(look => look.startsWith("width:"))
        if (widths.length > 0)
            page.setSidebarWidth(Number(widths[0].substring("width:".length)))
        if (act === "recover-open" && !page.recoverOpen)
            page.toggleRecover()
        // Typed once the log stands, as a reader types into its field: the log is built by its first standing
        // (`SidebarPane.recoverLog`), which the open above is.
        const filters = acts.opens ? acts.looks.filter(look => look.startsWith("filter:")) : []
        if (filters.length > 0)
            sidebarPane.autoRecover.filterText = filters[0].substring("filter:".length)
        if (acts.shortWanted)
            page.Window.window.height = Math.ceil(page.Window.window.floorHeight)
        // The pick, the hand's rest, the band's press and the scroll are each the stage the frame waits behind.
        recoverTimer.order = (acts.pickWanted >= 0 ? ["picked"] : [])
            .concat(acts.wholeWanted ? ["released"] : acts.rereadWanted ? ["made", "deleted"] : [])
            .concat(acts.closeWanted ? ["closed"] : acts.openWanted ? ["rested"] : acts.restoreWanted ? ["pressed"]
                    : acts.floorWanted ? ["floored"] : acts.scrollRows >= 0 ? ["scrolled"] : [])
            .concat(acts.gesture === "again" ? ["first_click", "second_click"]
                    : acts.gesture !== "" ? [acts.gesture] : [])
            .concat(acts.awayWanted ? ["walked", "reported", "read"] : [])
        recoverTimer.start()
        return true
    }

    /// The run's line, read off the seat, the list, the graph and the tab as they stand.
    function frameLine() {
        const graph = page.pageGraph
        const view = acts.driver.graphPane.view
        // A log never opened was never built (`SidebarPane.recoverLog`): it lists nothing and has nothing out.
        const log = sidebarPane.autoRecover
        return "recover open=" + page.recoverOpen
               // The left panel on its rail, whatever folded it.
               + " folded=" + page.listFolded
               + " entries=" + page.recoverEntries.length
               // What the filter left: its folds' headings' counts, folded away or not.
               + " listed=" + (log !== null ? Object.values(log.foldCounts).reduce((sum, count) => sum + count, 0) : 0)
               // Whether the view went to the picked entry: all of its tip's row on screen.
               + " tipShown=" + (graph.provisionalTipRow >= 0 && view.rowOnScreen(graph.provisionalTipRow))
               // Where the picked entry's stand-in stands: its own seat, an edge, or none with its row on screen.
               + " pin=" + (log !== null ? log.pinPlace : "none")
               // Whether an entry's row is open.
               + " row=" + (log !== null && log.rowOpen)
               + " pick=" + page.recoverPick
               // The picked entry drawn on the graph for now.
               + " shown=" + graph.provisionalOn
               // Whether a part of the picked entry comes back alone too: its band's per-part presses (false for
               // what one rebase moved).
               + " byPart=" + (page.recoverPicked !== null && page.recoverPicked.byPart)
               // The entry's tip row, the rows the scroll is held to, and where the view stands.
               + " tip=" + graph.provisionalTipRow
               + " span=" + graph.provisionalFirst + "-" + graph.provisionalLast
               + " y=" + Math.round(view.contentY)
               // Per part, whether what it would bring back is on the graph.
               + " reach=" + page.recoverReach.join("/")
               // The restores this tab answered, and how the last one's work came back (`whole` / `unstaged` /
               // `stash`).
               + " restores=" + driver.repoTab.restoreSeq
               + " how=" + driver.repoTab.restoreHow
               // Whether git turned down the restore this run pressed — its own answer, not a fetch's after it.
               + " refused=" + driver.wroteRefused()
               // The fetches in a row that could not reach their remote — a remote put back that has gone since.
               + " fetchFails=" + driver.repoTab.fetchFailures
               + " lit=" + page.recoverLit
               // How many times the seat lit since a `blink` began it.
               + " blinks=" + acts.blinks
               // The rows the graph has room for, whether they are the ones it keeps, and whether the window stands on
               // its floor.
               + " graphRows=" + Math.floor(view.height / Theme.graphRowHeight)
               + " graphKept=" + (view.height >= Theme.graphRowsKept * Theme.graphRowHeight)
               + " atFloor=" + acts.floorStood()["floor"]
               // Whether the band stands, or waits behind a report or a question (`RepoPage.centreColumn`).
               + " band=" + page.recoverBandStands
               + " width=" + Math.round(sidebarPane.width)
               + acts.readLine()
               + (acts.gesture === "" ? "" : acts.handLine())
    }
    /// The window on its floor both ways with the log up, and what `floor` raised there all the way down — a question
    /// behind a report all the way up.
    function floorStood() {
        const window = page.Window.window
        const noticed = acts.looks.indexOf("notice") >= 0
        const ask = acts.driver.graphPane.askCard
        return { "floor": window.width === Math.ceil(window.floorWidth)
                          && window.height === Math.ceil(window.floorHeight),
                 "log": page.commandsOpen,
                 "notice": !noticed || page.noticeCard.settled,
                 "ask": acts.looks.indexOf("askform") < 0 || (noticed ? ask.open && ask.shut : ask.settled) }
    }

    // Waits for the splitter to hand the pane the width the fold asked for and for the list's read, picks the entry
    // as a press does, and waits for the graph to draw it — then frames it, or first rests the hand on an entry or
    // presses the band's `Restore`.
    PageStage {
        id: recoverTimer
        name: "recover"
        /// A picked entry is on the graph once its tip's row is drawn and taken, and the right pane reads that commit
        /// (`AutoActDriver.cardSettled`) — or once a walk that took its tips has answered without drawing the row: the
        /// tip lies past the window, and the band says so. An entry with nothing to draw (`RepoPage.recoverDraws` — a
        /// removed remote) is there once the band has told its parts in reach. Nothing to wait for where none is
        /// picked.
        function pickShown() {
            if (acts.pickWanted < 0)
                return ({})
            if (page.recoverPick === acts.pickWanted && !page.recoverDraws)
                return { "told": page.recoverReach.length > 0 }
            const graph = page.pageGraph
            const drawn = graph.provisionalTipRow >= 0 && page.recoverTipPending === "" && acts.driver.cardSettled
            const past = graph.provisionalWalked && graph.provisionalTipRow < 0
            return { "shown": graph.provisionalOn, "drawn_or_past": drawn || past, "walked": graph.provisionalWalked }
        }
        /// The left panel laid out as the page folds it: on its rail where the list is folded, open where it is not —
        /// the fold itself is the line's (`folded=`), so one the run did not want is said, not waited out.
        function laidOut() {
            return page.listFolded === (Math.round(sidebarPane.width) === Theme.railWidth)
        }
        /// The folds laid out at the floor the run asked for (`shortWanted`, a look of the open log): a fold's rows
        /// overflow its list.
        function listShort() {
            if (!acts.shortWanted)
                return ({})
            return { "overflows": sidebarPane.autoRecover.sections.some(section => section.list.visible
                                                                         && section.list.contentHeight
                                                                            > section.list.height) }
        }
        /// The read as the run frames it: its first answer standing alone (`firstWanted`), or the whole one.
        function readStood() {
            return acts.firstWanted && !acts.wholeWanted ? { "first": page.recoverRestUnread }
                                                         : { "answered": !(page.recoverOpen && !page.recoverAnswered) }
        }
        /// A question a gesture raised has come all the way down (`AskBar.settled`), and the band it gave the middle
        /// back to is at its own height again; nothing to wait for where neither stands.
        function askStood() {
            const pane = acts.driver.graphPane
            const band = page.pageLayout.recoverBand
            return { "asked": !pane.asking || pane.askCard.settled,
                     "band": !page.recoverBandStands || band.implicitHeight === band.ownHeight }
        }
        onTriggered: {
            const op = recoverTimer
            // The window at its floor before the pick: the graph lands on the entry's tip in the height it stands at.
            if (!Awaited.all("recover_ready", Object.assign({
                    "sized": !(sidebarPane.width <= 0 || sidebarPane.height <= 0),
                    "fold": op.laidOut() }, op.listShort())))
                return
            // A blink is told by its count once it is over: the seat out, the animation stopped.
            if (acts.blinkWanted && !Awaited.all("recover_blink", { "over": !page.recoverBlinking }))
                return
            // The list's read is the reflogs' answer, not the press: an open list frames once it has one — its first,
            // the whole one held, where the run asked for that (`firstWanted`).
            if (!Awaited.all("recover_answered", acts.firstWanted && !op.at("released")
                             ? { "first": page.recoverRestUnread }
                             : { "answered": !(page.recoverOpen && !page.recoverAnswered) }))
                return
            // The band's `✕` as its press calls it (`RecoverPane.closeMark`), then the fold it gives back.
            if (acts.closeWanted) {
                if (!op.at("closed") && !op.input("closed", () => page.toggleRecover()))
                    return
                op.complete({ "name": "recover_closed",
                              "when": () => ({ "shut": !page.recoverOpen, "fold": op.laidOut() }),
                              "report": () => acts.frameLine() })
                return
            }
            // Asked again each beat until the list holds the pick: the press answers whether it does.
            if (acts.pickWanted >= 0 && op.at("start")) {
                if (!Awaited.all("recover_entry", { "listed": acts.pickWanted < page.recoverEntries.length }))
                    return
                if (!op.input("picked", () => {
                    if (page.recoverPick !== acts.pickWanted)
                        page.pickRecover(acts.pickWanted)
                    return page.recoverPick === acts.pickWanted
                }))
                    return
            }
            // The entry on the graph under the first answer, then the whole read let go: the mark goes down once.
            if (acts.wholeWanted && !op.at("released")) {
                if (!Awaited.all("recover_pick", op.pickShown()))
                    return
                op.input("released", () => {
                    op.witness("unreadWas", page.recoverRestUnread)
                    op.witness("keyWas", page.recoverPicked !== null ? page.recoverPicked.key : "")
                    return Harness.letHookGo() === ""
                })
                return
            }
            // The entry on the graph, then a tag made at HEAD and taken away again — two writes, the second the one
            // the log lists — and the list read again under it.
            if (acts.rereadWanted) {
                if (op.at("picked")) {
                    if (!Awaited.all("recover_pick", op.pickShown()))
                        return
                    op.input("made", () => {
                        op.witness("pickWas", page.recoverPick)
                        op.witness("keyWas", page.recoverPicked !== null ? page.recoverPicked.key : "")
                        return driver.pressWrite("create-tag", () => {
                            driver.repoTab.createTag("recover-open-reread", page.pageGraph.headRowOid)
                            return true
                        })
                    })
                    return
                }
                if (op.at("made")) {
                    if (!Awaited.all("recover_reread_made", { "settled": driver.wroteAndSettled() }))
                        return
                    op.input("deleted", () => driver.pressWrite("delete-tag", () => {
                        driver.repoTab.deleteTag("recover-open-reread",
                                                 driver.tagsModel.oidOfName("recover-open-reread"))
                        return true
                    }))
                    return
                }
                op.complete({ "name": "recover_reread",
                              "when": () => Object.assign(op.pickShown(), {
                                  "settled": driver.wroteAndSettled(),
                                  "answered": page.recoverAnswered,
                                  "moved": page.recoverPick !== op.witnessed("pickWas") }),
                              "report": () => acts.frameLine() })
                return
            }
            if (acts.openWanted) {
                // The rest answers whether it took: the beat after asks again.
                if (!op.input("rested", () => sidebarPane.autoRecover.restOnShown(acts.openAt)))
                    return
                op.stop()
                rowTimer.start()
                return
            }
            if (acts.restoreWanted) {
                if (acts.pickWanted >= 0 && !Awaited.all("recover_pick", op.pickShown()))
                    return
                // The tab's count of restores as the press goes out: a restore that brought something back moves it,
                // one git refused does not (`restoreTimer`).
                const pressed = op.input("pressed", () => {
                    op.witness("restoresBefore", driver.repoTab.restoreSeq)
                    return driver.pressWrite("restore", () => page.restoreRecover(acts.restorePart))
                })
                if (!pressed)
                    return
                op.stop()
                restoreTimer.start()
                return
            }
            if (acts.scrollRows >= 0 && !op.at("scrolled")) {
                if (!Awaited.all("recover_scroll", op.pickShown()))
                    return
                const list = sidebarPane.autoRecover.entryList
                if (!op.input("scrolled", () => {
                    list.contentY = list.clampY(list.originY + acts.scrollRows * Theme.rowHeight)
                    return true
                }))
                    return
            }
            if (acts.gesture !== "" && op.at("picked")) {
                if (!Awaited.all("recover_pick", op.pickShown()))
                    return
                const item = acts.handItem()
                if (!Awaited.all("recover_hand_row", { "built": item !== null }))
                    return
                if (acts.gesture === "again") {
                    op.input("first_click", () => {
                        op.witness("named", item.nameChip !== null)
                        item.leftClick(Qt.NoModifier)
                    })
                    return
                }
                const went = op.input(acts.gesture, () => {
                    op.witness("named", item.nameChip !== null)
                    if (acts.gesture === "dbl") {
                        const fromList = acts.hand[1] === "list"
                        if (fromList)
                            driver.refList.picked(item.nameChip, item.oid_hex)
                        const height = page.pageLayout.recoverBand.height
                        op.witness("dbl", fromList ? "-" : item.doubleClick())
                        op.witness("asked", acts.swapped(acts.driver.graphPane.askCard, height,
                                                         !page.recoverBandStands) && acts.graphKept())
                        return
                    }
                    // Where the keyboard stands, as a right-click finds it: the press may leave it, or not.
                    op.witness("rowBefore", acts.driver.graphPane.view.currentIndex)
                    item.askMenu()
                    const held = driver.commitRowMenu
                    if (held !== null && held.showing) {
                        op.witness("dbl", "-")
                        return
                    }
                    op.witness("dbl", item.doubleClick())
                    // The same two doors from a row of the chip's list, which reach the page past the row's own
                    // answers (`RefListPopup.rightClick`, `RefListPopup.doubleClick`).
                    page.openRowMenu(item.oid_hex, item.nameChip, true)
                    if (item.nameChip !== null)
                        driver.refList.picked(item.nameChip, item.oid_hex)
                    // Read where it is set: a run does not wait on a move it should never have sent.
                    op.witness("moved", page.moveLanding !== "")
                })
                if (!went)
                    return
            }
            // Each bar is left once it has come to its own height; a dismissal is what Escape runs on the bar holding
            // it (`AskBar.escapes` / `NoticeBar.escapes`).
            if (acts.awayWanted && !op.at("read")) {
                const ask = acts.driver.graphPane.askCard
                const notice = page.noticeCard
                const band = page.pageLayout.recoverBand
                if (!Awaited.all("recover_swaps", Object.assign(op.askStood(), {
                        "notice": !notice.open || notice.settled,
                        "drawn": !acts.graphKept() })))
                    return
                if (op.at("dbl")) {
                    op.input("walked", () => {
                        const height = ask.implicitHeight
                        ask.dismiss()
                        op.witness("askLeft", acts.swapped(band, height, ask.shut) && acts.graphKept())
                    })
                } else if (op.at("walked")) {
                    op.input("reported", () => {
                        const height = band.height
                        page.showReport({ "kind": "outdated", "remote": "origin", "name": "main", "fact": "" })
                        op.witness("told", acts.swapped(notice, height, !page.recoverBandStands))
                    })
                } else {
                    op.input("read", () => {
                        const height = notice.height
                        notice.dismiss()
                        op.witness("toldLeft", acts.swapped(band, height, notice.shut))
                    })
                }
                return
            }
            if (acts.gesture === "again" && op.at("first_click")) {
                const item = acts.handItem()
                const other = acts.passedItem()
                // Inside the double-click window a second click would be half a double-click; and the details the
                // first click asked for land first.
                if (!Awaited.all("recover_second_click", { "built": item !== null && other !== null,
                                                           "window": item !== null && !item.clickGuarded,
                                                           "details": page.pageDetailsSettled }))
                    return
                op.input("second_click", () => {
                    item.leftClick(Qt.NoModifier)
                    // Read where it is set: the wait is short and the box is what it turns into.
                    op.witness("armed", item.renameArmed)
                    // Inside the window that click opened: only a second click on the same row is half a double-click.
                    other.leftClick(Qt.NoModifier)
                    op.witness("quick", acts.driver.graphPane.view.currentIndex === other.index)
                })
                return
            }
            if (acts.floorWanted) {
                if (!Awaited.all("recover_pick", op.pickShown()))
                    return
                // Asked once the entry stands, so the graph has gone to it before the column shrinks under it.
                if (op.at("picked") && !op.input("floored", () => {
                    const window = page.Window.window
                    window.width = Math.ceil(window.floorWidth)
                    window.height = Math.ceil(window.floorHeight)
                    page.commandsOpen = true
                    const name = acts.looks.indexOf("long") >= 0 ? "release-train/2026-q4/platform-migration/layer-08"
                                                                 : "main"
                    if (acts.looks.indexOf("notice") >= 0)
                        page.showReport({ "kind": "outdated", "remote": "origin", "name": name, "fact": "" })
                    if (acts.looks.indexOf("askform") >= 0)
                        page.startPublishAskFor(name, "")
                    return true
                }))
                    return
                op.complete({ "name": "recover_floor", "when": () => acts.floorStood(),
                              "report": () => acts.frameLine() })
                return
            }
            op.complete({ "name": "recover_pick",
                          "when": () => Object.assign(op.pickShown(), op.readStood(), op.askStood()),
                          "report": () => acts.frameLine() })
        }
    }
    // Counts the seat's lightings while a blink is wanted: each one is the seat coming on.
    Connections {
        target: acts.page
        function onRecoverLitChanged() {
            if (acts.blinkWanted && acts.page.recoverLit)
                acts.blinks++
        }
        function onRecoverReachChanged() {
            if (acts.page.recoverReach.some(inReach => !inReach))
                acts.notLoaded++
        }
    }
    // _PGG_AUTO_ACT=recover-escape (`--preset discards`): Esc on an entry on the graph, entered at `escapePressed`
    // where `Keys.onEscapePressed` enters, twice over. First on an entry the graph walked again from nothing under it
    // (F5: `RepoTab.refreshAll`, whose rows go and come back), with the keyboard on the graph as a press on a row
    // leaves it — it goes back to the list. Then on another entry with the log reading again, where the entry still
    // goes down. **The line is the judgment**: the picture is the list up with nothing
    // picked, which a key that fell through to nobody after a `✕` would also draw. How the key climbs from the list and
    // the filter to the page is `tst_recoverpane.qml`'s.
    PageStage {
        id: escapeTimer
        name: "recover_escape"
        order: ["picked", "reloaded", "escaped", "pickedAgain", "escapedReading"]
        /// The entry is on the graph: its walk answered, its tip's row drawn and taken, the band told.
        function shown() {
            return { "walked": page.pageGraph.provisionalWalked, "drawn": page.pageGraph.provisionalTipRow >= 0,
                     "taken": page.recoverTipPending === "" && acts.driver.cardSettled,
                     "told": page.recoverReach.length > 0 }
        }
        onTriggered: {
            const op = escapeTimer
            const graph = page.pageGraph
            if (op.at("start")) {
                if (Awaited.all("recover_escape_listed", { "answered": page.recoverAnswered,
                                                           "listed": page.recoverEntries.length > 12 }))
                    op.input("picked", () => {
                        page.pickRecover(12)
                        return page.recoverPick === 12
                    })
            } else if (op.at("picked")) {
                if (Awaited.all("recover_escape_shown", op.shown()))
                    op.input("reloaded", () => {
                        op.witness("resets", graph.resetCount)
                        driver.repoTab.refreshAll()
                    })
            } else if (op.at("reloaded")) {
                // Its own stream, which took the rows: an older pass landing moves the finish count as well.
                const reloaded = op.shown()
                reloaded["streamed"] = graph.resetCount !== op.witnessed("resets") && !graph.loading
                if (Awaited.all("recover_escape_reloaded", reloaded))
                    op.input("escaped", () => {
                        acts.driver.graphPane.takeKeyboard()
                        op.witness("hand", acts.driver.graphPane.view.activeFocus)
                        op.witness("took", page.escapePressed())
                        op.witness("list", sidebarPane.autoRecover.keysHeld)
                    })
            } else if (op.at("escaped")) {
                if (Awaited.all("recover_escape_down", { "down": !graph.provisionalOn,
                                                         "settled": PageSettled.settled(page) }))
                    op.input("pickedAgain", () => {
                        page.pickRecover(3)
                        return page.recoverPick === 3
                    })
            } else if (op.at("pickedAgain")) {
                if (Awaited.all("recover_escape_shown_again", op.shown()))
                    op.input("escapedReading", () => {
                        page.readDiscards()
                        op.witness("reading", page.recoverReading)
                        op.witness("tookReading", page.escapePressed())
                        // Nothing is left standing: the key falls through, and the list stays up.
                        op.witness("again", page.escapePressed())
                    })
            } else {
                op.complete({
                    "name": "recover_escape_done",
                    "when": () => ({ "down": !page.pageGraph.provisionalOn, "answered": page.recoverAnswered }),
                    "report": () => "recover_escape hand=" + op.witnessed("hand")
                                    + " took=" + op.witnessed("took")
                                    + " list=" + op.witnessed("list")
                                    + " reading=" + op.witnessed("reading")
                                    + " tookReading=" + op.witnessed("tookReading")
                                    + " again=" + op.witnessed("again")
                                    + " pick=" + page.recoverPick
                                    + " shown=" + page.pageGraph.provisionalOn
                                    + " open=" + page.recoverOpen
                                    + " listKeys=" + sidebarPane.autoRecover.keysHeld
                                    + " graphKeys=" + acts.driver.graphPane.view.activeFocus
                                    + " notLoaded=" + acts.notLoaded })
            }
        }
    }
    // The row stands open once the log says so.
    PageStage {
        id: rowTimer
        name: "recover_row"
        onTriggered: rowTimer.complete({
            "name": "recover_row_ready",
            "when": () => ({ "ready": sidebarPane.autoRecover.rowOpen }),
            "report": () => acts.frameLine() })
    }
    // The restore answered — by the id its watch holds — and the list read again after it, the entry put down; the
    // write's reads behind it are the completion's to wait out before the picture (`CompletionRoute`). The count of
    // restores as the press went out is the press's own witness (`recoverTimer`).
    PageStage {
        id: restoreTimer
        name: "recover_restore"
        /// Brought back: the list reads again with the entry put down, and a remote put back has its fetch answered
        /// — the page asks those a turn after the answer (`RepoPage.recoverFetches`, emptied as they are asked), and
        /// each is out from its ask to its settle (`RepoTab.writesOutIds`), so a `busyCount` of 0 between the two is
        /// not the end. Refused: the band stands as it was, with the write's error on the page.
        function restored() {
            const tab = driver.repoTab
            const brought = tab.restoreSeq !== recoverTimer.witnessed("restoresBefore")
            return {
                "ready": !!tab.watchedAnswer() && !(brought && page.recoverFetches.length > 0)
                         && tab.writesOutIds().length === 0 && !tab.fetching,
                "put_down": !(brought && (page.recoverPick >= 0 || !page.recoverAnswered)) }
        }
        onTriggered: restoreTimer.complete({
            "name": "recover_restore_ready",
            "when": () => restoreTimer.restored(),
            "report": () => acts.frameLine() })
    }
}
