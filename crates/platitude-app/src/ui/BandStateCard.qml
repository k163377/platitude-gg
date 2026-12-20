pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.face
import platitude.ui.words

// The band's state badges, opened out (`BandStateGroup`): one row per badge, in its own shape — the badge's frame and
// fill as in the band — beside it the one thing its label had no room for (規約 §hover のツールチップ): the operation's
// way out, the conflicts' count, which of two reasons the identity stands for, which way the graph is stale, the
// `NO LFS` count, and `OLD GIT`'s two versions. A card, not a tooltip: a tooltip holds one string in one colour, and
// these badges mean their colour. The sentences are `CardText`, to be taken away.
//
// Owned by the group, not a badge or the mark: a popup parented to something that can be laid out away goes with it.
AppCard {
    id: stateCard

    /// What the worktree is in the middle of, handed in by the group.
    property string opText: ""
    property string opAlso: ""
    property int opStep: 0
    property int opSteps: 0
    property int conflictCount: 0
    property bool identityUnsaved: false
    /// The two halves of the old-git row's sentence: what answered, and what this app is built for.
    property string gitVersion: ""
    property string minimumGit: ""
    /// Which rows stand — the same flags the mark reads, so the two cannot disagree.
    property bool opShown: false
    property bool conflictShown: false
    property bool identityShown: false
    property bool oldGitShown: false
    property bool staleShown: false
    property bool lfsShown: false
    /// How many pending files need Git LFS — the one thing the `NO LFS` badge has no room for.
    property int lfsNeeded: 0
    /// True: the walk stopped part-way and rows are missing; false: every row is drawn but out of date. True wins
    /// where both hold — it is the heavier, and the one with words to show.
    property bool staleStopped: false
    /// The walk that would bring the graph up to date has printed nothing for its silence budget and runs on
    /// (`GraphModel.silent`). Wins over both above: it says why, and the rows under it are whatever was read before it
    /// or so far.
    property bool staleSilent: false
    /// What was said about the walk that gave up, where anybody said anything (`GraphModel.error`).
    property string staleWhy: ""

    /// The box the band's badges are cut to: the card draws them in the same one (`BandStateMetrics`).
    required property BandStateMetrics box

    /// The identity row is pressable — the one badge that is also a way somewhere (`StateBadge.pressable`).
    signal identityRequested()

    /// One width for the badge column, so the sentences start on one line.
    readonly property real badgeRun: Math.max(stateCard.opShown ? opBadge.implicitWidth : 0,
                                               stateCard.conflictShown ? conflictBadge.implicitWidth : 0,
                                               stateCard.identityShown ? identityBadge.implicitWidth : 0,
                                               stateCard.staleShown ? staleBadge.implicitWidth : 0,
                                               stateCard.lfsShown ? lfsBadge.implicitWidth : 0,
                                               stateCard.oldGitShown ? oldGitBadge.implicitWidth : 0)

    /// Automation: which rows are standing, in band order, read off the rows themselves. Standing precedes drawn —
    /// wait for `laidOut` first (`rows=` in `WindowBadgeActs.badgesLine`).
    function rowsLaidOut() {
        let out = []
        if (opRow.visible)
            out.push("op")
        if (conflictRow.visible)
            out.push("conflicts")
        if (identityRow.visible)
            out.push("identity")
        if (staleRow.visible)
            out.push("stale")
        if (lfsRow.visible)
            out.push("lfs")
        if (oldGitRow.visible)
            out.push("old-git")
        return out.join(",")
    }

    /// Automation: what the card came out to (`cardSize=` in `WindowBadgeActs.badgesLine`). A `ColumnLayout` has no
    /// `forceLayout()`, so
    /// this is measured after the fact, not before opening
    /// (rules-refs/app-ui.md「hover で開くものは出す前に採寸する」) — which holds here because the card opens under the
    /// mark with the hand still on it.
    readonly property string laidOutSize: Math.round(width) + "x" + Math.round(height)

    /// Where a row's sentence hangs so its first line stands on the badge's words' baseline (`wordBase`), in whole
    /// pixels. Not by the row's `Qt.AlignBaseline`: a layout leaves a baseline-placed item unrounded, and the badge box
    /// is deeper than the sentence's line, so the sentence would stand on a half pixel (rules-refs/app-ui.md「その組は
    /// 自分だけの `RowLayout` に入れる」). Centred instead, it stands off the words by the badge box's cut — round the
    /// capitals, not round a line — and by half the leading a field files under its line: 1px on the Windows desk,
    /// 2–3px on a Mac (`badges-hover`'s `level=`).
    function sentenceTop(line) {
        return WordFace.baselineDrop(line.baselineOffset, stateCard.box.wordBase)
    }

    /// Automation: whether the readings above are of the settled card. A `ColumnLayout` settles on polish, so a row
    /// that begins to stand is counted a frame before it is placed (piled at the top). Settled: each standing row
    /// sits below the one before, and together they fill the content — to within the pixel the column rounds a cell
    /// up to.
    readonly property bool laidOut: stateCard.rowsSettled()
    function rowsSettled() {
        const all = [opRow, conflictRow, identityRow, staleRow, lfsRow, oldGitRow]
        let bottom = -1
        for (let i = 0; i < all.length; i++) {
            if (!all[i].visible)
                continue
            if (all[i].y < bottom)
                return false
            bottom = all[i].y + all[i].height
        }
        return bottom > 0 && Math.abs(rows.height - bottom) < 1
    }

    /// Automation: how far, at most, a standing row's sentence stands off its badge's words (`badges-hover` の
    /// `level=`). Both read off what is drawn and mapped into the card: the word's label, and the sentence's first line
    /// as its field lays it out (`charRect`) down by the face's ascent — not the `baselineOffset` the row seats it by.
    function wordsOffLevel() {
        const pairs = [[opRow, opWord, opLine], [conflictRow, conflictLabel, conflictLine],
                       [identityRow, identityLabel, identityLine], [staleRow, staleLabel, staleLine],
                       [lfsRow, lfsLabel, lfsLine], [oldGitRow, oldGitLabel, oldGitLine]]
        let off = 0
        for (let i = 0; i < pairs.length; i++) {
            const [row, word, line] = pairs[i]
            if (!row.visible)
                continue
            const wordBase = word.mapToItem(rows, Qt.point(0, word.baselineOffset)).y
            const lineBase = line.mapToItem(rows, Qt.point(0, line.charRect(0).y + sentenceFace.ascent)).y
            off = Math.max(off, Math.abs(wordBase - lineBase))
        }
        return off
    }
    /// The sentences' face, for `wordsOffLevel` (a `CardText` at `fontSm`, the UI family).
    property FontMetrics sentenceFace: FontMetrics {
        font.family: Theme.uiFamily
        font.pixelSize: Theme.fontSm
    }

    // The pointer leaving is what closes it, a beat later (`BandStateGroup`'s seat).
    closesOnPressOutside: false
    // Both halves of `AppCard.pointerInside`, for the same reason.
    tracksPointer: true
    contentPointed: contentHover.hovered
    // Every gap in this card is a place a selection can start (規約 §hover のツールチップ); the badges are not text
    // (規約 §右のペインの字は掴める「バッジと印も対象外」).
    textContent: rows

    contentItem: ColumnLayout {
        id: rows
        spacing: Theme.spaceXs
        HoverHandler {
            id: contentHover
        }

        // The stopped operation, and where its way out sits (規約 §進行中の操作から出る).
        RowLayout {
            id: opRow
            visible: stateCard.opShown
            spacing: Theme.spaceSm
            Rectangle {
                id: opBadge
                color: "transparent"
                border.color: Theme.warning
                border.width: Theme.borderWidth
                radius: Theme.radiusSm
                implicitHeight: stateCard.box.boxHeight
                implicitWidth: opLabel.implicitWidth + 2 * Theme.spaceXs
                Layout.preferredWidth: stateCard.badgeRun
                Layout.alignment: Qt.AlignTop
                // The words' line where the box puts it: a row has no baseline to anchor by.
                RowLayout {
                    id: opLabel
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: stateCard.box.wordTop
                    spacing: Theme.spaceXs
                    PlainTextLabel {
                        id: opWord
                        text: stateCard.opText
                        color: Theme.warning
                        font.pixelSize: Theme.fontSm
                        font.weight: Theme.fontWeightStrong
                    }
                    // Bisect runs alongside and shares the badge. The dot is drawn — a typed one would put a
                    // full-width cell inside the badge (規約 §余白) — on the capitals' middle, as the band's.
                    DotMark {
                        id: opDot
                        visible: stateCard.opAlso !== ""
                        tint: Theme.warning
                        Layout.alignment: Qt.AlignTop
                        Layout.topMargin: stateCard.box.capitalsTop(opDot.implicitHeight)
                    }
                    PlainTextLabel {
                        visible: stateCard.opAlso !== ""
                        text: stateCard.opAlso
                        color: Theme.warning
                        font.pixelSize: Theme.fontSm
                        font.weight: Theme.fontWeightStrong
                    }
                    PlainTextLabel {
                        visible: stateCard.opSteps > 0
                        text: qsTr("%1/%2").arg(stateCard.opStep).arg(stateCard.opSteps)
                        color: Theme.warning
                        font.pixelSize: Theme.fontSm
                        font.weight: Theme.fontWeightStrong
                    }
                }
            }
            CardText {
                id: opLine
                text: qsTr("Ways out sit under the commit button")
                color: Theme.textSecondary
                pixelSize: Theme.fontSm
                Layout.alignment: Qt.AlignTop
                Layout.topMargin: stateCard.sentenceTop(opLine)
            }
        }

        // The conflicts, and how many.
        RowLayout {
            id: conflictRow
            visible: stateCard.conflictShown
            spacing: Theme.spaceSm
            Rectangle {
                id: conflictBadge
                color: Theme.danger
                radius: Theme.radiusSm
                implicitHeight: stateCard.box.boxHeight
                implicitWidth: conflictLabel.implicitWidth + 2 * Theme.spaceXs
                Layout.preferredWidth: stateCard.badgeRun
                Layout.alignment: Qt.AlignTop
                Label {
                    id: conflictLabel
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.baseline: parent.top
                    anchors.baselineOffset: stateCard.box.wordBase
                    text: Words.badgeConflicts
                    color: Theme.textOnAccent
                    font.pixelSize: Theme.fontSm
                    font.weight: Theme.fontWeightStrong
                }
            }
            CardText {
                id: conflictLine
                // A sentence for each count — `file(s)` would reach the reader as written (デザイン規約 §タイポグラフィ).
                text: stateCard.conflictCount === 1
                      ? qsTr("%n file waiting on a decision", "", stateCard.conflictCount)
                      : qsTr("%n files waiting on a decision", "", stateCard.conflictCount)
                color: Theme.textSecondary
                pixelSize: Theme.fontSm
                Layout.alignment: Qt.AlignTop
                Layout.topMargin: stateCard.sentenceTop(conflictLine)
            }
        }

        // No identity to commit as — the one pressable row.
        RowLayout {
            id: identityRow
            visible: stateCard.identityShown
            spacing: Theme.spaceSm
            Rectangle {
                id: identityBadge
                color: "transparent"
                border.color: Theme.warning
                border.width: Theme.borderWidth
                radius: Theme.radiusSm
                implicitHeight: stateCard.box.boxHeight
                implicitWidth: identityLabel.implicitWidth + 2 * Theme.spaceXs
                Layout.preferredWidth: stateCard.badgeRun
                Layout.alignment: Qt.AlignTop
                Accessible.role: Accessible.Button
                Accessible.name: identityLabel.text
                Accessible.onPressAction: stateCard.identityRequested()
                Rectangle {
                    anchors.fill: parent
                    radius: Theme.radiusSm
                    color: Theme.bgHover
                    visible: identityMouse.containsMouse
                }
                Label {
                    id: identityLabel
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.baseline: parent.top
                    anchors.baselineOffset: stateCard.box.wordBase
                    text: Words.badgeSetIdentity
                    color: Theme.warning
                    font.pixelSize: Theme.fontSm
                    font.weight: Theme.fontWeightStrong
                }
                MouseArea {
                    id: identityMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    onClicked: stateCard.identityRequested()
                }
            }
            // Which of the two reasons it stands for — a half-landed save leaves an identity that *is* set
            // (`BandStateGroup.identityBadgeShown`).
            CardText {
                id: identityLine
                text: stateCard.identityUnsaved
                      ? qsTr("Name and email were not both saved")
                      : Words.noIdentity
                color: Theme.textSecondary
                pixelSize: Theme.fontSm
                Layout.alignment: Qt.AlignTop
                Layout.topMargin: stateCard.sentenceTop(identityLine)
            }
        }

        // The graph and the repository disagree; this line says which way (`BandStateGroup.staleBadgeShown`), and only
        // the stopped walk quotes git — a rebuild that failed has its notice and its row in the command log already
        // (`OpFailed`). The words are short and plain (user
        // decision — ask before changing): not `This is the history as it was, not as it is now`, which does not say
        // what happened.
        RowLayout {
            id: staleRow
            visible: stateCard.staleShown
            spacing: Theme.spaceSm
            Rectangle {
                id: staleBadge
                color: "transparent"
                border.color: Theme.danger
                border.width: Theme.borderWidth
                radius: Theme.radiusSm
                implicitHeight: stateCard.box.boxHeight
                implicitWidth: staleLabel.implicitWidth + 2 * Theme.spaceXs
                Layout.preferredWidth: stateCard.badgeRun
                Layout.alignment: Qt.AlignTop
                Label {
                    id: staleLabel
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.baseline: parent.top
                    anchors.baselineOffset: stateCard.box.wordBase
                    text: Words.badgeStaleGraph
                    color: Theme.danger
                    font.pixelSize: Theme.fontSm
                    font.weight: Theme.fontWeightStrong
                }
            }
            CardText {
                id: staleLine
                // The silent walk's line says the cause and what it costs, and sends the reader nowhere: git has
                // said nothing, so the command log has nothing to read.
                text: stateCard.staleSilent
                      ? qsTr("git is not answering, so the latest history is not being shown")
                      : !stateCard.staleStopped
                        ? qsTr("The latest history is not being shown")
                        : stateCard.staleWhy !== ""
                          ? stateCard.staleWhy
                          : qsTr("Only part of the history could be read")
                color: Theme.textSecondary
                pixelSize: Theme.fontSm
                Layout.alignment: Qt.AlignTop
                Layout.topMargin: stateCard.sentenceTop(staleLine)
            }
        }

        // Pending files need Git LFS and git cannot run it: how many.
        RowLayout {
            id: lfsRow
            visible: stateCard.lfsShown
            spacing: Theme.spaceSm
            Rectangle {
                id: lfsBadge
                color: "transparent"
                border.color: Theme.warning
                border.width: Theme.borderWidth
                radius: Theme.radiusSm
                implicitHeight: stateCard.box.boxHeight
                implicitWidth: lfsLabel.implicitWidth + 2 * Theme.spaceXs
                Layout.preferredWidth: stateCard.badgeRun
                Layout.alignment: Qt.AlignTop
                Label {
                    id: lfsLabel
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.baseline: parent.top
                    anchors.baselineOffset: stateCard.box.wordBase
                    text: Words.badgeNoLfs
                    color: Theme.warning
                    font.pixelSize: Theme.fontSm
                    font.weight: Theme.fontWeightStrong
                }
            }
            CardText {
                id: lfsLine
                // A sentence for each count, as the conflicts row's; "uncommitted" is the files pane's own word for
                // the list they are counted from (`UNCOMMITTED CHANGES`): it says these are the files about to be
                // committed — without it the line reads as "this repository puts 1 file in LFS". Only LFS files count,
                // so it may differ from the pane's count. That LFS is missing is the badge's to say, not this line's
                // (user decision — said twice, it becomes the card's longest line).
                text: stateCard.lfsNeeded === 1
                      ? qsTr("%n uncommitted file needs Git LFS", "", stateCard.lfsNeeded)
                      : qsTr("%n uncommitted files need Git LFS", "", stateCard.lfsNeeded)
                color: Theme.textSecondary
                pixelSize: Theme.fontSm
                Layout.alignment: Qt.AlignTop
                Layout.topMargin: stateCard.sentenceTop(lfsLine)
            }
        }

        // The git on this machine is older than this app is built for: the two versions — the two facts and nothing
        // more, no way out either: replacing git is work outside this window.
        RowLayout {
            id: oldGitRow
            visible: stateCard.oldGitShown
            spacing: Theme.spaceSm
            Rectangle {
                id: oldGitBadge
                color: "transparent"
                border.color: Theme.warning
                border.width: Theme.borderWidth
                radius: Theme.radiusSm
                implicitHeight: stateCard.box.boxHeight
                implicitWidth: oldGitLabel.implicitWidth + 2 * Theme.spaceXs
                Layout.preferredWidth: stateCard.badgeRun
                Layout.alignment: Qt.AlignTop
                Label {
                    id: oldGitLabel
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.baseline: parent.top
                    anchors.baselineOffset: stateCard.box.wordBase
                    text: Words.badgeOldGit
                    color: Theme.warning
                    font.pixelSize: Theme.fontSm
                    font.weight: Theme.fontWeightStrong
                }
            }
            CardText {
                id: oldGitLine
                text: qsTr("git %1 is older than the %2 this app is built for")
                          .arg(stateCard.gitVersion).arg(stateCard.minimumGit)
                color: Theme.textSecondary
                pixelSize: Theme.fontSm
                Layout.alignment: Qt.AlignTop
                Layout.topMargin: stateCard.sentenceTop(oldGitLine)
            }
        }
    }
}
