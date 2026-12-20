import QtQuick
import QtQuick.Controls.Fusion
import platitude
import platitude.ui
import platitude.ui.input
import QtQml.Models

// Clicks on the app's own rows under presses made at times of the run's own (`presses`, which says how and why not
// QML's `TestCase`): the graph's rows (`GraphList` of `GraphRowDelegate`s — a commit with a branch, another worktree's
// uncommitted row), the lane column's strip over them (`GraphLanePan`), HEAD's stand-in (`GraphHeadPin`), the card a
// chip unfolds into (`RefListPopup`) with the line under a name that goes elsewhere, the left menu's rows
// (`NavItemDelegate`, each surface with its `ReclickGesture`) and the lines an open one puts out (`NavRowFacts`), and
// the column boundaries over the rows (`GraphColumnDividers`), the window's watcher (`FocusRelease`), wired as `Main`,
// `GraphPane` and `RowHoverHost` wire them, the uncommitted row and more commits below, the last with a branch over
// bare ground. A press goes in through the window system's road — Qt Gui reads it as a hand's, pairs it into a
// double-click as it does one, and sends its double-click event — unless a case sends it stamped to the window
// (`stamped`), past Qt Gui: no press there is ever half of a double-click. A case's inputs are dealt in one turn,
// however far apart they were made, unless it holds the window still (`hold`) or lets turns run until something has
// happened (`wait`).
Window {
    id: root
    width: 920
    height: 560
    visible: true

    /// The platform's double-click window, and how far a hand may move between its presses inside it.
    readonly property int interval: Application.styleHints.mouseDoubleClickInterval
    readonly property int distance: Application.styleHints.mouseDoubleClickDistance
    /// How far a finger's second tap may land from its first and still pair with it.
    readonly property int tapDistance: Application.styleHints.touchDoubleTapDistance

    /// The cases run, in order (`ReclickCases`, which says what a step is). Each case says what the surfaces answered
    /// and, as cases of its own, how many double-click events Qt Gui sent, the graph's current row and the commit it
    /// last picked (`<name>/qt`), how many double-clicks Qt Quick made of a finger's taps (`<name>/tap`), and press by
    /// press (`pressed`): the earlier press of the case the app's clock paired it with as the hand's double-click's
    /// second, and the one it closes a double-click with on the parts where that is another, and what the surfaces
    /// answered from it until the next press, with the rename waits standing after it (`<name>/presses`), and the
    /// double-click events Qt sent with it, Qt Gui's and Qt Quick's (`<name>/qtpresses`).
    readonly property ReclickCases catalogue: ReclickCases {
        interval: root.interval
        distance: root.distance
        tapDistance: root.tapDistance
        dragDistance: Application.styleHints.startDragDistance
        pressAndHold: Application.styleHints.mousePressAndHoldInterval
    }
    readonly property var cases: root.catalogue.all

    /// What stands over the rows for a case, and how each spot is found (window coordinates).
    readonly property var shows: ["card", "pin", "pinCarried", "pinLast", "pinCard", "mateCard", "torn"]

    property int at: -1
    property var left: []
    property real start: 0
    property bool ran: false
    /// What the surfaces answered in the case under way.
    property int selected: 0
    property int switched: 0
    property int opened: 0
    property int picked: 0
    property int chose: 0
    property int followed: 0
    property int navClicks: 0
    property int navGone: 0
    property int pinPresses: 0
    /// The double-clicks the column dividers answered.
    property int dividerDoubles: 0
    /// The names the gestures asked for, their waits run out (`ReclickGesture.renameAsked`).
    property int renameAsks: 0
    /// The times the window's own Escape shortcut ran (`cancel`).
    property int shortcutRan: 0
    /// The commit the graph last picked, and the double-click events Qt Gui and Qt Quick had sent as the case began.
    property string pickedOid: ""
    property int doublesBefore: 0
    property int tapsBefore: 0
    /// Where a hand's spot was last found: a spot on something the case takes away is pressed where it stood.
    property var spots: ({})
    /// The hand's presses in the case under way, each as a step put it in: the press it was dealt as, the earlier
    /// press the app's clock paired it with (`PressHand.stepPartner`), and what had been answered as it went in.
    property var pressed: []

    readonly property bool shown: root.active && root.contentItem.width > 0 && root.contentItem.height > 0

    function whenSo(target, signal, test, then) {
        if (test()) {
            then()
            return
        }
        const heard = () => {
            if (!test())
                return
            target[signal].disconnect(heard)
            then()
        }
        target[signal].connect(heard)
    }

    /// A commit's record as the model hands one over.
    function commit(n, labels) {
        return {
            "oid_hex": "c" + n + "00000000000000000000000000000000000000", "author": "someone",
            "author_time": 1700000000 + n, "subject": "commit " + n, "body": "", "node_lane": 0, "node_color": 0,
            "avatar": 0, "avatar_url": "", "co_authors": [], "geometry": [], "labels": labels, "stash_ref": "",
            "matched": false
        }
    }
    function chip(kind, name, marks) {
        return Object.assign({ "kind": kind, "name": name, "isHead": false, "hasRemote": false, "hasPr": false,
                               "here": true, "held": false, "locked": false, "home": false, "remote": "",
                               "key": kind + ":" + name },
                             marks === undefined ? {} : marks)
    }
    /// The graph's rows: a commit with a branch, a commit with another, another worktree's uncommitted row, more
    /// commits, and a branch on the last, with bare ground under it.
    readonly property var graphRows: {
        const rows = [root.commit(0, [root.chip("branch", "topic")]), root.commit(1, [root.chip("branch", "other")]),
                      Object.assign(root.commit(2, []), { "oid_hex": "", "subject": "" })]
        for (let n = 3; n < 7; n++)
            rows.push(root.commit(n, []))
        rows.push(root.commit(7, [root.chip("branch", "last")]))
        return rows
    }
    /// A graph's model: the rows, and what the rows and the list ask of the model besides — a `DelegateModel`, which
    /// carries both (an array handed to the list straight would lose all but the rows). Its delegate is the list's own,
    /// so each list has one of its own: two lists on one `DelegateModel` set its delegate over each other.
    component GraphRows: DelegateModel {
        property int headRow: -1
        property var goneChips: []
        property bool provisionalOn: false
        property int provisionalFirst: -1
        property int provisionalLast: -1
        property int provisionalRevision: 0
        property int carriedRevision: 0
        property bool growing: false
        property bool truncated: false
        property int walkedTotal: 0
        property int windowStep: 0
        property var tailGeometry: []
        property bool tailMatched: false
        signal statsChanged()
        function carriedAt(i) {
            return i === 2 ? { "path": "C:/trees/other", "name": "other", "tally": undefined } : undefined
        }
        function provisionalMenuShutAt(i) {
            return false
        }
        function growWindow() {}
        delegate: GraphRowDelegate {}
    }
    GraphRows {
        id: graphModel
        model: root.graphRows
        walkedTotal: root.graphRows.length
    }

    /// The middle of row `i`'s words, of its lane strip, of the stand-in, of a card row, of the line under one.
    function spot(name) {
        // `rowN`, its foot (`rowN-foot`, its last line of pixels) or its head (`rowN-head`, its first).
        const rowSpot = /^row(\d)(-foot|-head)?$/.exec(name)
        if (rowSpot !== null || name === "carried") {
            const i = rowSpot !== null ? Number(rowSpot[1]) : 2
            graph.forceLayout()
            const row = graph.itemAtIndex(i)
            const edge = rowSpot === null ? undefined : rowSpot[2]
            const y = edge === "-foot" ? row.height - 1 : edge === "-head" ? 0 : row.height / 2
            return row.mapToItem(null, columns.labelW + columns.graphColW + 60, y)
        }
        // The middle of the boundary between the graph column and the message column, across the first row.
        if (name === "divider") {
            graph.forceLayout()
            const row = graph.itemAtIndex(0)
            const x = dividers.mapToItem(null, dividers.graphDividerX + Theme.splitterWidth / 2, 0).x
            return Qt.point(x, row.mapToItem(null, 0, row.height / 2).y)
        }
        if (name === "lane0") {
            graph.forceLayout()
            const row = graph.itemAtIndex(0)
            return row.mapToItem(null, columns.labelW + 10, row.height / 2)
        }
        if (name === "pin")
            return pinHolder.visible ? root.pinSpot() : root.spots.pin
        if (name === "card0-right" || name === "beside-card") {
            if (!card.visible)
                return root.spots[name]
            const row = card.rowAt(0)
            return row.mapToItem(null, name === "card0-right" ? row.width - 2 : row.width + 5, Theme.rowHeight / 2)
        }
        if (name === "card0" || name === "card1") {
            if (!card.visible)
                return root.spots[name]
            const row = card.rowAt(name === "card0" ? 0 : 1)
            return row.mapToItem(null, 30, Theme.rowHeight / 2)
        }
        if (name === "mate") {
            if (!card.visible)
                return root.spots.mate
            const chip = card.rowAt(0).chip
            return chip.mapToItem(null, chip.width / 2, chip.height - chip.mateRoom / 2 - Theme.borderWidth)
        }
        if (name === "nav" || name === "nav2") {
            const row = name === "nav" ? nav : nav2
            return row.mapToItem(null, 40, row.height / 2)
        }
        // The open row's own line, over its lines.
        if (name === "open")
            return navOpen.mapToItem(null, 40, Theme.rowHeight / 2)
        // The left menu's last row, its last line of pixels.
        if (name === "navLast-foot")
            return navLast.mapToItem(null, 40, navLast.height - 1)
        if (name === "goes" || name === "nowhere" || name === "tornLine") {
            // Past the line's words, far enough from its end for a finger carried along it past the tap distance:
            // a carry takes none of the words, as a sweep would.
            const lines = name === "tornLine" ? tornOpen.factsItem : navOpen.factsItem
            const words = lines.lineWordsMiddle(name === "goes" ? 1 : 0)
            return lines.mapToItem(null, lines.width - root.tapDistance - 20, words.y)
        }
        // The open row's own line, over its lines.
        if (name === "torn")
            return tornNavSeat.item.mapToItem(null, 40, Theme.rowHeight / 2)
        if (name === "tornCarried") {
            const list = tornGraphSeat.item.list
            list.forceLayout()
            const row = list.itemAtIndex(2)
            return row.mapToItem(null, columns.labelW + columns.graphColW + 60, row.height / 2)
        }
        return pane.mapToItem(null, pane.width / 2, pane.height / 2)
    }
    function pinSpot() {
        return pin.mapToItem(null, columns.labelW + columns.graphColW + 60, pin.rowY + Theme.graphRowHeight / 2)
    }

    /// The next case, and the next of its steps: the scene's own code, run guarded (`guarded`).
    function nextCase() {
        root.guarded(root.startCase)
    }
    function nextStep() {
        root.guarded(root.takeSteps)
    }
    /// Runs `step`, the scene's own: where it throws, the scene says so (`error`, which fails the run) and ends —
    /// unguarded, it would stop where it threw and say nothing until the parent gave up on its silence.
    property bool threw: false
    function guarded(step) {
        if (root.threw)
            return
        try {
            step()
        } catch (e) {
            root.threw = true
            hand.say("error", String(e) + " " + e.stack)
            Qt.quit()
        }
    }
    function startCase() {
        root.at += 1
        if (root.at >= root.cases.length) {
            Qt.quit()
            return
        }
        const c = root.cases[root.at]
        root.selected = 0
        root.switched = 0
        root.opened = 0
        root.picked = 0
        root.chose = 0
        root.followed = 0
        root.navClicks = 0
        root.navGone = 0
        root.pinPresses = 0
        root.dividerDoubles = 0
        root.renameAsks = 0
        root.shortcutRan = 0
        root.pressed = []
        root.pickedOid = ""
        root.doublesBefore = hand.doubles()
        root.tapsBefore = hand.fingerDoubles()
        graph.currentIndex = -1
        graph.forgetClicks()
        graph.reclick.broken = false
        navGesture.forget()
        navGesture.broken = false
        root.left = c.steps.slice()
        // Far from every other case's presses: Qt Gui pairs presses by time alone, whatever case they came from.
        root.start = 100000 * (root.at + 1)
        root.showFor(c.show === undefined ? "" : c.show, () => {
            // Every spot found while what the case takes away still stands.
            const found = {}
            for (const name of ["pin", "card0", "card1", "mate", "card0-right", "beside-card"])
                found[name] = root.visibleSpot(name)
            root.spots = found
            root.nextStep()
        })
    }
    function visibleSpot(name) {
        if (name === "pin")
            return pinHolder.visible ? root.pinSpot() : Qt.point(-1, -1)
        return card.visible ? root.spot(name) : Qt.point(-1, -1)
    }
    /// Puts up what the case wants over the rows, and nothing else, then goes on.
    function showFor(what, then) {
        // The parts a double-click takes down as it leads, put up again for the case that takes them down.
        const torn = what === "torn"
        tornNavSeat.active = torn
        tornGraphSeat.active = torn
        tornOpen.openKey = torn ? tornOpen.rowKey : ""
        pinHolder.visible = what === "pin" || what === "pinCarried" || what === "pinLast" || what === "pinCard"
        pinHolder.over = what === "pinCarried" ? 2 : what === "pinLast" ? 7 : 0
        const wantCard = what === "card" || what === "pinCard" || what === "mateCard"
        card.onStandIn = what === "pinCard"
        card.mates = what === "mateCard" ? [root.mateGoing, null] : []
        if (!wantCard) {
            card.close()
            root.whenSo(card, "visibleChanged", () => !card.visible, then)
            return
        }
        card.close()
        root.whenSo(card, "visibleChanged", () => !card.visible, () => {
            const anchor = graph.itemAtIndex(0).mapToItem(graphArea, columns.labelW / 2, 0)
            card.x = anchor.x
            card.y = anchor.y
            card.listRoom = graphArea.height
            card.layOutRows()
            card.open()
            root.whenSo(card, "openedChanged", () => card.opened, then)
        })
    }
    readonly property var mateGoing: ({ "mark": "branch", "markTint": Theme.accent, "text": "main",
                                        "tone": Theme.textSecondary, "note": "", "to": { "key": "branch:main",
                                                                                          "oid": "abc" } })

    function takeSteps() {
        while (root.left.length > 0) {
            const step = root.left.shift()
            const kind = step[0]
            if (kind === "wait") {
                root.waitFor(step[1])
                return
            }
            if (kind === "frame") {
                root.frameThen(() => root.nextStep())
                return
            }
            if (kind === "drawn") {
                root.update()
                hand.drawFrame()
            } else if (kind === "hold")
                hand.hold(step[1])
            else if (kind === "key")
                root.keyAt(root.start + step[1])
            else if (kind === "letter")
                root.letterAt(root.start + step[1], step[2])
            else if (kind === "shortcut")
                root.shortcutAt(root.start + step[1])
            else if (kind === "acted")
                Hand.acted()
            else if (kind === "run")
                root.runClick(step[1])
            else if (kind === "touch")
                root.pressing(() => root.touchAt(step[1], root.start + step[2], step[3] === undefined ? {} : step[3]))
            else if (kind === "fdown")
                root.pressing(() => root.fingerDown(step[1], root.start + step[2]))
            else if (kind === "fmove" || kind === "fup")
                root.fingerTo(kind === "fup", root.start + step[1], step[2])
            else if (kind === "click" || kind === "down")
                root.pressing(() => root.put(kind, step[1], root.start + step[2], step[3] === undefined ? {} : step[3]))
            else
                root.put(kind, step[1], root.start + step[2], step[3] === undefined ? {} : step[3])
        }
        root.sayCase()
    }
    /// What the surfaces have answered so far, the double-click events Qt has sent, and the rename waits standing.
    function answers() {
        return { "selected": root.selected, "switched": root.switched, "opened": root.opened, "picked": root.picked,
                 "chose": root.chose, "followed": root.followed, "nav": root.navClicks, "navGone": root.navGone,
                 "pin": root.pinPresses, "divider": root.dividerDoubles,
                 "renameAsked": root.renameAsks, "qt": hand.doubles() + hand.fingerDoubles(),
                 "graphArmed": graph.renameWaiting, "navArmed": navGesture.armed }
    }
    /// A step that presses (`put`), kept among the case's presses.
    function pressing(put) {
        const before = root.answers()
        put()
        root.pressed = root.pressed.concat([{ "before": before, "press": hand.stepPress(),
                                              "partner": hand.stepPartner(), "closes": hand.stepCloses() }])
    }
    /// Each press of the case: the press it was paired with (its place in the case, `-` for none) — and after a `/`
    /// the one it closes a double-click with on the parts, where that is another (`InputTimes.closesDouble`) — and
    /// what was answered from it until the next, the waits standing after it; and the double-click events Qt sent with
    /// it.
    function sayPresses(name) {
        const end = root.answers()
        const said = []
        const qt = []
        for (let i = 0; i < root.pressed.length; i++) {
            const press = root.pressed[i]
            const after = i + 1 < root.pressed.length ? root.pressed[i + 1].before : end
            const placeOf = earlier => {
                const at = root.pressed.findIndex(other => other.press === earlier)
                return earlier < 0 ? "-" : at < 0 ? "?" : String(at + 1)
            }
            const words = [placeOf(press.partner) + (press.closes === press.partner ? "" : "/" + placeOf(press.closes))]
            for (const what of ["selected", "switched", "opened", "picked", "chose", "followed", "nav", "navGone",
                                "pin", "divider", "renameAsked"]) {
                const made = after[what] - press.before[what]
                if (made !== 0)
                    words.push(made === 1 ? what : what + ":" + made)
            }
            for (const what of ["graphArmed", "navArmed"]) {
                if (after[what])
                    words.push(what)
            }
            said.push((i + 1) + "[" + words.join(" ") + "]")
            qt.push((i + 1) + "[" + (after.qt - press.before.qt) + "]")
        }
        hand.say(name + "/presses", said.join(" "))
        hand.say(name + "/qtpresses", qt.join(" "))
        hand.say(name + "/shortcuts", String(root.shortcutRan))
    }
    /// `hush`: the hush's own timer has run out — what a second press dealt after it meets. `graphGuard` /
    /// `navGuard`: the double-click window a click opened has closed by its timer, as a while later. `graphRename`
    /// / `navRename`: no wait for a name stands — one a click armed has run out and asked (`renameAsked`).
    function waitFor(what) {
        const gesture = what === "navGuard" || what === "navRename" ? navGesture : graph.reclick
        const rename = what === "graphRename" || what === "navRename"
        const signal = what === "hush" ? "hushedChanged" : rename ? "armedChanged" : "guardedChanged"
        const over = what === "hush" ? () => !gesture.hushed : rename ? () => !gesture.armed : () => !gesture.guarded
        // The steps go on once the change is told, not inside its telling: a press there restarts the timer whose
        // stop is being told, under the binding still being written (a binding loop on `guarded`).
        root.whenSo(gesture, signal, over, () => Qt.callLater(root.nextStep))
    }
    function put(kind, name, made, opts) {
        const p = root.spot(name)
        const x = p.x + (opts.dx === undefined ? 0 : opts.dx)
        const y = p.y + (opts.dy === undefined ? 0 : opts.dy)
        const button = opts.button === undefined ? Qt.LeftButton : opts.button
        const mods = opts.mods === undefined ? 0 : opts.mods
        const held = opts.held === undefined ? 10 : opts.held
        if (kind === "move") {
            hand.systemMove(x, y, made, 0)
            return
        }
        if (kind === "click" || kind === "down") {
            if (opts.stamped)
                hand.pressWith(x, y, made, button, mods)
            else
                hand.systemPress(x, y, made, button, mods)
        }
        if (kind === "click" || kind === "up") {
            const at = kind === "click" ? made + held : made
            if (opts.stamped)
                hand.releaseWith(x, y, at, button, mods)
            else
                hand.systemRelease(x, y, at, button, mods)
        }
    }
    /// A finger at a whole pixel, as the hand puts one (`touch`): rounded here, so a slide carries it the pixels named.
    function touchAt(name, made, opts) {
        const p = root.spot(name)
        const x = Math.round(p.x) + (opts.dx === undefined ? 0 : opts.dx)
        const y = Math.round(p.y) + (opts.dy === undefined ? 0 : opts.dy)
        hand.touch(true, x, y, made)
        // Carried along before it lifts.
        const liftX = x + (opts.slide === undefined ? 0 : opts.slide)
        if (liftX !== x)
            hand.slide(liftX, y, made + 5)
        hand.touch(false, liftX, y, made + (opts.held === undefined ? 10 : opts.held))
    }
    /// Where the finger down went down: its way is counted from there, sideways, whatever a frame lays out anew.
    property point fingerAt: Qt.point(0, 0)
    function fingerDown(name, made) {
        const p = root.spot(name)
        root.fingerAt = Qt.point(Math.round(p.x), Math.round(p.y))
        hand.touch(true, root.fingerAt.x, root.fingerAt.y, made)
    }
    /// The finger down carried `dx` pixels sideways of where it went down, or lifted there.
    function fingerTo(lift, made, dx) {
        if (lift)
            hand.touch(false, root.fingerAt.x + dx, root.fingerAt.y, made)
        else
            hand.slide(root.fingerAt.x + dx, root.fingerAt.y, made)
    }
    /// The steps after the next frame: asked of the window (`update`) and drawn — the turns run until it is on the
    /// screen (`frameSwapped`). Qt Quick deals what it held of a finger's moves before it draws a frame
    /// (`flushFrameSynchronousEvents`).
    property var afterFrame: null
    function frameThen(next) {
        root.afterFrame = next
        root.update()
    }
    onFrameSwapped: {
        if (root.afterFrame === null)
            return
        const next = root.afterFrame
        root.afterFrame = null
        Qt.callLater(next)
    }
    /// A graph row clicked as a run clicks one: its handler called, nothing dealt.
    function runClick(name) {
        graph.forceLayout()
        graph.itemAtIndex(Number(/^row(\d)$/.exec(name)[1])).leftClick(Qt.NoModifier)
    }
    /// Escape through the window system's road, pressed and let go where the keyboard is: the window's own shortcut
    /// takes the press (`cancel`), as a notice's or a question's does in the app, and Qt Gui sends the window only the
    /// override it asks first (`QWindowSystemInterface::handleShortcutEvent`), not the press.
    function shortcutAt(made) {
        walker.forceActiveFocus()
        hand.systemKey(true, Qt.Key_Escape, made, 0, 27, false)
        hand.systemKey(false, Qt.Key_Escape, made + 10, 0, 27, false)
    }
    /// A letter's key where the keyboard is, which moves no history: pressed and let go (`tap`), pressed and held
    /// (`down`), or the held key repeating (`repeat`).
    function letterAt(made, how) {
        walker.forceActiveFocus()
        if (how !== "repeat")
            hand.key(true, Qt.Key_T, made, 0, 116, false)
        else
            hand.key(true, Qt.Key_T, made, 0, 116, true)
        if (how === "tap")
            hand.key(false, Qt.Key_T, made + 10, 0, 116, false)
    }
    function keyAt(made) {
        walker.forceActiveFocus()
        hand.key(true, Qt.Key_Down, made, 0, 0, false)
        hand.key(false, Qt.Key_Down, made + 10, 0, 0, false)
    }
    function sayCase() {
        const c = root.cases[root.at]
        hand.say(c.name, "selected[" + root.selected + "] switched[" + root.switched + "] opened[" + root.opened
                 + "] picked[" + root.picked + "] chose[" + root.chose + "] followed[" + root.followed
                 + "] pin[" + root.pinPresses + "] graphArmed[" + (graph.renameWaiting ? 1 : 0)
                 + "] nav[" + root.navClicks
                 + "] navGone[" + root.navGone + "] navArmed[" + (navGesture.armed ? 1 : 0)
                 + "] divider[" + root.dividerDoubles + "] renameAsked[" + root.renameAsks + "]")
        hand.say(c.name + "/qt", "double[" + (hand.doubles() - root.doublesBefore) + "] row[" + graph.currentIndex
                 + "] oid[" + root.pickedOid.slice(0, 2) + "]")
        // The double-clicks Qt Quick made of a finger's taps, which no window is sent.
        hand.say(c.name + "/tap", "tap[" + (hand.fingerDoubles() - root.tapsBefore) + "]")
        // Whether the open row's spots are on the lines they are named after.
        if (c.steps.some(step => step[1] === "goes" || step[1] === "nowhere"))
            hand.say(c.name + "/facts", "goes[" + root.goesFrom("goes") + "] nowhere[" + root.goesFrom("nowhere") + "]")
        root.sayPresses(c.name)
        Qt.callLater(root.nextCase)
    }
    function runAll() {
        root.ran = true
        // The open row reads its lines as it opens on a hand's rest, which no case makes: read once, laid out by the
        // frame after.
        navOpen.gatherFacts()
        root.frameThen(() => root.nextCase())
    }
    /// Whether a press at that spot of the open row's lines goes somewhere of its own.
    function goesFrom(name) {
        const p = root.spot(name)
        const lines = navOpen.factsItem
        return lines.goesAt(lines.mapFromItem(null, p.x, p.y)) !== null
    }

    onShownChanged: {
        if (root.shown && !root.ran)
            root.runAll()
    }

    PressHand {
        id: hand
    }
    /// The window's own Escape shortcut, as a notice or a question stands one (`shortcutAt`).
    Shortcut {
        id: cancel
        sequences: [StandardKey.Cancel]
        onActivated: root.shortcutRan += 1
    }

    // As `Main`: the window's watcher tells `Hand`.
    FocusRelease {
        window: root
        tellsHand: true
        onPressedAnywhere: Hand.acted()
    }
    /// Where the arrows take the history, as `RepoPage.activateRow` does: the landing tells `Hand`.
    Item {
        id: walker
        Keys.onPressed: event => {
            if (event.key === Qt.Key_Down)
                Hand.acted()
        }
    }

    /// The graph pane's columns, its dividers and its hand, as `GraphPane` hands them to the list: the lanes wider
    /// than their column, so the strip over them stands.
    readonly property QtObject columns: QtObject {
        id: columns
        property real labelW: 160
        property real graphColW: 80
        property real graphFullW: 160
        property real graphX: 0
        property real graphXMax: 80
        property real laneBarRoom: 0
        property bool graphColWFixed: true
        property real graphColWMin: 80
        property real graphColWMax: 80
        property real labelColWMin: 160
        property real labelColWMax: 160
        property real graphColWManual: 80
        property real labelWManual: 160
        function revealLane(lane) {}
        function panTo(x) {}
    }
    HandWatch {
        id: graphHand
    }
    readonly property QtObject worktree: QtObject {
        id: worktree
        property int wipAdded: 1
        property int wipModified: 0
        property int wipDeleted: 0
        property int wipRenamed: 0
        property int wipCopied: 0
        property int conflictCount: 0
    }

    Item {
        id: graphArea
        width: 600
        height: 300

        GraphList {
            id: graph
            anchors.fill: parent
            graphModel: graphModel
            worktree: worktree
            columns: columns
            dividers: dividers
            hand: graphHand
            onRowSelected: (oidHex, index, modifiers) => {
                root.selected += 1
                root.pickedOid = oidHex
            }
            onRowSwitchRequested: root.switched += 1
            onCarriedOpenRequested: root.opened += 1
            onRowRenameRequested: root.renameAsks += 1
        }
        GraphLanePan {
            columns: columns
            view: graph
        }
        // As `GraphPane` lays them: over the whole area, the stand-in under them.
        GraphColumnDividers {
            id: dividers
            anchors.fill: parent
            z: 2
            blank: false
            columns: columns
            onLabelDoubled: root.dividerDoubles += 1
            onGraphDoubled: root.dividerDoubles += 1
        }
        // HEAD's stand-in, standing over row `over` with its row out of sight, as it stands at the list's edge; it
        // goes once pressed, as its row comes on (`GraphPane.pinPressed`).
        Item {
            id: pinHolder
            property int over: 0
            width: graphArea.width
            height: graphArea.height
            visible: false
            y: {
                const row = graph.itemAtIndex(pinHolder.over)
                return row ? row.mapToItem(graphArea, 0, 0).y - pin.rowY : 0
            }
            Item {
                id: pinView
                width: graphArea.width
                height: graphArea.height
                property real originY: 0
                property real contentY: 50 * Theme.graphRowHeight
                property real topMargin: 0
                property int currentIndex: -1
                property bool findOn: false
                property var dividers: dividers
            }
            readonly property QtObject pinModel: QtObject {
                id: pinModel
                signal statsChanged()
                property int headRow: 40
                property string headRowOid: "a".repeat(40)
                property var headLabels: [root.chip("branch", "main", { "isHead": true })]
                property var goneChips: []
                property bool provisionalOn: false
                property int headColor: 0
                property bool headMatched: true
                property var headGeometry: []
                property int headLane: 0
                property int headAvatar: 0x7fff
                property string headAvatarUrl: ""
                property string headSubject: "the commit HEAD names"
            }
            HandWatch {
                id: pinHand
            }
            GraphHeadPin {
                id: pin
                graphModel: pinModel
                view: pinView
                labelWidth: columns.labelW
                graphColWidth: columns.graphColW
                graphFullWidth: columns.graphFullW
                graphXOffset: 0
                barRoom: 0
                hand: pinHand
                listKey: ""
                // As `GraphPane` wires it.
                onActivated: (row, modifiers) => {
                    graph.pressTaken()
                    root.pinPressed()
                }
            }
        }

        RefListPopup {
            id: card
            records: [root.chip("branch", "topic"), root.chip("tag", "v1")]
            chipRoom: 300
            rowClicks: rowClicks
            rowOid: root.graphRows[0].oid_hex
            onPicked: root.picked += 1
            onChose: root.chose += 1
            onStandInPressed: modifiers => root.pinPressed()
            // As `RowHoverHost` wires it.
            onFollowed: to => {
                graph.hushClicks()
                root.followed += 1
            }
        }
    }
    /// What `GraphPane.pinPressed` does to the rows: the rest of the gesture is not theirs, and the stand-in goes.
    function pinPressed() {
        root.pinPresses += 1
        graph.hushClicks()
        pinHolder.visible = false
    }
    /// How the graph's rows answer a click, for the card that stands on them (`GraphPane`).
    readonly property QtObject rowClicks: QtObject {
        id: rowClicks
        readonly property bool rowClickGuarded: graph.clickGuarded
        function noteRowClick(oidHex, chip) {
            return graph.noteClick(oidHex, chip)
        }
        function dropRowRename() {
            graph.dropRename()
        }
        function rowRenameArmed(chip) {
            return graph.renameArmed(chip)
        }
        function heldRowClick(oidHex, modifiers) {
            root.selected += 1
        }
    }

    // The left menu: three rows of one section, sharing the sidebar's gesture.
    readonly property ReclickGesture navGesture: ReclickGesture {
        id: navGesture
        onRenameAsked: root.renameAsks += 1
    }
    HandWatch {
        id: navHand
    }
    Column {
        x: 640
        y: 20
        width: 260
        NavItemDelegate {
            id: nav
            index: 0
            name: "main"
            full: "main"
            oid_hex: "b".repeat(40)
            change: ""
            bucket: ""
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: false
            has_pr: false
            depth: 0
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            graph_eye: ""
            wont_open: ""
            listWidth: 260
            height: Theme.rowHeight
            paneHand: navHand
            kindHint: "branch"
            rowKey: "branch|main"
            reclick: navGesture
            onRowClicked: root.navClicks += 1
            onActivateRequested: root.navGone += 1
        }
        NavItemDelegate {
            id: nav2
            index: 1
            name: "side"
            full: "side"
            oid_hex: "d".repeat(40)
            change: ""
            bucket: ""
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: false
            has_pr: false
            depth: 0
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            graph_eye: ""
            wont_open: ""
            listWidth: 260
            height: Theme.rowHeight
            paneHand: navHand
            kindHint: "branch"
            rowKey: "branch|side"
            reclick: navGesture
        }
        // The section's last row, bare ground under it.
        NavItemDelegate {
            id: navLast
            index: 2
            name: "last"
            full: "last"
            oid_hex: "9".repeat(40)
            change: ""
            bucket: ""
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: false
            has_pr: false
            depth: 0
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            graph_eye: ""
            wont_open: ""
            listWidth: 260
            height: Theme.rowHeight
            paneHand: navHand
            kindHint: "branch"
            rowKey: "branch|last"
            reclick: navGesture
            onRowClicked: root.navClicks += 1
            onActivateRequested: root.navGone += 1
        }
    }
    // A third row of that section, open (`openKey`), with its lines under it (`NavRowFacts`): the worktree holding the
    // branch, which goes nowhere, and the reading the branch is measured against, which goes to that reading's commit.
    // Its models answer what the lines and the row's click ask of them (`NavFacts.answers`,
    // `NavItemDelegate.renameNames`).
    NavItemDelegate {
        id: navOpen
        x: 640
        y: 430
        width: 260
        index: 2
        name: "open"
        full: "open"
        oid_hex: "f".repeat(40)
        change: ""
        bucket: ""
        orig_path: ""
        orig_name: ""
        is_head: false
        has_remote: false
        only_remote: false
        has_pr: false
        depth: 0
        folder: false
        eol_mark: false
        counts: ({ "ahead": 0, "behind": 0, "level": true })
        graph_eye: ""
        wont_open: ""
        listWidth: 260
        paneHand: navHand
        kindHint: "branch"
        rowKey: "branch|open"
        opensFacts: true
        openKey: "branch|open"
        reclick: navGesture
        sectionModel: QtObject {
            function readingOf(name) {
                return { "upstream": "origin/open", "gone": false, "upstreamHere": false,
                         "upstreamOid": "e".repeat(40) }
            }
            function branchThereWhy(kind, full) {
                return ""
            }
        }
        worktreesModel: QtObject {
            readonly property string homeBranch: ""
            function worktreeHolding(name) {
                return "C:/trees/open"
            }
            function headOfWorktree(path) {
                return ""
            }
        }
        onRowClicked: root.navClicks += 1
        onActivateRequested: root.navGone += 1
        // As `SidebarRowGestures.followLine`: the row becomes the target last clicked, its next click spaced from the
        // line's press.
        onFactsFollowed: (key, oidHex, press) => {
            root.followed += 1
            navGesture.land(key, press)
        }
    }
    // Parts a double-click takes down as it leads, as the app's are taken down: an open row of the left menu in a seat
    // that goes as the row's own tab is brought to the front (`RepoPageStack`'s `Loader`, `active: seat.current`, which
    // clears what it held of its context at once — `QQuickLoader::setActive`), and an open row whose lines go as a box
    // comes up on it (its `openKey` cleared, as `OpenRowSeat` drops it for an edit) — each told before it goes, so the
    // case says it led.
    Loader {
        id: tornNavSeat
        x: 640
        y: 100
        width: 260
        active: false
        sourceComponent: NavItemDelegate {
            index: 0
            name: "torn"
            full: "torn"
            oid_hex: "c".repeat(40)
            change: ""
            bucket: ""
            orig_path: ""
            orig_name: ""
            is_head: false
            has_remote: false
            only_remote: false
            has_pr: false
            depth: 0
            folder: false
            eol_mark: false
            counts: ({ "ahead": 0, "behind": 0, "level": true })
            graph_eye: ""
            wont_open: ""
            listWidth: 260
            paneHand: navHand
            kindHint: "branch"
            rowKey: "branch|torn"
            reclick: navGesture
            opensFacts: true
            openKey: "branch|torn"
            sectionModel: navOpen.sectionModel
            worktreesModel: navOpen.worktreesModel
            onRowClicked: root.navClicks += 1
            onActivateRequested: {
                root.navGone += 1
                tornNavSeat.active = false
            }
        }
    }
    NavItemDelegate {
        id: tornOpen
        x: 640
        y: 200
        width: 260
        index: 0
        name: "tornopen"
        full: "tornopen"
        oid_hex: "8".repeat(40)
        change: ""
        bucket: ""
        orig_path: ""
        orig_name: ""
        is_head: false
        has_remote: false
        only_remote: false
        has_pr: false
        depth: 0
        folder: false
        eol_mark: false
        counts: ({ "ahead": 0, "behind": 0, "level": true })
        graph_eye: ""
        wont_open: ""
        listWidth: 260
        paneHand: navHand
        kindHint: "branch"
        rowKey: "branch|tornopen"
        reclick: navGesture
        opensFacts: true
        sectionModel: navOpen.sectionModel
        worktreesModel: navOpen.worktreesModel
        onRowClicked: root.navClicks += 1
        onActivateRequested: {
            root.navGone += 1
            tornOpen.openKey = ""
        }
    }
    // Another worktree's row of a graph in a seat that goes as that worktree's tab is brought to the front.
    Loader {
        id: tornGraphSeat
        // The scene's own, handed in by name: inside the list, `worktree` and the rest are its own properties.
        readonly property var tree: worktree
        readonly property var lanes: columns
        readonly property var bounds: dividers
        y: 305
        width: 600
        height: 250
        active: false
        sourceComponent: Item {
            id: tornGraph
            readonly property GraphRows rows: GraphRows {
                model: root.graphRows
                walkedTotal: root.graphRows.length
            }
            readonly property alias list: tornList
            GraphList {
                id: tornList
                anchors.fill: parent
                graphModel: tornGraph.rows
                worktree: tornGraphSeat.tree
                columns: tornGraphSeat.lanes
                dividers: tornGraphSeat.bounds
                hand: tornHand
                onRowSelected: root.selected += 1
                onCarriedOpenRequested: {
                    root.opened += 1
                    tornGraphSeat.active = false
                }
            }
        }
    }
    HandWatch {
        id: tornHand
    }
    /// Another pane beside them, which takes its presses.
    MouseArea {
        id: pane
        x: 640
        y: 300
        width: 260
        height: 120
    }
}
