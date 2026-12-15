import QtQuick
import QtTest
import platitude.ui

// A reading's `+x -y` (`LineTally`): one field a reader takes away whole — the two counts as they read, a space apart —
// and the counts stand where they stood as the pointer comes and goes, their colours turning and nothing else.
Item {
    id: root
    width: 400
    height: 80

    LineTally {
        id: tally
        plus: "+12"
        minus: "-3"
    }
    LineTally {
        id: none
        y: 40
        plus: ""
        minus: ""
    }

    TestCase {
        name: "LineTally"
        when: windowShown

        function cleanup() {
            tally.deselect()
            tally.awake = true
        }

        function test_a_selection_takes_both_counts_as_they_read() {
            tally.selectAll()
            compare(tally.selected, "+12 -3")
        }

        function test_asleep_the_counts_stand_where_they_stood_awake() {
            const base = tally.baselineOffset
            const tall = tally.height
            const wide = tally.implicitWidth
            tally.awake = false
            compare(tally.baselineOffset, base, "the baseline")
            compare(tally.height, tall, "the box's height")
            compare(tally.implicitWidth, wide, "the width")
        }

        function test_no_change_says_nothing() {
            verify(!none.shown)
            compare(none.text, "")
            none.selectAll()
            compare(none.selected, "")
        }
    }
}
