pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.face
import platitude.ui.words

// The diff pane's header band: which file is open, the one word that stages the whole of it, and the way out.
Rectangle {
    id: header

    /// What the pane is showing; empty when nothing is open.
    required property string title
    /// How many lines the rows add and remove, `+x` and `-y`, whole and cut to thousands (`DiffModel.tallyPlus` /
    /// `tallyMinus` / `tallyPlusCut` / `tallyMinusCut`), said after the path (`LineTally`).
    required property string tallyPlus
    required property string tallyMinus
    required property string tallyPlusCut
    required property string tallyMinusCut
    /// Whether the shown diff is a worktree file (stageable), which side it is, whether git stopped on it, and
    /// whether a write is running (`DiffPane`).
    required property bool fromWorktree
    required property bool staged
    /// Whether the file is this window's own to write (`DiffPane.writable`); the stage word stands only then
    /// (デザイン規約 §別の worktree を読む).
    required property bool writable
    /// The worktree the file belongs to, where it is not this window's — said after the path, which leads
    /// (デザイン規約 §別の worktree を読む; user decision — ask before changing): the band is there for the path, and the
    /// worktree follows in the phrase it has everywhere: `DIFF <file mark><path> +x -y — <mark><name>`. One space
    /// between caption and path (user decision: `DIFF` is the band's name, the path its content); the dash heading the
    /// worktree's phrase is the band's only separator.
    required property string worktreeName
    /// That worktree is the repository's own: the name wears the house (規約 §ref の種別「名前の印」).
    property bool worktreeHome: false
    required property bool conflicted
    required property bool busy
    /// Why git would turn the stage word down for good — the file's row's mark says the same (`WipPane.stageWhy`: a
    /// file needing Git LFS where git cannot run it) —; empty where nothing does.
    property string refusedWhy: ""
    /// Whether the rows are read as two columns (`DiffModel.split`) — what the toggle shows (`DiffViewToggle`).
    required property bool split

    /// The band's sweep hand, named so a run can enter it (as a card's is at `<card>.background.pad`).
    property alias pad: headerHand
    /// Automation: the toggle itself, so a run flips the view where a press does (`_PGG_AUTO_ACT=diff-split`).
    readonly property alias viewToggle: viewToggle
    /// Whether the path is cut — the output side, which a picture of a wide pane cannot answer.
    readonly property alias cut: titleRun.cutting
    /// Automation: whether the stage word is there to press, read off the button — `writable` would go green with
    /// the button unwired.
    readonly property bool stageOffered: stageFileButton.visible && stageFileButton.enabled
    /// How far the caption's row moves up to stand the capitals of `DIFF` on the band's middle
    /// (`WordFace.capitalDropOf`; デザイン規約 §アイコンの席「大文字だけの見出しの語」), the path and the dash
    /// with it on their one baseline. Read off the caption's row, which stands in the band's middle.
    readonly property real capsLift: -WordFace.capitalDropOf(captionWord.y + captionWord.baselineOffset,
                                                             captionWord.font.pixelSize, captionRow.height)
    /// Whether the tally says its counts cut to thousands: where the whole phrase, the tally whole, is wider than the
    /// room the band's end trio leaves it — the path would be cut first (user decision — ask before changing). Read
    /// off what each part would take whole (`implicitWidth`) and the trio's place, neither of which the choice moves.
    readonly property bool tallyCut: header.phraseWhole > viewToggle.x - 2 * headerRow.spacing
    /// What the phrase takes with nothing in it cut: caption, path and the whole tally, and the worktree's dash and
    /// name at the most its seat gives it.
    readonly property real phraseWhole: captionWord.implicitWidth + captionRow.spacing + titleRun.implicitWidth
                                        + (tallyWhole.shown ? captionRow.spacing + tallyWhole.implicitWidth : 0)
                                        + (header.worktreeName === "" ? 0
                                           : captionRow.spacing + worktreeDash.implicitWidth + phraseRow.spacing
                                             + Math.min(worktreeRun.implicitWidth, header.width / 4))
    /// The caption's baseline in the band's row, lifted: where the band's other words stand.
    readonly property real captionBase: phraseRow.y + captionRow.y + captionWord.y + captionWord.baselineOffset
                                        + header.capsLift
    /// How far `Stage file`'s word moves down onto the caption's baseline from its button's middle, to a whole pixel —
    /// taken out of the button's padding, so the wash keeps the band.
    readonly property real stageDrop: stageFileButton.lineWord === null ? 0
        : Math.round(header.captionBase - (stageFileButton.y + stageFileButton.lineWord.headBase
                                           + (stageFileButton.height - stageFileButton.lineWord.height) / 2))

    signal stageFileRequested()
    signal closeRequested()
    signal splitChosen(bool split)

    /// Automation: how far apart the caption and the path stand, baseline to baseline. A label and a field in the code
    /// face are two boxes of two faces' leading (`LineText`), and centred each on its own they read as two lines.
    function captionApart() {
        return Math.abs(captionWord.mapToItem(header, Qt.point(0, captionWord.baselineOffset)).y
                        - titleRun.mapToItem(header, Qt.point(0, titleRun.baselineOffset)).y)
    }
    /// Automation: the same between the caption and `Stage file`'s word — a label and a button set by their middles.
    function stageApart() {
        return Math.abs(captionWord.mapToItem(header, Qt.point(0, captionWord.baselineOffset)).y
                        - stageFileButton.wordBase(header))
    }

    implicitHeight: Theme.headerHeight
    color: Theme.bgElevated
    // The tally as it stands whole, never drawn: what `phraseWhole` counts whichever form is shown.
    LineTally {
        id: tallyWhole
        visible: false
        plus: header.tallyPlus
        minus: header.tallyMinus
        pixelSize: Theme.fontLg
    }
    // The row under it can be a hunk heading of the same colour (デザイン規約 §diff の中のステージ).
    BandRule { z: 1 }
    // The band's air hands presses to the path (規約 §右のペインの字は掴める). Under the row, so the buttons keep
    // their presses. Headless: `diff-band-sweep`, with `details_width = 1100` seeded so the path is cut.
    SweepPad {
        id: headerHand
        anchors.fill: parent
        content: headerRow
    }
    RowLayout {
        id: headerRow
        anchors.fill: parent
        // The centre pane's step on the left, where the notices under it start their words (`DiffFileNotices`); the
        // pane's inner step on the right, as every band's: the toggle and the `✕` then end where the other bands' end
        // marks do (デザイン規約 §アイコンの席「④ の席」— the band's end tools stand inside its padding).
        anchors.leftMargin: Theme.spaceSm
        anchors.rightMargin: Theme.spaceXs
        spacing: Theme.spaceSm
        // Caption and path with no separator between them; the band's one separator is the dash before the worktree.
        RowLayout {
            id: phraseRow
            Layout.fillWidth: true
            spacing: Theme.spaceXs
            // The band's own words, set on one baseline. A label and a field in the code face are two boxes of two
            // faces' leading (`LineText`), and centred in the row each on its own, the pixels between them round two
            // ways. **In a layout of their own**: a layout does not round what it sets by baseline, so beside
            // something deeper than the words (the worktree's name) they would stand on half pixels.
            // The whole phrase at `fontLg`, as every pane's band (`PaneHeader`): the hunk headings' words under it are
            // buttons at `fontMd` (`DiffRowDelegate`), and the pane's name stands over what it holds.
            RowLayout {
                id: captionRow
                Layout.fillWidth: true
                spacing: Theme.spaceXs
                transform: Translate { y: header.capsLift }
                Label {
                    id: captionWord
                    Layout.alignment: Qt.AlignBaseline
                    text: qsTr("DIFF")
                    font.pixelSize: Theme.fontLg
                    font.weight: Theme.fontWeightStrong
                    color: Theme.textSecondary
                }
                // The path is a name: as code behind the file's mark (デザイン規約 §ref の種別「ファイルの名前の印」), a
                // step down with the band's words (`Words.nameInk`), as the worktree's name after it. In a field the reader
                // can copy from (規約 §右のペインの字は掴める), cut in the middle: both ends tell a path apart, and the
                // field keeps the whole path, so a copy never carries the `…` or the mark.
                NameRun {
                    id: titleRun
                    Layout.alignment: Qt.AlignBaseline
                    // Takes the slack but no more than the path, or the worktree's name after it strands at the far
                    // edge.
                    Layout.fillWidth: true
                    Layout.maximumWidth: titleRun.implicitWidth
                    name: header.title
                    kind: "file"
                    grabbable: true
                    pixelSize: Theme.fontLg
                    weight: Theme.fontWeightStrong
                    color: Words.nameInk(Theme.textSecondary)
                    ground: Theme.bgElevated
                }
                // What the rows add and remove, after the path it counts, as each hunk's heading says its own
                // (`LineTally`): at the band's size, not a name's weight, in a field of its own the reader copies from
                // as from the path. Never cut: where the whole would cut the path it says its thousands (`tallyCut`),
                // and the path cuts past that.
                LineTally {
                    id: tallyWords
                    Layout.alignment: Qt.AlignBaseline
                    visible: tallyWords.shown
                    plus: header.tallyCut ? header.tallyPlusCut : header.tallyPlus
                    minus: header.tallyCut ? header.tallyMinusCut : header.tallyMinus
                    pixelSize: Theme.fontLg
                }
                // Whose file: a dash, then the mark and the name, as everywhere a worktree is named (デザイン規約
                // §別の worktree を読む). Outside the field, so a copied path stays a path.
                Label {
                    id: worktreeDash
                    Layout.alignment: Qt.AlignBaseline
                    visible: header.worktreeName !== ""
                    text: "—"
                    font.pixelSize: Theme.fontLg
                    color: Theme.textSecondary
                }
            }
            // A quarter of the band at most, so a long worktree name cannot push the path off; it cuts its own middle.
            // As code behind its mark (`NameRun`), a step down with the band's words (`Words.nameInk`). Centred in its
            // seat and not lifted with the caption, as the carried band's name (`CarriedPane`): centred, it stands on
            // the lifted caption's baseline (Windows headless, `carried-read topic --preset carried`).
            NameRun {
                id: worktreeRun
                visible: header.worktreeName !== ""
                Layout.preferredHeight: Theme.rowHeight
                Layout.maximumWidth: header.width / 4
                name: header.worktreeName
                kind: header.worktreeHome ? "home" : "tree"
                pixelSize: Theme.fontLg
                weight: Theme.fontWeightStrong
                color: Words.nameInk(Theme.textSecondary)
            }
        }
        // The band's spare room goes to this spacer: a layout with room nothing takes spreads it between its items.
        // The three after it say `fillWidth: false`, since a nested layout fills by default. **The band's right end is
        // one trio** (user decision — ask before changing): the toggle pair, `Stage file`, the `✕`, all pushed to the
        // right end, `spaceSm` (the band's step) between them. The toggle stands on every diff (`DiffViewToggle`).
        Item { Layout.fillWidth: true }
        DiffViewToggle {
            id: viewToggle
            Layout.fillWidth: false
            split: header.split
            onChosen: split => header.splitChosen(split)
        }
        // The pane's one standing colour word (デザイン規約 §diff の中のステージ). An `ActionButton`: a `HoverToolButton`
        // wears only the colours the palette routes, not a tone of its own. Headless `hunk-tools` (`caption=` /
        // `stage=`: the band's `DIFF`, its path and this word on one baseline). Do not line its right end up with the
        // hunks' `Stage hunk`: it ends further in by the `✕` beside it (25px left of the hunk's word), and the band's
        // divider makes it read as the right end of another box.
        // At the band's `fontLg`, with the caption and path: the band's words are one size. Seated in the band's height
        // — the style's padding round a `fontLg` line is deeper than the band, and a button deeper than the row pushes
        // the whole row down — and its word on the caption's baseline (`stageDrop`), not on its box's middle: a box in
        // the middle leaves the word low by the room under its baseline.
        ActionButton {
            id: stageFileButton
            Layout.fillWidth: false
            implicitHeight: Theme.headerHeight
            topPadding: Math.max(0, 2 * header.stageDrop)
            bottomPadding: Math.max(0, -2 * header.stageDrop)
            font.pixelSize: Theme.fontLg
            visible: header.fromWorktree && header.writable
            // On a conflicted file the same `git add` marks it resolved (デザイン規約 §diff の中のステージ).
            words: header.conflicted ? qsTr("Mark resolved")
                   : header.staged ? qsTr("Unstage file") : qsTr("Stage file")
            tone: header.staged ? Theme.minusFg : Theme.plusFg
            enabled: !header.busy && header.refusedWhy === ""
            // Off, it says why (§無効) — git's refusal first, which outlasts the wait —: what a press would do is no
            // answer to a press that does nothing.
            tip: header.refusedWhy !== "" ? header.refusedWhy
                 : header.busy ? Words.otherCommandRunning
                 : header.conflicted ? qsTr("Takes the file as it stands now")
                 : header.staged ? qsTr("Unstage the whole file at once") : qsTr("Stage the whole file at once")
            onActivated: header.stageFileRequested()
        }
        // The third of the band's end trio, in the toggle pair's seat: `iconXl` wide and band-tall, so a hand along the
        // band's end meets three targets of one size. The mark is every bar's `✕`, a step down, and its wash stays its
        // own circle (デザイン規約 §寸法「閉じる印」).
        CloseToolButton {
            Layout.fillWidth: false
            Layout.fillHeight: true
            seat: Theme.iconXl
            topInset: Math.round((height - Theme.iconLg) / 2)
            bottomInset: topInset
            // Written out: the shared button binds the sides to `topInset`, which here would narrow the wash below
            // every bar's `iconLg` disc.
            leftInset: (Theme.iconXl - Theme.iconLg) / 2
            rightInset: leftInset
            Accessible.name: qsTr("Close the diff")
            onClicked: header.closeRequested()
        }
    }
}
