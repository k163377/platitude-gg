pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude
import platitude.ui
import platitude.ui.face
import platitude.ui.words

// Commit-graph row: [branch/tag chips][lanes + identicon node][subject] — fixed-width label and graph columns keep
// subjects aligned.
Item {
    id: rowItem
    required property int index
    required property string oid_hex
    required property string author
    required property double author_time
    required property string subject
    /// Everything after the subject, minus the co-author trailers. Only the hover card reads it, but an undeclared role
    /// arrives as `undefined` and stops whatever reads it mid-way.
    required property string body
    required property int node_lane
    required property int node_color
    required property int avatar
    /// A picture this author was given, or empty for the generated pattern. Resolved in Rust onto the row
    /// (models::graph).
    required property string avatar_url
    /// The `Co-authored-by` records (`{name, email, face}`); the first one badges the node (GraphLaneCell), and the
    /// hover card names the rest.
    required property var co_authors
    /// The lane segments the cell draws (`{kind, lane, color, dashed}` — `encode::Lanes`).
    required property var geometry
    /// The chips the row carries (`{kind, name, isHead, hasRemote, hasPr, here, held, locked, home, remote, key}` —
    /// `encode::Chips`), in the order the front card reads them: HEAD → local → remote → tag.
    required property var labels
    required property string stash_ref
    /// The find bar's line is somewhere in this row (platitude-core::find decides; the model marks it). Only ever true
    /// while a search is on.
    required property bool matched
    // Dimmed because the search passed this row over, and still as available as any other (デザイン規約 §暗く落とした段)
    // — and the same look while the discard log's entry is on the graph and this row is not one it would bring back:
    // the other rows give way, the entry's own are drawn as they would stand (`platitude_core::discards`). Those are
    // not as available: a left press reads them, and no menu, move or rename answers (`askMenu`, `lead`).
    // Everything on the row goes down — chips, lanes, the node's face, the message — and the lanes row by row (user
    // decision — ask before changing): a lane through a match stays bright on that row only, so hits show along the
    // line too; lanes left whole would leave only the lines between sparse hits standing out. The steps of brightness
    // from row to row are the accepted price. The face goes darker, not see-through (`GraphLaneCell`): a translucent
    // face lets the lanes run across it. HEAD's stand-in dims as its row does (`GraphHeadPin.dimmed`), and lanes that
    // fade out of a row start at that row's strength (`GraphHeadPin`, `GraphTailFooter`).
    readonly property bool dimmed: rowItem.ListView.view
        ? (rowItem.ListView.view.findOn && !rowItem.matched) || rowItem.passedOver
        : false
    // **`provisionalRevision` is touched on purpose**, for the reason `carriedRevision` is below.
    readonly property bool passedOver: {
        const view = rowItem.ListView.view
        if (!view || !view.model || !view.model.provisionalOn)
            return false
        view.model.provisionalRevision
        return !view.model.provisionalAt(rowItem.index)
    }
    // The discard log's entry is on the graph, whichever row this is.
    readonly property bool entryOn: {
        const view = rowItem.ListView.view
        return !!(view && view.model && view.model.provisionalOn)
    }
    // This row is one the discard log's entry would bring back: its mark is ringed dashed (`GraphLaneCell`). Ringed at
    // the mark, not boxed with its run: the rows it brings back stand where their dates put them, other rows between.
    readonly property bool provisionalRow: rowItem.entryOn && !rowItem.passedOver
    // The discard log's entry is a stash dropped, and this is it: drawn as a stash row is. The revision is touched for
    // the same reason.
    readonly property bool asStash: {
        const view = rowItem.ListView.view
        if (!view || !view.model || !view.model.provisionalOn)
            return false
        view.model.provisionalRevision
        return view.model.provisionalStashAt(rowItem.index)
    }

    width: ListView.view.width
    height: Theme.graphRowHeight

    /// This row is one of the commits being held (デザイン規約 §複数のコミットを選ぶ). **A non-empty choice is the whole
    /// highlight**; with nothing held, the current item — the worktree's row, where a person lands — is. So is it while
    /// a held arrow runs past rows it does not read (`GraphList.stepsUnread`): the choice moves only with a read, and
    /// the highlight runs ahead of it (規約 §矢印で履歴を辿る).
    readonly property bool selected: rowItem.ListView.view && rowItem.ListView.view.chosenCount > 0
                                     && !rowItem.ListView.view.stepsUnread
        ? rowItem.ListView.view.chosenOids[rowItem.oid_hex] === true
        : rowItem.ListView.isCurrentItem
    // The top row's highlight and hit area bleed over the list's top margin: hovering or selecting the first commit
    // shows one unbroken band level with the neighbouring header bands.
    readonly property real topBleed: index === 0 && ListView.view ? ListView.view.topMargin : 0
    // A row of uncommitted work — this window's or another worktree's — names no commit, so its id is empty (the
    // bridge's word for none). Whose it is the model keeps (`carriedAt` below, `GraphModel.keyAt`). **Empty is the
    // list's word for none too** (`namingOid`, `askOid`): what is asked about a commit asks
    // `isWip` first, or every such row is the one named while nothing is.
    readonly property bool isWip: oid_hex === ""
    // The discard log's entry is a copy of thrown-away work, and this is it: drawn as an uncommitted row is — the ring,
    // the words. A left press reads the commit it is; nothing else takes it (`movable`, `menuShut`).
    // `provisionalRevision` is touched for the reason `carriedRevision` is below.
    readonly property bool asUncommitted: {
        const view = rowItem.ListView.view
        if (rowItem.isWip || !view || !view.model || !view.model.provisionalOn)
            return rowItem.isWip
        view.model.provisionalRevision
        return view.model.provisionalWipAt(rowItem.index)
    }
    // **Whose uncommitted row this is** — no such row names a commit, so it is asked of the model by row. Empty on
    // every commit and on this window's own row.
    //
    // The worktree's row as the model holds it (`GraphModel.carriedAt`), undefined on every other row.
    // **`carriedRevision` is touched on purpose**: a slot call is not made again when the map behind it is rewritten,
    // so without the dependency a row spliced into a rebuilt graph keeps the answer for whatever stood at its index
    // before.
    readonly property var carriedRow: {
        const view = rowItem.ListView.view
        if (!rowItem.isWip || !view || !view.model)
            return undefined
        view.model.carriedRevision
        return view.model.carriedAt(rowItem.index)
    }
    // A row about a worktree this tab does not stand in. **It selects like any other row and opens that worktree
    // read-only** (`leftClick`) — the only tree this tab can write is the one it stands in (`RepoPage.wipWritable`);
    // that worktree's files are staged and committed by standing in it, where the double-click takes the tab
    // (デザイン規約 §別の worktree を読む).
    readonly property bool carried: rowItem.carriedRow !== undefined
    // Its six tallies (`{added, modified, deleted, renamed, copied, conflicted}`) ride its record (`tally`).
    // The six counts an uncommitted row shows: another worktree's off its row, this window's off the view.
    readonly property var shownTally: {
        if (rowItem.carried && rowItem.carriedRow.tally)
            return rowItem.carriedRow.tally
        const view = rowItem.ListView.view
        if (!view)
            return { "added": 0, "modified": 0, "deleted": 0, "renamed": 0, "copied": 0, "conflicted": 0 }
        return { "added": view.wipAdded, "modified": view.wipModified, "deleted": view.wipDeleted,
                 "renamed": view.wipRenamed, "copied": view.wipCopied, "conflicted": view.wipConflicted }
    }
    // A chip the window has already said is gone is left out (`encode::chips_shown`): the row still carries it until
    // the walk that follows the delete lands (デザイン規約 §消す操作は先に画面から消す).
    readonly property var goneChips:
        rowItem.ListView.view && rowItem.ListView.view.model ? rowItem.ListView.view.model.goneChips : []
    readonly property var labelRecords: GitFacts.chipsShown(labels, rowItem.goneChips)
    /// What the chip says, every field of every name. The records come as a fresh array whenever the roles or the gone
    /// set are told again — a reread tells every row, changed or not — and a `string` notifies only when it differs.
    readonly property string chipSays: JSON.stringify(rowItem.labelRecords)
    // The chips a double-click can move to (`primaryChip`).
    readonly property var branchRecords: labelRecords.filter(chip => GitFacts.namesBranch(chip.kind))
    // Whether this row is somewhere HEAD could stand: the worktree row is not a commit, and a stash sits on no
    // branch's history — a dropped one and a copy of thrown-away work the log shows neither.
    readonly property bool movable: !rowItem.asUncommitted && rowItem.stash_ref === "" && !rowItem.asStash
    // The commit the worktree is standing on, detached or not — the row number the model settled
    // (`models::graph::head`).
    readonly property bool isHead: rowItem.ListView.view ? rowItem.ListView.view.headRow === rowItem.index : false
    // Where a double-click on this row goes: the branch chip's own first record, so what is on screen is what is moved
    // to. With no branch shown and a worktree on no branch the name drawn (`nameChip`), that record: the tab goes and
    // stands in that worktree, which switches to a new branch under its folder's name, asked for in the bar over the
    // graph only where that name is turned down (`WorktreeBranchFlow` — as that worktree's row in the chip's card,
    // `RefListPopup.leadsNowhere`). Null means the row shows neither, which is the offer to put a branch there, asked
    // in the bar over the graph (`CommitBranchFlow`) — and on a commit the discard log's entry draws, whatever names it
    // carries: the offer stands, no move does.
    readonly property var primaryChip: {
        if (!rowItem.movable || rowItem.entryOn)
            return null
        if (rowItem.branchRecords.length > 0)
            return rowItem.branchRecords[0]
        return rowItem.nameChip !== null && rowItem.nameChip.kind === "worktree" ? rowItem.nameChip : null
    }
    // **The name this row draws**: the chip's first record, whatever kind. The spaced second click renames it and a
    // right-click aims the menu's cards at it — one answer, so the row cannot rename one name and offer another.
    // **Not `primaryChip`**: a tag leads nowhere but can still be renamed (デザイン規約 §左メニューの所作), and so can
    // the chip of a worktree with no branch, named by its folder — what that folder is called (`RepoPage.startRename`),
    // with its WORKTREE card and its `worktree remove`, though its folder is no ref to move to (the double-click offers
    // a branch under its name instead — `primaryChip`). The detached HEAD names nothing, so it answers null.
    // While the discard log's entry is on the graph neither reaches it (`GraphList.noteClick`, `RepoPage.openRowMenu`).
    readonly property var nameChip:
        rowItem.labelRecords.length > 0 && GitFacts.namedKind(rowItem.labelRecords[0].kind) !== ""
            ? rowItem.labelRecords[0] : null
    // The chip, sheets and all — what the card it unfolds into stands on (`GraphRowChips.chipItem`).
    readonly property alias chipItem: chipColumn.chipItem
    // The mark the chip wears while a second click waits out its window, as drawn (_PGG_AUTO_ACT=graph-reclick-mark).
    readonly property alias chipWaiting: chipColumn.chipWaiting
    // What the name box on this row came out to (see the column — a headless run reads it off here).
    readonly property alias nameBoxX: chipColumn.nameBoxX
    readonly property alias nameBoxWidth: chipColumn.nameBoxWidth
    readonly property alias nameBoxPlaceholder: chipColumn.nameBoxPlaceholder
    readonly property alias nameBoxSelected: chipColumn.nameBoxSelected
    /// The row's press area — automation-only exposure, like `GraphPane.view`: a run asks it where along the row a
    /// press lands while a name box stands (_PGG_AUTO_ACT=graph-rename-fit).
    readonly property alias pressArea: rowMouse
    /// Automation: the boundaries' lines this row draws over its highlight ground, `null` while it draws none
    /// (_PGG_AUTO_ACT=graph-divider).
    readonly property var groundLines: lineSeat.item
    // This row's chip column is a name box right now.
    readonly property bool naming: rowItem.ListView.view && !rowItem.isWip
                                   ? rowItem.ListView.view.namingOid === rowItem.oid_hex : false
    // The standing question is about this row. Its words are on the bar above the graph; the row answers "which one"
    // and nothing else, while those words are on screen (`GraphList.askShown`).
    readonly property bool marked: rowItem.ListView.view && !rowItem.isWip
                                   ? rowItem.ListView.view.askShown && rowItem.ListView.view.askOid === rowItem.oid_hex
                                   : false
    /// The three grounds below as they add up over the pane's (`Qt.tint` folds a wash over what is under it): what the
    /// lanes sink into at the column's edge (`GraphLaneCell.ground`). Change a ground there, change it here.
    readonly property color laneGround: {
        const picked = rowItem.selected ? Theme.bgSelected : Theme.bgSurface
        const lit = rowItem.lit && !rowItem.selected ? Qt.tint(picked, Theme.bgHover) : picked
        return rowItem.marked ? Qt.tint(lit, Theme.bgHover) : lit
    }

    Rectangle {
        anchors.fill: parent
        anchors.topMargin: -rowItem.topBleed
        color: Theme.bgSelected
        visible: rowItem.selected
    }
    Rectangle {
        anchors.fill: parent
        anchors.topMargin: -rowItem.topBleed
        color: Theme.bgHover
        visible: rowItem.lit && !rowItem.selected
    }
    // The row the standing question is about: the tone of the bar, run down the edge the rows begin at.
    Rectangle {
        anchors.fill: parent
        anchors.topMargin: -rowItem.topBleed
        color: Theme.bgHover
        visible: rowItem.marked
        Rectangle {
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            width: Metrics.laneStroke
            color: rowItem.ListView.view ? rowItem.ListView.view.askTone : Theme.warning
        }
    }
    // The column boundaries' lines again, over the grounds above and under the ink below (`GraphDividerLines`): the
    // pane's run under the list, where the selection's ground cuts them and the washes tint them. Built only while a
    // boundary has the hand and this row wears a ground.
    Loader {
        id: lineSeat
        y: -rowItem.topBleed
        width: rowItem.width
        height: rowItem.height + rowItem.topBleed
        active: (rowItem.selected || rowItem.lit || rowItem.marked)
                && !!rowItem.ListView.view && rowItem.ListView.view.dividers.lineWanted
        sourceComponent: GraphDividerLines {
            dividers: rowItem.ListView.view.dividers
        }
    }

    // A row back from the reuse pool redraws even when no role differs: it holds the picture it was left with, and the
    // graph may have grown a lane meanwhile. The attached `ListView` exists only on the delegate's root, hence here.
    // It is another row, too, which the hand never walked to: it reads the hand afresh (`syncHand`).
    ListView.onReused: {
        rowItem.pooled = false
        rowItem.pointerRowX = -1
        laneCell.loadFace()
        laneCell.repaintLanes()
    }
    /// The view has put this delegate in its pool. A pooled delegate stays `visible` where its row last stood — the
    /// view only stops drawing it — so it reads no hand, moves no rows, and what it asked for is not alive.
    property bool pooled: false

    readonly property real labelsW: ListView.view ? ListView.view.labelWidth : 0
    /// What a worktree's uncommitted row may spend on its words and name (only that row reads it). **Measured off the
    /// row and the view's column widths, not off the message column**: a layout handed more than its cell holds grows
    /// past the pane, so a ceiling read off that column moves out of the way of what it caps. **Every term of the
    /// message column is in it**, as in `GraphPane.subjectTextX`: move one of those and this moves too.
    readonly property real wipRoom:
        rowItem.width - rowItem.labelsW - (ListView.view ? ListView.view.graphColWidth : 0)
        - 2 * Theme.spaceSm - 2 * Theme.borderWidth - 5 * Theme.spaceXs - tallySeat.implicitWidth
    /// What is left of that for the worktree's name. **The dash and the mark are measured where they are drawn**
    /// (`furnitureW`), never written down: the dash's width is the font's, the mark's seat its `wordCell` (デザイン規約
    /// §アイコンの席 の修飾).
    /// **The words never cut**, so the whole overrun is the name's: losing their end, the row would no longer say what
    /// row it is. The tallies stand right after the cut name, and the pane the row opens has the name whole.
    readonly property real carriedNameMax:
        rowItem.wipRoom - wordsCut.implicitWidth
        - (carriedSeat.item ? carriedSeat.item.furnitureW : 0)

    RowLayout {
        anchors.fill: parent
        spacing: 0

        GraphRowChips {
            id: chipColumn
            Layout.preferredWidth: rowItem.labelsW
            Layout.fillHeight: true
            opacity: rowItem.dimmed ? Metrics.dimFade : 1
            records: rowItem.labelRecords
            columnWidth: rowItem.labelsW
            waiting: rowItem.renameArmed
            listOpen: rowItem.listOnThisChip
            naming: rowItem.naming
            namingMode: rowItem.ListView.view ? rowItem.ListView.view.namingMode : "tag"
            namingKind: rowItem.ListView.view ? rowItem.ListView.view.namingKind : ""
            namingOpenedWith: rowItem.ListView.view ? rowItem.ListView.view.namingOpenedWith : ""
            list: rowItem.ListView.view
            // The row's far edge less the cards' cap (デザイン規約 §メニュー); the column stands at the row's left.
            boxReach: rowItem.width - Theme.spaceXxl
            // Only the row holding the box can be refused: the answer is about what is typed, and one row is typed in.
            namingRefused: rowItem.naming && rowItem.ListView.view
                           ? rowItem.ListView.view.namingRefused : false
            namingRefusedWhy: rowItem.ListView.view ? rowItem.ListView.view.namingRefusedWhy : ""
            namingRefusedMark: rowItem.ListView.view ? rowItem.ListView.view.namingRefusedMark : ""
            namingRefusedMarks: rowItem.ListView.view ? rowItem.ListView.view.namingRefusedMarks : []
            onNamingSubmitted: name => rowItem.ListView.view.namingSubmitted(
                rowItem.oid_hex, name, rowItem.ListView.view.namingMode)
            onNamingEdited: text => rowItem.ListView.view.namingText = text
            onNamingCancelled: rowItem.ListView.view.namingCancelled()
        }

        GraphLaneCell {
            id: laneCell
            Layout.preferredWidth: rowItem.ListView.view ? rowItem.ListView.view.graphColWidth : 0
            Layout.fillHeight: true
            xOffset: rowItem.ListView.view ? rowItem.ListView.view.graphXOffset : 0
            fullWidth: rowItem.ListView.view ? rowItem.ListView.view.graphFullWidth : 0
            geometry: rowItem.geometry
            nodeLane: rowItem.node_lane
            coAuthors: rowItem.co_authors
            avatar: rowItem.avatar
            avatarUrl: rowItem.avatar_url
            isWip: rowItem.asUncommitted
            // Any word draws the stash's mark; a dropped stash is in no list, so it has no `stash_ref` to give.
            stashRef: rowItem.asStash ? "stash" : rowItem.stash_ref
            provisional: rowItem.provisionalRow
            dimmed: rowItem.dimmed
            ground: rowItem.laneGround
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            // Where the message stops: the pane's own inset (デザイン規約 §余白); the bar's thumb reaches further in,
            // thin enough to read the tail through (user decision — ask before changing). The graph wears the floating
            // bar: a left-set text whose cut tail alone reaches the edge can sit under a see-through thumb. The inset
            // stays all the same: the `…` is held to the column's right edge, so every row inks up to it, and run to
            // the inner edge every row's `…` would stick to the next pane's frame line. Read by `GraphHeadPin` too.
            Layout.rightMargin: Theme.spaceXs
            spacing: Theme.spaceXs
            // The tick goes with the message: it stands in the subject column, this row's alone.
            opacity: rowItem.dimmed ? Metrics.dimFade : 1
            // The tick in the commit's lane color. Its margin, its width and the layout's spacing are what
            // `GraphPane.subjectTextX` adds up (the find bar's cap is measured from there): change one, change both.
            Rectangle {
                Layout.leftMargin: Theme.spaceSm
                implicitWidth: 2 * Theme.borderWidth
                implicitHeight: Theme.iconMd
                radius: Theme.borderWidth
                color: Theme.graphLane[rowItem.node_color % Theme.graphLane.length]
            }
            // The message, cut at its end with the `…` held to the column's right edge (デザイン規約 §寸法). **The
            // stand-in cuts at the same x** (`GraphHeadPin`), so a message keeps its length when its row steps aside.
            CutName {
                id: wordsCut
                // The uncommitted row's words keep their own width, so the counts sit right after them and read as
                // part of the same sentence.
                // The thrown-away copy has no counts after its words, so its words fill as a commit's do.
                Layout.fillWidth: !rowItem.isWip
                cutAt: "end"
                // No total — the tallies add up to it, and a row says a thing once. The same words whosever tree it
                // is; whose comes after them, in the seat below.
                // A clean `edit` stop shows this row with nothing in it (`rebase-edit-stop`; the right pane reads
                // `UNCOMMITTED CHANGES (0)` over an empty list): the words name what is not there. Kept so — the exit
                // card at the foot of the same pane explains the stop. The row itself must stay (the exit card hangs
                // under it, and goes with it); a fix changes these words, not the seat.
                text: rowItem.asUncommitted ? qsTr("Uncommitted changes") : rowItem.subject
                pixelSize: Theme.fontMd
                // HEAD's commit writes its message in `textLink`, as the stand-in does while this row is scrolled off
                // (`GraphHeadPin`, `GraphList.headRow`) — one rule, so nothing changes as it steps aside.
                color: rowItem.asUncommitted ? Theme.textSecondary
                       : rowItem.isHead ? Theme.textLink
                       : Theme.textPrimary
            }
            // Whose tree the words are about, on the rows about somebody else's: a dash, the tree mark, the name
            // (user decision — デザイン規約 §未コミット行が名乗るもの). **No chip** (core hands the worktree on
            // `row.carried` alone): the chip column holds ref names and a worktree is none — 規約 §ref の種別's
            // "another worktree only says it stands there" is about commit rows, and this row is no commit.
            // Headless `carried-stand <name> --preset carried`.
            //
            // Built only on the rows that wear it: a canvas per graph row is heap the rows are measured by
            // (rules-refs/app-ui.md「行のデリゲートが見せない部品は消す」).
            Loader {
                id: carriedSeat
                active: rowItem.carried
                visible: rowItem.carried
                sourceComponent: RowLayout {
                    // On the words' baseline (rules-refs/app-ui.md「`CardText` を語と同じ行に置く所は、ベースラインを
                    // 揃える」): the dash and the name hang from the top, the higher word coming down
                    // (`WordFace.baselineDrop`), and the pair stands where the words' baseline puts it — read off the
                    // words, as the layout centres the seat and the words each on its own box.
                    y: Math.round(wordsCut.y + wordsCut.baselineOffset - carriedSeat.y)
                       - Math.max(carriedDash.baselineOffset, carriedRun.baselineOffset)
                    spacing: Theme.spaceXs
                    /// The dash and the mark, for `carriedNameMax`.
                    readonly property real furnitureW:
                        carriedDash.implicitWidth + Theme.spaceXs + carriedRun.markCell
                    // The dash stays a character — it draws the same length in the same place on both OSes
                    // (規約 §寸法「字で出ていた記号は 5 種」).
                    Label {
                        id: carriedDash
                        text: "—"
                        font.pixelSize: Theme.fontMd
                        color: Theme.textSecondary
                        Layout.alignment: Qt.AlignTop
                        Layout.topMargin: WordFace.baselineDrop(carriedDash.baselineOffset, carriedRun.baselineOffset)
                    }
                    // As code behind its mark (`NameRun`), cut in the middle as this worktree's name is everywhere
                    // (規約 §別の worktree を読む), a step down with the words it follows (`Words.nameInk`; user
                    // decision — 規約 §ref の種別「補足の行では名前も 1 段落とす」).
                    NameRun {
                        id: carriedRun
                        Layout.maximumWidth: carriedRun.markCell + rowItem.carriedNameMax
                        Layout.alignment: Qt.AlignTop
                        Layout.topMargin: WordFace.baselineDrop(carriedRun.baselineOffset, carriedDash.baselineOffset)
                        name: rowItem.carried ? rowItem.carriedRow.name : ""
                        // The repository's own worktree wears the house, as its WORKTREES row does
                        // (規約 §ref の種別「名前の印」).
                        kind: rowItem.carried && rowItem.carriedRow.home ? "home" : "tree"
                        pixelSize: Theme.fontMd
                        color: Words.nameInk(wordsCut.color)
                    }
                }
            }
            // **Built on the uncommitted row alone**, for the reason `carriedSeat` is. Invisible while inactive too: a
            // layout skips only invisible items, and an empty loader would still take the spacing. A nested layout
            // fills its width by default, so a tally left standing would take width from a commit row with all six
            // counts 0 and nothing drawn.
            Loader {
                id: tallySeat
                active: rowItem.isWip
                visible: rowItem.isWip
                Layout.leftMargin: Theme.spaceSm
                sourceComponent: WipTallyRow {
                    added: rowItem.shownTally.added
                    modified: rowItem.shownTally.modified
                    deleted: rowItem.shownTally.deleted
                    renamed: rowItem.shownTally.renamed
                    copied: rowItem.shownTally.copied
                    conflicted: rowItem.shownTally.conflicted
                }
            }
            Item {
                visible: rowItem.isWip
                Layout.fillWidth: true
            }
        }
    }

    // The box carries on from wherever the last delegate to hold it left off — including a fresh one, when the row is
    // scrolled back into view mid-name.
    onNamingChanged: rowItem.takeNamingFocus()
    Component.onCompleted: rowItem.takeNamingFocus()
    function takeNamingFocus() {
        if (!rowItem.naming || !rowItem.ListView.view)
            return
        chipColumn.takeNamingFocus(rowItem.ListView.view.namingText)
    }

    // ---- what the pointer is on ------------------------------------------------------------------------------------
    //
    // **The row is divided once, at the chip column's edge**: the chip on one side, the commit on the other. Not at the
    // chip's frame, which stops where the name stops, so the margin a reader takes for "the branch" would answer with
    // the commit's card (デザイン規約 §hover のツールチップ「開けるのは的、保つのはその的が属する区画」).
    //
    // The row keeps no timer (the rest and the beat are the host's seats) and no copy of what the page holds: whether
    // the list stands on this chip is read back (`listOnThisChip`) — a `chipHeld` here would be a second truth. Nor
    // does the column say which chip (`GraphRowChips.hasChip` only). Headless `row-part` crosses this boundary;
    // `ref-list` / `row-card` call the page's functions and do not.

    /// Where along the row the hand is, or -1 for "not on this row" — read off the pane's hand (`HandWatch`) each
    /// time it moves and each time the rows move under it. A row the graph brought under a still hand is the row
    /// under it, as Qt's hover says (`tst_hoverunderstillhand.qml`); what it asks for waits on its seat for the hand
    /// (デザイン規約 §hover のツールチップ「手が動いていない所へ来た行は開かない」). A headless run writes it too
    /// (`pointerCrossed`).
    property real pointerRowX: -1
    readonly property HandWatch hand: rowItem.ListView.view ? rowItem.ListView.view.hand : null
    // Every move is one read per row: the hand's place is written before the count moves (`HandWatch.stir`). So is
    // the rows moving under it (`HandWatch.shifts`): the wash goes to the row under the hand as Qt's own lists hand
    // their hover on with a scroll (`QAbstractItemView::verticalScrollbarValueChanged`) — the wash is no judgement,
    // and the seats hold the asks until the hand moves (`HoverSeat.stillHeld`).
    readonly property int handMoves: rowItem.hand !== null ? rowItem.hand.moves : 0
    onHandMovesChanged: rowItem.syncHand()
    readonly property int handShifts: rowItem.hand !== null ? rowItem.hand.shifts : 0
    onHandShiftsChanged: rowItem.syncHand()
    // The row's place in the list changed with the list where it was — a pooled delegate put at another row's place,
    // one built as the rows grow and laid out: the rows moved under the hand, as a scroll is, and the hand is told so
    // (`HandWatch.rowsMoved`) by the row that had the hand or has it now. A hold already on is re-anchored, no more.
    onYChanged: rowItem.placeMoved()
    function placeMoved() {
        const hand = rowItem.hand
        if (hand === null || !rowItem.visible || rowItem.pooled)
            return
        // Moved to a place outside the list's own box — a row kept built past its edge, the current row among them,
        // which a reread puts at its new place as the selection follows its commit: under no hand, and nothing hangs
        // off it there. A row moving in is told by its new place. The view putting itself back over its rows after a
        // reread is the pane's to tell (`GraphList.keepingRows`).
        const view = rowItem.ListView.view
        if (view && view.keepingRows)
            return
        if (view) {
            const top = rowItem.mapToItem(view, Qt.point(0, 0)).y
            if (top + rowItem.height <= 0 || top >= view.height)
                return
        }
        // A row a reread's layout moved (`GraphList.rereading`) moved as the reread's.
        const disturbed = view !== null && view !== undefined && view.rereading === true
        // A hand the rows cannot hear — in a card over them, under a menu, elsewhere — is told all the same: what
        // hangs off the rows goes with them, and a hand in a card is held from the first place heard.
        if (!hand.known) {
            hand.rowsMoved(disturbed)
            return
        }
        const p = rowItem.mapFromItem(null, hand.at)
        const over = p.x >= 0 && p.y >= 0 && p.x < rowItem.width && p.y < rowItem.height
        if (over !== (rowItem.pointerRowX >= 0))
            hand.rowsMoved(disturbed)
    }
    function syncHand() {
        const view = rowItem.ListView.view
        const hand = rowItem.hand
        if (!view || hand === null || !hand.known || !rowItem.visible || rowItem.pooled || view.shieldAt(hand.at)) {
            rowItem.pointerRowX = -1
            return
        }
        // Inside the list's own box: a row kept built past its edge (`cacheBuffer`) lies under the pane's margins
        // and the footer, where it is drawn not at all.
        const v = view.mapFromItem(null, hand.at)
        if (v.x < 0 || v.y < 0 || v.x >= view.width || v.y >= view.height) {
            rowItem.pointerRowX = -1
            return
        }
        const p = rowMouse.mapFromItem(null, hand.at)
        rowItem.pointerRowX = rowMouse.rowMask.contains(p) ? p.x : -1
    }
    /// Which half of the row a point along it falls in: `chip`, `row`, or `""` for neither.
    function partAt(px) {
        if (px < 0)
            return ""
        if (chipColumn.hasChip && px < rowItem.labelsW)
            return "chip"
        // The column is the name box's while one stands, wherever along it the box ends: the room beside a box as
        // short as its name is where the chip was, and a rest there opens nothing over what is being typed.
        if (rowItem.naming && px < rowItem.labelsW)
            return ""
        // The WIP row is not a commit: it has no card and no menu (規約 §hover のツールチップ / §グラフ行の右クリック).
        return rowItem.isWip ? "" : "row"
    }
    readonly property string pointedPart: rowItem.partAt(rowItem.pointerRowX)
    /// What this row's chip's list and this row's card answer to (`RowHoverHost.chipKey` / `pointRow`): the commit,
    /// and which surface — a row's chip, the graph's card. **By the commit**: delegates travel, and a row that
    /// scrolled into this one's place is not the row the card is of.
    readonly property string chipKey: "chip:" + rowItem.oid_hex + ":row"
    readonly property string cardKey: "card:graph:" + rowItem.oid_hex
    /// The open list is this row's chip's, and the card out is of this row's own commit — read back from the page,
    /// which owns both.
    readonly property bool listOnThisChip:
        rowItem.ListView.view ? rowItem.ListView.view.listKey === rowItem.chipKey : false
    readonly property bool cardOnThisRow: rowItem.ListView.view && !rowItem.isWip
                                          ? rowItem.ListView.view.cardKey === rowItem.cardKey : false
    /// The row wears the hover band while the hand is on it and while what it opened stands — both popups take the
    /// pointer off the row (`RowHoverHost`). The hand is the pane's reading (`pointerRowX`): a row the graph brought
    /// under a still hand wears it too, and opens nothing until the hand moves (`HandWatch.stillHeld`).
    readonly property bool lit: rowItem.pointerRowX >= 0 || rowItem.cardOnThisRow || rowItem.listOnThisChip

    // **The chip's list opens at once; the row's card opens on a rest** (規約 §hover のツールチップ「展開は即時に開く」
    // 「補足は待ってから開く」), and only one of the two is ever out (「1 つのポインタが開けるものは 1 つ」). Both are the
    // page's host's to decide (`RowHoverHost`, one seat each): this row only says where the hand is. Whatever the
    // pointer has left is told at once — the beat is the host's, for walking into what is open, not out of it.
    onPointedPartChanged: rowItem.settlePointed()
    function settlePointed() {
        const view = rowItem.ListView.view
        if (!view)
            return
        // Named by the chip and the commit: only the one the list stands on lets it go (`HoverSeat.unpoint`).
        if (rowItem.pointedPart !== "chip")
            view.chipCollapseRequested(rowItem.oid_hex, chipColumn.chipItem)
        if (rowItem.pointedPart !== "row")
            view.rowHoverRequested(rowItem, false)
        // Another worktree's row has no commit behind it: its card would come up empty, stamped `1970-01-01`
        // (規約 §hover のツールチップ「ツールチップが立つのは、足すものが在る的だけ」).
        if (rowItem.carried)
            return
        if (rowItem.pointedPart === "chip")
            view.chipExpandRequested(rowItem.oid_hex, rowItem.index,
                                     chipColumn.chipItem.records, chipColumn.chipItem)
        else if (rowItem.pointedPart === "row")
            view.rowHoverRequested(rowItem, true)
    }

    /// Whether this row is holding the wait the name box opens after, and whether a click landing now may still be
    /// counted as the other half of a double-click (on the safe side, `ReclickGesture.guarded`) — what a headless run
    /// reads to time its second click
    /// (_PGG_AUTO_ACT=graph-reclick). Both are the list's answer: this delegate is pooled when its row scrolls off.
    readonly property bool renameArmed:
        rowItem.ListView.view ? rowItem.ListView.view.renameArmed(rowItem.nameChip) : false
    readonly property bool clickGuarded: rowItem.ListView.view ? rowItem.ListView.view.clickGuarded : false
    /// A left press, as this row answers one — **at the press, not at the release**: answered at the release, the row
    /// sits unlit while the button is down. And a double-click is measured press to press (`presses::double`): the
    /// light answer (what is read) at the release and the heavy one (`switch`) at the press would make the light one
    /// the slower. Named so that a run with no pointer can press the row itself. **The node comes with the press**: one
    /// past the lane column's edge is brought on (`revealNode`), so what was clicked is there to see.
    function leftClick(modifiers) {
        const leads = rowItem.pickAtPress(modifiers)
        rowItem.revealNode()
        if (leads)
            rowItem.lead(modifiers)
    }
    /// The choice half of a press, without the node: the lane strip answers its press with this and brings the node on
    /// only at a release that did not travel — a press there may be a pan's grab (`GraphLanePan.releaseLanded`).
    /// Answers whether the press is the second press of a double-click the hand made that leads (`lead`) — answered at
    /// the press, as Qt's event after it would be, after what the press does as a click. **The caller leads last**,
    /// once all else the press does is done: another worktree's row brings that worktree's tab to the front, which
    /// takes this page down at once, and what the press did after it would run on parts gone.
    function pickAtPress(modifiers) {
        // The gesture is told of every press a row takes, whatever it does (`ReclickGesture.pressTaken`).
        const doubled = rowItem.ListView.view.pressTaken()
        // The second press of a double-click begun on something that stood over this row and went with the first
        // press (`ReclickGesture.hush`): it picks nothing, held or not, a commit's row or another worktree's.
        if (rowItem.ListView.view.hushesClick())
            return false
        const mods = modifiers === undefined ? Qt.NoModifier : modifiers
        // Another worktree's row: the page is handed the row number, since no uncommitted row names a commit
        // (`RepoPage.openWipFor`). A held modifier chooses nothing — these rows are not commits. It picks with every
        // press of its own, a double-click's second included.
        if (rowItem.carried) {
            rowItem.claimRow(Qt.NoModifier)
            return doubled
        }
        // **A click that is building a choice leaves the name alone**: the name box opens on two plain clicks spaced
        // apart (`ReclickGesture`), and a held Ctrl or Shift is picking commits — fed to `noteClick`, it would raise
        // a name box on the rows a range swept.
        if (mods & (Qt.ControlModifier | Qt.ShiftModifier)) {
            // And it ends one already waiting: coming back to this row later is a first click again.
            rowItem.ListView.view.dropRename()
            rowItem.claimRow(mods)
            return false
        }
        // The second press of a double-click belongs to the gesture: the first one already did what a press does.
        if (rowItem.ListView.view.noteClick(rowItem.oid_hex, rowItem.nameChip))
            rowItem.claimRow(Qt.NoModifier)
        return doubled
    }
    /// Sends the lanes sideways to this row's node when it lies past the lane column's edge
    /// (`GraphColumnMetrics.revealLane`).
    function revealNode() {
        rowItem.ListView.view.columns.revealLane(rowItem.node_lane)
    }
    /// A double-click event, as this row answers one — its own area's, and the lane column's strip over the list
    /// (`GraphLanePan`, which hands `modifiers` on) — and a run's double-click, which goes in here. **The hand's
    /// double-click was answered at its second press** (`pickAtPress`, on the hand's own reading): Qt's event after it,
    /// on Qt's reading, goes nowhere, and neither does a run's that comes as the rest of a gesture begun on the card or
    /// the stand-in that stood here (`ReclickGesture.answersDouble`). Returns whether it led anywhere. Headless:
    /// `graph-choose-dbl`.
    function doubleClick(modifiers) {
        if (!rowItem.ListView.view.answersDouble())
            return false
        return rowItem.lead(modifiers)
    }
    /// Where a double-click on this row leads, decided in one place for the row's own presses, the lane strip's and a
    /// run's. The chip's card refuses a held double-click the same way in its own rows (`RefListPopup`); the stand-in
    /// takes none at all (`GraphHeadPin`). Returns whether it led anywhere: the write behind it lands ticks later, so
    /// nothing on screen says at the press whether the row took the gesture.
    function lead(modifiers) {
        // **Another worktree's row stands this tab in that worktree** — the same door as the WORKTREES row
        // (`SidebarRowGestures.activateRow`), and where its files can be staged and committed.
        if (rowItem.carried && !rowItem.passedOver) {
            const path = rowItem.carriedRow.path
            if (path !== "")
                rowItem.ListView.view.carriedOpenRequested(path)
            return true
        }
        const mods = modifiers === undefined ? Qt.NoModifier : modifiers
        // **A held double-click is two selection presses** (デザイン規約 §複数のコミットを選ぶ). Qt reports the pair as a double
        // whatever is held, modifier included (the app's `presses::double`), so this is where they are told apart —
        // toggling a row out of a choice and back must not `switch` the worktree.
        if (mods & (Qt.ControlModifier | Qt.ShiftModifier))
            return false
        // The gesture was the double-click: the name box comes off its wait even on a row that leads nowhere.
        rowItem.ListView.view.dropRename()
        if (!rowItem.movable || rowItem.passedOver)
            return false
        rowItem.ListView.view.rowSwitchRequested(rowItem.oid_hex, rowItem.primaryChip)
        return true
    }
    /// A press here says where the keyboard is working (規約 §矢印で履歴を辿る); the list takes it, since the delegate
    /// is recycled when the row scrolls off. **The current item follows every press**, a held one's included: it is
    /// where the arrows resume. Where a Shift click measures its range from is the page's (`RepoPage.chosenAnchorOid`).
    function claimRow(modifiers) {
        rowItem.ListView.view.takeKeyboard()
        rowItem.ListView.view.currentIndex = rowItem.index
        rowItem.ListView.view.rowSelected(rowItem.oid_hex, rowItem.index,
                                          modifiers === undefined ? Qt.NoModifier : modifiers)
    }

    /// Whether a right-click on this row answers with nothing at all while the discard log's entry is on the graph
    /// (`GraphModel.provisionalMenuShutAt`).
    function menuShut() {
        const model = rowItem.ListView.view.model
        return model.provisionalOn === true && model.provisionalMenuShutAt(rowItem.index)
    }
    /// A right-click on this row, and the menu key on it (`GraphRowWalk.menuFromKeys`). The node comes on before the
    /// menu, as with a left press (`revealNode`): either click is on this commit.
    function askMenu() {
        // Not a press at all: the selection stays on what the right pane is reading of the entry.
        if (rowItem.menuShut())
            return
        rowItem.revealNode()
        // **Inside a choice of two the choice stands**: its menu holds what takes the pair, and the page falls back to
        // the one-commit menu where nothing does (デザイン規約 §複数のコミットを選ぶ). The keyboard still comes here.
        const view = rowItem.ListView.view
        if (rowItem.selected && view.chosenCount === 2) {
            view.takeKeyboard()
            view.currentIndex = rowItem.index
            view.choiceMenuRequested(rowItem.oid_hex, rowItem.index, rowItem.nameChip)
            return
        }
        // **Anywhere else a right-click takes the choice down to this row**: the menu acts on one commit, and several
        // left highlighted would offer to act on all of them (デザイン規約 §複数のコミットを選ぶ).
        rowItem.claimRow(Qt.NoModifier)
        // Another worktree's uncommitted row has a menu of its own: its door and its work brought here
        // (デザイン規約 §別の worktree を読む). Asked of the model by row, as the double-click does — no uncommitted row
        // names a commit.
        if (rowItem.carried) {
            const path = rowItem.carriedRow.path
            if (path !== "")
                view.carriedMenuRequested(path, rowItem.carriedRow.name)
            return
        }
        // This worktree's own uncommitted row is not a commit, so it has no menu (user decision — ask before changing):
        // this tree is where another's work is brought, and its own row has nothing to bring. **One menu wherever
        // along the row the press landed**: its rows are about this commit, the cards at its foot about `nameChip`
        // (デザイン規約 §グラフ行の右クリック) — unlike a rest, a right-click has nothing to divide (`partAt`).
        if (!rowItem.isWip)
            view.rowMenuRequested(rowItem.oid_hex, rowItem.nameChip)
    }

    MouseArea {
        id: rowMouse
        // While the name box is open this area leaves the box's own span out: it lies over everything in the row, the
        // box stands anywhere along its column and reaches into the lanes past it. Either side of the box is still the
        // row: an area starting at the box's right end would leave the room left of a right-set box taking neither
        // press nor hover. A mask is the whole of the hit test, so it says the area's own rectangle too; that it
        // splits the hover's in and out as well is Qt's, held by `tests/qml/tst_maskedrowbox.qml`. Headless
        // `graph-rename-fit`'s `hits=` asks this area where presses left of, over and right of the box land.
        readonly property QtObject rowMask: QtObject {
            function contains(point: point): bool {
                // The bottom edge is the next row's: a hand on the line between two rows is on one of them.
                if (point.x < 0 || point.y < 0 || point.x > rowMouse.width || point.y >= rowMouse.height)
                    return false
                const boxX = chipColumn.x + chipColumn.nameBoxX
                return !rowItem.naming || point.x < boxX || point.x >= boxX + chipColumn.nameBoxWidth
            }
        }
        anchors.fill: parent
        anchors.topMargin: -rowItem.topBleed
        containmentMask: rowMouse.rowMask
        // Presses only: the hand is read off the pane (`syncHand`); a hover-taking area here would take it from the
        // chips' own parts and from the pane's handler.
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        // **The row keeps the drag it is handed** (`tst_pressorder`): otherwise the list grabs at the drag distance and
        // cancels the press, so a click with a tremor chooses nothing and slides the history. A desktop list is read,
        // not flicked: the wheel and the bar move it (デザイン規約 §QML 実装ルール).
        preventStealing: true
        // **The left button is answered here**, at the press. The right one waits for its release, which is where
        // every platform opens a context menu.
        onPressed: mouse => {
            if (mouse.button === Qt.LeftButton)
                rowItem.leftClick(mouse.modifiers)
        }
        onClicked: mouse => {
            if (mouse.button === Qt.RightButton)
                rowItem.askMenu()
        }
        onDoubleClicked: mouse => {
            if (mouse.button !== Qt.LeftButton)
                return
            rowItem.doubleClick(mouse.modifiers)
        }
    }
    /// The hand came onto the row at `x`, or left it — what a headless run writes, where a hand's move is read
    /// (`syncHand`; verify-ui implement.md「注入はハンドラ本体そのものへ入れる」).
    ///
    /// **Every leave is answered**, the one the chip's own card causes included: the card is drawn over the chip and
    /// takes the hand off the pane, and to the row that leave is the same as a hand walking off to the pane's header,
    /// the left panel or out of the window — none of which is a row that would report the hand. Answered, the list is
    /// let go and stays only for the hand inside the card, which Qt hands it before this leave
    /// (`tst_graphhover.qml`); a hand coming back onto the chip column asks again and is held (`HoverSeat.point`).
    function pointerCrossed(inside, x) {
        rowItem.pointerRowX = inside ? x : -1
    }
    /// Where the hand is along the row, so the card opens under it rather than at the row's left edge.
    readonly property real pointerX: rowItem.pointerRowX

    // A pooled row is under no pointer: clearing it takes whatever was open down with it (`settlePointed`). So is a
    // row the graph's reread rewrote to another commit in place (`splice_notified`): the hand did not walk to that
    // one, and what the old one had out goes (デザイン規約 §hover のツールチップ「的が手の下で動けば hover は外れ、出した
    // ものはその瞬間に消える」). The next move of the hand reads it afresh.
    ListView.onPooled: {
        rowItem.pooled = true
        rowItem.pointerRowX = -1
    }
    onOid_hexChanged: {
        rowItem.pointerRowX = -1
        const view = rowItem.ListView.view
        if (view)
            view.rowRewritten(rowItem)
    }
    // The chips changed (a ref deleted, renamed, moved): a list the hand opened from this row's chip says them again,
    // or goes with the last of them (`RowHoverHost.chipChanged`). **Told whatever the page has out**: the host weighs
    // it by the chip — the key the page reads back is the commit's, and a row rewritten first has already moved off
    // it. **By what the chip says** (`chipSays`): names told again unchanged leave the list as it is.
    onChipSaysChanged: {
        const view = rowItem.ListView.view
        if (view)
            view.chipChanged(rowItem.oid_hex, chipColumn.chipItem)
    }
}
