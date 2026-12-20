import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import "chips.js" as Chips

// A graph chip's frame holds its name's ink (`RefChip.inkTop`), plain and strong (a HEAD's), for names in every script
// a name's ink is measured on (`WordFace.codeProbe`) — each in whatever face the chip's face falls back to for it:
// no ink on the frame's border or past it. The chip's first line stands its Latin letters' ink in the middle of the
// line box; a kanji rises over them (Noto Sans CJK JP on Ubuntu: to the row under the top border), and one more pixel
// would put it on the border. Read off the picture: each border row is one colour along its straight run, the rows
// past the frame the page's.
// Twice the parts' reach each way: at a scale a grabbed picture holds the window's top-left share alone
// (rules-refs/app-ui.md「`grabImage(item)` は窓の絵を item の `x` / `y` で切るだけ」).
Control {
    id: root
    width: 1400
    height: 1400
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd
    background: Rectangle {
        color: Theme.bgBase
    }

    readonly property var names: ["fly/jog", "notes", "日本語/鬱葛", "ファイル", "한국어",
                                  "\u{1F680}ok", "\u{2000B}事"]

    Column {
        x: 20
        y: 20
        spacing: 10
        Repeater {
            id: chips
            model: root.names.length * 2
            RefChip {
                required property int index
                readonly property string name: root.names[index % root.names.length]
                readonly property bool strong: index >= root.names.length
                records: [Chips.chip("branch", name, { "isHead": strong })]
            }
        }
    }

    /// How many pixels of the picture's row `y` from `left` to `right` stand off the row's most common colour by more
    /// than a little, channel by channel: the border's colour and the name's are both light, a few steps apart in
    /// brightness alone.
    function strays(picture, y, left, right) {
        const colour = x => [picture.red(x, y), picture.green(x, y), picture.blue(x, y)]
        const counts = {}
        for (let x = left; x < right; x++) {
            const key = colour(x).join(",")
            counts[key] = (counts[key] || 0) + 1
        }
        const common = Object.keys(counts).reduce((a, b) => counts[a] >= counts[b] ? a : b).split(",").map(Number)
        let off = 0
        for (let x = left; x < right; x++) {
            const [r, g, b] = colour(x)
            if (Math.abs(r - common[0]) + Math.abs(g - common[1]) + Math.abs(b - common[2]) > 12)
                off++
        }
        return off
    }

    TestCase {
        name: "ChipInk"
        when: windowShown

        function test_the_frame_holds_every_names_ink() {
            tryVerify(() => chips.count === root.names.length * 2 && chips.itemAt(chips.count - 1).width > 0)
            const picture = grabImage(root)
            // The picture's pixels per the item's: the window's scale (`QT_SCALE_FACTOR`, a screen at 150%). The
            // picture answers its width in the item's and its pixels in its own, and holds only as much of the window
            // as the item's own box takes in its pixels (QtTest copies that box out of the scaled window).
            const s = root.Window.window.devicePixelRatio
            for (let i = 0; i < chips.count; i++) {
                const chip = chips.itemAt(i)
                const at = chip.mapToItem(root, Qt.point(0, 0))
                const top = Math.round(at.y)
                const bottom = Math.round(at.y + chip.height) - 1
                // The straight run of the frame's top and bottom, clear of its rounded corners.
                const left = Math.ceil((at.x + Theme.radiusSm + 1) * s)
                const right = Math.floor((at.x + chip.width - Theme.radiusSm - 1) * s)
                const what = chip.name + (chip.strong ? " (strong)" : "")
                for (const [y, where] of [[top - 2, "over the frame"], [top - 1, "over the frame"],
                                          [top, "on its top border"], [bottom, "on its bottom border"],
                                          [bottom + 1, "under the frame"], [bottom + 2, "under the frame"]]) {
                    // Each of the item's rows, as many of the picture's as it takes.
                    for (let row = Math.floor(y * s); row < Math.ceil((y + 1) * s); row++)
                        compare(root.strays(picture, row, left, right), 0, what + ": no ink " + where)
                }
            }
        }
    }
}
