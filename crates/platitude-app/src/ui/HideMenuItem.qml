import QtQuick
import platitude.ui
import platitude.ui.words

// The menus' row for whether the graph draws what the row is about (`platitude_core::hiding`) — the left menu's eye
// (`NavEye`) as a menu row, and the one door on a graph chip, which wears no eye. It stands at the foot of the card of
// the thing it names (`menu::Row::HideBranch` and its kin; `menu::Group::Graph` where the thing has no card), and names
// it as the delete rows do (デザイン規約 §メニュー「例外は削除行だけ」): the card carries rows about more than one name.
//
// Not a write to the repository, so never held by the write doors (`startsCommand`).
AppMenuItem {
    id: hideItem

    /// The thing is hidden already: the press shows it again.
    property bool hides: false

    refSentence: hideItem.hides ? Words.showNamed : Words.hideNamed
    refTint: Theme.textPrimary
    // A name bids the chip's characters (`growsForText`); a stash's is a message, which that few leave unread — `On
    // main:` takes half of them —, and bids up to the name ceiling.
    growsForText: hideItem.refMark === "stash"
    startsCommand: false
}
