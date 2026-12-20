pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.face
import platitude.ui.input
import platitude.ui.pixel

// Right pane, commit-details mode.
ColumnLayout {
    id: detailsPane

    required property var details
    /// The commits a choice holds (`GraphModel.chosenRows` — one record per row: `oid`, `sha8`, `subject`, `body`,
    /// `author`, `authorTime`, `avatar`, `avatarUrl`, `mates`, `laneAbove`, `laneBelow`); empty while one commit is being
    /// read (デザイン規約 §複数のコミットを選ぶ).
    property var chosenCommits: []
    /// The card the page has out, by target key (`RowHoverHost.cardKey`), so the row it is of keeps its band.
    property string cardKey: ""
    /// A row of the commit list was rested on, or left. The page answers: one card of its own keeps the two lists from
    /// opening two.
    signal rowHoverRequested(var row, bool inside)
    /// …and one was handed another commit (the choice changed under it): the card out on the one before goes.
    signal rowRewritten(var row)
    /// A Ctrl click on a listed commit drops it from the choice, which is the page's.
    signal commitDropRequested(string oidHex)
    /// A plain click on a listed commit: the graph brings its row on screen.
    signal commitShowRequested(string oidHex)
    /// The height the two lists divide while a choice is up.
    readonly property real listRoom: Math.max(0, detailsPane.height - 2 * Theme.headerHeight)
    /// Read off the model: the file list below answers to it, and the two must turn over together.
    readonly property bool choosing: detailsPane.details.selectionCount > 1
    // The selected row's stash, by its commit ("" where it is no stash).
    property string stashRef: ""
    /// Whether the commit on show is a stash entry (`CommitAuthorRow.stashed`). Taken as a commit's details land, not
    /// read off `stashRef`: the selection moves at the click and the details a beat later, and between the two the
    /// commit still on show would have its parents counted by the next one's rule (a stash to an ordinary commit
    /// stands the index / untracked parents as links). The page judges, not core: `DetailsModel.parentHexes` carries
    /// every git parent (two or three for a stash), and the session keeps no stash table outside the walk.
    property bool stashShown: false
    /// The commit `stashShown` was taken for.
    property string stashJudged: ""
    function judgeStash() {
        if (detailsPane.details.shaHex === detailsPane.stashJudged)
            return
        detailsPane.stashJudged = detailsPane.details.shaHex
        detailsPane.stashShown = detailsPane.stashRef !== ""
    }
    // The page decides (`RepoPage.messageEdit` → `offers::message_edit`).
    property bool editable: false
    // A write out may change what the save reads — the tree, HEAD, whether the commit is on a remote
    // (`RepoTab.doorWaits("reword")`) —, so nothing new starts.
    property bool busy: false
    /// The same for the stash band's `apply` / `pop` of the entry shown (`RepoTab.doorWaits("stash-entry")`,
    /// `StashActionsBand.held`).
    property bool stashHeld: false
    // Why the boxes are read-only, in one line ("" when they are not).
    property string editBlocked: ""
    // A remote already has this commit: the save row says so (デザイン規約 §回数押し「ローカルの履歴書き換えはクリック」).
    property bool published: false
    /// Saving — an amend, which takes what is staged too — would leave HEAD changing nothing (`RepoTab.amendEmpties`):
    /// the save row refuses first, as git would.
    property bool amendEmpties: false
    /// Saving is an amend of HEAD, which takes what is staged too, while a stage or unstage press holds it back
    /// (`RepoTab.stagingUnseen`): the save row waits, as the commit button does (`Words.stagingWait`).
    property bool amendWaits: false
    /// Saving is an amend of HEAD over unmerged paths, which git refuses (`Committing is not possible because you have
    /// unmerged files`): the save row refuses first, as the commit button does.
    property bool amendConflicted: false
    /// Saving is an amend of HEAD while git has no name or email to record it (`unable to auto-detect email address`):
    /// the save row refuses first, as the commit button does.
    property bool amendNoIdentity: false
    // What git makes of the signature: "" (unsigned, or not answered yet), "verified", "signed" or "bad".
    // `signatureCode` is git's `%G?`, for the tooltip: an unjudged signature has one of five reasons.
    property string signatureKind: ""
    property string signatureCode: ""
    property string signatureSigner: ""
    /// The reader's own face: a rewrite keeps the author and replaces the committer.
    property int committerFace: -1
    property string committerFaceUrl: ""
    /// The author's face where that author is someone else (`MessageActionsRow.keptFace`); -1 for none.
    property int keptFace: -1
    property string keptFaceUrl: ""
    /// The boxes are a rebase plan's `reword` input right now — the save row wears that verb,
    /// since nothing runs on the press (`RepoPage.planReword`).
    property bool intoPlan: false
    /// The plan's stored reword for one commit, so a revisited row opens on its draft. Empty oid while no plan holds
    /// one.
    property string planDraftOid: ""
    property string planDraftSubject: ""
    property string planDraftBody: ""
    property bool signsCommits: false
    property string signingTip: ""
    /// The badge was pressed: the settings card opens knowing whom it is about.
    signal avatarEditRequested(string name, string email)
    /// `*PointedAt` stand in for the pointer headless cannot put (avatar-hover / signature-tip / stash-tip /
    /// path-tip); what each shows is read back off the window's box standing for it (`TipAsk.shown`), so a cut
    /// binding cannot read green.
    /// `pointedTipRow` -1 points at no row.
    property bool avatarPointedAt: false
    property bool signaturePointedAt: false
    readonly property bool signatureTipShown: block.signatureTipShown
    property bool summaryPointedAt: false
    readonly property bool summaryTipShown: block.summaryTipShown
    /// The save row's button, pointed at as `summaryPointedAt` is (edit-message-refused).
    property bool savePointedAt: false
    readonly property bool saveEnabled: block.saveEnabled
    readonly property var saveTip: block.saveTip
    readonly property int saveKeptFace: block.saveKeptFace
    property int pointedTipRow: -1
    /// A right-click menu of the page's stands over this pane (デザイン規約 §メニュー).
    property bool menuStanding: false
    /// The author row's cards built up front (`DetailsAuthorCards.keepBuilt`, `RepoPage.keepBuilt`).
    property bool keepBuilt: false
    /// Which changed file the middle pane is reading, so its row can say so (`FileRowDelegate`, `FileRowWalk`).
    /// Empty while the graph is in the middle.
    property string readPath: ""
    /// The menu key on the changed files (デザイン規約 §メニュー のキーボード): the menu of the file the arrows stand on,
    /// standing under the left end of its row, which comes on screen first, as little as will do. Nothing read, nothing
    /// opens; nor while the list does not hold the keyboard (`KeyMenu.answer` comes here from anything in the pane).
    /// Says whether a row was asked.
    function menuFromKeys() {
        if (!fileList.activeFocus || fileWalk.atPath === "")
            return false
        const at = detailsPane.details.rowOfFileIn("", fileWalk.atPath)
        if (at < 0)
            return false
        fileList.positionViewAtIndex(at, ListView.Contain)
        // A row the move brought on is built at the next polish; the menu needs it now.
        fileList.forceLayout()
        const item = fileList.itemAtIndex(at)
        if (!item)
            return false
        KeyMenu.ask(item.mapToItem(null, Qt.point(0, Theme.rowHeight)), () => item.askMenu())
        return true
    }
    function avatarClicked() {
        if (detailsPane.details.authorEmail !== "")
            detailsPane.avatarEditRequested(detailsPane.details.authorName, detailsPane.details.authorEmail)
    }
    /// Automation-only exposures, like `GraphPane.view` (rules-refs/app-ui.md; `AutoActTipVerbs`).
    readonly property alias messageBlock: block

    /// The hand over this pane (`HandWatch`): the choice's rows read their light and their ask off it by geometry,
    /// never off their own hover, and the author row's cards sit on seats that read it. The content moving under a
    /// still hand holds it until the hand moves: the choice's rows scrolling, and another commit's details landing
    /// where the hand rests.
    HandWatch {
        id: paneHand
    }
    readonly property alias hand: paneHand
    /// The commit the content under the hand was last laid out for; another one landing is the content moving. Told
    /// to the hand before the cards let go of the commit before: the hand in a card counts as over the pane only
    /// while the card stands. Only a new sha counts: `changed` also rings for an avatar read again, and closing on
    /// every ring would take a card away under the hand.
    property string shownSha: ""
    Connections {
        target: detailsPane.details
        function onChanged() {
            if (detailsPane.details.shaHex === detailsPane.shownSha)
                return
            detailsPane.shownSha = detailsPane.details.shaHex
            paneHand.rowsMoved()
            authorCards.follow()
        }
    }

    readonly property DetailsAuthorCards authorCards: DetailsAuthorCards {
        id: authorCards
        host: detailsPane
        block: block
        details: detailsPane.details
        hand: paneHand
        menuStanding: detailsPane.menuStanding
        keepBuilt: detailsPane.keepBuilt
        onParentPicked: oidHex => detailsPane.parentClicked(oidHex)
    }

    signal fileActivated(string path, string origPath)
    /// A right-click on a changed file, or the menu key on the one the arrows stand on (`menuFromKeys`). `change` is
    /// its status letter (`D` for a file the commit deletes).
    signal fileMenuRequested(string path, string origPath, string change)
    /// The arrows walked onto another file. Not `fileActivated`: a click on the file already open closes the diff,
    /// and holding Down walks on (`FileRowWalk`).
    signal fileWalked(string path, string origPath)
    signal parentClicked(string oidHex)
    signal copyRequested(string text)
    /// Automation only: the row that draws the commit's values (verify-ui).
    readonly property alias valueRow: block.valueRow
    /// The band's `apply` / `pop` of the entry on show — the page names it by the commit it chose
    /// (`RepoPage.selectedOid`), which no renumbering moves.
    signal applyStashRequested()
    signal popStashRequested()
    signal messageSubmitted(string oidHex, string subject, string body)

    // ---- message editor state: the boxes are filled by hand — typing would break a binding for good, and the next
    // commit would land in a box that no longer listens.
    property string baseOid: ""
    property string baseSubject: ""
    property string baseBody: ""
    /// Apart from `messageDirty`: a row leaving `reword` locks the boxes with the typed text still in them —
    /// unsavable, and what a closing plan takes.
    readonly property bool boxMoved: block.subjectText !== detailsPane.baseSubject
                                     || block.bodyText !== detailsPane.baseBody
    readonly property bool messageDirty: detailsPane.editable && detailsPane.boxMoved
    /// A plan holds a typed reword for the commit on screen, so the boxes show it: the commit's own message would
    /// offer to save the original back over the draft.
    readonly property bool planHoldsDraft: detailsPane.details.shaHex !== ""
        && detailsPane.details.shaHex === detailsPane.planDraftOid
        && (detailsPane.planDraftSubject !== "" || detailsPane.planDraftBody !== "")

    /// Only on a commit change: a different message is a different commit. **A draft here is dropped unasked**, on the
    /// two roads the reader takes on purpose: reading another commit (a click or an arrow) and Escape (which puts the
    /// resting text back and takes the caret out, so the save row goes). What is written here rewrites a commit that
    /// exists, and its own words stay in it; a question on leaving would stand in front of every click in the graph.
    /// The save row's button is the one way to keep it. The commit editor's text is another matter: its commit does
    /// not exist yet, so its words live nowhere else (`WipCommitBlock`).
    function syncMessage() {
        if (detailsPane.details.shaHex === detailsPane.baseOid)
            return
        detailsPane.fillMessage(detailsPane.planHoldsDraft)
    }
    /// The resting text a save is measured against: the plan's draft where `drafted` (already saved into the plan),
    /// the commit's message otherwise. The editor is written only when the text moves: the same text assigned back
    /// still sends the caret to the top (`MessageEditor.setMessage`), and a plan taking a typed reword lands here with
    /// the caret in the box.
    function fillMessage(drafted) {
        detailsPane.baseOid = detailsPane.details.shaHex
        detailsPane.baseSubject = drafted ? detailsPane.planDraftSubject
                                          : detailsPane.details.messageSubject
        detailsPane.baseBody = drafted ? detailsPane.planDraftBody : detailsPane.details.messageBody
        if (block.subjectText !== detailsPane.baseSubject
                || block.bodyText !== detailsPane.baseBody)
            block.setMessage(detailsPane.baseSubject, detailsPane.baseBody)
        // Last: the write above reaches `noteTyping` like any keystroke, so a fill made while a plan stands would
        // otherwise leave the text marked as typed under it.
        detailsPane.boxFromPlan = drafted
    }
    /// The boxes' text was written while the plan routed them (that row's `reword` input), not into the plain amend.
    property bool boxFromPlan: false
    /// Latched: by the time a closing plan asks, the state the text was written in is gone.
    function noteTyping() {
        if (detailsPane.intoPlan)
            detailsPane.boxFromPlan = true
    }
    Connections {
        target: block
        function onSubjectTextChanged() { detailsPane.noteTyping() }
        function onBodyTextChanged() { detailsPane.noteTyping() }
        function onWritingChanged() {
            if (block.writing)
                detailsPane.startWriting()
        }
    }
    /// A caret came into an editable card: the boxes take the cut a save writes (`details.editSubject` / `editBody`,
    /// `commit::split_message`) in place of the message shown as recorded (デザイン規約 §リポジトリの文は原文で描く),
    /// so writing starts from what a save keeps. Where the two differ, the difference is the edit's and the save row
    /// stays for it, nothing typed (user decision — ask before changing). Only over the commit's own message as it
    /// rests: a plan's draft is in that cut already, and typed or saved words are the reader's.
    function startWriting() {
        const details = detailsPane.details
        if (detailsPane.boxFromPlan || detailsPane.boxMoved || detailsPane.baseSubject !== details.messageSubject
                || detailsPane.baseBody !== details.messageBody)
            return
        if (block.subjectText !== details.editSubject || block.bodyText !== details.editBody)
            block.setTexts(details.editSubject, details.editBody)
    }
    /// The plan's hold moved without the commit moving, which `syncMessage`'s guard misses (a row left `reword` —
    /// `RebasePlanModel::set_action` — or the draft for the row up arrived). A dropped draft left resting reads as
    /// unchanged, and the next `reword` would refuse with nothing on screen to say why.
    onPlanHoldsDraftChanged: detailsPane.fillMessage(detailsPane.planHoldsDraft)
    /// The plan is gone: a reword left in the boxes would stand under the plain amend as a one-press rewrite
    /// (drafts here are dropped unasked, `syncMessage`). Only what was written under the plan — an amend half-written
    /// before it is the reader's own, and nothing on screen could give it back (headless `plan-amend-kept`). A plan
    /// draft the reader edited is thrown away (user decision — ask before changing); `Discard` holds instead while
    /// there is one (`RepoPage.planDiscards`).
    function dropDraft() {
        if (!detailsPane.boxFromPlan)
            return
        detailsPane.fillMessage(false)
    }
    /// Escape's: the resting text back. Not over a save out — what the boxes hold is what it sends, no draft.
    function revertMessage() {
        if (detailsPane.keysHeld)
            return
        block.setTexts(detailsPane.baseSubject, detailsPane.baseBody)
    }
    /// What was saved becomes the resting text: the model still holds the old message until the selection follows the
    /// save to the commit it made (`RepoPage.followRewrite`), or a plan took it (`RepoPage.planReword`).
    function noteMessageSaved(subject, body) {
        detailsPane.baseSubject = subject
        detailsPane.baseBody = body
    }
    /// A save of the boxes is out (`RepoPage.saveMessage`): the commit it rewrites and the words it sends, `savingOid`
    /// empty while none is. The boxes take no keys until it is answered — the selection follows a landed save to the
    /// commit it made and the boxes start over from that commit's message (`syncMessage`), so a word typed meanwhile
    /// would be in no save, and gone. They look as they stood at the press meanwhile (`MessageEditor.holding`).
    property string savingOid: ""
    property string savingSubject: ""
    property string savingBody: ""
    /// The save landed and the selection follows it (`RepoPage.followRewrite`): the keys stay held until the follow is
    /// over and the commit it went to is read — given back on the old commit, a word typed before the selection
    /// reaches the new one would go with the move.
    property bool savingFollowed: false
    /// The page still owes the selection a landing (`RepoPage.pendingHeadSelect`). It ends on the commit the save made,
    /// or let go where that commit never came (`letGoOfLostRewrite`).
    property bool selectionFollowing: false
    /// The boxes take no keys: a save is out, or landed and followed until the commit the selection went to is read —
    /// or its read failed, or the follow was let go, which leave the boxes on what they hold, words and all.
    readonly property bool keysHeld: detailsPane.savingOid !== ""
                                     && (!detailsPane.savingFollowed || detailsPane.selectionFollowing
                                         || detailsPane.details.loading)
    onSelectionFollowingChanged: letGoLater.restart()
    readonly property TurnLater letGoLater: TurnLater {
        id: letGoLater
        onTriggered: detailsPane.letGoOfFollowedSave()
    }
    /// The keys given back after the follow: the save is over, and a later landing owed for another write holds
    /// nothing. A turn late — the page puts its landing down before it asks the commit's read
    /// (`RepoPage.tryPendingHeadSelect`), and in that turn the read is not out yet.
    function letGoOfFollowedSave() {
        if (detailsPane.savingFollowed && !detailsPane.selectionFollowing && !detailsPane.details.loading) {
            detailsPane.savingOid = ""
            detailsPane.savingFollowed = false
        }
    }
    function noteSaving(oidHex, subject, body) {
        detailsPane.savingOid = oidHex
        detailsPane.savingSubject = subject
        detailsPane.savingBody = body
        detailsPane.savingFollowed = false
    }
    /// The save is over. Landed, the words it sent are the resting text where the boxes still hold them on its commit
    /// — another commit read since is that commit's own, read back as it was —, and where the selection `follows` it
    /// from there the keys wait for the commit it made. Refused, or left behind with the worktree the tab walked away
    /// from, the boxes keep the words to save again.
    function settleSaving(landed, follows) {
        const there = detailsPane.baseOid === detailsPane.savingOid
        if (landed && there && block.subjectText === detailsPane.savingSubject
                && block.bodyText === detailsPane.savingBody)
            detailsPane.noteMessageSaved(detailsPane.savingSubject, detailsPane.savingBody)
        if (landed && follows === true && there) {
            detailsPane.savingFollowed = true
            return
        }
        detailsPane.savingOid = ""
        detailsPane.savingFollowed = false
    }
    function submitMessage() {
        // Silent: the button stands from the moment someone is writing (`MessageActionsRow.editing`), so a press with
        // nothing changed is ordinary.
        if (!detailsPane.editable || !detailsPane.messageDirty || block.subjectText.trim() === "")
            return
        detailsPane.messageSubmitted(detailsPane.details.shaHex, block.subjectText, block.bodyText)
    }
    /// Smoke hook: type the way a keystroke would — not at all while read-only, nor over a save out.
    function setMessageText(subject, body) {
        if (!detailsPane.editable || detailsPane.keysHeld)
            return
        block.setTexts(subject, body)
    }
    /// Smoke hook.
    readonly property alias boxSubject: block.subjectText

    /// A reader was sent here from somewhere that could not hold the whole message (the graph row's hover card): the
    /// boxes mark themselves until the reader's next press (デザイン規約 §hover のツールチップ; `RepoPage.notePress`).
    function callAttention() {
        block.callAttention()
    }
    function dropAttention() {
        block.dropAttention()
    }
    readonly property alias attention: block.attention

    /// Smoke hook: the caret into the description box, as a click puts it.
    function focusDescription() {
        block.focusDescription()
    }
    /// What the box paints — the input side (activeFocus) would read green with the binding cut.
    readonly property color descriptionColor: block.descriptionColor
    readonly property bool descriptionFocused: block.descriptionFocused
    readonly property bool saveRowShown: block.saveRowShown
    /// Smoke hooks: the wheel over the description box, and the ink its bar carries after
    /// (デザイン規約 §QML 実装ルール のバーの明るさ).
    function rollDescription(dy) { block.rollDescription(dy) }
    function holdDescriptionBar(on) { block.holdDescriptionBar(on) }
    readonly property real descriptionBarInk: block.descriptionBarInk
    readonly property real descriptionAt: block.descriptionAt

    // -- what this pane lends the message editor --
    // The pair's geometry lives in `MessageEditor`: in a short pane the file list gives down to its floor, then the
    // description down to its own (`MessageEditor.descShare`); everything else keeps its height.
    /// How short the file list may go: two rows, or the rows it has where it has fewer (`WipPane.listFloor`, same
    /// reason) — counted with every folder open (`DetailsModel.floorRows`), not off the rows standing: the list is
    /// under the block here, and a floor that moved as a folder opened or shut, or the view turned, would move the list
    /// under the hand that pressed. A folder shut by hand leaves an empty row standing; counting files instead would
    /// hide the file under an open folder (user decision — ask before changing). It changes when the next commit's
    /// answer lands, with the message beside it (the list keeps the last commit's rows until then,
    /// `DetailsModel.request`).
    readonly property real listFloor: detailsPane.details.floorRows * Theme.rowHeight
    /// Leaves the file list its band and its floor; past this the block scrolls and the pane's bottom holds
    /// (規約 §窓の床).
    readonly property real blockRoom: Math.max(0, detailsPane.height - Theme.headerHeight
        - (changesBand.visible ? changesBand.height : 0) - detailsPane.listFloor)
    // -- smoke hooks and readouts: automation reads the panes, `MessageEditor` holds the numbers --
    function growDescription(dy) { block.growDescription(dy) }
    function pullDescriptionPast(down) { block.pullDescriptionPast(down) }
    /// Whether the grip is refusing a pull, and where the hand is while it does (scene coordinates). The page draws
    /// the badge (`RepoPage.refusalSource`).
    readonly property alias descRefuses: block.descRefuses
    readonly property alias descPoint: block.descPoint
    readonly property bool descGrips: block.descGrips
    readonly property real descHeight: block.descHeight
    readonly property real descWants: block.descWants
    readonly property real descCap: block.descCap
    readonly property int descListRows: block.descListRows
    /// Whether anything in the block is below the fold, and its complement.
    readonly property bool blockScrolls: block.blockScrolls
    readonly property bool descKeeps: block.descKeeps
    /// How much of the bottom edge is left bare for the corner text the page hangs there (as `WipPane.bottomRoom`).
    readonly property real bottomRoom: detailsPane.height - fileList.y
        - Math.max(0, Math.min(fileList.height, fileList.originY + fileList.contentHeight - fileList.contentY))
    /// Whether that measurement is about this commit yet: a list still being read leaves the whole edge bare, the
    /// same number an empty pane gives. Automation only (`_PGG_AUTO_ACT=corner`, and the description box's pulls, whose
    /// bound is what the list lends — `AutoActDetailsVerbs` `desc_grow`) — a binding re-evaluates when the list
    /// arrives, a photograph does not.
    readonly property bool bottomRoomSettled: !detailsPane.details.loading
        && (fileList.count === 0 || fileList.contentHeight > 0)

    Connections {
        target: detailsPane.details
        function onChanged() {
            detailsPane.syncMessage()
            detailsPane.judgeStash()
            letGoLater.restart()
        }
    }
    Component.onCompleted: {
        detailsPane.syncMessage()
        detailsPane.judgeStash()
    }

    // Where the arrows stand is where the diff is: the page says so through `readPath`, whoever moved it.
    FileRowWalk {
        id: fileWalk
        sides: [{ view: fileList, model: detailsPane.details }]
        readBucket: ""
        readPath: detailsPane.readPath
        onLanded: (bucket, path, origPath) => detailsPane.fileWalked(path, origPath)
    }
    /// Automation only: for a run that presses the arrows and reads where they landed (verify-ui).
    readonly property alias filesWalk: fileWalk
    /// Automation only: the list's bar, for a run to read what it paints and hold it for a shot. It stands in for
    /// every `PaneScrollBar` — same component, same two states (verify-ui).
    readonly property ScrollBar filesBar: fileList.ScrollBar.vertical

    /// How far this pane's content runs past its right edge, in px — headless cannot see a cut glyph. `fileList`
    /// fills with no margins, so its width is the column's laid-out width (rules-refs/app-ui.md, the
    /// `Layout.fillWidth` line).
    readonly property real contentOverflow: Math.max(0, fileList.width - detailsPane.width)
    /// The same the other way up, for `window-floor`: how far the column runs past the pane's bottom once the file
    /// list has given everything it has.
    readonly property real contentOverHeight: Math.max(0, detailsPane.implicitHeight - detailsPane.height)

    spacing: 0

    // `COMMIT` or the stash's band: exactly one stands and both are `headerHeight`, so `blockRoom` reads the token —
    // a layout gives a hidden child no height. The word is the only tell of how the files below were read: what three
    // or more commits all changed, or what differs between exactly two (デザイン規約 §複数のコミットを選ぶ).
    PaneHeader {
        visible: detailsPane.stashRef === ""
        text: !detailsPane.choosing ? qsTr("COMMIT")
                                    : detailsPane.details.comparing ? qsTr("COMPARING") : qsTr("COMMITS")
        count: detailsPane.choosing ? detailsPane.details.selectionCount : -1
    }
    StashActionsBand {
        Layout.fillWidth: true
        stashRef: detailsPane.stashRef
        held: detailsPane.stashHeld
        onApplyRequested: detailsPane.applyStashRequested()
        onPopRequested: detailsPane.popStashRequested()
    }
    // A picture of the choice, whose presses drop a commit or find it on the graph: picking is the graph's, and a
    // second place to pick is a second place the choice could disagree with itself.
    AppListView {
        id: chosenList
        visible: detailsPane.choosing
        Layout.fillWidth: true
        // Divided as the worktree's buckets are (規約 §バケツごとの一覧): a list that has room is its content's height
        // and does not scroll; only one that overflows does. This list's want is counted, not read
        // off its content: a view's content height is 0 for the frame its model is replaced in, which would flash the
        // pane to the list below each time the choice changes. The margins are counted too, or the view stands short
        // of its own content and scrolls with nothing to reach. The files' want is read off their content: the tree
        // view adds folder rows, which a count of files cannot measure. Headless: `graph-choose`'s `spare=0`.
        Layout.preferredHeight: detailsPane.choosing
            ? Math.min(chosenList.topMargin + detailsPane.chosenCommits.length * Theme.graphRowHeight
                       + chosenList.bottomMargin,
                       Math.max(detailsPane.listRoom / 2, detailsPane.listRoom - fileList.contentHeight))
            : 0
        // `spaceXs` over the first face and under the last (user decision — ask before changing). Each face stands in
        // its row's middle moved down to its summary's capitals (`ChosenCommitRow`), so the two margins differ by that
        // drop twice. The top one can go below zero: what it then hides is the first row's empty air, and the row's
        // hover wash stops at the band.
        topMargin: Theme.spaceXs - (Theme.graphRowHeight - Theme.iconLg) / 2 - detailsPane.chosenFaceDrop
        bottomMargin: Theme.spaceXs - (Theme.graphRowHeight - Theme.iconLg) / 2 + detailsPane.chosenFaceDrop
        model: detailsPane.chosenCommits
        verticalBar: PaneScrollBar {}
        // The rows moved under the hand (`HandWatch.rowsMoved`); the choice changing moves each row, which says so
        // itself (`ChosenCommitRow.placeMoved`). The rows' tips read the same hand (`TipAsk.hand`).
        rowsHand: paneHand
        onContentYChanged: paneHand.rowsMoved()
        delegate: ChosenCommitRow {
            faceDrop: detailsPane.chosenFaceDrop
            cardKey: detailsPane.cardKey
            paneHand: paneHand
            onHoverRequested: (row, inside) => detailsPane.rowHoverRequested(row, inside)
            onRewritten: row => detailsPane.rowRewritten(row)
            onCopyRequested: text => detailsPane.copyRequested(text)
            onDropRequested: oidHex => detailsPane.commitDropRequested(oidHex)
            onShowRequested: oidHex => detailsPane.commitShowRequested(oidHex)
        }
    }
    /// Automation only (verify-ui).
    function chosenRowAt(index) {
        return chosenList.itemAtIndex(index)
    }
    /// Automation only: for a run that scrolls the list itself and reads where it went.
    readonly property alias chosenView: chosenList
    /// Automation only (verify-ui): the list has laid its rows out, and how far its content runs past the view,
    /// margins counted — a few pixels of scroll look like none in a picture.
    readonly property bool chosenListDrawn: chosenList.visible && chosenList.contentHeight > 0
    readonly property real chosenListSpare: Math.max(
        0, chosenList.topMargin + chosenList.contentHeight + chosenList.bottomMargin - chosenList.height)
    /// How far every listed face moves down to its summary's capitals (`ChosenCommitRow.faceDrop`), read once off a
    /// word set as the rows set theirs.
    readonly property real chosenFaceDrop: WordFace.capitalDropOf(faceDropProbe.baselineOffset,
                                                                  faceDropProbe.pixelSize, faceDropProbe.height)
    LineText {
        id: faceDropProbe
        visible: false
        text: "X"
    }
    DetailsMessageBlock {
        id: block
        visible: !detailsPane.choosing
        Layout.fillWidth: true
        Layout.preferredHeight: Math.min(block.wants, detailsPane.blockRoom)
        details: detailsPane.details
        blockRoom: detailsPane.blockRoom
        listHeight: fileList.height
        listFloor: detailsPane.listFloor
        paneWidth: detailsPane.width
        editable: detailsPane.editable
        editBlocked: detailsPane.editBlocked
        saving: detailsPane.keysHeld
        busy: detailsPane.busy
        published: detailsPane.published
        amendEmpties: detailsPane.amendEmpties
        amendWaits: detailsPane.amendWaits
        amendConflicted: detailsPane.amendConflicted
        amendNoIdentity: detailsPane.amendNoIdentity
        intoPlan: detailsPane.intoPlan
        messageDirty: detailsPane.messageDirty
        signatureKind: detailsPane.signatureKind
        signatureCode: detailsPane.signatureCode
        signatureSigner: detailsPane.signatureSigner
        committerFace: detailsPane.committerFace
        committerFaceUrl: detailsPane.committerFaceUrl
        keptFace: detailsPane.keptFace
        keptFaceUrl: detailsPane.keptFaceUrl
        stashed: detailsPane.stashShown
        signsCommits: detailsPane.signsCommits
        signingTip: detailsPane.signingTip
        avatarPointedAt: detailsPane.avatarPointedAt
        signaturePointedAt: detailsPane.signaturePointedAt
        summaryPointedAt: detailsPane.summaryPointedAt
        savePointedAt: detailsPane.savePointedAt
        mateCardInside: authorCards.matesPointerInside
        authorCardInside: authorCards.authorPointerInside
        parentCardOpen: authorCards.parentCardOpen
        onAvatarClicked: detailsPane.avatarClicked()
        onCopyRequested: text => detailsPane.copyRequested(text)
        onParentClicked: oidHex => detailsPane.parentClicked(oidHex)
        onOpenMateRequested: at => authorCards.pointMates(at)
        onSettleMateRequested: authorCards.settleMates()
        onOpenParentsRequested: line => authorCards.pointParents(line)
        onSettleParentsRequested: authorCards.settleParents()
        onOpenAuthorRequested: at => authorCards.pointAuthor(at)
        onSettleAuthorRequested: authorCards.settleAuthor()
        onEscaped: detailsPane.revertMessage()
        onSaveRequested: detailsPane.submitMessage()
    }
    // Outside the scrolling block: a list whose heading has scrolled away is a list of nothing in particular.
    DetailsChangesBand {
        id: changesBand
        visible: detailsPane.details.shaHex !== "" || detailsPane.choosing
        Layout.fillWidth: true
        count: detailsPane.details.fileTotal
        treeView: detailsPane.details.treeView
        onChosen: tree => detailsPane.details.setTreeView(tree)
    }
    AppListView {
        id: fileList
        Layout.fillWidth: true
        Layout.fillHeight: true
        // Its foot is laid out from the window's foot (`WindowPixels.reach`).
        Layout.bottomMargin: WindowPixels.reach(fileList)
        model: detailsPane.details
        // The pane's own bar — the style's is what `AppListView` hands the graph, the diff and the log.
        verticalBar: PaneScrollBar {}
        // The rows moved under the hand (`HandWatch.rowsMoved`) — a scroll (the arrows' walk bringing a row on
        // included), a folder opened or closed above it, the list stepping down the pane as the block over it changes
        // — so a row's tip does not come out on a file brought under a still hand (`TipAsk.hand`). Another commit
        // landing is told above (`shownSha`).
        rowsHand: paneHand
        onContentYChanged: paneHand.rowsMoved()
        onCountChanged: paneHand.rowsMoved()
        onYChanged: paneHand.rowsMoved()
        // The arrows move the file being read (`FileRowWalk`); Qt's own key navigation moves
        // `currentIndex` and tells nobody.
        keyNavigationEnabled: false
        Keys.onUpPressed: event => event.accepted = fileWalk.stepFile(-1, event.isAutoRepeat)
        Keys.onDownPressed: event => event.accepted = fileWalk.stepFile(1, event.isAutoRepeat)
        Keys.onReleased: event => {
            if ((event.key === Qt.Key_Up || event.key === Qt.Key_Down) && !event.isAutoRepeat)
                fileWalk.keyUp()
        }
        Keys.onMenuPressed: event => event.accepted = detailsPane.menuFromKeys()
        delegate: FileRowDelegate {
            listWidth: fileList.width
            pointedTipRow: detailsPane.pointedTipRow
            readPath: detailsPane.readPath
            // The press that opened the diff landed in this list, so the keyboard is here; a folder row does not
            // take it, since nothing is read from one.
            onActivated: (bucket, path, origPath) => {
                fileList.forceActiveFocus()
                detailsPane.fileActivated(path, origPath)
            }
            onFolderToggled: key => detailsPane.details.toggleFolder(key)
            // A right-click is a press: the keyboard comes here as it does with a file read.
            onMenuRequested: (path, origPath, change) => {
                fileList.forceActiveFocus()
                detailsPane.fileMenuRequested(path, origPath, change)
            }
        }
    }
}
