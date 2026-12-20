import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui
import platitude.ui.face
import platitude.ui.nav

// The front card of a commit's names: the first record drawn whole, and `+N` for the rest (the sheets behind it are
// `RefChipStack`'s). One channel each (デザイン規約 §ref の種別): the frame carries the kind (`kindColourFor`), the
// name carries where the ref is — ordinary text in this repository, grey only on a remote.
Rectangle {
    id: chip
    property var records: []
    /// The room its owner gives it (a column, a card's row); none given, no cap.
    property real maxWidth: Infinity
    /// Whether a name too long for `maxWidth` runs on to more lines of the same frame. On only in the list a chip
    /// unstacks into, the one place the name is shown in order to be read (規約 §hover のツールチップ).
    property bool wrapped: false
    /// A second click is waiting out the double-click window before this becomes a name box: worn as the hover wash,
    /// one step over whatever the chip wears (user decision — ask before changing). That wait is the one stretch in the
    /// app where a press has visibly done nothing yet; a second click landing on the chip's card marks the chip the
    /// reader is looking at there (`RefListPopup`).
    property bool waiting: false
    /// What this name reads, or what reads it, drawn inside this frame under the name —
    /// `{mark, markTint, text, tone, ahead, behind}`, or null (user decision — ask before changing). Only the card a
    /// chip unfolds into sets it (`RefListPopup`): a graph row is one chip tall. The line is the left panel's line
    /// under a row — mark and name in `fontSm`, a gone upstream all `warning` + `is gone` — taken from the same table
    /// (`NavFacts`, `RowHoverHost.mateOf`): one relation worded in two places drifts apart (規約 §グラフ行のダブルクリック).
    property var mate: null
    /// Whether that line leads somewhere (`mate.to` — `NavFacts.place`): a press goes to the commit the name stands
    /// on, the left panel's landing, and the card closes (user decision — ask before changing; a gone upstream leads
    /// nowhere). Said by the pointer as the left panel's lines say it (`NavFactLine.goes`): the underline and the hand.
    readonly property bool mateGoes: chip.mate !== null && !!chip.mate.to
    /// Stands in for the pointer on those words where headless cannot put one (_PGG_AUTO_ACT=ref-list-follow-lit).
    property bool matePointedAt: false
    readonly property bool mateHandOn: mateSeat.item !== null && mateSeat.item.containsMouse
    readonly property bool mateAimed: chip.mateGoes && (chip.mateHandOn || chip.matePointedAt)
    /// Whether the band is drawn — what a run reads back, rather than the ask above
    /// (_PGG_AUTO_ACT=ref-list-follow-lit).
    readonly property bool mateLit: mateBand.visible
    /// The name on that line was pressed: where it goes (`mate.to`).
    signal mateFollowed(var to)
    /// What the hand's handler calls, and the one way in for a run (verify-ui §壊れない動詞の実装と反復;
    /// _PGG_AUTO_ACT=ref-list-follow).
    function followMate() {
        if (chip.mateGoes)
            chip.mateFollowed(chip.mate.to)
    }
    /// The height that line adds: a line box the same as the name's, so the room over the name matches the room
    /// under the line (measured off the ink instead, the frame closes tighter under a `fontSm` line) — and where its
    /// words run on to more lines ([`mateWordsRoom`]), their own step for each, as a wrapped name's.
    readonly property real mateRoom: chip.mate ? Theme.fontChipLine + chip.linesAfterFirst(mateText) : 0
    /// The width that line asks of the frame; the measure rides whichever line names the local branch
    /// ([`trackOnName`]).
    readonly property real mateWidth: chip.mate ? mateRow.implicitWidth : 0
    /// What the ahead/behind measure takes on the line it rides: a step off the words before it, and itself. Taken off
    /// the room of that line's words (`nameRoom`, `mateWordsRoom`), so they run on short of it rather than under it.
    readonly property real trackRoom: mateTrack.active && mateTrack.item !== null
                                      ? chip.trackRoomOf(mateTrack.item.drawnWidth) : 0
    /// The frame's padding, both sides together: what parts either line's words from the frame (§余白).
    readonly property real sides: 2 * Theme.spaceXs
    /// What the words of the [`mate`] line are laid in: the line less the mark's seat and its gap, and the measure
    /// where it rides this line. Past it they wrap, as the name does in this frame (`wrapped`).
    readonly property real mateWordsRoom: chip.maxWidth - chip.mateLineSpent(chip.trackOnName ? 0 : chip.trackRoom)
    /// Whether the ahead/behind measure stands on the chip's own line: it rides the line that names the local
    /// branch, as on the left panel's rows (デザイン規約 §左メニューの所作).
    readonly property bool trackOnName: chip.dress.onName
    /// Whether the measure stands its legs one under the other (`HeadTrack.stacked`): where the words of the line it
    /// rides do not fit beside the pair on one line (a card's chip, `wrapped`) — the width decides, not whether the
    /// words run on: beside the stacked legs they may fit on one line, and stand in the middle of them (`stackDown`)
    /// (user decision — ask before changing). Read off the words' whole width and the pair's width on one line, which
    /// neither the room nor the stacking changes.
    readonly property bool trackStacked: chip.wrapped && mateTrack.item !== null && mateTrack.item.twoLegs
        && (chip.trackOnName
            ? nameLabel.implicitWidth > chip.maxWidth - chip.nameLineSpent(chip.hasMark, chip.hasBadge,
                                                                          chip.hasCount ? chip.countW : 0,
                                                                          chip.trackRoomOf(mateTrack.item.rowWidth))
            : mateText.implicitWidth > chip.maxWidth - chip.mateLineSpent(chip.trackRoomOf(mateTrack.item.rowWidth)))
    /// What the stacked legs add under the words they ride where those words take fewer lines than the legs: the
    /// second leg's line (`HeadTrack.lineStep`) less the words' lines after their first.
    readonly property real stackRoom: chip.trackStacked
        ? Math.max(0, Theme.fontChipLine - chip.linesAfterFirst(chip.trackOnName ? nameLabel : mateText)) : 0
    /// How far those words move down: half that room, so words of one line stand in the middle of the two legs, as the
    /// legs stand in the middle of words run on (user decision — ask before changing).
    readonly property real stackDown: chip.stackRoom / 2
    /// The chip's two blocks, top to bottom: the name's lines, and the line under them (`mateRoom`) — each with the
    /// stacked legs' room where the measure rides it (`stackRoom`). What the frame is measured by, and the line under
    /// the name's band and hand cover (`mateBand`, `mateSeat`): the measure riding that line is that line's, a press on
    /// either leg goes where the line goes.
    readonly property real nameBlock: Theme.fontChipLine + chip.linesAfterFirst(nameLabel)
                                      + (chip.trackOnName ? chip.stackRoom : 0)
    readonly property real mateBlock: chip.mateRoom + (chip.trackOnName ? 0 : chip.stackRoom)

    visible: records.length > 0
    // The name's line box plus the frame: two under the commit node, so the chip is not the loudest thing on the row.
    // Extra wrapped lines take the name's own steps ([`linesAfterFirst`]), which in CJK families are taller than the
    // box: stacked by `fontChipLine`, the last line would bite into the frame. One `Label` wraps inside one frame and
    // one ground.
    height: chip.nameBlock + chip.mateBlock + 2 * Theme.borderWidth
    // Whole pixels: every term inside is fractional, and a width just past a whole pixel loses the right border
    // altogether (the chip clips its own frame). Rounded up, the extra pixel going into the end padding (§余白).
    width: Math.min(Math.ceil(Math.max(chipContent.implicitWidth + (chip.trackOnName ? chip.trackRoom : 0),
                                       chip.mateWidth + (chip.trackOnName ? 0 : chip.trackRoom)))
                    + chip.sides, maxWidth)
    /// The dress of this chip's own record ([`dressOf`]).
    readonly property var dress: chip.dressOf(chip.rec)
    /// What the contents come to; `width` clamps this to `maxWidth` and the frame clips the rest, so [`nameRoom`]
    /// must leave the name exactly its room (`tst_refstack.qml` holds it).
    readonly property real contentW: chipContent.implicitWidth
    /// Lays the contents out now, for a caller that changed this chip's room and reads its width back in the same
    /// turn (`RefListPopup.layOutRows`). The rows inside are positioners, which answer their width a polish later:
    /// unforced, the chip answers with the width it had in the graph's column (`tst_refstack.qml` holds it).
    function layOutNow() {
        chipContent.forceLayout()
        mateRow.forceLayout()
    }
    readonly property bool hasCount: chip.records.length > 1
    /// The count's seat, measured off the label that draws it: a seat priced for one digit lets the frame clip a
    /// `+41` to `+4`, a wrong number.
    readonly property real countW: countLabel.implicitWidth
    /// The box of the padlock's, the tree's or the house's seat (`MarkSeat`): a sign on the name (デザイン規約
    /// §アイコンの席 の修飾).
    /// Seats in the letters for both sides of the name, never boxes like `iconSm` (user decision — ask before
    /// changing): a cloud in a box stands off its name by the spacing plus the box's own air, the one gap in the frame
    /// wider than the rest. A seat apart from the badge's: "one slot, one mark" is the badge's rule (remote and PR
    /// exclude each other), and the padlock answers another question.
    /// Its box in the row: the seat as it leads the frame's words, its air on the frame's side given back to the
    /// padding, which already parts the mark from the frame (デザイン規約 §余白「枠の中の先頭に立つ印」), and the row's
    /// half gap after it taken back, which the seat's own air stands in for — a sign keeps only its seat's air before
    /// the name it stands on (`MarkSeat.leadWidth`).
    readonly property real markBoxWidth: MarkSeat.leadWidth(nameLabel.font.pixelSize, chipContent.spacing, 0)
    /// The cloud's or the pull request's seat (`MarkSeat`): a state after the name (デザイン規約 §アイコンの席 の名指し).
    readonly property real badgeCell: badgeMark.wordCell
    /// Its box in the row: the seat less the row's half gap before it, which the seat's own air stands in for — the
    /// state stands its seat's air off the name, and the row's half gap more off the count.
    readonly property real badgeBoxWidth: chip.badgeCell - chipContent.spacing
    /// Where the badge and the count stand, read off the laid-out items: swapping them changes no width, so only
    /// these can say the drawn order (`tst_refstack.qml`).
    readonly property real badgeX: badgeSeat.x
    readonly property real countX: countLabel.x
    /// Where the count and the ahead/behind measure came out: beside a one-line name they share a seat
    /// (`tests/qml/tst_refstack.qml`); beside a wrapped one the count keeps the first line and the measure the middle,
    /// its legs stacked where the pair does not fit beside the name (`trackStacked`); beside a name of one line too
    /// long for the pair, the name and the count stand in the middle of the stacked legs (`stackDown`).
    readonly property real countY: countLabel.y
    readonly property real trackY: mateTrack.y
    /// The name's room: the line less what the frame spends beside it, the measure included where it rides this line.
    readonly property real nameRoom: chip.maxWidth - chip.nameLineSpent(chip.hasMark, chip.hasBadge,
                                                                       chip.hasCount ? chip.countW : 0,
                                                                       chip.trackOnName ? chip.trackRoom : 0)
    radius: Theme.radiusSm
    clip: true

    /// Stand-in record while there are none: not drawn (`visible`), but every colour below is still asked.
    readonly property var noChip: ({ "kind": "branch", "name": "", "isHead": false, "hasRemote": false,
                                     "hasPr": false, "here": true, "held": false, "locked": false, "home": false,
                                     "remote": "", "key": "" })
    /// The record the card draws: the first of the row's (`encode::Chip`).
    readonly property var rec: records.length > 0 ? records[0] : chip.noChip
    readonly property string recKind: rec.kind
    readonly property bool recHead: rec.isHead
    readonly property bool recPr: rec.hasPr
    readonly property bool recHere: rec.here
    // Another worktree has this branch out (the green frame). Read off the record, which is rebuilt with the ref
    // joins, so the chip repaints with them.
    readonly property bool recHeld: rec.held
    // `git worktree lock` is on the worktree standing here; only records a worktree stands on carry it.
    readonly property bool recLocked: rec.locked
    // A worktree marker naming the repository's own worktree: the house, not the tree. A record built without the word
    // (a test's) is no such marker.
    readonly property bool recHome: rec.home === true
    // Name, and the remotes it was read from when it was not read here.
    readonly property string recName: rec.name
    readonly property string recWhere: rec.remote
    // One slot, one mark: the cloud, or the PR mark instead (規約 §グラフ行のダブルクリック).
    readonly property bool hasBadge: chip.dress.badge
    /// The padlock ahead of the name: the worktree standing here is locked. That a worktree stands here at all is the
    /// frame's green alone — no tree as a state mark, which would be a second channel for it (user decision — ask
    /// before changing) — so the seat is the lock's. The frame stays green: a lock is the standing worktree's state,
    /// not another kind. Same mark and colour (`textSecondary`) as the WORKTREES row (`NavRowBody`).
    /// `--preset worktrees` wears it on `vaulted` (no branch) and on `hotfix` / `spike` / `very-long…` (a branch out).
    readonly property bool hasLock: chip.recLocked
    /// The tree ahead of a name that is a worktree's folder, not a ref: bare, it would read as a branch
    /// (デザイン規約 §ref の種別) — the house where it is the repository's own. Never with the padlock, which already
    /// says "worktree" (git never locks the repository's own): one mark before a name (user decision — ask before
    /// changing). Bands and panes show no lock, so there the tree always stands.
    readonly property bool hasTree: chip.recKind === "worktree" && !chip.recLocked
    /// One seat for the padlock or the tree.
    readonly property bool hasMark: chip.dress.mark
    /// Every colour a record can wear, which bounds the sheets (`RefChipStack.maxSheets`). A key added to
    /// `kindKeyOf` has to be added here.
    readonly property var kindKeys: ["head", "local", "worktree", "remote", "tag", "tagdim"]
    /// What a label's lines after its first take — the name's or the [`mate`] line's: its height less its first
    /// line's, as the label set that line (`firstLines`). Each line steps by the faces set on it: a line holding a
    /// character the face lacks takes the face it falls back to (`🚀`, Segoe UI Emoji on Windows), and the label's
    /// height shared out evenly left that line's foot past the frame. Not the face's `lineSpacing` either: a wrapping
    /// `Text` steps its lines by whole pixels where that is fractional (Noto Sans CJK JP on Ubuntu: 19 against 18.81
    /// at 13px).
    function linesAfterFirst(label) {
        const rulers = firstLines.item
        const first = rulers === null ? 0 : label === nameLabel ? rulers.nameLine : rulers.mateLine
        return label.lineCount > 1 && first > 0 ? label.height - first : 0
    }
    /// What the name's line spends beside the name, each piece with its gap: the mark before the name in the seat it
    /// takes leading the frame (`MarkSeat.leadCell` — the padding parts it from the frame), the state after the name in
    /// its seat, and a count `countW` wide (0: none) half a gap behind them, each counted only while drawn — room not
    /// taken would cut the name short of the frame. A mark's seat holds its own gap (`markBoxWidth`,
    /// `badgeBoxWidth`). The name's own room ([`nameRoom`]) and the graph column's floor and width
    /// (`GraphColumnMetrics`: the worst-dressed card, a pushed branch's) take this one sum.
    function furnitureFor(mark, badge, countW) {
        return (mark ? MarkSeat.leadCell(nameLabel.font.pixelSize) : 0) + (badge ? chip.badgeCell : 0)
               + (countW > 0 ? countW + chipContent.spacing : 0)
    }
    /// What a record dresses its chip in: `mark`, the padlock's or the tree's seat ([`hasLock`], [`hasTree`]);
    /// `badge`, the cloud's or the PR's ([`hasBadge`]); `onName`, the measure riding the name's line
    /// ([`trackOnName`]). This chip's own, and an owner's for records it has not built ([`leastWidthFor`]).
    function dressOf(record) {
        return { mark: record.locked === true || record.kind === "worktree",
                 badge: record.hasRemote === true || record.hasPr === true,
                 onName: record.kind === "branch" }
    }
    /// What the name's line spends beside the name: the frame's sides, the furniture (`furnitureFor`), and `track`,
    /// the measure's room where it rides this line ([`trackRoomOf`]).
    function nameLineSpent(mark, badge, countW, track) {
        return chip.sides + chip.furnitureFor(mark, badge, countW) + track
    }
    /// What the [`mate`] line spends beside its words: the frame's sides, a row's seat and gap (`NavColumns`, as the
    /// panel's lines), and `track` where the measure rides this line.
    function mateLineSpent(track) {
        return chip.sides + NavColumns.toWords + track
    }
    /// What a measure `width` wide takes on its line: a step off the words before it, and itself; none for none.
    function trackRoomOf(width) {
        return width > 0 ? Theme.spaceSm + width : 0
    }
    /// The least room a line leaves `words`, set `size` and strong or not: its widest character — a wrapped name breaks
    /// between any two, so no line of it is narrower — and a full-width one's at least, so what stands beside the
    /// words never takes their room to nothing. A character is a cluster (`Clusters`) read off the window's face large
    /// (`WordFace.wordLarge`), where it falls back to the face that draws it: an emoji takes more than a full-width
    /// character (`🚀`, 18px at `fontChip` in Segoe UI Emoji, where a room of 13 drew it past the frame). Only
    /// characters past ASCII are read: no ASCII one is as wide as a full-width one.
    function wordFloorOf(words, size, strong) {
        const large = strong ? WordFace.wordLargeStrong : WordFace.wordLarge
        const bounds = Clusters.bounds(words)
        let widest = size
        for (let k = 0; k + 1 < bounds.length; k++) {
            if (bounds[k + 1] - bounds[k] === 1 && words.charCodeAt(bounds[k]) < 0x80)
                continue
            widest = Math.max(widest, large.advanceWidth(words.substring(bounds[k], bounds[k + 1])) * size / 1000)
        }
        return widest
    }
    /// The frame for `record` with `mate` (or null), a measure `trackWidth` wide (0: none), and its name and the mate
    /// line's words on one line each, `nameWidth` and `mateWidth` wide: either line's words, no narrower than their
    /// floor ([`wordFloorOf`]), beside all the rest on that line — the terms [`nameRoom`] and [`mateWordsRoom`] take
    /// off. What an owner sizing frames for records it has not built works out (`RefListPopup.recordsWidth`).
    function frameFor(record, mate, trackWidth, nameWidth, mateWidth) {
        const dress = chip.dressOf(record)
        const track = chip.trackRoomOf(trackWidth)
        const name = chip.nameLineSpent(dress.mark, dress.badge, 0, dress.onName ? track : 0)
                     + Math.max(nameWidth, chip.wordFloorOf(record.name, Theme.fontChip, record.isHead === true))
        const second = mate ? chip.mateLineSpent(dress.onName ? 0 : track)
                              + Math.max(mateWidth, chip.wordFloorOf(mate.text, Theme.fontSm, false)) : 0
        return Math.ceil(Math.max(name, second))
    }
    /// The least frame for `record` with `mate` and a measure `trackWidth` wide: either line's words their floor
    /// alone ([`frameFor`]). Where the room handed in is short of it, the frame takes this anyway: the words never
    /// stand under the measure or the furniture.
    function leastWidthFor(record, mate, trackWidth) {
        return chip.frameFor(record, mate, trackWidth, 0, 0)
    }
    /// This chip's own least frame ([`leastWidthFor`]): asked by a list that holds its rows to it
    /// (`RefListPopup.chipRoom`), not worked out for every chip of the graph. The measure on one line
    /// (`HeadTrack.rowWidth`), as an owner prices a record it has not built: the room the list hands the chip decides
    /// whether its legs stack (`trackStacked`), and a floor read off the stacked measure would close a ring.
    function ownLeastWidth() {
        return chip.leastWidthFor(chip.rec, chip.mate, mateTrack.active && mateTrack.item !== null
                                                       ? mateTrack.item.rowWidth : 0)
    }
    /// Which frame colour a record wears, as a word: the stack counts colours and `color` values do not compare, so
    /// [`kindColourFor`] turns the word into ink. A branch another worktree holds wears the worktree's colour.
    function kindKeyOf(rec) {
        if (rec.held)
            return "worktree"
        if (rec.kind === "tag")
            return rec.here ? "tag" : "tagdim"
        if (rec.kind === "remote")
            return "remote"
        if (rec.kind === "head")
            return "head"
        // A worktree standing here with no branch out shares the held branch's key: one sheet per colour, and a key
        // of its own over the same ink would draw two sheets nobody can tell apart (`RefChipStack`).
        if (rec.kind === "worktree")
            return "worktree"
        return "local"
    }
    /// A tag this repository does not hold drops a step (§暗く落とした段). Only tags dim: other kinds say where they
    /// are in their frame colour or their name (`origin/main`).
    function kindColourFor(key) {
        return key === "worktree" ? Theme.success
             : key === "tag" ? Theme.refTag
             : key === "tagdim" ? Theme.refTagDim
             : key === "remote" ? Theme.textSecondary
             : key === "head" ? Theme.warning
             : Theme.accent
    }
    function kindGroundFor(key) {
        return key === "tag" || key === "tagdim" ? Theme.bgElevated : "transparent"
    }
    readonly property string kindKey: chip.kindKeyOf(chip.rec)
    readonly property color kindColor: chip.kindColourFor(chip.kindKey)
    // Where it is. Grey, not textMuted, for what this repository does not hold: it can still be reached (§無効 is for
    // what cannot). The detached HEAD keeps its state colour; the current branch is `textLink`, as in the sidebar. A
    // branch another worktree holds keeps the ordinary ink: the name is that branch's, in this repository, and the
    // frame already says a worktree stands on it (user decision — ask before changing).
    readonly property color nameColor: recKind === "head" ? Theme.warning
                                       : recHead ? Theme.textLink
                                       : !recHere ? Theme.textSecondary
                                       : Theme.textPrimary

    color: chip.kindGroundFor(chip.kindKey)
    border.color: kindColor
    border.width: Theme.borderWidth

    /// Where the ink starts, in whole pixels off the chip's top: the room the first line's box leaves around the ink,
    /// halved, the odd pixel going up. The first line's box, not the chip's height: halved over the height, a wrapped
    /// chip's first line sits in the middle of the frame. Asked of the ink (`tightBoundingRect`), since a family keeps
    /// more room over its ascender than under its descender, by its own amount: a line box centred in the frame puts
    /// `g` and `/` on the frame, and a seat worked out from `ascent + descent` drops the leading and touches the top
    /// frame on Ubuntu. This pixel cannot be read off a headless picture, drawn in another font (verify-ui スキル
    /// §Windows での実行・デバッグの罠): check on the real ones. A mark over a capital (`Å`'s ring) reaches past the
    /// ink measured here and may touch the top frame: the frame stays a line of `fontChipLine` (user decision — ask
    /// before changing: such a name on a chip is rare).
    function inkTop(ink) {
        const room = Theme.fontChipLine - ink.tightBoundingRect.height
        return Theme.borderWidth + Math.ceil(room / 2)
    }
    /// Where a label goes to put its ink there, in whole pixels (a half pixel smears antialiasing into the margin).
    /// Each label asks for itself: they differ in size, and one lift for the row hangs the smaller off the larger's
    /// top. `down` moves it on before the rounding: what stands in the middle of a wrapped name's lines.
    function inkY(label, ink, down = 0) {
        return Math.round(chip.inkTop(ink) - label.baselineOffset - ink.tightBoundingRect.y + down)
    }

    // A probe reaching every Latin extreme, so chips stand level whatever their names hold.
    TextMetrics {
        id: nameInk
        font: nameLabel.font
        text: "Hbxp"
    }
    // The count's own probe: it is smaller than the name (see `inkY`).
    TextMetrics {
        id: countInk
        font: countLabel.font
        text: "Hbxp"
    }

    // The wait's wash, a layer of its own: one step over a tag's fill or a branch's none.
    Rectangle {
        anchors.fill: parent
        radius: chip.radius
        color: Theme.bgHover
        visible: chip.waiting
    }
    // The band under the hand: the left panel's lines' look (`NavFacts.aimFill`), on `mateSeat`'s rect.
    Rectangle {
        id: mateBand
        visible: chip.mateAimed
        x: Theme.borderWidth
        y: mateRow.y
        width: chip.width - 2 * Theme.borderWidth
        height: chip.mateBlock
        radius: Theme.radiusSm
        color: NavFacts.aimFill
        border.width: NavFacts.aimRim.a > 0 ? Theme.borderWidth : 0
        border.color: NavFacts.aimRim
    }
    // Mark, name, badge, then the count: the first three are this ref, the count is about the others, so it stands
    // after them (user decision — ask before changing). The count stays inside the frame: the fan stands on the ground
    // behind the card, which the hover card takes (`RefChipStack`).
    Row {
        id: chipContent
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.leftMargin: Theme.spaceXs
        // A whole gap from the frame, half a gap inside (user decision — ask before changing): the contents are one
        // phrase, and at a whole gap each mark stood as far from its name as the name from the frame.
        spacing: Theme.spaceXs / 2
        // The padlock or the tree ([`hasMark`]). Unlike the sidebar row's, the seat comes and goes: held open, it
        // would push every name on the graph one mark right. Its seat runs into the half gap after it
        // ([`markBoxWidth`]). Its box is the name's, so the two stand on one baseline (the first line's, on a wrapped
        // chip).
        Item {
            id: markBox
            visible: chip.hasMark
            width: chip.markBoxWidth
            height: nameLabel.height
            y: nameLabel.y
            NavIcon {
                id: nameMark
                x: MarkSeat.leadX(nameMark.size, nameMark.width)
                kind: chip.hasLock ? "lock" : chip.recHome ? "home" : "tree"
                set: "sign"
                size: nameLabel.font.pixelSize
                wordBase: nameLabel.baselineOffset
                nameAir: WordFace.nameAir(nameLabel, chip.recName)
                // Its kind's colour, as a name's mark is anywhere (`NavIcon.kindTint`; the padlock's grey).
                tint: nameMark.kindTint
                width: nameMark.wordCell
                height: markBox.height
            }
        }
        PlainTextLabel {
            id: nameLabel
            /// A one-line name wider than its room: the label keeps the whole name, unseen, for every width read off
            /// it, and the name is drawn cut over it with the cut mark (`nameCut`).
            readonly property bool cut: !chip.wrapped && nameLabel.implicitWidth > nameLabel.width + 0.5
            y: chip.inkY(nameLabel, nameInk, chip.trackOnName ? chip.stackDown : 0)
            text: chip.recName
            color: chip.nameColor
            // Unseen by its opacity, not a clear colour: an emoji keeps its own colours whatever the text's, and would
            // stand under the cut name a piece off its own.
            opacity: nameLabel.cut ? 0 : 1
            // The chip's own face, not the code face a name wears in a sentence (user decision — ask before changing):
            // the frame is the chip already, and the wider mono letters cut the name sooner in the same column.
            font.pixelSize: Theme.fontChip
            font.weight: chip.recHead ? Theme.fontWeightStrong : Font.Normal
            // `Text.Wrap`: a ref name has no spaces, and this breaks anywhere when there is no word boundary.
            wrapMode: chip.wrapped ? Text.Wrap : Text.NoWrap
            // Also when wrapped: handed its whole room, every chip in a list would be as wide as the widest name. A
            // wrapping `Text` keeps its one-line `implicitWidth`, so this one line reads both ways: its own width where
            // it fits, the whole room where it wraps.
            width: Math.min(implicitWidth, chip.nameRoom)
        }
        // Remote / PR badge: its width is reserved in `furnitureFor`, so it survives any elision. A state after the
        // name, on the name's first line: centred on a wrapped chip, it would leave its name. Its seat runs into the
        // half gap before it ([`badgeBoxWidth`]).
        Item {
            id: badgeSeat
            visible: chip.hasBadge
            width: chip.badgeBoxWidth
            height: nameLabel.height
            y: nameLabel.y
            NavIcon {
                id: badgeMark
                x: -chipContent.spacing
                kind: chip.recPr ? "pr" : "remote"
                // Sized off the name's letters, the one scale every mark beside words takes — no step picked. Not
                // a step up (`iconMd`): it reads nearly the same, and costs the chip width.
                set: "name"
                size: nameLabel.font.pixelSize
                wordBase: nameLabel.baselineOffset
                tint: Theme.textSecondary
                width: badgeMark.wordCell
                height: badgeSeat.height
            }
        }
        // How many more names: row meta, in the meta colour (author, date).
        PlainTextLabel {
            id: countLabel
            y: chip.inkY(countLabel, countInk, chip.trackOnName ? chip.stackDown : 0)
            visible: chip.hasCount
            text: "+" + (chip.records.length - 1)
            color: Theme.textSecondary
            font.pixelSize: Theme.fontSm
        }
    }
    // The [`mate`] line, as the left panel's rows open theirs: mark, name, measure (デザイン規約 §左メニューの所作).
    Row {
        id: mateRow
        visible: chip.mate !== null
        // At the frame's padding, mark first, like the panel's lines: stepped in, it read as a second name.
        x: Theme.spaceXs
        // Straight under the first line box; the border is already in each seat's own y (`inkY`).
        y: chip.nameBlock
        height: chip.mateRoom
        // The panel's whole gap (`NavColumns.seatGap`, as `NavFactLine`), not the first line's half: this mark sits on
        // its box, whose air would eat a half gap.
        spacing: NavColumns.seatGap
        // The panel's mark seat (`NavColumns.seat`, as `NavFactLine`), the head of the line's words: its box their
        // first line, so it is set against their baseline and centred on their capitals' middle (デザイン規約
        // §アイコンの席 の文頭記号).
        Item {
            width: NavColumns.seat
            height: mateText.height
            y: mateText.y
            NavIcon {
                anchors.horizontalCenter: parent.horizontalCenter
                kind: chip.mate ? chip.mate.mark : ""
                set: "lead"
                size: mateText.font.pixelSize
                wordBase: mateText.baselineOffset
                tint: chip.mate ? chip.mate.markTint : Theme.textSecondary
                width: NavColumns.markBox
                height: parent.height
            }
        }
        // Seated to its ink (`inkY`): centred on the box, a `fontSm` line hangs low. Wrapped in its room
        // (`mateWordsRoom`) as the name is in its own; a wrapping `Text` keeps its one-line `implicitWidth`.
        PlainTextLabel {
            id: mateText
            y: chip.inkY(mateText, countInk, chip.trackOnName ? 0 : chip.stackDown)
            width: Math.min(implicitWidth, chip.mateWordsRoom)
            text: chip.mate ? chip.mate.text : ""
            color: chip.mate ? chip.mate.tone : Theme.textSecondary
            font.pixelSize: Theme.fontSm
            font.underline: chip.mateAimed
            wrapMode: Text.Wrap
        }
    }
    // The hand on that line: its whole block across the frame (`mateBlock`), the measure riding it included, the band's
    // own rect (デザイン規約 §QML 実装ルール「端に接しないものは判定と塗りを一致させる」). Over the row's handlers,
    // so a press here is never the row's (`tst_matefollow`). Built only where the line leads somewhere
    // (rules-refs/app-ui.md「行のデリゲートが見せない部品は消す」): a chip stands on every graph row.
    Loader {
        id: mateSeat
        active: chip.mateGoes
        x: Theme.borderWidth
        y: mateRow.y
        width: chip.width - 2 * Theme.borderWidth
        height: chip.mateBlock
        sourceComponent: MouseArea {
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            // The card it stands in may scroll (rules-refs/app-ui.md「行は渡されたドラッグを手放さない」).
            preventStealing: true
            Accessible.role: Accessible.Button
            Accessible.name: mateText.text
            Accessible.onPressAction: chip.followMate()
            onClicked: chip.followMate()
        }
    }
    // Ahead/behind at the frame's right end, beside the name of the branch it measures ([`trackOnName`]), as the
    // panel's rows draw it (`HeadTrack`). Where that name runs on to more lines, in the middle of them (user decision —
    // ask before changing): it measures the whole name, and on the first line alone it read as the first line's. Its
    // legs stand one under the other where the name does not fit beside the pair (`trackStacked`), a chip's line apart
    // (`Theme.fontChipLine`) — the pair in the middle of a name run on, and a name of one line in the middle of them
    // (`stackDown`).
    Loader {
        id: mateTrack
        active: chip.mate !== null && chip.mate.counts !== undefined && !chip.mate.counts.level
        visible: mateTrack.active
        x: chip.width - Theme.spaceXs - (mateTrack.item !== null ? mateTrack.item.drawnWidth : 0)
        // The count's seat on the first line of the words it rides, both being `fontSm` digits (centred on the box, it
        // hangs below the name), moved to the middle of those words: down by half of what their lines after the first
        // and the stacked room take, less the second leg's line.
        y: (chip.trackOnName ? 0 : mateRow.y)
           + chip.inkY(countLabel, countInk, ((chip.trackOnName ? chip.linesAfterFirst(nameLabel)
                                                                 : chip.linesAfterFirst(mateText))
                                              + chip.stackRoom - (chip.trackStacked ? Theme.fontChipLine : 0)) / 2)
        sourceComponent: HeadTrack {
            counts: chip.mate !== null ? chip.mate.counts : undefined
            stacked: chip.trackStacked
            lineStep: Theme.fontChipLine
        }
    }
    // The name cut over its label (`nameLabel.cut`), with the cut mark (`CutName`, closed up): beside the label, not
    // in it, as the label's opacity would take it too.
    Loader {
        id: nameCut
        active: nameLabel.cut
        x: chipContent.x + nameLabel.x
        y: chipContent.y + nameLabel.y
        width: nameLabel.width
        height: nameLabel.height
        sourceComponent: CutName {
            closed: true
            cutAt: "end"
            text: chip.recName
            color: chip.nameColor
            pixelSize: nameLabel.font.pixelSize
            weight: nameLabel.font.weight
        }
    }
    // The first line of each wrapped label set alone, never shown (`linesAfterFirst`): the same words in the same
    // face, width and wrap, cut after one line. Built only while a label wraps — a chip stands on every graph row.
    Loader {
        id: firstLines
        active: nameLabel.lineCount > 1 || mateText.lineCount > 1
        sourceComponent: Item {
            readonly property real nameLine: nameFirst.implicitHeight
            readonly property real mateLine: mateFirst.implicitHeight
            visible: false
            component FirstLine: PlainTextLabel {
                required property Text label
                text: label.text
                font: label.font
                width: label.width
                wrapMode: label.wrapMode
                maximumLineCount: 1
            }
            FirstLine {
                id: nameFirst
                label: nameLabel
            }
            FirstLine {
                id: mateFirst
                label: mateText
            }
        }
    }
}
