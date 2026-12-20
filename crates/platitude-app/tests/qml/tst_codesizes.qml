import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import platitude.ui.face
import "inked.js" as Inked

// A code ground at every step and weight a name or a command is set in, under names of every shape (デザイン規約
// §git 用語のコード表記): one with no letter under the baseline (`notes.txt`), one reaching the code face's extremes
// (`fly/jog`), a path with spaces, and names in every script the ground is measured on (`WordFace.codeGroundReach`) —
// in Japanese, with kanji past the basic plane and the tallest strokes, in Hangul, with an emoji, with the marks over
// a capital and under a `C` — each set in whatever face the code face falls back to for it. The ground holds the ink
// of each one over and under with air past the tallest and the deepest of all their ink, starts and ends where its
// kind of word says — a name behind its mark from the seat's head to half a gap past its last ink, a command half a
// gap off both ends of its advance — and stands at one height against the baseline whatever the name and whichever
// weight: what sets it is the face, the step and the word's use, never the letters of the name it is under.
// Twice the parts' reach each way: at a scale a grabbed picture holds the window's top-left share alone
// (rules-refs/app-ui.md「`grabImage(item)` は窓の絵を item の `x` / `y` で切るだけ」).
Control {
    id: root
    width: 3000
    height: 3600
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd
    // Dark, as the window's grounds are: the ink is read off the picture against it.
    background: Rectangle {
        color: Theme.bgBase
    }

    /// Names of every shape, and names in the scripts the ground is measured on besides (`WordFace.codeProbe`): what
    /// stands over and under the baseline is read off all of them, where along the line off the shapes.
    readonly property var shapes: ["notes.txt", "fly/jog", "日本語/ファイル.txt", "my notes/a b.txt"]
    readonly property var scripts: ["\u{2000B}\u9B31\u845B/\u4E8B", "\uD55C\uAD6D\uC5B4/ok", "\u{1F680}/ok",
                                    "\u00C9cran/\u00C5sa/\u00C7a\u011F"]
    readonly property var names: root.shapes.concat(root.scripts)
    readonly property var steps: [Theme.fontSm, Theme.fontMd, Theme.fontLg]
    readonly property var weights: [Font.Normal, Theme.fontWeightStrong]
    /// Every step and weight, each with every name.
    readonly property var samples: {
        const all = []
        for (const size of root.steps) {
            for (const weight of root.weights) {
                for (const name of root.names)
                    all.push({ size: size, weight: weight, name: name })
            }
        }
        return all
    }
    /// As `tst_codeground.clear`: how far the ink stands clear of the ground's top and foot at least.
    readonly property real clear: 0.5

    // A name behind its mark, a command, a worktree's or a file's run, and a button's word: one row per sample.
    Column {
        x: 10
        y: 10
        spacing: 6
        Repeater {
            id: rows
            model: root.samples
            Row {
                id: sample
                required property var modelData
                readonly property alias marked: markedChip
                readonly property alias bare: bareChip
                readonly property alias run: fileRun
                readonly property alias button: buttonChip
                spacing: 40
                CodeChip {
                    id: markedChip
                    spells: "name"
                    word: sample.modelData.name
                    mark: "branch"
                    size: sample.modelData.size
                    weight: sample.modelData.weight
                }
                CodeChip {
                    id: bareChip
                    spells: "command"
                    word: sample.modelData.name
                    size: sample.modelData.size
                    weight: sample.modelData.weight
                }
                NameRun {
                    id: fileRun
                    name: sample.modelData.name
                    kind: "file"
                    pixelSize: sample.modelData.size
                    weight: sample.modelData.weight
                }
                CodeChip {
                    id: buttonChip
                    spells: "command"
                    word: sample.modelData.name
                    size: sample.modelData.size
                    weight: sample.modelData.weight
                    use: "button"
                }
            }
        }
    }

    // Every character a ground holds (`WordFace.codeGroundReach`) at each step and weight, on one line in the code
    // face: its ink, read off the picture, is the most any name can draw there.
    Column {
        x: 10
        y: 1560
        spacing: 6
        Repeater {
            id: reaches
            model: root.steps.length * root.weights.length
            PlainTextLabel {
                required property int index
                readonly property int size: root.steps[Math.floor(index / root.weights.length)]
                readonly property int weight: root.weights[index % root.weights.length]
                text: WordFace.codeProbe + WordFace.groundProbe
                color: Theme.textPrimary
                font: WordFace.nameFont(size, weight)
            }
        }
    }

    /// The first item under `item` the test holds true of, or null.
    function find(item, holds) {
        for (const child of item.children) {
            if (holds(child))
                return child
            const found = root.find(child, holds)
            if (found !== null)
                return found
        }
        return null
    }
    function groundOf(item) {
        return root.find(item, child => child.wordBaseline !== undefined && child.visible)
    }
    /// `item`'s box in the root's coordinates.
    function box(item) {
        const at = item.mapToItem(root, Qt.point(0, 0))
        return { left: at.x, top: at.y, right: at.x + item.width, bottom: at.y + item.height }
    }
    /// As `tst_codeground.clearance`: how far the ink over `ground` stands clear of its top and its foot.
    function clearance(picture, ground) {
        // The picture's pixels per the item's: the window's scale (`QT_SCALE_FACTOR`, a screen at 150%). The picture
        // answers its width in the item's and its pixels in its own, and holds only as much of the window as the
        // item's own box takes in its pixels (QtTest copies that box out of the scaled window).
        const s = root.Window.window.devicePixelRatio
        const at = ground.mapToItem(root, Qt.point(0, 0))
        const left = Math.ceil((at.x + Theme.radiusSm) * s)
        const right = Math.floor((at.x + ground.width - Theme.radiusSm) * s)
        const rows = []
        for (let y = Math.floor((at.y - 1) * s); y < Math.ceil((at.y + ground.height + 1) * s); y++) {
            let darkest = 255
            let brightest = 0
            for (let x = left; x < right; x++) {
                const value = Math.max(picture.red(x, y), picture.green(x, y), picture.blue(x, y))
                darkest = Math.min(darkest, value)
                brightest = Math.max(brightest, value)
            }
            rows.push({ y: y, lift: brightest - darkest })
        }
        const full = Math.max(...rows.map(row => row.lift))
        const inked = rows.filter(row => row.lift > full / 10)
        const first = inked[0]
        const last = inked[inked.length - 1]
        return { over: (first.y + 1 - first.lift / full) / s - at.y,
                 under: at.y + ground.height - (last.y + last.lift / full) / s }
    }
    /// How far `label`'s ink reaches over its baseline and under it, read off `picture` as `clearance` reads a row:
    /// the first and the last rows with ink count by how much of them it covers.
    function inkReach(picture, label) {
        const s = root.Window.window.devicePixelRatio
        const at = label.mapToItem(root, Qt.point(0, 0))
        const rows = []
        for (let y = Math.floor((at.y - 4) * s); y < Math.ceil((at.y + label.height + 4) * s); y++) {
            let darkest = 255
            let brightest = 0
            for (let x = Math.floor(at.x * s); x < Math.ceil((at.x + label.width) * s); x++) {
                const value = Math.max(picture.red(x, y), picture.green(x, y), picture.blue(x, y))
                darkest = Math.min(darkest, value)
                brightest = Math.max(brightest, value)
            }
            rows.push({ y: y, lift: brightest - darkest })
        }
        const full = Math.max(...rows.map(row => row.lift))
        const inked = rows.filter(row => row.lift > full / 10)
        const first = inked[0]
        const last = inked[inked.length - 1]
        const baseline = at.y + label.baselineOffset
        return { over: baseline - (first.y + 1 - first.lift / full) / s,
                 under: (last.y + last.lift / full) / s - baseline }
    }
    /// Where the name's ink ends over `ground`, in the root's x, read from past the ground's end (`Inked.endOver`).
    function inkEnd(picture, ground) {
        return Inked.endOver(picture, root.Window.window.devicePixelRatio, root.box(ground), ground.color, Theme.bgBase)
    }
    /// What a sample's part says of itself in a message.
    function said(part, data) {
        return part + " " + data.name + " at " + data.size + "px" + (data.weight === Font.Normal ? "" : " strong")
    }

    TestCase {
        name: "CodeSizes"
        when: windowShown

        function initTestCase() {
            tryVerify(() => rows.count === root.samples.length
                            && rows.itemAt(rows.count - 1).run.width > 0
                            && rows.itemAt(rows.count - 1).marked.width > 0)
        }

        /// Every ground holds its name's ink over and under, at every step, weight and use, for a name in every
        /// script it is measured on (`WordFace.codeGroundReach`): half a pixel clear of its top and its foot at
        /// least, a short foot's descenders too (`CodeGround.footAir`) — `fly/jog`'s, on a 12px button's ground, stood
        /// on its edge where the foot was taken off the step.
        function test_the_ground_holds_every_names_ink() {
            const picture = grabImage(root)
            for (let i = 0; i < rows.count; i++) {
                const sample = rows.itemAt(i)
                for (const [part, what] of [[sample.marked, "a chip"], [sample.bare, "a command's chip"],
                                            [sample.run, "a file's run"], [sample.button, "a button's word"]]) {
                    const ground = root.groundOf(part)
                    const air = root.clearance(picture, ground)
                    const named = root.said(what, sample.modelData)
                    verify(air.over >= root.clear, named + ": clear of the ground's top, " + air.over.toFixed(2))
                    verify(air.under >= root.clear, named + ": clear of the ground's foot, " + air.under.toFixed(2))
                }
            }
        }

        /// The ground stands its air past the most ink any name can draw at its step, in either weight — every
        /// character it holds, drawn on one line (`reaches`): a strong name's ground stands where a plain one's does
        /// (`WordFace.codeInkReach`) — whatever name it is under: a quarter of a gap over the tallest,
        /// its foot's under the deepest (`CodeGround.footAir`), half a pixel clear at least and a pixel and a half
        /// past the air at most — the half a pixel either edge is rounded by, and the share of a pixel a
        /// rasteriser's box holds past the ink it draws (`WordFace.codeStepReach`). A ground two pixels off, or held
        /// to the letters of the name it is under, is caught here where the clearances above can still pass.
        function test_the_ground_stands_its_air_past_the_ink() {
            const picture = grabImage(root)
            for (let i = 0; i < rows.count; i++) {
                const sample = rows.itemAt(i)
                const step = root.steps.indexOf(sample.modelData.size) * root.weights.length
                const inks = root.weights.map((_, k) => root.inkReach(picture, reaches.itemAt(step + k)))
                const most = { over: Math.max(...inks.map(ink => ink.over)),
                               under: Math.max(...inks.map(ink => ink.under)) }
                for (const part of ["marked", "bare", "run", "button"]) {
                    const ground = root.groundOf(sample[part])
                    const baseline = ground.parent.mapToItem(root, Qt.point(0, ground.wordBaseline)).y
                    const top = ground.mapToItem(root, Qt.point(0, 0)).y
                    const over = baseline - top - most.over
                    const under = top + ground.height - baseline - most.under
                    const said = root.said(part, sample.modelData)
                    verify(over >= root.clear && over < Theme.spaceXs / 4 + 1.5,
                           said + ": the air over the most ink at its step, " + over.toFixed(2))
                    verify(under >= root.clear && under < ground.footAir + 1.5,
                           said + ": the air under the most ink at its step, " + under.toFixed(2))
                }
            }
        }

        /// A ground stands at one height against its word's baseline at a step and a use, whatever the name and
        /// whichever weight: the letters of the name never move it, so a name changing under it leaves the ground where
        /// it was, and a strong name's stands level with a plain one's beside it.
        function test_the_ground_stands_still_whatever_the_name() {
            const reach = part => {
                const ground = root.groundOf(part)
                const baseline = ground.parent.mapToItem(root, Qt.point(0, ground.wordBaseline)).y
                const top = ground.mapToItem(root, Qt.point(0, 0)).y
                return { over: baseline - top, height: ground.height }
            }
            // A step's rows: its plain names, then its strong ones.
            const step = root.names.length * root.weights.length
            for (let i = 0; i < rows.count; i += step) {
                const first = rows.itemAt(i)
                for (let j = 1; j < step; j++) {
                    const other = rows.itemAt(i + j)
                    for (const part of ["marked", "bare", "run", "button"]) {
                        const named = root.said(part, other.modelData)
                        compare(reach(other[part]).over, reach(first[part]).over, named + ": the top off the baseline")
                        compare(reach(other[part]).height, reach(first[part]).height, named + ": the height")
                    }
                }
            }
        }

        /// A chip and a name's run stand their word on the code face's own line at their step, whatever the name
        /// holds: as tall, the baseline as far down, for a Japanese name as for a Latin one — a row standing them by
        /// their tops stands their words and grounds level (`CodeChip.lineHeight`, `NameRun.lineHeight`). As tall as
        /// their words, a Japanese name's chip stood 2px lower at 12px.
        function test_a_chip_s_line_is_the_same_whatever_its_name() {
            for (let i = 0; i < rows.count; i += root.names.length) {
                const first = rows.itemAt(i)
                for (let j = 1; j < root.names.length; j++) {
                    const other = rows.itemAt(i + j)
                    for (const part of ["marked", "bare", "run", "button"]) {
                        const named = root.said(part, other.modelData)
                        compare(other[part].implicitHeight, first[part].implicitHeight,
                                named + ": as tall as " + first.modelData.name)
                        compare(other[part].baselineOffset, first[part].baselineOffset,
                                named + ": its baseline where " + first.modelData.name + "'s is")
                    }
                }
            }
        }

        /// The word's use sets the ground's shape (`CodeGround.use`): a name on a line of its own (a file's run) stands
        /// on the ground a button's word stands on, at every step and weight — the top a word among words (a chip) has,
        /// and the foot short of it, as most names have no letter under the baseline.
        function test_a_name_alone_stands_as_a_buttons_word() {
            const reach = part => {
                const ground = root.groundOf(part)
                const baseline = ground.parent.mapToItem(root, Qt.point(0, ground.wordBaseline)).y
                return { over: baseline - ground.mapToItem(root, Qt.point(0, 0)).y, height: ground.height }
            }
            for (let i = 0; i < rows.count; i++) {
                const sample = rows.itemAt(i)
                const named = root.said("a file's run", sample.modelData)
                compare(root.groundOf(sample.run).use, "alone", named + ": a name alone")
                compare(reach(sample.run).over, reach(sample.button).over, named + ": the top off the baseline")
                compare(reach(sample.run).height, reach(sample.button).height, named + ": the height")
                compare(reach(sample.run).over, reach(sample.marked).over, named + ": the top a word among words has")
                verify(reach(sample.run).height < reach(sample.marked).height,
                       named + ": a foot short of a word among words'")
            }
        }

        /// A name behind its mark: its ground from the head of the mark's seat — the mark's ink the seat's air in from
        /// it at least — to half a gap past the name's last ink as drawn.
        function test_a_name_behind_its_mark_grounds_from_its_seat_to_its_ink() {
            const picture = grabImage(root)
            for (let i = 0; i < rows.count; i++) {
                const sample = rows.itemAt(i)
                if (!root.shapes.includes(sample.modelData.name))
                    continue
                for (const [part, what] of [[sample.marked, "a chip"], [sample.run, "a file's run"]]) {
                    const named = root.said(what, sample.modelData)
                    const ground = root.groundOf(part)
                    const mark = root.find(part, child => child.inkLeft !== undefined && child.visible)
                    const g = root.box(ground)
                    compare(g.left, root.box(mark).left, named + ": the ground from the seat's head")
                    const before = mark.mapToItem(root, Qt.point(mark.inkLeft, 0)).x - g.left
                    const seat = MarkSeat.air * sample.modelData.size
                    verify(before >= seat - 1, named + ": the seat's air before the mark, " + before.toFixed(2))
                    const after = g.right - root.inkEnd(picture, ground)
                    fuzzyCompare(after, Theme.spaceXs / 2, Inked.stray(root.Window.window.devicePixelRatio, 0.4),
                                 named + ": half a gap after the name's ink")
                }
            }
        }

        /// A command's chip: half a gap off either end of the word's advance, the word where it would stand bare.
        function test_a_commands_ground_hangs_half_a_gap_off_its_word() {
            for (let i = 0; i < rows.count; i++) {
                const sample = rows.itemAt(i)
                const chip = sample.bare
                const named = root.said("a command's chip", sample.modelData)
                const word = root.find(chip, child => child.text === chip.word && child.paintedWidth !== undefined)
                const w = root.box(word)
                const g = root.box(root.groundOf(chip))
                compare(w.left, root.box(chip).left, named + ": the word at the chip's head")
                fuzzyCompare(g.left, w.left - Theme.spaceXs / 2, 0.01, named + ": half a gap before the word")
                fuzzyCompare(g.right, w.left + word.paintedWidth + Theme.spaceXs / 2, 0.01,
                             named + ": half a gap past its advance")
            }
        }
    }
}
