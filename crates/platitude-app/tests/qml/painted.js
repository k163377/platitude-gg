.pragma library

// What the screen shows, read off the item that paints it rather than off the property meant to drive it: a label
// left on a colour of its own passes a test of the property.

/// The label inside `item` that paints `words`, or null.
function labelSaying(item, words) {
    for (const child of item.children) {
        if (child.text === words && child.color !== undefined)
            return child
        const found = labelSaying(child, words)
        if (found !== null)
            return found
    }
    return null
}

/// The first item under `item`, depth first, that `holds` is true of, or null.
function itemUnder(item, holds) {
    for (const child of item.children) {
        if (holds(child))
            return child
        const found = itemUnder(child, holds)
        if (found !== null)
            return found
    }
    return null
}

/// The colour `words` are painted in inside `item`; undefined where nothing paints them.
function inkOf(item, words) {
    const label = labelSaying(item, words)
    return label === null ? undefined : label.color
}

/// The colour `words` are painted in on screen inside `item`, passing over hidden labels that hold the same words — a
/// button measures its words with hidden copies of them (`ActionButtonLabel`), found before the one it shows.
/// `inkOf` reads a row whether or not its menu stands; this reads only what is drawn now.
function shownInkOf(item, words) {
    const label = itemUnder(item, child => child.text === words && child.color !== undefined && child.visible)
    return label === null ? undefined : label.color
}
