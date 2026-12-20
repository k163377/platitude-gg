import QtQuick
import QtTest
import platitude.ui
import "buffer.js" as Buffer
import "inked.js" as Inked
import "painted.js" as Painted

// Where the marks of a row's node stand (`GraphLaneCell`): a face, the uncommitted row's ring, the ring of a row the
// discard log would bring back, and a shared commit's two faces — each on the centre the row gives it. Read off the
// canvas's own buffer, so every pixel of ink is a mark's or a lane the case drew itself. The gate's pictures are
// judged by no pixel, and a mark handed another centre still paints: only this says where.
Item {
    id: root

    /// The node's lane: far enough along that its centre's x is no row's y.
    readonly property int lane: 2
    readonly property point node: Qt.point(Metrics.laneInset + root.lane * Metrics.laneW + Metrics.laneW / 2,
                                           Theme.graphRowHeight / 2)
    readonly property real r: Metrics.nodeIcon / 2
    /// Where a shared commit seats its two faces: the author's a border up-left of the node, the first co-author's
    /// at the node's lower right.
    readonly property point author: Qt.point(root.node.x - Theme.borderWidth, root.node.y - Theme.borderWidth)
    readonly property point badge: Qt.point(root.node.x + Metrics.nodeIcon / 2 - 2 * Theme.borderWidth,
                                            Theme.graphRowHeight / 2 + Metrics.nodeIcon / 2)
    /// Every cell of the generated pattern set (the low 15 bits), in lane colour 1 and in lane colour 2: a face's
    /// middle is then one square of that colour (`GraphLaneCell.face`), and the two faces of a shared commit tell
    /// apart by it.
    readonly property int authorFace: (1 << 15) | 0x7fff
    readonly property int mateFace: (2 << 15) | 0x7fff
    readonly property var mate: [{ "name": "mate", "email": "mate@example.invalid", "face": root.mateFace }]
    /// The node's own lane, into it from above and out of it below: a line straight down the node's middle.
    readonly property var ownLane: [{ "kind": "into", "lane": root.lane, "color": 0, "dashed": false },
                                    { "kind": "out", "lane": root.lane, "color": 0, "dashed": false }]
    /// The application's own icon: opaque across its middle, clear only along its edge and at its corners.
    readonly property string picture: heldPicture.source

    /// The cell's canvas — the one `InkCanvas` under it.
    function inkOf(cell) {
        return Painted.itemUnder(cell, child => child.inked !== undefined)
    }

    /// The pixels the window draws to one of the canvas's (`QT_SCALE_FACTOR`): what the buffer is read by.
    function density() {
        return root.Window.window.devicePixelRatio
    }

    /// The box round the pixels `wanted(r, g, b, a)` picks, in the canvas's coordinates — its near edges, its middle
    /// and its size — or null where it picks none.
    function boxOf(ink, wanted) {
        const scale = root.density()
        const all = Buffer.pixelsIn(ink, scale, { "left": 0, "top": 0, "right": ink.width, "bottom": ink.height })
        const d = all.data
        let left = all.w
        let top = all.h
        let right = 0
        let bottom = 0
        for (let y = 0; y < all.h; y++) {
            for (let x = 0; x < all.w; x++) {
                const i = 4 * (y * all.w + x)
                if (!wanted(d[i], d[i + 1], d[i + 2], d[i + 3]))
                    continue
                left = Math.min(left, x)
                right = Math.max(right, x + 1)
                top = Math.min(top, y)
                bottom = Math.max(bottom, y + 1)
            }
        }
        if (right === 0)
            return null
        return {
            "left": left / scale, "top": top / scale,
            "midX": (left + right) / 2 / scale, "midY": (top + bottom) / 2 / scale,
            "w": (right - left) / scale, "h": (bottom - top) / scale
        }
    }

    /// Any ink at all.
    function inked(r, g, b, a) {
        return a > 0
    }

    /// The pixels one colour covers whole. `Qt.tint` with nothing over it turns a lane's string (`Theme.graphLane`)
    /// into a colour.
    function whole(colour) {
        const c = Qt.tint(colour, "transparent")
        return function (r, g, b, a) {
            return a === 255 && Math.abs(r - c.r * 255) <= 2 && Math.abs(g - c.g * 255) <= 2
                && Math.abs(b - c.b * 255) <= 2
        }
    }

    /// The side of a face's coloured square: `identiconFill` of its disc.
    function squareOf(radius) {
        return 2 * radius * Metrics.identiconFill
    }

    /// Whether every pixel within `reach` of `centre` is opaque.
    function opaqueAcross(ink, centre, reach) {
        const scale = root.density()
        const all = Buffer.pixelsIn(ink, scale, { "left": centre.x - reach, "right": centre.x + reach,
                                                  "top": centre.y - reach, "bottom": centre.y + reach })
        for (let y = 0; y < all.h; y++) {
            for (let x = 0; x < all.w; x++) {
                const within = Math.hypot((all.left + x + 0.5) / scale - centre.x,
                                          (all.top + y + 0.5) / scale - centre.y) <= reach
                if (within && all.data[4 * (y * all.w + x) + 3] !== 255)
                    return false
            }
        }
        return true
    }

    width: 200
    height: 60

    // The picture, decoded on the test's own thread into Qt's pixmap cache and held there while this stands: a cell's
    // `loadImage` finds it ready, so no wait stands on Qt's pixmap reader thread (rules-refs/app-ui.md
    // 「`Canvas.loadImage` の答えを QML テストの待ちに入れない」). A local file's `Image` loads synchronously.
    Image {
        id: heldPicture
        source: Qt.resolvedUrl("../../assets/icon-64.png")
        visible: false
    }
    SignalSpy {
        id: paints
        signalName: "painted"
    }

    Component {
        id: fixture
        GraphLaneCell {
            width: Metrics.laneInset + (root.lane + 2) * Metrics.laneW
            height: Theme.graphRowHeight
            xOffset: 0
            fullWidth: width
            geometry: []
            nodeLane: root.lane
            coAuthors: []
            avatar: root.authorFace
            avatarUrl: ""
            isWip: false
            stashRef: ""
            dimmed: false
            ground: Theme.bgSurface
        }
    }

    TestCase {
        name: "LaneMarks"
        when: windowShown

        /// A cell built with everything it draws set: its canvas, the moment the cell is made.
        function canvasWith(props) {
            const cell = createTemporaryObject(fixture, root, props === undefined ? {} : props)
            verify(cell !== null)
            const ink = root.inkOf(cell)
            verify(ink !== null, "the cell draws on an InkCanvas")
            return ink
        }

        /// The same, once its first paint — the whole picture — is in.
        function inkWith(props) {
            const ink = canvasWith(props)
            tryVerify(function () { return ink.inked }, undefined, "the first paint")
            return ink
        }

        /// A box stands on `centre` and is `size` across, to within a pixel of antialiasing a side.
        function standsOn(box, centre, size, what) {
            verify(box !== null, what + ": painted")
            verify(Math.abs(box.midX - centre.x) <= 1, what + ": x " + box.midX + " against " + centre.x)
            verify(Math.abs(box.midY - centre.y) <= 1, what + ": y " + box.midY + " against " + centre.y)
            verify(Math.abs(box.w - size) <= 2, what + ": " + box.w + " wide against " + size)
            verify(Math.abs(box.h - size) <= 2, what + ": " + box.h + " tall against " + size)
        }

        /// Its rim, the disc of its ground and the square of its pattern, each drawn from the centre on its own. The
        /// rim lies half over the ground's edge, so the ground shows a border less than its disc.
        function test_a_face_stands_on_its_node() {
            const ink = inkWith()
            standsOn(root.boxOf(ink, root.inked), root.node, 2 * root.r + Theme.borderWidth, "the face and its rim")
            standsOn(root.boxOf(ink, root.whole(Theme.bgElevated)), root.node, 2 * root.r - Theme.borderWidth,
                     "the face's ground")
            standsOn(root.boxOf(ink, root.whole(Theme.graphLane[1])), root.node, root.squareOf(root.r),
                     "the face's pattern")
        }

        /// An assigned picture is drawn over the face's whole disc: the icon is opaque across its middle, so a picture
        /// drawn anywhere else leaves part of that middle clear. Read two pixels inside the rim, clear of its
        /// antialiasing. The picture is ready as the cell is made (`heldPicture`), so the first paint is the answer: a
        /// canvas asking the reader thread instead can never be ready that same moment, its answer being a posted
        /// event.
        function test_an_assigned_picture_fills_its_face() {
            const ink = canvasWith({ "avatarUrl": root.picture })
            verify(ink.isImageLoaded(root.picture),
                   "the picture ready in Qt's cache as the cell is made (the held copy's status " + heldPicture.status
                   + ")")
            tryVerify(function () { return ink.inked }, undefined, "the first paint")
            verify(root.opaqueAcross(ink, root.node, root.r - 2), "the picture across the face's middle")
        }

        /// A picture that comes after the cell's paint is drawn as it comes: the canvas paints again on `imageLoaded`.
        /// The arrival is staged by hand, the reader thread's answer being no wait a run can hold (`heldPicture`): the
        /// picture let go of and a paint without it, then the picture taken back from Qt's cache — ready at once, which
        /// sends no signal of its own — and `imageLoaded` sent. Only the canvas's own handler asks for the paint after.
        function test_a_picture_that_comes_late_is_painted_as_it_comes() {
            const ink = inkWith({ "avatarUrl": root.picture })
            paints.target = ink
            paints.clear()
            ink.unloadImage(root.picture)
            ink.requestPaint()
            tryVerify(function () { return paints.count > 0 }, undefined, "a paint with the picture away")
            verify(!root.opaqueAcross(ink, root.node, root.r - 2), "the face's middle clear while the picture is away")
            const away = paints.count
            ink.loadImage(root.picture)
            verify(ink.isImageLoaded(root.picture), "the picture back from Qt's cache at once")
            ink.imageLoaded()
            tryVerify(function () { return paints.count > away }, undefined, "the paint the picture's arrival asks for")
            verify(root.opaqueAcross(ink, root.node, root.r - 2), "the picture across the face's middle")
            paints.target = null
        }

        /// The uncommitted row: a ring a pixel inside the node's room, and nothing in it.
        function test_the_uncommitted_ring_stands_on_its_node() {
            const ink = inkWith({ "isWip": true })
            standsOn(root.boxOf(ink, root.inked), root.node, 2 * (root.r - 1) + Metrics.laneStroke, "the ring")
            compare(Buffer.alphaAt(ink, root.density(), root.node.x, root.node.y), 0, "an empty node")
        }

        function test_a_row_the_log_would_bring_back_is_ringed_on_its_node_data() {
            return [
                { "tag": "commit", "props": { "provisional": true }, "face": true },
                { "tag": "stash", "props": { "provisional": true, "stashRef": "stash" }, "face": false },
            ]
        }

        /// The same ring round a commit's face, drawn smaller to stand clear of it, and round a stash's box.
        function test_a_row_the_log_would_bring_back_is_ringed_on_its_node(data) {
            const ink = inkWith(data.props)
            standsOn(root.boxOf(ink, root.inked), root.node, 2 * (root.r - 1) + Metrics.laneStroke, "the ring")
            if (!data.face)
                return
            const inner = root.r - 2 * Theme.borderWidth - Metrics.laneStroke / 2
            standsOn(root.boxOf(ink, root.whole(Theme.graphLane[1])), root.node, root.squareOf(inner),
                     "the face inside the ring")
        }

        /// A shared commit: the author's face steps up-left by a border — to the pixel, against the same face alone,
        /// and to the buffer's own pixel at a scale, which a border is no whole number of — and the first co-author's
        /// stands at the node's lower right, cut by the row's own bottom edge.
        function test_a_shared_commit_steps_its_author_and_seats_its_mate() {
            const alone = root.boxOf(inkWith(), root.whole(Theme.graphLane[1]))
            const ink = inkWith({ "coAuthors": root.mate })
            const author = root.boxOf(ink, root.whole(Theme.graphLane[1]))
            verify(alone !== null && author !== null, "both faces painted")
            const near = Inked.stray(root.density(), 0)
            fuzzyCompare(author.left, alone.left - Theme.borderWidth, near, "the author's face, a border left")
            fuzzyCompare(author.top, alone.top - Theme.borderWidth, near, "and a border up")
            const side = root.squareOf(Theme.iconSm / 2)
            const mate = root.boxOf(ink, root.whole(Theme.graphLane[2]))
            verify(mate !== null, "the co-author's face painted")
            verify(Math.abs(mate.midX - root.badge.x) <= 1, "the badge: x " + mate.midX + " against " + root.badge.x)
            verify(Math.abs(mate.w - side) <= 2, "the badge: " + mate.w + " wide against " + side)
            verify(Math.abs(mate.top - (root.badge.y - side / 2)) <= 1,
                   "the badge: its top at " + mate.top + " against " + (root.badge.y - side / 2))
        }

        /// The badge is punched out of the author's face a border wider than itself, about the badge's own centre: the
        /// walk from the badge's middle to the author's is whole ink but for that one moat at the badge's rim. A punch
        /// standing anywhere else leaves no moat there, or a wider one.
        function test_the_badge_s_moat_rings_the_badge() {
            const ink = inkWith({ "coAuthors": root.mate })
            const far = Math.hypot(root.author.x - root.badge.x, root.author.y - root.badge.y)
            let first = -1
            let last = -1
            for (let s = 2; s <= far; s += 0.25) {
                const x = root.badge.x + s * (root.author.x - root.badge.x) / far
                const y = root.badge.y + s * (root.author.y - root.badge.y) / far
                if (Buffer.alphaAt(ink, root.density(), x, y) === 255)
                    continue
                if (first < 0)
                    first = s
                last = s
            }
            const br = Theme.iconSm / 2
            verify(first >= 0, "a moat between the two faces")
            // A sample reads the pixel it falls in, whose own middle is up to a pixel's half diagonal off the walk.
            verify(first >= br - 1.5 && last <= br + Theme.borderWidth + 1.5,
                   "the moat from " + first + " to " + last + " of the badge's middle, against " + br + " to "
                   + (br + Theme.borderWidth))
        }

        /// A dimmed face is darker, not see-through: its disc is punched out of the lanes before it goes on. On a
        /// shared commit that disc stands with the author's face, a border up-left of the node: down the node's own
        /// lane, from where the disc reaches across the whole of it to the face's middle, the row reads pixel for pixel
        /// as it does with no lane drawn. A punch left on the node lets the lane through the face's top row.
        function test_a_dimmed_shared_face_is_punched_where_it_stands() {
            const over = inkWith({ "coAuthors": root.mate, "dimmed": true, "geometry": root.ownLane })
            const bare = inkWith({ "coAuthors": root.mate, "dimmed": true })
            const disc = root.r + Theme.borderWidth / 2
            const right = root.node.x + Metrics.laneStroke / 2
            const lane = { "left": root.node.x - Metrics.laneStroke / 2, "right": right,
                           "top": root.author.y - Math.sqrt(disc * disc - Math.pow(right - root.author.x, 2)),
                           "bottom": root.author.y }
            const a = Buffer.pixelsIn(over, root.density(), lane)
            const b = Buffer.pixelsIn(bare, root.density(), lane)
            verify(a.data.length > 0, "the lane's pixels are on the canvas")
            for (let i = 0; i < a.data.length; i++) {
                const at = Math.floor(i / 4)
                compare(a.data[i], b.data[i], "channel " + (i % 4) + " at the buffer's " + (a.left + at % a.w) + ", "
                        + (a.top + Math.floor(at / a.w)))
            }
        }
    }
}
