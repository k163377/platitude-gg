import QtQuick
import QtTest
import platitude.ui

// A hand-drawn mark clears its whole picture before it paints (`InkCanvas.wipe`): Qt makes the picture its size
// rounded, so a mark whose height is not whole has a last row past `height`, and a clear of `width` × `height` leaves
// that row of the paint before. Read off the canvas's own buffer, the row past the mark's height included.
Item {
    id: root
    width: 40
    height: 40

    InkCanvas {
        id: mark
        /// Whether the next paint draws nothing — the paint after one that filled every pixel.
        property bool blank: false
        width: 10
        // Rounded up by Qt to a picture of 11 rows.
        height: 10.6
        onPaint: {
            const ctx = getContext("2d")
            mark.wipe(ctx)
            if (mark.blank)
                return
            ctx.fillStyle = "red"
            ctx.fillRect(0, 0, 2 * mark.width, 2 * mark.height)
        }
    }
    SignalSpy {
        id: paints
        target: mark
        signalName: "painted"
    }

    TestCase {
        name: "InkWipe"
        when: windowShown

        function test_a_paint_leaves_nothing_of_the_one_before() {
            tryVerify(() => mark.inked, undefined, "the filled paint")
            const rows = Math.ceil(mark.height)
            const before = mark.getContext("2d").getImageData(0, 0, mark.width, rows).data
            compare(before[4 * mark.width * (rows - 1) + 3], 255, "the filled paint reaches the picture's last row")
            const painted = paints.count
            mark.blank = true
            mark.requestPaint()
            tryVerify(() => paints.count > painted, undefined, "the blank paint")
            const after = mark.getContext("2d").getImageData(0, 0, mark.width, rows).data
            for (let y = 0; y < rows; y++) {
                for (let x = 0; x < mark.width; x++)
                    compare(after[4 * (y * mark.width + x) + 3], 0, "clear at " + x + "," + y)
            }
        }
    }
}
