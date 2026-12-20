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

        /// How wide the graph's box stands over a list of `place`, nothing typed.
        function boxOver(place) {
            card.placeWidth = place
            const box = Painted.itemUnder(card, child => child.placeholderText === "Find commits")
            verify(waitForItemPolished(box.parent), "the card's row is laid out")
            return box.width
        }

        /// Makes the strip `width` wide, its row laid out, and answers with its `✕`.
        function closeOn(width) {
            strip.width = width
            const close = Painted.itemUnder(strip, child => child instanceof CloseToolButton)
            verify(waitForItemPolished(close.parent), "the strip's row is laid out")
            return close
        }

        function test_the_graph_s_box_gives_way_once_its_list_is_under_four_of_it() {
            const rest = boxOver(root.width)
            compare(boxOver(4 * Metrics.findBoxW), rest)
            compare(rest - boxOver(3 * Metrics.findBoxW), Metrics.findBoxW / 4)
            compare(rest - boxOver(2 * Metrics.findBoxW), Metrics.findBoxW / 2)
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
