import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import "chips.js" as Chips

// The name a chip draws under itself in the card it unfolds into (`RefChip.mate`), and where a press on it goes
// (`RefChip.mateGoes`): to the place it names, never to the row the chip stands in, whose own
// handler answers at the press (`RefListPopup`) — Qt's delivery order, so measured with a real pointer.
// Also the gesture's two ways of being told about a click made elsewhere (`ReclickGesture.land` / `hush`).
// Twice the parts' reach each way: at a scale a grabbed picture holds the window's top-left share alone
// (rules-refs/app-ui.md「`grabImage(item)` は窓の絵を item の `x` / `y` で切るだけ」).
Item {
    id: root
    width: 920
    height: 680

    property var followed: []
    /// How often the band the chip stands in heard a press of its own.
    property int rowPresses: 0

    /// A record the card draws, and the line under it: the branch reading this remote-tracking ref.
    readonly property var record: Chips.chip("remote", "origin/main", { "here": false })
    function mateGoing(to) {
        return { "mark": "branch", "markTint": Theme.accent, "text": "main", "tone": Theme.textSecondary,
                 "note": "", "to": to }
    }

    // A row of the card, as far as a press goes: the band answers at the press, the way the card's rows do.
    Rectangle {
        id: band
        width: 300
        height: 60
        TapHandler {
            onPressedChanged: if (pressed) root.rowPresses++
        }
        RefChip {
            id: chip
            x: 4
            y: 4
            wrapped: true
            maxWidth: 280
            records: [root.record]
            mate: root.mateGoing({ "key": "branch:main", "oid": "abc" })
            onMateFollowed: to => root.followed = root.followed.concat([to.key])
        }
    }

    /// How often the band the measured chip stands in heard a press of its own.
    property int countsRowPresses: 0
    // A row of the card holding a branch and its upstream, the measure between them on the local branch's line: on
    // the card's ground, which the band's wash lightens (`AppCardFace`).
    Rectangle {
        id: countsBand
        y: 80
        width: 460
        height: 250
        color: Theme.bgElevated
        TapHandler {
            onPressedChanged: if (pressed) root.countsRowPresses++
        }
        RefChip {
            id: countsChip
            x: 4
            y: 4
            wrapped: true
            maxWidth: 440
            onMateFollowed: to => root.followed = root.followed.concat([to.key])
        }
    }

    readonly property ReclickGesture gesture: ReclickGesture {
        id: gesture
    }

    /// The first item under `item` the test holds true of, or null.
    function find(item, holds) {
        for (const child of item.children) {
            if (holds(child))
                return child
            const found = root.find(child, holds)
            if (found !== null)
                return found
        }
        return null
    }
    /// The items under `item` that turn the pointer to the hand — the one area a chip builds for its line.
    function handsUnder(item) {
        let found = item.cursorShape === Qt.PointingHandCursor ? [item] : []
        const kids = item.children
        if (kids !== undefined)
            for (let i = 0; i < kids.length; i++)
                found = found.concat(root.handsUnder(kids[i]))
        return found
    }

    TestCase {
        name: "MateFollow"
        when: windowShown

        function init() {
            root.followed = []
            root.rowPresses = 0
            chip.mate = root.mateGoing({ "key": "branch:main", "oid": "abc" })
        }

        function handOf() {
            const hands = root.handsUnder(chip)
            compare(hands.length, 1, "one hand, over the name under the chip's own")
            return hands[0]
        }

        function test_a_press_on_the_line_goes_there_and_not_to_the_row() {
            const hand = handOf()
            tryVerify(() => hand.width > 0, undefined, "the hand is laid out")
            compare(hand.width, chip.width - 2 * Theme.borderWidth, "across the frame, measure included")
            mouseClick(hand, hand.width / 2, hand.height / 2)
            mouseClick(hand, hand.width - 2, hand.height / 2)
            compare(root.followed, ["branch:main", "branch:main"], "the middle and the far end both go there")
            compare(root.rowPresses, 0, "the row's own handler was never pressed")
        }

        /// The measure is the line it stands on (`RefChip.mateBlock`): under a remote's name, the local branch's line
        /// with its measure goes to the branch from either leg, lit as that line; on the branch's own name the
        /// measure is that name's, and a press on it is the row's — the legs side by side, stacked beside words that
        /// run on, and stacked beside words that keep one line (the second leg on a line of its own). Pointed at and
        /// pressed with a real pointer, as a reader does: a press made by calling the chip goes nowhere near the
        /// areas that decide it.
        function test_a_press_on_the_measure_goes_where_its_line_goes_data() {
            return [
                { tag: "under a remote's name", record: Chips.chip("remote", "origin/feature/login-page"),
                  mark: "branch", text: "feature/login-page", goes: true },
                { tag: "on the branch's own name", record: Chips.chip("branch", "feature/login-page"),
                  mark: "remote", text: "origin/feature/login-page", goes: false },
            ]
        }
        function test_a_press_on_the_measure_goes_where_its_line_goes(data) {
            countsChip.records = [data.record]
            countsChip.mate = { "mark": data.mark, "markTint": Theme.textSecondary, "text": data.text,
                                "tone": Theme.textSecondary, "note": "", "to": { "key": "there", "oid": "abc" },
                                "counts": { "ahead": 123, "behind": 42, "level": false } }
            const legsOf = () => {
                const all = []
                const walk = item => {
                    for (const child of item.children) {
                        if (child.turn !== undefined && child.count !== undefined && child.visible)
                            all.push(child)
                        walk(child)
                    }
                }
                walk(countsChip)
                return all
            }
            // Side by side, then stacked beside words that keep one line, then beside words that run on.
            const shapes = [{ what: "side by side", stacked: false, oneLine: true },
                            { what: "stacked beside one line", stacked: true, oneLine: true },
                            { what: "stacked beside lines run on", stacked: true, oneLine: false }]
            // The words the measure rides: the name on the branch's own chip, the local name under a remote's.
            const ridden = () => root.find(countsChip, item => item.visible && item.wrapMode !== undefined
                                                               && item.text === (countsChip.trackOnName
                                                                                 ? countsChip.recName
                                                                                 : countsChip.mate.text))
            const shapeNow = () => ({ stacked: countsChip.trackStacked, oneLine: ridden().lineCount === 1 })
            for (const shape of shapes) {
                let width = 440
                countsChip.maxWidth = width
                while (width > 60 && (shapeNow().stacked !== shape.stacked || shapeNow().oneLine !== shape.oneLine)) {
                    width -= 1
                    countsChip.maxWidth = width
                }
                verify(width > 60, shape.what + ": a width that stands it")
                // The measure lays its legs out a polish after the chip asks it to stack or not.
                const track = root.find(countsChip, item => item.ahead !== undefined && item.stacked !== undefined)
                verify(waitForItemPolished(countsChip) && waitForItemPolished(track), shape.what + ": laid out")
                const legs = legsOf()
                compare(legs.length, 2, shape.what + ": both legs")
                for (const [i, leg] of legs.entries()) {
                    const what = data.tag + ", " + shape.what + " at " + width + ", leg " + i
                    root.followed = []
                    root.countsRowPresses = 0
                    mouseMove(leg, leg.width / 2, leg.height / 2)
                    mouseClick(leg, leg.width / 2, leg.height / 2)
                    compare(root.followed, data.goes ? ["there"] : [], what + ": goes where its line goes")
                    compare(root.countsRowPresses, data.goes ? 0 : 1, what + ": the row's press where it is the row's")
                    // The hand still on the leg, as the press left it: lit as the line it goes with, the band's colour
                    // beside the leg as beside the first, which stands on the line's words.
                    compare(countsChip.mateLit, data.goes, what + ": lit as its line")
                    if (data.goes) {
                        const picture = grabImage(root)
                        // The picture's pixels per the item's (`QT_SCALE_FACTOR`).
                        const s = root.Window.window.devicePixelRatio
                        const beside = item => {
                            const at = item.mapToItem(root, -2, item.height / 2)
                            return picture.pixel(Math.floor(at.x * s), Math.floor(at.y * s))
                        }
                        verify(Qt.colorEqual(beside(leg), beside(legs[0])),
                               what + ": the band under it, " + beside(leg) + " against " + beside(legs[0]))
                    }
                    // Away by two moves: a move to where the last one ended is not sent at all.
                    mouseMove(root, root.width - 2, 2)
                    mouseMove(root, root.width - 3, 3)
                    tryVerify(() => !countsChip.mateLit, undefined, what + ": the hand gone")
                }
            }
        }

        function test_a_press_on_the_chip_itself_is_the_rows() {
            mouseClick(chip, 4, 4)
            compare(root.followed, [])
            compare(root.rowPresses, 1)
        }

        function test_the_hand_on_the_name_is_answered() {
            const hand = handOf()
            tryVerify(() => hand.width > 0)
            mouseMove(hand, hand.width - 2, hand.height / 2)
            tryVerify(() => chip.mateLit, undefined, "the band is laid under the line, far end included")
            mouseMove(root, root.width - 2, root.height - 2)
            tryVerify(() => !chip.mateLit)
        }

        /// The chip stands on every row of the graph, and an area built and hidden on each of them is heap.
        function test_a_name_going_nowhere_builds_no_hand() {
            chip.mate = root.mateGoing(null)
            compare(root.handsUnder(chip).length, 0)
            verify(!chip.mateGoes)
        }

        function test_a_landing_is_the_last_click_and_arms_nothing() {
            gesture.land("branch:main")
            compare(gesture.activeKey, "branch:main")
            verify(!gesture.armed, "nothing is waiting to become a name box")
            verify(gesture.click("branch:main", { "id": "main" }), "the next press on that row is a press")
            verify(gesture.armedFor("branch:main"), "and the second one on it, which arms the box")
            gesture.forget()
        }

        /// After a hush every press is the rest of a gesture made elsewhere, for one double-click window.
        function test_a_hush_swallows_the_rest_of_the_gesture_and_then_lets_go() {
            gesture.hush()
            verify(gesture.hushed)
            verify(!gesture.click("remote:origin/main", null), "a press in the window is not a press here")
            tryVerify(() => !gesture.hushed, undefined, "the window runs out")
            verify(gesture.click("remote:origin/main", null), "and the next press is one again")
            gesture.forget()
        }
    }
}
