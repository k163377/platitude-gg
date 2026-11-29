pragma Singleton

import QtQuick

// Where the window's device pixels fall, and the rule that keeps a line's weight as the window's height changes.
//
// Qt draws a window into a frame of `round(height × ratio)` device rows, read off the window's logical height
// (`frameRows`), and maps the scene onto it by `rows / round(rows / ratio)` — not by the ratio: the projection is
// `pixelSize / devicePixelRatio`, a `QSize`, which rounds (`QQuickWindowPrivate::renderSceneGraph`, 6.12). At a ratio
// that is not whole the two part by a share of the window's height, a different share at each height: 1.25 draws a
// window 552 logical pixels tall at 1.25, 553 at 1.2495 and 554 at 1.2509. Every place below the top then lands on
// another share of a device pixel as the window is resized — half a device pixel at the foot — and a 1px line or a
// glyph's stem there is spread over two rows at one height and drawn in one at the next: its weight and its darkness
// change with the window's height (window heights shot one device pixel apart, Windows 125 / 150 / 175 %).
//
// The rule, one function per kind of place, each read by a plain `Translate { y: … }` on the item it moves. The item
// holds it as `readonly property Translate pixelMove` (a scrolling surface, the one on its `contentItem` as
// `contentMove`), its `transform` names it, and `drawnY` reads the moves above a place through those two names: a
// binding that read `transform` would depend on a list Qt never says has changed.
// - **From the top**: the scene is scaled back to the ratio at its root (`rootScale`, on the window's root item in
//   `Main`), so a logical y is drawn at y × ratio at every height, and whatever is laid out from the top keeps its
//   share of a device pixel. The x axis is left to Qt.
// - **From the foot**: what is laid out from the window's foot hangs from the foot of the frame (`hang`): laid out from
//   the logical height, it would land on another share of a pixel at every height, and the frame's last row would fall
//   to a different item at each. Set on the outermost item laid out from the foot only — a hang inside a hang moves
//   twice. A list standing from a place above with its foot laid out from the window's foot keeps its top and takes its
//   foot to the frame's (`reach`, a bottom margin): its clip there and the top of what hangs under it would stand up to
//   half a device pixel apart, and Qt rounds a clip to the nearest pixel, so the row between them is drawn by neither
//   (the HEAD stand-in's ground, Windows 125 %). What is laid out from such a foot hangs with it and takes no hang of
//   its own. A card the app keeps above a foot clamps to `hungFoot` and gives Qt no bottom margin to push it by
//   (`AppCard.keptAboveFoot`); one Qt pushes up against the window's foot hangs by `pushedHang`.
// - **Between**: a place that a length following the window puts on a share of a pixel — a middle, a share of a pane, a
//   list's scroll — lands on a whole device pixel (`land`; a scrolling surface's content through its `contentItem`).
//
// What no rule here reaches: the frame is `round(height × ratio)` rows, and the window itself can be one row fewer or
// one more (Windows 125 %, a window 692 device pixels tall is laid out 554 logical pixels tall and framed in 693 rows;
// 175 %, 972 is framed in 971). The platform cuts the frame's last row, or leaves the window's last row unpainted. QML
// is told the logical height only, so the window's own rows are not known here.
//
// Every ratio here is the window's, the one its renderer draws at, not its screen's.
QtObject {
    /// How many device rows Qt frames `window` in: its logical height at its ratio, rounded as Qt rounds a size.
    function frameRows(window) {
        return window === null ? 0 : Math.round(window.height * window.devicePixelRatio)
    }
    /// The vertical scale that puts the scene's logical y at y × ratio in `window`'s frame: Qt maps by
    /// `frameRows / round(frameRows / ratio)`, and this brings that back to the ratio.
    function rootScale(window) {
        const rows = frameRows(window)
        if (rows <= 0)
            return 1
        const ratio = window.devicePixelRatio
        return Math.round(rows / ratio) * ratio / rows
    }
    /// How far down the scene is set at its root, in logical pixels: a sixty-fourth of a device pixel at a ratio that
    /// is not whole, none at a whole one. At 1.25 an edge a logical pixel's fraction off a whole one lands on a device
    /// pixel's middle, where whether the row is drawn turns on the float error of the scene's matrix, which differs
    /// from height to height: the edge's row comes and goes as the window is resized (a chip's foot in the graph,
    /// Windows 125 %). Set down this little, no place the rule puts on a share of a pixel stands on a middle.
    function rootBias(window) {
        if (window === null)
            return 0
        const ratio = window.devicePixelRatio
        return ratio % 1 === 0 ? 0 : 1 / (64 * ratio)
    }
    /// How far a place laid out from `window`'s foot moves, in logical pixels, to hang from the foot of its frame: the
    /// frame's rows less the logical height, at the ratio. Between minus and plus half a device pixel.
    function footDrop(window) {
        if (window === null)
            return 0
        const ratio = window.devicePixelRatio
        return (frameRows(window) - window.height * ratio) / ratio
    }
    /// How far `y`, a place in `window`'s scene before `rootScale`, moves to land on a whole device pixel.
    function landOffset(window, y) {
        if (window === null)
            return 0
        const ratio = window.devicePixelRatio
        return Math.round(y * ratio) / ratio - y
    }
    /// `item`'s top in its window's scene as its parents draw it, before `rootScale` and before `item`'s own move:
    /// its place and its parents', with this rule's moves on the parents counted in (`moved`). Read in a binding, it
    /// follows each of them.
    function drawnY(item) {
        let y = item.y
        for (let it = item.parent; it !== null; it = it.parent)
            y += it.y + moved(it)
        return y
    }
    /// How far this rule moves `item`: its own `pixelMove`, and, for the content of a scrolling surface, the surface's
    /// `contentMove`. Another `Translate` — a lift inside a line of words — moves no part the rule places.
    function moved(item) {
        let y = item.pixelMove ? item.pixelMove.y : 0
        const surface = item.parent
        if (surface !== null && surface.contentMove && surface.contentItem === item)
            y += surface.contentMove.y
        return y
    }

    /// How far this rule moves `item` and everything above it (`moved`): what `item`'s own box is drawn moved by.
    function movesAt(item) {
        let y = 0
        for (let it = item; it !== null; it = it.parent)
            y += moved(it)
        return y
    }

    /// How far `item`, laid out from the window's foot, moves to hang from the frame's foot: its `Translate`'s y.
    function hang(item) {
        return footDrop(item.Window.window)
    }
    /// The bottom margin that takes `item`'s foot, laid out from the window's foot, to the frame's foot with its top
    /// kept where it stands — less what the moves above it already carried its foot. A layout takes an item's margins
    /// off after it puts the item's place on a whole logical pixel (`QQuickGridLayoutItem::setGeometry`), so the
    /// margin keeps its share of a pixel; set on the item that clips, not on a layout above it, which would round it
    /// off again.
    function reach(item) {
        return movesAt(item) - footDrop(item.Window.window)
    }
    /// How far `item` moves to land on a whole device pixel of its window: its `Translate`'s y.
    function land(item) {
        return landOffset(item.Window.window, drawnY(item))
    }
    /// `y`, a place inside `parent`, landed on a whole device pixel of the window: for a place that is set rather than
    /// moved (a popup's).
    function landIn(parent, y) {
        return y + landOffset(parent.Window.window, drawnY(parent) + moved(parent) + y)
    }
    /// `item`'s height to its foot hung from the frame's foot, for an item whose foot the window's foot lays out: what
    /// a card kept inside `item` above its foot is clamped to, so a card held there hangs as the foot does.
    function hungFoot(item) {
        return item.height + footDrop(item.Window.window)
    }
    /// How far `popup`'s item (its background's parent) moves to hang from the frame's foot while Qt has pushed it up
    /// against the window's foot — kept inside the window's margins (`bottomMargin` 0 or more) and opened too low for
    /// the room under it: its `Translate`'s y. Anywhere else it stands where its seat put it, and this is 0. Qt's item
    /// for the popup holds no `pixelMove`, so `drawnY` does not read this move: a place the rule lands inside such a
    /// popup stands this share of a device pixel off a whole one. A card with such places is kept above the foot
    /// instead (`AppCard.keptAboveFoot`); a menu's rows are Qt's own list, which the rule does not place.
    function pushedHang(popup) {
        const at = popup.background !== null ? popup.background.parent : null
        const window = at !== null ? at.Window.window : null
        if (window === null || popup.bottomMargin < 0 || !popup.visible)
            return 0
        const pushed = Math.abs(drawnY(at) + at.height - (window.height - popup.bottomMargin)) < 1e-3
        return pushed ? footDrop(window) : 0
    }
}
