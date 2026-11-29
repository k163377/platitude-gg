pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui

/// The menu key on each surface that answers it (デザイン規約 §メニュー のキーボード). The keyboard goes there by the
/// door a hand's press takes, then the run enters the key's own handler — or, on the graph, Qt's request: with no place
/// (Windows' Shift+F10), or with one (xcb's menu key at the pointer, which the window turns away). Each says whether a
/// menu stood, and whether it stood under its target's left end. Built by `AutoActDriver`.
///
/// `files:` wants an unstaged row (`files:b.txt --preset dirty`), `diff:` a diff with removed lines
/// (`diff:notes.txt --preset manyhunks`). `scene.png` shows how the card hangs off the row. Windows' Shift+F10 and
/// xcb's Menu key themselves are only fired in a real window (P3-確認事項).
///
/// `amp-key <letter>:<surface>` raises the same menu, then puts in ↓ and the letter as keys of the window's — the
/// letter after the `&` of a name the menu's rows say (.claude/rules-refs/app-ui.md「名前の `&` はキーにならない」): ↓
/// lights a row, the witness that the keys reach the menu, and the letter presses nothing — the menu stands, no card
/// of it opens, and no row's Qt `text` holds a key (`qt_keys=`). Then a card the app gives a key joins the menu
/// (`witnessCard`) and its key opens it — where the product reads keys, which is everywhere but macOS (`keysHere`),
/// and only there: the letter pressing nothing is the name's `&` read as itself, not a menu deaf to letters, and keys
/// switched off everywhere fail the run (`witness=as-platform`; Qt's state in the run is `mnemonics=`). The rows say
/// the branch HEAD is on (`merge into r&d`), so the target is another row (`d:nav:branch:main --preset ampnames`); the
/// picture shows the name drawn whole beside the witness's card.
// `Item` because `QtObject` has no default property to hold the timer below.
Item {
    id: acts

    /// `var`: naming its type would be a circle — the driver is the file that builds this one.
    required property var driver

    readonly property var page: driver.page
    readonly property var graphModel: driver.graphModel
    readonly property var worktree: driver.worktree
    readonly property var unstagedModel: driver.unstagedModel
    readonly property var graphPane: driver.graphPane
    readonly property var wipPane: driver.wipPane
    readonly property var diffPane: driver.diffPane
    readonly property var navProbe: driver.navProbe
    /// The surfaces the press knows (`press`).
    readonly property var surfaces: ["graph", "files", "diff", "nav"]

    /// Runs `act` if it is this family's, and says whether it was. `key-menu <surface>`: `graph` (the row under
    /// HEAD's), `graph:request` / `graph:pointer` (Qt's request instead of the key), `files:<path>` (an unstaged file's
    /// row), `diff:<path>` (a drag over that file's unstaged diff), `nav:<kind>:<name>` (a row of the left menu).
    function run(act, arg) {
        if (act === "amp-key") {
            const target = arg.substring(arg.indexOf(":") + 1)
            const at = target.indexOf(":")
            ampKeyTimer.letter = arg.substring(0, arg.indexOf(":"))
            ampKeyTimer.surface = at > 0 ? target.substring(0, at) : target
            ampKeyTimer.rest = at > 0 ? target.substring(at + 1) : ""
            ampKeyTimer.start()
            return true
        }
        if (act !== "key-menu")
            return false
        const cut = arg.indexOf(":")
        keyMenuTimer.surface = cut > 0 ? arg.substring(0, cut) : arg
        keyMenuTimer.rest = cut > 0 ? arg.substring(cut + 1) : ""
        // The diff is opened first, a stage of its own: the drag needs its rows.
        keyMenuTimer.order = keyMenuTimer.surface === "diff" ? ["diff_opened", "pressed", "asked"]
                                                             : ["pressed", "asked"]
        keyMenuTimer.start()
        return true
    }

    // ---- the press that brings the keyboard ------------------------------------------------------------------------
    /// Puts the press in, once what it lands on is there; says whether it went in.
    function press(surface, rest) {
        if (surface === "graph") {
            acts.page.activateRow(acts.graphModel.oidAt(acts.headRow() + 1), acts.headRow() + 1)
            // The door every press inside the pane takes (`GraphList.takeKeyboard`).
            acts.graphPane.takeKeyboard()
            return true
        }
        if (surface === "files") {
            acts.page.showWip()
            const row = acts.wipPane.filesWalk.rowFor("unstaged", rest)
            if (!row)
                return false
            // The row's own click: it chooses the file and brings the keyboard (`WipBucketPane`).
            row.leftClick(Qt.NoModifier)
            return true
        }
        if (surface === "diff")
            return acts.pressDiff(rest)
        if (surface === "nav") {
            const list = acts.navList(rest)
            const index = acts.navIndex(rest)
            if (!list || index < 0)
                return false
            list.positionViewAtIndex(index, ListView.Contain)
            list.forceLayout()
            // The row's own click (`NavList.clickRow`), which brings the keyboard (`NavList.takeKeyboard`).
            return list.clickRow(index)
        }
        // An unknown surface presses nothing; the beat says so (`surfaces`).
        return true
    }
    function headRow() {
        return acts.graphModel.rowOf(acts.worktree.headOid)
    }
    /// The diff opens first (`openDiff`), then a drag from the head of the first line past the first removed one, then
    /// the hand arrives on the text (`DiffPane.handArrived`, the wheel's and a press's door for the keyboard).
    function openDiff(path) {
        acts.page.showWip()
        acts.page.toggleDiff("unstaged", path, acts.unstagedModel.origOf(path))
    }
    /// The drag's last row is kept as the press's witness (`lastRow`): the menu's foot is read off that row.
    function pressDiff(path) {
        // The rows built, too: the first removed line is looked for among them (`DiffPane.firstRemovedRow`).
        if (acts.diffPane.diffModel.loading || acts.diffPane.view.count < 3 || !acts.diffPane.view.itemAtIndex(2))
            return false
        // Past the first removed line where there is one, so the selection holds both sides; two rows otherwise.
        const removed = acts.diffPane.firstRemovedRow()
        const last = keyMenuTimer.witness("lastRow",
                                          Math.min(acts.diffPane.view.count - 1, removed >= 0 ? removed + 1 : 2))
        acts.diffPane.pickText(0, 1, 0, last, acts.driver.pastLineEnd)
        acts.diffPane.handArrived()
        return true
    }
    /// `<kind>:<name>`: the section's list, and the row showing that name.
    function navList(rest) {
        const cut = rest.indexOf(":")
        return cut > 0 ? acts.navProbe.listOf(rest.substring(0, cut)) : null
    }
    function navIndex(rest) {
        const list = acts.navList(rest)
        return list ? list.sectionModel.rowOfName(rest.substring(rest.indexOf(":") + 1)) : -1
    }

    // ---- the keyboard arrived ------------------------------------------------------------------------------------
    /// What says the keyboard is on the surface, as the terms of one observation.
    function landing(surface, rest) {
        if (surface === "graph")
            return { "landed": acts.graphPane.view.activeFocus
                               && acts.graphPane.view.currentIndex === acts.headRow() + 1 }
        if (surface === "files") {
            // The row the press clicked, found by the pane's own reading (`WipPane.rowIn`).
            const row = acts.wipPane.rowIn("unstaged", rest)
            // The click also opened the file's diff (`RepoPage.toggleDiff`), a git subprocess away: what the run
            // photographs and records is the pane with its rows (`DiffPane.diffSettled`). Unwaited, the diff lands
            // after the ask and its rows (`DiffRowDelegate`) come and go between the picture and the census.
            return {
                "keyboard": !!row && row.ListView.view.activeFocus,
                "diff": acts.page.diffKey === GitFacts.fileKey("unstaged", rest) && acts.diffPane.diffSettled()
            }
        }
        if (surface === "diff")
            return { "landed": acts.diffPane.view.activeFocus && acts.diffPane.diffModel.selHasNew }
        if (surface === "nav") {
            const list = acts.navList(rest)
            return { "landed": !!list && list.activeFocus }
        }
        return ({})
    }

    // ---- the key ------------------------------------------------------------------------------------------------
    /// How the menu is asked for: the way `rest` names on the graph (`key`, `request`, `pointer`), the key elsewhere.
    function via(surface, rest) {
        return surface === "graph" && rest !== "" ? rest : "key"
    }
    /// Asks for the menu.
    function ask(surface, rest) {
        if (surface === "graph") {
            const view = acts.graphPane.view
            if (acts.via(surface, rest) === "key") {
                acts.graphPane.menuFromKeys()
            } else {
                // The window's own handler, which every request reaches that nothing above took
                // (`Main.keyMenuAsked`): the window's origin for one with no place, the pointer's point for xcb's —
                // here the middle of the list.
                view.Window.window.keyMenuAsked(rest === "request" ? Qt.point(0, 0)
                                                : view.mapToItem(null, Qt.point(view.width / 2, view.height / 2)))
            }
        } else if (surface === "files") {
            acts.wipPane.menuFromKeys()
        } else if (surface === "diff") {
            acts.diffPane.menuFromKeys()
        } else if (surface === "nav") {
            acts.navList(rest).menuFromKeys()
        }
    }
    /// Where the menu stood against the foot of the target's left end. The target is read after the asking: the
    /// surface brings it on screen first.
    function menuLine(surface, rest) {
        let menu = null
        let foot = null
        if (surface === "graph") {
            const view = acts.graphPane.view
            menu = acts.driver.commitMenu
            const item = view.itemAtIndex(view.currentIndex)
            foot = item ? item.mapToItem(null, Qt.point(0, Theme.graphRowHeight)) : null
        } else if (surface === "files") {
            menu = acts.driver.fileMenu
            const row = acts.wipPane.rowIn("unstaged", rest)
            foot = row ? row.mapToItem(null, Qt.point(0, Theme.rowHeight)) : null
        } else if (surface === "diff") {
            menu = acts.driver.diffRowMenu.menu
            // The drag ended on its last row, past the line's end: the foot of that row, wherever along it.
            const item = acts.diffPane.view.itemAtIndex(keyMenuTimer.witnessed("lastRow"))
            foot = item ? item.mapToItem(null, Qt.point(0, item.height)) : null
        } else if (surface === "nav") {
            const list = acts.navList(rest)
            menu = acts.driver.refMenu
            const item = list.itemAtIndex(acts.navIndex(rest))
            foot = item ? item.mapToItem(null, Qt.point(0, item.lineHeight)) : null
        }
        const opened = menu !== null && menu.visible
        const at = opened ? menu.parent.mapToItem(null, Qt.point(menu.x, menu.y)) : null
        // The diff's x is the end's place along the line, read off the layout; only its row is the run's to know, and
        // that the card stands right of the row's head.
        const under = opened && foot !== null && Math.abs(at.y - foot.y) <= 1
                      && (surface === "diff" ? at.x > foot.x : Math.abs(at.x - foot.x) <= 1)
        return "key_menu on=" + surface + " via=" + acts.via(surface, rest) + " opened=" + opened + " under=" + under
               + " at=" + (at ? Math.round(at.x) + "," + Math.round(at.y) : "none")
               + " foot=" + (foot ? Math.round(foot.x) + "," + Math.round(foot.y) : "none")
    }

    // Presses, waits for the keyboard to land (and on the file list for the diff the click opened), then asks. No
    // ceiling: a target that never lands is ended by the watchdog.
    PageStage {
        id: keyMenuTimer
        name: "key_menu"
        order: ["pressed", "asked"]
        property string surface: ""
        property string rest: ""
        onTriggered: {
            const op = keyMenuTimer
            if (op.surface === "diff" && op.at("start")) {
                op.input("diff_opened", () => {
                    acts.openDiff(op.rest)
                })
                return
            }
            if (!op.at("pressed")) {
                if (acts.surfaces.indexOf(op.surface) < 0)
                    op.note("key_menu surface=" + op.surface + " unknown")
                // Pressed until what it lands on is there.
                op.input("pressed", () => acts.press(op.surface, op.rest))
                return
            }
            if (!Awaited.all("key_menu", acts.landing(op.surface, op.rest)))
                return
            // The press moved the selection, and the pane that follows it has its rows (`PageSettled`).
            if (!Awaited.all("key_menu_page", { "page": PageSettled.settled(acts.page) }))
                return
            const asked = op.input("asked", () => {
                acts.ask(op.surface, op.rest)
            })
            // The landing gates the ask, not the completion: the menu the ask raises can take the keyboard.
            if (asked)
                op.complete({ "name": "key_menu_asked", "when": () => ({}),
                              "report": () => acts.menuLine(op.surface, op.rest) })
        }
    }

    // ---- a name's `&` in its open menu --------------------------------------------------------------------------
    /// The menu the key raises on `surface` (`menuLine`).
    function menuOn(surface) {
        return surface === "graph" ? acts.driver.commitMenu
             : surface === "files" ? acts.driver.fileMenu
             : surface === "diff" ? acts.driver.diffRowMenu.menu
             : surface === "nav" ? acts.driver.refMenu : null
    }
    /// Whether a row of the menu on show says `&` and then `letter` — a name's, since none of the app's words marks
    /// a key.
    function ampNamed(menu, letter) {
        for (let i = 0; i < menu.count; i++) {
            const row = menu.itemAt(i)
            if (row && row.present && row.words !== undefined && row.words.indexOf("&" + letter) >= 0)
                return true
        }
        return false
    }
    /// How many of the menu's cards stand open.
    function openCards(menu) {
        let cards = 0
        for (let i = 0; i < menu.count; i++) {
            const row = menu.itemAt(i)
            if (row && row.present && row.subMenu && row.subMenu.opened)
                cards++
        }
        return cards
    }
    /// The keys Qt reads in the menu's rows' `text` (`Harness.mnemonicOf`), as `<row>:<key>`; `none` for none.
    function qtKeys(menu) {
        const keys = []
        for (let i = 0; i < menu.count; i++) {
            const row = menu.itemAt(i)
            const key = row && row.text !== undefined ? Harness.mnemonicOf(row.text) : ""
            if (key !== "")
                keys.push(i + ":" + key)
        }
        return keys.length === 0 ? "none" : keys.join(",")
    }
    /// Whether Qt reads a control's `&` as a key in this run (`QKeySequence::mnemonic`).
    function mnemonicsOn() {
        return Harness.mnemonicOf("&W") !== ""
    }
    /// Whether the product reads keys here: Qt's default, which is on everywhere but Apple's systems
    /// (`qt_set_sequence_auto_mnemonic`). The witness is judged by it, not by Qt's state in the run — a switch turning
    /// every key off would bring that state along with it.
    function keysHere() {
        return ["osx", "macos", "ios", "tvos", "visionos"].indexOf(Qt.platform.os) < 0
    }
    /// What the run ends on: whether a row says a name with an `&`, whether ↓ lit a row, whether the menu stood with
    /// none of its cards open after the letter — a pressed row takes its menu down
    /// (`QQuickMenuPrivate::onItemTriggered`), and a card's title row opens its card — and what Qt read in the rows
    /// then; and whether the witness's key opened its card where the product reads keys and only there. Past
    /// `witness=`, what differs by OS.
    function ampLine(surface, letter) {
        const menu = acts.menuOn(surface)
        const card = ampKeyTimer.witnessed("card")
        const fired = !!card && card.opened
        return "amp_key on=" + surface + " key=" + letter + " named=" + acts.ampNamed(menu, letter)
               + " reached=" + (ampKeyTimer.witnessed("lit") >= 0) + " stood=" + ampKeyTimer.witnessed("stood")
               + " qt_keys=" + ampKeyTimer.witnessed("qtKeys")
               + " witness=" + (fired === acts.keysHere() ? "as-platform" : "against-platform")
               + " os=" + Qt.platform.os + " mnemonics=" + (acts.mnemonicsOn() ? "on" : "off") + " fired=" + fired
    }

    /// The witness (`ampKeyTimer`): a card the app gives `W`, the one key given in the run. Its row runs nothing.
    Component {
        id: witnessCard
        AppMenu {
            words: "Witness"
            accessKey: "W"
            AppMenuItem {
                words: "Inert"
            }
        }
    }

    // Raises the menu as `key-menu` does, then ↓, then the letter, then the witness's card and its key. No ceiling: a
    // menu the keys never reach, or a witness's card its key never opens, is ended by the watchdog.
    PageStage {
        id: ampKeyTimer
        name: "amp_key"
        order: ["pressed", "asked", "lit", "keyed", "added", "witnessed"]
        property string letter: ""
        property string surface: ""
        property string rest: ""
        onTriggered: {
            const op = ampKeyTimer
            if (op.at("start")) {
                if (acts.surfaces.indexOf(op.surface) < 0)
                    op.note("amp_key surface=" + op.surface + " unknown")
                // Pressed until what it lands on is there.
                op.input("pressed", () => acts.press(op.surface, op.rest))
                return
            }
            if (op.at("pressed")) {
                if (!Awaited.all("amp_key", acts.landing(op.surface, op.rest)))
                    return
                if (!Awaited.all("amp_key_page", { "page": PageSettled.settled(acts.page) }))
                    return
                op.input("asked", () => {
                    acts.ask(op.surface, op.rest)
                })
                return
            }
            const menu = acts.menuOn(op.surface)
            if (op.at("asked")) {
                if (!Awaited.all("amp_key_menu", { "opened": menu.opened }))
                    return
                // ↓ lights the menu's first row it can stop on (`QQuickMenu::keyPressEvent`), the key in before the
                // call returns (`Harness.clickKey`): kept as the index lit.
                op.input("lit", () => Harness.clickKey(Qt.Key_Down, Qt.NoModifier, "")
                                      && op.witness("lit", menu.currentIndex) !== undefined)
                return
            }
            if (op.at("lit")) {
                // Qt's key code for a letter is its capital's code.
                const key = op.letter.toUpperCase().charCodeAt(0)
                op.input("keyed", () => Harness.clickKey(key, Qt.NoModifier, op.letter))
                return
            }
            if (op.at("keyed")) {
                // What the letter left, read before the witness joins; then the witness's card, its title row built
                // by the menu as it is added (`AppMenu.delegate`).
                op.input("added", () => {
                    const card = witnessCard.createObject(menu)
                    if (card === null)
                        return false
                    op.witness("stood", menu.opened && acts.openCards(menu) === 0)
                    op.witness("qtKeys", acts.qtKeys(menu))
                    menu.addMenu(op.witness("card", card))
                    return true
                })
                return
            }
            if (op.at("added")) {
                op.input("witnessed", () => Harness.clickKey(Qt.Key_W, Qt.NoModifier, "w"))
                return
            }
            // Where Qt reads keys, the card stands open; elsewhere nothing moves, and the line says so.
            op.complete({ "name": "amp_key_pressed",
                          "when": () => ({ "witness": op.witnessed("card").opened || !acts.mnemonicsOn() }),
                          "report": () => acts.ampLine(op.surface, op.letter) })
        }
    }
}
