import QtQuick
import QtTest
import platitude.ui

// The toolbar's fetch and push rings (`BandFetchButton` / `BandPushButton`) turn on the tab's word that a fetch or a
// push is still on its way to the screen (`RepoTab.fetching` / `pushing`) and on nothing else of the tab's: git's
// answer, where `busyCount` goes back to 0, leaves them turning. The push's turns only for a push it waits for
// (`RepoTab.pushTurnsFor`). When the tab lets that word go, and which pushes the push waits for, are its own
// (`repo_tab::tests::drain_boundaries`). Driven by their own inputs, the page's shape stood in for.
Item {
    id: root
    width: 400
    height: 200

    readonly property QtObject tab: QtObject {
        id: tab
        property int busyCount: 0
        property bool fetching: false
        property bool pushing: false
        /// The destination whose push waits for the push-kind write out (`RepoTab.pushTurnsFor`).
        property string turnsFor: "origin/main"
        function pushTurnsFor(target) {
            return target === tab.turnsFor
        }
        property int fetchFailures: 0
        property bool autoFetchSuspended: false
        // No remote, so the fetch button is off: its tip reads the application's settings, which no test has.
        property int remoteCount: 0
    }
    readonly property QtObject page: QtObject {
        id: page
        property int tab_id: 1
        property var pageTab: tab
        property QtObject pageWorktree: QtObject {
            property string branch: "main"
            property int readingRevision: 0
            property var headPush: ({ "settled": true })
        }
        property var pushFacts: ({ "state": "ready", "overwrites": false, "target": "origin/main", "ahead": 1,
                                   "behind": 0 })
        property bool pushFailed: false
        property string pushFailReason: ""
        property bool planShown: false
        property bool canPush: true
        property bool canForcePush: false
    }

    BandFetchButton {
        id: fetch
        curPage: page
    }
    BandPushButton {
        id: push
        y: 80
        curPage: page
    }

    TestCase {
        name: "BandRings"
        when: windowShown

        function init() {
            tab.busyCount = 0
            tab.fetching = false
            tab.pushing = false
            tab.turnsFor = "origin/main"
        }

        function test_the_fetch_ring_turns_until_what_the_fetch_left_is_on_screen() {
            verify(!fetch.ringing)
            tab.busyCount = 1
            verify(!fetch.ringing, "a command running that is no fetch")
            tab.fetching = true
            verify(fetch.ringing, "a fetch out, whoever asked for it")
            tab.busyCount = 0
            verify(fetch.ringing, "git answered, and what the fetch left is still being read")
            verify(!push.ringing, "the fetch's ring alone")
            tab.fetching = false
            verify(!fetch.ringing, "the screen has it")
        }

        function test_the_push_ring_turns_until_what_the_push_left_is_on_screen() {
            verify(!push.ringing)
            tab.busyCount = 1
            verify(!push.ringing, "a command running that is no push")
            tab.pushing = true
            verify(push.ringing)
            tab.busyCount = 0
            verify(push.ringing, "git answered, and what the push left is still being read")
            verify(!fetch.ringing, "the push's ring alone")
            tab.pushing = false
            verify(!push.ringing, "the screen has it")
        }

        /// A push-kind write the push does not wait for — a delete of another remote branch, a tag's push — turns no
        /// ring, and the push takes a press (user decision: the push stays pressable).
        function test_a_push_out_the_push_does_not_wait_for_turns_no_ring() {
            tab.turnsFor = "origin/feature"
            tab.pushing = true
            verify(!push.ringing, "a push --delete of origin/feature out")
            verify(push.live, "the push to origin/main takes a press")
            tab.turnsFor = "origin/main"
            verify(push.ringing, "one the push waits for")
            verify(!push.live)
        }

        /// A press met by a turning ring goes nowhere (`ActionButton.live`), the answer in or not.
        function test_a_turning_ring_takes_no_press() {
            tab.pushing = true
            verify(!push.live)
            tab.pushing = false
            verify(push.live)
        }
    }
}
