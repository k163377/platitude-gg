pragma ComponentBehavior: Bound

import QtQuick
import platitude.ui

// Lanes viewport of one commit-graph row: one canvas, slid sideways as the graph column scrolls.
//
// A pixel matrix of this cell cannot be taken off `--preset conflict`: the worktree row's arrival splits the picture
// into two (the graph walks a beat behind the status, so the picture with the row and the one without are both right).
Item {
    id: laneCell

    /// The list's sideways offset and the lanes' full width, handed in so the cell needs no view.
    required property real xOffset
    required property real fullWidth
    /// This row's lane segments (`{kind, lane, color, dashed}` — `encode::Lanes`).
    required property var geometry
    required property int nodeLane
    /// The `Co-authored-by` records (`{name, email, face}`); the first one badges the node.
    required property var coAuthors
    required property int avatar
    /// A picture this author was given, or empty for the generated pattern.
    required property string avatarUrl
    required property bool isWip
    required property string stashRef
    /// The search passed this row over: its lanes, its marks and its face all go down.
    required property bool dimmed
    /// The discard log's entry would bring this row back: its mark is ringed dashed, as the uncommitted row's is — in the
    /// graph a dashed ring is "not in the history yet" (`platitude_core::discards`). User decision — ask before
    /// changing.
    property bool provisional: false
    /// What lies under the ink at the column's edge, washes folded in — where it all sinks (`LaneDissolve`).
    required property color ground

    /// Identicon code of the first co-author, or 0 when nobody is credited.
    readonly property int mateFace: laneCell.coAuthors.length === 0 ? 0 : laneCell.coAuthors[0].face
    /// The node's centre and the co-author badge's — one set for the punch and the ink. GraphColumnMetrics.graphColWMin
    /// and `revealLane` mirror this geometry: move one, move all.
    readonly property real nodeMidX: Metrics.laneInset + laneCell.nodeLane * Metrics.laneW + Metrics.laneW / 2
    readonly property point badgeCentre: Qt.point(laneCell.nodeMidX + Metrics.nodeIcon / 2 - 2 * Theme.borderWidth,
                                                  Theme.graphRowHeight / 2 + Metrics.nodeIcon / 2)

    onGeometryChanged: ink.requestPaint()
    onNodeLaneChanged: laneCell.repaintNode()
    onCoAuthorsChanged: laneCell.repaintNode()
    onDimmedChanged: laneCell.repaintNode()
    onProvisionalChanged: laneCell.repaintNode()
    onAvatarChanged: ink.requestPaint()
    // An assigned picture changes no history, so this role moves on rows that are otherwise untouched.
    onAvatarUrlChanged: laneCell.loadFace()
    // A rebuild writes a different row over the same delegate (`GraphModel::splice_notified`): without these two the
    // previous row's node mark stays.
    onIsWipChanged: laneCell.repaintNode()
    onStashRefChanged: laneCell.repaintNode()
    // Both repaint the one canvas; the two names say what the caller changed.
    function repaintLanes() {
        ink.requestPaint()
    }
    function repaintNode() {
        ink.requestPaint()
    }
    /// How wide the canvas is drawn: the visible column, or `fullWidth` while the lanes are sent sideways (the pan
    /// slides the canvas, so it must already hold what slides in). A canvas is an image its own size, so full width on
    /// every row costs the working set (ci/baseline/code-costs-windows-x64.md §メモリの形). Binding-safe: it reads only
    /// properties and its argument.
    function inkWidth(box) {
        return laneCell.xOffset > 0 ? laneCell.fullWidth : Math.min(laneCell.fullWidth, box)
    }

    /// Reads the face again: on `avatarUrl` moving and on reuse (called from the delegate root, `GraphRowDelegate`'s
    /// `ListView.onReused`, the attached `ListView` living only there). An assigned picture is a change git does not
    /// know, so no refresh brings it.
    function loadFace() {
        if (laneCell.avatarUrl !== "")
            ink.loadImage(laneCell.avatarUrl)
        ink.requestPaint()
    }
    Component.onCompleted: laneCell.loadFace()

    // The ink's clipper, `spaceSm` past the column to where the message tick stands, the whole strip the dissolve covers
    // (`LaneDissolve`). Lanes and faces reach it alike: the edge is the dissolve's, laid over the
    // canvas, so nothing inside the paint depends on where the column ends: a `ctx.clip()` reading `xOffset` stays at
    // the old place while the canvas slides undrawn, and cuts only the lanes short (`tst_laneedge`). One canvas, not
    // two — each is an image plus a texture on every row, and the order never changes (lanes, the row's mark, faces).
    // The badge's punch-out (`destination-out`) is one stroke on the faces' side that takes lanes and face alike.
    // Not `Shape` (rejected): it has no punch, and a disc in the ground colour standing in for one breaks on the chosen
    // row's highlight. Redrawing the lanes as shapes means redesigning the marks without the punch first. Cut sideways
    // only (`SideClip`): the lanes run from row to row, and a clipper cut at the row's edges drops a seam's pixel.
    SideClip {
        width: parent.width + Theme.spaceSm
        height: parent.height
        InkCanvas {
            id: ink
            x: -laneCell.xOffset
            width: laneCell.inkWidth(parent.width)
            height: parent.height
            // Resizing a canvas scales what it holds; Qt repaints only a visible one, and a row in the reuse pool is
            // not — it would come back stretched.
            onWidthChanged: requestPaint()
            onHeightChanged: requestPaint()
            // `loadImage` is asynchronous: paint again once the face arrives.
            onImageLoaded: requestPaint()
            /// The ring the uncommitted row's mark is, at the lanes' weight and dash: also what rings a mark the
            /// discard log's entry would bring back. `centre` is a point of the canvas, as in `face`.
            function dashedRing(ctx, centre, radius) {
                ctx.strokeStyle = Theme.textSecondary
                ctx.lineWidth = Metrics.laneStroke
                ctx.setLineDash(Metrics.laneDash)
                ctx.beginPath()
                ctx.arc(centre.x, centre.y, radius, 0, 2 * Math.PI)
                ctx.stroke()
                ctx.setLineDash([])
            }
            /// One round face — the assigned picture, or the generated identicon (5x5, mirrored). Shared by the node
            /// and the badge so the two cannot drift apart. `ringed` puts it inside the dashed ring the uncommitted
            /// row's mark is (`dashedRing`, where the WIP row draws it), a hair clear of it, in place of its rim: a
            /// ring drawn on the rim falls half on the face and blurs into a light picture's edge.
            ///
            /// `centre` is a point of the canvas, taken whole and handed on whole; the 2D context is where it is
            /// read as an x and a y.
            function face(ctx, centre, outer, code, url, ringed) {
                const radius = ringed === true ? outer - 2 * Theme.borderWidth - Metrics.laneStroke / 2 : outer
                ctx.save()
                ctx.beginPath()
                ctx.arc(centre.x, centre.y, radius, 0, 2 * Math.PI)
                ctx.clip()
                if (url !== "") {
                    if (ink.isImageLoaded(url)) {
                        ctx.drawImage(url, centre.x - radius, centre.y - radius, 2 * radius, 2 * radius)
                    }
                } else {
                    ctx.fillStyle = Theme.bgElevated
                    ctx.fillRect(centre.x - radius, centre.y - radius, 2 * radius, 2 * radius)
                    ctx.fillStyle = Theme.graphLane[(code >> 15) & 0x7]
                    const inner = 2 * radius * Metrics.identiconFill
                    const cell = inner / 5
                    const ox = centre.x - inner / 2
                    const oy = centre.y - inner / 2
                    for (let row = 0; row < 5; row++) {
                        for (let col = 0; col < 3; col++) {
                            if ((code >> (row * 3 + col)) & 1) {
                                ctx.fillRect(ox + col * cell, oy + row * cell, cell + 0.5, cell + 0.5)
                                if (col < 2)
                                    ctx.fillRect(ox + (4 - col) * cell, oy + row * cell, cell + 0.5, cell + 0.5)
                            }
                        }
                    }
                }
                ctx.restore()
                if (ringed === true) {
                    ink.dashedRing(ctx, centre, outer - Theme.borderWidth)
                    return
                }
                ctx.strokeStyle = Theme.borderStrong
                ctx.lineWidth = Theme.borderWidth
                ctx.beginPath()
                ctx.arc(centre.x, centre.y, radius, 0, 2 * Math.PI)
                ctx.stroke()
            }
            onPaint: {
                const ctx = getContext("2d")
                ctx.clearRect(0, 0, width, height)
                // ---- the lanes and their marks ----
                ctx.save()
                ctx.lineWidth = Metrics.laneStroke
                // Lanes dim per row (`GraphRowDelegate.dimmed`). Set on every paint: the 2D context lives across paints
                // and a reused cell walks rows, so it carries the last row's alpha (nets: `tst_lanedim`,
                // `find-scroll`).
                ctx.globalAlpha = laneCell.dimmed ? Metrics.dimFade : 1
                const laneCount = Theme.graphLane.length
                const cx = function (l) { return Metrics.laneInset + l * Metrics.laneW + Metrics.laneW / 2 }
                const midY = height / 2
                const nodeX = laneCell.nodeMidX
                // Dashed is the WIP leash. A dashed lane out of a node starts on a gap: the row below starts its lane
                // on a dash, and a dash each side of the seam reads as one stroke — between two marks a row apart, all
                // there is to see of the lane.
                for (const seg of laneCell.geometry) {
                    const x = cx(seg.lane)
                    ctx.strokeStyle = Theme.graphLane[seg.color % laneCount]
                    ctx.setLineDash(seg.dashed ? Metrics.laneDash : [])
                    ctx.lineDashOffset = seg.dashed && seg.kind === "out" ? Metrics.laneDash[0] : 0
                    ctx.beginPath()
                    if (seg.kind === "through") {
                        ctx.moveTo(x, 0)
                        ctx.lineTo(x, height)
                    } else if (seg.kind === "into") {
                        ctx.moveTo(x, 0)
                        ctx.bezierCurveTo(x, midY * 0.66, nodeX, midY * 0.34, nodeX, midY)
                    } else {
                        ctx.moveTo(nodeX, midY)
                        ctx.bezierCurveTo(nodeX, height - midY * 0.34, x, height - midY * 0.66, x, height)
                    }
                    ctx.stroke()
                }
                ctx.setLineDash([])
                ctx.lineDashOffset = 0
                // The node's centre, built once a paint: every ring and face standing on the node is handed this one.
                const node = Qt.point(nodeX, midY)
                // The WIP row: a dashed, empty node, at the lanes' alpha.
                const r = Metrics.nodeIcon / 2
                if (laneCell.isWip) {
                    ink.dashedRing(ctx, node, r - 1)
                    // Restore before returning: the context outlives the paint, and a kept save hands this alpha to
                    // the next row painted here.
                    ctx.restore()
                    return
                }
                // Stash rows: NavIcon "stash" (the STASHES section's box) on its 16-grid, centred on the node (its
                // middle is 8.5 of the grid). No ring: a dashed ring round it doubles the leash's dash and reads badly.
                // The footprint is cleared first so the dashed leash comes out from under the box.
                if (laneCell.stashRef !== "") {
                    const s = Metrics.nodeIcon / 16
                    const gx = nodeX - 8 * s
                    const gy = midY - 8.5 * s
                    ctx.clearRect(gx + 3 * s, gy + 4 * s, 10 * s, 9 * s)
                    ctx.strokeStyle = Theme.textSecondary
                    ctx.lineWidth = Metrics.iconStroke
                    ctx.strokeRect(gx + 3 * s, gy + 4 * s, 10 * s, 3 * s)
                    ctx.strokeRect(gx + 4 * s, gy + 7 * s, 8 * s, 6 * s)
                    ctx.beginPath()
                    ctx.moveTo(gx + 6.5 * s, gy + 9.5 * s)
                    ctx.lineTo(gx + 9.5 * s, gy + 9.5 * s)
                    ctx.stroke()
                    // A stash the discard log would bring back wears the ring a stash has none of.
                    if (laneCell.provisional)
                        ink.dashedRing(ctx, node, r - 1)
                    // Restore before returning, as above.
                    ctx.restore()
                    return
                }
                // ---- the faces ----
                ctx.restore()
                // Saved like the lanes' half, so this row's alpha and composite do not carry over.
                ctx.save()
                // The author's face; on a shared commit it steps up-left by a border and the first co-author badges the
                // lower right in `iconSm` (規約 §co-author の表示). Only the first: the faces fanned out sideways covered
                // the subject column.
                const shared = laneCell.mateFace !== 0
                const author = shared ? Qt.point(node.x - Theme.borderWidth, node.y - Theme.borderWidth) : node
                // Dimmed darker, not see-through: the disc is punched out of the lanes first, or they would run across
                // the face.
                if (laneCell.dimmed) {
                    ctx.globalCompositeOperation = "destination-out"
                    ctx.beginPath()
                    ctx.arc(author.x, author.y, r + Theme.borderWidth / 2, 0, 2 * Math.PI)
                    ctx.fill()
                    ctx.globalCompositeOperation = "source-over"
                    ctx.globalAlpha = Metrics.dimFade
                }
                ink.face(ctx, author, r, laneCell.avatar, laneCell.avatarUrl, laneCell.provisional)
                if (shared) {
                    const br = Theme.iconSm / 2
                    const badge = laneCell.badgeCentre
                    // Punched out of the face and lanes beneath, at full alpha even on a dimmed row — a dimmed eraser
                    // leaves the author's face showing through the badge.
                    ctx.save()
                    ctx.globalAlpha = 1
                    ctx.globalCompositeOperation = "destination-out"
                    ctx.beginPath()
                    ctx.arc(badge.x, badge.y, br + Theme.borderWidth, 0, 2 * Math.PI)
                    ctx.fill()
                    ctx.restore()
                    ink.face(ctx, badge, br, laneCell.mateFace, "")
                }
                ctx.restore()
            }
        }
    }
    // Over the clipper's strip past the column, which is where it stands still while the canvas slides.
    LaneDissolve {
        x: laneCell.width
        height: parent.height
        ground: laneCell.ground
    }
}
