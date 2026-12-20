import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.pixel
import platitude.ui.face
import platitude.ui.nav
import platitude.ui.words

// Fixed sidebar section header: the eye that takes the section off the graph (`NavEye`), fold arrow, tinted icon,
// caption and count, and at the end of the band the `+` that writes a remote down. No more: a section's settings are
// reached from the settings.
//
// A section with no rows keeps its band, counting zero, unavailable (規約 §無効): chevron, mark and words go to
// `textMuted`, the ground stays, the hover passes through, and the chevron stays turned shut. Its fold is left as it
// was (`showsRows`): going from one repository to another, a section is there or not, and a fold rewritten while
// empty would open differently back where it has rows. At zero the eye goes and the `+` stays, in the section's colour:
// no remote is when it is needed most.
Rectangle {
    id: header
    /// What the list this heads sets ahead of the columns of its own (`NavColumns.leadOf`): the left menu's eyes, on a
    /// band of one of its kinds.
    property real leadRoom: header.kind === "" ? 0 : NavColumns.eyeLead
    /// Which section it heads (`NavKinds`), whose name, mark and colour it wears; "" for a band with no kind of its own
    /// (the discard log's folds, `RecoverPane`), which wears no mark and is handed its caption.
    property string kind: ""
    property string caption: header.kind === "" ? "" : NavKinds.of(header.kind).caption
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
    /// What the section's eye says (`NavSectionModel.graphEye`); "" for a band with none.
    property string eye: ""
    /// The panel's hand, and the rows this heads: the eye lights while the hand is on either (`handNear`).
    property HandWatch paneHand: null
    property Item rows: null
    /// The hand's stand-in (_PGG_AUTO_ACT=nav-eye-hover): hover cannot be injected.
    property bool pointed: false
    /// The `+` that writes a remote down. Live at zero, unlike the rest of an empty band: a repository with no remote
    /// is where it is needed.
    property bool showAddRemote: false
    /// Held while the pane's write doors are (`SidebarPane.doorsHeld`) — the one thing on the band that writes.
    /// Greyed, not hidden (規約 §無効).
    property bool addHeld: false
    signal toggled()
    /// The eye was pressed: turn the section the other way on the graph (`NavSectionModel.toggleGraph`).
    signal graphToggled()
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
    /// There is a fold to turn: announced as a button while there is, as a heading while not.
    readonly property bool folds: header.foldable && !header.empty
    /// Whether the band answers a press — the pointer's, a screen reader's and the smoke hook's alike (`tap`). The
    /// reader's comes to a band turned off too (`SidebarPane.frozen`).
    readonly property bool takesClick: header.enabled && header.folds
    /// Whether the section is off the graph (`NavItemDelegate.offGraph`).
    readonly property bool offGraph: header.eye === "hidden" && !header.empty
    /// How strong the heading's marks and words are drawn: off the graph a step down whole, the chevron too, until the
    /// hand comes and lights them with the eye (user decision — ask before changing). Not the `+`: it adds a remote
    /// whatever the graph draws.
    readonly property real inkFade: header.offGraph && !header.handNear ? Metrics.dimFade : 1
    /// The hand is on the band or on the rows under it. By place, as the rows read it (`HandWatch`), and as often:
    /// **`shifts` is touched on purpose**, a read that moved the sections under a still hand moving no place of it.
    readonly property bool handNear: {
        if (header.paneHand === null || !header.paneHand.known)
            return header.pointed
        header.paneHand.shifts
        const at = header.mapFromItem(null, header.paneHand.at)
        const foot = header.height + (header.rows !== null && header.rows.visible ? header.rows.height : 0)
        return header.pointed || (at.x >= 0 && at.x < header.width && at.y >= 0 && at.y < foot)
    }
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

    /// Automation: the eye as drawn, and its own press (`NavProbe.pressHeadEye`).
    readonly property alias sectionEye: sectionEye

    Layout.fillWidth: true
    implicitHeight: Theme.rowHeight
    color: Theme.bgElevated
    transform: headerMove
    // Both actions are taken here: left alone, Qt answers them by writing the item's own `expanded`
    // (`QAccessibleQuickItem::doAction`), over the fold its owner holds.
    Accessible.role: header.folds ? Accessible.Button : Accessible.Heading
    Accessible.name: header.caption
    Accessible.expandable: header.folds
    Accessible.expanded: header.showsRows
    Accessible.onPressAction: header.tap()
    Accessible.onToggleAction: header.tap()
    // A HoverHandler: it also fires over the band's tools, so the row highlight covers the header's full clickable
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
            opacity: header.inkFade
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
            visible: header.kind !== ""
            kind: NavKinds.of(header.kind).icon
            opacity: header.inkFade
            // Unavailable greys the mark with the words (規約 §無効); `*Dim` would say something about the kind.
            tint: header.empty ? Theme.textMuted : NavKinds.of(header.kind).tint
            set: "head"
            size: captionLabel.font.pixelSize
            wordBase: captionLabel.baselineOffset + header.capsLift
            Layout.preferredWidth: Theme.iconMd
            Layout.preferredHeight: captionLabel.implicitHeight
            width: Theme.iconMd
            height: captionLabel.implicitHeight
        }
        // An all-capitals heading is centred on its capitals, not on its line box: the UI faces keep more room over
        // the capitals (accents, kanji) than under the baseline, so a centred box stands the words low in the band.
        PlainTextLabel {
            id: captionLabel
            transform: Translate { y: header.capsLift }
            text: header.caption
            opacity: header.inkFade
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
            opacity: header.inkFade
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
        // Writing a remote down. It keeps the section's tint on an empty band: it is the one thing there that can be
        // pressed (規約 §無効). Headless: `nav-add-remote`.
        MarkToolButton {
            id: addRemoteButton
            visible: header.showAddRemote
            enabled: !header.addHeld
            mark: "plus"
            tone: header.addHeld ? Theme.textMuted : NavKinds.of(header.kind).tint
            // The dialog it opens is named by the `…`, the way the chooser's own row names it (デザイン規約 §回数押し の語彙).
            // Held, it says nothing on hover, as the folded rail's `+` (`NavRail`'s `addTip`).
            Accessible.name: Words.addRemote
            tip: addRemoteButton.enabled ? addRemoteButton.Accessible.name : ""
            onClicked: header.addRemoteRequested()
        }
    }
    MouseArea {
        anchors.fill: parent
        // Leave the tool at the end of the band its own: the press stops where its seat begins.
        anchors.rightMargin: addRemoteButton.visible ? header.width - headRow.x - addRemoteButton.x : 0
        enabled: header.takesClick
        onClicked: header.tap()
    }
    // Over the band's press, which would take its own. Gone on an empty band, as on the folded rail's cells: a switch
    // with nothing to take away answers nothing.
    NavEye {
        id: sectionEye
        anchors.verticalCenter: parent.verticalCenter
        visible: header.eye !== "" && !header.empty
        kind: header.kind
        says: header.eye
        handNear: header.handNear
        onClicked: header.graphToggled()
    }
}
