import QtQuick
import platitude.ui
import platitude.ui.face

// A name behind its kind's mark as one code chip, cut in the middle to the width it is given (デザイン規約 §ref の種別
// 「文の中の名前」): the run a band, a tab or a row draws where it names a worktree (`TabTreeMark`, `CarriedPane`,
// `DiffPaneHeader`, the uncommitted row `GraphRowDelegate.carriedRun`) or a file (`DiffPaneHeader`'s path) — so a fix
// to the run (the mark's `inkBeside`, the mono `CutName`, the ground) reaches them all. The mark in its kind's colour,
// the name in the code face, both on one ground from the head of the mark's seat, which holds the mark's air, to half
// a gap past the name's ink (`WordFace.groundEnd`).
//
// The width ceiling is each caller's: `TabTreeMark` takes what its holder hands it (a tab its share of the band; a
// holder with no ceiling of its own — the panel, a menu row — the name ceiling, `cappedWidth` / `capWidth`),
// `CarriedPane` `Math.min(implicitWidth, parent.width)`, `DiffPaneHeader` a quarter of the header for the worktree and
// the rest for the path, the uncommitted row `markCell + carriedNameMax`. Whether it was cut: `cutting`.
Item {
    id: run

    property string name: ""
    /// The mark's `NavIcon` kind: `tree`, or `home` for the repository's own worktree; `file` for a file's path.
    property string kind: "tree"
    property real pixelSize: Theme.fontMd
    property int weight: Font.Normal
    /// The name's colour: plain, or the line's where that line cannot be pressed (`Words.nameInk`).
    property color color: Theme.textPrimary
    /// The name in a field the reader can take away (規約 §右のペインの字は掴める) instead of drawn in pieces: cut in its
    /// middle by clipping, the whole name kept for a copy (`LineText`). The mark stays outside the field, so a copy is
    /// the name alone (§アイコンの席「コピーに印は写さない」).
    property bool grabbable: false
    /// The colour under the run, which the field's cut mark stands on with the code ground over it (`LineText.ground`).
    property color ground: Theme.bgBase

    /// Whether the name was cut to the width the run was given.
    readonly property bool cutting: run.field !== null ? run.field.clipped : nameCut.cutting
    /// The mark's seat ahead of the name.
    readonly property real markCell: runMark.wordCell
    /// The name's whole width, uncut.
    readonly property real nameWidth: run.field !== null ? run.field.implicitWidth : nameCut.implicitWidth
    /// The field the name is drawn in (`grabbable`), once it is built; `null` otherwise.
    readonly property LineText field: run.grabbable ? nameField.item as LineText : null
    /// The name's baseline in the run: the field's where it draws the name.
    readonly property real nameBase: run.field !== null ? run.field.baselineOffset : nameCut.baselineOffset
    /// Where the name's advance ends in the run, for the ground's end.
    readonly property real nameEnd: run.field !== null ? nameField.x + run.field.wordsEnd
                                                       : nameCut.x + nameCut.inkWidth

    implicitWidth: run.markCell + run.nameWidth
    implicitHeight: run.field !== null ? run.field.implicitHeight : nameCut.implicitHeight
    baselineOffset: run.nameBase

    /// The code face at the run's size, for where the name's ink ends (`WordFace.groundEnd`).
    FontMetrics {
        id: codeFace
        font.family: Theme.monoFamily
        font.pixelSize: run.pixelSize
        font.weight: run.weight
    }
    // A name on a line of its own stands as a button's word does (`CodeGround.shortFoot`): most names have no
    // descender, and the whole foot hangs under them (the diff band's `notes.txt` at `fontLg`).
    CodeGround {
        id: nameGround
        visible: run.name !== ""
        x: runMark.x
        width: WordFace.groundEnd(codeFace, run.name, run.nameEnd) - x
        wordBaseline: run.baselineOffset
        size: run.pixelSize
        shortFoot: true
    }
    // A sign on the name (デザイン規約 §アイコンの席 の修飾): its box is the name's line, so the two stand on one
    // baseline, and its width the seat (`MarkSeat`), its ink in the seat's middle.
    NavIcon {
        id: runMark
        x: 0
        width: runMark.wordCell
        height: run.height
        kind: run.kind
        set: "sign"
        size: run.pixelSize
        wordBase: run.nameBase
        nameAir: WordFace.nameAir(codeFace, run.name)
        tint: runMark.inkBeside(run.color)
    }
    CutName {
        id: nameCut
        visible: !run.grabbable
        x: run.markCell
        width: Math.max(0, run.width - run.markCell)
        height: run.height
        // Nothing to cut where the field draws the name.
        text: run.grabbable ? "" : run.name
        pixelSize: run.pixelSize
        weight: run.weight
        mono: true
        color: run.color
    }
    // Loaded only where asked for: a run stands in every tab and carried row, and a field is six items.
    Loader {
        id: nameField
        active: run.grabbable
        x: run.markCell
        width: Math.max(0, run.width - run.markCell)
        height: run.height
        sourceComponent: LineText {
            text: run.name
            color: run.color
            mono: true
            pixelSize: run.pixelSize
            weight: run.weight
            cutAt: "middle"
            ground: run.ground
            // The cut mark's patch wears the code ground only over the ground's own band.
            groundOverlay: nameGround.color
            overlayTop: nameGround.y - nameField.y
            overlayHeight: nameGround.height
        }
    }
}
