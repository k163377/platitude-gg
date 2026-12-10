import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import platitude.ui.still

Item {
    id: root
    width: 240
    height: 80

    /// What the test marks are filled with: not the window's own clear colour, so a pixel of it is a mark drawn.
    readonly property color ink: "red"

    Component {
        id: fixture
        Item {
            width: 32
            height: 28
            property alias mark: mark
            InkCanvas {
                id: mark
                anchors.fill: parent
                onPaint: {
                    const ctx = getContext("2d")
                    ctx.fillStyle = root.ink
                    ctx.fillRect(0, 0, width, height)
                }
            }
        }
    }
    SignalSpy {
        id: paints
        signalName: "painted"
    }
    /// A mark in a card, as a menu row's is. A card that closes takes its items out of the window, and a canvas
    /// leaving its window drops its picture.
    Popup {
        id: card
        x: 120
        y: 44
        width: 20
        height: 20
        padding: 0
        closePolicy: Popup.NoAutoClose
        enter: null
        exit: null
        background: Item {}
        contentItem: Item {
            InkCanvas {
                width: 16
                height: 16
                onPaint: {
                    const ctx = getContext("2d")
                    ctx.fillStyle = root.ink
                    ctx.fillRect(0, 0, width, height)
                }
            }
        }
    }

    TestCase {
        name: "VisibleInk"
        when: windowShown

        function cleanup() {
            card.close()
        }

        /// Lets what is queued now, and so everything queued before it, run.
        function letTheQueueRun() {
            let ran = false
            Qt.callLater(() => ran = true)
            tryVerify(() => ran)
        }

        function test_hidden_parent_does_not_hold_the_screenshot() {
            const before = Ink.owed
            const item = createTemporaryObject(fixture, root, { visible: false })
            verify(item !== null)
            verify(item.mark.Window.window !== null)
            verify(!item.mark.inked)
            compare(Ink.owed, before)
        }

        function test_hiding_before_paint_releases_and_showing_reacquires() {
            const before = Ink.owed
            const item = createTemporaryObject(fixture, root)
            verify(item !== null)
            compare(Ink.owed, before + 1)
            item.visible = false
            compare(Ink.owed, before)
            item.visible = true
            compare(Ink.owed, before + 1)
            tryCompare(item.mark, "inked", true)
            compare(Ink.owed, before)
            item.visible = false
            item.visible = true
            compare(Ink.owed, before)
        }

        /// Made drawable while it had no size, then sized while hidden, a canvas has had no picture asked of it: Qt's
        /// one first ask finds nothing to paint, and a resize while hidden asks for none. Shown, it draws. The order
        /// by hand; the app's `presses::background` reaches it the way the product builds a row past a list's edge,
        /// the build cut where its test says.
        function test_sized_while_hidden_draws_once_shown() {
            const item = createTemporaryObject(fixture, root, { "width": 0, "height": 0 })
            verify(item !== null)
            tryCompare(item.mark, "available", true)
            letTheQueueRun()
            item.visible = false
            item.width = 32
            item.height = 28
            item.visible = true
            tryVerify(() => Qt.colorEqual(grabImage(item).pixel(16, 14), root.ink), undefined,
                      "the picture is on screen")
            verify(item.mark.inked)
        }

        /// Only a mark with no picture is painted for being shown: a pane coming back from behind another shows
        /// every mark in it at once, and painting those again is the whole pane's lanes and marks in one turn.
        function test_a_painted_mark_is_not_painted_again_for_being_shown() {
            const item = createTemporaryObject(fixture, root)
            tryCompare(item.mark, "inked", true)
            paints.target = item.mark
            paints.clear()
            item.visible = false
            item.visible = true
            // A paint asked for by the show would have run in the polish this frame starts with.
            verify(Qt.colorEqual(grabImage(item).pixel(16, 14), root.ink), "the picture it had is still on screen")
            compare(paints.count, 0)
            paints.target = null
        }

        /// A menu row's mark asks for no paint of its own. The first time its card opens, Qt's first ask draws it;
        /// closed, the card leaves the window and the picture goes with it; opened again, the mark counts as painted,
        /// so it is Qt asking a canvas back in a window (`qquickcanvasitem.cpp` `itemChange`) that draws it.
        function test_a_mark_in_a_card_is_drawn_each_time_the_card_opens() {
            for (const time of ["first", "second"]) {
                card.open()
                tryVerify(() => Qt.colorEqual(grabImage(root).pixel(128, 52), root.ink), undefined,
                          "the mark is on screen the " + time + " time")
                card.close()
                tryVerify(() => !Qt.colorEqual(grabImage(root).pixel(128, 52), root.ink), undefined,
                          "and gone with the card")
            }
        }
    }
}
