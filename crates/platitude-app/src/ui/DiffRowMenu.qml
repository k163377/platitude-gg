pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui

// The right-click on the diff's own text (デザイン規約 §diff の中身をコピーする). The two copy rows act on the selection,
// settled before this is asked for (`DiffTextSelect.askMenu`): `Copy` takes the washed new side, `Copy removed lines`
// the old side's whole lines — they have no wash, so nothing on screen points at part of one. Each row only where it
// has something to take. Under them the path card stands on the diff's file whatever the selection holds, its
// reference on the new file's lines the selection names (`standPaths`); the GITHUB card under that on a commit's file
// only.
//
// `Copy` is one word: the selection shows what it takes (デザイン規約 §メニュー「行が自分で示しているもの(右クリックした行のコミット)は行に任せる」);
// `Copy full hash` names its object because its row points at nothing. `removed`, not `deleted` (GitKraken's): in this
// app delete is the word of the operations that take things away. The count is the noun's number, as the path card's
// rows. Ctrl+C is the same `Copy` (`DiffPane`'s key handler).
//
// An `Item` because a menu measures the window through the item it was declared under (`AppMenu.ownerItem`).
Item {
    id: diffRowMenu

    required property DiffModel diffModel

    /// Text on its way to the clipboard; the page owns the clipboard.
    signal copyRequested(string text)

    /// Decided as it opens and held while it stands (規約 §メニュー).
    property bool canCopy: false
    property int removed: 0

    /// The card is on screen — what the page reads to know hover is behind a menu (デザイン規約 §メニュー). A plain
    /// property: `visible` read from another file comes back stale (`RefusalBadge`).
    readonly property bool showing: codeMenu.visible

    /// Automation: the rows themselves (the same exposure `GraphPane.view` is).
    readonly property alias menu: codeMenu
    readonly property alias copyCard: diffCopyMenu
    readonly property alias githubCard: githubLinesMenu

    anchors.fill: parent

    /// Automation: the card was asked for, and whether it came up (`offer()`'s answer) — a card with nothing to
    /// offer refuses to open, which a picture cannot tell from a card nobody asked for.
    signal offered(bool shown)

    /// Opens on whatever the selection holds, the path card on the diff's file (規約 §メニュー).
    function offer() {
        diffRowMenu.canCopy = diffRowMenu.diffModel.selHasNew
        diffRowMenu.removed = diffRowMenu.diffModel.selRemoved
        diffRowMenu.offered(codeMenu.offer())
    }
    /// The GITHUB card's half, before `offer()`: the link to the selected lines on each remote that has them
    /// (`RepoPage.diffLineLinks`) — none for a working tree's file.
    function standGithub(links) {
        githubLinesMenu.standOn(links)
    }
    /// The path card's half, before `offer()`: the diff's file `path` ("" for none) under the worktree at `root`, the
    /// one the diff was read from, and the new file's lines the selection names, 0 for none.
    function standPaths(root, path, firstLine, lastLine) {
        diffCopyMenu.standOn(root, path === "" ? [] : [path], firstLine, lastLine)
    }

    /// Named so a headless run enters where the row enters (verify-ui).
    function copyNow() {
        diffRowMenu.copyRequested(diffRowMenu.diffModel.selectionText())
    }
    function copyRemovedNow() {
        diffRowMenu.copyRequested(diffRowMenu.diffModel.removedText())
    }

    AppMenu {
        id: codeMenu
        AppMenuItem {
            words: qsTr("Copy")
            offered: diffRowMenu.canCopy
            onTriggered: diffRowMenu.copyNow()
        }
        AppMenuItem {
            words: diffRowMenu.removed > 1 ? qsTr("Copy removed lines") : qsTr("Copy removed line")
            offered: diffRowMenu.removed > 0
            onTriggered: diffRowMenu.copyRemovedNow()
        }
        AppMenuSeparator {}
        CopyPathMenu {
            id: diffCopyMenu
            onCopyRequested: text => diffRowMenu.copyRequested(text)
        }
        AppMenuSeparator {}
        // The same lines on GitHub (デザイン規約 §GitHub のページへのリンク).
        GitHubMenu {
            id: githubLinesMenu
            onCopyRequested: text => diffRowMenu.copyRequested(text)
        }
    }
}
