pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude
import platitude.ui
import platitude.ui.pixel
import platitude.ui.nav

// The current branch's sticky stand-in: while its row is scrolled off it rides the edge the row went out of, and it
// steps aside once the row is on screen. A branch a filter or a folded folder hides has no row, so the stand-in takes a
// seat of its own (`seated`; user decision — ask before changing): with no row to stand in for, laid over the edge it
// would hide whichever row is there whole — a section is only as tall as its rows, so a filter left with one row would
// show none. It takes a row's height, the rows moving down by it, where its row would have been: under the folder that
// closed over it (`seatedUnder` — a row's height of ground at that folder row's foot, `NavItemDelegate.pinSeat` ←
// `NavList.pinSeatRow`, so it scrolls with the list), else at the head of the list (`topMargin`, `NavSections`). The
// list asks for that row on top of its rows (`NavList`'s `Layout.maximumHeight`), or the last row pushed down is cut.
// **The seat is not a row**: the row's two grounds, its `MouseArea` and its `HoverHandler` stop `pinSeat` short, or
// a hand on the stand-in lights the folder above. Checked by the report's `sat=` (this `y` against the geometry of
// the row holding the seat). **No seat in an empty open section**: its 1px of ground is a user decision, so the
// stand-in stays `seated` with no seat and is drawn cut by that 1px (not a hairline: `accentMuted` + `bgHover`) —
// given a row there, a filter that matched nothing would answer in the shape of one match.
//
// Seated under a fold, it stands in the closed folder's column and names the branch from that folder down
// (`api/fix-auth`); under a filter, at the list's head by its full name; as a row, at the row's depth by its last part
// (`models::nav::view` の `place_head`). **Indent and name say only what is off screen**: the folders above the closed
// one are still rows, and naming them again says them twice; the closed folder itself leads the name, since the last
// part alone reads as a name beside that folder. The same at any depth. Scrolled past, the seat rides the edge again.
//
// None for a detached HEAD (`visible` reads `headName`, empty when detached): there is no branch to stand in for, and
// where HEAD is the graph's chip and the commit button's `to HEAD` already say. Only `head_name` is read — a row's
// `IsHead` is a name match against it too — so whichever of the report and the snapshot lands first, the same row
// lights.
//
// Whoever uses this adopts it onto the list itself (`parent:`): a Flickable's declared children scroll with its
// content (rules-refs/app-ui.md「Flickable(ListView 含む)に宣言した子は contentItem に養子入りする」).
Rectangle {
    id: headPin
    /// What its list sets ahead of the columns of its own (`NavColumns.leadOf`), as its rows: 0 for none.
    property real leadRoom: 0

    required property var branchesModel
    /// The list's scroll position and height, which decide the edge this rides.
    required property real contentY
    required property real viewHeight

    /// The rows' pointer stand-in, for this row (_PGG_AUTO_ACT=nav-open head): hover cannot be injected.
    property bool pointed: false

    signal activated(string oidHex)

    /// How far a row opened above the seat pushed it down (`NavList.openRoom` / `openIndex`) — counted in whole rows,
    /// the stand-in would cover the opened lines. 0 in the lists that hand nothing down.
    property real roomAbove: 0
    /// Where the seat begins in the list's content: its row, or the line under the folder closed over it
    /// (`seatedUnder`; the gap is `NavList.pinSeatRow`'s).
    readonly property real rowTop: headPin.seatedUnder
                                   ? (headPin.underRow + 1) * Theme.rowHeight + headPin.roomAbove
                                   : headPin.branchesModel.headRow * Theme.rowHeight
    /// The upstream is gone, read off the model since a stand-in has no row (`models::nav::drain` の
    /// `settle_head_marks`). No preset puts the stand-in on a gone upstream; `models::nav::tests::drain`'
    /// `the_stand_in_carries_the_upstream_that_is_not_here` holds it.
    readonly property bool goneUpstream: headPin.branchesModel.headUpstreamGone !== ""
    /// The branch is there but its row is not (a filter or a folded folder). Asks for a seat, which a list with no rows
    /// refuses (its 1px shows). Read off the model alone: the list's height answers to this, and a list with a top
    /// margin rests at a negative `contentY`, where the edges below cannot be asked.
    readonly property bool seated: headPin.branchesModel.headName !== "" && headPin.branchesModel.headRow < 0
    /// The folded row the branch is behind (`models::nav::view` の `folded_over_head`), and whether a fold took its
    /// row. It sits in a gap under that folder and rides an edge only once the gap leaves the view; a filter's half
    /// takes the list's head instead (`NavSections` reads `seated` for `topMargin`).
    readonly property int underRow: headPin.branchesModel.headUnderRow
    readonly property bool seatedUnder: headPin.seated && headPin.underRow >= 0
    readonly property bool rowAbove: (headPin.seated && !headPin.seatedUnder)
                                     || headPin.rowTop < headPin.contentY
    readonly property bool rowBelow: (!headPin.seated || headPin.seatedUnder)
                                     && headPin.rowTop + Theme.rowHeight > headPin.contentY + headPin.viewHeight
    // On the list's foot, or riding its rows, it stands where the menu's share of the window's height puts it: landed
    // on a whole device pixel (`WindowPixels.land`), as the rows are (`AppListView`).
    readonly property Translate pixelMove: Translate {
        id: headPinMove
        y: WindowPixels.land(headPin)
    }

    visible: headPin.branchesModel.headName !== ""
             && (headPin.rowAbove || headPin.rowBelow || headPin.seatedUnder)
    // Grows by what it has open, as a row does (デザイン規約 §左メニューの所作): the whole name and the facts.
    height: Theme.rowHeight + headPin.nameOverflow + pinFacts.height
    /// The open stand-in's name field and how far it hangs below the line (as `NameCell.wholeOver`).
    readonly property Item nameField: pinWhole.item
    readonly property real nameOverflow:
        pinWhole.item ? Math.max(0, pinWhole.item.implicitHeight - pinWhole.item.lineHeight) : 0
    y: headPin.rowAbove ? 0
     : headPin.rowBelow ? headPin.viewHeight - height
     : headPin.rowTop - headPin.contentY
    transform: headPinMove
    // The list's own ground, opaque: the rows scroll under it.
    color: Theme.bgSurface
    /// The panel's hand (`HandWatch`), read as the rows read it (`NavItemDelegate.syncHand`): on the stand-in, its
    /// lines included.
    property HandWatch paneHand: null
    readonly property int handMoves: headPin.paneHand !== null ? headPin.paneHand.moves : 0
    onHandMovesChanged: headPin.syncHand(false)
    // Read again as the rows move too (`HandWatch.shifts`), as a row is: seated under a folder the stand-in scrolls
    // with them, and on an edge it comes and goes as its row leaves the view and comes back.
    readonly property int handShifts: headPin.paneHand !== null ? headPin.paneHand.shifts : 0
    onHandShiftsChanged: headPin.syncHand(true)
    property bool handOn: false
    /// The stand-in slid out from under a still hand: what it had open goes at once (as `NavItemDelegate.slid`).
    property bool slid: false
    function syncHand(shifted) {
        const hand = headPin.paneHand
        let on = hand !== null && hand.known && headPin.visible
        if (on) {
            const p = headPin.mapFromItem(null, hand.at)
            on = p.x >= 0 && p.y >= 0 && p.x < headPin.width && p.y < headPin.height
        }
        headPin.slid = shifted === true && headPin.handOn && !on
        headPin.handOn = on
    }
    onVisibleChanged: if (!headPin.visible) headPin.handOn = false
    /// The stand-in is lit: the hand on it, or the run's stand-in for one.
    readonly property bool lit: headPin.handOn || headPin.pointed
    Rectangle {
        anchors.fill: parent
        color: Theme.bgHover
        visible: headPin.lit
    }
    RowLayout {
        id: pinLine
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        height: Theme.rowHeight
        // Nested as its row is (`headDepth`: `main` at 0, a branch with a `/` one step in) — a fixed step would start
        // a name with no `/` in a column no row has. Seated under a fold, the closed folder's depth (and the name from
        // that folder down, `headShownName`); under a filter, 0 and the whole name.
        anchors.leftMargin: NavColumns.rowAt(headPin.branchesModel.headDepth, headPin.leadRoom)
        // The rows' own bar gutter, so the badges line up with theirs.
        anchors.rightMargin: Theme.navBarGutter
        // Each gap its column's own, as a row's: the seat's to the name, the name's to the measure and the badge
        // (`NavColumns`).
        spacing: 0
        // The rows' mark slot, left empty so the name starts in their column (`NavColumns.seat`).
        Item {
            Layout.preferredWidth: NavColumns.seat
            Layout.preferredHeight: Theme.iconXs
            Layout.alignment: Qt.AlignVCenter
        }
        CutName {
            id: pinName
            Layout.leftMargin: NavColumns.seatGap
            Layout.fillWidth: true
            // The part of the name its folders do not say (`models::nav::view` の `head_shown`); whole under a filter.
            text: headPin.branchesModel.headShownName
            color: Theme.textLink
            weight: Theme.fontWeightStrong
            pixelSize: Theme.fontMd
            // Swapped for the whole name while open, as the rows do (`NameCell.whole`); a wrap hangs below.
            inked: !headPin.factsOpen
            Loader {
                id: pinWhole
                active: headPin.factsOpen
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                height: pinWhole.item ? pinWhole.item.implicitHeight : 0
                sourceComponent: CardText {
                    text: headPin.factsName
                    pixelSize: Theme.fontMd
                    weight: Theme.fontWeightStrong
                    color: Theme.textLink
                }
            }
        }
        // The row's own listing pair (`drain::settle_head_marks`), not the status read's: that one
        // (`WorktreeModel.upstreamCounts`) is held level until a status about this branch lands — from a branch moving
        // to the next status — so right after a switch, the very moment this row stands, the counts alone would vanish.
        HeadTrack {
            visible: !headPin.branchesModel.headCounts.level
            counts: headPin.branchesModel.headCounts
            Layout.leftMargin: NavColumns.trailGap
            Layout.alignment: Qt.AlignVCenter
        }
        GoneBadge {
            id: pinBadge
            visible: headPin.branchesModel.headHasRemote || headPin.branchesModel.headHasPr || headPin.goneUpstream
            pullRequest: headPin.branchesModel.headHasPr
            gone: headPin.goneUpstream
            size: pinName.pixelSize
            wordBase: pinName.y + pinName.baselineOffset - pinBadge.y
            Layout.leftMargin: NavColumns.trailGap
            Layout.preferredHeight: Theme.iconSm
            Layout.alignment: Qt.AlignVCenter
        }
    }
    /// The full name, as its row's tip (デザイン規約 §hover のツールチップ); none where the facts open and say it.
    readonly property string tipWords: headPin.opensFacts ? "" : headPin.branchesModel.headName
    readonly property TipAsk pinTip: TipAsk {
        target: headPin
        asked: headPin.lit && headPin.tipWords !== ""
        words: headPin.tipWords
        // Out of the list as its rows' (`NavItemDelegate`).
        rowSide: "left"
    }

    /// Whether it opens facts under itself as a row does, the gestures holding which row is open, and the WORKTREES
    /// section (`NavRowFacts` / `SidebarRowGestures`).
    property bool opensFacts: false
    property var gestures: null
    property var worktreesModel: null
    /// The BRANCHES row's own key (`NavList.keyOf`).
    readonly property string factsKey: "branch:" + headPin.branchesModel.headName
    /// Whether this stand-in is the open one. Being visible is part of it: it shares its row's key, and a hidden
    /// stand-in calling itself open would take the row's sweep into fields that are not there.
    readonly property bool factsOpen: headPin.opensFacts && headPin.visible && headPin.gestures !== null
                                   && headPin.gestures.openKey === headPin.factsKey
    /// What it opens, read as it opens rather than bound (as `NavItemDelegate.gatherFacts`).
    property string factsName: ""
    property string factsHeldBy: ""
    property string factsUpstream: ""
    property bool factsGone: false
    /// The lines to draw (`NavFacts.lines`).
    property var factsLines: []

    /// The press pair every sidebar row answers (`NavItemDelegate.rowPressed`), also called by its facts. Leads where
    /// its row does and nowhere else: no menu, no second gesture.
    function rowPressed(button, modifiers, held) {
        if (button === Qt.LeftButton)
            headPin.activated(headPin.branchesModel.headOid)
    }
    function rowDoubled(button) {
    }
    /// No double-click goes anywhere here, so no release is owed a click (`NavItemDelegate.owesClick`).
    function owesClick(mouse) {
        return false
    }
    /// No second gesture here, so a press on it is one elsewhere (`NavItemDelegate.startPress` / `endPress`), and
    /// none leads.
    function startPress(leads) {
        return false
    }
    function endPress() {
    }
    /// A facts line pressed, answered as the row's (`NavItemDelegate.followFact`) — with no press for the row's next
    /// click to be spaced from: the stand-in stands while its row is out of sight (scrolled off, or with no row), a
    /// line followed scrolls nothing (`SidebarRowGestures.followLine`), and a click on the stand-in is no click on the
    /// row (`rowPressed`), so no click on the row follows inside the interval.
    function followFact(to) {
        if (headPin.gestures !== null)
            headPin.gestures.followLine(headPin.factsKey, to.oid)
    }
    function gatherFacts() {
        const branch = headPin.branchesModel.headName
        // The rows' table (`NavFacts`), handed a BRANCHES row's worth of answers.
        const said = NavFacts.answers({
            "kindHint": "branch",
            "folder": false,
            "name": branch,
            "fullName": branch,
            "oid_hex": headPin.branchesModel.headOid,
            "change": "",
            "orig_path": "",
            "counts": headPin.branchesModel.headCounts,
            "sectionModel": headPin.branchesModel,
            "worktreesModel": headPin.worktreesModel,
            "branchesModel": headPin.branchesModel
        })
        headPin.factsUpstream = said.upstream
        headPin.factsGone = said.gone
        headPin.factsHeldBy = said.heldBy
        headPin.factsLines = NavFacts.lines("branch", said)
        // The name always opens: it is the copy that can be dragged away.
        headPin.factsName = said.name
        return headPin.factsName !== ""
    }
    /// `now` for a press going for the words, which skips the rest (`lineDragged`).
    function askFacts(at, now) {
        if (headPin.opensFacts && headPin.gestures !== null && headPin.gatherFacts())
            headPin.gestures.openFacts(headPin.factsKey, at, headPin, now === true, headPin.branchesModel,
                                       headPin.branchesModel.headName)
    }
    function dropFacts() {
        if (headPin.gestures !== null)
            headPin.gestures.closeFacts(headPin.factsKey, headPin.slid)
    }
    /// For the runs (_PGG_AUTO_ACT=nav-open `head:…`): what is open, and the lines. Empty / null while closed, so the
    /// sections can ask it first.
    function openWords() {
        return headPin.factsOpen
            ? headPin.branchesModel.headName + " local= track="
              + headPin.branchesModel.headCounts.ahead + "/" + headPin.branchesModel.headCounts.behind
              + " held=" + headPin.factsHeldBy
              + " up=" + headPin.factsUpstream + " gone=" + headPin.factsGone
            : ""
    }
    function openFactsItem() {
        return headPin.factsOpen ? pinFacts.item : null
    }
    /// Whether all of it, facts included, is inside the list (as `NavList.openShown`). Only the seated case can
    /// overflow, but every case is read so a break shows.
    function openShown() {
        return headPin.y >= 0 && headPin.y + headPin.height <= headPin.viewHeight
    }
    // The hand arriving asks for the facts and leaving lets them go; the panel's seat counts the rest and the beat
    // (`SidebarRowGestures.openSeat`). The run's stand-in asks from the stand-in's own middle.
    onLitChanged: {
        if (headPin.lit)
            headPin.askFacts(headPin.handOn ? headPin.paneHand.at
                                            : headPin.mapToItem(null, Qt.point(headPin.width / 2, Theme.rowHeight / 2)))
        else
            headPin.dropFacts()
    }
    onFactsOpenChanged: if (headPin.factsOpen) headPin.gatherFacts()
    // The facts, inside the stand-in under its line (`NavRowFacts`); on the bottom edge the whole grows upward.
    Loader {
        id: pinFacts
        active: headPin.factsOpen
        visible: pinFacts.active
        // Seated off the row height, as a row seats its lines (`NavItemDelegate`).
        anchors.top: parent.top
        anchors.topMargin: Theme.rowHeight + headPin.nameOverflow
        // Wider than the row's columns either side, given back inside (`NavColumns.factsReach`).
        anchors.left: parent.left
        anchors.leftMargin: NavColumns.rowAt(headPin.branchesModel.headDepth, headPin.leadRoom) - NavColumns.factsReach
        anchors.right: parent.right
        anchors.rightMargin: Theme.navBarGutter - NavColumns.factsReach
        height: pinFacts.item ? pinFacts.item.implicitHeight : 0
        sourceComponent: NavRowFacts {
            row: headPin
            lines: headPin.factsLines
        }
    }

    // Hairline on the side the rows pass under: the top while riding the bottom edge, the foot otherwise.
    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        y: headPin.rowBelow && !headPin.rowAbove ? 0 : parent.height - height
        height: Theme.borderWidth
        color: Theme.borderSubtle
    }
    /// A press that starts to move goes for the words: the facts open now, not after the rest, and the drag carries
    /// into the name — the row's own handlers (`NavItemDelegate.linePressed`), but for the release. Points are in this
    /// row's coordinates.
    function linePressed(position) {
        headRowMouse.pressFrom = position
        headRowMouse.handedOn = false
        if (pinFacts.item !== null)
            pinFacts.item.dropSweep()
        if (headPin.nameField !== null)
            headPin.nameField.deselect()
    }
    function lineDragged(position) {
        if (!headPin.opensFacts || !headRowMouse.pressed)
            return
        if (!headRowMouse.handedOn
                && Math.abs(position.x - headRowMouse.pressFrom.x) < Qt.styleHints.startDragDistance
                && Math.abs(position.y - headRowMouse.pressFrom.y) < Qt.styleHints.startDragDistance)
            return
        if (!headRowMouse.handedOn) {
            if (!headPin.factsOpen)
                headPin.askFacts(headPin.mapToItem(null, position), true)
            if (headPin.nameField === null)
                return
            headPin.nameField.anchorFrom(headPin, headRowMouse.pressFrom)
            headRowMouse.handedOn = true
        }
        headPin.nameField.extendFrom(headPin, position)
    }
    /// A drag that took the name away is not a click — the reader was copying (`NavRowFacts.handClicked`).
    function lineClicked() {
        if (headPin.nameField !== null && headPin.nameField.selected !== "")
            return
        headPin.rowPressed(Qt.LeftButton, Qt.NoModifier, 0)
    }
    MouseArea {
        id: headRowMouse
        anchors.fill: parent
        // Presses only: the hand is the panel's (`syncHand`).
        enabled: headPin.branchesModel.headOid !== ""
        /// Where the button went down, and whether this press has already been handed on to the lines below.
        property point pressFrom: Qt.point(0, 0)
        property bool handedOn: false
        // One line each into the stand-in's own functions, which runs enter
        // (verify-ui implement.md「注入はハンドラ本体そのものへ入れる」). No release handler: `lineDragged` reads `pressed`.
        onPressed: mouse => headPin.linePressed(Qt.point(mouse.x, mouse.y))
        onPositionChanged: mouse => headPin.lineDragged(Qt.point(mouse.x, mouse.y))
        onClicked: headPin.lineClicked()
    }
}
