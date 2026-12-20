import QtQuick
import QtTest
import platitude.ui
import "painted.js" as Painted

// The boxes a search is typed into (`FindBar`, `DiffFindBar`) against the width of the place they stand in (デザイン規約
// §レイアウト初期値): `Metrics.findBoxW` where four of them fit, and under that the place's `Metrics.findBoxShare`. The
// window opens wide enough for the first, so the second stands only once a hand has made the place narrow.
Item {
    id: root
    width: 1200
    height: 200

    FindBar {
        id: card
        open: true
        placeWidth: root.width
    }
    DiffFindBar {
        id: strip
        y: 100
        open: true
        loaded: 100
    }

    TestCase {
        name: "FindBox"
        when: windowShown

        function init() {
            card.placeWidth = root.width
            card.maxWidth = 0
            card.query = ""
        }

        /// The graph's box, its card laid out.
        function boxOnCard() {
            const box = Painted.itemUnder(card, child => child.placeholderText === "Find commits")
            verify(waitForItemPolished(box.parent), "the card's row is laid out")
            return box
        }

        /// Makes the strip `width` wide, its row laid out, and answers with its `✕`.
        function closeOn(width) {
            strip.width = width
            const close = Painted.itemUnder(strip, child => child instanceof CloseToolButton)
            verify(waitForItemPolished(close.parent), "the strip's row is laid out")
            return close
        }

        function test_the_graph_s_box_rests_at_its_width_until_its_list_is_under_four_of_it_data() {
            return [{ tag: "the window's", list: root.width, box: Metrics.findBoxW },
                    { tag: "four boxes", list: 4 * Metrics.findBoxW, box: Metrics.findBoxW },
                    { tag: "three", list: 3 * Metrics.findBoxW, box: 3 * Metrics.findBoxW * Metrics.findBoxShare },
                    { tag: "two", list: 2 * Metrics.findBoxW, box: 2 * Metrics.findBoxW * Metrics.findBoxShare }]
        }
        function test_the_graph_s_box_rests_at_its_width_until_its_list_is_under_four_of_it(data) {
            card.placeWidth = data.list
            compare(boxOnCard().width, data.box)
        }

        /// The card adds up to what its parts take: a box handed less scrolls the query's head off, and one handed more
        /// rests wider than its own width.
        function test_the_graph_s_box_grows_to_what_is_typed() {
            card.maxWidth = root.width
            card.query = "a query longer than the box has room for at rest"
            const box = boxOnCard()
            verify(box.wantedWidth > Metrics.findBoxW, "the query outgrows the box at rest: " + box.wantedWidth)
            compare(box.width, box.wantedWidth)
            compare(box.positionToRectangle(0).x, 0, "its head is on screen")
        }

        function test_the_strip_s_box_fills_up_to_four_of_its_floor() {
            const close = closeOn(root.width)
            const box = Painted.itemUnder(close.parent, child => child.radius === Theme.radiusSm)
            compare(box.width, 4 * Metrics.findBoxW)
            compare(strip.boxMinWidth, Metrics.findBoxW)
        }

        /// A floor that did not give way would push the `✕` out past the end of the narrowest of these.
        function test_a_narrow_strip_keeps_its_controls_inside_data() {
            return [{ tag: "four boxes", width: 4 * Metrics.findBoxW },
                    { tag: "three", width: 3 * Metrics.findBoxW },
                    { tag: "two", width: 2 * Metrics.findBoxW }]
        }
        function test_a_narrow_strip_keeps_its_controls_inside(data) {
            const close = closeOn(data.width)
            compare(close.mapToItem(strip, close.width, 0).x, strip.width - Theme.spaceXs)
        }
    }
}
