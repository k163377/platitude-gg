import QtQuick
import QtTest
import platitude.ui

// A button written on two lines, as the panel's right end lays them out: the depth it asks of whoever holds it to one
// (`TopBar.actionDepth`), and where its word stands in the box the set shares. Under a UI face whose two lines are
// shallower than the word over the mark (macOS) the depth is the frame's, and no desk here has such a face — so the
// figure is held to the layout it stands for.
Item {
    id: root
    width: 600
    height: 200
    /// The overwrite's colours here, apart from every other the button draws.
    readonly property color ink: "red"
    readonly property color face: "black"

    // As `TopBar` dresses the panel's four: a cell the row lays out, measured for the set's longest wording.
    component PanelButton: ActionButton {
        stacked: true
        laidByBand: true
        kind: "search"
        words: "Search"
        widestText: "Search"
        frameColor: Theme.borderStrong
        width: naturalWidth
        foldedDepth: stackDepth
    }

    PanelButton {
        id: worded
        height: stackDepth
    }
    PanelButton {
        id: marked
        x: 200
        foldRequested: true
        height: Theme.opsBarHeight
    }
    // `push -f` at rest, as `BandPushButton` dresses it: the push mark and the press count's mark as a fraction.
    PanelButton {
        id: forced
        y: 100
        kind: "push"
        words: "push -f"
        widestText: "push -f"
        code: true
        widestCode: true
        holdPresses: Metrics.holdPressesWarned
        tone: root.ink
        // The fill's colour is the press mark's (デザイン規約 §回数押しの色); the frame stays grey, apart from the ink.
        holdTone: root.ink
        faceColor: root.face
        height: stackDepth
    }
    // Shorter commands in the box the set's longest wording sets (`TopBar.widestAction`): a command's, and words'.
    PanelButton {
        id: sharedPush
        x: 200
        y: 100
        kind: "push"
        words: "push"
        widestText: "push -f"
        code: true
        widestCode: true
        height: stackDepth
    }
    PanelButton {
        id: sharedFetch
        x: 300
        y: 100
        kind: "fetch"
        words: "fetch"
        widestText: "push -f"
        code: true
        widestCode: true
        height: stackDepth
    }
    PanelButton {
        id: pushInWords
        x: 400
        y: 100
        kind: "push"
        words: "push"
        widestText: "Resume all"
        code: true
        height: stackDepth
    }

    /// The first item under `item` the test holds true of, or null.
    function find(item, holds) {
        for (const child of item.children) {
            if (holds(child))
                return child
            const found = root.find(child, holds)
            if (found)
                return found
        }
        return null
    }

    TestCase {
        name: "ActionStack"
        when: windowShown

        /// The figure is the depth the layout takes with the word on it: a frame held to it holds both lines.
        function test_the_depth_asked_is_what_the_word_over_the_mark_takes() {
            verify(!worded.folded, "the cell holds its word")
            tryCompare(worded, "implicitHeight", worded.stackDepth)
        }

        /// The fold gives up the word, not the depth. What a folded cell draws is the mark alone, so the figure is not
        /// read off what is drawn now.
        function test_the_depth_asked_holds_once_the_word_is_given_up() {
            verify(marked.folded, "the row took the word")
            tryVerify(() => marked.implicitHeight < marked.stackDepth, undefined, "a folded cell draws less")
            compare(marked.stackDepth, worded.stackDepth)
        }

        /// In a frame that deep the presses' fraction keeps air over the frame's bottom line. One as deep as the seat
        /// put its mark on the line: the seat's foot is the frame's.
        function test_the_hold_ring_keeps_off_the_frame_line() {
            compare(forced.armedPresses, Metrics.holdPressesWarned, "the button wears the press mark")
            // The mark is the lower right of the fraction, and a canvas: on screen once its sectors stand there — at
            // rest every one at `dimFade` of the red, over the black face. The frame's grey stays under that.
            tryVerify(() => {
                const shot = grabImage(forced)
                for (let y = Math.floor(forced.height * 3 / 4); y < forced.height - Theme.borderWidth; ++y) {
                    for (let x = Math.ceil(forced.width / 2) + Theme.spaceXs / 2; x < forced.width; ++x) {
                        if (shot.pixel(x, y).r > Metrics.dimFade * 0.8)
                            return true
                    }
                }
                return false
            }, undefined, "the ring is on screen")
            const shot = grabImage(forced)
            const line = forced.height - Theme.borderWidth - 1
            for (let x = Theme.radiusSm + Theme.borderWidth; x < forced.width - Theme.radiusSm - Theme.borderWidth; ++x)
                verify(Qt.colorEqual(shot.pixel(x, line), root.face), "ink over the frame's line at x=" + x)
        }

        /// A shorter command in the shared box stands in the middle of its frame: its ground on a whole pixel, the
        /// leading side taking the whole pixels of its half and the trailing side the rest — an odd pixel, and the
        /// fraction of a frame as wide as a fractional wording — where the `!` stands. Placed in the room the split
        /// leaves (`ActionButton.headAir`), which takes the ground's hang off one end only, it stood a pixel left.
        function test_a_shorter_command_stands_in_the_middle_of_the_shared_box() {
            for (const button of [sharedPush, sharedFetch, pushInWords]) {
                const said = button.words + " in the box of " + button.widestText
                tryVerify(() => button.slack > 0, undefined, said + ": room to spare")
                const ground = root.find(button, item => item.reach !== undefined && item.footAir !== undefined
                                                         && item.visible)
                verify(ground !== null, said + ": the command's ground is drawn")
                const left = ground.mapToItem(button, 0, 0).x
                const right = button.width - (left + ground.width)
                compare(left % 1, 0, said + ": the ground starts on a whole pixel")
                verify(right - left >= 0 && right - left < 2,
                       said + ": the frame's air either side of the ground: " + left + " left, " + right + " right")
            }
        }
    }
}
