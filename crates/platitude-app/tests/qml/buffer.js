.pragma library

// A canvas's own buffer, read at the places its drawing is laid out at. The buffer holds the window's pixels, `scale`
// of them to one of the canvas's (the window's `devicePixelRatio`), and `getImageData` counts by them: read at the
// canvas's own numbers, the picture of a window at a scale answers for other places than the ones meant.

/// The alpha of the pixel that holds `x`, `y`.
function alphaAt(ink, scale, x, y) {
    return ink.getContext("2d").getImageData(Math.floor(x * scale), Math.floor(y * scale), 1, 1).data[3]
}

/// The pixels that lie whole in a box of the canvas ({ left, top, right, bottom }): `left` and `top` the first one's
/// place in the buffer, `w` and `h` how many stand each way, and `data` their channels, row by row.
function pixelsIn(ink, scale, box) {
    const left = Math.ceil(box.left * scale)
    const top = Math.ceil(box.top * scale)
    const w = Math.floor(box.right * scale) - left
    const h = Math.floor(box.bottom * scale) - top
    return { "left": left, "top": top, "w": w, "h": h,
             "data": w > 0 && h > 0 ? ink.getContext("2d").getImageData(left, top, w, h).data : [] }
}
