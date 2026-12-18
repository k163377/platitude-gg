pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude
import platitude.ui
import platitude.ui.face
import platitude.ui.words

// One bucket's heading in the worktree file list: its name, its count, and the button that moves the whole
// bucket. Pinned above its rows (`WipBucketPane`).
Rectangle {
    id: bucketHeader

    /// Which bucket this heads: `conflicts` / `unstaged` / `staged`.
    required property string section
    required property var repoTab
    required property var worktree
    /// This bucket's rows.
    required property var bucketModel
    /// Files in this bucket as the list counts them (`NavSectionModel.runFiles`) — untracked ride in unstaged, a rule
    /// kept once on the Rust side (`Bucket::run`).
    readonly property int count: bucketHeader.bucketModel.runFiles
    /// An external merge tool holds the write queue until it is closed. The conflicted rows' marks wait with this
    /// heading's button (`WipPane.stageOpen`).
    readonly property bool waitingForTool: bucketHeader.section === "conflicts"
        && bucketHeader.repoTab.busyOp === "mergetool"
    /// How far the caption moves up to stand its capitals on the band's middle (`WordFace.capitalDropOf`; デザイン規約
    /// §アイコンの席「大文字だけの見出しの語」); its count goes with it.
    readonly property real capsLift:
        -WordFace.capitalDropOf(bucketCaption.baselineOffset, bucketCaption.pixelSize, bucketCaption.height)

    /// Automation: whether the whole-bucket button takes a press, and whether it has words for the hand, as drawn — a
    /// whole bucket's press out holds both down and silent (`stage-all`).
    readonly property bool moveAllLive: moveAllButton.visible && moveAllButton.enabled
    readonly property bool moveAllSays: moveAllButton.tip !== ""
    /// Automation: presses the whole-bucket button. Answers whether it went — a disabled one asks for no write, and a
    /// run counting it as a press would wait for one.
    function moveAll() {
        if (!moveAllButton.visible || !moveAllButton.enabled)
            return false
        moveAllButton.clicked()
        return true
    }

    implicitHeight: Theme.rowHeight
    color: Theme.bgElevated
    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: Theme.spaceXs
        anchors.rightMargin: Theme.spaceXs
        spacing: Theme.spaceXs
        // The words give way to a narrow pane before the count and the button do (デザイン規約 §窓の床).
        CutName {
            id: bucketCaption
            // A line in no column (`closed`): the mark straight after the word it cut.
            closed: true
            Layout.fillWidth: true
            Layout.maximumWidth: bucketCaption.implicitWidth
            transform: Translate { y: bucketHeader.capsLift }
            text: bucketHeader.section === "staged"
                  ? qsTr("STAGED FILES")
                  : bucketHeader.section === "unstaged"
                  ? qsTr("UNSTAGED FILES")
                  : Words.badgeConflicts
            cutAt: "end"
            pixelSize: Theme.fontMd
            weight: Theme.fontWeightStrong
            color: bucketHeader.section === "conflicts" ? Theme.danger : Theme.textSecondary
        }
        // The count in its own label at the caption's step (デザイン規約 §タイポグラフィ). The conflicted bucket has
        // none — its rows are the number.
        PlainTextLabel {
            visible: bucketHeader.section !== "conflicts"
            transform: Translate { y: bucketHeader.capsLift }
            text: "(" + bucketHeader.count + ")"
            font.pixelSize: Theme.fontMd
            color: Theme.textMuted
        }
        Item { Layout.fillWidth: true }
        // The tool's wait, in the whole-bucket button's seat (規約 §conflict を外部ツールへ渡す): `Waiting for <tool>` and
        // the ring, nothing else. Read-only, no stop: only `git mergetool` could be stopped, and the editor it started
        // would live on, left for nobody to clean up. Not a button, so
        // nothing is disabled: `textSecondary` as the caption beside it, not the disabled grey, and outside the
        // heading's `danger` — a wait is not a failure. No mark seat, so the ring comes after the words
        // (規約 §進行中・回数押しの定数「ボタンでない席でも言葉は残る」).
        PlainTextLabel {
            id: waitWord
            visible: bucketHeader.waitingForTool
            text: qsTr("Waiting for %1").arg(bucketHeader.worktree.mergeTool)
            font.pixelSize: Theme.fontMd
            color: Theme.textSecondary
        }
        // A sign after the words, turning about its middle on the face's own `+`'s (デザイン規約 §アイコンの席 の修飾).
        SpinnerIcon {
            id: toolWait
            transform: Translate { y: WordFace.signDrop(waitWord) }
            spinning: bucketHeader.waitingForTool
            wordSize: waitWord.font.pixelSize
            Layout.preferredWidth: toolWait.width
            Layout.preferredHeight: toolWait.height
        }
        HoverToolButton {
            id: moveAllButton
            // Gives its seat to the tool's wait (規約 §conflict を外部ツールへ渡す); a press then would only queue
            // behind the tool.
            visible: !bucketHeader.waitingForTool
            // The heading stands even when empty, so the button says it cannot move anything (§無効). A whole bucket's
            // press waits for git's answer before another (`RepoTab.stagingAllOut` — the rows it moved wait the same
            // way, `WipPane.stageOpen`).
            enabled: bucketHeader.count > 0 && !bucketHeader.repoTab.stagingAllOut && moveAllButton.refusedWhy === ""
            /// Why git would turn the press down whole, a file needing Git LFS where git cannot run it among the
            /// bucket's (measured on 2.55, `lfs::runs_on`): `Stage all` takes every pending file and fails the add for
            /// all on one it has to clean (`clean filter 'lfs' failed`, exit 128, nothing staged —
            /// `WorktreeModel.notCopied`), `Mark all resolved` likewise on a conflicted one
            /// (`WorktreeModel.conflictsStuck`), and `Unstage all`'s `git reset` on a staged one HEAD's content goes
            /// back over (`WorktreeModel.unstageStuck`). Said in the tip, as the row's mark says it
            /// (`WipPane.stageWhy`). Empty where nothing does.
            readonly property string refusedWhy: {
                const tree = bucketHeader.worktree
                const stuck = bucketHeader.section === "staged" ? tree.unstageStuck.length > 0
                            : bucketHeader.section === "conflicts" ? tree.conflictsStuck
                            : tree.notCopied.length > 0
                return bucketHeader.count > 0 && stuck ? Words.lfsStuck : ""
            }
            // `git add` is a different act on a conflicted file, so the row's word carried up to the bucket
            // (規約 §diff の中のステージ).
            words: bucketHeader.section === "staged"
                   ? qsTr("Unstage all")
                   : bucketHeader.section === "conflicts"
                   ? qsTr("Mark all resolved")
                   : qsTr("Stage all")
            font.pixelSize: Theme.fontMd
            // As in NavHeader: a `ToolButton`'s own height is taller than the `rowHeight` band, and the whole row then
            // sinks through the band's floor.
            implicitHeight: Theme.iconLg
            // Disabled, it says only a refusal (§無効): a wait's reason is the ring of what runs, an empty bucket's
            // its own empty list. `HoverToolButton` asks for one whatever its state.
            tip: moveAllButton.refusedWhy !== ""
                 ? moveAllButton.refusedWhy
                 : !moveAllButton.enabled
                 ? ""
                 : bucketHeader.section === "staged"
                 ? qsTr("Unstage everything")
                 : bucketHeader.section === "conflicts"
                 ? qsTr("Tell git every conflict has been dealt with")
                 : qsTr("Stage everything, untracked included")
            onClicked: {
                if (bucketHeader.section === "staged")
                    bucketHeader.repoTab.unstageAll()
                else if (bucketHeader.section === "conflicts")
                    // This band names this bucket alone; `stageAll()` would reach the unstaged one beside it. Core
                    // gathers the paths (`TreeWrite::StageConflicted`): the delegates answer only for the rows
                    // built. Headless `resolve-all`.
                    bucketHeader.repoTab.stageConflicted()
                else
                    bucketHeader.repoTab.stageAll()
            }
        }
    }
}
