import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui

// What a card's height cap covers of the last line it keeps (`CardText.capSpan`): the edge that line ends at, as far in
// as the cut mark needs and rounded out to the edge of a letter — read off the picture beside the same words uncapped,
// at every width the commit card's body can take. The place before the kept line's first one is on the line over it:
// read for an edge of the kept one, an empty line over a paragraph of Hebrew answers 0 and the mask takes the whole
// line. A line written right to left ends at its left, under an English subject too, whose direction the field gives
// every paragraph; one of both ways of writing ends where the field's lines do; and the spaces such a line breaks at
// stand the field's answers off its letters.
// Twice the parts' reach each way: at a scale a grabbed picture holds the window's top-left share alone
// (rules-refs/app-ui.md「`grabImage(item)` は窓の絵を item の `x` / `y` で切るだけ」).
Control {
    id: root
    width: 1600
    height: 400
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd
    background: Rectangle {
        color: "black"
    }

    readonly property string hebrew: "זוהי פסקה ארוכה מאוד בעברית שנמשכת על פני כמה שורות כדי לבדוק את הסימן בסוף "
                                     + "השורה האחרונה שנשמרת כאן ועוד מילים רבות שימשיכו הלאה עד הסוף"
    // Letters drawn two as one all along it, a lam and its alef: one the mark's edge can fall inside.
    readonly property string arabic: "الأول والآن لا إلا الأعمال الإضافية لأن الآخر لا الأمر ولا الإصلاح الآن "
                                     + "لأجل الأول لا الأخير ولا الآخر إلا الأعمال "
                                     + "لأن الإضافة الآن لا الأولى ولا الأخرى إلا الآن"
    readonly property string mixed: "עמוד welcome חדש עם login ועוד page אחד וגם header קצר עם footer ועוד menu אחד "
                                    + "וגם title ארוך עם image בתוך card ועוד button כחול"
    readonly property string latin: "A paragraph of plain words long enough to wrap over several lines of the card, "
                                    + "set at the width the commit card gives its body, and on over a few more of them"

    CardText {
        id: capped
        color: "white"
        ground: "black"
    }
    // On a whole pixel of the window at any quarter of a scale, as the capped one at 0: the two are compared column by
    // column.
    CardText {
        id: whole
        x: 460
        width: capped.width
        color: "white"
        text: capped.text
    }

    // A `TextMetrics`: it measures as a field lays out, where a `FontMetrics` answers the hinted advance.
    TextMetrics {
        id: ruler
        font: root.font
    }

    TestCase {
        name: "CardCap"
        when: windowShown

        function wide(text) {
            ruler.text = text
            return ruler.advanceWidth
        }

        function test_the_mark_covers_the_end_of_the_line_data() {
            return [{ tag: "Hebrew after English lines and an empty one", rows: 4, left: true,
                      text: "Translate the welcome page.\nSecond line.\n\n" + root.hebrew },
                    { tag: "Hebrew alone", rows: 2, left: true, text: root.hebrew },
                    { tag: "a line of Hebrew in an English paragraph", rows: 2, left: true,
                      text: "Fix the welcome " + root.hebrew },
                    { tag: "Arabic, two letters drawn as one", rows: 2, left: true, text: root.arabic },
                    { tag: "Latin", rows: 2, left: false, text: root.latin },
                    { tag: "Latin after a Hebrew line and an empty one", rows: 3, left: false,
                      text: "תיקון הדף\n\n" + root.latin },
                    { tag: "English words in a Hebrew paragraph", rows: 2, left: true, mixed: true,
                      text: root.mixed },
                    { tag: "Hebrew words in an English paragraph", rows: 2, left: false, mixed: true,
                      text: "The עמוד page and תיקון of the ממשק with כותרת and תפריט set by דוגמה over the שורות "
                            + "again and דף by דף to the סוף of it" },
                    // The field takes the picture for a letter written left to right (`Bidi.fieldLeftToRight`).
                    { tag: "the same Hebrew paragraph after a picture", rows: 2, left: false, mixed: true,
                      text: "\ud83d\udc1b " + root.mixed }]
        }
        function test_the_mark_covers_the_end_of_the_line(data) {
            capped.text = data.text
            capped.capRows = data.rows
            const s = root.Window.window.devicePixelRatio
            const dots = capped.children.find(child => child.color !== undefined && child.children.length === 1
                                                       && child.children[0] instanceof CutMark).children[0]
            let lineEnds = 0
            for (let width = 200; width <= 300; width++) {
                capped.width = width
                verify(capped.clipped, "cut at " + width)
                const line = capped.laidLines[data.rows - 1]
                // A width the paragraph breaks another way at: the line holds letters of both directions, or not.
                const words = capped.text.substring(line.from, line.to)
                if ((data.left || data.mixed) && (/[a-z]/.test(words) && /[א-ת]/.test(words)) !== (data.mixed ?? false))
                    continue
                lineEnds++
                dots.opacity = 0
                const picture = grabImage(root)
                dots.opacity = 1
                const inked = (from, x) => {
                    for (let y = Math.ceil(line.top * s); y < Math.floor((line.top + line.height) * s); y++) {
                        if (picture.red(Math.round(from * s) + x, y) > 90)
                            return true
                    }
                    return false
                }
                const shown = []
                const meant = []
                for (let x = 0; x < Math.floor(width * s); x++) {
                    shown.push(inked(0, x))
                    meant.push(inked(whole.x, x))
                }
                const said = "at " + width + ": "
                const first = meant.indexOf(true)
                const last = meant.lastIndexOf(true)
                verify(first >= 0, said + "the line has letters")
                // What is covered: from the line's end, one stretch of it.
                const kept = data.left ? shown.indexOf(true) : shown.lastIndexOf(true)
                verify(kept >= 0, said + "the line is there")
                for (let x = data.left ? kept : 0; data.left ? x < shown.length : x <= kept; x++)
                    compare(shown[x], meant[x], said + "column " + x + " as the line draws it")
                // Cut at the edge of a letter: what is left is as wide as some number of the line's letters.
                const mask = dots.parent
                const plain = words.replace(/\s+$/, "")
                const left = data.left ? wide(plain) - mask.width : mask.x
                // An Arabic letter in the form it has inside its word, and none of a lam without its alef.
                const heads = Array.from(plain).map((_, k) => k + 1)
                    .filter(k => !/^ل[آأإا]$/.test(plain.substr(k - 1, 2)))
                    .map(k => plain.substring(0, k)
                              + (/^[\u0620-\u064a]{2}$/.test(plain.substr(k - 1, 2)) ? "\u200d" : ""))
                const off = Math.min(...heads.map(head => Math.abs(wide(head) - left)))
                verify(off < 1 || data.mixed, said + "a letter cut " + off.toFixed(1) + "px into it")
                // The mark's room and a letter of the widest, no more — and no less than the mark.
                const gone = data.left ? (kept - first) / s : (last - kept) / s
                verify(gone < dots.implicitWidth + Theme.spaceXs + 2 * Theme.fontMd,
                       said + gone + "px of the line gone")
                const at = dots.mapToItem(capped, Qt.point(0, 0)).x
                if (data.left) {
                    compare(at, 0, said + "the mark at the left edge")
                    verify(kept / s >= dots.implicitWidth, said + "clear of the letters")
                } else {
                    fuzzyCompare(at + dots.implicitWidth, width, 0.01, said + "the mark at the right edge")
                    verify(kept / s <= at, said + "clear of the letters")
                }
            }
            verify(lineEnds > 50, "walked " + lineEnds + " widths")
        }
    }
}
