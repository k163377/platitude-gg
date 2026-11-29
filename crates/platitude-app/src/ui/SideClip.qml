import QtQuick

/// Cuts what it holds at its left and right edges only — the clipper of a row that is stacked with others down a view
/// and draws across the seams between them: the graph's lanes (`GraphLaneCell`, `GraphTailFooter`) and the diff's
/// washes (`DiffLineCell`). What it holds lays out against this item's box, as against a clipping item of its size.
///
/// A plain `clip: true` cuts at the top and the bottom too, and on every RHI backend (Direct3D, Metal, OpenGL, Vulkan)
/// a rectangular clip is a scissor whose edges Qt rounds from a float matrix (`qRound` in qtdeclarative's
/// `Renderer::updateClipState`). With a seam on a share of a device pixel — the first row lands on a whole one
/// (`AppListView`), and a row whose height is not a whole number of device pixels at the window's scale puts the seams
/// below it off one — the seam's pixel is one row's (the lower one's under
/// D3D's top-left rule), and the rounding drops it from that row's scissor at some seams and not others: a one-pixel
/// cut across everything that runs from row to row. The clipper here reaches a device pixel past the top and the
/// bottom, so the seam's pixel is always inside it. The software renderer rounds a clip's own box and its translation
/// to whole pixels apart (`QSGSoftwareRenderableNodeUpdater::visit(QSGClipNode *)`), so rows a whole number of pixels
/// apart are cut where they meet: no headless picture shows the cut.
///
/// Only for what draws inside its own box: what it holds and draws past the top or the bottom shows there, a device
/// pixel deep.
Item {
    id: side

    /// What is cut, laid out against this item's box.
    default property alias content: held.data
    /// One device pixel, in logical pixels: how far the clipper reaches past the top and the bottom. Any reach above
    /// the rounding's float noise keeps the seam's pixel, so a ratio read before a change of scale still does.
    readonly property real reach: 1 / side.Screen.devicePixelRatio

    Item {
        y: -side.reach
        width: side.width
        height: side.height + 2 * side.reach
        clip: true
        Item {
            id: held
            y: side.reach
            width: side.width
            height: side.height
        }
    }
}
