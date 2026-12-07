import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui

// Pins `AppMenu.leadSeat` (デザイン規約 §メニュー「行頭の席」) on a menu with a row of its own and two cards hanging
// off it, each titled with a heading mark: X holding `a` and `b`, Y holding `c`.
Item {
    id: root
    width: 400
    height: 300

    property bool topHeld: false
    property bool aHeld: false
    property bool aAsks: false
    property bool cHeld: false

    AppMenu {
        id: menu
        AppMenuItem {
            id: top
            words: "top"
            holdPresses: root.topHeld ? Metrics.holdPressesPlain : 0
        }
        AppMenu {
            id: cardX
            words: "X"
            titleKind: "branch"
            AppMenuItem {
                id: a
                words: "a"
                holdPresses: root.aHeld ? Metrics.holdPressesPlain : 0
                asks: root.aAsks
            }
            AppMenuItem {
                id: b
                words: "b"
            }
        }
        AppMenu {
            id: cardY
            words: "Y"
            titleKind: "remote"
            AppMenuItem {
                id: c
                words: "c"
                holdPresses: root.cHeld ? Metrics.holdPressesPlain : 0
            }
        }
    }

    TestCase {
        name: "MenuSeat"
        when: windowShown

        function init() {
            verify(menu.offer())
            tryVerify(() => menu.opened)
        }
        function cleanup() {
            menu.dismiss()
            tryVerify(() => !menu.visible)
            root.topHeld = false
            root.aHeld = false
            root.aAsks = false
            root.cHeld = false
        }

        function test_heading_marks_open_no_seat() {
            compare(menu.leadSeat, 0, "X's and Y's title rows wear marks, and hold no press")
            compare(cardX.leadSeat, 0)
            compare(cardY.leadSeat, 0)
        }

        function test_a_held_row_seats_its_own_card() {
            root.aHeld = true
            verify(cardX.leadSeat > 0, "a opens X's seat")
            verify(c.leftPadding < b.leftPadding, "b's words step in past it, c's stay at Y's edge")
            compare(cardY.leadSeat, 0, "Y keeps to its own rows")
            compare(menu.leadSeat, 0, "nor does the menu X hangs off take the seat")
        }

        function test_a_row_that_asks_seats_its_own_card() {
            root.aAsks = true
            verify(cardX.leadSeat > 0, "a's `!` opens X's seat")
            compare(cardY.leadSeat, 0)
            compare(menu.leadSeat, 0)
        }

        function test_a_held_row_in_the_other_card() {
            root.cHeld = true
            verify(cardY.leadSeat > 0, "c opens Y's seat")
            compare(cardX.leadSeat, 0, "a and b stay at X's edge")
            compare(menu.leadSeat, 0)
        }

        function test_the_menu_above_hands_down_no_seat() {
            root.topHeld = true
            verify(menu.leadSeat > 0, "the menu's own held row opens its seat")
            compare(cardX.leadSeat, 0, "X has no held row of its own")
            compare(cardY.leadSeat, 0, "nor has Y")
        }
    }
}
