import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui
import platitude.ui.face

// The dress a git command or a name wears wherever the UI says one as code (デザイン規約 §git 用語のコード表記、§ref
// の種別「文の中の名前」): the spelling in mono, on a faint ground hanging half a gap off either end so the word keeps
// its place in the line — a name behind its kind's mark on the same ground.
//
// The toolbar's fetch / push draw their own: each carries machinery this has no business in (a box for the longest
// wording of a pair, a drawn rule per dash). A menu's rows and a stopped operation's draw their command on the row's
// words' baseline, in the column their rows share (`AppMenuItem`, `OpExitRow`).
Item {
    id: chip

    /// The command or the name, spelled the way git spells it — untranslated.
    property string word: ""
    /// What the word is, said by every chip — never read off its mark or its use (`WordFace.codeFont`): `"command"`,
    /// git's own words, closed up so a command and its flag read as one word (`push -f`); or `"name"`, a ref's, a
    /// path's, a folder's, whose spaces are characters of the name, spelled as a heading and a sentence spell it.
    required property string spells
    /// The word's ink; the ground is the same everywhere.
    property color tint: Theme.textPrimary
    /// The weight and size of the run this sits in, so the chip is not a different word in its sentence.
    property int weight: Font.Normal
    property int size: Theme.fontMd
    /// The widest this chip may be before its word gives way; 0 = no bound. A chip in something of fixed width (the
    /// commit button) hands in what is left, since a branch name has no length limit.
    property real cap: 0
    /// The word gives way to the width a layout hands the chip instead — set once, never with a `cap`: a chip that
    /// read its own width only while its cap was still 0 would close a ring through `implicitWidth` when the cap came.
    property bool cutToWidth: false
    /// A mark ahead of the word on the same ground — the ref's kind where the word is a ref's name (デザイン規約 §ref の種別
    /// 「名前の印」), so mark and name read and give way as one; empty for none. A sign on the word (§アイコンの席 の修飾),
    /// in its kind's colour — the word's where that is grey or on a fill (`NavIcon.inkBeside`).
    property string mark: ""
    property color markTint: wordMark.inkBeside(chip.tint)
    /// The room the mark takes before the word: the seat (`MarkSeat`), or where chips stand under sentences, the seat
    /// as a sentence lays it out, so the names start on one x (`AppMenuItem.refCell` — デザイン規約 §メニュー). The mark
    /// stands in its middle, and the ground starts at its head: the seat holds the mark's air.
    property real markCell: wordMark.wordCell
    /// The mark's cell, nothing without one.
    readonly property real markRoom: chip.mark !== "" ? chip.markCell : 0

    /// Whether the word is a field a reader can drag over (規約 §右のペインの字は掴める). Off by default, and it has
    /// to be: a chip stands inside buttons as their `contentItem` (`ActionButtonLabel` / `StashActionsBand`), and a
    /// field takes the press wherever it is drawn, so the button under it could not be pressed
    /// (`tests/qml/tst_hashplate.qml`). On only where the chip is the value (`SettingsAppPane`'s git version).
    property bool grabbable: false
    /// What the chip's word is to its line (`CodeGround.use`): a word among words, or a button's word.
    property string use: "inline"
    /// How far the ground reaches before the chip's box: a word's half gap (`CodeGround.hangBefore`); none for a name
    /// behind its mark, whose ground starts at the seat's head, the chip's own. What stands before the chip counts it
    /// as the chip's air (a hold mark's seat: `AskBar`, `ActionButtonLabel`).
    readonly property real hangBefore: -chipGround.x

    /// Where a word that will not fit gives way: its mark's way (`WordFace.nameCutAt` — a remote's name at its end,
    /// any other in the middle), or `end` where the caller says so: a line cut at the end (`CodeLine`), or a phrase's
    /// command (`ActionButtonLabel`'s head chip), whose head is the git verb.
    property string cutAt: WordFace.nameCutAt(chip.mark)
    /// Whether the word gave way (`cap`, `cutToWidth`): the hover gives it back.
    readonly property bool cut: wordLabel.width + 0.5 < wordLabel.implicitWidth
    /// What the whole word would take, cap or no cap — what a caller sharing out room asks for, since `implicitWidth`
    /// is already the answer to that sharing (reading it back closes a ring).
    readonly property real wantWidth: chip.markRoom + wordLabel.implicitWidth
    /// The word as drawn: cut where it gave way.
    readonly property string shownWord: chip.cut ? wordShown.elidedText : chip.word
    /// Where the cut word's `…` stands in `shownWord` and how much of the word it kept either side (`WordFace.cutOf`);
    /// null for a whole word. A cut is drawn in pieces: the code face's head and tail round the cut mark, in the room
    /// the elide kept for that face's `…` (`CutPieces`, `CutMark`) — and a cut whose `…` cannot be told is drawn as
    /// the elide spelled it, in the same pieces' place: the word given way is never drawn by nothing.
    readonly property var cutFound: chip.cut ? WordFace.cutOf(chip.word, chip.shownWord) : null
    /// What the chip draws: the mark's room and the word, in pieces where it was cut (`CutPieces`) — short of the
    /// width it was given where the cut drops a whole glyph, so what stands after it closes up to its ground
    /// (`CodeLine`).
    readonly property real drawnWidth: chip.markRoom + (chip.cut && cutPieces.item !== null
                                                        ? cutPieces.item.implicitWidth : wordLabel.paintedWidth)
    /// The code face's own line at the chip's size, whatever the word holds: a line laid out with a face the code face
    /// falls back to (Japanese, Hangul, an emoji) takes that face's ascent and descent, and a chip as tall as its word
    /// stood its word and ground 2px lower than a Latin one's in a row standing them by their tops (12px). The word
    /// stands on this line's baseline (`wordLabel`), its ink past the box where a fallback face's is.
    readonly property real lineHeight: Math.ceil(wordFace.height - 1e-6)

    implicitWidth: chip.cap > 0 ? Math.min(chip.drawnWidth, chip.cap) : chip.markRoom + wordLabel.implicitWidth
    implicitHeight: chip.lineHeight
    /// The word's, so a row can stand a sentence beside the chip on its baseline (`AskBar`, `OpExitCard`). The
    /// label's: a `grabbable` chip draws its word in a field instead, which stands its words by its own rule
    /// (`LineText`).
    baselineOffset: wordLabel.y + wordLabel.baselineOffset

    // The word as drawn — behind the mark's seat, which starts at the chip's head, and to the cut mark where the word
    // was cut at its end — and the ground works out its ends (`CodeGround`).
    CodeGround {
        id: chipGround
        wordStart: chip.markRoom
        wordEnd: chip.drawnWidth
        seatStart: chip.mark !== "" ? 0 : NaN
        name: chip.shownWord
        face: wordFace
        // Where the cut mark is drawn, where nothing of the word stands right of it: a word on a line set right to left
        // is cut at its left.
        cutMarkAt: chip.cutFound !== null && chip.cutFound.tail === 0 && cutPieces.item !== null
                   && cutPieces.item.endsOnMark ? cutPieces.x + cutPieces.item.markX : NaN
        cutRuler: cutPieces.item !== null ? cutPieces.item.markRuler : null
        // The baseline of the word as drawn: the field's where it draws the word (`grabbable`).
        wordBaseline: wordField.item !== null ? wordField.y + wordField.item.baselineOffset
                                          : wordLabel.y + wordLabel.baselineOffset
        size: chip.size
        use: chip.use
    }
    /// The word's face, for where its ink ends (`CodeGround`).
    FontMetrics {
        id: wordFace
        font: wordLabel.font
    }
    /// The word cut as the label cuts it (`shownWord`), laid out only where it was cut.
    TextMetrics {
        id: wordShown
        font: wordLabel.font
        elide: chip.cutAt === "end" ? Text.ElideRight : Text.ElideMiddle
        elideWidth: wordLabel.width
        text: chip.cut ? chip.word : ""
    }
    // The mark, its box the word's line, so the two stand on one baseline, and the room before the word.
    NavIcon {
        id: wordMark
        visible: chip.mark !== ""
        x: 0
        y: wordLabel.y
        width: chip.markCell
        height: wordLabel.height
        kind: chip.mark !== "" ? chip.mark : "branch"
        set: "sign"
        size: chip.size
        wordBase: wordLabel.baselineOffset
        nameAir: WordFace.nameAir(wordFace, chip.shownWord)
        tint: chip.markTint
    }
    PlainTextLabel {
        id: wordLabel
        // Hidden where the field below draws the word, so it is drawn and pressed once, and where the word is cut,
        // which the pieces below draw; kept, since every measurement this chip makes is read off it and a `Text` lays
        // out while invisible.
        visible: !chip.grabbable && !chip.cut
        anchors.left: parent.left
        anchors.leftMargin: chip.markRoom
        // On the code face's baseline in the chip's line (`implicitHeight`), that line in the chip's middle.
        y: Math.round((chip.height - chip.lineHeight) / 2) + wordFace.ascent - wordLabel.baselineOffset
        // A word that will not fit gives way where `cutAt` says (`cut`, drawn by the pieces below).
        width: chip.cutToWidth ? Math.min(implicitWidth, chip.width - chip.markRoom)
             : chip.cap > 0 ? Math.min(implicitWidth, chip.cap - chip.markRoom) : implicitWidth
        text: chip.word
        color: chip.tint
        // The code face as the word spells it (`spells`): every ruler, cut and field below takes this font.
        font: WordFace.codeFont(chip.spells, chip.size, chip.weight)
    }
    // The cut word, in pieces on the label's line: the head and tail in the code face, the cut mark between them.
    // Built only for a word that gave way: a chip stands on every plan row and menu row.
    Loader {
        id: cutPieces
        active: !chip.grabbable && chip.cut
        x: wordLabel.x
        y: wordLabel.y
        height: wordLabel.height
        sourceComponent: CutPieces {
            height: cutPieces.height
            origin: cutPieces.x
            wordBase: wordLabel.baselineOffset
            whole: chip.word
            text: chip.shownWord
            color: chip.tint
            font: wordLabel.font
        }
    }
    /// Automation only: the word is in a field — a picture cannot say it (`settings-sweep`).
    readonly property bool grabbed: wordField.item !== null && wordField.item.grabs
                                    && wordField.item.text === chip.word && chip.word !== ""

    // The same word in a field (`grabbable`), loaded only where asked for: a chip is drawn per plan row and button,
    // and a field is six items. Spelled from the same values as the label, word spacing included, so the ground
    // measured off the label fits it.
    Loader {
        id: wordField
        active: chip.grabbable
        anchors.left: wordLabel.left
        anchors.verticalCenter: wordLabel.verticalCenter
        width: wordLabel.width
        height: wordLabel.implicitHeight
        sourceComponent: LineText {
            text: chip.word
            color: chip.tint
            mono: true
            pixelSize: chip.size
            weight: chip.weight
            wordSpacing: WordFace.codeSpacing(chip.spells)
            cutAt: "middle"
            // The chip's own ground, for the cut mark.
            ground: Theme.bgHover
        }
    }
}
