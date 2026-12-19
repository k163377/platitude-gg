import QtQuick
import platitude.ui
import platitude.ui.face
import platitude.ui.nav

// The state a WORKTREES row wears ahead of its name (`NavRowBody.stateMark`) — and a branch another worktree holds,
// while a rename's box stands over its seat (`NavRowBody.heldMarkOut`) — in the left menu's column of eyes: the
// frame holds one thing at a time — the state at rest, the eye under the hand (`NavItemDelegate`), and the two parted
// by a `/` while the row is hidden and the hand is off it (user decision — ask before changing). With a seat of its
// own, every name in the list is stepped in by a mark few rows wear.
//
// **The state's own mark is not struck for a hidden row** (user decision), as the rail strikes a section's
// (`NavIcon.struck`): a struck padlock reads as an unlocked one, and a struck `!` as nothing the matter.
Item {
    id: stateMark

    /// The state, a `NavIcon.kind`, and its ink.
    property string kind: ""
    property color tint: Theme.textSecondary
    /// The row is off the graph (`NavEye.hidden`), and the kind its eye wears the colour of (`NavEye.kind`).
    property bool hidden: false
    required property string eyeKind
    /// The name's pixel size, and where its baseline runs in this item's y.
    property real wordSize: 0
    property real wordBase: 0

    // As dim as the eye it stands with, at rest (`NavEye`).
    opacity: stateMark.hidden ? Metrics.dimFade : 1

    // Alone, a letter of the name, as the mark in any row's seat (`NameCell`), its ink on the column's middle.
    Loader {
        active: !stateMark.hidden
        sourceComponent: NavIcon {
            x: NavColumns.eyeMiddle - NavColumns.markBox / 2
            width: NavColumns.markBox
            height: stateMark.height
            set: "lead"
            onAxis: true
            size: stateMark.wordSize
            wordBase: stateMark.wordBase
            kind: stateMark.kind
            tint: stateMark.tint
        }
    }
    // Sharing the frame: two small marks in its corners and the line between them, about the middle of the name's
    // capitals. A pixel taller than wide, and the line a pixel off the middle toward the eye: a house fills its corner
    // out to the line, and a lens does not.
    Loader {
        active: stateMark.hidden
        sourceComponent: Item {
            id: pair
            x: NavColumns.eyeMiddle - pair.width / 2
            y: WordFace.drawnCapitalTop(stateMark.wordBase, stateMark.wordSize, pair.height)
            width: Theme.iconLg
            height: Theme.iconLg + 1
            /// The line's weight at the two marks' size.
            readonly property real pen: Metrics.iconStroke * NavColumns.markBox / Theme.iconMd
            NavIcon {
                width: NavColumns.markBox
                height: NavColumns.markBox
                stroke: pair.pen
                kind: stateMark.kind
                tint: stateMark.tint
            }
            NavIcon {
                x: (pair.width - width) / 2 + 1
                y: (pair.height + 1 - height) / 2
                width: Theme.iconMd
                height: Theme.iconMd
                stroke: pair.pen
                kind: "slash"
            }
            NavIcon {
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                width: NavColumns.markBox
                height: NavColumns.markBox
                stroke: pair.pen
                kind: "eye-off"
                tint: NavKinds.of(stateMark.eyeKind).tint
            }
        }
    }
}
