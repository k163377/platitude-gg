import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.pixel
import platitude.ui.face
import platitude.ui.nav
import platitude.ui.words

// Fixed sidebar section header: fold arrow, tinted icon, caption and count, plus the one control that section
// carries at the end of the band — the tags-in-graph eye, or the `+` that writes a remote down. One at most: a
// section's settings are reached from the settings.
//
// A section with no rows keeps its band, counting zero, unavailable (規約 §無効): chevron, mark and words go to
// `textMuted`, the ground stays, the hover passes through, and the chevron stays turned shut. Its fold is left as it
// was (`showsRows`): going from one repository to another, a section is there or not, and a fold rewritten while
// empty would open differently back where it has rows. At zero the eye goes — a switch with nothing to take away
// answers nothing — and the `+` stays, in the section's colour: no remote is when it is needed most.
Rectangle {
    id: header
    /// What the list this heads sets ahead of the columns of its own (`NavColumns.leadOf`); 0 for none.
    property real leadRoom: 0
    property string caption
    /// The section's mark after the chevron; "" for none.
    property string iconKind: "branch"
    property color iconTint: Theme.textSecondary
    property int count: 0
    /// The section is still being read and what it holds is not known: a ring turns where the count will stand, and
    /// the band is live — it is not the band of a section known to hold nothing, and its fold can be turned before
    /// its rows come (the discard log's folds past the first, `RecoverPane.restUnread`).
    property bool reading: false
    /// What the fold was left at; what is on show is `showsRows`.
    property bool expanded: true
    /// Whether this section can be closed from here — false on the one the folded rail opens beside itself, which is
    /// all that is on screen. Its chevron goes with its seat: a seat kept for a fold there is none of reads wrong
    /// (user decision — ask before changing). Its mark and caption stand a seat left of an open heading's, and the rows
    /// under it, in the left menu's columns, do not begin under its mark.
    property bool foldable: true
    property bool showTagToggle: false
    property bool tagsShown: true
    /// The `+` that writes a remote down. Live at zero, unlike the rest of an empty band: a repository with no remote
    /// is where it is needed.
    property bool showAddRemote: false
    /// Held while the pane's write doors are (`SidebarPane.doorsHeld`) — the one thing on the band that writes.
    /// Greyed, not hidden (規約 §無効).
    property bool addHeld: false
    signal toggled()
    signal tagsToggled(bool shown)
    signal addRemoteRequested()

    /// What the section holds beside the count, which may count less: REMOTES counts branches, and a remote with
    /// none still stands as a row (`NavSectionModel.holds`). The count where nothing else is said.
    property int holds: header.count
    /// No rows, nothing to open: the band keeps its place and goes unavailable, as the folded rail's cells do
    /// (規約 §無効). By what it holds, not the rows on show (`shownRows`): a band a filter emptied stays live.
    readonly property bool empty: header.holds === 0 && !header.reading
    /// Whether the rows are on show. The list reads this rather than `expanded`, so the fold a reader left survives a
    /// repository with none of that section.
    readonly property bool showsRows: header.expanded && !header.empty
    /// Whether the band answers a click — for the pointer and the smoke hook alike (`tap`).
    readonly property bool takesClick: header.foldable && !header.empty
    /// How far the caption moves up to stand its capitals on the band's middle (`WordFace.capitalDrop`); its marks
    /// follow it.
    readonly property real capsLift: -WordFace.capitalDrop(captionLabel)
    // The sections share the menu's height out when their rows do not all fit, so a band below the first stands where
    // the window's height puts it: landed on a whole device pixel (`WindowPixels.land`).
    readonly property Translate pixelMove: Translate {
        id: headerMove
        y: WindowPixels.land(header)
    }

    /// A click landed on the band; _PGG_AUTO_ACT=nav-close comes in here too, so it meets the same refusal.
    function tap() {
        if (header.takesClick)
            header.toggled()
    }

    /// The eye pressed (_PGG_AUTO_ACT=tags-eye), through the button's own wiring: `toggle()` flips the tick without
    /// raising `toggled`, so both are called. Refused where there is no eye to press (zero tags).
    function tapTags() {
        if (header.showTagToggle && !header.empty) {
            tagEye.toggle()
            tagEye.toggled()
        }
    }

    Layout.fillWidth: true
    implicitHeight: Theme.rowHeight
    color: Theme.bgElevated
    transform: headerMove
    // A HoverHandler: it also fires over the tag toggle, so the row highlight covers the header's full clickable
    // surface.
    HoverHandler {
        id: headerHover
    }
    Rectangle {
        anchors.fill: parent
        color: Theme.bgHover
        // An empty band washes for nobody — unavailable does not answer the pointer (規約 §無効).
        visible: headerHover.hovered && header.takesClick
    }
    RowLayout {
        id: headRow
        anchors.fill: parent
        // In the columns the rows under it stand in (`NavColumns`): its mark's seat ends where theirs does.
        anchors.leftMargin: NavColumns.headFrom(header.leadRoom)
        anchors.rightMargin: Theme.spaceXs
        spacing: NavColumns.seatGap
        // The heading's marks, a step over its capitals and on their middle (デザイン規約 §アイコンの席 の文頭記号の
        // 見出し): each box is the caption's line. The chevron in an `iconSm` seat grows a step over a row's fold arrow
        // (`NameCell`) and the caption does not move — the two ranks of fold arrow differ by the scale they are drawn
        // at, and drawn at the heading's step only the ink grows, never the column or where the words start (規約
        // §寸法: the box and the ink are two things). The `>_` at the menu's foot is drawn the same way
        // (`CommandsToggle`, `set: "head"`). The seat is this `Item`, the `iconMd` box centred in it. A `NavIcon`
        // straight in the RowLayout with only its `width` raised makes the seat that wide and pushes the caption right.
        // The row's (`NameCell.foldSeat`) is an `iconSm` box drawn `set: "lead"`; both are one `NavIcon`.
        Item {
            visible: header.foldable
            Layout.preferredWidth: NavColumns.headSeat
            Layout.preferredHeight: captionLabel.implicitHeight
            NavIcon {
                anchors.horizontalCenter: parent.horizontalCenter
                width: Theme.iconMd
                height: parent.height
                kind: "chevron"
                set: "head"
                size: captionLabel.font.pixelSize
                wordBase: captionLabel.baselineOffset + header.capsLift
                turn: header.showsRows ? 90 : 0
                tint: header.empty ? Theme.textMuted : Theme.textSecondary
            }
        }
        // None for a band with no kind of its own (the discard log's folds, `RecoverPane`): the caption stands
        // after the chevron.
        NavIcon {
            visible: header.iconKind !== ""
            kind: header.iconKind
            // Unavailable greys the mark with the words (規約 §無効); `*Dim` would say something about the kind.
            tint: header.empty ? Theme.textMuted : header.iconTint
            set: "head"
            size: captionLabel.font.pixelSize
            wordBase: captionLabel.baselineOffset + header.capsLift
            Layout.preferredWidth: Theme.iconMd
            Layout.preferredHeight: captionLabel.implicitHeight
            width: Theme.iconMd
            height: captionLabel.implicitHeight
        }
        // An all-capitals heading is centred on its capitals, not on its line box: the box keeps the descenders'
        // room under the baseline, which a caption in capitals never uses, and the words would sit low in the band.
        PlainTextLabel {
            id: captionLabel
            transform: Translate { y: header.capsLift }
            text: header.caption
            color: header.empty ? Theme.textMuted : Theme.textSecondary
            font.pixelSize: Theme.fontMd
            font.weight: Theme.fontWeightStrong
        }
        // At the caption's own step, in its own label: what says it is a count is the weight and the colour
        // (デザイン規約 §タイポグラフィ).
        PlainTextLabel {
            visible: !header.reading
            transform: Translate { y: header.capsLift }
            text: "(" + header.count + ")"
            color: Theme.textMuted
            font.pixelSize: Theme.fontMd
        }
        // The count's seat while the section is read: a sign after the caption, turning about the middle of the
        // face's own `+` (デザイン規約 §アイコンの席 の修飾), as the wait after a bucket's words (`WipBucketHeader`).
        SpinnerIcon {
            id: readRing
            transform: Translate { y: header.capsLift + WordFace.signDrop(captionLabel) }
            spinning: header.reading
            wordSize: captionLabel.font.pixelSize
            Layout.preferredWidth: readRing.width
            Layout.preferredHeight: readRing.height
        }
        Item { Layout.fillWidth: true }
        // Whether the graph draws tags — an eye, since a flag would read as a tag itself (and `⚑` is not in the UI
        // font: a different shape on each OS) — what it switches is whether to look, so the layers' eye. On and off
        // told apart by the tint (§暗く落とした段) and by the shape (`eye-off`): an icon's size does not read as a state.
        HoverToolButton {
            id: tagEye
            // Gone at zero tags, as on the folded rail's TAGS cell.
            visible: header.showTagToggle && !header.empty
            checkable: true
            checked: header.tagsShown
            // The band end's one seat: the mark a step down in the `iconLg` seat, as the `+` beside it
            // (デザイン規約 §アイコンの席「④ の席」). The flat eye would show no difference at full size; the rule is
            // the step's, so both marks keep it.
            padding: (Theme.iconLg - Theme.iconMd) / 2
            implicitWidth: Theme.iconLg
            implicitHeight: Theme.iconLg
            contentItem: NavIcon {
                kind: header.tagsShown ? "eye" : "eye-off"
                tint: header.tagsShown ? Theme.refTag : Theme.refTagDim
            }
            // One name whatever it shows: Qt reads a checkable button as a box, ticked while the tags are drawn — a
            // name that turned with it would say the state twice over. The tip says what a press does now.
            Accessible.name: qsTr("Show tags in the graph")
            tip: header.tagsShown ? qsTr("Hide tags in the graph") : qsTr("Show tags in the graph")
            onToggled: header.tagsToggled(checked)
        }
        // Writing a remote down, in the eye's seat. It keeps the section's tint on an empty band: it is the one thing
        // there that can be pressed (規約 §無効). Headless: `nav-add-remote`.
        HoverToolButton {
            id: addRemoteButton
            visible: header.showAddRemote
            enabled: !header.addHeld
            // The usual icon-button seat, the mark a step down on the band's `iconMd` grid (デザイン規約 §寸法) — on the
            // full `iconLg` grid the cross outweighs every other `+`. Written as padding: a `Control` stretches its
            // `contentItem`, so a width on the icon is overwritten.
            padding: (Theme.iconLg - Theme.iconMd) / 2
            implicitWidth: Theme.iconLg
            implicitHeight: Theme.iconLg
            contentItem: NavIcon {
                kind: "plus"
                // Coloured here: an own `contentItem` does not go through the palette (規約 §無効).
                tint: header.addHeld ? Theme.textMuted : header.iconTint
            }
            // The dialog it opens is named by the `…`, the way the chooser's own row names it (デザイン規約 §回数押し の語彙).
            // Held, it says nothing on hover, as the folded rail's `+` (`NavRail`'s `addTip`; 規約 §無効).
            Accessible.name: Words.addRemote
            tip: addRemoteButton.enabled ? addRemoteButton.Accessible.name : ""
            onClicked: header.addRemoteRequested()
        }
    }
    MouseArea {
        anchors.fill: parent
        // Leave the tool at the end of the band its own: the press stops where the tool's seat begins.
        anchors.rightMargin: tagEye.visible ? header.width - headRow.x - tagEye.x
                           : addRemoteButton.visible ? header.width - headRow.x - addRemoteButton.x : 0
        enabled: header.takesClick
        onClicked: header.tap()
    }
}
