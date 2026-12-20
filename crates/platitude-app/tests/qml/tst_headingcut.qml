import QtQuick
import QtTest
import platitude.ui
import "painted.js" as Painted

// A heading of the diff (a commit's band) wider than its cell is drawn cut at its end, in the place of the line the
// cell lays out (`DiffLineCell.bandCut`, デザイン規約 §diff を横へ送る); one that fits, and a line of the file at any
// width, is the line itself.
Item {
    id: root
    width: 800
    height: 60

    /// A commit's band as `encode::markup` spells one, and the characters it says.
    readonly property string band: "a1b2c3d4&nbsp;feat:&nbsp;Vec&lt;T&gt;&nbsp;&amp;&nbsp;a&nbsp;subject&nbsp;the&nbsp;"
                                   + "cell&nbsp;is&nbsp;too&nbsp;narrow&nbsp;for"
    readonly property string said: "a1b2c3d4 feat: Vec<T> & a subject the cell is too narrow for"

    DiffLineCell {
        id: cell
        width: 800
        height: Theme.rowHeight
        text: root.band
        kind: "commit"
        banded: true
        emph: []
        sel: null
        found: []
        foundNow: []
        fence: false
        noNewline: false
        codeBold: false
        codeX: 0
        charW: 8
        ruler: QtObject {
            function rectsOf(text, bold, runs) { return [] }
        }
    }

    TestCase {
        name: "HeadingCut"
        when: windowShown

        readonly property Item line: Painted.itemUnder(cell, child => child.textFormat === Text.StyledText)
        function cutName() {
            return Painted.itemUnder(cell, child => child.headText !== undefined)
        }

        function init() {
            cell.kind = "commit"
            cell.banded = true
            cell.width = 800
        }

        function test_a_heading_that_fits_is_the_line_itself() {
            verify(line.implicitWidth < cell.width)
            compare(cutName(), null)
            compare(line.opacity, 1)
        }

        function test_a_wider_heading_is_drawn_cut_at_its_end() {
            cell.width = 240
            const cut = cutName()
            verify(cut !== null && cut.cutting, "the cut line stands")
            compare(cut.text, root.said, "the markup's own characters")
            verify(cut.headText !== "" && root.said.startsWith(cut.headText),
                   "it keeps the line's start: " + cut.headText)
            compare(cut.tailText, "")
            compare(cut.mapToItem(cell, 0, 0).x, line.leftPadding, "on the place the line starts at")
            verify(cut.mapToItem(cell, cut.inkWidth, 0).x <= cell.width, "its mark inside the cell")
            compare(line.opacity, 0, "and the line under it is not drawn too")
        }

        /// A line of the file runs on, to be sent sideways.
        function test_a_wider_line_of_the_file_is_not_cut() {
            cell.kind = "ctx"
            cell.banded = false
            cell.width = 240
            verify(line.implicitWidth > cell.width)
            compare(cutName(), null)
            compare(line.opacity, 1)
        }
    }
}
