pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.nav

// The mark and the name a list row opens with, shared by a commit's changed files (`FileRowDelegate`) and the working
// tree's (`NavItemDelegate`, which draws the ref rows too), down to the seat the names start after. What a click
// means, and whatever stands at the right edge, stays with the row.
RowLayout {
    id: nameCell

    /// A directory row: the seat holds a fold arrow, and the name takes the quieter colour.
    property bool folder: false
    /// The change code git reports for the file (`M`, `??`, `UU`, …). A folder row has none, and the sidebar's rows
    /// keep their fold state in this same field to spare a `NavItem` a second one (`models::nav::FOLDED`).
    property string change: ""
    /// Whether a folder row is shut. Asked as its own question: the sidebar packs it into `change`, a commit's changed
    /// files have their own field (`models::details::FileItem.collapsed`).
    property bool folded: false
    /// Whether a change mark belongs in the seat (a ref row has none). The seat is held open either way: a layout
    /// drops an invisible child, and every name at one depth has to begin in the same column — dropped, a folded
    /// leaf would stand left of its parent folder. One answer per list (the section's kind), so two neighbouring rows
    /// never start their names in different columns.
    property bool showChange: true
    /// Whether the seat is in the row at all — off for a list whose rows never wear anything there. One answer per
    /// list, like `showChange`.
    property bool seated: true
    property string name: ""
    /// Where a renamed file came from, drawn ahead of the new name; empty otherwise. Already cut back the way the row
    /// writes names (`encode::rename_source`) — nothing here takes a path apart.
    property string origPath: ""
    /// The colour a named row wears; a folder always takes the quieter one.
    property color tone: Theme.textPrimary
    property int weight: Font.Normal
    /// A mark on the name's shoulder (`ActionButton.alert`'s kind), outside the layout so nothing in the row moves.
    property bool marked: false
    property color markTint: Theme.warning
    /// A `NavIcon.kind` for the seat that is not a change code: a locked worktree's padlock, a gone folder's bang, the
    /// WORKTREES mark on a branch another worktree has out. Only one of fold arrow, change code and this ever draws.
    /// At the fold arrow's scale, in its column between fold arrows: drawn at the heading's step, a mark a rank
    /// stronger than the fold arrow would stand inside the nesting. Centred on the capitals' middle (`seatBase`), not
    /// on the box top or the row's middle, where each mark would stand at its own height against the name.
    property string seatMark: ""
    property color seatTint: Theme.textSecondary
    /// Whether the name is in the row at all; the seat stays, so a box opening over the name (`NavItemDelegate`'s
    /// rename) moves no other column — the box takes the name's place (`NavRowBody.boxSeat`).
    property bool showName: true
    /// The same name in full, drawn over the cut one in its own place while the row is open (`NavRowFacts`) — the cut
    /// two-label `CutName` swapped for a grabbable, wrapping `CardText`, in the row's own colour and weight; empty
    /// leaves the cut name. Nothing beside it moves: a name too long for one line wraps downward out of the row, which
    /// grows by it (`NavItemDelegate.nameOverflow`). **Not the name moved down into a line with the row's own emptied**
    /// (user decision — ask before changing): a name that fits would leave the row blank on the left, and what the
    /// reader was reading would move the moment a hand rested on it.
    property string whole: ""
    /// That field, and how far it hangs below the one line a name is drawn on (a drag goes into the first; the row
    /// grows by the second). The overhang is counted off the field's own line, not the label's: the two differ by a
    /// hair, which would open as a gap under every name that fits.
    readonly property Item wholeField: wholeSeat.item
    readonly property real wholeOver:
        wholeSeat.item ? Math.max(0, wholeSeat.item.implicitHeight - wholeSeat.item.lineHeight) : 0
    /// Automation: the turn the fold arrow is drawn at, -1 without one. Read off the icon itself, so a run cannot go
    /// green with the arrow unwired.
    readonly property real foldTurn: foldSeat.item ? foldSeat.item.turn : -1
    /// How wide the slot every row opens with is (user decision — ask before changing; デザイン規約 §アイコンの席 の文頭記号).
    /// The fold arrow, the padlock, the `!`, the `tree` state and the change codes are
    /// all drawn to the name's letters (`set: "lead"`) at one scale and centred across the seat; the widest, the
    /// filled house (12.32 squares), comes out a little wider than it at `fontMd` in a face with tall capitals (Noto
    /// Sans JP). The seat is the column the marks centre on, not a frame: a mark's ink may run a little past it.
    ///
    /// One width for every list, so a name stands as far from its mark in the file lists as in the sidebar; measured
    /// per row, the padlock and the fold arrow would step the names in and out; per list, the same chevron would stand
    /// off its name by a different gap in one list (`tests/qml/tst_foldstep.qml`).
    readonly property int seatSize: NavColumns.seat
    /// Where the name itself is drawn — the lines a row opens read their voice off it, and it knows whether the name
    /// was cut (`NavRowFacts`, rules/app-ui.md「測って押し出す値は、元のプロパティを自分で読み直す関数にする」).
    readonly property Item nameInk: newName
    /// Where the name's baseline runs, in the cell's y: a mark set beside the name from outside the cell stands on
    /// it (`NavRowBody`'s remote and push marks).
    readonly property real nameBase: nameRow.y + newName.y + newName.baselineOffset
    /// The same in the seat: every mark there is set against it, centred on the capitals' middle (デザイン規約
    /// §アイコンの席 の文頭記号).
    readonly property real seatBase: nameCell.nameBase - markSeat.y

    spacing: NavColumns.seatGap

    // The seat every row opens with. Each mark in it is built only on the rows that wear it
    // (rules-refs/app-ui.md「行のデリゲートが見せない部品は消す」), and every one is the head of the row's words: centred
    // across the seat, drawn to the name's letters and set against its baseline, centred on the capitals' middle —
    // one column of marks, the same air either side (デザイン規約 §アイコンの席 の文頭記号).
    Item {
        id: markSeat
        // Invisible takes the layout's spacing after it as well (`seated`).
        visible: nameCell.seated
        Layout.preferredWidth: nameCell.seatSize
        Layout.preferredHeight: newName.implicitHeight
        Loader {
            id: foldSeat
            active: nameCell.folder
            anchors.horizontalCenter: parent.horizontalCenter
            sourceComponent: NavIcon {
                width: NavColumns.markBox
                height: markSeat.height
                kind: "chevron"
                set: "lead"
                size: newName.pixelSize
                wordBase: nameCell.seatBase
                turn: nameCell.folded ? 0 : 90
                tint: Theme.textSecondary
            }
        }
        Loader {
            active: !nameCell.folder && nameCell.showChange
            anchors.horizontalCenter: parent.horizontalCenter
            sourceComponent: ChangeIcon {
                width: NavColumns.markBox
                height: markSeat.height
                set: "lead"
                size: newName.pixelSize
                wordBase: nameCell.seatBase
                change: nameCell.change
            }
        }
        Loader {
            id: stateSeat
            active: nameCell.seatMark !== ""
            anchors.horizontalCenter: parent.horizontalCenter
            sourceComponent: NavIcon {
                width: NavColumns.markBox
                height: markSeat.height
                set: "lead"
                size: newName.pixelSize
                wordBase: nameCell.seatBase
                kind: nameCell.seatMark
                tint: nameCell.seatTint
            }
        }
    }
    // A rename is two names with a drawn arrow between them — U+2192 is East Asian Ambiguous, so the CJK families draw
    // it full-width (規約 §寸法「印は描いて出す」). The old name is capped at its own width
    // (rules-refs/app-ui.md「`Layout.fillWidth` を書いていない子は縮まない床」); the new one takes the slack, or the
    // engine centres what no child fills.
    RowLayout {
        id: nameRow
        visible: nameCell.showName
        Layout.fillWidth: true
        spacing: 0
        // Built only on a rename (the seat's rule). Invisible while inactive: an empty loader would still take the
        // spacing. `!folder` first: a folder row stacks its own path in the same field, and this test alone keeps an
        // arrow from growing on it.
        Loader {
            id: origSeat
            active: !nameCell.folder && nameCell.origPath !== ""
            visible: origSeat.active
            Layout.fillWidth: true
            // The name's own width, which `CutName` reports already rounded up
            // (rules-refs/app-ui.md「自然幅の上限は切り上げる」).
            Layout.maximumWidth: origSeat.implicitWidth
            sourceComponent: CutName {
                text: nameCell.origPath
                pixelSize: Theme.fontMd
                // Where it came from is context, in the context colour (§テキスト), the new name in the row's own (user
                // decision — ask before changing); `textMuted` is the disabled signal (§無効) and cannot carry a second
                // meaning.
                color: Theme.textSecondary
            }
        }
        // The `→` between the names, drawn in its place (デザイン規約 §アイコンの席 の字の代替): smaller and quieter than
        // the names — at the letters' scale about half the capitals' height, in `textSecondary` (user decision — ask
        // before changing) — so it does not read as the blue change-kind arrow at the row's head nor outshout the
        // file's name. It joins two words, so a word's
        // step stands either side of its room. Its box is the names' line, so it is set against their baseline on the
        // face's own `+`'s middle.
        Loader {
            id: renameSeat
            active: origSeat.active
            visible: origSeat.active
            Layout.preferredWidth: renameSeat.item ? renameSeat.item.wordCell + 2 * Theme.spaceXs : 0
            Layout.preferredHeight: newName.implicitHeight
            sourceComponent: NavIcon {
                kind: "arrow"
                set: "sign"
                characterStandIn: true
                size: newName.pixelSize
                wordBase: newName.baselineOffset
                width: renameSeat.width
                height: renameSeat.height
                tint: Theme.textSecondary
            }
        }
        CutName {
            id: newName
            Layout.fillWidth: true
            // A marked name keeps clear at the column's end what of its `!`'s ink stands past the half gap the mark
            // takes back into the name's bearing: a name reaching the end is cut that much sooner, so the ink stands
            // inside the column and off the name's last letters; a name with room to spare stays as it is.
            Layout.rightMargin: shoulderSeat.item !== null
                                ? Math.max(0, Math.ceil(shoulderSeat.item.inkRight - Theme.spaceXs / 2)) : 0
            text: nameCell.name
            pixelSize: Theme.fontMd
            weight: nameCell.weight
            color: nameCell.folder ? Theme.textSecondary : nameCell.tone
            // Hidden under the whole name but still worked out, so this column keeps its width.
            inked: nameCell.whole === ""
            // The name in full, anchored rather than laid out: outside the row's layout, a wrapping name hangs below
            // the row (`NavItemDelegate.nameOverflow`) instead of widening it. Built only while asked for (the seat's
            // rule).
            Loader {
                id: wholeSeat
                active: nameCell.whole !== ""
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                height: wholeSeat.item ? wholeSeat.item.implicitHeight : 0
                sourceComponent: CardText {
                    text: nameCell.whole
                    pixelSize: Theme.fontMd
                    weight: nameCell.weight
                    color: nameCell.folder ? Theme.textSecondary : nameCell.tone
                }
            }
            // Built only on a marked row (the seat's rule). Half a gap back into the name's trailing bearing, so it
            // reads as part of the word; its box on the line's top (the shoulder of a name in a row's line).
            Loader {
                id: shoulderSeat
                active: nameCell.marked
                x: newName.inkWidth - Theme.spaceXs / 2
                y: 0
                sourceComponent: NavIcon {
                    kind: "bang"
                    tint: nameCell.markTint
                    width: Theme.iconSm
                    height: Theme.iconSm
                }
            }
        }
    }
}
