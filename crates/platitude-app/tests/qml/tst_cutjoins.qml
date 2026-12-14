import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import platitude.ui.face

// A cut told whatever Qt's elide added round its `…` (`WordFace.cutOf`): a zero-width joiner on the side of a kept
// letter that joins across the cut, so an Arabic letter keeps its form, and, cut at an end, the direction controls of
// the part cut away past the `…` (`QTextEngine::elidedText`, v6.12.1). Swept a pixel at a time over Qt's own elides;
// a name's own joiner — an emoji's — is never taken for the elide's. Read as an exact head and tail of the name, the
// joiner left the `…` untold: a held phrase given 280px for `feature/تطوير/إضافة-مرحلة/أخرى` drew its chip's ground
// alone, the word and its pieces both hidden. A cut still untold is drawn as the elide spelled it (`CutPieces`), and
// so is one holding a letter written right to left: pieces side by side would put its run's halves in the wrong
// order.
Control {
    id: root
    width: 760
    height: 300
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd
    background: Rectangle {
        color: Theme.bgBase
    }

    readonly property string arabicBranch: "feature/تطوير/إضافة-مرحلة/أخرى"
    readonly property string family: "\u{1F468}‍\u{1F469}‍\u{1F467}"

    // The commit button's held phrase, as `tst_codespan`'s, its branch the Arabic one.
    ActionButton {
        id: heldPhrase
        x: 10
        y: 10
        width: 280
        phraseHead: "commit"
        phraseCount: "2"
        words: "files to"
        phraseTail: root.arabicBranch
        phraseTailMark: "branch"
        holdPresses: Metrics.holdPressesPlain
    }
    // A name of Latin and Japanese, whole and cut in its middle: its pieces stand where its letters stood.
    CodeChip {
        id: wholeChip
        x: 10
        y: 200
        spells: "name"
        mark: "branch"
        word: "feature/日本語/かきく"
    }
    CodeChip {
        id: cutChip
        x: 10
        y: 250
        width: Math.round(wholeChip.implicitWidth * 0.6)
        cutToWidth: true
        spells: "name"
        mark: "branch"
        word: "feature/日本語/かきく"
    }
    // A cut no elide made: what the pieces draw when no `…` of theirs can be told.
    CutPieces {
        id: untold
        x: 10
        y: 70
        height: 20
        whole: "feature/one"
        text: "other…name"
        font.family: Theme.monoFamily
        font.pixelSize: Theme.fontMd
    }
    FontMetrics {
        id: code
        font.family: Theme.monoFamily
        font.pixelSize: Theme.fontMd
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

    /// Every item under `item` the test holds true of.
    function findAll(item, holds) {
        const found = []
        for (const child of item.children) {
            if (holds(child))
                found.push(child)
            found.push(...root.findAll(child, holds))
        }
        return found
    }
    TestCase {
        name: "CutJoins"
        when: windowShown

        function initTestCase() {
            tryVerify(() => heldPhrase.width > 0 && untold.implicitWidth > 0)
        }

        /// Every elide of the name, a pixel at a time from a few characters to the whole: told, its head and tail the
        /// name's own up to what the elide added — a joiner beside the `…`, controls past it.
        function test_every_elide_is_told_data() {
            return [
                { tag: "Arabic, cut in the middle", whole: root.arabicBranch, mode: Qt.ElideMiddle, joins: true },
                { tag: "Arabic, cut at the end", whole: "origin/" + "إضافة-مرحلة-أخرى-طويلة", mode: Qt.ElideRight,
                  joins: true },
                { tag: "Arabic, cut at the start", whole: "مرحلة-أخرى-طويلة/feature", mode: Qt.ElideLeft,
                  joins: false },
                { tag: "isolated Arabic, cut at the end", whole: "feature/⁧تطوير⁩/and-a-tail-to-cut",
                  mode: Qt.ElideRight, joins: false },
                { tag: "isolated Arabic, cut at the start", whole: "lead-to-cut/⁧تطوير⁩/feature",
                  mode: Qt.ElideLeft, joins: false },
                { tag: "an emoji's own joiners", whole: "feature/" + root.family + root.family + "-family-tree",
                  mode: Qt.ElideMiddle, joins: false },
            ]
        }
        function test_every_elide_is_told(data) {
            const whole = data.whole
            const full = code.advanceWidth(whole)
            let joined = 0
            for (let width = Math.ceil(code.advanceWidth("…")) + 4; width < full; width++) {
                const elided = code.elidedText(whole, data.mode, width)
                if (elided === whole || elided === "")
                    continue
                const cut = WordFace.cutOf(whole, elided)
                const said = "at " + width + ": " + JSON.stringify(elided)
                verify(cut !== null, said + " is told")
                verify(cut.head + cut.tail < whole.length, said + ": something was cut")
                const ahead = elided.substring(0, cut.at)
                const behind = elided.substring(cut.at + 1)
                const head = whole.substring(0, cut.head)
                const tail = whole.substring(whole.length - cut.tail)
                verify(ahead === head || ahead === head + "‍" || /^[‪-‮‎‏⁦-⁩]+$/
                       .test(ahead) && cut.head === 0, said + ": ahead of the `…`, the name's head " + cut.head)
                verify(behind === tail || behind === "‍" + tail || /^[‪-‮‎‏⁦-⁩]+$/
                       .test(behind) && cut.tail === 0, said + ": behind it, the name's tail " + cut.tail)
                if (ahead.endsWith("‍") || behind.startsWith("‍"))
                    joined++
            }
            if (data.joins)
                verify(joined > 0, "the elide joined a kept letter across the cut at some width")
        }

        /// A joiner of the name's own beside the cut is the name's: counted in its head, not taken for the elide's.
        function test_a_names_own_joiner_is_its_own() {
            const whole = "ab‍تطوير-and-more"
            compare(JSON.stringify(WordFace.cutOf(whole, "ab‍…more")),
                    JSON.stringify({ at: 3, head: 3, tail: 4 }), "the name's joiner, kept")
            compare(JSON.stringify(WordFace.cutOf(whole, "ab‍ت‍…more")),
                    JSON.stringify({ at: 5, head: 4, tail: 4 }), "the elide's joiner past the name's letter")
            compare(WordFace.cutPoint("wip… on main and more", "wip… on…"), 7, "the cut's `…`, not the name's")
        }

        /// The held phrase's Arabic branch, cut to its room and told, is drawn whole as the elide spelled it: the
        /// chip's word in ink over its ground, no wider than it was given.
        function test_the_cut_branch_is_drawn() {
            const chip = root.find(heldPhrase, item => item.word === root.arabicBranch && item.markRoom !== undefined)
            verify(chip !== null, "the phrase's branch chip")
            verify(chip.cut, "the branch gave way")
            verify(chip.drawnWidth <= chip.width + 0.5,
                   "within the room given: " + chip.drawnWidth + " of " + chip.width)
            const pieces = root.find(chip, item => item.whole === root.arabicBranch && item.markRuler !== undefined)
            verify(pieces.visible, "the cut drawn")
            const picture = grabImage(root)
            const at = pieces.mapToItem(root, Qt.point(0, 0))
            const s = root.Window.window.devicePixelRatio
            let inked = 0
            for (let x = Math.ceil(at.x * s); x < Math.floor((at.x + pieces.implicitWidth) * s); x++) {
                for (let y = Math.ceil(at.y * s); y < Math.floor((at.y + pieces.height) * s); y++) {
                    if (Math.max(picture.red(x, y), picture.green(x, y), picture.blue(x, y)) > 140)
                        inked++
                }
            }
            verify(inked > 40, "the word's ink stands over its ground: " + inked + " bright pixels")
            verify(chip.cutFound !== null && chip.cutFound.at >= 0, "its `…` told: " + JSON.stringify(chip.shownWord))
            compare(pieces.at, -1, "laid out whole, its Arabic run in the field's own order")
            verify(root.find(pieces, item => item.text === chip.shownWord && item.visible) !== null,
                   "the elide's answer laid out in one label")
            // The cut mark in the face's `…`'s place, read off the picture: with the mark taken away, no ink stands
            // where the run set its `…` — the value is drawn either side of it, not over it —, and with the mark drawn,
            // the mark's dots stand there (no cut mark is the face's — `CutMark`).
            const gap = pieces.turnedGap
            verify(gap !== null && gap.right - gap.left > 1, "the face's `…` found in the run: " + JSON.stringify(gap))
            const mark = root.find(pieces, item => item.ruler !== undefined && item.visible)
            verify(mark !== null, "the cut mark drawn")
            const inkAt = (picture, left, right) => {
                let count = 0
                for (let x = Math.ceil((at.x + left) * s); x < Math.floor((at.x + right) * s); x++) {
                    for (let y = Math.ceil(at.y * s); y < Math.floor((at.y + pieces.height) * s); y++) {
                        if (Math.max(picture.red(x, y), picture.green(x, y), picture.blue(x, y)) > 140)
                            count++
                    }
                }
                return count
            }
            mark.visible = false
            const bare = grabImage(root)
            mark.visible = true
            compare(inkAt(bare, gap.left + 0.5, gap.right - 0.5), 0, "no ink where the run set its `…`")
            verify(inkAt(bare, 0, gap.left) > 0 && inkAt(bare, gap.right, pieces.implicitWidth) > 0,
                   "the value drawn either side of it")
            verify(inkAt(grabImage(root), gap.left, gap.right) > 0, "the cut mark's dots there")
        }

        /// A name that gives way keeps its letters where they stood: the cut's head, its mark and its tail stand on
        /// the baseline the whole name stood on, a head of Japanese as a Latin one (`CutPieces.wordBase`) — each piece
        /// centred on its own line box stood the head's kanji a pixel over the rest.
        function test_a_cut_name_stands_where_it_stood_whole() {
            const whole = wholeChip
            const cut = cutChip
            verify(!whole.cut && cut.cut, "one whole, one cut")
            const baseOf = (item, chip) => item.mapToItem(chip, 0, item.baselineOffset).y
            const word = root.find(whole, item => item.text === "feature/日本語/かきく" && item.visible)
            const stood = baseOf(word, whole)
            const pieces = root.find(cut, item => item.whole === "feature/日本語/かきく" && item.markRuler !== undefined)
            const drawn = root.findAll(pieces, item => item.visible && item.baselineOffset !== undefined
                                                       && (item.text !== undefined || item.ruler !== undefined)
                                                       && (item.text !== "x"))
            verify(drawn.length >= 3, "head, mark and tail: " + drawn.length)
            for (const piece of drawn) {
                const named = JSON.stringify(piece.text !== undefined ? piece.text : "mark")
                fuzzyCompare(baseOf(piece, cut), stood, 0.01, named + " on the whole's baseline")
            }
        }

        /// A cut no `…` of which can be told is drawn whole, as it came.
        function test_an_untold_cut_is_drawn_as_it_came() {
            compare(untold.at, -1, "no cut of the whole is told")
            const label = root.find(untold, item => item.text === "other…name" && item.visible)
            verify(label !== null && label.implicitWidth > 0, "the text drawn whole")
            fuzzyCompare(untold.implicitWidth, label.implicitWidth, 0.01, "and nothing else")
        }
    }
}
