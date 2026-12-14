import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude
import platitude.ui
import platitude.ui.pixel
import platitude.ui.face
import platitude.ui.hover
import platitude.ui.nav

// The list the seat opens over the left menu's sections. The git commands' seat stays under it. One
// entry is picked at a time, and what it would bring back is told over the graph (`RecoverBand`). **A rest on an entry
// opens its row in place, as a left menu row opens** (`NavRowFacts`, `OpenRowSeat`): its name and what was done drawn
// whole where they stood, wrapping down, and under them a line for each part's take the row does not already say;
// the rows below move down, and one row is open at a time. It says nothing twice: the time stays the row's, and the
// moment in full is the band's. No card and no tip for a cut name: the open row is where the whole of it is. The
// list's band, filter, rows and rings are user decisions — ask before changing.
//
// **Every fold's heading stays on screen, as the left menu's sections do** (user decision — ask before changing): each
// fold is its heading over a list of its own entries scrolling inside its own share (`FoldSection`), not headings
// among the rows of one list, where a long fold pushed the headings under it off the pane.
//
// **An empty list is its folds' headings at `(0)`, with nothing under them** (user decision — ask before changing): an
// empty log and a filter that leaves nothing alike, each heading counting what the filter leaves, as the left menu's
// sections say an empty one by its count alone.
//
// **The first fold comes ahead of the rest, and a fold not read yet turns a ring where its count will stand** (user
// decision — ask before changing): the log is read its first fold first (`RepoPage.readDiscards`), every heading
// stands from that answer on — the first with its count and rows — and each fold past it says it is still being read
// by a ring of its own (`restUnread`, `NavHeader.reading`), answering a press before its rows come. The first fold's
// entries are picked and brought back while the rest is read.
//
// **The entry picked is always in the list** (user decision — ask before changing): what the graph is showing has a
// name on screen however its fold scrolls. As the current branch's stand-in does (`HeadPinRow`): its row scrolled off,
// a stand-in rides the edge of its fold's list the row went out of and steps aside once the row is back; a fold or a
// filter that leaves the row out gives the stand-in a seat of its own at the head of its fold's list, the rows moving
// down by it (`topMargin`). It is a row in every way (`FoldSection.standIn`): it draws, opens and answers a press as
// the row it stands for.
Rectangle {
    id: pane

    /// The RepoPage this list belongs to.
    required property var curPage

    readonly property var entries: pane.curPage !== null ? pane.curPage.recoverEntries : []
    readonly property int picked: pane.curPage !== null ? pane.curPage.recoverPick : -1
    /// The reflogs are being read: before the first answer, between it and the whole one (`restUnread`), and over the
    /// folds already up when the list reads again.
    readonly property bool reading: pane.curPage !== null && pane.curPage.recoverReading
    /// The log's words, its times included (`RecoverEntries`), and the moment the times are read against — the
    /// page's, which the band over the graph reads too.
    readonly property var words: pane.curPage !== null ? pane.curPage.recoverWords : null
    readonly property real now: pane.curPage !== null ? pane.curPage.recoverNow : 0
    /// The moment the list opened, which its folds are read against, and which folds are open — the tab's
    /// (`RepoPage.recoverSince`, `recoverFolds`).
    readonly property real since: pane.curPage !== null ? pane.curPage.recoverSince : 0
    readonly property var folds: pane.curPage !== null ? pane.curPage.recoverFolds : ({})
    /// The entry whose row is open, as its seat's key (`"entry:" + key`), "" for none. **Written by the seat alone**
    /// (`entryKeep`).
    property string openKey: ""
    /// The log has been read: its folds' headings stand from then on, an empty fold's too (`refilter`).
    readonly property bool answered: pane.curPage !== null && pane.curPage.recoverAnswered
    onAnsweredChanged: pane.refilter(true)
    onReadingChanged: pane.refilter(true)
    /// The first fold's entries are read and the rest is not yet (`RepoPage.recoverRestUnread`): the folds' headings
    /// stand, the first with its count, and each fold past it turns a ring where its count will stand
    /// (`NavHeader.reading`) — the log is read its newest part first, so that part need not wait for the rest.
    readonly property bool restUnread: pane.curPage !== null && pane.curPage.recoverRestUnread
    onRestUnreadChanged: pane.refilter(true)
    /// What is typed into the filter. Automation writes it into the field itself, as a typist would.
    property alias filterText: filterField.text
    /// Each fold's entries the filter leaves, as `{key, at}` — the entry across reads (`DiscardModel.keyAt`), and where
    /// it stands in the whole list, the number a pick goes by. A folded fold lists nothing; with words in the filter
    /// every fold lists what it leaves, as the left menu's sections open to it (`NavSections`). **Kept by key**
    /// (`keepRows`): a read moves only the rows that came or went, so a row that stays keeps its delegate — the hand on
    /// it, the row open — and the list puts it back under the hand (`rowKeep`). A fresh array would send the list back
    /// to the top with every row built again (`QQuickItemView::setModel`).
    readonly property ListModel dayRows: ListModel {}
    readonly property ListModel days3Rows: ListModel {}
    readonly property ListModel weekRows: ListModel {}
    readonly property ListModel olderRows: ListModel {}
    function rowsOf(fold) {
        return fold === "day" ? pane.dayRows : fold === "days3" ? pane.days3Rows
             : fold === "week" ? pane.weekRows : pane.olderRows
    }
    /// The folds' headings stand: once the log is read — every fold, one with nothing in it at `(0)`, unavailable, as
    /// an empty section of the left menu (`NavHeader`) — from its first part's answer on (`restUnread`), and on
    /// through a read again of the same page's log, the ring beside the heading saying it (`rereadRing`). Before the
    /// first answer the list holds its ring, and after a failed read git's words, where they would stand.
    property bool headed: false
    /// The page whose answer the headings stand on.
    property var headedFor: null
    /// How many entries the filter leaves in each fold, folded away or not: what its heading counts.
    property var foldCounts: ({})
    /// Weighs the entries against the filter, and moves the rows that changed. `read`: a read of the log, or the time
    /// moving under a filter that reads it — no reader's doing (デザイン規約 §hover のツールチップ「外乱では閉じない」);
    /// else the reader typed, and the rows moving under the hand are theirs (`HandWatch.rowsMoved`: the open row
    /// closes, and the row that came under a still hand opens only once the hand has moved).
    function refilter(read) {
        weighLater.restart()
        const line = filterField.text
        // Nothing typed leaves every entry in without asking the rule entry by entry.
        const asked = line.trim() !== ""
        const byFold = ({})
        for (let i = 0; i < pane.entries.length; i++) {
            if (asked && !GitFacts.shownMatches(pane.wordsOf(pane.entries[i]), line))
                continue
            const fold = pane.words.bucketOf(pane.entries[i].at, pane.since)
            if (byFold[fold] === undefined)
                byFold[fold] = []
            byFold[fold].push({ "key": pane.entries[i].key, "at": i })
        }
        const headed = pane.words !== null
                       && (pane.answered || pane.restUnread || pane.entries.length > 0
                           || pane.reading && pane.headed && pane.headedFor === pane.curPage)
        const folds = pane.words !== null ? pane.words.buckets : []
        const keptBy = ({})
        const counts = ({})
        for (const fold of folds) {
            const entries = byFold[fold] !== undefined ? byFold[fold] : []
            counts[fold] = entries.length
            keptBy[fold] = headed && (asked || pane.folds[fold] === true) ? entries : []
        }
        pane.headed = headed
        pane.headedFor = headed ? pane.curPage : null
        if (folds.some(fold => counts[fold] !== pane.foldCounts[fold]))
            pane.foldCounts = counts
        const same = folds.every(fold => {
            const rows = pane.rowsOf(fold)
            const kept = keptBy[fold]
            return kept.length === rows.count
                   && kept.every((shown, i) => shown.key === rows.get(i).key && shown.at === rows.get(i).at)
        })
        if (same)
            return
        if (read === true)
            rowKeep.arriving()
        for (const fold of folds)
            pane.keepRows(keptBy[fold], pane.rowsOf(fold))
        // An entry the read took away closes its open row with it, the hand inside or not: what it said is gone. Asked
        // of the rows as now kept — the list lays out the row's going at its next polish — but for a stand-in, which
        // hangs off no row and stands for as long as its entry does.
        const keptAll = folds.reduce((all, fold) => all.concat(keptBy[fold]), [])
        entryKeep.forget(target => target.row !== undefined && target.row !== null && target.row.standsIn === true
                                   ? !pane.entries.some(entry => "entry:" + entry.key === target.key)
                                   : !keptAll.some(shown => "entry:" + shown.key === target.key), "gone")
        if (read === true)
            rowKeep.arrived()
        else
            paneHand.rowsMoved()
    }
    /// The entry a row stands for: the one at its number, found again by its key where a read has moved the entries
    /// and not yet the row's number (the rows are told after the entries), and nothing for one that went.
    function entryOf(key, at) {
        const here = pane.entries[at]
        if (here !== undefined && here.key === key)
            return here
        const found = pane.entries.find(entry => entry.key === key)
        return found !== undefined ? found : pane.noEntry
    }
    /// What a row draws while it stands for no entry.
    readonly property var noEntry: ({ "key": "", "mark": "", "tint": "transparent", "badged": false, "paired": false,
                                      "title": "", "titleMarks": [], "listTitle": "", "listMarks": [], "listLead": 0,
                                      "at": 0,
                                      "worktree": "", "worktreeMark": "tree", "parts": [], "byPart": false })
    /// Turns `rows` into `kept` by key: the rows no longer kept go, a kept one out of place moves up to its place, a
    /// new one comes in at its place, and one that stayed takes its new number.
    function keepRows(kept, rows) {
        const wanted = ({})
        for (let i = 0; i < kept.length; i++)
            wanted[kept[i].key] = true
        for (let i = rows.count - 1; i >= 0; i--) {
            if (wanted[rows.get(i).key] !== true)
                rows.remove(i)
        }
        for (let i = 0; i < kept.length; i++) {
            const want = kept[i]
            if (i < rows.count && rows.get(i).key === want.key) {
                if (rows.get(i).at !== want.at)
                    rows.setProperty(i, "at", want.at)
                continue
            }
            let from = -1
            for (let j = i + 1; j < rows.count; j++) {
                if (rows.get(j).key === want.key) {
                    from = j
                    break
                }
            }
            if (from >= 0) {
                rows.move(from, i, 1)
                rows.setProperty(i, "at", want.at)
            } else {
                rows.insert(i, want)
            }
        }
        if (rows.count > kept.length)
            rows.remove(kept.length, rows.count - kept.length)
    }
    /// The entry picked, as one answer: `{key, at, fold, row}` — its key ("" for none), its number in the whole list,
    /// the fold it stands in, and its row's place in that fold's rows (-1 for no row: folded away or filtered out).
    /// **Weighed a turn after the pick or the entries move, and only here**: the page moves the two one at a time
    /// through a read, and a number read against entries it does not belong to names another entry. Nothing the
    /// stand-in hangs on sees that in between: it would open and shut the seat, and hand the stand-in another key under
    /// the hand.
    property var pinned: ({ "key": "", "at": -1, "fold": "", "row": -1 })
    function weighPinned() {
        const entry = pane.entries[pane.picked]
        const key = entry !== undefined ? entry.key : ""
        const fold = key !== "" && pane.words !== null ? pane.words.bucketOf(entry.at, pane.since) : ""
        const rows = fold !== "" ? pane.rowsOf(fold) : null
        let row = -1
        for (let i = 0; rows !== null && i < rows.count && row < 0; i++) {
            if (rows.get(i).key === key)
                row = i
        }
        pane.pinned = { "key": key, "at": key !== "" ? pane.picked : -1, "fold": fold, "row": row }
    }
    onPickedChanged: weighLater.restart()
    readonly property TurnLater weighLater: TurnLater {
        id: weighLater
        onTriggered: pane.weighPinned()
    }
    /// The folds' sections, top to bottom, and the one a fold's name answers to.
    readonly property var sections: [dayFold, days3Fold, weekFold, olderFold]
    function sectionOf(fold) {
        return pane.sections.find(section => section.fold === fold) || null
    }
    /// How strongly a fold's list asks for the height it has rows for, against the ground under the last fold — as the
    /// left menu's sections (`NavSections.sectionPull`): short of height, the folds that cannot show all their rows
    /// split it evenly, and one with fewer rows stays whole; the ground gets nothing while any of them asks.
    readonly property int sectionPull: 10000
    readonly property int groundPull: 1
    /// The hand over the list (`HandWatch`), as the left panel keeps one: the rows read their light and their ask
    /// off it by geometry — a row the list's scrolling or a read brought under a still hand lights as the row under
    /// it, and opens only once the hand has moved.
    HandWatch {
        id: paneHand
    }
    /// The row under the hand, kept where it was through a read of the log (`RowKeep`): an entry written in above it,
    /// the fold above growing — as far as its list can scroll. The folds are laid out first: a fold's height is its
    /// rows', and the column places them at the next polish — after the read is weighed, a move told as the reader's.
    readonly property RowKeep rowKeep: RowKeep {
        id: rowKeep
        hand: paneHand
        views: [dayFold.list, days3Fold.list, weekFold.list, olderFold.list]
        layout: foldColumn
    }
    /// The keyboard comes here as the entry on the graph goes down (`RepoPage.escapePressed`), from wherever it was —
    /// to the folds. A caret in the filter is here already and stays where the reader is typing; off screen (folded,
    /// `SidebarPane`) nothing moves.
    function takeKeyboard() {
        if (pane.visible && !filterField.activeFocus)
            foldKeys.forceActiveFocus()
    }
    /// Automation only: the picked entry's fold's section (null with nothing picked); whether a filter or a fold left
    /// its row out, its stand-in seated at the head of its fold, and where the stand-in stands — `seat`, `top`,
    /// `bottom`, or `none` while the row itself is on screen (`recover-open`'s `pin=`); that fold's list — else the
    /// first fold's —, the hand and the stand-in, for a run that moves the first two or reads the third
    /// (`tst_recoverpane`, `recover-reread`), whether the folds hold the keyboard, and the filter's field, for a caret
    /// put in it.
    readonly property var pinSection: pane.pinned.fold !== "" ? pane.sectionOf(pane.pinned.fold) : null
    readonly property bool pinSeated: pane.pinSection !== null && pane.pinSection.seated
    readonly property string pinPlace: pane.pinSection !== null ? pane.pinSection.pinPlace : "none"
    readonly property var entryList: pane.pinSection !== null ? pane.pinSection.list : dayFold.list
    readonly property alias hand: paneHand
    readonly property var pickStandIn: pane.pinSection !== null ? pane.pinSection.standIn : dayFold.standIn
    readonly property bool keysHeld: foldKeys.activeFocus
    readonly property alias filterBox: filterField
    onEntriesChanged: pane.refilter(true)
    onNowChanged: pane.refilter(true)
    onSinceChanged: pane.refilter(true)
    // The reader opened or folded a fold: the rows under the hand moved by their doing.
    onFoldsChanged: pane.refilter(false)
    Component.onCompleted: pane.refilter(false)
    /// Automation: an entry's row is open, and which entry's (-1 for none) — where that entry stands now, a read having
    /// moved it.
    readonly property bool rowOpen: pane.openKey !== ""
    readonly property int openAt: pane.openKey !== ""
                                  ? pane.entries.findIndex(entry => "entry:" + entry.key === pane.openKey) : -1

    /// The words an entry shows, which the filter reads: what it did in the row's words and the band's, where, what it
    /// took, and when — as the row writes its time and as the band does.
    function wordsOf(entry) {
        const words = [entry.listTitle, entry.title, entry.worktree]
        for (let i = 0; i < entry.parts.length; i++)
            words.push(entry.parts[i].text)
        words.push(pane.words.ago(entry.at, pane.now), pane.words.whenWords(entry.at, pane.now))
        return words
    }

    /// The hand is on `row`, or left it (`EntryRow`): the row opens on a rest and closes as the hand leaves it — its
    /// open lines are inside it — the seat's doing (`entryKeep`). Rows are recycled (`AppListView.reuseItems`), so
    /// the target is the entry — by its key, which a read leaves alone where it moves the entry's number — and the row
    /// is asked again at the rest whether it still shows it.
    function pointEntry(row, inside) {
        if (!inside) {
            entryKeep.unpoint("entry:" + row.key)
            // …and whatever the row asked for, which it may stand for no more: the stand-in with its entry gone.
            entryKeep.unpoint(entryKeep.keyOf(target => target.row === row))
            return
        }
        entryKeep.point(pane.entryTarget(row))
    }
    /// A press on `row` going for its words: it opens now, no rest waited for, as a left menu row does
    /// (`NavItemDelegate.lineDragged`, `HoverSeat.press`).
    function pressEntry(row) {
        entryKeep.press(pane.entryTarget(row))
    }
    function entryTarget(row) {
        const key = "entry:" + row.key
        return { "key": key, "row": row, "alive": () => row.visible && !row.pooled && "entry:" + row.key === key }
    }
    /// Automation: a hand that has rested on the `index`th entry the folds show, top to bottom — hover cannot be
    /// injected (verify-ui スキル), and the rest is taken as done, so the row opens at once.
    function restOnShown(index) {
        let left = index
        for (const section of pane.sections) {
            if (left >= section.rows.count) {
                left -= section.rows.count
                continue
            }
            const row = section.list.itemAtIndex(left)
            if (row !== null)
                entryKeep.point(pane.entryTarget(row), true)
            return row !== null
        }
        return false
    }

    color: Theme.bgSurface

    // Laid over the left menu's own surface, its sections hidden while the log stands (`SidebarPane`): no press, hover
    // or wheel the list leaves — the band's gaps, round the `✕`, the ground below the rows — falls through to it. A
    // bare Rectangle takes none of them, so this area lies first, under everything else here
    // (rules-refs/app-ui.md「他の面の上に重ねた面は入力を素通しする」; net: `tst_recoverpane.qml`).
    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        onWheel: wheel => wheel.accepted = true
    }

    // ---- the band: the seat itself at the head, as the log's band carries `>_` (CommandsPane) ----
    // The filter band's height, which it stands over. **The whole band is the way out**: a press anywhere on it closes
    // the list, and the hand anywhere on it lights the `✕` it ends in.
    Rectangle {
        id: band
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: Theme.headerHeight
        color: Theme.bgElevated
        RowLayout {
            anchors.fill: parent
            spacing: Theme.spaceXs
            RecoverToggle {
                id: bandToggle
                Layout.fillHeight: true
                captioned: true
                ruled: false
                wordStep: Theme.fontLg
                curPage: pane.curPage
            }
            // Read again over the folds already up: the ring beside the heading (`WipBucketHeader`), a sign after
            // its words — as tall as their capitals, turning about their own `+`'s middle (デザイン規約 §アイコンの席
            // の修飾). Centred in the band as the toggle is, then moved onto that middle. Not while the folds past the
            // first are unread: each of those says so itself, where its count will stand.
            SpinnerIcon {
                id: rereadRing
                wordSize: bandToggle.captionSize
                transform: Translate {
                    y: WordFace.signTop(bandToggle.captionBase, bandToggle.captionSize, bandToggle.height)
                }
                // A word's step after the caption: the toggle ends a step past it already, so the row's own step is
                // taken back.
                Layout.leftMargin: -Theme.spaceXs
                Layout.preferredWidth: rereadRing.width
                Layout.preferredHeight: rereadRing.height
                spinning: pane.reading && pane.headed && !pane.restUnread
            }
            Item { Layout.fillWidth: true }
            // The fold block's seat at the band's end (`SidebarFilterRow`).
            CloseToolButton {
                id: closeMark
                Layout.fillHeight: true
                seat: Theme.headerHeight
                pointedAt: bandHand.containsMouse
                Accessible.name: qsTr("Close the discards")
                onClicked: pane.curPage.toggleRecover()
            }
        }
        // Over the seat's caption, under the `✕`, which keeps its own press.
        MouseArea {
            id: bandHand
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            anchors.right: parent.right
            anchors.rightMargin: closeMark.width
            hoverEnabled: true
            onClicked: pane.curPage.toggleRecover()
        }
    }
    Rectangle {
        id: bandRule
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: band.bottom
        height: Theme.borderWidth
        color: Theme.borderSubtle
    }

    // ---- the filter, a row of its own under the band: the left menu's own field (`SidebarFilterRow`) ----
    // Not inside the band: a field there is too narrow to use.
    Item {
        id: filterRow
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: bandRule.bottom
        height: Theme.headerHeight
        TextField {
            id: filterField
            anchors.fill: parent
            onTextChanged: pane.refilter()
            // As the left menu's field: at `fontLg`, its capitals on the row's middle (`SidebarFilterRow.capsLift`).
            transform: Translate {
                y: -WordFace.capitalDropOf(filterField.baselineOffset, filterField.font.pixelSize, filterField.height)
            }
            font.pixelSize: Theme.fontLg
            // At the band's caption's x, as the left menu's field sits at its section headers'.
            leftPadding: Theme.spaceXs
            rightPadding: Theme.spaceXs
            topPadding: 0
            bottomPadding: 0
            placeholderText: qsTr("Filter")
            background: null
            // The product's right-click menu, not the style's, and the menu key's (`FieldMenuSeat`).
            ContextMenu.menu: null
            ContextMenu.onRequested: filterMenu.offer()
            Keys.onMenuPressed: event => event.accepted = filterMenu.offer()
            FieldMenuSeat {
                id: filterMenu
                editor: filterField
            }
        }
        BandRule {
            color: filterField.activeFocus || filterMenu.holding ? Theme.borderFocus : Theme.borderSubtle
        }
    }

    // The folds, as the left menu's sections (`NavSections`): each its heading's band over a list of its own entries
    // scrolling inside its own share, so every heading stays on screen however long a fold above it runs. A focus
    // scope over them takes the keyboard from the graph (`takeKeyboard`): nothing here walks the rows, so the arrows
    // go nowhere, and Escape goes on up to the page.
    FocusScope {
        id: foldKeys
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: filterRow.bottom
        anchors.bottom: parent.bottom
        // Its foot is laid out from the window's foot, and a fold's stand-in stands on it (`WindowPixels.reach`).
        anchors.bottomMargin: WindowPixels.reach(foldKeys)
        // Gives the keyboard up on leaving the screen, as a list that takes it does (`AppListView.letsGoOffScreen`):
        // Qt keeps active focus on an item it made invisible, and keys keep arriving.
        onVisibleChanged: {
            if (!foldKeys.visible)
                foldKeys.focus = false
        }
        ColumnLayout {
            id: foldColumn
            anchors.fill: parent
            spacing: 0
            FoldSection {
                id: dayFold
                fold: "day"
                rows: pane.dayRows
                host: pane
            }
            FoldSection {
                id: days3Fold
                fold: "days3"
                rows: pane.days3Rows
                host: pane
            }
            FoldSection {
                id: weekFold
                fold: "week"
                rows: pane.weekRows
                host: pane
            }
            FoldSection {
                id: olderFold
                fold: "older"
                rows: pane.olderRows
                host: pane
            }
            // Takes the height the folds have no rows for (`groundPull`): height nobody takes turns into gaps between
            // them (`NavSections`' ground).
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.verticalStretchFactor: pane.groundPull
            }
        }
    }
    // The first read, before any answer: the ring alone in the middle of the empty list's room under the filter, at
    // the surface's busy ring (`Theme.busyRing`). The window's height moves that middle: landed on a whole device
    // pixel (`WindowPixels.land`), as the graph's first-load ring is (`GraphEmptyState`).
    SpinnerIcon {
        id: firstRead
        readonly property Translate pixelMove: Translate {
            id: firstReadMove
            y: WindowPixels.land(firstRead)
        }
        anchors.centerIn: foldKeys
        transform: firstReadMove
        span: Theme.busyRing
        spinning: pane.reading && !pane.headed
    }
    // A read that failed, in git's words: the list holds nothing — no rows of an earlier read left to pick.
    Column {
        visible: pane.curPage !== null && pane.curPage.recoverFailed
        x: Theme.spaceXs
        y: filterRow.y + filterRow.height + Theme.spaceXs
        width: pane.width - 2 * Theme.spaceXs
        spacing: Theme.spaceXs
        Label {
            width: parent.width
            text: qsTr("What was thrown away could not be read")
            font.pixelSize: Theme.fontMd
            color: Theme.danger
            wrapMode: Text.Wrap
        }
        PlainTextLabel {
            width: parent.width
            text: pane.curPage !== null ? pane.curPage.recoverError : ""
            font.pixelSize: Theme.fontSm
            color: Theme.textSecondary
            wrapMode: Text.Wrap
        }
    }

    /// The open row's seat, as the left menu's (`OpenRowSeat`): the rest before a row opens, and no beat after the hand
    /// leaves it — its lines are inside it. A row the rows moved under a still hand is refused until the hand moves
    /// (`HandWatch.stillHeld`): an open row is taller, and opening whatever lands under a still pointer would have rows
    /// trading places.
    readonly property HoverSeat entryKeep: HoverSeat {
        id: entryKeep
        hand: paneHand
        graceMs: 0
        // A drag from the open row's words sweeps into its lines.
        dragExempt: true
        // Behind a menu of the page's the open row closes the moment it stands, and nothing opens while it does
        // (デザイン規約 §メニュー「メニューが立っている間、その裏の hover は引っ込む」).
        blockedBy: pane.curPage !== null && pane.curPage.menuStanding ? "menu" : ""
        onOpenAsked: target => pane.openKey = target.key
        onCloseAsked: (target, why) => {
            if (pane.openKey === target.key)
                pane.openKey = ""
        }
    }
    // A read moved the rows under the still hand further than the list could take back (`HandWatch.rowsMoved(true)`):
    // the open row stays open where the read put it, the hand on it or not, until the hand moves (デザイン規約 §hover
    // のツールチップ「外乱では閉じない」, as `OpenRowSeat.rereadWatch`). Any other move is the rows' to weigh as they read
    // the hand again (`EntryRow.syncHand`): the open row still under it — its own growing moved its fold — stays; one
    // slid out from under it — the reader's scroll — closes as the hand leaves it.
    Connections {
        target: paneHand
        function onRowsShifted() {
            if (paneHand.disturbed && paneHand.stillHeld && entryKeep.shown)
                entryKeep.hold("reread", true)
        }
        function onStillHeldChanged() {
            if (!paneHand.stillHeld)
                entryKeep.hold("reread", false)
        }
    }

    // One fold, as a section of the left menu (`NavSections`, `NavList`): its heading — the left menu's band, with no
    // mark of a kind (`NavHeader`) — over a list of its entries, which asks for the height its rows take and scrolls
    // inside the share it gets. The picked entry's stand-in stands in its own fold's list. An inline component has its
    // own ids, so the list's state comes in as `host`.
    component FoldSection: ColumnLayout {
        id: section
        required property string fold
        required property ListModel rows
        property var host: null
        readonly property alias list: foldList
        readonly property alias standIn: foldPin
        /// The fold lists its entries: opened, or a filter typed — the left menu's sections open to one.
        readonly property bool open: section.host.filterText.trim() !== "" || section.host.folds[section.fold] === true
        /// The picked entry is this fold's (`RecoverPane.pinned`)…
        readonly property bool picks: section.host.pinned.key !== "" && section.host.pinned.fold === section.fold
        /// …and its row is left out, folded away or filtered: its stand-in takes a row's seat at the head of this
        /// fold's list, which stands for it under a folded heading too.
        readonly property bool seated: section.picks && section.host.pinned.row < 0
        /// Which side of the list's frame the picked row is off — `above`, `below`, or `on` while all of it is on
        /// screen. Asked of the whole row: cut by an edge, the row is off it. The rows lay themselves out on one to
        /// three lines (`EntryRow.lines`), so it is read off the row the view built; a row it has not built is off
        /// screen, on the side of the rows on screen its number says. Asked again as the view scrolls, resizes or lays
        /// rows out anew (`contentHeight`).
        readonly property string pinRowSide: {
            const row = section.picks ? section.host.pinned.row : -1
            const top = foldList.contentY
            const bottom = foldList.contentY + foldList.height
            if (row < 0 || foldList.contentHeight < 0 || foldList.count <= row)
                return "on"
            const built = foldList.itemAtIndex(row)
            if (built !== null)
                return built.y < top ? "above" : built.y + built.height > bottom ? "below" : "on"
            const middle = foldList.indexAt(foldList.width / 2, top + foldList.height / 2)
            return middle >= 0 && row < middle ? "above" : "below"
        }
        /// Where the stand-in stands — `seat`, `top`, `bottom`, or `none` while the row itself is on screen or the
        /// picked entry is another fold's.
        readonly property string pinPlace: !section.picks ? "none" : section.seated ? "seat"
                                         : section.pinRowSide === "above" ? "top"
                                         : section.pinRowSide === "below" ? "bottom" : "none"
        /// The seat is open over the list at its head: the rows go down by it, the first of them whole under it.
        /// Further down the list the stand-in rides the edge, as it does scrolled. Flickable moves the view only for a
        /// margin that leaves it out of bounds (`QQuickFlickablePrivate::fixup`), which opening never does on a list
        /// that overflows.
        function seatRows() {
            foldList.forceLayout()
            if (foldList.topMargin > 0 && foldList.contentY <= foldList.originY)
                foldList.contentY = foldList.originY - foldList.topMargin
        }

        visible: section.host.headed
        spacing: 0
        Layout.fillWidth: true
        // Folded, it stands at its heading all the same: what it asks for is capped there (`maximumHeight`), and a
        // stretch factor stands only on an item that fills.
        Layout.fillHeight: true
        Layout.verticalStretchFactor: section.host.sectionPull
        // The band, and what the list asks for (`NavList`'s `Layout.maximumHeight`): its rows, the seat, and a hairline
        // of ground that closes the fold.
        Layout.maximumHeight: head.implicitHeight
                              + (foldList.visible ? foldList.contentHeight + foldList.topMargin + Theme.borderWidth : 0)
        // The folds over it opened, closed or grew: the rows under the hand moved.
        onYChanged: if (!section.host.rowKeep.busy) section.host.hand.rowsMoved()

        NavHeader {
            id: head
            Layout.fillWidth: true
            caption: section.host.words !== null ? section.host.words.bucketCaption(section.fold) : ""
            iconKind: ""
            count: section.host.foldCounts[section.fold] !== undefined ? section.host.foldCounts[section.fold] : 0
            // The first fold is read by then; the ones past it are what the log is still reading.
            reading: section.host.restUnread && section.host.words !== null
                     && section.fold !== section.host.words.buckets[0]
            expanded: section.open
            onToggled: section.host.curPage.toggleRecoverFold(section.fold)
        }
        AppListView {
            id: foldList
            visible: (section.open && section.rows.count > 0) || section.seated
            Layout.fillWidth: true
            Layout.fillHeight: true
            model: section.rows
            // Nothing here walks the rows, so the arrows go nowhere, as after a press on a left menu row (`NavList`):
            // Qt's own key navigation would move `currentIndex` and the view and tell nobody.
            keyNavigationEnabled: false
            // The list shut, the left menu folded.
            letsGoOffScreen: true
            // The left menu's docked bar: the list stands in the menu's seat, and its rows' `ago` column is
            // right-aligned ink on that edge (規約 §QML 実装ルール's choice of bar).
            verticalBar: PaneScrollBar {}
            // The rows moved under the hand: the reader's wheel and bar (`HandWatch.rowsMoved`). The list put back
            // after a read tells the hand itself (`rowKeep`).
            rowsHand: section.host.hand
            shield: foldPin
            topMargin: section.seated ? foldPin.height : 0
            onContentYChanged: if (!section.host.rowKeep.busy) section.host.hand.rowsMoved()
            onTopMarginChanged: section.seatRows()
            delegate: EntryRow {
                pickedIndex: section.host.picked
                page: section.host.curPage
                host: section.host
                now: section.host.now
                paneHand: section.host.hand
            }

            // The picked entry's stand-in. On the list's frame, not in its content, where a declared child would
            // scroll with the rows (`parent`); over the rows, under the bar (`AutoScrollBar`).
            EntryRow {
                id: foldPin
                parent: foldList
                standsIn: true
                // No number in the rows: it is the same entry, wherever its row stands.
                index: -1
                key: section.picks ? section.host.pinned.key : ""
                at: section.picks ? section.host.pinned.at : -1
                pickedIndex: section.host.pinned.at
                page: section.host.curPage
                host: section.host
                now: section.host.now
                paneHand: section.host.hand
                visible: section.pinPlace !== "none"
                width: foldList.width
                y: section.pinPlace === "bottom" ? foldList.height - foldPin.height : 0
                // Takes the place of the row's own handler: a row handed another entry is another row under the hand,
                // where this is the one stand-in, the hand still on it.
                onKeyChanged: foldPin.syncHand()
                // Coming onto the hand or going from under it, what stands under the hand changed with or without the
                // rows moving: what came there lights, and opens nothing until the hand moves, as a row brought under
                // it (`HandWatch.rowsMoved`). Elsewhere it is nothing to the hand, and the row the hand is on keeps
                // what it has out. Going, `handOn` says where the hand last was: its place may have moved already.
                onVisibleChanged: {
                    if (foldPin.visible ? section.host.hand.over(foldPin) : foldPin.handOn)
                        section.host.hand.rowsMoved()
                }
                // On the side the rows pass under (`HeadPinRow`).
                Rectangle {
                    width: parent.width
                    y: section.pinPlace === "bottom" ? 0 : parent.height - height
                    height: Theme.borderWidth
                    color: Theme.borderSubtle
                }
            }
        }
    }
    // One operation, in a left menu row's columns (`NavColumns`, under the heading's caption as every list's rows): its
    // mark in the seat, the name and what was done to it where the names begin, when at the right edge. An inline
    // component has its own ids, so the list's state comes in as properties.
    component EntryRow: Rectangle {
        id: row
        /// The entry across reads, and where it stands in the whole list (`dayRows` …).
        required property string key
        required property int at
        /// Its place in its fold's rows, which a read's keeper brings it back by (`RowKeep.land`).
        required property int index
        /// The picked entry's stand-in (`FoldSection`), no row of a list.
        property bool standsIn: false
        property int pickedIndex: -1
        property var page: null
        /// The list, whose entries, words for a time and open row seat the row uses.
        property var host: null
        property real now: 0

        /// The entry as the list words it.
        readonly property var entry: row.host !== null ? row.host.entryOf(row.key, row.at) : ({})
        readonly property bool isPicked: row.pickedIndex === row.at
        /// The name the words open on, alone on the first line, and what was done to it under it.
        readonly property int lead: row.entry.listLead !== undefined ? row.entry.listLead : 0
        readonly property string doing: row.lead > 0 ? row.entry.listTitle.substring(row.lead).replace(/^\s+/, "") : ""
        readonly property int doingFrom: row.entry.listTitle.length - row.doing.length
        /// What the time takes at a line's end: the step after a row's words before it, the row's edge after it.
        readonly property real timeRoom: NavColumns.trailGap + whenLabel.implicitWidth + NavColumns.edge
        /// The line the time ends: the first while it fits there beside the name or the words, leaving the second line
        /// whole to what was done; else the second while it fits beside what was done; else a third of its own, so
        /// what was done is cut by nothing but the row's edge.
        readonly property int timeLine: title.x + title.natural + row.timeRoom <= row.width ? 1
                                        : row.lead === 0 || doingLine.x + doingLine.natural + row.timeRoom <= row.width
                                          ? 2 : 3
        /// How many lines the row takes: a name has the first to itself, and words that open on none (`2 files
        /// discarded`) share theirs with the time while it fits.
        readonly property int lines: row.lead > 0 ? Math.max(2, row.timeLine) : row.timeLine
        /// The row is the open one (`RecoverPane.openKey`): its name and what was done whole in their own places, the
        /// lines below them moved down by what the wrapping adds (`nameOver`, `doingOver`), and its facts under it all.
        readonly property bool opened: row.host !== null && row.host.openKey === "entry:" + row.key
        readonly property real restHeight: row.lines === 1 ? Theme.rowHeight
                                           : 2 * Theme.spaceXs + Theme.fontMdLine + (row.lines - 1) * Theme.fontSmLine
        /// The open row's name and what was done, as they rest — the line the time took of its own left out: open,
        /// the time goes to the row's foot (`openEnd`).
        readonly property real openTop: row.lines === 1 ? Theme.rowHeight
                                        : 2 * Theme.spaceXs + Theme.fontMdLine + (row.lead > 0 ? Theme.fontSmLine : 0)
        /// The open row's last line — the facts' last, else what was done, else the name — where its words end and its
        /// baseline, in the row. The time stands at its end while it fits there beside them, as the resting row's
        /// does (`timeLine`), else on a line of its own under it (`timeBelow`).
        readonly property point openEnd: {
            if (!row.opened)
                return Qt.point(-1, 0)
            const facts = factsSeat.item
            if (facts !== null && facts.lastEnd.x >= 0)
                return Qt.point(factsSeat.x + facts.lastEnd.x, factsSeat.y + facts.lastEnd.y)
            const whole = row.lead > 0 ? doingWhole : nameWhole
            if (whole.item === null)
                return Qt.point(-1, 0)
            return Qt.point(whole.x + whole.item.lastLineEnd.x, whole.y + whole.item.lastLineEnd.y)
        }
        readonly property bool timeBelow: row.opened && row.openEnd.x >= 0 && row.openEnd.x + row.timeRoom > row.width
        readonly property real nameOver: nameWhole.item !== null
                                         ? Math.max(0, nameWhole.item.implicitHeight - nameWhole.item.lineHeight) : 0
        readonly property real doingOver: doingWhole.item !== null
                                          ? Math.max(0, doingWhole.item.implicitHeight - doingWhole.item.lineHeight) : 0

        width: ListView.view ? ListView.view.width : 0
        height: (row.opened ? row.openTop : row.restHeight) + row.nameOver + row.doingOver + factsSeat.height
                + (row.timeBelow ? Theme.fontSmLine : 0)
        // The open row's wash covers its lines too: they are part of the row, one band (`NavRowFacts`).
        color: row.isPicked ? Theme.bgSelected : row.handOn || row.opened ? Theme.bgHover : "transparent"

        // What the open lines hand the row (`NavRowFacts`): a press on them that took no words is the row's own, and
        // nothing here goes anywhere else or has a menu.
        function startPress(leads) {
            return false
        }
        function endPress() {}
        function followFact(to) {}
        function rowPressed(button, modifiers, aim) {
            if (button === Qt.LeftButton)
                row.page.pickRecover(row.at)
        }
        function rowDoubled(button) {}
        function owesClick(mouse) {
            return false
        }
        /// The open row's facts, a line each, behind their marks as the left menu's are — only what the row does not
        /// say already, as a left menu row opens (`NavFacts`): what each part took but the ones its words say
        /// (`RecoverEntries.inRowOf`), and the worktree it was taken from where that was another. The time is the
        /// row's own column; the moment in full is the band's (`RecoverBand`).
        readonly property var factLines: {
            if (!row.opened || row.host === null)
                return []
            const out = row.entry.parts.filter(part => !part.inRow)
                                       .map(part => ({ "mark": part.mark, "markTint": part.tint, "text": part.text,
                                                       "tone": Theme.textSecondary }))
            if (row.entry.worktree !== "")
                out.push({ "mark": row.entry.worktreeMark, "markTint": Theme.success,
                           "text": qsTr("In %1").arg(row.entry.worktree), "tone": Theme.textSecondary })
            return out
        }

        /// The pane's hand (`HandWatch`), which the row reads its light and its ask off by geometry each time the
        /// hand or the rows move: a row brought under a still hand is the row under it, and what it asks for waits on
        /// the seat for the hand (as the graph's rows, `GraphRowDelegate.syncHand`).
        property HandWatch paneHand: null
        property real pointerRowX: -1
        readonly property int handMoves: row.paneHand !== null ? row.paneHand.moves : 0
        onHandMovesChanged: row.syncHand()
        readonly property int handShifts: row.paneHand !== null ? row.paneHand.shifts : 0
        onHandShiftsChanged: row.syncHand()
        // The row's place in the list changed with the list where it was (a filter typed): told as a move
        // (`GraphRowDelegate.placeMoved`). A read's is the list's to weigh as it lands (`rowKeep`).
        onYChanged: row.placeMoved()
        function syncHand() {
            const hand = row.paneHand
            row.pointerRowX = hand === null || !hand.known || !row.visible || row.pooled ? -1 : row.handX(hand.at)
        }
        /// Where along the row a place in the window is, or -1 — off the row, off the list, or on what stands over the
        /// rows (`AppListView.shield`). The stand-in is no row of the list: no view to ask.
        function handX(at) {
            const view = row.ListView.view
            if (view) {
                const v = view.mapFromItem(null, at)
                if (v.x < 0 || v.y < 0 || v.x >= view.width || v.y >= view.height || view.shieldAt(at))
                    return -1
            }
            const p = row.mapFromItem(null, at)
            return p.x >= 0 && p.y >= 0 && p.x < row.width && p.y < row.height ? p.x : -1
        }
        function placeMoved() {
            const hand = row.paneHand
            if (hand === null || !row.visible || row.pooled || (row.host !== null && row.host.rowKeep.busy))
                return
            if (!hand.known) {
                hand.rowsMoved()
                return
            }
            if ((row.handX(hand.at) >= 0) !== (row.pointerRowX >= 0))
                hand.rowsMoved()
        }
        // The row opens on a rest, as a left menu row does (規約 §hover のツールチップ「補足は待ってから開く」), and closes
        // as the hand leaves it — its open lines are inside it (`pointEntry`).
        readonly property bool handOn: row.pointerRowX >= 0
        onHandOnChanged: {
            if (row.host !== null)
                row.host.pointEntry(row, row.handOn)
        }
        // A row pooled is off screen; one handed another entry is another row: what the hand found on it does not
        // carry over, and nothing lights or opens until the hand moves. Pooled, it stays `visible` where it last stood
        // (`GraphRowDelegate.pooled`).
        property bool pooled: false
        ListView.onPooled: {
            row.pooled = true
            row.pointerRowX = -1
            // The entry it stood for left the list or the screen; its words' tip goes with it, but for the box the hand
            // is reading (`Tips.dropIn`).
            Tips.dropIn(row)
        }
        ListView.onReused: row.pooled = false
        onKeyChanged: row.pointerRowX = -1
        // The press on the row's own lines — its open facts take theirs, over this (`NavRowFacts`). One that never
        // moves picks the entry; one that moves is going for the words, as a left menu row's (`linePressed`).
        // Presses only: the hand is the pane's (`syncHand`). Not a `TapHandler`: with one on the stand-in and one on
        // the row under it, both answer the one press (`tst_recoverpane`). The second click of a double-click is no
        // press of its own (`onDoubleClicked` connected is what says so to `QQuickMouseArea`): with the stand-in gone
        // on the first, it would pick the row that came under the hand.
        MouseArea {
            id: rowMouse
            anchors.fill: parent
            // Over the whole name and what was done, fields that would take the press themselves: the drag is
            // handed to them (`lineDragged`).
            z: 1
            preventStealing: true
            // Each handler is one line into the row's own function (verify-ui implement.md「注入はハンドラ本体そのもの
            // へ入れる」).
            onPressed: mouse => row.linePressed(Qt.point(mouse.x, mouse.y), null)
            onPositionChanged: mouse => row.lineDragged(Qt.point(mouse.x, mouse.y))
            onReleased: row.lineReleased()
            onCanceled: row.lineReleased()
            onClicked: row.lineClicked()
            onDoubleClicked: {}
        }
        /// Where the press on the row's own lines went down, in the row, whether it is still held, and the seat of the
        /// words it went down on (`seatAt`), whose field the drag sweeps.
        property point pressFrom: Qt.point(0, 0)
        property bool pressing: false
        property Item pressSeat: null
        /// The field the drag writes into, and what it came away with. Null until a press travels.
        property Item sweepField: null
        readonly property string tookWords: row.sweepField !== null ? row.sweepField.selected : ""
        /// A press on the row's own lines (規約 §hover のツールチップ「hover が出した字は選べて、コピーできる」, as
        /// `NavItemDelegate.linePressed`). It drops the last selection: one selection in the window, and a click that
        /// takes no words is read as a click and not as the sweep before it. `seat` is the words the press is on where
        /// its hand is theirs alone (`whenHand`); otherwise they are read off the row as it stands at the press.
        function linePressed(position, seat) {
            row.pressFrom = position
            row.pressing = true
            row.pressSeat = seat !== null ? seat : row.seatAt(position)
            row.sweepField = null
            for (const field of [nameWhole, doingWhole, whenWhole]) {
                if (field.item !== null)
                    field.item.deselect()
            }
            if (factsSeat.item !== null)
                factsSeat.item.dropSweep()
        }
        /// One that moves past a tremor opens a closed row now — the reader has chosen it, the rest is what the press
        /// skips — and carries on into its words, anchored where it went down.
        function lineDragged(position) {
            if (!row.pressing)
                return
            if (row.sweepField === null) {
                if (Math.abs(position.x - row.pressFrom.x) < Qt.styleHints.startDragDistance
                        && Math.abs(position.y - row.pressFrom.y) < Qt.styleHints.startDragDistance)
                    return
                if (!row.opened && row.host !== null)
                    row.host.pressEntry(row)
                // Refused (a menu is standing): there is no field to sweep, and the press stays a press.
                row.sweepField = row.pressSeat !== null ? row.pressSeat.item : null
                if (row.sweepField === null)
                    return
                row.sweepField.anchorFrom(row, row.pressFrom)
            }
            row.sweepField.extendFrom(row, position)
        }
        function lineReleased() {
            row.pressing = false
        }
        /// A drag that took words is no click: the reader was copying.
        function lineClicked() {
            if (row.tookWords === "")
                row.page.pickRecover(row.at)
        }
        /// The words a point of the row is on, as the row stands — its time, what was done, or its name — by the seat
        /// that holds them whole while the row is open. **Read at the press**: a closed row a drag opens wraps its name
        /// and takes its time to its foot, and the words under the press would be others by then. Open, the time has a
        /// hand of its own, and the nearer of the name and what was done takes the rest — up and down first, the name
        /// on a tie.
        function seatAt(position) {
            const doing = row.lead > 0 ? doingWhole : nameWhole
            if (!row.opened) {
                if (position.x >= whenLabel.x - Theme.spaceXs && position.y >= whenLabel.y - Theme.spaceXs
                        && position.y < whenLabel.y + whenLabel.height + Theme.spaceXs)
                    return whenWhole
                return doingLine.visible && position.y >= doingLine.y - Theme.spaceXs / 2 ? doing : nameWhole
            }
            const below = seat => Math.max(0, seat.y - position.y, position.y - (seat.y + seat.height))
            return doing !== nameWhole && below(doing) < below(nameWhole) ? doing : nameWhole
        }

        // The mark of what it took and where, in the seat a left menu row draws its own in (`NameCell`): the left
        // menu's tint for that kind (`RecoverEntries.tintOf`).
        RecoverMark {
            id: entryMark
            // The box centred on the seat as `NameCell` centres its own, a pair's as a lone mark's.
            x: NavColumns.rowAt(0) + (NavColumns.seat - entryMark.width) / 2
            // The head of the row's words, on their capitals' middle (デザイン規約 §アイコンの席 の文頭記号).
            y: WordFace.drawnCapitalTop(title.y + title.baselineOffset, entryMark.size, entryMark.height)
            size: title.pixelSize
            kind: row.entry.mark
            tint: row.entry.tint
            badged: row.entry.badged
            paired: row.entry.paired
        }
        // The name, after the seat every left menu row opens with (`NameCell.seatSize`), as code with no mark of its
        // own (`RecoverEntries`) — or the words, where they open on no name. The whole of it is the open row's and the
        // band's. Every row's words start in one column, a pair's too (`RecoverMark.pairWidth`).
        CodeLine {
            id: title
            // Still laid out under the whole name, which is measured against it (`timeLine`).
            opacity: row.opened ? 0 : 1
            x: NavColumns.rowAt(0) + NavColumns.seat + NavColumns.seatGap
            y: row.lines === 1 ? 0 : Theme.spaceXs
            width: (row.timeLine === 1 ? whenLabel.x - NavColumns.trailGap : row.width - NavColumns.edge) - title.x
            height: row.lines === 1 ? Theme.rowHeight : Theme.fontMdLine
            text: row.lead > 0 ? row.entry.listTitle.substring(0, row.lead) : row.entry.listTitle
            marks: row.lead > 0 ? row.entry.listMarks.filter(mark => mark[0] < row.lead) : row.entry.listMarks
            pixelSize: Theme.fontMd
            // A name alone on its line gives way in its middle, as a long name does anywhere and the left menu's do
            // (デザイン規約 §ref の種別, `CutName`); words, and the many names one rebase moved — shared out evenly, each
            // would keep only its `…` — at the end.
            cutAt: row.lead > 0 && title.marks.length === 1 ? "middle" : "end"
            // The whole of a cut line is the open row's, not a tip's.
            tips: false
        }
        // The second line: what was done to the name, cut at the row's edge where it does not fit even alone. Moved
        // down by what the open row's whole name adds.
        CodeLine {
            id: doingLine
            opacity: row.opened ? 0 : 1
            visible: row.lines > 1
            x: title.x
            y: Theme.spaceXs + Theme.fontMdLine + row.nameOver
            width: (row.timeLine === 2 ? whenLabel.x - NavColumns.trailGap : row.width - NavColumns.edge)
                   - doingLine.x
            height: Theme.fontSmLine
            text: row.doing
            marks: row.lead > 0 ? row.entry.listMarks.filter(mark => mark[0] >= row.doingFrom)
                                     .map(mark => [mark[0] - row.doingFrom, mark[1], mark[2], mark[3]]) : []
            pixelSize: Theme.fontSm
            color: Theme.textSecondary
            tips: false
        }
        // The open row's name and what was done, whole in their own places — the cut lines swapped for grabbable,
        // wrapping fields on the same baselines, as a left menu row's name opens (`NameCell.whole`). Built only while
        // the row is open.
        Loader {
            id: nameWhole
            active: row.opened
            x: title.x
            y: title.y + title.baselineOffset - (nameWhole.item !== null ? nameWhole.item.baselineOffset : 0)
            width: title.width
            height: nameWhole.item !== null ? nameWhole.item.implicitHeight : 0
            sourceComponent: CardText {
                text: title.text
                marks: title.marks
                pixelSize: Theme.fontMd
                color: Theme.textPrimary
            }
        }
        Loader {
            id: doingWhole
            active: row.opened && row.lead > 0
            x: doingLine.x
            y: doingLine.y + doingLine.baselineOffset - (doingWhole.item !== null ? doingWhole.item.baselineOffset : 0)
            width: doingLine.width
            height: doingWhole.item !== null ? doingWhole.item.implicitHeight : 0
            sourceComponent: CardText {
                text: doingLine.text
                marks: doingLine.marks
                pixelSize: Theme.fontSm
                color: Theme.textSecondary
            }
        }
        // The open row's facts, under its lines and inside it (`NavRowFacts`), in the row's own columns: wider than
        // them either side by the band's reach, which it gives back inside.
        Loader {
            id: factsSeat
            /// The row, by a name the lines' own `row` does not hide.
            readonly property Item owner: row
            active: row.opened
            visible: factsSeat.active
            // Over the row's own hand (`rowMouse`): the lines sweep and answer their presses themselves.
            z: 2
            x: NavColumns.factsAt(0)
            y: row.openTop + row.nameOver + row.doingOver
            width: row.width - NavColumns.factsEdge - factsSeat.x
            height: factsSeat.item !== null ? factsSeat.item.implicitHeight : 0
            sourceComponent: NavRowFacts {
                row: factsSeat.owner
                lines: factsSeat.owner.factLines
            }
        }
        PlainTextLabel {
            id: whenLabel
            anchors.right: parent.right
            anchors.rightMargin: NavColumns.edge
            // At its line's end as the row rests; open, at the foot (`openEnd`).
            y: row.opened && row.openEnd.x >= 0
               ? row.openEnd.y + (row.timeBelow ? Theme.fontSmLine : 0) - whenLabel.baselineOffset
               : row.lines === 1 ? (Theme.rowHeight - whenLabel.height) / 2
               : row.timeLine === 1 ? title.y + (Theme.fontMdLine - whenLabel.height) / 2
               : doingLine.y + (row.timeLine - 2) * Theme.fontSmLine + (row.timeLine === 3 ? row.doingOver : 0)
                 + (Theme.fontSmLine - whenLabel.height) / 2
            // Still laid out under the open row's time, which stands where it does (`whenWhole`).
            opacity: row.opened ? 0 : 1
            text: row.host !== null && row.host.words !== null ? row.host.words.ago(row.entry.at, row.now) : ""
            font.pixelSize: Theme.fontSm
            color: Theme.textMuted
        }
        // The open row's time, as its name: a field on the label's baseline and right edge, built only while the row
        // is open. Over the open lines (`factsSeat`), whose last it may stand beside, with a hand of its own: the
        // lines' hand sweeps only their own words.
        Loader {
            id: whenWhole
            active: row.opened
            z: 3
            x: whenLabel.x + whenLabel.width - whenWhole.width
            y: whenLabel.y + whenLabel.baselineOffset - (whenWhole.item !== null ? whenWhole.item.baselineOffset : 0)
            width: whenWhole.item !== null ? whenWhole.item.implicitWidth : 0
            height: whenWhole.item !== null ? whenWhole.item.implicitHeight : 0
            sourceComponent: CardText {
                text: whenLabel.text
                pixelSize: Theme.fontSm
                color: Theme.textMuted
            }
        }
        // The time's line from where the words before it end — all of it, where the time has a line of its own: the air
        // beside the time is the time's, as a sweep pad gives the air to the field nearest it (`SweepPad.nearestTo`).
        MouseArea {
            id: whenHand
            x: row.timeBelow ? 0 : row.openEnd.x + Theme.spaceXs / 2
            y: whenWhole.y - Theme.spaceXs / 2
            width: row.width - whenHand.x
            height: whenWhole.height + Theme.spaceXs
            visible: whenWhole.item !== null
            z: 3
            preventStealing: true
            onPressed: mouse => row.linePressed(whenHand.mapToItem(row, mouse.x, mouse.y), whenWhole)
            onPositionChanged: mouse => row.lineDragged(whenHand.mapToItem(row, mouse.x, mouse.y))
            onReleased: row.lineReleased()
            onCanceled: row.lineReleased()
            onClicked: row.lineClicked()
            onDoubleClicked: {}
        }
    }
}
