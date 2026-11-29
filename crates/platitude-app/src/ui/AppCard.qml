import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui
import platitude.ui.pixel

// The popup the app's cards stand on: an `AppCardFace` ground, a padding band, and escape or a press outside to close.
Popup {
    id: card

    /// Set for a card that outlives the hover that opened it and so reports `pointerInside`; off, it leaves the hover
    /// underneath alone (`AppCardFace.tracksPointer`).
    property bool tracksPointer: false
    /// The content's half of `pointerInside`, for a card whose content accepts hover: set it from a `HoverHandler`
    /// declared in the `contentItem`.
    property bool contentPointed: false
    /// The pointer is over the padding band or the content. Two handlers, because the background and the content are
    /// siblings (rules-refs/app-ui.md「`background` と `contentItem` は兄弟」).
    readonly property bool pointerInside: cardFace.pointed || card.contentPointed
    /// The ground, for a card that is a piece of something else (`SectionPeekPopup`; see `AppCardFace`). Ground and
    /// corners are set here, never by a `background` of a card's own: that takes away `cardFace`, which
    /// `pointerInside` reads.
    property alias faceColor: cardFace.color
    /// The corners, for a card that opens flush against what it comes out of.
    property alias faceRadius: cardFace.radius
    /// A card of sentences sets its content here so a press in any gap starts a selection (`AppCardFace.textContent`);
    /// a card of rows leaves it, since there a press is the row's (規約 §hover のツールチップ「選べる一覧も対象外」).
    property alias textContent: cardFace.textContent
    /// A press outside puts the card down; off for a card the pointer leaving closes (`BandStateCard`,
    /// `SectionPeekPopup`). The card spells its own `closePolicy` from this (below).
    property bool closesOnPressOutside: true
    /// Set for a card whose place the app itself keeps above the foot hung from the frame's (`WindowPixels.hungFoot`):
    /// Qt then gets no bottom margin to push it by. Pushed up off the hung foot, the card is hung back after the rule has
    /// landed what is inside it (`pushedHang`), and every place landed there stands a share of a device pixel off.
    property bool keptAboveFoot: false
    /// Pushed up against the window's foot by Qt, a card hangs from the frame's foot (`WindowPixels.pushedHang`), on
    /// its item — the face's parent.
    readonly property Translate pushedHang: Translate {
        y: WindowPixels.pushedHang(card)
    }

    padding: Theme.spaceSm
    bottomMargin: card.keptAboveFoot ? -1 : card.margins
    // Escape only while the keyboard is in the card (a press on its words, `CardText`): Qt keeps every window
    // `Shortcut` out while a popup other than a tooltip stands with `CloseOnEscape`, yet the popup hears Escape only
    // from the keyboard it holds — declared always, a card the hand opened would keep Ctrl+F, F5 and the bars' Escape
    // from the window and still stay up on Escape (rules-refs/app-ui.md「hover のカードは窓の `Shortcut` を塞がない」).
    // With the keyboard in it the card is topmost: it takes Escape first and holds Ctrl+F meanwhile, as a menu does.
    // Derived cards never write `closePolicy` (`cargo xtask structure`'s popups check).
    closePolicy: (card.activeFocus ? Popup.CloseOnEscape : Popup.NoAutoClose)
                 | (card.closesOnPressOutside ? Popup.CloseOnPressOutside : Popup.NoAutoClose)
    Component.onCompleted: cardFace.parent.transform = [card.pushedHang]
    background: AppCardFace {
        id: cardFace
        tracksPointer: card.tracksPointer
    }
}
