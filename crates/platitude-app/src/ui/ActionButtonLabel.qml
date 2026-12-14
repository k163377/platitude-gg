import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.face

// The word half of a toolbar action: the wording, a command's flag with drawn dashes, the command's chip, and the
// failure mark. Measured into the widest wording the button ever says, so the toolbar holds still across states.
Item {
    id: btnLabel

    property string text: ""
    /// A git command in git's own spelling, wearing the chip (デザイン規約 §git 用語のコード表記).
    property bool code: false
    /// The line box where this word is one line of a button written on two (`ActionButton.stacked`): the two families
    /// answer a line box differently at one step, so left to the family the mark under it sits a row off its
    /// neighbours. Zero takes the family's own.
    property int lineBox: 0
    /// Heavier only beside a command's mono chips (`TopBar`'s find button): a UI face at the same size reads lighter.
    property int wordWeight: Font.Normal
    /// The wording the box is measured for, and whether it is a command (the two families measure differently).
    property string widestText: ""
    property bool widestCode: false
    /// The button is down to its mark (`ActionButton.folded`). The cell keeps its height: folding gives up the width
    /// alone (`ActionButton.foldedDepth`).
    property bool folded: false
    readonly property int wordCeiling: 240
    /// The whole wording's width, off a hidden label with typed dashes — what a band-laid button folds against
    /// (`ActionButton.foldWidth`): a word there is drawn whole or not at all (`ActionButton.folded`). Not off what is
    /// drawn: the head and the drawn flag change width with the fold, and reading them back is a ring.
    readonly property real wantWidth: btnLabel.phrased ? phraseSeat.implicitWidth
        : Math.min(wanted.implicitWidth, btnLabel.wordCeiling)
    /// What the chip is drawn round and the `!` stands past: the ink. Not the shared box, which would leave a tail
    /// with no word in it.
    readonly property real inkWidth: btnLabel.headRun + btnLabel.flagRoom
    readonly property real headRun: headText.width
    /// How far a command's ground reaches before its letters and past them (`CodeGround.hangBefore` / `hangAfter`);
    /// nothing round plain words. What the button counts as the word's own air: the seat heading it
    /// (`ActionButtonSeat.wordHang`) and the split of the frame's sides (`ActionButton.tailInk`).
    readonly property real hangBefore: btnLabel.code ? ground.hangBefore : 0
    readonly property real hangAfter: btnLabel.code ? ground.hangAfter : 0
    /// The button's own `fg`.
    property color tint: Theme.textPrimary
    /// The last go at this button's action failed.
    property bool alert: false
    property color alertTone: btnLabel.tint
    /// The inner edges of the frame the cell sits in, in this cell's coordinates (`ActionButton.innerTop` /
    /// `innerRight`): what the mark's ink keeps half a gap inside (`WordShoulderMark.frameTop` / `frameRight`).
    property real alertFrameTop: Number.NEGATIVE_INFINITY
    property real alertFrameRight: Number.POSITIVE_INFINITY
    property int fontSize: Theme.fontMd

    // The widest wording's ink and nothing else; the air to the frame is `ActionButton.slack`'s. A trailing gap added
    // here turns a 1px win between wordings into a 5px difference in width, and the pair grows silently when the font
    // changes. Measured from the font even where the flag is drawn, so it stays put whatever rule the flag uses.
    readonly property real box: widest.implicitWidth
    /// A command's flag, set apart so its dashes can be drawn: a mono dash fills its cell, leaving the mark no room
    /// past the widest wording (デザイン規約 §git 用語のコード表記). Drawn as `Rectangle`s — another dash glyph frees
    /// not a pixel; not a wider box to open the room either, which would widen the pair for every state.
    readonly property int flagAt: btnLabel.code ? btnLabel.text.indexOf(" -") : -1
    readonly property bool splitFlag: btnLabel.flagAt > 0
    /// Gap and drawn rules included, off the flag's own row.
    readonly property real flagRoom: btnLabel.splitFlag ? flagRow.implicitWidth : 0
    readonly property string head: btnLabel.splitFlag
        ? btnLabel.text.substring(0, btnLabel.flagAt) : btnLabel.text
    readonly property string flagRest: btnLabel.splitFlag
        ? btnLabel.text.substring(btnLabel.flagAt + 1).replace(/^-+/, "") : ""
    readonly property int dashCount: btnLabel.splitFlag
        ? btnLabel.text.substring(btnLabel.flagAt + 1).length - btnLabel.flagRest.length : 0

    /// A phrase: a command chip, words, and a second chip in its own colour — the commit button's (デザイン規約
    /// §git 用語のコード表記). Empty takes the single-wording path. Not `code`, which is for a label that is the
    /// command whole; a phrase puts words between. Outside the toolbar's shared box (`widestText`): a phrased button
    /// has nobody to share a width with.
    property string phraseHead: ""
    /// The phrase's one number, apart so the words can give way without it.
    property string phraseCount: ""
    property string phraseTail: ""
    property color phraseTailTint: btnLabel.tint
    /// The mark the tail's name wears in front of it, on the chip in the name's ink (デザイン規約 §ref の種別
    /// 「名前の印」); empty for none.
    property string phraseTailMark: ""
    /// A short warning after the phrase's words, in the note's step and colour (`AppMenuItem.note`). Inside the phrase:
    /// a line of its own above a pane-filling button reads as the pane's heading (デザイン規約 §フル interactive rebase).
    property string phraseNote: ""
    property color phraseNoteTint: Theme.warning
    /// The hold's mark on a held phrase button, ahead of the first chip (§回数押し): the seat stands at the row's edge,
    /// far from a centred phrase.
    property int phraseHoldPresses: 0
    property real phraseHoldProgress: 0
    /// At rest what pressing through costs (`ActionButton.holdHue`), a step down while [`phraseHoldOff`]; the words'
    /// over the fill and while waiting.
    property color phraseHoldTint: btnLabel.tint
    property bool phraseHoldOff: false
    /// The face the action is attributed to, at the phrase's end (`… by <face>`); -1 draws none
    /// (デザイン規約 §アバターを与える).
    property int phraseFace: -1
    property string phraseFaceUrl: ""
    /// The author the action keeps where that is someone else, stacked over the face of whoever runs it — the commit
    /// records both (`faceSeat`); -1 draws none. The signature mark stays on the committer's face: the key is theirs.
    property int phraseKeptFace: -1
    property string phraseKeptFaceUrl: ""
    /// The opaque ground the words stand on, which the stacked faces' ring is cut from (`faceSeat`). Off the right
    /// pane, hand in the ground beneath.
    property color ground: Theme.bgSurface
    /// Whatever is laid over `ground` where the words stand (the pointer's wash). The ring wears both layers, or it
    /// reads as a disc behind the front face.
    property color groundOverlay: "transparent"
    /// How many more people the action credits, as the co-author line's `+N`; zero draws none.
    property int phraseMates: 0
    /// The face's signature mark (`SignatureMark.kind`) and its tooltip line; empty draws none.
    property string phraseSignature: ""
    property string phraseSignatureTip: ""
    /// Stands in for the pointer on that mark (hover cannot be injected).
    property bool phraseSignaturePointedAt: false
    /// Whether that line is on screen — the tooltip's own visible, so a cut binding cannot read as green.
    readonly property bool phraseSignatureTipShown: phraseSeat.item !== null && phraseSeat.item.signatureTipShown
    readonly property bool phrased: btnLabel.phraseHead !== ""
    /// The width this cell was given, not the phrase's own: a request for the full width is a floor the pane cannot go
    /// under, and the column would grow with the branch name (`details-fit`). No ring: nothing here feeds it back.
    readonly property real phraseRoom: btnLabel.phrased ? btnLabel.width : 0

    /// Automation: where the plain word's baseline stands, in `item`'s y (`ActionButton.wordBase`).
    function wordBase(item) {
        return headText.mapToItem(item, Qt.point(0, headText.baselineOffset)).y
    }
    /// The word's baseline in this label's y, as a property so a binding follows it: the seat beside the word stands
    /// its mark on it (`ActionButtonSeat.wordBase`).
    readonly property real headBase: headText.y + headText.baselineOffset

    implicitWidth: btnLabel.phrased ? phraseSeat.implicitWidth
                   : btnLabel.folded ? 0
                   : btnLabel.headRun + (btnLabel.splitFlag ? flagRow.width : 0)
    implicitHeight: btnLabel.phrased ? phraseSeat.implicitHeight
                    : btnLabel.lineBox > 0 ? btnLabel.lineBox : headText.implicitHeight
    Layout.maximumWidth: btnLabel.phrased ? Number.POSITIVE_INFINITY : btnLabel.wordCeiling
    // Its own width, not the shared box's (the button's `slack` holds the rest), so the chip and the mark measured off
    // this cell sit on the word. A phrase asks for nothing (see `phraseRoom`).
    Layout.fillWidth: btnLabel.phrased
    Layout.preferredWidth: btnLabel.phrased ? 0 : btnLabel.implicitWidth
    Layout.alignment: Qt.AlignVCenter

    // Measured only. A Label, not TextMetrics, which reports a few pixels tighter than the visible Label. A hidden
    // ruler wears every font setting the drawn word wears — the chip's `wordSpacing`, the weight — or the box comes out
    // wider than the word.
    PlainTextLabel {
        id: widest
        visible: false
        text: btnLabel.widestText
        font.family: btnLabel.widestCode ? Theme.monoFamily : Theme.uiFamily
        font.wordSpacing: btnLabel.widestCode ? WordFace.commandSpacing : 0
        font.pixelSize: btnLabel.fontSize
    }
    // `wantWidth`'s ruler.
    PlainTextLabel {
        id: wanted
        visible: false
        text: btnLabel.text
        font.family: btnLabel.code ? Theme.monoFamily : Theme.uiFamily
        // The drawn weight, or the want is measured in a face the word is not set in (as `widest` above).
        font.weight: btnLabel.wordWeight
        font.wordSpacing: btnLabel.code ? WordFace.commandSpacing : 0
        font.pixelSize: btnLabel.fontSize
    }
    // The plain word's line, which `lineBox` is a box for.
    Label {
        id: lineRef
        visible: false
        text: "Ag"
        font.family: Theme.uiFamily
        font.pixelSize: btnLabel.fontSize
    }
    // The phrase, built only for a label that says one: its chips, face and marks outweigh the rest of a label, and
    // few buttons say a phrase — built always, every label would hold a phrase's parts unseen. Centred here:
    // `centred`'s spacers cannot centre a cell that fills the row; the loader takes the row's own size.
    Loader {
        id: phraseSeat
        active: btnLabel.phrased
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.verticalCenter: parent.verticalCenter
        // The chips hang their ground half a gap past their glyphs, so the row's gaps are plain word spacing.
        sourceComponent: Row {
            id: phraseRow

            readonly property bool signatureTipShown: phraseAvatar.visible ? phraseAvatar.signatureTipShown
                                                                           : shoulderMark.tipShown
            // What gives when the phrase is short of room, in this order (user decision — ask before changing): `+N`,
            // then the app's words, then the ref past half the phrase (`tailShare`), then the command's chip, then
            // `by <face>` (its `+N` with it, its signature mark staying), and the ref last — which branch the commit
            // lands on is the thing to get wrong here, so it keeps a name longest, but a long one takes no more than
            // half the phrase while the command and who commits can stand beside it. Every phrase gives in this order,
            // the commit button's and the stopped operations' ways out alike. Each part gives only once every part
            // before it is down to its least (`given`). `+N` first: the one part whose loss leaves where the commit
            // lands unchanged. The count never gives — the phrase's one number, almost free to keep — nor do the hold
            // mark, the `!` and the note (`%n already pushed`: a count and set words, nothing to grow). The command's
            // chip is cut at its end, as words are; the ref in the middle, since branch names differ at the tail
            // (`feature/…-a` / `feature/…-b`), down to a floor (`Theme.buttonMinWidth`): elided past it a branch name
            // says nothing. A remote-tracking name is to be cut at the end, keeping its remote — no phrase shows one
            // today, and the ref's chip keeps `CodeChip.cutAt`'s default (`middle`), so a phrase that adds one sets it.
            // Nothing is cut before the phrase has taken the frame's whole width.
            /// The parts that never give, each with its following gap — per part, since a `Row` charges a gap only for
            /// a visible child.
            readonly property real phraseFixed:
                (btnLabel.phraseHoldPresses > 0 ? phraseHoldSeat.width + phraseRow.spacing : 0)
                + (phraseAlert.visible ? phraseAlert.width + phraseRow.spacing : 0)
                + (countWord.visible ? countWord.implicitWidth + phraseRow.spacing : 0)
                + (noteWord.visible ? noteWord.implicitWidth + phraseRow.spacing : 0)
            /// The floor of `+N`, the words and `by <face>`: a cut leaves a `…` behind (user decision — ask before
            /// changing). A part gone in silence reaches the reader as a sentence that never said it; each keeps one
            /// mark's width, and `by <face>` and `+N` gone together share one (`by <face> …` says there are more
            /// names).
            readonly property real cutMark: cutRuler.advanceWidth
            readonly property bool faced: btnLabel.phraseFace >= 0
            /// What the signature mark takes on the shoulder of the mark `by <face>` leaves (`shoulderSeat`): half a
            /// gap past it and the tick's ink.
            readonly property real shoulderRoom: btnLabel.phraseSignature === "" ? 0
                : Theme.spaceXs / 2 + Math.ceil(shoulderMark.implicitWidth - shoulderMark.inkAirLeft
                                                - shoulderMark.inkAirRight)
            /// The ref's share of the phrase, which it gives up last: half the phrase, and never under the ref's floor.
            readonly property real tailShare: Math.max(Theme.buttonMinWidth, Math.floor(btnLabel.phraseRoom / 2))
            /// The parts that give, in the order they give: each whole and at its least, the gaps it brings into the
            /// row included. The ref stands twice: what it holds past its share (third), and its share (last); its chip
            /// is handed both.
            readonly property var giving: [
                btnLabel.phraseMates <= 0 ? { "whole": 0, "least": 0 }
                : { "whole": mateFull.implicitWidth + phraseRow.spacing,
                    "least": Math.min(mateFull.implicitWidth, phraseRow.cutMark) + phraseRow.spacing },
                btnLabel.text === "" ? { "whole": 0, "least": 0 }
                : { "whole": midWords.implicitWidth + phraseRow.spacing,
                    "least": Math.min(midWords.implicitWidth, phraseRow.cutMark) + phraseRow.spacing },
                { "whole": Math.max(0, tailWord.wantWidth - phraseRow.tailShare), "least": 0 },
                { "whole": headChip.wantWidth + phraseRow.spacing,
                  "least": Math.min(headChip.wantWidth, Math.ceil(headLeast.advanceWidth) + 1) + phraseRow.spacing },
                // Given way, it leaves the one mark `+N`'s least already holds where there are names to count.
                !phraseRow.faced ? { "whole": 0, "least": 0 }
                : { "whole": byWord.implicitWidth + faceSeat.width + 2 * phraseRow.spacing,
                    "least": (btnLabel.phraseMates > 0 ? 0 : phraseRow.cutMark + phraseRow.spacing)
                             + phraseRow.shoulderRoom },
                { "whole": Math.min(tailWord.wantWidth, phraseRow.tailShare),
                  "least": Math.min(tailWord.wantWidth, Theme.buttonMinWidth) }
            ]
            /// What each giving part is handed, gap included: the room past the parts before it at their least and the
            /// parts after it whole, between its own least and its whole. Every part whole before the phrase has a
            /// width.
            readonly property var given: {
                const parts = phraseRow.giving
                const room = btnLabel.phraseRoom - phraseRow.phraseFixed
                return parts.map((part, at) => {
                    if (btnLabel.phraseRoom <= 0)
                        return part.whole
                    let others = 0
                    for (let i = 0; i < parts.length; i++) {
                        if (i !== at)
                            others += i < at ? parts[i].least : parts[i].whole
                    }
                    return Math.max(part.least, Math.min(part.whole, room - others))
                })
            }
            readonly property bool mateFits: phraseRow.given[0] >= phraseRow.giving[0].whole
            readonly property real midCap:
                btnLabel.text === "" ? 0 : Math.max(phraseRow.cutMark, phraseRow.given[1] - phraseRow.spacing)
            /// The command's chip whole, or cut down to what it is handed (0 = no cap).
            readonly property real headCap: phraseRow.given[3] >= phraseRow.giving[3].whole
                                            ? 0 : phraseRow.given[3] - phraseRow.spacing
            readonly property bool faceFits: phraseRow.given[4] >= phraseRow.giving[4].whole
            readonly property real tailCap: phraseRow.given[2] + phraseRow.given[5]
            readonly property string mateWord: qsTr("+%1").arg(btnLabel.phraseMates)

            spacing: Theme.spaceXs
            // The plain words' baseline, each centred on the row as a word in the window's face is (`lineRef`): the
            // command's chip and the ref's stand on it. Centred on their own boxes, a code face's line box stands its
            // baseline elsewhere (Cascadia Mono a pixel over Noto Sans JP at 14px on Windows). Read off a box the
            // anchors centre as they centre the words (`wordsLine`), not worked out: they stand a box whose height
            // is odd on a whole pixel, half a pixel off the middle (`alignWhenCentered`).
            baselineOffset: wordsLine.y + lineRef.baselineOffset
            // The plain words' line as the row centres it, never shown (`baselineOffset`).
            Item {
                id: wordsLine
                visible: false
                height: lineRef.height
                anchors.verticalCenter: parent.verticalCenter
            }
            // Rulers for the cut mark (`CutMark`, the face's own `…`) and the whole `+N`: both are read to work out who
            // gives, so neither can be an item whose width that answer sets.
            TextMetrics {
                id: cutRuler
                font.family: Theme.uiFamily
                font.pixelSize: btnLabel.fontSize
                text: WordFace.cutGlyph
            }
            PlainTextLabel {
                id: mateFull
                visible: false
                text: phraseRow.mateWord
                font.family: Theme.uiFamily
                font.pixelSize: btnLabel.fontSize
            }
            // The command's chip at its least: its first letter and the mark, in the chip's own face. A pixel more
            // where it is read (`giving`): an elide handed exactly the two glyphs' advance keeps the mark alone.
            TextMetrics {
                id: headLeast
                font: WordFace.commandFont(btnLabel.fontSize, Font.Normal)
                text: btnLabel.phraseHead.substring(0, 1) + WordFace.cutGlyph
            }
            // The hold mark is a letter of the phrase (デザイン規約 §アイコンの席 の名指し): as tall as the plain
            // words' capitals and on the middle they are drawn to (`lineRef`, centred in the row as each word is), in
            // the middle of the seat of their letters, the button's side given back — the padding already parts the
            // mark from the frame (`MarkSeat.leadWidth` / `leadX`).
            Item {
                id: phraseHoldSeat
                visible: btnLabel.phraseHoldPresses > 0
                width: MarkSeat.leadWidth(btnLabel.fontSize, phraseRow.spacing,
                                          headChip.word !== "" && !btnLabel.alert ? headChip.hangBefore : 0)
                height: phraseHold.height
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: WordFace.drawnCapitalDrop(lineRef)
                HoldIcon {
                    id: phraseHold
                    x: MarkSeat.leadX(btnLabel.fontSize, phraseHold.width)
                    size: btnLabel.fontSize
                    progress: btnLabel.phraseHoldProgress
                    presses: btnLabel.phraseHoldPresses
                    tint: btnLabel.phraseHoldTint
                    off: btnLabel.phraseHoldOff
                }
            }
            // A phrase's `!` stands at its left end as the button's icon: inside, it would split the sentence, and the
            // right end is the face's corner, where the signature mark stands
            // (デザイン規約 §git 用語のコード表記「`!` の席」); on the right end's shoulder it would sit by the
            // signature tick and read as one mark, `✓!` (user decision). It heads the words
            // (デザイン規約 §アイコンの席 の文頭記号), on the plain words' line.
            NavIcon {
                id: phraseAlert
                visible: btnLabel.alert
                kind: "bang"
                set: "lead"
                size: btnLabel.fontSize
                wordBase: lineRef.baselineOffset
                tint: btnLabel.alertTone
                width: Theme.iconSm
                height: lineRef.height
                anchors.verticalCenter: parent.verticalCenter
            }
            // Cut at its end as words are, once `+N` and the words are down to their mark and the ref to its share
            // (`headCap`). Character by character: a cut may stand just past a flag's `-` (`merge -…` in a face that
            // keeps it), unlike the corner's version (`BuildLine`) — accepted (user decision).
            CodeChip {
                id: headChip
                spells: "command"
                word: btnLabel.phraseHead
                tint: btnLabel.tint
                size: btnLabel.fontSize
                use: "button"
                cap: phraseRow.headCap
                cutAt: "end"
                anchors.baseline: parent.baseline
            }
            // Invisible when empty: a `Row` charges a gap for a visible child of no width.
            PlainTextLabel {
                id: countWord
                visible: btnLabel.phraseCount !== ""
                text: btnLabel.phraseCount
                color: btnLabel.tint
                font.family: Theme.uiFamily
                font.pixelSize: btnLabel.fontSize
                anchors.verticalCenter: parent.verticalCenter
            }
            // Cut at its end (`CutName`, closed up), down to the mark alone at the floor.
            CutName {
                id: midWords
                closed: true
                cutAt: "end"
                visible: phraseRow.midCap > 0
                width: Math.min(implicitWidth, phraseRow.midCap)
                height: implicitHeight
                text: btnLabel.text
                color: btnLabel.tint
                pixelSize: btnLabel.fontSize
                anchors.verticalCenter: parent.verticalCenter
            }
            PlainTextLabel {
                id: noteWord
                visible: btnLabel.phraseNote !== ""
                text: btnLabel.phraseNote
                color: btnLabel.phraseNoteTint
                font.family: Theme.uiFamily
                font.pixelSize: Theme.fontSm
                anchors.verticalCenter: parent.verticalCenter
            }
            // Capped (`tailCap`): the one part of unbounded length — git takes a branch name of any length. The mark on
            // the chip's own ground, so mark and name give way as one (`CodeChip.mark`).
            CodeChip {
                id: tailWord
                spells: "name"
                word: btnLabel.phraseTail
                tint: btnLabel.phraseTailTint
                mark: btnLabel.phraseTailMark
                size: btnLabel.fontSize
                use: "button"
                cap: phraseRow.tailCap
                anchors.baseline: parent.baseline
            }
            Label {
                id: byWord
                visible: phraseRow.faced && phraseRow.faceFits
                text: qsTr("by")
                color: btnLabel.tint
                font.family: Theme.uiFamily
                font.pixelSize: btnLabel.fontSize
                anchors.verticalCenter: parent.verticalCenter
            }
            // `by <face>`'s face, or two stacked where the action keeps someone else as author (`phraseKeptFace`): the
            // author's in front on the left — the face the graph draws on the commit — and the committer's behind it,
            // a quarter of it showing on the right, where the signature mark keeps its corner. Stacked deep, not side
            // by side (user decision — ask before changing): the pair costs little more than one face, so `by <face>`
            // gives way in a narrow pane barely sooner than a single face does. The front face stands in a ring of
            // the ground (`cut`, `ground`) that cuts into the one behind (user decision): the faces' own rings alone
            // let the two run together.
            Item {
                id: faceSeat
                readonly property bool paired: btnLabel.phraseKeptFace >= 0
                /// The ring round the front face, half a gap; the face behind steps out past it as well, so its
                /// quarter still shows.
                readonly property real cut: Theme.spaceXs / 2
                visible: phraseRow.faced && phraseRow.faceFits
                width: Theme.iconLg + (faceSeat.paired ? Theme.iconLg / 4 + faceSeat.cut : 0)
                height: Theme.iconLg
                // A picture beside words, on their capitals' middle (デザイン規約 §アイコンの席).
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: WordFace.capitalDrop(lineRef)
                // No address, so nothing here is pressable — no pen, no tooltip, only the signature mark: a button
                // holds one target, the phrase. `iconLg`, the graph's node step beside a `fontMd` subject.
                AvatarButton {
                    id: phraseAvatar
                    x: faceSeat.width - phraseAvatar.width
                    face: btnLabel.phraseFace
                    faceUrl: btnLabel.phraseFaceUrl
                    signatureKind: btnLabel.phraseSignature
                    signatureTip: btnLabel.phraseSignatureTip
                    // The stand-in reaches the drawn mark alone (`shoulderMark`): a hidden one asking too takes the
                    // window's one tip.
                    signaturePointedAt: btnLabel.phraseSignaturePointedAt && phraseAvatar.visible
                    // A small face drops its badge a step too, so the badge keeps its share of the face
                    // (`AvatarButton`).
                    badgeInk: Theme.iconXs
                    // Clear of the round face's corner, its ink's top right a pixel short of the frame beside it: how
                    // far out it may stand is the neighbour's to say (`AvatarButton.badgeTopOut`).
                    badgeTopOut: Theme.spaceXs - Theme.borderWidth
                    badgeRightOut: Theme.spaceXs - Theme.borderWidth
                    width: Theme.iconLg
                    height: Theme.iconLg
                }
                // The ring, then the kept author's face: after the committer's, so both are drawn over it.
                Rectangle {
                    visible: faceSeat.paired
                    x: -faceSeat.cut
                    y: -faceSeat.cut
                    width: Theme.iconLg + 2 * faceSeat.cut
                    height: width
                    radius: width / 2
                    color: btnLabel.ground
                    Rectangle {
                        anchors.fill: parent
                        radius: parent.radius
                        color: btnLabel.groundOverlay
                    }
                }
                AvatarButton {
                    visible: faceSeat.paired
                    face: btnLabel.phraseKeptFace
                    faceUrl: btnLabel.phraseKeptFaceUrl
                    width: Theme.iconLg
                    height: Theme.iconLg
                }
            }
            // `+N`, or its mark; and the one mark `by <face>` leaves when it gives, its `+N` with it.
            PlainTextLabel {
                id: mateCount
                visible: btnLabel.phraseMates > 0 && phraseRow.faceFits && phraseRow.mateFits
                text: phraseRow.mateWord
                color: btnLabel.tint
                font.family: Theme.uiFamily
                font.pixelSize: btnLabel.fontSize
                anchors.verticalCenter: parent.verticalCenter
            }
            // …or, short of room for it or with `by <face>` given way, the one mark in their place: in a word's line
            // box, on its baseline (`mateFull`, the same face).
            CutMark {
                visible: phraseRow.faced && !phraseRow.faceFits
                         || btnLabel.phraseMates > 0 && !(phraseRow.faceFits && phraseRow.mateFits)
                height: mateFull.height
                base: mateFull.baselineOffset
                color: btnLabel.tint
                font: mateFull.font
                anchors.verticalCenter: parent.verticalCenter
            }
            // `by <face>` given way, its signature mark stays (user decision — ask before changing): signing on still
            // says, before the press, that git may ask for the key's passphrase (`WipCommitBlock`). On the right
            // shoulder of the mark left in the face's place, as on a name's (デザイン規約 §アイコンの席 の右肩,
            // `CommitAuthorRow`): the `iconSm` box's line, half a gap past the mark, the box's top on the line box's
            // top. The seat is the ink (`shoulderRoom`); the row's gap before it is given back by standing the tick
            // left of it.
            Item {
                id: shoulderSeat
                visible: phraseRow.faced && !phraseRow.faceFits && btnLabel.phraseSignature !== ""
                width: phraseRow.shoulderRoom - phraseRow.spacing
                height: mateFull.height
                anchors.verticalCenter: parent.verticalCenter
                SignatureMark {
                    id: shoulderMark
                    x: Theme.spaceXs / 2 - phraseRow.spacing - shoulderMark.inkAirLeft
                    kind: btnLabel.phraseSignature
                    tip: btnLabel.phraseSignatureTip
                    pointedAt: btnLabel.phraseSignaturePointedAt && shoulderSeat.visible
                    stroke: Metrics.iconStroke * Theme.iconSm / Theme.iconMd
                    width: shoulderMark.implicitWidth
                    height: shoulderMark.implicitHeight
                }
            }
        }
    }
    CutName {
        id: headText
        closed: true
        cutAt: "end"
        visible: !btnLabel.phrased && !btnLabel.folded
        anchors.left: parent.left
        anchors.verticalCenter: parent.verticalCenter
        // Where this word is one of two, onto the plain word's baseline row (`lineRef`), not its own family's centre.
        anchors.verticalCenterOffset: btnLabel.lineBox > 0
            ? Math.floor((btnLabel.lineBox - lineRef.height) / 2 + lineRef.baselineOffset)
              - Math.floor((btnLabel.lineBox - headText.height) / 2 + headText.baselineOffset)
            : 0
        // Not the cell's width, which comes from this (a loop).
        width: Math.min(implicitWidth, btnLabel.wordCeiling)
        text: btnLabel.head
        color: btnLabel.tint
        mono: btnLabel.code
        weight: btnLabel.wordWeight
        // A command's words close up (`WordFace.commandSpacing`): a mono space would stand the flag off as a second
        // word.
        wordSpacing: btnLabel.code ? WordFace.commandSpacing : 0
        pixelSize: btnLabel.fontSize
    }
    // The flag: the mono space's air, a drawn rule per dash (the font's own dash is `borderWidth` thick) with a hair of
    // air after it, and the letters in the font.
    Row {
        id: flagRow
        visible: btnLabel.splitFlag && !btnLabel.folded
        anchors.left: headText.left
        anchors.leftMargin: btnLabel.headRun
        anchors.verticalCenter: headText.verticalCenter
        spacing: 0
        Item {
            width: Theme.spaceXs
            height: headText.height
        }
        Repeater {
            model: btnLabel.dashCount
            Item {
                width: Theme.spaceXs + Theme.borderWidth
                height: headText.height
                Rectangle {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    width: Theme.spaceXs
                    height: Theme.borderWidth
                    color: btnLabel.tint
                }
            }
        }
        PlainTextLabel {
            text: btnLabel.flagRest
            color: btnLabel.tint
            font: WordFace.commandFont(btnLabel.fontSize, Font.Normal)
        }
    }
    // The chip, under the word and its drawn flag rather than the shared box (デザイン規約 §git 用語のコード表記).
    CodeGround {
        id: ground
        z: -1
        visible: btnLabel.code && !btnLabel.folded
        wordStart: headText.x
        wordEnd: headText.x + btnLabel.inkWidth
        // Off the word's step, not the mono line box, which differs per OS (@14px: Cascadia Mono 16, Noto Sans Mono
        // CJK JP 21; `CodeGround`).
        size: btnLabel.fontSize
        // The word's baseline, not the cell's middle: a word moved onto a baseline (`headText`) would leave its ground
        // behind.
        wordBaseline: headText.y + headText.baselineOffset
        use: "button"
    }
    // The failure mark, on the right shoulder of the word it is about, pulled back wherever it would reach the frame
    // (`WordShoulderMark`). In a shared box (`TopBar.widestAction`) only the shorter words get slack: the word that set
    // the box has no room for the `!` and would stand it against the frame.
    WordShoulderMark {
        id: alertMark
        // Folded, the seat wears it instead (`ActionButtonSeat.cornerAlert`); a phrase, at its left end (`phraseAlert`).
        visible: btnLabel.alert && !btnLabel.folded && !btnLabel.phrased
        tint: btnLabel.alertTone
        wordEnd: headText.x + btnLabel.inkWidth
        wordBaseline: headText.y + headText.baselineOffset
        size: btnLabel.fontSize
        bare: !btnLabel.code
        frameTop: btnLabel.alertFrameTop
        frameRight: btnLabel.alertFrameRight
    }
}
