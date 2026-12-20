pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui

// One report as the notice bar draws it: its ground and hairline, the two lines, how many stand behind it and the `OK`.
// A sheet of its own, since two of them are on the bar while one takes the other's place (`NoticeBar.wear`) — the one
// that says the report, and for those frames the picture of the one that stood. What each property says is
// `NoticeBar`'s, which holds them.
Rectangle {
    id: face

    property string label: ""
    property string detail: ""
    property string tone: ""
    property var marks: []
    property var detailMarks: []
    property string detailPlace: ""
    property string detailHref: ""
    property int behind: 0
    /// Its `OK` may be pressed: the report stands, and this is the sheet that says it.
    property bool answers: true
    /// The most the sheet may stand at (`NoticeBar.room`), and one line of a heading, which it gives way by whole.
    property real room: Infinity
    property real lineHeight: 0

    signal linkAsked(string href)
    signal read()

    /// What the bar reads off the words (`NoticeBar.wordsCut` … `pill`).
    readonly property bool wordsCut: detailWord.truncated
    readonly property bool wordsScroll: wordLines.scrolls
    readonly property var markSeat: headingWord.firstMarkSeat
    readonly property real markCell: headingWord.firstMarkCell
    readonly property Item pill: okPill
    /// The line naming a place drew its link (`NoticeBar.pressDetailLink`).
    readonly property bool linkDrawn: detailLink.visible && detailLink.placeAt >= 0
    function toTop() {
        wordLines.toTop()
    }
    /// The pill takes the focus a tick later: the gesture still being delivered would take it back.
    function takeOpening() {
        okPill.tookTheOpening = true
        Qt.callLater(okPill.forceActiveFocus)
    }

    implicitHeight: noticeRow.implicitHeight + 2 * Theme.spaceMd
    color: Theme.bgElevated

    // The hairline carries the tone (`tone`); the heading and words keep their own colours
    // (デザイン規約 §回数押し「警告の色は枠と印が持つ」).
    BandRule {
        color: face.tone === "danger" ? Theme.danger
             : face.tone === "warning" ? Theme.warning
             : Theme.borderSubtle
    }

    RowLayout {
        id: noticeRow
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.margins: Theme.spaceMd
        spacing: Theme.spaceMd
        // A column short of room scrolls them rather than cut them (`room`).
        CappedLines {
            id: wordLines
            Layout.fillWidth: true
            // Whole lines of the heading, down: a line cut through its waist under the first reads as a stray mark,
            // and a part of one past the room would come off the graph. One beside the `OK` at the least, on its
            // middle. No line measured yet (the ruler is still being made), no cap: an unbounded room over a 0 is
            // no number.
            cap: {
                const line = face.lineHeight
                const left = Math.floor(face.room - 2 * Theme.spaceMd)
                return line > 0 ? Math.max(1, Math.floor(left / line)) * line : Infinity
            }
            gap: noticeRow.spacing
            spacing: Theme.spaceXs
            // **Wrapped, never cut** (デザイン規約 §答えの要らない報せ): the heading names a branch and a remote — a name alone is
            // cut at the name ceiling, given back whole under the hand (`holdsNames`). A `CardText`, since only a
            // text field answers where a character stands — what the mark in front of each name is set against (as
            // `TipSeat`). Each mark is a sign on its name, as everywhere a name stands (デザイン規約 §アイコンの席 の修飾).
            CardText {
                id: headingWord
                Layout.fillWidth: true
                text: face.label
                marks: face.marks
                holdsNames: true
                color: Theme.textPrimary
                pixelSize: Theme.fontMd
                weight: Theme.fontWeightStrong
            }
            // Wrapped, never cut (デザイン規約 §答えの要らない報せ): the bar grows by the words and the middle of the page
            // goes down by as much, up to what the column has, past which they scroll. Plain text: the line is
            // `ReportWords`' sentence, and a name set in it is its characters, never markup.
            PlainTextLabel {
                id: detailWord
                Layout.fillWidth: true
                visible: face.detail !== "" && !detailLink.visible
                text: face.detail
                color: Theme.textSecondary
                font.pixelSize: Theme.fontSm
                wrapMode: Text.Wrap
            }
            // A line naming a place to go, or a name behind its mark: a `CardText`, the one field whose words can
            // carry a link (as `TipSeat`) or say where a name stands, the place in the tip's dress — `textMuted`,
            // `textSecondary` under the pointer, underlined.
            CardText {
                id: detailLink
                Layout.fillWidth: true
                visible: face.detail !== "" && (face.detailPlace !== "" || face.detailMarks.length > 0)
                text: face.detail
                marks: face.detailMarks
                // The field links it among the names it sets as code (`CardText.place`).
                place: face.detailPlace
                placeHref: face.detailHref
                color: Theme.textSecondary
                pixelSize: Theme.fontSm
                onLinkAsked: href => face.linkAsked(href)
            }
        }
        // The `OK` and how many stand behind, in the middle of the bar however many lines the words take.
        //
        // The count takes no width from the words (user decision — ask before changing): left of the `OK` while every
        // line of them stands whole there, and under it, in the width the `OK` has anyway, where one would break. So
        // the words of a notice break where they do with nothing behind it, however narrow the column. The `OK` keeps
        // the right edge in both. A column too short for the two (`room`) keeps the count beside, where it asks for no
        // height.
        Item {
            id: okSeat
            readonly property real besideWidth: countWord.width + noticeRow.spacing + okPill.width
            readonly property real underHeight: okPill.height + Theme.spaceXs + countWord.height
            /// The widest line of the words, unbroken.
            readonly property real wordsWidth: Math.max(headingWord.implicitWidth, detailLink.visible
                                                        ? detailLink.implicitWidth : detailWord.implicitWidth)
            readonly property bool countUnder: face.behind > 0
                && okSeat.wordsWidth > noticeRow.width - noticeRow.spacing - okSeat.besideWidth
                && okSeat.underHeight <= face.room - 2 * Theme.spaceMd
            Layout.alignment: Qt.AlignVCenter
            implicitWidth: okSeat.countUnder ? Math.max(okPill.width, countWord.width)
                         : face.behind > 0 ? okSeat.besideWidth : okPill.width
            implicitHeight: okSeat.countUnder ? okSeat.underHeight : okPill.height
            PlainTextLabel {
                id: countWord
                visible: face.behind > 0
                // Whole pixels, the pill's too: the seat places both itself, and a part of one would blur them.
                width: Math.ceil(countWord.implicitWidth)
                //: How many more reports wait behind the one standing.
                text: qsTr("%n more", "", face.behind)
                color: Theme.textSecondary
                font.pixelSize: Theme.fontSm
                // Under the `OK`, on its middle — up to the edge they share, where the count is the wider.
                x: !okSeat.countUnder ? 0
                 : Math.min(Math.round(okPill.x + (okPill.width - countWord.width) / 2),
                            okSeat.width - countWord.width)
                y: okSeat.countUnder ? okSeat.height - countWord.height
                                     : Math.round((okSeat.height - countWord.height) / 2)
            }
            Rectangle {
                id: okPill
                anchors.right: parent.right
                y: okSeat.countUnder ? 0 : (okSeat.height - okPill.height) / 2
                width: Math.ceil(okWord.implicitWidth) + 2 * Theme.spaceMd
                height: Theme.controlHeight
                radius: Theme.radiusSm
                color: okMouse.containsMouse ? Theme.bgHover : "transparent"
                border.color: Theme.borderDefault
                border.width: Theme.borderWidth
                activeFocusOnTab: true
                // Closed, it leaves the tab order by going disabled — Qt refuses to clear `activeFocusOnTab` on the
                // item holding the focus (`AskBar`).
                enabled: face.answers
                Accessible.role: Accessible.Button
                Accessible.name: okWord.text
                Accessible.onPressAction: if (okPill.enabled) face.read()
                /// The focus came with a press, or was handed over on opening: no ring for either (`AskBar`).
                property bool tookAPress: false
                property bool tookTheOpening: false
                onActiveFocusChanged: {
                    if (okPill.activeFocus)
                        return
                    okPill.tookAPress = false
                    okPill.tookTheOpening = false
                }
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: -Theme.spaceXs / 2
                    color: "transparent"
                    border.color: Theme.borderFocus
                    border.width: Theme.borderWidth
                    radius: Theme.radiusMd
                    visible: okPill.activeFocus && !okPill.tookAPress && !okPill.tookTheOpening
                }
                Label {
                    id: okWord
                    anchors.centerIn: parent
                    text: qsTr("OK")
                    color: Theme.textPrimary
                    font.pixelSize: Theme.fontMd
                }
                MouseArea {
                    id: okMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    onPressed: okPill.tookAPress = true
                    // `released`, not `clicked`: Qt drops `clicked` once its press-and-hold timer has gone off
                    // (`AskBar`).
                    onReleased: if (containsMouse) face.read()
                }
                // At the press, and a held key's repeats are none: the key went down before this report stood — on the
                // button whose write it is about, on the report in front of it — and has not read it
                // (`NoticeBar.dismiss`).
                Keys.onPressed: event => {
                    if (event.key !== Qt.Key_Space && event.key !== Qt.Key_Return && event.key !== Qt.Key_Enter)
                        return
                    event.accepted = true
                    if (!event.isAutoRepeat)
                        face.read()
                }
            }
        }
    }
}
