import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude
import platitude.ui
import platitude.ui.face
import platitude.ui.words

// The way out of a stopped operation, in the worktree pane under the commit button (whose seat already means
// "conclude this"); the file list moves down for it. Framed, and standing from the stop on: while the operation is
// stopped this is the pane's subject. The badge only says the state; the ways out are here.
Rectangle {
    id: opExitCard

    required property var repoTab
    required property var worktree

    // The row-head seat on every row, as a menu card keeps it (`AppMenu.leadSeat`): every stop with rows has the held
    // `--abort`, so it always stands open.
    readonly property real leadSeat: Theme.iconMd
    /// Whether leaving the stopped commit out costs nothing — core's rule (`offers::skip_is_free`).
    readonly property bool skipIsFree: opExitCard.worktree.opSkipFree
    /// `--continue` waits on a stage or unstage press holding it back (`RepoTab.stagingUnseen`): the step's commit is
    /// the index git holds, not yet the one on screen. The one reason the row says (`Words.stagingWait`, git running or
    /// not) — the conflicted rows say theirs, so not while one stands.
    readonly property bool continueWaits:
        opExitCard.repoTab.stagingUnseen && opExitCard.worktree.conflictCount === 0
    /// Why git turns `--continue` down off the tree on screen, said on the row: a rebase over unstaged changes to
    /// tracked files (`You must edit all merge conflicts and then mark them as resolved`) — a submodule's go through,
    /// git checking with `--ignore-submodules` (`WorktreeModel.unstagedBesideGitlinks`) —, and a pick or a revert with
    /// nothing staged, whose commit would come out empty (`The previous cherry-pick is now empty` / `nothing to
    /// commit`) whatever stands unstaged beside it; its way on is `--skip`. Measured on 2.55; a pick goes on over
    /// unstaged changes where something is staged, and a rebase drops an empty step itself. Then a step's commit
    /// git has said it lacks a person for (`identityLacking`). The conflicted rows say theirs first; `""` where it
    /// goes.
    readonly property string continueRefused: {
        const tree = opExitCard.worktree
        if (tree.conflictCount > 0)
            return ""
        if (tree.opCommand === "rebase" && tree.unstagedBesideGitlinks)
            return qsTr("Changes not staged — stage or discard them first")
        if ((tree.opCommand === "cherry-pick" || tree.opCommand === "revert") && tree.stagedCount === 0)
            return qsTr("Nothing left to commit — leave this commit out")
        if (opExitCard.identityLacking)
            return Words.noIdentity
        return ""
    }
    /// git has said it lacks a name or an email the stopped step's commit records — the commit `--continue` makes of
    /// what is staged (`GitFacts.continueNeeds`, `identity::Needs::of_continue`): a rebase's and a pick's keep the
    /// stopped commit's author, the committer alone (`RepoTab.committerMissing`); a revert's are one's own, both
    /// (`identityMissing`). An `includeIf "onbranch:"` identity is git's no longer once a rebase has HEAD detached,
    /// and the read behind that status says so (`RepoSession::authorship_status`). Nothing staged, a rebase's may
    /// make no commit — the step drops, the ones after it may fast-forward — so git answers at the press; a pick's or
    /// a revert's is refused above.
    readonly property bool identityLacking: opExitCard.worktree.stagedCount > 0
        && (GitFacts.continueNeeds(opExitCard.worktree.opCommand) === "committer"
            ? opExitCard.repoTab.committerMissing : opExitCard.repoTab.identityMissing)
    /// The tree's door waits (`RepoTab.doorWaits("tree")`: core's `Door::Tree`, held while a write out meets what it
    /// relies on — `Footprint::meets` — from its ask to what it left being read again). Every way out stays down
    /// through it, the merge's button too (user decision — ask before changing), as the toolbar's `stash` does
    /// (`BandStashButton`): git answers ahead of that reading, so the stop on screen is still the one before the
    /// answer, and a press would land on a stop nobody has seen. A write that meets none of it leaves the stop as it
    /// is, and the ways out open. A row pressed through keeps its fill and ring as long (`OpExitRow.waiting`), and
    /// none says why (`OpExitRow.blockedWhy`). Net: `tst_stagingwaits`.
    readonly property bool commandOut: opExitCard.repoTab.writesOutRevision >= 0
                                       && opExitCard.worktree.readingRevision >= 0
                                       && opExitCard.repoTab.doorWaits("tree", "")
    readonly property real codeColW: {
        let widest = 0
        for (let i = 0; i < opExitCol.children.length; i++) {
            const row = opExitCol.children[i]
            if (row && row.visible && row.codeColSeat !== undefined)
                widest = Math.max(widest, row.codeColSeat)
        }
        return widest
    }
    /// Every row's sentence stands under its chip once any row's would break inside a word beside it
    /// (`OpExitRow.stacked`): rows of two shapes would read as two kinds of row.
    readonly property bool stacked: {
        for (let i = 0; i < opExitCol.children.length; i++) {
            const row = opExitCol.children[i]
            if (row && row.visible && row.breaksBeside === true)
                return true
        }
        return false
    }

    /// The stop this card shows, as the press names it to core ([`leave`]): the operation and, where it counts them,
    /// the step. What every counted way out is aimed at (`HoldDriver.premise`): a rebase carried on outside stops
    /// again with its rows as they were, and the presses made on the stop before it would take the new one.
    readonly property string stop: opExitCard.worktree.opCommand + "\n" + opExitCard.worktree.opStep
    /// A way out of the stop this card shows ([`stop`]). git's `--skip` and `--abort` name no stop, so the press
    /// carries this one and core refuses it where another stands by the time it runs (`integrate::StopSeen`).
    function leave(how) {
        opExitCard.repoTab.resolveOperation(how, opExitCard.worktree.opCommand, opExitCard.worktree.opStep)
    }

    /// Automation: whether the card offers a row — the picture cannot say, since the card sizes itself to what it
    /// holds. `--abort` goes to the merge's button first: its `code` is the bool "the label is a command", not a
    /// row's flag, so the scan below never finds it (`completeOpExit` likewise).
    function offersOpExit(code) {
        if (code === "--abort" && abortButton.visible)
            return true
        for (let i = 0; i < opExitCol.children.length; i++) {
            const row = opExitCol.children[i]
            if (row && row.code === code)
                return row.visible
        }
        return false
    }

    /// Automation: run one of the held rows to its end, named by its flag.
    function completeOpExit(code) {
        if (code === "--abort" && abortButton.visible)
            return abortButton.completeHold()
        for (let i = 0; i < opExitCol.children.length; i++) {
            const row = opExitCol.children[i]
            if (row && row.code === code)
                return row.completeHold()
        }
        return false
    }

    /// A stopped merge has no card: it is one button (`abortButton`), and a frame and heading around one button would
    /// draw a box around a box (デザイン規約 §進行中の操作から出る). Bare drops the frame, the ground, the heading and
    /// the inner margins.
    readonly property bool bare: opExitCard.worktree.opMerging

    visible: opExitCard.worktree.opStanding
    /// How far a row's fill reaches past the row into the card's side padding (`OpExitRow.fillBleed`): the column's
    /// margin (`opExitCol`) less the frame, so the fill meets the frame's inside.
    readonly property real rowBleed: Theme.spaceXs - Theme.borderWidth
    implicitHeight: opExitCol.implicitHeight + (opExitCard.bare ? 0 : 2 * Theme.spaceXs)
    color: opExitCard.bare ? "transparent" : Theme.bgBase
    radius: Theme.radiusMd
    border.color: opExitCard.bare ? "transparent" : Theme.warning
    border.width: opExitCard.bare ? 0 : Theme.borderWidth
    ColumnLayout {
        id: opExitCol
        anchors.fill: parent
        // Bare, the button lines up with the commit button above.
        anchors.margins: opExitCard.bare ? 0 : Theme.spaceXs
        spacing: 0
        // The heading and the `edit` line open at the card's inner edge, a seat left of the rows' words (`leadSeat`):
        // the rows a press runs stand their words after that seat, and the lines that only say something stand out of
        // it, so the step tells what can be pressed from what cannot (user decision, while the card keeps its frame and
        // rows as they are — ask before changing).
        RowLayout {
            visible: !opExitCard.bare
            Layout.fillWidth: true
            Layout.leftMargin: Theme.spaceXs
            Layout.bottomMargin: Theme.spaceXs
            spacing: Theme.spaceXs
            PlainTextLabel {
                id: opName
                text: opExitCard.worktree.opText
                font.pixelSize: Theme.fontMd
                font.weight: Theme.fontWeightStrong
                color: Theme.warning
            }
            // Bisect, when it is running alongside. The mark between the two names is drawn (規約 §余白): the `·`
            // between words in its place, on the face's own `+`'s middle (デザイン規約 §アイコンの席 の字の代替).
            DotMark {
                visible: opExitCard.worktree.opAlso !== ""
                tint: Theme.warning
                Layout.preferredHeight: opName.implicitHeight
                size: opName.font.pixelSize
                wordBase: opName.baselineOffset
            }
            PlainTextLabel {
                visible: opExitCard.worktree.opAlso !== ""
                text: opExitCard.worktree.opAlso
                font.pixelSize: Theme.fontMd
                font.weight: Theme.fontWeightStrong
                color: Theme.warning
            }
            // How far it got. The dash stays a character, not a drawn mark: it is part of a sentence, and renders
            // alike on both OSes.
            PlainTextLabel {
                visible: opExitCard.worktree.opSteps > 0
                text: qsTr("— %1 of %2")
                      .arg(opExitCard.worktree.opStep)
                      .arg(opExitCard.worktree.opSteps)
                font.pixelSize: Theme.fontSm
                font.weight: Theme.fontWeightStrong
                color: Theme.warning
            }
            // Takes the slack, or the layout centres what it cannot fill.
            Item { Layout.fillWidth: true }
        }
        // The plan's own `edit` stop: its tree is as clean as an emptied commit's, so without this line the card cannot
        // say why it stands — and `--skip` below is a hold again, since it takes that commit out
        // (`offers::skip_is_free`). Told by git's own mark (`integrate::rebase_standing`, read only while
        // the status says rebasing), never by the progress counts: only rebase writes those, so a stepping cherry-pick
        // would read as a merge. Headless: `rebase-edit-stop --preset plan`. It opens where the heading does, out of
        // the rows' seat (above).
        RowLayout {
            visible: opExitCard.worktree.opEditing
            Layout.fillWidth: true
            Layout.leftMargin: Theme.spaceXs
            Layout.bottomMargin: Theme.spaceXs
            spacing: Theme.spaceXs
            // The chip stands on the line's first row, on its baseline in whole pixels (as `AskBar`'s heading).
            CodeChip {
                id: editChip
                spells: "command"
                word: "edit"
                size: Theme.fontSm
                tint: Theme.textSecondary
                Layout.alignment: Qt.AlignTop
                Layout.topMargin: WordFace.baselineDrop(editChip.baselineOffset, editWords.baselineOffset)
            }
            // **Wrapped, never cut** (user decision — ask before changing): the second half is what to do, and a cut
            // takes exactly that. The words are where it stopped and the one move wanted, nothing else (user decision
            // — ask before changing): why it stopped is the chip's, what comes after it the `--continue` row under it,
            // and that more steps follow the heading's count. `<sha8>` is the commit HEAD sits on, not the todo's id
            // (`opEditOid`). HEAD sits on that commit, so the message boxes above are the tool
            // (`offers::message_edit` の edit 停止の免除).
            CardText {
                id: editWords
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                Layout.topMargin: WordFace.baselineDrop(editWords.baselineOffset, editChip.baselineOffset)
                text: opExitCard.worktree.opEditOid !== ""
                      ? qsTr("Stopped at %1 — amend it above")
                            .arg(opExitCard.worktree.opEditOid.substring(0, 8))
                      : qsTr("Stopped — amend the commit above")
                pixelSize: Theme.fontSm
                color: Theme.textSecondary
            }
        }
        // **Not for a merge**: its `--continue` *is* the commit the button above makes, and a row here would be a
        // second door onto it with no message box (デザイン規約 §進行中の操作から出る).
        OpExitRow {
            Layout.fillWidth: true
            codeColW: opExitCard.codeColW
            stacked: opExitCard.stacked
            leadSeat: opExitCard.leadSeat
            fillBleed: opExitCard.rowBleed
            waiting: opExitCard.commandOut
            code: "--continue"
            text: qsTr("Carry on with what is staged")
            visible: !opExitCard.worktree.opMerging
            // Dim while a conflict remains: git refuses then, and the commit button dims for the same reason. Dim
            // too while a stage or unstage press holds it back, as the commit button does (`continueWaits`).
            enabled: !opExitCard.commandOut
                     && opExitCard.worktree.conflictCount === 0 && !opExitCard.continueWaits
                     && opExitCard.continueRefused === ""
            blockedWhy: opExitCard.continueWaits ? Words.stagingWait : opExitCard.continueRefused
            onPicked: opExitCard.leave("continue")
        }
        // A merge steps through nothing: no commit to leave out, and nowhere to stop stepping.
        OpExitRow {
            id: skipRow
            Layout.fillWidth: true
            codeColW: opExitCard.codeColW
            stacked: opExitCard.stacked
            leadSeat: opExitCard.leadSeat
            fillBleed: opExitCard.rowBleed
            waiting: opExitCard.commandOut
            code: "--skip"
            text: qsTr("Leave this commit out")
            // Off the count the presses under way were given, so tag and gesture agree between presses
            // (`OpExitRow.armedPresses`).
            note: skipRow.armedPresses <= 0 ? qsTr("nothing in it") : ""
            visible: opExitCard.worktree.opStepping
            enabled: !opExitCard.commandOut
            // Held only where a real commit is lost (デザイン規約 §回数押し): conflicted or resolved and staged, the
            // commit's content goes with it and lives on only in the reflog. An emptied commit's stop loses nothing —
            // git itself says it is empty and names `--skip` — so a click and `nothing in it`. That stop is the only
            // place a reader meets `--skip` at all: an interactive rebase stopping on a commit that came out empty (the
            // road squash / reword / drop take); a plain rebase drops such a commit unasked, and a cherry-pick /
            // revert onto content already there is skipped by core and lands as nothing having happened
            // (`integrate::pick`).
            holdPresses: opExitCard.skipIsFree ? 0 : Metrics.holdPressesWarned
            premise: opExitCard.stop
            // The work done on this stop goes with it, and the discard record keeps none of a stopped operation's.
            holdTone: Theme.danger
            onPicked: opExitCard.leave("skip")
        }
        OpExitRow {
            Layout.fillWidth: true
            codeColW: opExitCard.codeColW
            stacked: opExitCard.stacked
            leadSeat: opExitCard.leadSeat
            fillBleed: opExitCard.rowBleed
            waiting: opExitCard.commandOut
            code: "--quit"
            text: qsTr("Stop stepping, keep the tree")
            // **The tree it keeps is the conflicted one**: git drops the operation but leaves every unmerged path, so
            // this card goes while the files still wait (デザイン規約 §進行中の操作から出る).
            note: opExitCard.worktree.conflictCount > 0 ? qsTr("conflicts stay") : ""
            visible: opExitCard.worktree.opStepping
            enabled: !opExitCard.commandOut
            onPicked: opExitCard.leave("quit")
        }
        OpExitRow {
            Layout.fillWidth: true
            codeColW: opExitCard.codeColW
            stacked: opExitCard.stacked
            leadSeat: opExitCard.leadSeat
            fillBleed: opExitCard.rowBleed
            waiting: opExitCard.commandOut
            code: "--abort"
            text: qsTr("Undo it all and go back")
            visible: !opExitCard.worktree.opMerging
            enabled: !opExitCard.commandOut
            holdPresses: Metrics.holdPressesWarned
            premise: opExitCard.stop
            // Everything the operation did since it started goes, none of it on the discard record.
            holdTone: Theme.danger
            onPicked: opExitCard.leave("abort")
        }
        // A merge's only way out (`bare`; user decision — ask before changing): the commit button's shape in red, so
        // the two read as the pair that finishes the merge and the one that puts it back. The word is red because the
        // gesture is a hold (§回数押し); `holdTone` defaults to `frameColor`, so the fill fills the frame. The phrase
        // carries the hold's mark inside it (`ActionButtonLabel.phraseHoldPresses`): the seat would stand at the row's
        // left edge, apart from the centred phrase.
        ActionButton {
            id: abortButton
            Layout.fillWidth: true
            visible: opExitCard.bare
            centred: true
            tone: Theme.danger
            frameColor: Theme.danger
            holdPresses: Metrics.holdPressesWarned
            premise: opExitCard.stop
            // The whole command in git's spelling (§git 用語のコード表記), as the commit button's `commit --amend`: on a
            // one-row exit the chip is the only thing naming the operation. The words read on from the chip as one
            // sentence and name where it lands, as the commit button above names where it commits
            // (`WipPane.commitTarget`): nothing done since the merge began survives it (user decision — ask before
            // changing). Short of room, the phrase gives way as every phrase does (`ActionButtonLabel`).
            phraseHead: "merge --abort"
            //: Reads on from the `merge --abort` chip; then the branch it lands on, or HEAD when detached, as a chip.
            words: qsTr("and go back to")
            phraseTail: opExitCard.worktree.headCalled
            // A name's ink (`Words.nameInk`): the branch stood on in its own, a detached `HEAD` plain — the words' over
            // the fill and while the button waits or cannot be pressed.
            phraseTailTint: Words.nameInk(abortButton.fg, opExitCard.worktree.detached ? undefined : Theme.textLink)
            phraseTailMark: opExitCard.worktree.detached ? "" : "branch"
            enabled: !opExitCard.commandOut
            onHeld: opExitCard.leave("abort")
        }
    }
}
