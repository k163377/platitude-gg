import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui

// The opener of the lines a diff hides in one gap (`platitude_core::reveal`), on the left line numbers of a row that
// stands at the gap (`DiffRowDelegate`) — one a row, each opening outward from a hunk (`encode::gap_rows`): `up` on a
// hunk's heading while nothing is open over it, then on the empty heading over the lines opened up; `down` on the
// footer under a hunk's lines, which goes on down under what it opens — between two hunks only while more than one
// press is hidden there (`reveal::opens_down_between`). So every mark stands in one column down the pane, the left
// numbers', whichever rows hold them. A press brings the lines in where they stand (`DiffModel.openGap`)
// and nothing is read.
//
// The button is the line numbers' whole frame (`DiffTextMetrics.gutterW`), as GitHub's is its line numbers' cell (user
// decision — ask before changing): the press and the hand's wash take the frame, on its own edges, and a heading's
// words start past it, where the file's lines do. Its mark stands alone in the frame (デザイン規約 §アイコンの席 の
// ④: no word beside it, the hit the whole cell) — a single tool's `iconMd` box in the frame's middle, larger than the
// row's words (the numbers' `fontSm`, the heading's `fontMd`) as the press it stands for is larger than any of them
// (user decision — ask before changing). Named where it stands (`Accessible.name`, the mark being all the face shows)
// and the tip says the name.
HoverToolButton {
    id: opener

    /// The way a press opens the gap: `down` or `up` (`encode::DiffRow::opens`).
    required property string way

    padding: 0
    washRadius: 0
    Accessible.name: opener.way === "up" ? qsTr("Expand up") : qsTr("Expand down")
    tip: opener.Accessible.name
    contentItem: Item {
        NavIcon {
            anchors.centerIn: parent
            width: Theme.iconMd
            height: Theme.iconMd
            kind: "open-" + opener.way
            tint: opener.lit ? Theme.textPrimary : Theme.textSecondary
        }
    }
}
