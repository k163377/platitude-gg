.pragma library

// Where a name's ink ends, read off a picture a test grabbed: from past the end of the ground the name stands on, back
// into it, so ink the ground leaves out reads where it stands. Read from the ground's own last column, ink there would
// stand in for the ground's colour, and a name past its ground's end would read as one inside it.

/// The x where the ink over a ground ends, in the coordinates of the item `picture` was grabbed of, or NaN when none
/// is there. `box` is the ground's box ({ left, top, right, bottom }) and `band` the rows to read ({ top, bottom }),
/// both in that item's coordinates — within the ground's rows alone: a band past them holds a neighbour's ink, not
/// this name's (ink over or under the ground is the rows' readers'); `wash` is the ground's colour and `window` the
/// colour it stands on; `scale` the picture's pixels per the item's (the window's `devicePixelRatio`: a picture
/// answers its width in the item's and holds its pixels in its own). Back from the first column wholly past the
/// ground's end, column by column, to the last whose brightest pixel stands over both the wash laid on the window and
/// the window — a name is lighter than either, while the ground's edges and corners and the window past it are no
/// lighter than the wash — that column counted by how much of it the ink covers. A neighbour's ground laid over this
/// one is lighter than the wash too, and reads as ink: a test stands its grounds apart.
function endOver(picture, scale, box, wash, window, band) {
    const rows = band === undefined ? box : band
    const laid = 255 * (wash.a * wash.r + (1 - wash.a) * window.r)
    const ground = Math.max(laid, 255 * window.r)
    const top = Math.round(Math.max(rows.top, box.top) * scale)
    const bottom = Math.round(Math.min(rows.bottom, box.bottom) * scale)
    const from = Math.ceil(box.right * scale)
    const columns = []
    for (let x = from; x > from - 24 * scale; x--) {
        let brightest = 0
        for (let y = top; y < bottom; y++)
            brightest = Math.max(brightest, picture.red(x, y))
        columns.push([x, brightest])
    }
    const peak = Math.max(...columns.map(column => column[1]))
    for (const [x, brightest] of columns) {
        if (brightest > ground + 2)
            return (x + (brightest - ground) / (peak - ground)) / scale
    }
    return NaN
}

/// How far an end read off a picture (`endOver`) may stand from where the layout puts it: `own` where the picture's
/// pixels are the layout's, and a pixel of the picture at another `scale`, whose pixels a glyph is rounded to while the
/// layout keeps its own.
function stray(scale, own) {
    return scale === 1 ? own : Math.max(own, 1 / scale)
}
