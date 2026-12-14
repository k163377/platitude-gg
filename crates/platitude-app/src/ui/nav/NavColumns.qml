pragma Singleton

import QtQuick
import platitude.ui

// The columns every list that folds stands its rows in (user decision — ask before changing): a section heading's
// mark seat at the pane's inset, a row's mark seat ending where the heading's does, and the words a seat's gap past
// either — so a row's name begins in the column the heading's caption begins in, a file's name where a branch's does —
// and each fold a step in. A commit's CHANGES, the WIP buckets, another worktree's list and the sidebar take the same
// head, step and seat. Every part that stands in them reads them here: the heading (`NavHeader`), the rows
// (`NavItemDelegate`, `FileRowDelegate`, their seat `NameCell`), the pinned row (`HeadPinRow`), and the lines a row
// opens (`NavRowFacts`, `NavFactLine`); the name box takes the row's own seat (`NavNameBox`), and a graph chip's
// second line a row's seat and gap (`RefChip.mateRow`), as the lines a row opens do. A column every list sets before
// these is one more term in `headAt` and `inset`; one list's own — a press column ahead of its rows alone — is that
// list's lead (`leadOf`), which moves its heading and rows and no other list's. Either way the column's width and its
// gap are taken once: a mark that carries its own air into a row whose inset keeps its own pays that air twice.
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
    /// From a mark's seat to the words after it, the heading's and a row's alike.
    readonly property int seatGap: Theme.spaceXs
    /// From a row's words to what stands after them on their line — the measure, a badge: a row's, the pinned row's
    /// and an opened line's alike.
    readonly property int trailGap: Theme.spaceXs
    /// Where a row's seat begins at the top depth: it ends where the heading's does (6 in all).
    readonly property int inset: columns.headAt + columns.headSeat - columns.seat
    /// How far a fold steps its rows in: to its chevron's middle (user decision). The chevron stands centred on the
    /// row's seat (`NameCell`), its box hanging out of the seat by a pixel either side, so the mark box one depth down
    /// — the outer edge of the air the mark keeps inside it — starts under that middle. The chevron's two sizes (a
    /// heading's is `markHead` times) follow this place; they never move it.
    readonly property int step: Theme.iconSm / 2
    /// How far the lines a row opens reach past the row's columns either side: the band's room round their mark and
    /// their measure, given back inside (`NavRowFacts`) so the band's hover, press and paint are the item's own.
    readonly property int factsReach: Theme.spaceXs

    /// What a list that sets a column of its own ahead of these moves its heading and rows by (`headFrom`, `rowAt`):
    /// the column's `width` and a seat gap, less the `air` the column's mark keeps inside it on that side — counted
    /// toward the gap, not paid on top of it (デザイン規約 §余白「印が自分で持っている余白は、隣の詰めに数える」). The
    /// column stands at `headAt`, where the pane's inset is paid once. Every other list hands 0 and stands still.
    function leadOf(width, air) {
        return width + Math.max(0, columns.seatGap - air)
    }
    /// Where a heading's mark seat starts, behind its list's lead (`leadOf`).
    function headFrom(lead) {
        return columns.headAt + lead
    }
    /// Where a row's seat begins at `depth`, behind its list's lead (`leadOf`; none unless handed).
    function rowAt(depth, lead = 0) {
        return columns.inset + lead + depth * columns.step
    }
}
