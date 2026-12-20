pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.pixel
import platitude.ui.words

// Everything between the two bands, scrolling when the pane is too short: past a file list at its floor and a
// description at its own nothing else gives, and the rest would run out of the pane's bottom (規約 §窓の床). The bands
// stay put — the pane's heading and `CHANGES` (a list whose heading has scrolled away no longer says what it lists) —
// and the list keeps its floor (`DetailsPane.listFloor`), as `WipCommitBlock` does for the worktree pane. The root is
// that surface (rules-refs/structure.md).
Flickable {
    id: block

    required property var details
    required property real blockRoom
    required property real listHeight
    required property real listFloor
    required property real paneWidth
    required property bool editable
    required property string editBlocked
    /// A save of the boxes is out: they take no keys until it is answered and followed, drawn as they stood
    /// (`DetailsPane.keysHeld`).
    required property bool saving
    required property bool busy
    required property bool published
    required property bool amendEmpties
    required property bool amendWaits
    required property bool amendConflicted
    required property bool amendNoIdentity
    required property bool intoPlan
    required property bool messageDirty
    required property string signatureKind
    required property string signatureCode
    required property string signatureSigner
    required property int committerFace
    required property string committerFaceUrl
    required property int keptFace
    required property string keptFaceUrl
    /// The commit is a stash entry, whose parents past the first are git's bookkeeping (`CommitAuthorRow.stashed`).
    required property bool stashed
    required property bool signsCommits
    required property string signingTip
    /// Pointer stand-ins, and whether the pane's cards have the pointer (the cards open in pane coordinates).
    required property bool avatarPointedAt
    required property bool signaturePointedAt
    required property bool summaryPointedAt
    required property bool savePointedAt
    required property bool mateCardInside
    required property bool authorCardInside
    required property bool parentCardOpen

    signal avatarClicked()
    signal copyRequested(string text)
    signal parentClicked(string oidHex)
    signal openMateRequested(point at)
    signal settleMateRequested()
    signal openParentsRequested(rect line)
    signal settleParentsRequested()
    signal openAuthorRequested(point at)
    signal settleAuthorRequested()
    signal escaped()
    signal saveRequested()

    /// What the block would take with nothing in its way — the pane holds it against `blockRoom`.
    readonly property real wants: blockCol.implicitHeight
    /// What stands in the block beside the message pair (`MessageEditor.besidePair`): the column's margins, the author
    /// row and the save row, each with its step — a row the column gains goes in here too, or the block scrolls with
    /// the description still at rest.
    readonly property real besidePair: 2 * Theme.spaceXs + authorRow.implicitHeight + Theme.spaceXs
        + (saveRow.visible ? saveRow.implicitHeight + Theme.spaceXs : 0)

    // -- what the pane reads back out of here --
    /// The row that draws the commit's values, handed on whole rather than relayed piece by piece.
    readonly property alias valueRow: authorRow
    readonly property alias coAuthorRecords: authorRow.coAuthorRecords
    readonly property alias matesClipped: authorRow.matesClipped
    readonly property alias matesFolded: authorRow.matesFolded
    readonly property alias matesSaid: authorRow.matesSaid
    readonly property alias nameClipped: authorRow.nameClipped
    readonly property alias matesPointed: authorRow.matesPointed
    readonly property alias authorPointed: authorRow.authorPointed
    readonly property alias parentsPointed: authorRow.parentsPointed
    readonly property alias signatureTipShown: authorRow.signatureTipShown
    readonly property alias subjectText: msgEditor.subjectText
    readonly property alias bodyText: msgEditor.bodyText
    /// Someone is writing: a caret in either box of an editable card (`DetailsPane.startWriting`, the save row).
    readonly property bool writing: block.editable && msgEditor.anyFocused
    readonly property alias summaryTipShown: msgEditor.summaryTipShown
    readonly property alias descriptionColor: msgEditor.descriptionColor
    readonly property alias descriptionFocused: msgEditor.descriptionFocused
    /// The row that saves is on screen — what a caret in the boxes puts up (the output side).
    readonly property alias saveRowShown: saveRow.visible
    readonly property alias saveEnabled: saveRow.saveEnabled
    readonly property alias saveTip: saveRow.saveTip
    readonly property alias saveKeptFace: saveRow.saveKeptFace
    readonly property alias descriptionBarInk: msgEditor.descriptionBarInk
    readonly property alias descriptionAt: msgEditor.descriptionAt
    readonly property alias summaryAt: msgEditor.summaryAt
    readonly property alias descRefuses: msgEditor.descRefuses
    readonly property alias descPoint: msgEditor.descPoint
    readonly property alias descGrips: msgEditor.descGrips
    readonly property alias descHeight: msgEditor.descHeight
    readonly property alias descWants: msgEditor.descWants
    readonly property alias descCap: msgEditor.descCap
    readonly property alias descListRows: msgEditor.descListRows
    readonly property alias blockScrolls: msgEditor.blockScrolls
    readonly property alias descKeeps: msgEditor.descKeeps
    /// Automation only: the block's middle-button hand and the boxes' two (a middle button cannot be injected).
    readonly property alias hand: hand
    readonly property alias summaryHand: msgEditor.summaryHand
    readonly property alias descriptionHand: msgEditor.descriptionHand
    /// Automation only: the summary box itself (`MessageEditor.summaryBox`).
    readonly property alias summaryBox: msgEditor.summaryBox
    // Capped to the room the window's height leaves: drawn on whole device pixels, as a list's rows are
    // (`AppListView`).
    readonly property Translate contentMove: Translate {
        y: WindowPixels.land(block.contentItem)
    }

    // -- and what it does on the pane's word --
    function coAuthorName(i) { return authorRow.coAuthorName(i) }
    function showCoAuthors(on) { authorRow.showCoAuthors(on) }
    function showAuthor(on) { authorRow.showAuthor(on) }
    function setMessage(subject, body) { msgEditor.setMessage(subject, body) }
    function setTexts(subject, body) { msgEditor.setTexts(subject, body) }
    function takeCut(subject, body) { msgEditor.takeCut(subject, body) }
    function callAttention() { msgEditor.callAttention() }
    function dropAttention() { msgEditor.dropAttention() }
    readonly property alias attention: msgEditor.attention
    function focusDescription() { msgEditor.focusDescription() }
    function rollDescription(dy) { msgEditor.rollDescription(dy) }
    function holdDescriptionBar(on) { msgEditor.holdDescriptionBar(on) }
    function growDescription(dy) { msgEditor.growDescription(dy) }
    function pullDescriptionPast(down) { msgEditor.pullDescriptionPast(down) }
    /// Moves the block by a wheel a box on it could not use (`DescriptionBox.wheelPastEnd`).
    function rollBlock(pixels) {
        const max = Math.max(0, block.contentHeight - block.height)
        // Taken away: content travels against `contentY`.
        block.contentY = Math.max(0, Math.min(max, block.contentY - pixels))
    }

    contentWidth: width
    contentHeight: blockCol.implicitHeight
    Component.onCompleted: block.contentItem.transform = [block.contentMove]
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    ScrollBar.vertical: PaneScrollBar {}
    // The block's middle-button hand, on the view's frame rather than in its content. A box with a hand of its own
    // takes the press on it (`MiddleAutoScroll.claimedAt`).
    MiddleAutoScroll {
        id: hand
        parent: block
        anchors.fill: parent
        visible: block.ScrollBar.vertical.visible
        // `rollBlock` takes the wheel's sense.
        onDrifted: by => block.rollBlock(-by.y)
    }
    ColumnLayout {
        id: blockCol
        width: block.width
        spacing: 0

        // One step on every side (デザイン規約 §余白) but the right: that is the gutter the block's bar is drawn in,
        // and anything short of it draws the bar over the boxes' frame and the parent hash.
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: Theme.spaceXs
            Layout.rightMargin: Theme.navBarGutter
            spacing: Theme.spaceXs
            visible: block.details.shaHex !== ""

            CommitAuthorRow {
                id: authorRow
                // An `Item` does not fill by default; without this the hash plate parks against the name.
                Layout.fillWidth: true
                details: block.details
                signatureKind: block.signatureKind
                signatureCode: block.signatureCode
                signatureSigner: block.signatureSigner
                avatarPointedAt: block.avatarPointedAt
                signaturePointedAt: block.signaturePointedAt
                paneWidth: block.paneWidth
                stashed: block.stashed
                mateCardInside: block.mateCardInside
                authorCardInside: block.authorCardInside
                parentsUnrolled: block.parentCardOpen
                onAvatarClicked: block.avatarClicked()
                onCopyRequested: text => block.copyRequested(text)
                onParentClicked: oidHex => block.parentClicked(oidHex)
                onOpenMateRequested: at => block.openMateRequested(at)
                onSettleMateRequested: block.settleMateRequested()
                onOpenParentsRequested: line => block.openParentsRequested(line)
                onSettleParentsRequested: block.settleParentsRequested()
                onOpenAuthorRequested: at => block.openAuthorRequested(at)
                onSettleAuthorRequested: block.settleAuthorRequested()
            }
            // The same pair the commit editor writes in (`MessageEditor`): typing lands on HEAD's own commit only
            // (`offers::message_edit`).
            MessageEditor {
                id: msgEditor
                Layout.fillWidth: true
                Layout.preferredHeight: msgEditor.pairHeight
                readOnly: !block.editable
                holding: block.saving
                blockedTip: block.editBlocked
                summaryPointedAt: block.summaryPointedAt
                listHeight: block.listHeight
                listFloor: block.listFloor
                blockRoom: block.blockRoom
                blockHeight: blockCol.implicitHeight
                besidePair: block.besidePair
                onWheelPastEnd: pixels => block.rollBlock(pixels)
                // Escape drops the draft and puts the resting text back (the commit's own message, or the reword a
                // plan holds for it), unasked (`DetailsPane.syncMessage`).
                onEscaped: block.escaped()
            }
            // Only once something is actually changed (`MessageActionsRow`).
            MessageActionsRow {
                id: saveRow
                Layout.fillWidth: true
                dirty: block.messageDirty
                editing: block.writing
                intoPlan: block.intoPlan
                published: block.published
                busy: block.busy
                canSave: msgEditor.subjectText.trim() !== ""
                // The save is `commit --amend`, refused before the press where git would refuse it, as the commit
                // button refuses it: none goes while a stage press holds it back, its rows not yet git's
                // (`amendWaits`); git commits nothing over unmerged paths (`amendConflicted`), nor with no name or
                // email to record the committer by (`amendNoIdentity`); and the amend takes what is staged too, so one
                // that would leave HEAD changing nothing is git's to refuse (`amendEmpties`). A plan's reword runs
                // nothing here.
                refusedWhy: block.intoPlan ? ""
                            : block.amendWaits ? Words.stagingWait
                            : block.amendConflicted ? Words.conflictsHere
                            : block.amendNoIdentity ? Words.noIdentity
                            : block.amendEmpties ? Words.amendEmpties : ""
                pointedAt: block.savePointedAt
                committerFace: block.committerFace
                committerFaceUrl: block.committerFaceUrl
                keptFace: block.keptFace
                keptFaceUrl: block.keptFaceUrl
                signature: block.signsCommits ? "signed" : ""
                signatureTip: block.signingTip
                onSaveRequested: block.saveRequested()
            }
        }
    }
}
