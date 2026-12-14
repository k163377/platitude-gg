pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui
import platitude.ui.face
import platitude.ui.words

/// What each of the band's state badges would like to be drawn at, measured off labels nothing lays out: the badge
/// row stops being laid out when the group folds, and a width read from it then would never let the words back.
Item {
    id: metrics

    visible: false

    /// The worktree of the tab in front, which is where the operation's own words come from. Null while no tab is.
    required property var stateWorktree
    /// Whether the operation also has a second word and a step count, both drawn inside its badge.
    required property bool hasAlso
    required property bool hasStep
    /// The words' floor, in characters (`BandStateGroup.stateMinChars`).
    required property int minChars

    /// Whole pixels: boxes are laid out on whole ones, and a ceiling summed from the fractions comes out under what
    /// the rounded widths add up to — the share-out then finds itself short at exactly the natural width, and every
    /// word elides in a band with room to spare. Windows' faces give these words no fractions, so only the other OSes
    /// show it.
    readonly property int opW: Math.ceil(mOpText.implicitWidth
                                          + (metrics.hasAlso
                                             ? 2 * Theme.spaceXs + mDot.implicitWidth + mOpAlso.implicitWidth : 0)
                                          + (metrics.hasStep ? Theme.spaceXs + mOpStep.implicitWidth : 0))
        + 2 * Theme.spaceXs
    readonly property int conflictW: Math.ceil(mConflict.implicitWidth) + 2 * Theme.spaceXs
    readonly property int identityW: Math.ceil(mIdentity.implicitWidth) + 2 * Theme.spaceXs
    readonly property int oldGitW: Math.ceil(mOldGit.implicitWidth) + 2 * Theme.spaceXs
    readonly property int staleW: Math.ceil(mStale.implicitWidth) + 2 * Theme.spaceXs
    readonly property int lfsW: Math.ceil(mLfs.implicitWidth) + 2 * Theme.spaceXs

    /// **The badge box**, the band's, the card's and the folded `…`'s alike. The words stand on the tab names' baseline
    /// (one line, one baseline — as the panel's words do). The words are capitals only, so the box is cut round the
    /// capitals' ink — the line's descent is air no letter uses, and a line box centred leaves more air on top the
    /// larger the face's ascent: as much air over the cap height as under the baseline, the most of it that fits in the
    /// band's box step (`iconXl`, the `+`'s wash). Whole pixels, so the frame's lines stay sharp and the two airs come
    /// out equal. The drawn dot between two words stands on the capitals' middle too (`capitalsTop`). The capitals as
    /// the face draws them, a whole pixel up (`WordFace.capitalsAt`), as every mark set by the capitals reads them.
    readonly property int capRows: WordFace.capitalsAt(stateFont.font.pixelSize)
    readonly property int air: Math.floor((Theme.iconXl - 2 * Theme.borderWidth - metrics.capRows) / 2)
    readonly property int boxHeight: metrics.capRows + 2 * metrics.air + 2 * Theme.borderWidth
    /// Where the words' baseline stands, down from the box's top.
    readonly property int wordBase: Theme.borderWidth + metrics.air + metrics.capRows
    /// Where a word's line goes in the box so its baseline lands on `wordBase`, for words laid out by a row (a row
    /// cannot be anchored by a baseline).
    readonly property real wordTop: metrics.wordBase - stateFont.ascent
    /// Where a box `height` tall stands its top, down from the top of a word's line, to set its middle on the capitals'
    /// middle as drawn (`WordFace.drawnCapitalTop`): the drawn dot between two words (`DotMark`).
    function capitalsTop(height) {
        return WordFace.drawnCapitalTop(metrics.wordBase, stateFont.font.pixelSize, height) - metrics.wordTop
    }

    /// The narrowest a badge is drawn with words in it. Settled by `settleMinW`: `advanceWidth` is a method, so a
    /// binding on it holds the default font's answer (rules-refs/app-ui.md「`FontMetrics.advanceWidth()` も同じ側」).
    /// Counted in `n`s, not `averageCharacterWidth` (rules-refs/app-ui.md「字数の床の値付けは実測の字送り」). Not what
    /// `window-floor`'s `bandW=` counts: at the window's floor the group folds to its mark (`windowAtFloor`), so that
    /// is `BandStateGroup.foldedWidth`; this floor only decides where the words are given up.
    property real minW: 0
    function settleMinW() {
        metrics.minW = Math.ceil(stateFont.advanceWidth(WordFace.cutGlyph)
                                 + metrics.minChars * stateFont.advanceWidth("n"))
            + 2 * Theme.spaceXs
    }

    FontMetrics {
        id: stateFont
        font.family: Theme.uiFamily
        font.pixelSize: Theme.fontSm
        font.weight: Theme.fontWeightStrong
        // On the font's change too: the initial evaluation still sees the default font.
        onFontChanged: metrics.settleMinW()
        Component.onCompleted: metrics.settleMinW()
    }

    component BadgeWord: Label {
        visible: false
        font.pixelSize: Theme.fontSm
        font.weight: Theme.fontWeightStrong
    }
    BadgeWord {
        id: mOpText
        text: metrics.stateWorktree !== null ? metrics.stateWorktree.opText : ""
    }
    BadgeWord {
        id: mOpAlso
        text: metrics.stateWorktree !== null ? metrics.stateWorktree.opAlso : ""
    }
    BadgeWord {
        id: mOpStep
        text: metrics.stateWorktree === null ? ""
              : qsTr("%1/%2").arg(metrics.stateWorktree.opStep).arg(metrics.stateWorktree.opSteps)
    }
    BadgeWord {
        id: mConflict
        text: Words.badgeConflicts
    }
    BadgeWord {
        id: mIdentity
        text: Words.badgeSetIdentity
    }
    BadgeWord {
        id: mOldGit
        text: Words.badgeOldGit
    }
    BadgeWord {
        id: mStale
        text: Words.badgeStaleGraph
    }
    BadgeWord {
        id: mLfs
        text: Words.badgeNoLfs
    }
    DotMark {
        id: mDot
        visible: false
    }
}
