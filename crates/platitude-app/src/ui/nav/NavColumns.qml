pragma Singleton

import QtQuick
import platitude.ui

// The columns every list that folds stands its rows in (user decision — ask before changing): a section heading's mark
// seat at the pane's inset, a row's mark seat ending where the heading's does, and the words a seat's gap past either —
// so a row's name begins in the column the heading's own mark begins in (its caption, on a heading with no mark), a
// file's name where a branch's does — and each fold a step in, every row stopping at one right edge. A commit's
// CHANGES, the WIP buckets, another worktree's list and the sidebar take the same head, step, seat and edge. Every part
// that stands in them reads them here: the heading (`NavHeader`), the rows (`NavItemDelegate`, `FileRowDelegate`, their
// body `NavRowBody` and seat `NameCell`), the pinned row (`HeadPinRow`), the lines a row opens (`NavRowFacts`,
// `NavFactLine`) and the discard log's rows (`RecoverPane`); the name box takes the row's own seat, a rename's from its
// list's head (`NavNameBox`), a graph chip's second line a row's seat and gap (`RefChip.mateRow`), as the lines a row
// opens do, and a menu that keeps the left menu's seat on its rows the seat, its mark box and its gap
// (`AppMenuItem.seated`). A heading that cannot fold drops its chevron's seat (`NavHeader.foldable`, user decision):
// the rows under it do not begin under its mark. A column every list sets before these is one more term in `headAt` and
// `inset`; one list's own — the left menu's eyes, ahead of its headings and rows (`eyeLead`) — is that list's lead
// (`leadOf`), which moves its heading and rows and no other list's. Either way the column's width and its gap are taken
// once: a mark that carries its own air into a row whose inset keeps its own pays that air twice.
QtObject {
    id: columns

    /// Where a heading's mark seat starts: the pane's inset.
    readonly property int headAt: Theme.spaceXs
    /// A heading's mark seat: the chevron's, a step over a row's fold arrow — drawn at the heading's step, only its ink
    /// grows, never the column (`NavHeader`).
    readonly property int headSeat: Theme.iconSm
    /// A row's mark seat, one width for every list (`NameCell.seatSize`): a name stands as far from its mark in the
    /// file lists as in the sidebar (`tests/qml/tst_foldstep.qml`).
    readonly property int seat: Theme.iconXs
    /// The box every mark a seat holds is drawn in — a fold's chevron, a change's kind, a row's state, the head of a
    /// line a row opens — centred on the seat (`seat`), so its ink stands a little past the seat either side. The
    /// marks are drawn to the words' letters (`set: "lead"`), whatever the box.
    readonly property int markBox: Theme.iconSm
    /// From a mark's seat to the words after it, the heading's and a row's alike.
    readonly property int seatGap: Theme.spaceXs
    /// From where a seat starts to the words after it: the seat and its gap.
    readonly property int toWords: columns.seat + columns.seatGap
    /// How far a mark's box (`markBox`) stands out of its seat on either side, centred on it.
    readonly property real markHang: (columns.markBox - columns.seat) / 2
    /// From a row's words to what stands after them on their line — the measure, a badge: a row's, the pinned row's
    /// and an opened line's alike.
    readonly property int trailGap: Theme.spaceXs
    /// Where a row's seat begins at the top depth: it ends where the heading's does (6 in all).
    readonly property int inset: columns.headAt + columns.headSeat - columns.seat
    /// How far a fold steps its rows in: to its chevron's middle (user decision). The chevron stands centred on the
    /// row's seat (`NameCell`), its box hanging out of the seat by a pixel either side, so the mark box one depth down
    /// — the outer edge of the air the mark keeps inside it — starts under that middle. The chevron's two sizes (a
    /// heading's is `markHead` times) follow this place; they never move it.
    readonly property int step: columns.markBox / 2
    /// How far the lines a row opens reach past the row's columns either side: the band's room round their mark and
    /// their measure, given back inside (`NavRowFacts`) so the band's hover, press and paint are the item's own.
    readonly property int factsReach: Theme.spaceXs
    /// Where every row stops on its right: at the gutter of the list's scroll bar, which is drawn over the row's
    /// right-aligned column (デザイン規約 §QML 実装ルール の摘みの項). Not shaved to match the head's 6 (user decision —
    /// ask before changing): at 6 a pixel of ground is left before the thumb, the form `navBarGutter` exists to avoid.
    readonly property int edge: Theme.navBarGutter
    /// Where the lines a row opens stop on their right: past the row's edge by their reach (`factsReach`).
    readonly property int factsEdge: columns.edge - columns.factsReach

    /// What a list that sets a column of its own ahead of these moves its heading and rows by (`headFrom`, `rowAt`):
    /// the column's `width` and a seat gap, less the `air` the two marks either side of that gap keep inside their own
    /// boxes — counted toward it, not paid on top (デザイン規約 §余白「印が自分で持っている余白は、隣の詰めに数える」). The
    /// column stands at `headAt`, where the pane's inset is paid once. Every other list hands 0 and stands still.
    function leadOf(width, air) {
        return width + Math.max(0, columns.seatGap - air)
    }
    /// The left menu's column of eyes (`NavEye`; a row's state shares it — a worktree's, a held branch's under its
    /// rename box: `NavStateMark`), ahead of its headings and rows: as wide as a heading's eye is drawn, its ink from
    /// the pane's inset on. Every mark in it, whatever its size, stands on the one line down the column's middle
    /// (`eyeMiddle`, `NavIcon.onAxis`; user decision — ask before changing): the eye takes a state's place under the
    /// hand, and ended on one line instead, the two stand apart.
    readonly property NavIcon headEye: NavIcon {
        visible: false
        kind: "eye"
        width: Theme.iconMd
        height: Theme.iconMd
    }
    /// The heading's chevron as `NavHeader` draws it, open — the widest it stands.
    readonly property NavIcon headChevron: NavIcon {
        visible: false
        kind: "chevron"
        set: "head"
        size: Theme.fontMd
        turn: 90
        width: Theme.iconMd
        height: Theme.iconMd
    }
    /// That middle, on a whole pixel — where a heading's eye, an even box, stands its own.
    readonly property int eyeMiddle: Math.round(columns.headAt + columns.headEye.inkAcross / 2)
    /// What that column moves the left menu's headings and rows by (`leadOf`): the chevron's ink a seat gap past the
    /// eyes', to a whole pixel.
    readonly property int eyeLead: Math.round(columns.leadOf(
        columns.headEye.inkAcross, columns.headChevron.inkLeft - (columns.headChevron.width - columns.headSeat) / 2))
    /// Where a heading's mark seat starts, behind its list's lead (`leadOf`).
    function headFrom(lead) {
        return columns.headAt + lead
    }
    /// Where a row's seat begins at `depth`, behind its list's lead (`leadOf`; none unless handed).
    function rowAt(depth, lead = 0) {
        return columns.inset + lead + depth * columns.step
    }
    /// Where the lines a row at `depth` opens begin: ahead of the row's seat by their reach (`factsReach`).
    function factsAt(depth, lead = 0) {
        return columns.rowAt(depth, lead) - columns.factsReach
    }
}
