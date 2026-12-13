pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.face

// The sidebar's header band: a frameless filter and the fold control, at the header height the other panes' headers
// line up with. The band's hairline runs on under the button.
Item {
    id: filterRow

    /// What is typed into the band. Automation writes it into the field itself, as a typist would.
    property alias text: field.text
    /// How far the field moves up to stand its words' capitals on the band's middle (`WordFace.capitalDropOf`), on the
    /// baseline every pane band's words share (デザイン規約 §アイコンの席「大文字だけの見出しの語」— `DiffPaneHeader`):
    /// its box in the band's middle leaves the words low by the room under their baseline. The field has no ground, so
    /// only the words move.
    readonly property real capsLift: -WordFace.capitalDropOf(field.baselineOffset, field.font.pixelSize, field.height)

    signal foldRequested()

    implicitHeight: Theme.headerHeight
    RowLayout {
        anchors.fill: parent
        spacing: 0
        TextField {
            id: field
            Layout.fillWidth: true
            Layout.fillHeight: true
            transform: Translate { y: filterRow.capsLift }
            // A pane's band, at every pane band's `fontLg` (デザイン規約 §タイポグラフィ の `fontLg`).
            font.pixelSize: Theme.fontLg
            // At the section headers' x, not the rows' (デザイン規約 §余白).
            leftPadding: Theme.spaceXs
            rightPadding: Theme.spaceXs
            topPadding: 0
            bottomPadding: 0
            placeholderText: qsTr("Filter")
            background: null
            // The product's right-click menu, not the style's, and the menu key's (`FieldMenuSeat`).
            ContextMenu.menu: null
            ContextMenu.onRequested: menuSeat.offer()
            Keys.onMenuPressed: event => event.accepted = menuSeat.offer()
            FieldMenuSeat {
                id: menuSeat
                editor: field
            }
        }
        // The whole block is the button, the band's full height.
        FoldBlock {
            Layout.fillHeight: true
            Layout.preferredWidth: Theme.headerHeight
            onActivated: filterRow.foldRequested()
        }
    }
    BandRule {
        color: field.activeFocus || menuSeat.holding ? Theme.borderFocus : Theme.borderSubtle
    }
}
