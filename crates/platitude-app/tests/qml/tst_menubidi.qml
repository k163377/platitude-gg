import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import platitude.ui.face

// A menu row naming something written right to left (`AppMenuItem.refSentence`): still the window's English, read from
// the left — the name behind its mark where the sentence seats it, the words after it to its right, whatever letter the
// name or the row opens with —, every name's letters on its ground, and one cut in the middle with its mark where its
// `…` was laid out. Read off the picture: the letters are Qt's own layout's, the ground and the mark worked out apart
// from them.
// Twice the parts' reach each way: at a scale a grabbed picture holds the window's top-left share alone
// (rules-refs/app-ui.md「`grabImage(item)` は窓の絵を item の `x` / `y` で切るだけ」).
Control {
    id: root
    width: 1400
    height: 1000
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd
    background: Rectangle {
        color: Theme.bgBase
    }

    readonly property string hebrew: "תיקון-ממשק"
    readonly property string figures: "תיקון-2026-12-15"
    readonly property string arabic: "تطوير/إضافة-مرحلة"
    readonly property string inside: "feature/תיקון"
    readonly property string long: "fix/תיקון-הממשק-הראשי-של-המערכת-החדשה-1234"
    readonly property var rows: [
        { tag: "the rebase row, the name first", sentence: "%1 onto it", name: root.hebrew },
        { tag: "a name of figures", sentence: "%1 onto it", name: root.figures },
        { tag: "Arabic", sentence: "%1 onto it", name: root.arabic },
        { tag: "Hebrew inside a name", sentence: "%1 onto it", name: root.inside },
        { tag: "the words first", sentence: "Rebase %1 onto it", name: root.hebrew },
        { tag: "two such names", sentence: "%1 from %2", name: root.hebrew, second: root.figures },
        { tag: "the name last", sentence: "Merge %1", name: root.figures },
    ]

    Column {
        Repeater {
            id: menu
            model: root.rows
            AppMenuItem {
                required property var modelData
                width: 500
                refSentence: modelData.sentence
                refName: modelData.name
                refMark: "branch"
                refName2: modelData.second ?? ""
                refMark2: modelData.second !== undefined ? "remote" : ""
            }
        }
        AppMenuItem {
            id: cutRow
            refSentence: "%1 onto it"
            refName: root.long
            refMark: "branch"
        }
        AppMenuItem {
            id: plainRow
            width: 500
            words: root.hebrew
        }
    }

    /// Every item under `item` the test holds true of, in the tree's order.
    function findAll(item, holds) {
        const found = []
        for (const child of item.children) {
            if (holds(child))
                found.push(child)
            found.push(...root.findAll(child, holds))
        }
        return found
    }
    /// The stretches of `item`'s rows between `from` and `to`, in its x, that hold ink brighter than any ground —
    /// parted where `air` pixels hold none.
    function inkIn(picture, item, from, to, air) {
        const s = root.Window.window.devicePixelRatio
        const at = item.mapToItem(root, Qt.point(0, 0))
        const runs = []
        for (let x = Math.ceil((at.x + from) * s); x < Math.floor((at.x + to) * s); x++) {
            let inked = false
            for (let y = Math.ceil(at.y * s); !inked && y < Math.floor((at.y + item.height) * s); y++)
                inked = Math.max(picture.red(x, y), picture.green(x, y), picture.blue(x, y)) > 110
            if (!inked)
                continue
            const here = x / s - at.x
            if (runs.length > 0 && here - runs[runs.length - 1].right < air)
                runs[runs.length - 1].right = here + 1 / s
            else
                runs.push({ left: here, right: here + 1 / s })
        }
        return runs
    }
    // A `TextMetrics` each: it measures as a label lays out, where a `FontMetrics` answers the hinted advance.
    TextMetrics {
        id: code
        font: WordFace.nameFont(Theme.fontMd, Font.Normal)
    }
    TextMetrics {
        id: words
        font: root.font
    }

    TestCase {
        name: "MenuBidi"
        when: windowShown

        function wide(ruler, text) {
            ruler.text = text
            return ruler.advanceWidth
        }

        function initTestCase() {
            tryVerify(() => menu.count === root.rows.length && menu.itemAt(menu.count - 1).height > 0)
        }

        /// Each name on its ground, as wide as its letters behind its mark's seat, and the words either side of it
        /// where the sentence has them.
        function test_the_row_reads_from_the_left_data() {
            return root.rows.map((row, i) => ({ tag: row.tag, at: i, row: row }))
        }
        function test_the_row_reads_from_the_left(data) {
            const item = menu.itemAt(data.at)
            const label = root.findAll(item, part => part.cutWords !== undefined)[0]
            const grounds = root.findAll(item, part => part.wordBaseline !== undefined && part.visible)
            const names = [data.row.name].concat(data.row.second !== undefined ? [data.row.second] : [])
            compare(grounds.length, names.length, "a ground per name")
            const picture = grabImage(root)
            let reached = 0
            const parts = data.row.sentence.split(/%[12]/)
            names.forEach((name, i) => {
                const ground = grounds[i]
                const left = ground.mapToItem(label, Qt.point(0, 0)).x
                const right = left + ground.width
                fuzzyCompare(left, reached + wide(words, parts[i]), 2, name + ": after the words ahead of it")
                fuzzyCompare(ground.width, item.refCell + wide(code, name), 3, name + ": as wide as it is drawn")
                // Ink inside the ground, none across either end.
                verify(root.inkIn(picture, label, left, right, 1).length > 2, name + ": its letters on it")
                compare(root.inkIn(picture, label, left, left + 1.5, 1).length, 0, name + ": none across its head")
                compare(root.inkIn(picture, label, right - 1.5, right, 1).length, 0, name + ": none across its end")
                reached = left + item.refCell + wide(code, name)
            })
            // The words that close the sentence stand past the last name, and nothing past them.
            const last = parts[parts.length - 1]
            const after = root.inkIn(picture, label, reached + 2, label.width, 12)
            compare(after.length, last === "" ? 0 : 1, "the closing words: " + JSON.stringify(after))
            if (last !== "")
                fuzzyCompare(after[0].right, reached + wide(words, last), 3, "as wide as they are")
        }

        /// A name the row cuts keeps its mark where its letters leave it room: no letter under the mark, at any width.
        function test_a_cut_name_has_its_mark_in_its_cut() {
            let turned = 0
            for (let width = 170; width < 300; width++) {
                cutRow.width = width
                const label = root.findAll(cutRow, part => part.cutWords !== undefined)[0]
                const mark = root.findAll(cutRow, part => part instanceof CutMark && part.visible)[0]
                verify(mark !== undefined, "cut at " + width)
                mark.opacity = 0
                const picture = grabImage(root)
                mark.opacity = 1
                const at = mark.mapToItem(label, Qt.point(0, 0)).x
                compare(root.inkIn(picture, label, at + 1, at + mark.implicitWidth - 1, 1).length, 0,
                        "at " + width + ": no letter under the mark at " + at)
                // Letters right up to it on both sides: it stands in the name's cut, not past its end.
                const end = at + mark.implicitWidth
                verify(root.inkIn(picture, label, at - Theme.spaceSm, at + 1, 1).length > 0,
                       "at " + width + ": one before")
                verify(root.inkIn(picture, label, end - 1, end + Theme.spaceSm, 1).length > 0,
                       "at " + width + ": one after")
                turned++
            }
            verify(turned > 100)
        }

        /// A row of one name written right to left, plain words: at the column every row's words start at.
        function test_a_rows_words_start_at_its_column() {
            const label = root.findAll(plainRow, part => part.cutWords !== undefined)[0]
            const runs = root.inkIn(grabImage(root), label, 0, label.width, 12)
            compare(runs.length, 1, "the words in one run")
            verify(runs[0].left < Theme.spaceXs, "from the label's head: " + runs[0].left)
        }
    }
}
