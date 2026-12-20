import QtQuick
import QtTest
import platitude.ui
import platitude.ui.words

// A greyed button says why under the hand where nothing else on screen does (デザイン規約 §無効): the plan's run
// (`RebasePlanRunBar.refusedWhy`) and the toolbar's push while another write holds its doors
// (`BandPushButton.doorShut`). Both say it as the button's own `tip` (`HoverToolButton`), so the hand's stand-in
// (`pointedAt`) raises it as a hand does — the one road a headless run has to it. The page's shape is stood in for.
Item {
    id: root
    width: 400
    height: 200

    /// The plan as the run bar reads it (`RebasePlanModel`): one that asks for something, by default.
    readonly property QtObject plan: QtObject {
        id: plan
        property bool dirty: true
        property int dropCount: 0
        property int stepCount: 2
        property bool root: false
        property bool makesCommits: true
        property bool locked: false
        function acceptRun() {
            return 0
        }
        function giveAccepted(ticket) {}
        function runPlan() {}
    }
    RebasePlanRunBar {
        id: runBar
        width: 300
        plan: plan
        branch: "main"
        pushedCount: 0
        tipHeldElsewhere: false
        busy: false
        identityMissing: false
        committerMissing: false
    }

    readonly property QtObject tab: QtObject {
        id: tab
        property bool pushing: false
        function pushTurnsFor(target) {
            return false
        }
    }
    /// A branch with a commit to send, the page's shape as the band reads it.
    readonly property QtObject page: QtObject {
        id: page
        property int tab_id: 1
        property var pageTab: tab
        property QtObject pageWorktree: QtObject {
            property string branch: "main"
            property int readingRevision: 0
            property var headPush: ({ "settled": true })
        }
        property var pushFacts: ({ "state": "ready", "overwrites": false, "sendsPlain": true, "target": "origin/main",
                                   "ahead": 1, "behind": 0, "lease": "" })
        property bool pushFailed: false
        property string pushFailReason: ""
        property bool planShown: false
        property bool canPush: true
        property bool canForcePush: false
    }
    BandPushButton {
        id: push
        y: 80
        curPage: page
    }

    TestCase {
        name: "RefusalTips"
        when: windowShown

        /// The run bar's one button: the part that holds the tip.
        function runButton() {
            for (let i = 0; i < runBar.children.length; i++) {
                if (runBar.children[i].buttonTip !== undefined)
                    return runBar.children[i]
            }
            return null
        }

        function init() {
            plan.dirty = true
            plan.dropCount = 0
            plan.stepCount = 2
            plan.root = false
            plan.makesCommits = true
            plan.locked = false
            runBar.busy = false
            runBar.identityMissing = false
            runBar.committerMissing = false
            page.canPush = true
            page.planShown = false
        }

        function cleanup() {
            runButton().pointedAt = false
            push.pointedAt = false
        }

        /// Each refusal greys the run and is its tip, the wait first; the hand on it asks for that tip.
        function test_the_greyed_run_says_why_under_the_hand() {
            const button = runButton()
            verify(button.enabled)
            compare(button.tip, "", "a run that goes says nothing")
            const refusals = [
                [() => { runBar.busy = true }, Words.otherCommandRunning],
                [() => { plan.dirty = false }, "The plan is unchanged"],
                [() => { plan.root = true; plan.dropCount = 2 }, "Cannot drop all commits on the branch"],
                [() => { runBar.identityMissing = true; runBar.committerMissing = true }, Words.noIdentity]
            ]
            for (const [refuse, why] of refusals) {
                init()
                refuse()
                verify(!button.enabled, why)
                compare(button.tip, why)
                button.pointedAt = true
                verify(button.buttonTip.asked, "the hand on it asks: " + why)
                button.pointedAt = false
            }
        }

        /// A run replays what it keeps the authors of: with a committer and no author it goes — but not from the
        /// first commit, whose `--root` lays a root commit of the identity's own first (`identity::Needs`).
        function test_a_run_with_a_committer_alone_goes_unless_from_the_root() {
            const button = runButton()
            runBar.identityMissing = true
            verify(button.enabled, "the committer is all a replay records")
            plan.root = true
            verify(!button.enabled)
            compare(button.tip, Words.noIdentity)
        }

        /// A hand on the greyed button raises it as the stand-in does: a greyed `HoverToolButton` still takes hover.
        function test_a_hand_on_the_greyed_run_raises_its_tip() {
            const button = runButton()
            runBar.busy = true
            verify(!button.enabled)
            mouseMove(button, button.width / 2, button.height / 2)
            tryVerify(() => button.hovered, undefined, "greyed, it takes the hover")
            verify(button.buttonTip.asked)
            mouseMove(root, root.width - 1, root.height - 1)
            tryVerify(() => !button.buttonTip.asked)
        }

        /// Behind an answer already taken, the run is down with nothing to say: the plan is locked, and that shows.
        function test_a_locked_run_keeps_quiet() {
            const button = runButton()
            plan.locked = true
            verify(!button.enabled)
            compare(button.tip, "")
            button.pointedAt = true
            verify(!button.buttonTip.asked)
        }

        /// A push held by another write says the wait in place of what it would send, with no remote's mark.
        function test_a_push_another_write_holds_says_it_waits() {
            verify(push.enabled)
            verify(push.tip !== Words.otherCommandRunning)
            page.canPush = false
            verify(push.doorShut)
            verify(!push.enabled)
            compare(push.tip, Words.otherCommandRunning)
            compare(push.tipMarks, [])
            push.pointedAt = true
            verify(push.buttonTip.asked)
            page.planShown = true
            verify(!push.doorShut, "a plan's freeze says its own line")
        }
    }
}
