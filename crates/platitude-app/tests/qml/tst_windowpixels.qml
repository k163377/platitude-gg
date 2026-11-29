import QtQuick
import QtQuick.Layouts
import QtTest
import platitude.ui
import platitude.ui.pixel

// `WindowPixels`: the scene is drawn at the window's ratio from the top, hangs from the frame's foot from the foot, and
// lands on whole device pixels between, at every window height. Qt's own mapping is written out here as
// `QQuickWindowPrivate::renderSceneGraph` makes it (a frame of `round(height × ratio)` rows, mapped by
// `rows / round(rows / ratio)`), since a test window draws at the runner's ratio only. A place read as drawn and a
// list's rows are read at the runner's ratio, through Qt's own mapping to the window.
Item {
    id: root
    width: 300
    height: 300

    /// What Qt's float matrices leave on a place read through `mapToItem`, in device pixels: far under the least share
    /// of a pixel the rule takes off (a sixty-fourth).
    readonly property real mapNoise: 1e-4

    /// A window as the rule reads one.
    function windowOf(height, ratio) {
        return { "height": height, "devicePixelRatio": ratio }
    }
    /// Where Qt draws a scene's logical `y` in a window `height` tall at `ratio`, in device pixels.
    function qtDraws(height, ratio, y) {
        const rows = Math.round(height * ratio)
        return y * rows / Math.round(rows / ratio)
    }
    /// The ratios a desktop is set to, and a run of window heights one logical pixel apart: every share of a device
    /// pixel the logical height can leave at each.
    function sizes() {
        const out = []
        for (const ratio of [1, 1.25, 1.5, 1.75, 2, 2.25]) {
            for (let height = 540; height < 548; height++)
                out.push({ "tag": ratio + "×" + height, "ratio": ratio, "height": height })
        }
        return out
    }

    // A group the rule moves, a part in it moved again, the content of a surface that scrolls in it, and a lift the
    // rule did not make.
    Item {
        id: group
        y: 200.25
        width: 100
        height: 40
        readonly property Translate pixelMove: Translate {
            id: groupMove
            y: 0.375
        }
        transform: groupMove
        Item {
            id: lifted
            y: 10
            width: 100
            height: 20
            readonly property Translate pixelMove: Translate {
                id: liftedMove
                y: -0.5
            }
            transform: liftedMove
            Item {
                id: part
                y: 3
                width: 100
                height: 10
                transform: Translate {
                    y: 0.125
                }
                Flickable {
                    id: surface
                    y: 2
                    width: 100
                    height: 30
                    contentHeight: 300
                    contentY: 7
                    readonly property Translate contentMove: Translate {
                        y: 0.25
                    }
                    Component.onCompleted: surface.contentItem.transform = [surface.contentMove]
                    Item {
                        id: carried
                        y: 1
                        width: 10
                        height: 10
                    }
                }
            }
        }
    }

    // A pane down to the window's foot, moved by the rule, and a list in its layout under a band: the list's foot is
    // laid out from the window's foot.
    Item {
        id: footPane
        width: 100
        height: root.Window.height
        readonly property Translate pixelMove: Translate {
            y: 0.375
        }
        transform: footPane.pixelMove
        ColumnLayout {
            anchors.fill: parent
            spacing: 0
            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: 20
            }
            Item {
                id: footList
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.bottomMargin: WindowPixels.reach(footList)
            }
        }
    }

    ListModel {
        id: rows
        Component.onCompleted: {
            for (let i = 0; i < 40; i++)
                rows.append({ "name": "row " + i })
        }
    }
    // A page down to the window's foot, and a card the app keeps inside the window held on that foot hung from the
    // frame's (`RefListPopup`, `SectionPeekPopup`), its rows a list.
    Item {
        id: cardHost
        x: 200
        width: 100
        height: root.Window.height
    }
    AppCard {
        id: footCard
        parent: cardHost
        margins: 0
        keptAboveFoot: true
        width: 100
        height: 90
        y: WindowPixels.hungFoot(cardHost) - footCard.height
        contentItem: AppListView {
            id: cardList
            model: rows
            delegate: Rectangle {
                required property string name
                width: cardList.width
                height: Theme.rowHeight
                color: "transparent"
                border.width: Theme.borderWidth
            }
        }
    }

    AppListView {
        id: list
        y: 0
        width: 200
        height: 150
        model: rows
        delegate: Rectangle {
            required property string name
            width: list.width
            height: Theme.graphRowHeight
            color: "transparent"
            border.width: Theme.borderWidth
        }
    }

    TestCase {
        name: "WindowPixels"
        when: windowShown

        function test_the_scene_is_drawn_at_the_ratio_from_the_top_data() {
            return root.sizes()
        }
        function test_the_scene_is_drawn_at_the_ratio_from_the_top(data) {
            const scale = WindowPixels.rootScale(root.windowOf(data.height, data.ratio))
            for (const y of [1, 37, 300, data.height - 1]) {
                const drawn = root.qtDraws(data.height, data.ratio, y * scale)
                fuzzyCompare(drawn, y * data.ratio, 1e-9, "logical " + y + " in the frame")
            }
        }

        /// Set down a sixty-fourth of a device pixel at a ratio that is not whole: an edge on a share of a pixel stands
        /// off every pixel's middle, whatever share the rule left it on. None at a whole ratio.
        function test_the_scene_is_set_off_the_pixels_middles_data() {
            return root.sizes()
        }
        function test_the_scene_is_set_off_the_pixels_middles(data) {
            const window = root.windowOf(data.height, data.ratio)
            const bias = WindowPixels.rootBias(window) * data.ratio
            if (data.ratio % 1 === 0) {
                compare(bias, 0, "no bias at a whole ratio")
                return
            }
            fuzzyCompare(bias, 1 / 64, 1e-12, "a sixty-fourth of a device pixel")
            // Every place a logical pixel's eighth lands on, at this ratio, stands off a middle by more than float
            // noise.
            for (let eighths = 0; eighths < 64; eighths++) {
                const at = eighths / 8 * data.ratio + bias
                verify(Math.abs(at - Math.floor(at) - 0.5) > 1e-3, "the place " + eighths / 8 + " off a middle")
            }
        }

        function test_the_foot_hangs_from_the_frame_s_last_row_data() {
            return root.sizes()
        }
        function test_the_foot_hangs_from_the_frame_s_last_row(data) {
            const window = root.windowOf(data.height, data.ratio)
            const drop = WindowPixels.footDrop(window)
            const rows = WindowPixels.frameRows(window)
            compare(rows, Math.round(data.height * data.ratio), "the frame's rows")
            fuzzyCompare((data.height + drop) * data.ratio, rows, 1e-9, "the foot, hung, in device pixels")
            verify(Math.abs(drop * data.ratio) <= 0.5 + 1e-9, "a hang of at most half a device pixel, " + drop)
            // A line laid out a logical pixel above the foot keeps its share of a pixel at every height.
            const line = (data.height - 1 + drop) * data.ratio
            fuzzyCompare(line - Math.floor(line + 1e-9), (rows - data.ratio) - Math.floor(rows - data.ratio + 1e-9),
                         1e-9, "the foot line's share of a pixel")
        }

        function test_a_place_lands_on_a_whole_device_pixel_data() {
            return root.sizes()
        }
        function test_a_place_lands_on_a_whole_device_pixel(data) {
            const window = root.windowOf(data.height, data.ratio)
            for (const y of [0, 13.5, 100.2, (data.height - 28) / 2]) {
                const moved = WindowPixels.landOffset(window, y)
                const at = (y + moved) * data.ratio
                fuzzyCompare(at, Math.round(at), 1e-9, "the place " + y + " in device pixels")
                verify(Math.abs(moved * data.ratio) <= 0.5 + 1e-9, "a move of at most half a device pixel, " + moved)
            }
        }

        function test_no_window_moves_nothing() {
            compare(WindowPixels.frameRows(null), 0)
            compare(WindowPixels.rootScale(null), 1)
            compare(WindowPixels.footDrop(null), 0)
            compare(WindowPixels.landOffset(null, 13.5), 0)
        }

        /// Read through the rule's moves on the parents, a surface's content's among them, and not the item's own nor a
        /// lift the rule did not make; and landed off that. A move that changes is read again.
        function test_a_place_is_read_as_drawn() {
            fuzzyCompare(WindowPixels.drawnY(part), 200.25 + 0.375 + 10 - 0.5 + 3, 1e-9, "the part as drawn")
            fuzzyCompare(WindowPixels.drawnY(lifted), 200.25 + 0.375 + 10, 1e-9, "its own move left out")
            fuzzyCompare(WindowPixels.drawnY(carried), 200.25 + 0.375 + 10 - 0.5 + 3 + 2 - 7 + 0.25 + 1, 1e-9,
                         "the carried part, the lift left out")
            const ratio = part.Window.window.devicePixelRatio
            const landed = (WindowPixels.drawnY(part) + WindowPixels.land(part)) * ratio
            fuzzyCompare(landed, Math.round(landed), 1e-9, "the part landed, in device pixels")
            groupMove.y = -0.25
            fuzzyCompare(WindowPixels.drawnY(part), 200.25 - 0.25 + 10 - 0.5 + 3, 1e-9, "the group's move read again")
            groupMove.y = 0.375
        }

        /// The rule's moves on an item and everything above it, a surface's content's among them, and not a lift the
        /// rule did not make.
        function test_the_moves_above_a_place_add_up() {
            fuzzyCompare(WindowPixels.movesAt(group), 0.375, 1e-9, "the group's own")
            fuzzyCompare(WindowPixels.movesAt(part), 0.375 - 0.5, 1e-9, "the part's, its lift left out")
            fuzzyCompare(WindowPixels.movesAt(carried), 0.375 - 0.5 + 0.25, 1e-9, "the carried part's")
        }

        /// A list whose foot the window's foot lays out ends on the frame's foot, whatever moved the pane it stands in:
        /// its layout puts its place on a whole logical pixel and takes the margin off after.
        function test_a_list_s_foot_reaches_the_frame_s_foot() {
            const window = footList.Window.window
            verify(footList.height > 0, "the list laid out")
            const foot = WindowPixels.drawnY(footList) + footList.height
            fuzzyCompare(foot, window.height + WindowPixels.footDrop(window), 1e-9, "the list's foot as drawn")
            fuzzyCompare(WindowPixels.drawnY(footList), 20 + 0.375, 1e-9, "its top where the layout put it")
        }

        /// A card held on the foot hung from the frame's stands there, and the rows in it land on whole device pixels of
        /// the window — taken at a height whose frame reaches past the window's foot, where Qt would push a card that
        /// keeps a bottom margin up off it. At a whole ratio the frame is the window, and the height is left as it is.
        function test_a_card_held_on_the_hung_foot_lands_its_rows() {
            const window = cardHost.Window.window
            const ratio = window.devicePixelRatio
            const was = window.height
            let height = was
            while (ratio % 1 !== 0 && WindowPixels.footDrop(root.windowOf(height, ratio)) <= 0)
                height++
            window.height = height
            tryCompare(cardHost, "height", height)
            footCard.open()
            tryCompare(footCard, "opened", true)
            const item = footCard.background.parent
            const foot = item.mapToItem(null, 0, item.height).y * ratio
            fuzzyCompare(foot, (height + WindowPixels.footDrop(window)) * ratio, root.mapNoise,
                         "the card's foot on the frame's, in device pixels")
            tryVerify(() => cardList.itemAtIndex(0) !== null, undefined, "a row in the card")
            const top = cardList.itemAtIndex(0).mapToItem(null, 0, 0).y * ratio
            fuzzyCompare(top, Math.round(top), root.mapNoise, "the card's first row in the window's device pixels")
            footCard.close()
            tryCompare(footCard, "visible", false)
            window.height = was
            tryCompare(cardHost, "height", was)
        }

        /// A scroll off a whole pixel draws the rows on whole pixels of the window, and leaves `contentY` as it was
        /// put.
        function test_the_rows_land_on_whole_device_pixels_data() {
            return [
                { "tag": "a share of a pixel", "contentY": 10.4 },
                { "tag": "half a pixel", "contentY": 41.5 },
                { "tag": "a row sent to the middle", "contentY": 6 * Theme.graphRowHeight - (151 - 28) / 2 },
            ]
        }
        function test_the_rows_land_on_whole_device_pixels(data) {
            list.contentY = data.contentY
            compare(list.contentY, data.contentY, "the scroll as it was put")
            const ratio = list.Window.window.devicePixelRatio
            const row = list.itemAtIndex(list.indexAt(10, list.contentY + 30))
            verify(row !== null, "a row on screen")
            const top = row.mapToItem(null, 0, 0).y * ratio
            fuzzyCompare(top, Math.round(top), root.mapNoise, "the row's top in the window's device pixels")
        }
    }
}
