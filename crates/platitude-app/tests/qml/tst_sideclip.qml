import QtQuick
import QtTest
import platitude.ui

// `SideClip`: what it holds lays out against its own box, and is cut at its left and right edges, never at its top
// or bottom — the clipper reaches past both, so Qt's scissor rounding cannot take a row's seam pixel (held here to
// half a device pixel, a margin well clear of the rounding's float noise). Read off the software renderer, which cuts
// where the clipper stands. And the parts whose ink runs from row to row clip with nothing that cuts at their rows'
// edges: the tail footer under the graph's last row and a line of the diff (the lane cell is `tst_laneedge`'s).
// Twice the parts' reach each way: at a scale a grabbed picture holds the window's top-left share alone
// (rules-refs/app-ui.md「`grabImage(item)` は窓の絵を item の `x` / `y` で切るだけ」).
Item {
    id: root
    width: 480
    height: 120

    /// Every clipping item at or under `item`.
    function clippersOf(item, out) {
        if (item.clip)
            out.push(item)
        for (let i = 0; i < item.children.length; i++)
            root.clippersOf(item.children[i], out)
        return out
    }

    Rectangle {
        anchors.fill: parent
        color: "black"
    }
    SideClip {
        id: side
        x: 40
        y: 20
        width: 40
        height: 20
        // Wider than the box, so the cut shows at both sides; as tall as it, so the box's own rows are all there is.
        Rectangle {
            id: held
            x: -20
            width: parent.width + 40
            height: parent.height
            color: "white"
        }
    }

    Component {
        id: footer
        GraphTailFooter {
            width: 120
            graphModel: QtObject {
                signal statsChanged()
                property var tailGeometry: [{ "kind": "through", "lane": 0, "color": 0, "dashed": false }]
                property bool truncated: true
                property int walkedTotal: 100
                property int windowStep: 50
                property bool growing: false
                property bool provisionalOn: false
                property bool tailMatched: true
                function growWindow() {}
            }
            labelWidth: 20
            graphColWidth: 60
            graphXOffset: 0
            graphFullWidth: 60
            findOn: false
        }
    }
    Component {
        id: diffLine
        DiffLineCell {
            width: 120
            height: Theme.rowHeight
            text: "a"
            kind: "add"
            emph: []
            sel: null
            found: []
            foundNow: []
            fence: false
            noNewline: false
            codeBold: false
            codeX: 0
            charW: 8
            ruler: QtObject {
                function rectsOf(text, bold, runs) {
                    return []
                }
            }
            banded: false
        }
    }

    TestCase {
        name: "SideClip"
        when: windowShown

        function test_the_parts_whose_ink_runs_from_row_to_row_cut_it_sideways_only_data() {
            return [
                { "tag": "tail footer", "part": footer },
                { "tag": "diff line", "part": diffLine },
            ]
        }
        function test_the_parts_whose_ink_runs_from_row_to_row_cut_it_sideways_only(data) {
            const part = createTemporaryObject(data.part, root, { "y": 30 })
            verify(part !== null)
            const half = 0.5 / Screen.devicePixelRatio
            const box = part.mapToItem(null, 0, 0, part.width, part.height)
            const cuts = root.clippersOf(part, [])
            verify(cuts.length > 0, "something cuts the ink at the sides")
            for (const up of cuts) {
                const cut = up.mapToItem(null, 0, 0, up.width, up.height)
                verify(cut.y <= box.y - half, "a clipper's top at " + cut.y + ", the row's at " + box.y)
                verify(cut.y + cut.height >= box.y + box.height + half,
                       "a clipper's foot at " + (cut.y + cut.height) + ", the row's at " + (box.y + box.height))
            }
        }

        function test_what_it_holds_lays_out_against_its_box() {
            const box = side.mapToItem(null, 0, 0, side.width, side.height)
            const got = held.parent.mapToItem(null, 0, 0, held.parent.width, held.parent.height)
            compare(got.x, box.x)
            compare(got.y, box.y)
            compare(got.width, box.width)
            compare(got.height, box.height)
        }

        function test_the_clipper_reaches_past_the_top_and_the_bottom() {
            const half = 0.5 / Screen.devicePixelRatio
            const box = side.mapToItem(null, 0, 0, side.width, side.height)
            let clippers = 0
            for (let up = held.parent; up !== null && up !== root; up = up.parent) {
                if (!up.clip)
                    continue
                clippers++
                const cut = up.mapToItem(null, 0, 0, up.width, up.height)
                verify(cut.y <= box.y - half, "the clipper's top at " + cut.y + ", the box's at " + box.y)
                verify(cut.y + cut.height >= box.y + box.height + half,
                       "the clipper's foot at " + (cut.y + cut.height) + ", the box's at " + (box.y + box.height))
                compare(cut.x, box.x, "the clipper's left edge is the box's")
                compare(cut.width, box.width, "the clipper's right edge is the box's")
            }
            compare(clippers, 1, "one clipper")
        }

        function test_what_runs_past_a_side_is_cut_there() {
            const shot = grabImage(root)
            const s = root.Window.window.devicePixelRatio
            const at = x => String(shot.pixel(x, Math.floor((side.y + side.height / 2) * s)))
            const left = side.x * s
            const right = (side.x + side.width) * s
            verify(left % 1 === 0 && right % 1 === 0, "both edges on a whole pixel of the window")
            compare(at(left - 1), String(Qt.rgba(0, 0, 0, 1)), "cut at the left edge")
            compare(at(left), String(Qt.rgba(1, 1, 1, 1)), "inside at the left edge")
            compare(at(right - 1), String(Qt.rgba(1, 1, 1, 1)), "inside at the right edge")
            compare(at(right), String(Qt.rgba(0, 0, 0, 1)), "cut at the right edge")
        }
    }
}
