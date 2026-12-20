import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui

// One half of a view toggle: the mark is lit while its view shows, and a step down in the same hue otherwise — not
// the muted colour, which reads as unavailable (デザイン規約 §暗く落とした段 / §無効).
//
// Square inside the band's depth by padding and inset: a `Control` stretches its `contentItem` over what the
// padding leaves, so a width written on the mark is lost on the next layout.
//
// Named where it is placed (`Accessible.name`: the view, the mark being all the face shows), and the tip says that
// name. To a screen reader the halves are radio buttons, one of them on: Qt reads any button that can be checked as a
// check box. `autoExclusive`, or Qt would uncheck the showing half under a press, which changes no view.
HoverToolButton {
    id: viewButton

    /// Which of `NavIcon`'s kinds this half is drawn as.
    required property string mark
    /// Whether this half's view is the one showing. Not `lit`, which is the button's own word for a hand on it.
    required property bool showing

    implicitWidth: Theme.iconXl
    implicitHeight: Theme.iconXl
    checkable: true
    autoExclusive: true
    checked: viewButton.showing
    Accessible.role: Accessible.RadioButton
    padding: 0
    topPadding: Math.round((viewButton.height - Theme.iconXl) / 2)
    bottomPadding: viewButton.topPadding
    topInset: viewButton.topPadding
    bottomInset: viewButton.topPadding
    tip: viewButton.enabled ? viewButton.Accessible.name : ""
    contentItem: NavIcon {
        kind: viewButton.mark
        tint: viewButton.showing ? Theme.accent : Theme.accentDim
    }
}
