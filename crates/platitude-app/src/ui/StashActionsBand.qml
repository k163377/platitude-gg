import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.face

// The details pane's band while the selected row is a stash, standing in place of `COMMIT` and dressed like
// `PaneHeader`: `STASH` with the stash mark at its left, and at its right the two things git can do with it from here
// — `apply` (keeps the entry) and `pop` (drops it) —, spelled as the stash row's menu spells them, `stash` itself being
// the band's name. In place of `COMMIT`, not under it: a `COMMIT` band with a "this is really a stash" band below
// spends two lines on the heading and makes the wrong word read first. `drop` is not here: it is held on the stash's
// row menus, the left menu's and the graph's, in the same words.
//
// The reflog spelling (`stash@{n}`) is not drawn: what the entry is, three places already say — its message in the box
// below, its name in the left list, its kind in the mark and in `apply` / `pop`. What is left is its place in the
// stack, which the left list says by listing newest first. Not drawn, so not searched for either (`find`'s module
// docs): a row must not light up for a word it does not show.
//
// Chips although the band has no column of them: the graph's stash row already says these in git's
// spelling, and one gesture must not go by two names. At the band's `fontLg`, with its caption: a band's words are
// one size (`DiffPaneHeader`'s `Stage file`), each button seated in the band's height with no padding over and
// under its chip — a chip at `fontLg` in the style's padding is deeper than the band.
Rectangle {
    id: band

    /// The entry the band stands for, by its commit; `""` hides it. Not drawn: the presses name the chosen entry
    /// through the page (`RepoPage.popStash`).
    property string stashRef: ""
    /// A write out may change what `apply` and `pop` take — the tree, the entry they bring back
    /// (`RepoTab.doorWaits("stash-entry", <its commit>)`, `doors::Door::StashEntry`): both go down until it has been
    /// read, so a second `pop` is never out beside the first (`ops::Asked::Pop`) and neither lands on a tree moving
    /// under it. A drop or a rename of another entry does not take them down. Down, they say nothing on hover, as
    /// every button that cannot be pressed (規約 §無効); their names stay.
    property bool held: false

    signal applyRequested()
    signal popRequested()

    /// One box for both words, the two answers to one question: each sized to its own word, the shorter would be the
    /// visibly smaller target (デザイン規約 §余白). Measured off the chips, which are what is drawn.
    readonly property real actBox: Math.max(applyChip.implicitWidth, popChip.implicitWidth)
    /// How far the caption moves up to stand its capitals on the band's middle (`WordFace.capitalDrop`; デザイン規約
    /// §アイコンの席「大文字だけの見出しの語」); its mark goes with it.
    readonly property real capsLift: -WordFace.capitalDrop(stashCaption)
    /// How far the chips move down to stand their words on the caption's baseline: each chip's word is centred in its
    /// button, the caption's capitals on the band's middle. Read off `apply`; `pop` stands beside it alike.
    readonly property real chipDrop: Math.round(stashCaption.y + stashCaption.baselineOffset + band.capsLift
                                                - (applyButton.y + applyChip.y + applyChip.baselineOffset))

    visible: band.stashRef !== ""
    implicitHeight: Theme.headerHeight
    color: Theme.bgElevated
    BandRule { z: 1 }
    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: Theme.spaceXs
        anchors.rightMargin: Theme.spaceXs
        spacing: Theme.spaceXs
        // The heading's mark: a step over its capitals, its box the caption's line so the two share a baseline
        // (デザイン規約 §アイコンの席 の文頭記号の見出し).
        NavIcon {
            kind: "stash"
            tint: Theme.textSecondary
            set: "head"
            size: stashCaption.font.pixelSize
            wordBase: stashCaption.baselineOffset + band.capsLift
            Layout.preferredWidth: Theme.iconMd
            Layout.preferredHeight: stashCaption.implicitHeight
            width: Theme.iconMd
            height: stashCaption.implicitHeight
        }
        CutName {
            id: stashCaption
            closed: true
            cutAt: "end"
            transform: Translate { y: band.capsLift }
            text: qsTr("STASH")
            pixelSize: Theme.fontLg
            weight: Theme.fontWeightStrong
            color: Theme.textSecondary
            // Unlike `PaneHeader`'s, this caption shares its row with the buttons and would paint over them when
            // squeezed.
            Layout.fillWidth: true
        }
        // Each says its git word, drawn on its chip and read out as its name.
        HoverToolButton {
            id: applyButton
            words: "apply"
            padding: Theme.spaceSm
            topPadding: 0
            bottomPadding: 0
            implicitHeight: Theme.headerHeight
            implicitWidth: band.actBox + 2 * padding
            enabled: !band.held
            tip: applyButton.enabled ? qsTr("Apply this stash, keeping it") : ""
            onClicked: band.applyRequested()
            contentItem: CodeChip {
                id: applyChip
                spells: "command"
                word: applyButton.words
                size: Theme.fontLg
                use: "button"
                transform: Translate { y: band.chipDrop }
                // Down, the word takes the disabled colour (デザイン規約 §無効).
                tint: band.held ? Theme.textMuted : Theme.textPrimary
            }
        }
        HoverToolButton {
            id: popButton
            words: "pop"
            padding: Theme.spaceSm
            topPadding: 0
            bottomPadding: 0
            implicitHeight: Theme.headerHeight
            implicitWidth: band.actBox + 2 * padding
            enabled: !band.held
            tip: popButton.enabled ? qsTr("Apply this stash and drop it") : ""
            onClicked: band.popRequested()
            contentItem: CodeChip {
                id: popChip
                spells: "command"
                word: popButton.words
                size: Theme.fontLg
                use: "button"
                transform: Translate { y: band.chipDrop }
                // Down, the word takes the disabled colour (デザイン規約 §無効).
                tint: band.held ? Theme.textMuted : Theme.textPrimary
            }
        }
    }
}
