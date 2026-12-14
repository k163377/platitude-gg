pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import platitude
import platitude.ui
import platitude.ui.input

// The refs a graph row has, unstacked one per row: branches first, then the tags the chip had no room for. Opens
// over the chip with its first row on the chip's own seat — the chip's frame seen to widen and bring out the names it
// hid, the same name never twice on screen — for a lone chip too, a tag's included (user decision — ask before
// changing): it is cut by the same column. **It always grows right, into the graph, names left-aligned** (user
// decision — ask before changing): "left, else flipped right" would open one chip different ways on different rows,
// with nothing on screen saying why; a name is told apart by its head, so the head holds still. It covers the lanes
// and subjects only while the hand rests, and stops the menus' `spaceXxl` short of the edge (`RowHoverHost`).
// **Names are whole and wrap**, one frame per row: nothing can hover over what hover opened (規約 §hover のツールチップ).
// **At most the page tall, scrolling inside** (user decision — ask before changing): one commit can carry more names
// than a page seats, and a row card's answer (capping at the room) does not serve here — so its width is worked out
// off every record and its height off the rows the page seats as laid out (`layOutRows`). It opens at once, as an
// expansion does
// (規約 §hover のツールチップ
// 「展開は即時に開く」); the line under a name is a note inside it, with no second wait. It closes when the hand is on
// neither it nor the chip column; its ground, frame and rows are a menu's (規約 §メニュー).
//
// Owned by the page: delegates are recycled out from under an open popup. A popup, because anything declared inside
// the list is clipped by it and painted under the row below.
//
// A rename never closes it from here: `RepoPage.startRename` takes it down as the box opens
// (`RowHoverHost.closeRefList`). Until then it stands through the second click's wait, its row wearing the wait's
// mark (`RefChip.waiting`); the commit travels with the gesture (`GraphList.noteClick`), not with the card. Headless:
// `graph-reclick-list` / `graph-reclick-across` / `ref-list-pick` / `ref-list-lit`, through the hooks below; the seat
// and the cover by `ref-list` (`covers=`) and `ref-list-card`. No preset photographs a wrapped name: build a throwaway
// repository with a ref of about 235 characters and aim at it with `--repo`.
AppCard {
    id: refList

    /// The chips (`encode::Chip` — `kind`, `name`, `isHead`, `held`, … — see `RefChip`), as shown.
    property var records: []
    /// One entry per record: its counterpart (the ref it reads, or the one reading it) where that is not a row of this
    /// card — `{mark, markTint, text, tone, ahead, behind}` — or null. Set as the card opens
    /// (`RowHoverHost.openRefList`): the card is measured in that turn, so a later fact would have no room.
    property var mates: []
    /// One was double-clicked: the reader is going there. The whole chip, so its kind travels with it. **A single click
    /// never moves** (user decision — ask before changing): the card stands on the chip's seat, so a click aimed at the
    /// chip lands on a row here, and a click that moved would `switch` whoever pressed the chip twice, spaced — as a
    /// double-click with a strangely long window. `oidHex` is the row it stands on, read before the card closes, which
    /// forgets that row (`HoverSeat.noteClosed`).
    signal picked(var chip, string oidHex)
    /// One was clicked once, plainly: its row becomes the one being read. The second click and a held click have no
    /// signal here — both go in at the graph's own row (`rowClicks`).
    signal chose(var chip)
    /// One was right-clicked: the graph row's menu is asked for, aimed at that record (デザイン規約 §グラフ行の右クリック).
    /// Every row has it, those leading nowhere included: a tag deletes fine, the row of a worktree with no branch has
    /// its WORKTREE card, and the detached HEAD's names no ref and aims it at nothing (`RepoPage.openRowMenu`).
    signal menuAsked(var chip)
    /// The name a row opens under itself was pressed (`RefChip.mateFollowed`). `to` is a `NavFacts.place` on another
    /// row, so the card closes with the press.
    signal followed(var to)
    /// Whether this card stands on the current branch's stand-in (`GraphHeadPin`) rather than a row. A press on its
    /// rows is then the stand-in's (`standInPressed`), which brings the off-screen row on — the rows' own door would
    /// pick a row nobody can see.
    property bool onStandIn: false
    signal standInPressed(int modifiers)

    /// What a row divides between the chip and the reading's remote, measured by the owner from where this opens
    /// (規約 §hover のツールチップ「hover で開いたものの幅は、自分で測る」): `Popup` moves an oversized card into the
    /// window but never narrows it. Both names can be ref-length, so a row divides this rather than adding them. None
    /// handed in, no cap.
    property real chipRoom: Infinity

    /// The card's ceiling, handed over by the owner: the page's height, which the list scrolls inside. Past the page,
    /// the lower rows would be out of reach.
    property real listRoom: 0

    /// The card's size once the rows are laid out, for an owner placing it: `width` / `height` are only settled by a
    /// `Popup` when it is shown.
    readonly property real cardWidth:
        Math.max(refList.coverWidth + 2 * (Theme.spaceXs + refList.padding), rows.rowsWidth + 2 * refList.padding)
    readonly property real cardHeight:
        refList.measuring ? refList.listRoom
                          : Math.min(rows.rowsHeight + 2 * refList.padding, refList.listRoom)
    /// True only during [`layOutRows`]: the list is handed the whole page so it builds every row the page could seat
    /// — the rows whose heights the card is measured by.
    property bool measuring: false
    /// A chip's margin above and below within its row; a wrapped chip keeps it and grows the row.
    readonly property real chipInset:
        Math.round((Theme.rowHeight - (Theme.fontChipLine + 2 * Theme.borderWidth)) / 2)
    /// The graph pane's click handling (`noteRowClick` / `dropRowRename` / `rowRenameArmed` / `rowClickGuarded` /
    /// `heldRowClick`) and the commit the rows are on, handed over by the owner. **These rows are the graph's row**:
    /// the card opens on the chip's seat, so a reader clicking there twice hits the row, then the card — answered
    /// apart, the second click would count as a first. Every row answers as the graph's row does (user decision —
    /// ask before changing): a plain click picks the row, a double-click moves, a spaced second click renames.
    property var rowClicks: null
    property string rowOid: ""
    /// The width of the chip this card covers, `+N` and fan included, handed over by the owner: a floor, with a row's
    /// air on both sides, since the card is placed that air and a border left of the chip
    /// (`RowHoverHost.openRefList`) and rows measured to their names alone would leave the chip's end showing.
    property real coverWidth: 0

    // Sized here: a recycling list has no implicit height of its own to hand a popup.
    width: refList.cardWidth
    height: refList.cardHeight
    // The rows' wash reaches the frame (user decision — ask before changing): it says which row is under the hand, and
    // its target is the row's band. A menu keeps a `spaceXs` band to hold its highlight off the round corners; here the
    // corner answers that instead. The frame's thickness and no less: at 0 the wash paints over the frame itself. The
    // chip's side air is the row's (`chipInset`), and the owner takes both off `chipRoom` — left in, the card's right
    // edge passes the `spaceXxl` stop (`RowHoverHost.seatRefList`).
    padding: Theme.borderWidth
    // The chip's own corner, so the first and last rows' wash meets the frame flush with no sliver of ground in the
    // corner (user decision — ask before changing).
    faceRadius: Theme.radiusSm
    // Nothing stands between the chip and this: the pointer has to be able to walk down into it without leaving both.
    margins: 0
    // Clamped above the page's hung foot by its owner (`RowHoverHost.seatRefList`), its rows landed inside it.
    keptAboveFoot: true
    // The hand walks down off the chip into this, so both halves of `AppCard.pointerInside` are wanted.
    tracksPointer: true
    contentPointed: contentHover.hovered

    /// The row holding the `i`th record, scrolled on screen first: a recycling list's `itemAtIndex` is null for a row
    /// not shown. Every hook below goes through here — a run asking `itemAtIndex` directly gets null for a row off
    /// screen and waits, silent, for the watchdog.
    function rowAt(i) {
        if (i < 0 || i >= refList.records.length)
            return null
        rowsList.positionViewAtIndex(i, ListView.Contain)
        rowsList.forceLayout()
        return rowsList.itemAtIndex(i)
    }

    /// Automation only, like `NavList.clickRow` / `rowArmed` / `rowGuarded`: the gesture goes in at the row's own
    /// handler, since a copy of what the row decides would prove nothing about the row.
    function clickRow(i) {
        const row = refList.rowAt(i)
        if (!row)
            return false
        row.leftClick(Qt.NoModifier)
        return true
    }
    function doubleClickRow(i) {
        const row = refList.rowAt(i)
        if (!row)
            return false
        row.doubleClick()
        return true
    }
    /// The right-click, as the row answers one (デザイン規約 §グラフ行の右クリック).
    function menuRow(i) {
        const row = refList.rowAt(i)
        if (!row)
            return false
        row.rightClick()
        return true
    }
    /// Hover cannot be injected (verify-ui §hover の絵の撮り方): a run writes the row's `pointedAt` and reads the wash
    /// back with `rowLit` (_PGG_AUTO_ACT=ref-list-lit) — off the row, not the picture: the wash is one step off the
    /// ground, so a row that never took the answer pictures like one that did.
    function pointRow(i) {
        const row = refList.rowAt(i)
        if (!row)
            return false
        row.pointedAt = true
        return true
    }
    /// A held click, in at the row's own handler, which hands it to the graph's.
    function chooseRow(i, modifiers) {
        const row = refList.rowAt(i)
        if (!row)
            return false
        row.leftClick(modifiers)
        return true
    }
    function rowLit(i) {
        const row = refList.rowAt(i)
        return row ? row.lit : false
    }
    /// Presses the name a row opens under itself (`RefChip.followMate`; _PGG_AUTO_ACT=ref-list-follow). False where
    /// the row has nowhere to go.
    function followRow(i) {
        const row = refList.rowAt(i)
        if (!row || !row.chip.mateGoes)
            return false
        row.chip.followMate()
        return true
    }
    /// The pointer resting on that name, written where the pointer writes; read back with `mateAimed`
    /// (_PGG_AUTO_ACT=ref-list-follow-lit).
    function pointMate(i) {
        const row = refList.rowAt(i)
        if (!row || !row.chip.mateGoes)
            return false
        row.chip.matePointedAt = true
        return true
    }
    function mateAimed(i) {
        const row = refList.rowAt(i)
        return row ? row.chip.mateLit : false
    }
    /// Where that row's name goes (`NavFacts.place`), null for one going nowhere.
    function mateTo(i) {
        const row = refList.rowAt(i)
        return row && row.chip.mateGoes ? row.chip.mate.to : null
    }
    /// A row going nowhere wears the same wash as one leading somewhere, so a run has to say which it aimed at.
    function rowLeadsNowhere(i) {
        const row = refList.rowAt(i)
        return row ? row.leadsNowhere : false
    }
    function rowArmed(i) {
        const row = refList.rowAt(i)
        return row && refList.rowClicks ? refList.rowClicks.rowRenameArmed(row.modelData) : false
    }
    function rowGuarded(i) {
        return refList.rowClicks ? refList.rowClicks.rowClickGuarded : false
    }
    /// Automation only: the list, for a run that scrolls it and reads where it went.
    readonly property alias list: rowsList

    /// Lays the rows out and measures them now, for an owner about to show this in the turn it handed over the
    /// records. **Qt works out what is hovered from pointer events, not geometry**: a card that grows after it appears
    /// cannot tell that the hand walking down off the chip is already inside it, and closes under it.
    ///
    /// It measures the rows the list is about to show, and the rows it has not built off their records (user decision
    /// — ask before changing: a recycling list cannot answer for rows it has not built, so they are measured by one
    /// ruler of each part they draw, `recordsWidth`; the card is given the page for this call): a second set laid
    /// out just to measure — a `Column` + `Repeater` beside the list — is over the operation budget alone on
    /// `--preset stack`'s row 3, 42 refs; the rulers cost in proportion to the commit's names, inside the budget at a
    /// thousand (ci/baseline/code-costs-windows-x64.md). The answers are written into plain
    /// properties (`rowsWidth` / `rowsHeight`), never bound. Rows past the fold count a plain row each for the
    /// height — they can only be taller, so such a card is already at its cap.
    ///
    /// A row past the fold can need more than every row in view — a longer name, and more beside it: the mark's seat,
    /// the cloud, the measure, the remote at the row's end. Measured over the rows in view alone, such a row's name
    /// would get the room of the short names above it, less what stands beside it: cut to nothing, under its measure.
    /// So the width is every record's row with its words on one line, no wider than the page (`recordsWidth`), and a
    /// row whose page is short of its floor takes it all the same: its words wrap to a character a line, never under
    /// the measure. **The width first, then the heights**: each row is laid out to the room it will be shown in
    /// (`chipRoom`), so what is measured is what stands — measured in the page and shown in its floor, a row too
    /// narrow for its words wrapped twice and stood taller than it was counted. The far gap the bar takes when it
    /// comes out is outside the rows' room, so the heights do not wait on it. The owner seats and measures an open
    /// card again as its names change under it (`RowHoverHost.seatRefList`), the records, their mates and the page
    /// all handed over first.
    function layOutRows() {
        refList.measuring = true
        rows.laidWidth = refList.recordsWidth()
        rowsList.forceLayout()
        let stacked = 0
        let seen = 0
        for (let i = 0; i < refList.records.length; i++) {
            const row = rowsList.itemAtIndex(i)
            if (!row)
                break
            // Laid out before it is read: the first row is built before the room is set, and the chip's positioner
            // answers a pass late (`RefChip.layOutNow`) — read unasked, the name is cut at the column's width
            // (`tst_refstack.qml`'s `RefChipRoom` holds the chip's half).
            row.layOutNow()
            stacked += row.height
            seen = i + 1
        }
        rows.rowsHeight = stacked + Math.max(0, refList.records.length - seen) * Theme.rowHeight
        rows.rightInset = rows.rowsHeight + 2 * refList.padding > refList.listRoom
                            ? Theme.navBarGutter : Theme.spaceXs
        rows.rowsWidth = rows.laidWidth + rows.rightInset
        refList.measuring = false
    }
    /// The widest row over every record, built or not, worked out off the records (`layOutRows`): the row's side, the
    /// chip's frame for its name and its mate's words on a line each (`RefChip.frameFor`) — no wider than the page
    /// leaves it, no narrower than its floor — and the remote at its end.
    function recordsWidth() {
        let widest = 0
        for (let i = 0; i < refList.records.length; i++) {
            const record = refList.records[i]
            const mate = i < refList.mates.length ? refList.mates[i] : null
            const counts = mate !== null && mate !== undefined && mate.counts !== undefined && !mate.counts.level
                           ? mate.counts : null
            const track = counts !== null ? trackRuler.widthFor(counts, figures => {
                figuresRuler.text = figures
                return figuresRuler.implicitWidth
            }) : 0
            let whose = 0
            if (record.remote !== undefined && record.remote !== "") {
                whoseRuler.text = record.remote
                whose = Math.min(whoseRuler.implicitWidth, refList.chipRoom / 3) + Theme.spaceSm
            }
            nameRuler.font.weight = record.isHead ? Theme.fontWeightStrong : Font.Normal
            nameRuler.text = record.name
            mateRuler.text = mate ? mate.text : ""
            const frame = Math.max(Math.min(chipRuler.frameFor(record, mate ?? null, track, nameRuler.implicitWidth,
                                                               mateRuler.implicitWidth),
                                            refList.chipRoom - whose),
                                   chipRuler.leastWidthFor(record, mate ?? null, track))
            widest = Math.max(widest, Theme.spaceXs + frame + whose)
        }
        return widest
    }

    // One of each part a row draws, never shown, for the rows not built (`recordsWidth`): the chip's terms, its name
    // and its mate line's words, the measure's cell and its figures, and the remote, as their labels lay them out.
    RefChip {
        id: chipRuler
        visible: false
    }
    HeadTrack {
        id: trackRuler
        visible: false
        counts: undefined
    }
    PlainTextLabel {
        id: figuresRuler
        visible: false
        font.pixelSize: Theme.fontSm
    }
    PlainTextLabel {
        id: nameRuler
        visible: false
        font.pixelSize: Theme.fontChip
    }
    PlainTextLabel {
        id: mateRuler
        visible: false
        font.pixelSize: Theme.fontSm
    }
    CutName {
        id: whoseRuler
        visible: false
        closed: true
        pixelSize: Theme.fontSm
    }

    contentItem: Item {
        id: rows
        // The rows' half of `pointerInside`; the rows are its children, so their own hover leaves this one standing.
        HoverHandler {
            id: contentHover
        }

        /// The widest row (every row is laid out to it) and the rows' stacked height, set once by [`layOutRows`]. Not
        /// bindings: a recycling list's built rows change as it scrolls, and the card would breathe. `laidWidth` is
        /// the widest row's own, set first, the far gap not counted: what each row is laid out to (`chipRoom`).
        property real rowsWidth: 0
        property real rowsHeight: 0
        property real laidWidth: 0
        /// What a row keeps between its far end and the frame, set with the width: the bar's trough (`navBarGutter`,
        /// where the rows' ink stops) when a bar comes out, else `spaceXs`. The wash still runs to the frame, the bar
        /// standing over it.
        property real rightInset: Theme.spaceXs

        AppListView {
            id: rowsList
            anchors.fill: parent
            model: refList.records
            // The sticking bar (user decision — ask before changing): each row's reading's remote stands right-aligned
            // on that edge, the first case of 規約 §QML 実装ルール's choice of bar. The idle step counted from this
            // card's `bgElevated` ground (規約 §ペインのスクロールバー).
            verticalBar: PaneScrollBar {
                idleColor: Theme.borderSubtle
            }
            delegate: Rectangle {
                id: refRow
                required property var modelData
                /// Which record this row draws — what its counterpart is looked up by (`refList.mates`).
                required property int index
                // A recycled delegate keeps a written wash (`AppListView.reuseItems`); a new ref starts unpointed.
                onModelDataChanged: {
                    refRow.pointedAt = false
                    rowChip.matePointedAt = false
                }
                /// The chip this row draws, for the hooks above.
                readonly property alias chip: rowChip
                /// A run's stand-in for the pointer resting on this row (`pointRow`): hover cannot be injected. Named
                /// for the sidebar's (`NavItemDelegate.tipPointedAt`).
                property bool pointedAt: false
                /// Wearing the hover wash — every row, whether or not it leads anywhere: rows that light and rows that
                /// do not, mixed under a hand walking down, read as a list that sometimes stops answering. A
                /// `textMuted` one included: the exception to 規約 §無効.
                readonly property bool lit: rowHover.hovered || refRow.pointedAt
                // The reader is already there: only the move comes off, the colour stays (§ref の種別) — both off the
                // chip's own `isHead`, so the row cannot lead nowhere in one colour and somewhere in another. That is
                // HEAD as the first read to see it has it (`LabelIndex::marked_by` in core), so a switch made outside
                // reaches the list with the status read. A tag leads nowhere too: moving onto one would detach HEAD
                // (`offers::SwitchAction::None`).
                readonly property bool current: refRow.modelData.kind === "branch" && refRow.modelData.isHead
                // The detached HEAD names no ref. Only the move comes off: the chip keeps its colour, or the detached
                // HEAD would be amber on the row and grey in its card.
                // A branch another worktree has out leads to that worktree, as the graph row's double-click does
                // (`RepoPage.switchToRef`'s `holder`): refused here, only a double-click aimed at the chip would go
                // nowhere while the same row's words go (`tests/qml/tst_listrowpick.qml`, headless `ref-list-held`).
                // The row of a worktree with no branch here names no ref either, only that worktree's folder
                // (`GraphRowDelegate.nameChip`): it leads into that worktree, switched to a new branch under its
                // folder's name, asked for in the bar over the graph only where that name is turned down
                // (`WorktreeBranchFlow`) — as the graph row's own double-click where that worktree's is the name drawn
                // (`GraphRowDelegate.primaryChip`; headless `worktree-branch` / `worktree-branch-go`).
                readonly property bool leadsNowhere:
                    refRow.modelData.kind === "head" || refRow.current || refRow.modelData.kind === "tag"

                /// For `layOutRows`: without it the chip's width is a pass behind its room (`RefChip.layOutNow`).
                function layOutNow() {
                    rowChip.layOutNow()
                }
                /// Asked of the record, not of `whose.visible`: the card is measured before it opens
                /// (`RowHoverHost.openRefList`), and nothing inside a closed popup is visible — the room read there
                /// came to nothing, and taken back once the card was up it came out of the chip (a tag row naming
                /// whose reading it is wrapped its chip). `tests/qml/tst_reflistroom.qml` holds it.
                readonly property real whoseRoom: rowChip.recWhere !== "" ? whose.width + Theme.spaceSm : 0
                /// The counterpart named inside this row's chip frame (`RefChip.mate`), or null.
                readonly property var mate:
                    refRow.index >= 0 && refRow.index < refList.mates.length
                        ? refList.mates[refRow.index] : null
                /// What is left for the chip: the page, or the chip's floor where the page is short of it, within the
                /// widest row (`laidWidth`) — the same while the card is measured and once it stands (`layOutRows`).
                /// A row scrolled up after measuring was never read, and needs no reading: the widest row is worked out
                /// off every record (`recordsWidth`).
                readonly property real chipRoom: Math.min(Math.max(refList.chipRoom - refRow.whoseRoom,
                                                                   rowChip.ownLeastWidth()),
                                                          rows.laidWidth - Theme.spaceXs - refRow.whoseRoom)

                // The row is the band and owns the air around its chip, so the wash covers the whole target
                // (規約 §QML 実装ルール「端に接しないものは判定と塗りを一致させる」).
                implicitWidth: Theme.spaceXs + rowChip.width + refRow.whoseRoom
                width: rows.width
                height: rowChip.height + 2 * refList.chipInset
                radius: Theme.radiusSm
                color: refRow.lit ? Theme.bgHover : "transparent"

                RefChip {
                    id: rowChip
                    y: refList.chipInset
                    // The card is placed so this lands where the covered chip's name started: a name's head is what
                    // holds still (規約 §グラフ・インタラクション定数「名前は頭で見分ける」).
                    x: Theme.spaceXs
                    records: [refRow.modelData]
                    // The wait mark the row's own chip wears, on whichever of the two the reader is looking at
                    // (`RefChip.waiting`).
                    waiting: refList.rowClicks ? refList.rowClicks.rowRenameArmed(refRow.modelData) : false
                    // Names here are shown to be read: what does not fit wraps, the frame still one and the row as tall
                    // as it needs (see the top).
                    wrapped: true
                    maxWidth: refRow.chipRoom
                    mate: refRow.mate
                    onMateFollowed: to => refRow.follow(to)
                }
                function follow(to) {
                    refList.close()
                    refList.followed(to)
                }
                // Whose reading this is: a drifted tag puts one bare name on two rows, with no namespace to tell them
                // apart. Meta, in the row's meta colour (§ref の種別).
                CutName {
                    id: whose
                    closed: true
                    cutAt: "end"
                    visible: rowChip.recWhere !== ""
                    // At the row's far end, so it lines up across rows; it stops at the bar's gutter.
                    x: refRow.width - whose.width - rows.rightInset
                    // Level with the chip's first line, where a wrapped name starts.
                    y: refList.chipInset + Theme.borderWidth
                       + Math.round((Theme.fontChipLine - whose.height) / 2)
                    text: rowChip.recWhere
                    color: Theme.textSecondary
                    pixelSize: Theme.fontSm
                    // A third at most: the name it qualifies comes first.
                    width: Math.min(implicitWidth, refList.chipRoom / 3)
                    height: implicitHeight
                }
                // Whether there is a ref name to change — every row but the two markers. Apart from `leadsNowhere`:
                // the current branch and a tag lead nowhere but can still be renamed.
                readonly property bool nameable: GitFacts.refKind(refRow.modelData.kind) !== ""
                // …and a worktree's folder, which is no ref but has a name to change (`RepoPage.startRename`).
                readonly property bool renameable: GitFacts.namedKind(refRow.modelData.kind) !== ""
                /// A left click and a double-click, named so a run puts its clicks in here
                /// (_PGG_AUTO_ACT=graph-reclick-list / ref-list-pick). Every row takes the click: a row leading nowhere
                /// still has a name, and renaming starts with a click. The press is kept with the row as it stood
                /// as the press landed, for its tap (`tapLanded`).
                function leftClick(modifiers) {
                    refRow.pressedOn = { "made": InputTimes.pressed(), "on": InputTimes.standing(refRow) }
                    const mods = modifiers === undefined ? Qt.NoModifier : modifiers
                    // The press goes out before the card closes: closing forgets the row it stood on
                    // (`HoverSeat.noteClosed`), and that row is where the press goes.
                    if (refList.onStandIn) {
                        refList.standInPressed(mods)
                        refList.close()
                        return
                    }
                    // A held click is the graph row's own, decided in its handler alone (デザイン規約 §複数のコミットを選ぶ).
                    if (mods & (Qt.ControlModifier | Qt.ShiftModifier)) {
                        if (refList.rowClicks)
                            refList.rowClicks.heldRowClick(refList.rowOid, mods)
                        return
                    }
                    // A marker names no ref, so it goes in as a row with nothing on it.
                    if (refList.rowClicks
                            && !refList.rowClicks.noteRowClick(
                                refList.rowOid, refRow.renameable ? refRow.modelData : null))
                        return
                    if (refRow.nameable)
                        refList.chose(refRow.modelData)
                }
                function doubleClick(modifiers) {
                    const mods = modifiers === undefined ? Qt.NoModifier : modifiers
                    // A held double-click is two selection presses, never a `switch` (デザイン規約 §複数のコミットを選ぶ,
                    // as `GraphRowDelegate.doubleClick`).
                    if (mods & (Qt.ControlModifier | Qt.ShiftModifier))
                        return
                    // A double-click after all: drop the rename box the second click armed.
                    if (refList.rowClicks)
                        refList.rowClicks.dropRowRename()
                    if (refRow.leadsNowhere)
                        return
                    const oidHex = refList.rowOid
                    refList.close()
                    refList.picked(refRow.modelData, oidHex)
                }
                /// The press under way and the row as it stood as the press landed (`InputTimes.standing`), what the
                /// press's way is measured against at its tap; the tap this row counted last as the hand made it — its
                /// release (`InputTimes`), where in the scene, its button — and how many in a row it ended.
                property var pressedOn: null
                property var lastTap: null
                /// A tap the row's handler counted (`TapHandler.tapped`, at its release), counted again as
                /// `QQuickTapHandler` counts taps — release to release inside the double-click interval, within the
                /// tap distance (the mouse's double-click distance for a mouse), the same button — but on every move
                /// the window was dealt: a press carried past the handler's drag threshold, or off the row, on any of
                /// them is no tap, though the handler, dealt the moves Qt Quick merged between frames, may have seen
                /// none of them. The second in a row is the double-tap: what the row does with it is `doubleClick`.
                /// The handler's own `doubleTapped`, read on the moves it was dealt, would come or not as a frame fell.
                function tapLanded(point, button) {
                    const now = InputTimes.dealt()
                    const on = refRow.pressedOn
                    refRow.pressedOn = null
                    if (on !== null && (InputTimes.strayed(on.made, on.on)
                                        || InputTimes.draggedPast(on.made, rowTap.dragThreshold)))
                        return
                    const last = refRow.lastTap
                    const reach = point.device.type === PointerDevice.Mouse
                        ? Application.styleHints.mouseDoubleClickDistance
                        : Application.styleHints.touchDoubleTapDistance
                    const at = point.scenePosition
                    const apart = last === null ? -1 : InputTimes.apart(last.made, now)
                    const near = last !== null && (at.x - last.x) * (at.x - last.x) + (at.y - last.y) * (at.y - last.y)
                        < reach * reach
                    const count = apart >= 0 && apart < Application.styleHints.mouseDoubleClickInterval && near
                        && button === last.button ? last.count + 1 : 1
                    refRow.lastTap = { "made": now, "x": at.x, "y": at.y, "button": button, "count": count }
                    if (count === 2)
                        refRow.doubleClick(rowTap.point.modifiers)
                }
                HoverHandler {
                    id: rowHover
                }
                // The row reaches under the bar: the bar is the view's child, over the rows, and takes its own
                // presses first (as in `NavItemDelegate`). The bar's gutter (`rightInset`) holds back only the ink.
                TapHandler {
                    id: rowTap
                    // At the press, like the graph's rows (rules-refs/app-ui.md「左ボタンは押下で答える」). The move is
                    // the double-tap's alone (`tapLanded`): moving on a lone tap, the spaced second click — which
                    // lands here, the card standing on the chip's seat — would fire `switchToRef`.
                    onPressedChanged: if (rowTap.pressed) refRow.leftClick(rowTap.point.modifiers)
                    onTapped: (eventPoint, button) => refRow.tapLanded(eventPoint, button)
                }
                /// A right-click, named for runs as `leftClick` is (_PGG_AUTO_ACT=list-menu).
                function rightClick() {
                    refList.menuAsked(refRow.modelData)
                }
                // Every row, those going nowhere included (`leadsNowhere`: the HEAD marker, the current branch, a
                // tag): the menu is the commit's, and only its cards follow the row — those rows lose just
                // the move (`tests/qml/tst_listrowmenu.qml`; `list-menu` calls `rightClick()`, past this handler).
                TapHandler {
                    acceptedButtons: Qt.RightButton
                    // The list stays up under the menu: the owner's settle checks the menu.
                    onTapped: refRow.rightClick()
                }
            }
        }
    }
}
