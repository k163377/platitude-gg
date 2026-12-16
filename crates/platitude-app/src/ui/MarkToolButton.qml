import QtQuick
import platitude.ui

// A tool that stands on its own (デザイン規約 §アイコンの席 ④): one mark a step down — `iconMd` — centred in an `iconLg` seat, the
// press the whole seat. The step is the seat's rule, not a mark's: on the full `iconLg` grid a `+` outweighs every
// other `+`, and a flat eye would show no difference from one a step down. Stands at a band's end (the REMOTES `+`,
// `NavHeader`), a working tree file row's end (its stage mark, `NavItemDelegate`) and the head of the left menu's
// headings (their eye, `NavEye`).
//
// Handed a name's line (`wordSize`), the mark is a letter of that name instead — as large as the cloud and the push
// mark on the same row — and only the press stays this big.
//
// The step is written as padding: a `Control` stretches its `contentItem`, so a width on the mark is overwritten. The
// mark is coloured here: an own `contentItem` does not go through the palette, so a tool that cannot be pressed hands
// its own `tone` (規約 §無効).
HoverToolButton {
    id: markButton

    /// The mark's kind (`NavIcon.kind`).
    property string mark
    /// The mark's ink.
    property color tone: Theme.textSecondary
    /// The ink's own opacity, the wash under it left alone.
    property real toneFade: 1
    /// The name's pixel size, and where its baseline runs in this button's y; 0 for a mark beside no name.
    property real wordSize: 0
    property real wordBase: 0

    padding: (Theme.iconLg - Theme.iconMd) / 2
    implicitWidth: Theme.iconLg
    implicitHeight: Theme.iconLg
    contentItem: NavIcon {
        kind: markButton.mark
        tint: markButton.tone
        opacity: markButton.toneFade
        set: markButton.wordSize > 0 ? "name" : ""
        // On the press's own middle, where its wash is too.
        onAxis: true
        size: markButton.wordSize
        wordBase: markButton.wordBase - markButton.topPadding
    }
}
