pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui
import platitude.ui.hover

/// The left menu's eyes — a heading's and a row's (`NavEye`) — and the menus' row that says the same
/// (`HideMenuItem`): whether the graph draws a section, a folder, a ref, a worktree or a stash
/// (`platitude_core::hiding`).
// An `Item` only because `QtObject` has no default property to hold the timers below.
Item {
    id: acts

    /// `var` because naming its type would be a cycle: the driver is the file that builds this one.
    required property var driver

    readonly property var page: driver.page
    readonly property var graphModel: driver.graphModel
    readonly property var navProbe: driver.navProbe
    readonly property var branchesModel: driver.branchesModel
    readonly property var remotesModel: driver.remotesModel
    readonly property var worktreesModel: driver.worktreesModel
    readonly property var stashesModel: driver.stashesModel
    readonly property var tagsModel: driver.tagsModel

    /// The eyes the argument names, in order: `<section>:<row>[,<section>:<row>…]`, each row as its list shows it now
    /// (on `basic`: `branch:0` the `feature` folder, `branch:1` `feature/topic-a`, `remote:0` the `origin` row), or
    /// `<section>:head` for the section's own, kept here as row -1. `:eye` after one puts the hand of `nav-eye-hover`
    /// on the eye itself, not only on what it stands ahead of.
    readonly property var steps: Harness.autoActArg.split(",").map(spot => {
        const parts = spot.split(":")
        return { "kind": parts[0], "row": parts.length < 2 ? 0 : parts[1] === "head" ? -1 : Number(parts[1]),
                 "onEye": parts[2] === "eye" }
    })
    function eyeOf(step) {
        return step.row < 0 ? acts.navProbe.headEye(step.kind) : acts.navProbe.rowEye(step.kind, step.row)
    }
    /// The hand's stand-in put on what that eye stands beside, or taken off it.
    function pointAt(step, on) {
        if (step.row < 0)
            acts.navProbe.headOf(step.kind).pointed = on
        else
            acts.navProbe.pointTipAt(step.kind, on ? step.row : -1)
    }
    function press(step) {
        return step.row < 0 ? acts.navProbe.pressHeadEye(step.kind) : acts.navProbe.pressRowEye(step.kind, step.row)
    }

    /// Runs `act` if it is this family's and says whether it was; `AutoActDriver` asks each family in turn, so a verb
    /// belongs to one.
    function run(act, arg) {
        if (act === "nav-eye") {
            eyeTimer.order = acts.steps.map((step, at) => "pressed" + (at + 1))
            eyeTimer.start()
        } else if (act === "nav-eye-hover") {
            eyeHoverTimer.start()
        } else if (act === "nav-eye-menu") {
            eyeMenuTimer.start()
        } else {
            return false
        }
        return true
    }
    /// What every named eye says now, in the argument's order.
    function eyes() {
        return acts.steps.map(step => acts.eyeOf(step)).join(",")
    }

    // _PGG_AUTO_ACT=nav-eye: each named eye pressed in turn, the hand's stand-in put on its row first, as a real one
    // must be for a shown row's eye to be out, and taken off after: the picture is the menu at rest. A press is landed
    // once that eye has turned — its list has read the rules again at the hub's word — and the page has read what
    // followed: the graph drawn and walked by the new rules, which the page's graph term waits out
    // (`RepoSession::graph_settled_at` counts the pass the press took). The next is pressed only then, so each press
    // is a picture git has answered.
    //
    // `gone=` is how many rows the graph had lost after each press, in order: the commits only what is hidden reached.
    // A hidden ref whose commits something shown still reaches loses its chips and no row. The commit only
    // `v1.1-kept` reaches is `--preset tagonly`'s (`tag:head`, and pressed twice, back again).
    PageStage {
        id: eyeTimer
        name: "nav_eye"
        /// The step `at` (from 1) has landed: its row's eye turned from what it said as it was pressed.
        function landed(at) {
            const step = acts.steps[at - 1]
            return {
                "turned": acts.eyeOf(step) !== eyeTimer.witnessed("was" + at),
                "settled": PageSettled.settled(acts.page)
            }
        }
        /// The rows lost after the press `at`: read as the next one is made, the last as the run reports.
        function lost(at) {
            const rows = at < acts.steps.length ? eyeTimer.witnessed("rows" + at) : acts.graphModel.rowTotal
            return eyeTimer.witnessed("rows0") - rows
        }
        onTriggered: {
            const op = eyeTimer
            for (let at = 1; at <= acts.steps.length; ++at) {
                const before = at === 1 ? "start" : "pressed" + (at - 1)
                if (!op.at(before))
                    continue
                if (at > 1 && !Awaited.all("nav_eye_" + (at - 1), op.landed(at - 1)))
                    return
                if (at === 1 && !Awaited.all("nav_eye_page", { "settled": PageSettled.settled(acts.page) }))
                    return
                const step = acts.steps[at - 1]
                op.input("pressed" + at, () => {
                    op.witness("rows" + (at - 1), acts.graphModel.rowTotal)
                    op.witness("was" + at, acts.eyeOf(step))
                    acts.pointAt(step, true)
                    const pressed = acts.press(step)
                    acts.pointAt(step, false)
                    return pressed
                })
                return
            }
            op.complete({
                "name": "nav_eye_landed",
                "when": () => op.landed(acts.steps.length),
                "report": () => "nav_eye eyes=" + acts.eyes()
                                + " gone=" + acts.steps.map((step, at) => op.lost(at + 1)).join(",") })
        }
    }

    /// `nav-eye-menu`'s argument, `<entrance>:<name>[:open]`: `ref` the left menu's ref menu (`RefRowMenu`) — a
    /// `worktree`'s by its folder and a `stash`'s by its row among them —, `chip` the graph chip's (`CommitRowMenu`
    /// aimed at the name), `stash-row` the graph row's of that stash, `remote` a remote's own row's (`RemoteRowMenu`);
    /// `open` leaves the menu standing with the row's card out, nothing pressed.
    readonly property var menuArg: Harness.autoActArg.split(":")
    readonly property string menuEntrance: acts.menuArg[0]
    readonly property string menuName: acts.menuArg.length < 2 ? "" : acts.menuArg[1]
    readonly property bool menuStands: acts.menuArg[2] === "open"
    /// The kind of `menuName` — a local branch, else a remote-tracking one, else a tag, where the entrance does not
    /// say; a remote's row stands for the remote's branches.
    function menuKind() {
        const entrance = acts.menuEntrance
        if (entrance === "remote" || entrance === "worktree")
            return entrance
        if (entrance === "stash" || entrance === "stash-row")
            return "stash"
        return acts.branchesModel.oidOfName(acts.menuName) !== "" ? "branch"
             : acts.remotesModel.oidOfName(acts.menuName) !== "" ? "remote" : "tag"
    }
    function menuSection() {
        const kind = acts.menuKind()
        return kind === "branch" ? acts.branchesModel : kind === "remote" ? acts.remotesModel
             : kind === "worktree" ? acts.worktreesModel : kind === "stash" ? acts.stashesModel : acts.tagsModel
    }
    /// What the section knows the thing by: a stash by its commit, a worktree by its path, the rest by the name given.
    function menuFull() {
        const section = acts.menuSection()
        if (acts.menuKind() === "stash")
            return section.fullAt(Number(acts.menuName))
        if (acts.menuKind() !== "worktree")
            return acts.menuName
        for (let at = 0; at < section.total; at++) {
            if (section.nameAt(at) === acts.menuName)
                return section.fullAt(at)
        }
        return ""
    }
    /// What the graph does with the menu's thing now, as its row's eye says it.
    function menuEye() {
        return acts.menuSection().graphEyeOf(acts.menuFull(), acts.menuEntrance === "remote")
    }
    /// The entrance's menu, the card of the name's kind on it (null on a remote's and a stash's, which have none), and
    /// the row that hides the name (`HideMenuItem`).
    function eyeMenu() {
        return acts.menuEntrance === "chip" ? acts.driver.commitMenu
             : acts.menuEntrance === "stash-row" ? acts.driver.commitRowMenu.stashLevel
             : acts.menuEntrance === "remote" ? acts.driver.remoteMenu : acts.driver.refMenu
    }
    function eyeMenuCard() {
        const kind = acts.menuKind()
        const chip = acts.menuEntrance === "chip"
        return acts.menuEntrance === "remote" || kind === "stash" ? null
             : kind === "worktree" ? acts.driver.refWorktreeCard
             : kind === "tag" ? (chip ? acts.driver.commitTagCard : acts.driver.refTagCard)
             : chip ? acts.driver.commitBranchCard : acts.driver.refBranchCard
    }
    function eyeMenuItem() {
        const card = acts.eyeMenuCard()
        return card !== null ? card.graphItem
             : acts.menuEntrance === "stash-row" ? acts.driver.commitRowMenu.stashGraphItem
             : acts.menuEntrance === "stash" ? acts.driver.refRowMenu.stashGraphItem
             : acts.driver.remoteRowMenu.graphItem
    }
    /// Raises the entrance's menu on the name; answers whether it stands open.
    function raiseEyeMenu() {
        const kind = acts.menuKind()
        if (acts.menuEntrance === "remote")
            return acts.page.openRemoteMenu(acts.menuName) && acts.eyeMenu().opened
        const section = acts.menuSection()
        const full = acts.menuFull()
        if (kind === "stash" || kind === "worktree") {
            if (full === "")
                return false
            if (acts.menuEntrance === "stash-row")
                acts.page.openRowMenu(full)
            else
                acts.page.openRefMenu(kind, kind === "stash" ? section.nameAt(Number(acts.menuName)) : acts.menuName,
                                      full, section.oidOfFull(full))
            return acts.eyeMenu().opened
        }
        const oid = section.oidOfName(acts.menuName)
        if (acts.menuEntrance === "chip")
            acts.page.openRowMenu(oid, { "kind": kind, "name": acts.menuName })
        else
            acts.page.openRefMenu(kind, acts.menuName, acts.menuName, oid)
        return acts.eyeMenu().opened
    }

    // _PGG_AUTO_ACT=nav-eye-menu: the menu raised on a thing at one of its entrances, the card of its kind opened on
    // it, and the row that hides it pressed — the row's click, which closes the menu as a click on it does. Landed once
    // the thing's eye has turned and the page has read the walk by the new rules, as `nav-eye`. `row=` is what the row
    // said as it was pressed; `gone=` the rows the graph lost.
    PageStage {
        id: eyeMenuTimer
        name: "nav_eye_menu"
        order: acts.menuStands ? ["raised"] : ["raised", "pressed"]
        function landed() {
            return {
                "turned": acts.menuEye() !== eyeMenuTimer.witnessed("was"),
                "settled": PageSettled.settled(acts.page)
            }
        }
        onTriggered: {
            const op = eyeMenuTimer
            if (op.at("start")) {
                if (!Awaited.all("nav_eye_menu_ready", { "settled": PageSettled.settled(acts.page),
                                                         "live": acts.driver.menusLive() }))
                    return
                op.input("raised", () => {
                    op.witness("rows", acts.graphModel.rowTotal)
                    op.witness("was", acts.menuEye())
                    const card = acts.eyeMenuCard()
                    return acts.raiseEyeMenu() && (card === null || acts.eyeMenu().openSub(card))
                })
                return
            }
            if (acts.menuStands) {
                op.complete({
                    "name": "nav_eye_menu_stands",
                    "when": () => ({ "offered": acts.eyeMenuItem().present }),
                    "report": () => "nav_eye_menu row=" + acts.eyeMenuItem().words.replace(/ /g, "_")
                                    + " open=" + acts.eyeMenu().opened })
                return
            }
            if (op.at("raised")) {
                const item = acts.eyeMenuItem()
                if (!Awaited.all("nav_eye_menu_row", { "offered": item.present }))
                    return
                op.input("pressed", () => {
                    op.witness("row", item.words)
                    item.triggered()
                    acts.driver.menuLeaving(acts.eyeMenu())
                    acts.eyeMenu().close()
                    return true
                })
                return
            }
            op.complete({
                "name": "nav_eye_menu_landed",
                "when": () => op.landed(),
                "report": () => "nav_eye_menu row=" + op.witnessed("row").replace(/ /g, "_")
                                + " eye=" + acts.menuEye()
                                + " gone=" + (op.witnessed("rows") - acts.graphModel.rowTotal) })
        }
    }

    // _PGG_AUTO_ACT=nav-eye-hover: the hand's stand-in on the first named row or heading and left there — a shown row's
    // eye comes out under it, and a heading's lights. Nothing is pressed. On the eye itself (`:eye`), the window's box
    // says what a press there does (`tip=`), against the eye with no gap between (`flush=`), and the row does not open
    // for the hand (`open=`).
    PageStage {
        id: eyeHoverTimer
        name: "nav_eye_hover"
        readonly property var step: acts.steps[0]
        /// What the eye under the hand says, and whether it is out and lit — read afresh in each reading.
        function said() {
            const step = eyeHoverTimer.step
            return { "eye": acts.eyeOf(step),
                     "out": step.row < 0 ? acts.navProbe.headOf(step.kind).sectionEye.handNear
                                         : acts.navProbe.rowEyeOut(step.kind, step.row) }
        }
        function point() {
            const step = eyeHoverTimer.step
            acts.pointAt(step, true)
            if (!step.onEye)
                return true
            if (step.row >= 0)
                return acts.navProbe.pointRowEye(step.kind, step.row, true)
            acts.navProbe.headOf(step.kind).sectionEye.pointedAt = true
            return true
        }
        /// The box's foot on the eye's top, or its top on the eye's foot, and over the eye's middle.
        function tipFlush() {
            const box = Tips.box
            const eye = box.parent
            return eye instanceof NavEye && (box.y + box.height === 0 || box.y === eye.height)
                   && box.x < eye.width / 2 && box.x + box.width > eye.width / 2
        }
        function tipSaid() {
            return " tip=" + Tips.box.text.replace(/ /g, "_") + " flush=" + eyeHoverTimer.tipFlush()
                   + " open=" + acts.navProbe.sidebar.rowFactsOpen
        }
        onTriggered: {
            const op = eyeHoverTimer
            if (op.at("start")) {
                if (!Awaited.all("nav_eye_hover_page", { "settled": PageSettled.settled(acts.page) }))
                    return
                op.input("pointed", () => op.point())
                return
            }
            op.complete({
                "name": "nav_eye_out",
                "when": () => ({ "out": op.said().out, "told": !op.step.onEye || Tips.box.visible }),
                "report": () => "nav_eye_hover eye=" + op.said().eye + " out=" + op.said().out
                                + (op.step.onEye ? op.tipSaid() : "") })
        }
    }
}
