import QtQuick
import QtTest
import platitude.ui
import platitude.ui.words

// Whether presses keep the meaning their gesture began with (rules-refs/app-ui.md「回数押しか否かは最初の押下で確定する」),
// and what the last press does. The state deciding it flips on its own, and the flip has to land between two presses —
// a stretch no picture or headless run can stand in.
Item {
    id: root
    width: 400
    height: 600

    readonly property int presses: Metrics.holdPressesWarned

    readonly property HoldDriver drive: HoldDriver {
        id: drive
        holdPresses: root.presses
    }

    SignalSpy {
        id: finishes
        target: drive
        signalName: "finished"
    }
    SignalSpy {
        id: landings
        target: drive
        signalName: "landed"
    }

    ActionButton {
        id: button
        width: 120
        height: 32
        words: "push"
        holdPresses: root.presses
    }
    SignalSpy {
        id: clicks
        target: button
        signalName: "activated"
    }
    SignalSpy {
        id: holds
        target: button
        signalName: "held"
    }

    /// As much of a tab as the band's push button reads. Both are behind their remote, so the count cannot tell them
    /// apart.
    component Tab: QtObject {
        id: tab
        property int tab_id: 0
        /// Where the push goes (`pushFacts.target`).
        property string target: ""
        /// The branch the worktree is on — what a push actually sends.
        property string branch: ""
        /// The far side's commit on screen, which the overwrite is leased to (`pushFacts.lease`).
        property string lease: "aaaa"
        property int sent: 0
        /// Which branch went, read back the way the page would send it.
        property string sentBranch: ""
        property var pushFacts: ({ "state": "behind", "overwrites": true, "target": tab.target, "ahead": 0,
                                   "behind": 1, "lease": tab.lease })
        property bool pushFailed: false
        property bool planShown: false
        property bool canPush: false
        property bool canForcePush: true
        property string pushFailReason: ""
        property QtObject pageTab: QtObject { property bool pushing: false }
        /// Whether the status has read what that branch's push stands on (`WorktreeModel.headPush`).
        property bool settled: true
        property QtObject pageWorktree: QtObject {
            property string branch: tab.branch
            property var headPush: ({ "settled": tab.settled })
        }
        function forcePush() { tab.sent++; tab.sentBranch = tab.branch }
        function pushNow() { tab.sent++; tab.sentBranch = tab.branch }
    }
    readonly property Tab here: Tab { tab_id: 1; branch: "main"; target: "origin/main" }
    readonly property Tab there: Tab { tab_id: 2; branch: "release"; target: "origin/release" }

    BandPushButton {
        id: band
        // Clear of the plain button above: the mouse presses below are delivered by position.
        y: 48
        width: 160
        height: 32
        curPage: root.here
    }
    /// Somewhere else for the focus to go, the way opening another tab takes it.
    Item { id: elsewhere }

    /// The question a switch raises over a stopped rebase: `rebase --abort`, held — until the rebase ends outside and
    /// it asks the plain switch (`LeaveFlow`).
    AskBar {
        id: askBar
        y: 100
        width: 360
        label: "Undo it and go?"
        code: "rebase --abort"
        danger: true
        hold: true
        onConfirmed: askBar.open = false
    }
    /// The stopped operation's `--skip`, held while the stop holds work — until it comes out empty
    /// (`OpExitCard.skipIsFree`).
    OpExitRow {
        id: exitRow
        y: 240
        width: 340
        code: "--skip"
        text: "Leave this commit out"
        holdPresses: root.presses
    }
    SignalSpy {
        id: exitPicks
        target: exitRow
        signalName: "picked"
    }
    /// A cherry-pick stopped on a conflict, as the exit card reads it (`WorktreeModel`), and what the card sends
    /// (`RepoTab.resolveOperation`).
    readonly property QtObject stopTree: QtObject {
        id: stopTree
        readonly property string opText: "CHERRY-PICKING"
        readonly property bool opStanding: true
        readonly property string opAlso: ""
        readonly property string opCommand: "cherry-pick"
        readonly property int opStep: 0
        readonly property int opSteps: 0
        property string opStop: "first"
        readonly property bool opEditing: false
        readonly property string opEditOid: ""
        readonly property bool opMerging: false
        readonly property bool opStepping: true
        readonly property bool opSkipFree: false
        readonly property int conflictCount: 1
        readonly property int stagedCount: 0
        readonly property bool unstagedBesideGitlinks: false
        readonly property int readingRevision: 0
        readonly property bool detached: true
        readonly property string headCalled: "HEAD"
    }
    readonly property QtObject stopTab: QtObject {
        id: stopTab
        property var sent: []
        readonly property bool stagingUnseen: false
        readonly property bool committerMissing: false
        readonly property bool identityMissing: false
        readonly property int writesOutRevision: 0
        function doorWaits(door, name) { return false }
        function resolveOperation(how) {
            stopTab.sent = stopTab.sent.concat([how])
        }
    }
    OpExitCard {
        id: exitCard
        y: 300
        width: 360
        repoTab: stopTab
        worktree: stopTree
    }
    /// A menu row aimed at a ref, which a read under the open menu can move (`BranchDeleteRow`'s premise).
    AppMenu {
        id: menu
        AppMenuItem {
            id: menuRow
            code: "branch -D"
            words: "topic"
            holdPresses: root.presses
            premise: "here"
        }
    }

    TestCase {
        name: "HoldLatch"
        when: windowShown

        /// One press as a hand makes it: down, then up.
        function click() {
            drive.begin()
            drive.letUp()
        }
        function keyClickSpace(times) {
            for (let i = 0; i < times; i++) {
                keyPress(Qt.Key_Space)
                keyRelease(Qt.Key_Space)
            }
        }

        function init() {
            // A count gone under the focus asks nothing of Qt that it refuses (`ActionButton.countedInFocus`).
            failOnWarning(/Cannot set activeFocusOnTab/)
            drive.settle()
            drive.letUp()
            drive.holdPresses = root.presses
            drive.premise = ""
            drive.waiting = false
            drive.unspoil()
            drive.spoilTold.interval = Metrics.tipReadMs
            // A drop told on a button in the test before stands for `tipReadMs`, past a press.
            band.holdDrive.unspoil()
            button.holdDrive.unspoil()
            button.premise = ""
            button.enabled = true
            button.holdPresses = root.presses
            finishes.clear()
            landings.clear()
            clicks.clear()
            holds.clear()
            band.curPage = root.here
            root.here.branch = "main"
            root.here.settled = true
            root.here.target = "origin/main"
            root.here.lease = "aaaa"
            root.here.sent = 0
            root.here.sentBranch = ""
            root.there.sent = 0
            root.there.sentBranch = ""
            // Keys counted on the band in the test before this one go with the focus, so nothing carries over.
            band.forceActiveFocus()
            keyRelease(Qt.Key_Space)
            elsewhere.forceActiveFocus()
            tryVerify(() => !band.gesturing)
            tryVerify(() => !drive.gesturing)
            // A button pressed through in the test before is locked for its floor.
            tryVerify(() => !button.gesturing)
            askBar.open = false
            askBar.hold = true
            askBar.pointedAt = false
            exitRow.holdPresses = root.presses
            exitRow.enabled = true
            exitRow.holdDrive.unspoil()
            exitPicks.clear()
            stopTree.opStop = "first"
            stopTab.sent = []
            menu.dismiss()
            menuRow.holdPresses = root.presses
            menuRow.premise = "here"
            menuRow.nameMark = ""
            menuRow.codeName = ""
            tryVerify(() => askBar.shut && !exitRow.gesturing && !menu.visible)
        }

        function test_the_count_is_taken_at_the_first_press_and_kept() {
            compare(drive.armedPresses, root.presses)
            drive.begin()
            drive.holdPresses = 0
            compare(drive.armedPresses, root.presses, "the hand still down keeps the count it was made with")
            verify(drive.stale, "and says the answer it was made under has gone")
            compare(drive.count, 0, "the presses made under it are dropped")
            drive.letUp()
            compare(drive.armedPresses, 0, "the latch opens once the hand is up")
            verify(drive.stale, "and what was lost stays lost until something is pressed again")
            drive.begin()
            verify(!drive.stale, "which is the press")
        }

        /// The premise holds the target as well: it can be swapped while the count stays put, and presses finished on
        /// the new target would answer a question nobody asked.
        function test_presses_whose_target_went_count_for_nothing() {
            drive.premise = "here"
            click()
            drive.premise = "there"
            verify(drive.stale, "the presses were made against something else")
            compare(drive.count, 0)
            for (let i = 1; i < root.presses; i++)
                click()
            compare(finishes.count, 0, "so the presses left over start a new count, short of the last press")
        }

        /// The band outlives the page it points at, and the count is the same for both tabs: only the premise keeps
        /// the last press from overwriting a repository the hand never pointed at.
        function test_a_band_count_does_not_follow_the_tab_that_replaced_it() {
            band.forceActiveFocus()
            keyClickSpace(1)
            tryVerify(() => band.holdProgress > 0)
            band.curPage = root.there
            compare(band.holdProgress, 0, "dropped at once, not by the idle reset")
            keyClickSpace(root.presses - 1)
            compare(root.there.sent, 0, "the tab that arrived is not the one the presses began on")
            compare(root.here.sent, 0, "and neither is the one it left")
        }

        /// Two local branches can track one remote one: a switch between them leaves `origin/main` on the button while
        /// `PublishFlow.forcePush` would send the other branch (`worktree.branch`).
        function test_a_band_count_does_not_follow_a_branch_that_replaced_it() {
            band.forceActiveFocus()
            keyClickSpace(1)
            tryVerify(() => band.holdProgress > 0)
            root.here.branch = "main-rework"
            compare(band.holdProgress, 0, "dropped at once, not by the idle reset")
            keyClickSpace(root.presses - 1)
            compare(root.here.sent, 0, "the branch under the presses went, so nothing is sent: " + root.here.sentBranch)
        }

        /// A fetch between presses can move the far side the overwrite is leased to: the presses were counted against
        /// the commits the tip named, and the last one would drop others.
        function test_a_band_count_does_not_follow_a_far_side_that_moved() {
            band.forceActiveFocus()
            keyClickSpace(1)
            tryVerify(() => band.holdProgress > 0)
            root.here.lease = "bbbb"
            compare(band.holdProgress, 0, "dropped at once, not by the idle reset")
            keyClickSpace(root.presses - 1)
            compare(root.here.sent, 0, "the far side under the presses moved, so nothing is sent")
        }

        /// Keys counted on one control are its own gesture: move the focus and they go.
        function test_a_band_count_dies_when_the_focus_leaves() {
            band.forceActiveFocus()
            keyClickSpace(root.presses - 1)
            tryVerify(() => band.holdProgress > 0)
            elsewhere.forceActiveFocus()
            compare(band.holdProgress, 0, "dropped at once, not by the idle reset")
            band.forceActiveFocus()
            keyClickSpace(1)
            compare(root.here.sent, 0, "the last press alone sends nothing: " + root.here.sentBranch)
        }

        /// `stale` is a latch: compared with what is true now, a target that went and came back would revive the
        /// count.
        function test_a_target_that_comes_back_does_not_revive_the_count() {
            band.forceActiveFocus()
            keyClickSpace(root.presses - 1)
            tryVerify(() => band.holdProgress > 0)
            band.curPage = root.there
            band.curPage = root.here
            compare(band.holdProgress, 0, "dropped at once, not by the idle reset")
            keyClickSpace(1)
            compare(root.here.sent, 0, "nothing was sent: " + root.here.sentBranch)
            compare(root.there.sent, 0)
        }

        /// The control: the band tests above would also pass on a button that sends nothing.
        function test_a_band_count_nothing_moved_under_sends_its_own_tab_once() {
            band.forceActiveFocus()
            keyClickSpace(root.presses)
            tryVerify(() => root.here.sent === 1)
            keyClickSpace(1)
            compare(root.here.sent, 1, "once: the last press locks it")
            compare(root.here.sentBranch, "main", "and it is the branch the presses were made on")
            compare(root.there.sent, 0)
        }

        /// Presses are counted as they land, and kept between them: rapid ones are not folded into one
        /// (`HoldDriver`).
        function test_presses_count_at_once_and_hold_between() {
            click()
            verify(drive.gesturing, "a press counted holds the latch with the hand up")
            compare(drive.count, 1)
            click()
            compare(drive.count, 2, "the next press, however soon, is the next one")
            drive.leave()
            compare(drive.count, 0, "the hand leaving the control takes the count back to zero")
            tryVerify(() => !drive.gesturing, undefined, "and the fill slides back out")
        }

        function test_a_plain_press_stays_plain() {
            drive.holdPresses = 0
            compare(drive.armedPresses, 0)
            drive.begin()
            drive.holdPresses = root.presses
            compare(drive.armedPresses, 0, "the press is still the plain one it was made as")
            verify(drive.stale)
        }

        /// The hand was pressing for one command and would be answered with another, so the gesture ends silently.
        function test_presses_whose_answer_went_raise_nothing() {
            click()
            drive.holdPresses = 0
            for (let i = 1; i < root.presses; i++)
                click()
            compare(finishes.count, 0, "the presses after it press a plain control")
        }

        /// The control: the test above would also pass on a driver that never fires.
        function test_the_last_press_fires_once_and_locks() {
            for (let i = 0; i < root.presses; i++)
                click()
            compare(finishes.count, 1, "the last press fires at once")
            verify(drive.done)
            click()
            compare(finishes.count, 1, "and a press after it is not counted")
            tryVerify(() => landings.count === 1, undefined, "the floor passes")
            tryVerify(() => !drive.gesturing, undefined, "and with no work out the control settles")
        }

        /// Work still out past the floor keeps the full fill, its ring turning, until it is in.
        function test_work_still_out_holds_the_full_fill() {
            drive.waiting = true
            for (let i = 0; i < root.presses; i++)
                click()
            tryVerify(() => drive.loading, undefined, "past the floor the ring turns")
            verify(drive.dimmed, "over the fill's step down")
            drive.blank()
            verify(drive.done, "a control going deaf under its own work keeps it")
            drive.waiting = false
            verify(!drive.gesturing, "the work in, it settles at once")
        }

        /// Automation presses with no hand: no floor is waited out.
        function test_running_out_answers_at_once() {
            drive.runOut()
            compare(finishes.count, 1)
            compare(landings.count, 1)
            verify(!drive.done, "and it is settled before the call returns")
        }

        /// A release that read the count again would find zero and let the gesture fall through to the plain command.
        function test_a_button_pressed_when_the_answer_goes_reports_no_click() {
            mousePress(button, 10, 10)
            button.holdPresses = 0
            mouseRelease(button, 10, 10)
            compare(clicks.count, 0, "the press was a counted one, which reports no click")
            compare(holds.count, 0, "and its gesture is not fired either, its answer having gone")
        }

        /// The other way round: the plain press is dropped because the answer it was made under went — not, as a
        /// release reading the new count would, for finding a counted gesture.
        function test_a_button_whose_answer_goes_mid_press_runs_nothing() {
            button.holdPresses = 0
            mousePress(button, 10, 10)
            button.holdPresses = root.presses
            mouseRelease(button, 10, 10)
            compare(holds.count, 0)
            compare(clicks.count, 0,
                    "the premise went, so the plain press is dropped rather than answered with the presses' command")
        }

        /// The control the button tests above are measured against.
        function test_a_plain_button_nothing_moved_under_answers_its_click() {
            button.holdPresses = 0
            mousePress(button, 10, 10)
            mouseRelease(button, 10, 10)
            compare(clicks.count, 1)
            compare(holds.count, 0)
        }

        /// The releases still come; the latch keeps them from also running the plain command
        /// (`ActionButton.clickWanted`).
        function test_presses_run_to_the_end_are_answered_once() {
            for (let i = 0; i < root.presses; i++)
                mouseClick(button, 10, 10)
            compare(holds.count, 1, "the last press fired once")
            compare(clicks.count, 0, "and no release raised a click beside it")
        }

        /// The press's other hand, Space on the focused control (デザイン規約 §回数押し): a release judged by the new
        /// count would fall through to the control underneath as a plain press.
        function test_a_key_pressed_when_the_answer_goes_reports_nothing() {
            button.forceActiveFocus()
            keyPress(Qt.Key_Space)
            button.holdPresses = 0
            keyRelease(Qt.Key_Space)
            compare(holds.count, 0, "the presses' answer went, so it is not fired")
            compare(clicks.count, 0, "and the release is not let through as a click either")
        }

        /// The control: the test above would also pass against a key nothing hears.
        function test_keys_pressed_to_the_end_fire_the_button() {
            button.forceActiveFocus()
            keyClickSpace(root.presses)
            compare(holds.count, 1)
            compare(clicks.count, 0)
        }

        /// A button whose count goes while it holds the keyboard is out of the tab order once the focus leaves it
        /// (デザイン規約 §回数押し): Qt takes no item in focus out of the order, and a value it refused stands.
        function test_a_button_left_plain_under_the_focus_leaves_the_tab_order() {
            button.forceActiveFocus()
            verify(button.activeFocusOnTab, "counted, it is a stop")
            button.holdPresses = 0
            elsewhere.forceActiveFocus()
            verify(!button.activeFocusOnTab, "plain, it is none")
            button.forceActiveFocus()
            verify(!button.activeFocusOnTab, "nor with the focus a click gives it")
            button.holdPresses = root.presses
            button.holdPresses = 0
            elsewhere.forceActiveFocus()
            verify(!button.activeFocusOnTab, "nor after a count that came and went while it held the focus")
        }

        /// Presses dropped because their target moved under them are said, at the moment they go
        /// (デザイン規約 §回数押し「押している間に的が変わったら」): silent, the fill just goes and nobody knows why.
        function test_presses_dropped_under_the_hand_are_told() {
            drive.premise = "here"
            click()
            tryVerify(() => drive.progress > 0)
            const reached = drive.progress
            drive.premise = "there"
            verify(drive.spoiled, "the drop is told")
            compare(drive.spoilKept, reached, "with the fill the presses had made kept for the red to push back")
            verify(drive.spoilPainted)
            verify(drive.spoilRun.running, "and the control shaking")
            tryVerify(() => drive.spoiledMs < 0, undefined, "the shake and the red go by themselves")
            verify(!drive.spoilPainted)
            compare(drive.spoilShift, 0)
            verify(drive.spoiled, "while the line and the mark stay to be read")
        }

        /// What the person gave up on is not news: the hand left, and the fill was already sliding back.
        function test_presses_given_up_on_are_not_told() {
            drive.premise = "here"
            click()
            tryVerify(() => drive.progress > 0)
            drive.leave()
            verify(drive.gesturing, "the fill is still going back")
            drive.premise = "there"
            verify(!drive.spoiled, "so its target moving says nothing")
        }

        /// Keys counted elsewhere go with the focus — the person moved it.
        function test_presses_the_focus_took_away_are_not_told() {
            band.forceActiveFocus()
            keyClickSpace(1)
            tryVerify(() => band.holdProgress > 0)
            elsewhere.forceActiveFocus()
            verify(!band.holdDrive.spoiled)
        }

        /// The next press starts a count of its own at once, answered by its own fill where the red was; the line and
        /// the mark stay, so a hand that bounces does not take them before they are read.
        function test_a_press_after_a_drop_starts_over_under_its_telling() {
            drive.premise = "here"
            click()
            tryVerify(() => drive.progress > 0)
            drive.premise = "there"
            verify(drive.spoilPainted)
            click()
            compare(drive.count, 1, "counted as the first of a new count")
            verify(!drive.spoilPainted, "its own fill on the control, not the red")
            compare(drive.spoilShift, 0, "standing still under the hand")
            verify(drive.spoiled, "while the line and the mark stay")
        }

        /// Pressed through, the try the drop asked for is made: the line and the mark go with it.
        function test_presses_through_after_a_drop_end_its_telling() {
            drive.premise = "here"
            click()
            drive.premise = "there"
            for (let i = 0; i < root.presses - 1; i++)
                click()
            verify(drive.spoiled, "the presses short of the last keep it")
            click()
            compare(finishes.count, 1)
            verify(!drive.spoiled, "the last one ends it")
        }

        /// Presses dropped again after a drop are told again, from the fill they had made. For how long — the whole
        /// time from the second drop, the first's deadline passing with it still told — is timed on a clock the test
        /// steps (`presses::telling`): measured here, it would be the machine's load that is timed.
        function test_a_second_drop_is_told_over_from_its_own_moment() {
            drive.spoilTold.interval = 50
            drive.premise = "here"
            click()
            drive.premise = "there"
            click()
            tryVerify(() => drive.progress >= 1 / root.presses, undefined, "the new count's first step lands")
            const reached = drive.progress
            drive.premise = "here"
            verify(drive.spoiled)
            compare(drive.spoiledMs, 0, "its shake and red start over")
            compare(drive.spoilKept, reached, "from the fill the new presses made")
            tryVerify(() => !drive.spoiled, undefined, "and it goes")
        }

        /// A drop that leaves the control plain: the press after it runs at once, and is the try the drop asked for.
        function test_a_plain_press_after_a_drop_ends_its_telling() {
            click()
            drive.holdPresses = 0
            verify(drive.spoiled)
            click()
            verify(!drive.spoiled)
        }

        /// Pointed elsewhere with nothing pressed — another tab, a pooled row taken for another — the line and the mark
        /// were about where it pointed. The rest of the change that dropped the presses lands in the same turn and
        /// says nothing new.
        function test_a_control_pointed_elsewhere_ends_its_telling() {
            drive.premise = "here"
            click()
            drive.premise = "there"
            drive.holdPresses = root.presses - 1
            verify(drive.spoiled, "the rest of the change that dropped the presses keeps it")
            tryVerify(() => drive.spoilSettled)
            drive.premise = "elsewhere"
            verify(!drive.spoiled, "pointed elsewhere, it is no longer said")
        }

        /// Everything asked for a turn later so far has come (`TurnLater`).
        function aTurnGoes() {
            let gone = false
            Qt.callLater(() => { gone = true })
            tryVerify(() => gone)
        }

        function test_a_drop_onto_nothing_is_told_past_what_comes_in_data() {
            return [{ "tag": "hand gone", "held": false }, { "tag": "hand down", "held": true }]
        }
        /// What a control points at next can come in two reads, nothing known of it in between: the second is the rest
        /// of the change that dropped the presses, and where it points after that is elsewhere again.
        function test_a_drop_onto_nothing_is_told_past_what_comes_in(data) {
            drive.premise = "here"
            drive.begin()
            if (!data.held)
                drive.letUp()
            drive.premise = ""
            verify(drive.spoiled)
            aTurnGoes()
            drive.premise = "there"
            drive.holdPresses = root.presses - 1
            verify(drive.spoiled, "what it points at came in")
            drive.letUp()
            tryVerify(() => drive.spoilSettled)
            drive.premise = "elsewhere"
            verify(!drive.spoiled, "pointed elsewhere, it is no longer said")
        }

        /// HEAD moved outside under the presses: the branch comes with HEAD's own report, where its push goes with the
        /// status behind that (`WorktreeModel.headPush`), and the drop is told through both.
        function test_a_band_drop_is_told_past_the_status_behind_a_moved_head() {
            band.forceActiveFocus()
            keyClickSpace(1)
            tryVerify(() => band.holdProgress > 0)
            root.here.settled = false
            root.here.branch = "topic"
            root.here.target = ""
            root.here.lease = ""
            verify(band.alertShown)
            aTurnGoes()
            root.here.settled = true
            root.here.target = "origin/topic"
            root.here.lease = "cccc"
            verify(band.alertShown, "the status behind it says nothing new")
            tryVerify(() => band.holdDrive.spoilSettled)
            band.curPage = root.there
            verify(!band.alertShown)
        }

        /// A count that lapsed under a hand still down was given up on: its target moving says nothing.
        function test_a_count_lapsed_under_a_held_hand_is_not_told() {
            drive.premise = "here"
            drive.begin()
            tryVerify(() => drive.progress > 0)
            drive.cancel()
            verify(drive.pressed && drive.gesturing)
            drive.premise = "there"
            verify(!drive.spoiled)
            drive.letUp()
        }

        /// Disabled, the button says no line over its tip: it has no "try again" to offer.
        function test_a_disabled_button_says_no_line() {
            button.premise = "here"
            mouseClick(button, 10, 10)
            button.premise = "there"
            compare(button.tipLead, Words.pressesCancelled)
            button.enabled = false
            compare(button.tipLead, "")
        }

        /// The band switched to another tab after a drop: its push is another, and the drop is not said on it.
        function test_a_band_drop_is_not_said_on_another_tab() {
            band.forceActiveFocus()
            keyClickSpace(1)
            tryVerify(() => band.holdProgress > 0)
            root.here.branch = "main-rework"
            verify(band.alertShown)
            tryVerify(() => band.holdDrive.spoilSettled)
            band.curPage = root.there
            verify(!band.alertShown)
        }

        /// A hand still down on presses already dropped has lost nothing more when the target moves again.
        function test_a_hand_still_down_on_dropped_presses_is_not_told_again() {
            drive.premise = "here"
            drive.begin()
            drive.premise = "there"
            verify(drive.spoiled)
            tryVerify(() => drive.spoiledMs < 0, undefined, "the drop's shake and red are over")
            drive.premise = "elsewhere"
            compare(drive.spoiledMs, -1, "so it does not shake again")
            drive.letUp()
        }

        /// Pressed no more, the drop is said for as long as a tooltip stays up to be read (`tipReadMs`, cut short
        /// here).
        function test_a_drop_is_told_for_as_long_as_it_is_read() {
            drive.spoilTold.interval = 50
            drive.premise = "here"
            click()
            drive.premise = "there"
            verify(drive.spoiled)
            tryVerify(() => !drive.spoiled, undefined, "and then it goes")
        }

        /// The band says it where it is pressed: the `!` stands and its tip opens on the line saying why, over the
        /// sentence it says at rest — whose names keep their marks past that line.
        function test_a_band_drop_is_told_on_the_button() {
            band.forceActiveFocus()
            keyClickSpace(1)
            tryVerify(() => band.holdProgress > 0)
            const atRest = band.buttonTip.said
            const seats = band.buttonTip.marksNow
            verify(seats.length > 0, "the sentence at rest seats a name, whose seat the lead moves")
            root.here.branch = "main-rework"
            verify(band.alertShown, "the `!` stands")
            compare(band.buttonTip.said, Words.pressesCancelled + "\n" + atRest)
            compare(band.buttonTip.marksNow.map(mark => mark[0]),
                    seats.map(mark => mark[0] + Words.pressesCancelled.length + 1))
            keyClickSpace(1)
            verify(band.alertShown, "and stays through the next press")
            keyClickSpace(root.presses - 1)
            compare(root.here.sent, 1, "until the presses go through")
            verify(!band.alertShown)
            compare(band.buttonTip.said, atRest)
        }

        /// The drop's shake held still mid-swing (`HoldDriver.spoilShift` at its reach), and the red not yet over the
        /// fill the presses made: what the owner shows of it is read off that one moment.
        function holdTheShake(driver) {
            driver.spoilRun.stop()
            driver.spoiledMs = Metrics.holdStepMs / 8
            verify(driver.spoilShift !== 0 && driver.spoilPainted)
            return driver.spoilShift
        }

        /// A menu row pressed once from the keyboard, its menu up.
        function pressMenuRow() {
            menu.offer()
            tryVerify(() => menu.opened)
            menuRow.forceActiveFocus()
            keyClickSpace(1)
            tryVerify(() => menuRow.holdProgress > 0)
        }

        /// The ask bar's pill says a drop as the band does — shaken, the fill lifting what stands on it, its `!`, its
        /// tip opening on the line alone where the question has no tip of its own — and the question going up takes
        /// it with it: the next one is another.
        function test_an_ask_bar_drop_is_told_on_its_pill() {
            askBar.open = true
            tryVerify(() => askBar.settled && askBar.pill !== null && askBar.pill.activeFocus)
            askBar.pointedAt = true
            keyClickSpace(1)
            tryVerify(() => askBar.holdProgress > 0)
            askBar.hold = false
            verify(askBar.alertShown, "the `!` stands")
            compare(askBar.pill.pillTip.said, Words.pressesCancelled)
            verify(askBar.pill.pillTip.asked, "asked on the line alone")
            const shift = holdTheShake(askBar.holdDrive)
            compare(askBar.pill.transform[0].x, shift, "the pill shakes")
            verify(askBar.pill.overFill, "under the red, its words lift")
            askBar.open = false
            verify(!askBar.alertShown, "gone up with its question")
        }

        /// The pill's key as its mouse: a plain press whose answer became a count under it is dropped, and says so.
        function test_an_ask_bar_key_down_as_the_answer_turns_to_a_count_answers_nothing() {
            askBar.hold = false
            askBar.open = true
            tryVerify(() => askBar.settled && askBar.pill !== null && askBar.pill.activeFocus)
            keyPress(Qt.Key_Space)
            askBar.hold = true
            verify(askBar.alertShown, "the press is dropped, and told")
            keyRelease(Qt.Key_Space)
            verify(askBar.open, "and its release answers nothing")
            compare(askBar.holdDrive.count, 0, "nor is it one of the count's")
        }

        /// An exit row says it the same way; a plain press after it — the stop now costs nothing — is the try the drop
        /// asked for, and ends the telling.
        function test_an_exit_row_drop_is_told_on_the_row() {
            mouseClick(exitRow, 20, 10)
            tryVerify(() => exitRow.holdProgress > 0)
            exitRow.holdPresses = 0
            verify(exitRow.alertShown, "the `!` stands")
            compare(exitRow.rowTip.said, Words.pressesCancelled, "the line alone: the row says nothing at rest")
            const shift = holdTheShake(exitRow.holdDrive)
            compare(exitRow.transform[0].x, shift, "the row shakes")
            verify(exitRow.lifted, "under the red, its words lift")
            exitRow.holdDrive.stopSpoilRun()
            mouseClick(exitRow, 20, 10)
            compare(exitPicks.count, 1, "the plain press runs the row")
            verify(!exitRow.alertShown, "and ends the telling")
        }

        /// A row turned off warns of nothing (デザイン規約 §無効): the `!` and the line wait until it can be pressed.
        function test_an_exit_row_turned_off_shows_no_drop() {
            mouseClick(exitRow, 20, 10)
            tryVerify(() => exitRow.holdProgress > 0)
            exitRow.holdPresses = 0
            exitRow.enabled = false
            verify(!exitRow.alertShown)
            compare(exitRow.rowTip.lead, "")
            exitRow.enabled = true
            verify(exitRow.alertShown, "said again once it can be pressed, within its time")
        }

        /// The exit card's row with `code` on it.
        function cardRow(code) {
            const pending = [exitCard]
            while (pending.length > 0) {
                const item = pending.pop()
                if (item.code === code)
                    return item
                pending.push(...item.children)
            }
            fail("no " + code + " row on the card")
        }

        /// An operation carried on outside stops again on its next commit with the card as it was — a cherry-pick
        /// counts no step —, so the count cannot tell the two stops apart: without the stop for a premise
        /// (`WorktreeModel.opStop`), the last press would take the one nobody pressed for, and core hold to it
        /// (`integrate::StopSeen`).
        function test_an_exit_cards_count_does_not_follow_the_stop_that_replaced_it_data() {
            return [{ tag: "--skip" }, { tag: "--abort" }]
        }
        function test_an_exit_cards_count_does_not_follow_the_stop_that_replaced_it(data) {
            const row = cardRow(data.tag)
            mouseClick(row, 20, 10)
            tryVerify(() => row.holdProgress > 0)
            stopTree.opStop = "next"
            compare(row.holdProgress, 0, "dropped at once, not by the idle reset")
            verify(row.alertShown, "and told on the row")
            for (let i = 1; i < root.presses; i++)
                mouseClick(row, 20, 10)
            compare(stopTab.sent, [], "the stop under the presses went, so nothing is sent")
            mouseClick(row, 20, 10)
            compare(stopTab.sent, [data.tag.substring(2)], "until the presses go through on the new one")
        }

        /// A menu row says it too — shaken, lifted, its tip on the line alone, with none of the marks the row's whole
        /// line seats — and the menu closing takes it: the menu raised next stands on what is there then.
        function test_a_menu_row_drop_is_told_on_the_row() {
            menuRow.nameMark = "branch"
            menuRow.codeName = "topic"
            verify(menuRow.tipMarks.length > 0, "the row's whole line seats its name's mark")
            pressMenuRow()
            menuRow.premise = "there"
            verify(menuRow.alertShown, "the `!` stands")
            compare(menuRow.tip.said, Words.pressesCancelled, "the line alone: the row says nothing at rest")
            compare(menuRow.tip.marksNow, [], "and seats no mark past it")
            const shift = holdTheShake(menuRow.holdDrive)
            compare(menuRow.transform[0].x, shift, "the row shakes")
            verify(menuRow.overFill, "under the red, its words lift")
            menu.dismiss()
            verify(!menuRow.alertShown, "gone with the menu")
        }

        /// A menu row the drop left with no count (`BranchPushRow` no longer overwriting) keeps its press count built
        /// while the drop is told, and lets it go after.
        function test_a_menu_row_left_with_no_count_keeps_telling() {
            pressMenuRow()
            menuRow.holdDrive.spoilTold.interval = 50
            menuRow.holdPresses = 0
            verify(menuRow.holdDrive !== null && menuRow.alertShown, "still told on a row with no count")
            tryVerify(() => menuRow.holdDrive === null, undefined, "and the count goes once it is no longer told")
        }

        /// …and closed while it is told, lets the count go with the telling — last, with nothing run on a count already
        /// gone.
        function test_a_menu_row_left_with_no_count_lets_go_as_its_menu_closes() {
            failOnWarning(/Error|not a function|invalid context/)
            pressMenuRow()
            menuRow.holdPresses = 0
            verify(menuRow.holdDrive !== null && menuRow.alertShown)
            menu.dismiss()
            verify(!menuRow.alertShown)
            tryVerify(() => menuRow.holdDrive === null)
        }

        /// The band's doors raise `clicked()` with no press so a run presses what a hand does (`TopBar.stashNow` /
        /// `fetchNow`); a latch that only reads a press would answer none of them.
        function test_a_click_raised_with_no_press_behind_it_still_answers() {
            button.holdPresses = 0
            button.clicked()
            compare(clicks.count, 1)
            // …and a counted button still reports no click, however the click was raised.
            button.holdPresses = root.presses
            button.clicked()
            compare(clicks.count, 1)
            compare(holds.count, 0)
        }
    }
}
