import QtQuick
import platitude.ui

// ---- a menu drawn off core's answer ------------------------------------
// One stand's answer (`GitFacts.menuOn` and the other doors — core's `menu::lines`, `encode::MenuAnswer`): which rows
// the menu and its cards have, why each is greyed, and the seat each stands in. The answer decides the menu (core's
// `menu` module says the rule): a row is declared once, in its menu, and names its kind (`AppMenuItem.word`); this draws
// the first level `menu` and the type's cards it carries (`AppMenu.word`) off the answer — which rows are on offer, why
// each greys (`AppMenuItem.why`), their order, and a divider where the group changes. No row of the type writes its
// own `offered` or `blockedReason`, and no divider stands between two of them (`cargo xtask structure`). What a press
// sends stays the row's own.
//
// Drawn with every answer. A fresh stand (the shape let go — `release`) moves the rows into the answer's order and
// parts the groups; standing again with the menu up (`again`, the shape held — `AppMenu.holdShape`) moves only what
// each row says: a row gone from the answer greys where it stands (`AppMenuItem.withdrawn`), one come stays out until
// the menu is raised again (デザイン規約 §メニュー). The rows are the menu's own and are never made anew — moved
// (`Menu.moveItem`), not rebuilt —, so a press under way and the held shape keep. Rows outside the type (the path card,
// the GITHUB card) name no kind and stand after the drawn ones, in the order declared — over the one group at the foot,
// what the graph draws (`menu::Group::Graph`).
//
// It also says what the menu stands under and when a standing menu stands again, one rule for every opener. **A row
// waits only for a write out that may change what it reads** (core's `menu::decide` against each write's footprint —
// `menu::Why::Running`): every write out of the tab, whoever asked it — as the menu opened or while it is up, a row
// pressed in it among them, whose write its siblings would act on wrongly —, which the tab keeps for each menu by the
// number it hands it (`capture`, `under`, `RepoTab.standMenu`, `ops::MenuStands`). The pressed row itself keeps
// what it said: its hold and git's answer to it stand on (`AppMenuItem.held`, `pressedWords`). The menu stands again
// when one of those writes settles or another is asked (`outRevision`), what the rows read moved while no tree write is
// out (`moved`), or the tree write that was out ended (`treeHeld` off, `treeLetGo`) — once a turn, as a wait where what
// the writes out as the menu opened may change moved while a row waited, else as a follow (`settleStand`). The opener
// answers `standAgain`: it reads what the rows stand on now and hands a new answer — or closes the menu, the thing it
// was opened on gone.
//
// A `QtObject`: the menus hold it as a property value (rules-refs/app-ui.md「Item の中に置く `QtObject` 製の部品は
// 読み取り専用プロパティの値にする」). Nets: `tst_menulines` (the drawing), `tst_menuwait` / `tst_commitrowmenu` (the
// stands).
QtObject {
    id: menuLines

    /// The stand's answer, whole: its `lines` in drawing order, each a row's `word` (`menu::Row::word`), `why` it is
    /// greyed (`menu::Why::word`, empty while live), whether that is a write out (`running`), what its press takes
    /// beyond its words (`warn`, `menu::Warn::word`) and its seat — `group` the first-level group (a card's row, its
    /// card's), `card` the card it hangs behind and `cardGroup` its group in there, both empty on the first level
    /// (`encode::MenuLine`). Undefined before the first stand.
    property var answer: undefined
    /// The first level the answer is drawn into, and through it the cards of the type it carries; null while the
    /// answer is only read (`has` / `why`). An opener with several first levels (`CommitRowMenu`: a commit's, a
    /// stash's, another worktree's) sets the one it raises before it hands the answer: a new level draws nothing, the
    /// answer meant for it does.
    property AppMenu menu: null
    onAnswerChanged: menuLines.draw()
    /// The answer's rows and cards the last stand found no part for on the level their seat names, `card/row` for a
    /// card's row — none, unless a menu lacks a part its class has, which the stand says as a warning (`cargo xtask
    /// structure` sees only that every row has a part somewhere).
    property var undrawn: []

    /// Whatever moves each time what the rows read has moved (`RepoPage.menuReadRevision`, the names a menu reads):
    /// a standing menu follows it a turn later, while nothing is out.
    property var moved: undefined
    /// `moved` moved since the menu last stood: a follow is still to come. Any stand reads what moved and settles it,
    /// so a command's end landing in the turn of its move stands the menu once.
    property bool followDue: false
    /// The worktree as it stood when the write out that may move the tree or HEAD was asked (`RepoPage.treeAtAsk`),
    /// bound by the opener; null while none is. While it stands (`treeHeld`) the rows stand on it, whatever stands the
    /// menu again (`treeOf`), and follow no reading that moves meanwhile (`moved`); its end stands the menu again
    /// (`treeLetGo`).
    property var treeAtAsk: null
    readonly property bool treeHeld: menuLines.treeAtAsk !== null
    /// What every stand reads its rows off: the worktree's `reading` as it is, or the one a write out was asked on.
    function treeOf(worktree) {
        return menuLines.treeHeld ? menuLines.treeAtAsk : worktree.reading
    }
    /// The tab whose writes the menu stands under (`RepoTab`); null — or one that keeps no writes (a test's) —: none,
    /// and no row waits.
    property var tab: null
    readonly property bool tabWrites: menuLines.tab !== null && menuLines.tab.standMenu !== undefined
    /// `RepoTab.writesOutRevision`, bound by the opener: a write settling or asked stands the menu again.
    property int outRevision: 0
    /// The number the tab keeps this menu's stand under (`RepoTab.standMenu`); 0 before the first.
    property int stand: 0
    /// The fresh stand had a row waiting: what the writes out as the menu opened may change moving stands it again as a
    /// wait.
    property bool openWaited: false
    /// A fresh stand's draw is still to come (`release`): it takes `openWaited` from what it draws.
    property bool freshStandDue: false
    /// The tree write that was out ended since the menu last stood.
    property bool treeEnded: false
    /// The menu is up and stands again: the opener reads again what the rows stand on and hands the answer — or closes
    /// the menu, what it was opened on gone. `again`: `wait` where what the writes out as the menu opened may change
    /// moved while a row waited (`settleStand`), `follow` for anything else that moved with the menu up — a write
    /// ending with no row waiting, one a row of it asked settling, a reading moved — the cards' rows that reach over
    /// there keep their leases either way, and git's answers about a branch hold only while following
    /// (`RefBranchMenu.standOn`).
    signal standAgain(string again)

    /// Whether the answer has the row `row` (its word).
    function has(row) {
        return menuLines.lineOf(row) !== undefined
    }
    /// Why that row is greyed, as core words it — `Words.menuWhy` says it; empty while it is live and for no row.
    function why(row) {
        const line = menuLines.lineOf(row)
        return line === undefined ? "" : line.why
    }
    /// The answer's line for the row `row`; undefined for none.
    function lineOf(row) {
        return menuLines.answer === undefined ? undefined : menuLines.answer.lines.find(line => line.word === row)
    }
    /// Whether the row is there and can be pressed.
    function live(row) {
        return menuLines.has(row) && menuLines.why(row) === ""
    }
    /// Whether a row of the answer waits for a write out (`menu::Why::Running`).
    function waits() {
        return menuLines.answer !== undefined && menuLines.answer.lines.some(line => line.running)
    }

    /// The writes the menu stands under, settled as it stands fresh: the ones out now — the ones asked after join them
    /// (`under`).
    function capture() {
        if (menuLines.tabWrites)
            menuLines.stand = menuLines.tab.standMenu(menuLines.stand)
    }
    /// What the writes the menu stands under may change, as the menu slots take it (`GitFacts.menuOn`'s `under`):
    /// every opener hands this to each stand. The tab remembers what it read, for `settleStand` to tell what moved.
    function under() {
        return menuLines.tabWrites ? menuLines.tab.menuUnder(menuLines.stand) : []
    }

    /// Before a fresh stand: the shape a standing menu held goes, on every level (`AppMenu.releaseShape`). The stand
    /// reads whatever moved.
    function release() {
        menuLines.followDue = false
        menuLines.treeEnded = false
        menuLines.capture()
        menuLines.freshStandDue = true
        menuLines.eachLevel(level => level.releaseShape())
    }
    /// The menu stands again with it up — `why` as `standAgain` says it. Nothing while it is down, and no follow is
    /// still to come to it: the next opening stands on whatever moved (`release`). The stand reads whatever moved, so
    /// a follow still due has nothing left to do.
    function again(why) {
        menuLines.followDue = false
        menuLines.treeEnded = false
        if (menuLines.menu === null || !menuLines.menu.visible)
            return
        menuLines.eachLevel(level => level.holdShape())
        menuLines.standAgain(why)
    }
    /// The tree write that was out ended: the menu stands again on the tree as it is, with whatever settled in the same
    /// turn (`settleStand`) — once.
    function treeLetGo() {
        menuLines.treeEnded = true
        restandLater.restart()
    }
    /// Everything that stands the menu again in a turn, read in one place so the turn stands it once, whichever cause
    /// comes first: what the menu stands under moved, or the tree write ended — as a wait where what the writes out as
    /// the menu opened may change moved (`ops::Moved.open`) while the fresh stand had a row waiting (git's answers
    /// about a branch are asked again then, `RefBranchMenu.standOn`), else as a follow, which keeps them: a write a row
    /// of the open menu asked settling is that row's answer arriving —; or, with no tree write out, what the rows read
    /// moved (`moved`). The stand reads all of it, so the other cause's turn finds nothing left.
    /// Which write the waiting row waited for is not told apart: of two out as the menu opened that may change
    /// different things, the one no row waited for settling stands a wait too, and git's answers about a branch are
    /// asked again — a forced delete git's refusal offered goes back to the plain one until git answers again. Two such
    /// writes out as a menu opens is rare, telling them apart is a record per row, and nothing but the answer is lost:
    /// left so.
    function settleStand() {
        if (menuLines.menu === null || !menuLines.menu.visible)
            return
        let kind = menuLines.treeEnded ? "follow" : ""
        if (menuLines.tabWrites) {
            const moved = menuLines.tab.menuMoved(menuLines.stand)
            if (moved.open && menuLines.openWaited)
                kind = "wait"
            else if (moved.all)
                kind = "follow"
        }
        if (kind === "" && menuLines.followDue && !menuLines.treeHeld)
            kind = "follow"
        if (kind !== "")
            menuLines.again(kind)
    }
    onMovedChanged: {
        menuLines.followDue = true
        followLater.restart()
    }
    onTreeHeldChanged: if (!menuLines.treeHeld) menuLines.treeLetGo()
    onOutRevisionChanged: restandLater.restart()
    readonly property TurnLater followLater: TurnLater {
        id: followLater
        onTriggered: menuLines.settleStand()
    }
    readonly property TurnLater restandLater: TurnLater {
        id: restandLater
        onTriggered: menuLines.settleStand()
    }

    /// `act` on the first level and on every card under it — one outside the type too (`GitHubMenu`), whose rows
    /// nothing here draws but which keep their shape with the menu's all the same (`again`): a row of it going off
    /// offer with the menu up greys where it stands (`AppMenuItem.withdrawn`) rather than leave the card.
    function eachLevel(act) {
        if (menuLines.menu === null)
            return
        const levels = [menuLines.menu]
        for (let at = 0; at < levels.length; at++) {
            act(levels[at])
            for (let i = 0; i < levels[at].count; i++) {
                const item = levels[at].itemAt(i)
                if (item && item.subMenu && item.subMenu.holdShape !== undefined)
                    levels.push(item.subMenu)
            }
        }
    }
    /// The card of the type the title row `item` opens; null for any other row.
    function cardOf(item) {
        return item && item.subMenu && item.subMenu.word !== undefined && item.subMenu.word !== "" ? item.subMenu
                                                                                                    : null
    }
    /// A row of the type: one that names its kind.
    function drawnRow(item) {
        return item && item.word !== undefined && item.word !== ""
    }

    function draw() {
        if (menuLines.menu === null || menuLines.answer === undefined)
            return
        if (menuLines.freshStandDue) {
            menuLines.freshStandDue = false
            menuLines.openWaited = menuLines.waits()
        }
        const missed = []
        menuLines.drawLevel(menuLines.menu, "", missed)
        menuLines.undrawn = missed
        // ASCII, as Qt's own warnings: a run reads it whatever a Windows console's code page (`verify::gaps`).
        if (missed.length > 0)
            console.warn("MenuLines: a row with no part: " + missed.join(", "))
    }
    /// What the level of `card` ("" for the first level) draws, in order: its rows, and on the first level each card's
    /// title where the card's first row stands (a card's rows are one run in drawing order).
    function entriesOf(card) {
        const entries = []
        for (const line of menuLines.answer.lines) {
            if (card !== "") {
                if (line.card === card)
                    entries.push({ "card": "", "word": line.word, "why": line.why, "running": line.running,
                                   "warn": line.warn, "group": line.cardGroup })
            } else if (line.card === "") {
                entries.push({ "card": "", "word": line.word, "why": line.why, "running": line.running,
                               "warn": line.warn, "group": line.group })
            } else if (entries.length === 0 || entries[entries.length - 1].card !== line.card) {
                entries.push({ "card": line.card, "word": "", "why": "", "running": false, "warn": "",
                               "group": line.group })
            }
        }
        return entries
    }
    /// Draws the level of `card` ("" for the first level) and the cards on it, naming in `missed` what the answer has
    /// that the level has no part for.
    function drawLevel(level, card, missed) {
        const entries = menuLines.entriesOf(card)
        const parts = []
        for (let i = 0; i < level.count; i++) {
            const item = level.itemAt(i)
            const sub = menuLines.cardOf(item)
            if (sub !== null) {
                parts.push("card:" + sub.word)
                continue
            }
            if (!menuLines.drawnRow(item))
                continue
            parts.push(item.word)
            const entry = entries.find(each => each.card === "" && each.word === item.word)
            item.offered = entry !== undefined
            // A row pressed in this menu does not wait for its own write until git answers it: its hold and git's
            // answer stand on (`AppMenu.pressedWords`).
            const ownWrite = entry !== undefined && entry.running
                             && (level.pressedWords || []).indexOf(item.word) >= 0
            if (!ownWrite) {
                item.why = entry !== undefined ? entry.why : ""
                item.warn = entry !== undefined ? entry.warn : ""
            }
        }
        for (const entry of entries) {
            if (parts.indexOf(entry.card !== "" ? "card:" + entry.card : entry.word) < 0)
                missed.push(card !== "" ? card + "/" + entry.word : entry.card !== "" ? "card " + entry.card
                                                                                       : entry.word)
        }
        if (!level.shapeHeld)
            menuLines.arrange(level, entries)
        // Every card of the type on this level, one the answer has no rows for too: its rows go out with it. Whether it
        // applies is the fresh stand's, as which rows stand is: standing again, a card whose rows the answer took away
        // keeps its title row, greyed with them and still opening (`AppMenuItem.cardOut`), where each row says why.
        for (let i = 0; i < level.count; i++) {
            const sub = menuLines.cardOf(level.itemAt(i))
            if (sub === null)
                continue
            if (!level.shapeHeld)
                sub.applies = entries.some(each => each.card === sub.word)
            menuLines.drawLevel(sub, sub.word, missed)
        }
    }
    /// The level's drawn rows and cards in the answer's order at its head, a divider wherever the group changes; the
    /// rest — rows the answer has not, and what stands outside the type — after them as they were; and the row of what
    /// the graph draws at the foot, under all of it, behind a divider of its own.
    function arrange(level, entries) {
        for (let i = level.count - 1; i >= 0; i--) {
            const item = level.itemAt(i)
            if (item && item.drawn === true)
                level.removeItem(item)
        }
        const groups = []
        let feet = 0
        for (const entry of entries) {
            let from = -1
            for (let i = groups.length; i < level.count && from < 0; i++) {
                const item = level.itemAt(i)
                if (entry.card !== "" ? menuLines.cardOf(item) !== null && item.subMenu.word === entry.card
                                      : menuLines.drawnRow(item) && item.word === entry.word)
                    from = i
            }
            // A row this level has no part for stands nowhere; `drawLevel` named it.
            if (from < 0)
                continue
            if (entry.group === "graph") {
                if (from !== level.count - 1)
                    level.moveItem(from, level.count - 1)
                feet++
                continue
            }
            if (from !== groups.length)
                level.moveItem(from, groups.length)
            groups.push(entry.group)
        }
        // Made under the menu's face, an item every menu has, then moved into the list by `insertItem`; `removeItem` above
        // destroys it. Made under the menu itself, which is no item, it stands out of the scene and Qt warns; made under
        // the menu's list, it does not divide (`tst_menulines`).
        if (feet > 0)
            level.insertItem(level.count - feet, dividerPart.createObject(level.background, { "inMenu": level }))
        for (let at = groups.length - 1; at > 0; at--) {
            if (groups[at] !== groups[at - 1])
                level.insertItem(at, dividerPart.createObject(level.background, { "inMenu": level }))
        }
    }
    /// A divider between two groups of drawn rows; `drawn` tells it from one the menu declares.
    readonly property Component dividerPart: Component {
        id: dividerPart
        AppMenuSeparator {
            readonly property bool drawn: true
        }
    }
}
