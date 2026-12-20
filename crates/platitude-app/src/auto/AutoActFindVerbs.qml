pragma ComponentBehavior: Bound

import QtQuick

/// The find bar over the graph (`FindBar`, デザイン規約 §コミットを探す): what a query matches and how it steps round, the
/// note under the card, the rows drawn under a search as the list scrolls, and how the card goes.
// `Item` because `QtObject` has no default property to hold the timers below.
Item {
    id: acts

    /// `var`: typing it `AutoActDriver` would be circular — that file builds this one.
    required property var driver

    // The driver's own names, read once so the verbs can name them bare.
    readonly property var page: driver.page
    readonly property var graphModel: driver.graphModel
    readonly property var graphPane: driver.graphPane

    /// Runs `act` if it is one of this family's, and says whether it was.
    function run(act, arg) {
        if (act === "find" || act === "find-next" || act === "find-prev") {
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
            // between the two OSes, and from one template to the next (its dates are counted back from when it is
            // built). What those letters happen to match is no part of a line's promise: held back to two, an id
            // that starts `dd` finds every `add` among the subjects and the search takes the selection to one —
            // the row then shows a commit's files (`FileRowDelegate`), as long as that template stands.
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
        } else {
            return false
        }
        return true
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
}
