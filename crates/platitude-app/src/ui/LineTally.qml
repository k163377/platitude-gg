import QtQuick
import platitude.ui
import platitude.ui.words

// How many lines a reading adds and removes, `+x -y`: the `+` count in `plusFg`, the `-` count in `minusFg` (the `+`
// and `−` marks' own colours, as the file list's `A` and `D` — デザイン規約 §diff の省略を開く, user decision), a
// space apart; both in `sleepInk` while asleep (`awake`). All a hunk's heading says (`DiffRowDelegate`, at its
// buttons' `fontMd`, asleep with their words), and what the DIFF band says after the path (`DiffPaneHeader`, always
// awake). The words come spelled from Rust (`encode::Tally::words`) — a row's binding asks no singleton
// (rules-refs/app-ui.md, `GitFacts`). Says nothing where no line changes: `shown` is false, and the reader leaves it
// out.
//
// One field the reader can take away (デザイン規約 §右のペインの字は掴める, user decision): a drag takes `+x -y` as
// the two words read, which two fields side by side could hand over only one at a time. Set as markup in both states:
// a field of plain text stands its words where a label's stand, one of markup on the face's leading (`LineText`), and
// the count would move as the pointer comes and goes. Its box holds the leading: a holder sets it on the baseline of
// the words beside it, not on the middle of its row.
LineText {
    id: tally

    /// `+x` and `-y` as spelled, whole or cut to thousands; both empty where no line changes.
    required property string plus
    required property string minus
    /// The counts in their colours; asleep, both in `sleepInk` — a heading's while the pointer is in another hunk
    /// (user decision — ask before changing).
    property bool awake: true
    property color sleepInk: Theme.textSecondary
    /// Whether there is anything to say.
    readonly property bool shown: tally.plus !== ""

    text: tally.shown ? tally.plus + " " + tally.minus : ""
    markup: tally.shown ? tally.inked(tally.plus, Theme.plusFg) + " " + tally.inked(tally.minus, Theme.minusFg) : ""
    color: tally.sleepInk

    /// One count as markup, in `ink` while awake.
    function inked(count, ink) {
        return "<font color=\"" + (tally.awake ? ink : tally.sleepInk) + "\">" + Words.inked(count) + "</font>"
    }
}
