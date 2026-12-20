import QtQuick
import QtTest
import platitude.ui
import "chips.js" as Chips

// HEAD's stand-in on its own, over a list cut down to what it reads there (`GraphHeadPin`).
//
// - It cuts its lanes at the node's edge with two clips, the row's own cell and the going-out
//   (`GraphHeadPin.nodeOutY`), and the cut stands on a whole device pixel of the window wherever the stand-in is put:
//   two clips meeting off one can both leave out the pixel there. Read through Qt's own mapping to the window, with the
//   list off a whole pixel and the pane under it moved after the stand-in has stood. The going-out's fade is read off
//   its canvas's own buffer, at the node's end where its box's clip cuts it.
// - It wears the selection's ground where HEAD's own row would (`GraphRowDelegate.selected`).
Item {
    id: root
    width: 600
    height: 400

    /// The stand-in's two clips: the children of it that cut.
    function clips() {
        const out = []
        for (let i = 0; i < pin.children.length; i++) {
            if (pin.children[i].clip)
                out.push(pin.children[i])
        }
        return out
    }
    /// The going-out's canvas: the one mark standing straight in a clip (the row's cell holds its own deeper).
    function goingOut() {
        for (const box of root.clips()) {
            for (let i = 0; i < box.children.length; i++) {
                if (box.children[i].inked !== undefined)
                    return box.children[i]
            }
        }
        return null
    }

    /// The pixels the window draws to one of the scene's (`QT_SCALE_FACTOR`).
    function density() {
        return root.Window.window.devicePixelRatio
    }
    /// The list's place that leaves the cut at the bottom edge, before it lands, `share` of a device pixel past a whole
    /// one at any quarter of a scale: with the list at 12 it is a whole number of fours down the window.
    function listAt(share) {
        return 12 + share / root.density()
    }

    readonly property QtObject model: QtObject {
        id: model
        signal statsChanged()
        property int headRow: 40
        property string headRowOid: "a".repeat(40)
        property var headLabels: [Chips.chip("branch", "main", { "isHead": true })]
        property var goneChips: []
        property bool provisionalOn: false
        property int headColor: 0
        property bool headMatched: true
        property var headGeometry: [
            { "kind": "into", "lane": 0, "color": 0, "dashed": false },
            { "kind": "out", "lane": 0, "color": 0, "dashed": false },
        ]
        property int headLane: 0
        property int headAvatar: 0x7fff
        property string headAvatarUrl: ""
        property string headSubject: "the commit HEAD names"
    }
    // The pane the list and the stand-in stand in, moved by what opens above it.
    Item {
        id: pane
        width: root.width
        height: root.height
        // The list, cut down to what the stand-in reads off it; off a whole pixel, as a list under a band of a
        // fractional height is.
        Item {
            id: view
            y: 12.5
            width: root.width
            height: 301
            property real originY: 0
            property real contentY: 0
            property real topMargin: Theme.spaceXs
            property int currentIndex: -1
            property var chosenOids: ({})
            property int chosenCount: 0
            property bool stepsUnread: false
            property bool findOn: false
            property var dividers: columnDividers
        }
        // The column boundaries the stand-in's row lines stand on, at rest.
        GraphColumnDividers {
            id: columnDividers
            blank: true
            columns: QtObject {
                property real labelW: 120
                property real graphColW: 60
                property bool graphColWFixed: true
                property real graphColWMin: 60
                property real graphColWMax: 60
                property real labelColWMin: 120
                property real labelColWMax: 120
                property real graphColWManual: 60
                property real labelWManual: 120
            }
        }
        HandWatch {
            id: hand
        }
        GraphHeadPin {
            id: pin
            graphModel: model
            view: view
            labelWidth: 120
            graphColWidth: 60
            graphFullWidth: 60
            graphXOffset: 0
            barRoom: 0
            hand: hand
            listKey: ""
        }
    }
    SignalSpy {
        id: paints
        signalName: "painted"
    }

    TestCase {
        name: "HeadPinCut"
        when: windowShown

        function init() {
            pane.y = 0
            view.y = root.listAt(0.5)
            paints.target = null
            paints.clear()
        }

        /// A paint of the going-out asked for and drawn: what it holds is the box as it stands, and no paint is owed.
        function paintOf(ink) {
            paints.target = ink
            ink.requestPaint()
            tryVerify(() => paints.count > 0, undefined, "a paint of the box as it stands")
            paints.clear()
        }

        function test_the_clips_meet_on_a_whole_pixel_of_the_window_data() {
            return [
                // HEAD's row scrolled out over the top edge, and out under the bottom one; the pane where it was
                // built, and moved down by a band off a whole pixel.
                { "tag": "top edge", "contentY": 50 * Theme.graphRowHeight, "above": true, "paneY": 0 },
                { "tag": "bottom edge", "contentY": 0, "above": false, "paneY": 0 },
                { "tag": "top edge, pane moved", "contentY": 50 * Theme.graphRowHeight, "above": true, "paneY": 7.25 },
                { "tag": "bottom edge, pane moved", "contentY": 0, "above": false, "paneY": 7.25 },
            ]
        }
        function test_the_clips_meet_on_a_whole_pixel_of_the_window(data) {
            view.contentY = data.contentY
            pane.y = data.paneY
            compare(pin.rowAbove, data.above, "the edge the stand-in takes")
            verify(pin.visible, "the stand-in stands")
            const cutInWindow = pin.mapToItem(null, 0, pin.nodeOutY).y * root.density()
            fuzzyCompare(cutInWindow, Math.round(cutInWindow), 1e-6, "the cut, in the window's device pixels")
            const cuts = root.clips()
            compare(cuts.length, 2, "the row's cell and the going-out, each cut")
            let met = 0
            for (const c of cuts) {
                if (Math.abs(c.y - pin.nodeOutY) < 1e-9 || Math.abs(c.y + c.height - pin.nodeOutY) < 1e-9)
                    met++
            }
            compare(met, 2, "both clips meet at the cut")
        }

        /// At the bottom edge the going-out ends at the node, on its box's bottom, which the cut leaves off a whole
        /// pixel here: the last row of the canvas the box shows is inked whole, not a row its picture only partly
        /// holds.
        function test_the_fade_is_whole_at_the_node() {
            view.contentY = 0
            const ink = root.goingOut()
            const box = ink.parent
            verify(box.height % 1 !== 0, "a box off a whole pixel, " + box.height)
            // What a paint draws is read here, not what asks for one.
            paintOf(ink)
            // The buffer is read by the window's pixels.
            const last = Math.ceil((box.height - ink.y) * root.density()) - 1
            const d = ink.getContext("2d").getImageData(0, last, Math.ceil(ink.width * root.density()), 1).data
            let most = 0
            for (let i = 3; i < d.length; i += 4)
                most = Math.max(most, d[i])
            verify(most > 0.9 * 255, "the lane at the node's end, alpha " + most + " on the canvas's row " + last)
        }

        /// The fade is laid over the box: a move of the cut that leaves the canvas's whole-pixel height as it was still
        /// repaints it.
        function test_a_move_of_the_cut_repaints_the_fade() {
            view.contentY = 0
            const ink = root.goingOut()
            const box = ink.parent
            paintOf(ink)
            const boxHeight = box.height
            const inkHeight = ink.height
            view.y = root.listAt(0.75)
            verify(box.height !== boxHeight, "the cut moved")
            compare(ink.height, inkHeight, "the canvas's height as it was")
            tryVerify(() => paints.count > 0, undefined, "a paint for the moved cut")
        }
    }
    TestCase {
        name: "HeadPinGround"
        when: windowShown

        /// A commit other than HEAD's.
        readonly property string other: "b".repeat(40)

        function cleanup() {
            view.chosenOids = ({})
            view.chosenCount = 0
            view.currentIndex = -1
            view.stepsUnread = false
        }

        /// The choice is the whole highlight, and the list's current row only with nothing held or while a held arrow
        /// runs ahead of the read: the current row is where the arrows go on from, which a press or a pass puts on
        /// another commit of the choice.
        function test_the_ground_is_the_one_heads_row_would_wear_data() {
            const head = model.headRowOid
            return [
                { "tag": "held, the arrows on another", "held": [head, other], "current": 42, "unread": false,
                  "picked": true },
                { "tag": "taken out, the arrows on it", "held": [other, "c".repeat(40)], "current": 40,
                  "unread": false, "picked": false },
                { "tag": "an arrow run off it", "held": [head], "current": 42, "unread": true, "picked": false },
                { "tag": "an arrow run onto it", "held": [other], "current": 40, "unread": true, "picked": true },
                { "tag": "nothing held, on it", "held": [], "current": 40, "unread": false, "picked": true },
                { "tag": "nothing held, elsewhere", "held": [], "current": 0, "unread": false, "picked": false },
            ]
        }
        function test_the_ground_is_the_one_heads_row_would_wear(data) {
            view.contentY = 50 * Theme.graphRowHeight
            verify(pin.visible, "the stand-in stands")
            const held = ({})
            for (const oid of data.held)
                held[oid] = true
            view.chosenOids = held
            view.chosenCount = data.held.length
            view.currentIndex = data.current
            view.stepsUnread = data.unread
            compare(pin.picked, data.picked)
        }
    }
}
