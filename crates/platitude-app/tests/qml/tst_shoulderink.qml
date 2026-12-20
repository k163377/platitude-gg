import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import QtTest
import platitude.ui

// The `!` on the shoulder of words, read off the picture (デザイン規約 §git 用語のコード表記「`!` の席」, §改行コードの警告):
// a menu row's presses dropped — its command, its words, a name ending its sentence, a code name —, a stopped
// operation's row's, on the last line its sentence wraps to, and a working tree file's line-ending mark on a name cut
// short. Its ink never on the ink of the words it follows, and half a gap inside the frame it stands in, as drawn.
// Every part stands in the window's top-left half: at a scale, `grabImage` holds that much of the window alone (it cuts
// the window's picture at the root's size in the picture's own pixels), and at twice the size the half is all it reads.
Control {
    id: root
    width: 2000
    height: 1600
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd

    readonly property string longName: "feature/keep-the-shoulder-mark-off-the-name"
    readonly property string longFile: "src/components/RefListPopupMeasuresEveryRecordWidth.qml"
    readonly property string japaneseFile: "設計資料/コード表記と隣接余白の配置計算の共通化について.md"

    // A card of rows held to a count of presses, each ending its words differently.
    // Drawn in the root's window, so its picture is the root's (a menu takes a window of its own where it can).
    AppMenu {
        id: menu
        x: 20
        y: 20
        popupType: Popup.Item
        AppMenuItem {
            id: commandRow
            code: "push"
            premise: "a"
            holdPresses: Metrics.holdPressesPlain
        }
        AppMenuItem {
            id: wordsRow
            words: "Discard every change in it"
            premise: "a"
            holdPresses: Metrics.holdPressesPlain
        }
        AppMenuItem {
            id: nameEndRow
            code: "merge"
            refSentence: "into %1"
            refName: root.longName
            refTint: Theme.textPrimary
            refMark: "branch"
            premise: "a"
            holdPresses: Metrics.holdPressesPlain
        }
        AppMenuItem {
            id: codeNameRow
            words: "Remove"
            nameMark: "tree"
            codeName: "worktrees/the-other-checkout"
            premise: "a"
            holdPresses: Metrics.holdPressesPlain
        }
    }
    // A stopped operation's row in a card's frame (`OpExitCard`: its margins, the bleed to the frame), its sentence
    // wrapping to a second line.
    Rectangle {
        id: exitCard
        x: 20
        y: 380
        width: 260
        height: exitColumn.implicitHeight + 2 * Theme.spaceXs
        color: Theme.bgBase
        radius: Theme.radiusMd
        border.color: Theme.warning
        border.width: Theme.borderWidth
        ColumnLayout {
            id: exitColumn
            anchors.fill: parent
            anchors.margins: Theme.spaceXs
            OpExitRow {
                id: exitRow
                Layout.fillWidth: true
                fillBleed: Theme.spaceXs - Theme.borderWidth
                code: "--skip"
                text: "Leave this commit out of the branch it is being replayed onto"
                holdPresses: Metrics.holdPressesPlain
            }
        }
    }
    // The working tree's files with a line-ending mark, in a sidebar 236 wide: a long name in letters and figures, one
    // in Japanese, one renamed, and one with room to spare.
    Column {
        id: fileRows
        x: 400
        y: 380
        width: 236
        Repeater {
            model: [[root.longFile, ""], [root.japaneseFile, ""], [root.longFile, "src/RefListPopup.qml"],
                    ["a.txt", ""]]
            NavItemDelegate {
                required property var modelData
                name: modelData[0]
                full: modelData[0]
                oid_hex: ""
                change: "M"
                bucket: ""
                orig_path: ""
                orig_name: modelData[1]
                is_head: false
                has_remote: false
                only_remote: false
                has_pr: false
                depth: 0
                folder: false
                eol_mark: true
                counts: ({ "ahead": 0, "behind": 0, "level": true })
                graph_eye: ""
                wont_open: ""
                kindHint: "file"
                listWidth: 236
                height: Theme.rowHeight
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
    /// `item`'s box in the root's pixels.
    function box(item) {
        const at = item.mapToItem(root, Qt.point(0, 0))
        return { left: at.x, top: at.y, right: at.x + item.width, bottom: at.y + item.height }
    }
    function isBang(item) {
        return item.kind === "bang" && item.visible && item.inkRight !== undefined
    }

    TestCase {
        name: "ShoulderInk"
        when: windowShown

        /// The largest difference of one channel between two pixels.
        function lift(a, b, x, y, bx, by) {
            return Math.max(Math.abs(a.red(x, y) - b.red(bx, by)), Math.abs(a.green(x, y) - b.green(bx, by)),
                            Math.abs(a.blue(x, y) - b.blue(bx, by)))
        }
        /// The box `mark`'s ink covers inside `area` — an item standing in the root's window —, in the root's
        /// coordinates, read as what changes when the mark is drawn; and the largest step the picture takes inside that
        /// box with the mark not drawn: the ink of anything under it. Off the root's picture, which `grabImage` cuts at
        /// the root's own place, at the window's scale.
        function inkOf(mark, area) {
            // A canvas paints a turn after it is born (`InkCanvas`): a mark that has just come has no ink yet.
            tryVerify(() => mark.inked, undefined, "the mark painted")
            const s = root.Window.window.devicePixelRatio
            const at = root.box(area)
            const shown = grabImage(root)
            mark.opacity = 0
            const bare = grabImage(root)
            mark.opacity = 1
            let ink = null
            for (let y = Math.max(0, Math.floor(at.top * s)); y < Math.ceil(at.bottom * s); y++) {
                for (let x = Math.max(0, Math.floor(at.left * s)); x < Math.ceil(at.right * s); x++) {
                    if (lift(shown, bare, x, y, x, y) <= 24)
                        continue
                    ink = ink === null ? { left: x, top: y, right: x + 1, bottom: y + 1 }
                        : { left: Math.min(ink.left, x), top: Math.min(ink.top, y), right: Math.max(ink.right, x + 1),
                            bottom: Math.max(ink.bottom, y + 1) }
                }
            }
            verify(ink !== null, "the mark draws")
            let under = 0
            for (let y = ink.top; y < ink.bottom; y++) {
                for (let x = ink.left; x < ink.right; x++)
                    under = Math.max(under, lift(bare, bare, x, y, ink.left, ink.top))
            }
            return { left: ink.left / s, top: ink.top / s, right: ink.right / s, bottom: ink.bottom / s, under: under }
        }
        /// What a reading off the picture may stray by: a pixel of the picture where the scale makes it larger than
        /// half the item's, an edge's antialiased pixel lit or not.
        function slack() {
            return Math.max(0.5, 1 / root.Window.window.devicePixelRatio)
        }
        /// Drops the presses `row` holds under the hand: a press, then what they are aimed at moves.
        function spoil(row, move) {
            mouseClick(row, row.width / 2, row.height / 2)
            tryVerify(() => row.holdProgress > 0, undefined, "the presses under way")
            move()
            verify(row.alertShown, "the `!` stands")
            row.holdDrive.stopSpoilRun()
            mouseMove(root, root.width - 2, root.height - 2)
            tryVerify(() => !row.holdDrive.spoilPainted, undefined, "the red gone by itself")
        }

        /// A menu row's `!` stands off the end of its words as drawn — the command's chip, the words, the name ending
        /// the sentence, the code name — clear of their ink, half a gap inside the card's frame; and where what the
        /// presses aimed at moves again under it (a longer name), it follows the words.
        function test_a_menu_rows_mark_stands_off_its_words_inside_the_card() {
            verify(menu.offer())
            tryVerify(() => menu.opened && codeNameRow.width > 0)
            const half = Theme.spaceXs / 2
            const read = (row, what) => {
                // The card as it stands now: a longer name widens it.
                const card = root.box(menu.background)
                const frame = { top: card.top + Theme.borderWidth, right: card.right - Theme.borderWidth }
                const mark = root.find(row, root.isBang)
                verify(mark !== null, what + ": the `!`")
                const ink = inkOf(mark, menu.background)
                verify(ink.under <= 24, what + ": nothing of the words under the `!`'s ink, a step of " + ink.under)
                verify(ink.right <= frame.right - half + slack(),
                       what + ": half a gap inside the card's right, " + (frame.right - ink.right).toFixed(2))
                verify(ink.top >= frame.top + half - slack(),
                       what + ": half a gap inside the card's top, " + (ink.top - frame.top).toFixed(2))
            }
            for (const [row, what] of [[commandRow, "the command"], [wordsRow, "the words"],
                                       [nameEndRow, "a name ending the sentence"], [codeNameRow, "a code name"]]) {
                spoil(row, () => { row.premise = "b" })
                read(row, what)
            }
            nameEndRow.refName = root.longName + "-and-on"
            codeNameRow.codeName = "worktrees/the-other-checkout-renamed"
            wordsRow.words = "Discard every change in it, the new lines too"
            verify(waitForItemPolished(menu.contentItem), "the rows laid out again")
            for (const [row, what] of [[wordsRow, "longer words"], [nameEndRow, "a longer name"],
                                       [codeNameRow, "a longer code name"]])
                read(row, what + " under the `!`")
            menu.dismiss()
        }

        /// A stopped operation's `!` stands off the end of the last line its sentence wraps to, clear of its ink and
        /// half a gap inside the card's frame.
        function test_a_stopped_operations_mark_stands_on_the_last_line() {
            tryVerify(() => exitRow.width > 0 && exitRow.lastLineTop > 0, undefined, "the sentence on two lines")
            spoil(exitRow, () => { exitRow.holdPresses = Metrics.holdPressesPlain + 1 })
            const mark = root.find(exitRow, root.isBang)
            const ink = inkOf(mark, exitCard)
            verify(ink.under <= 24, "nothing of the sentence under the `!`'s ink, a step of " + ink.under)
            verify(ink.right <= root.box(exitCard).right - Theme.borderWidth - Theme.spaceXs / 2 + slack(),
                   "half a gap inside the card's frame")
            const line = exitRow.mapToItem(root, Qt.point(0, exitRow.lastLineTop)).y
            verify(ink.bottom > line, "on the last line's shoulder, not the first's: " + ink.bottom + " under " + line)
        }

        /// …and where the words run on to their column's end, the `!` still keeps half a gap inside the card's frame:
        /// a sentence on one line, the card narrowed a pixel at a time to the width it fills its line at, the `!`'s
        /// nearest to the frame.
        function test_a_stopped_operations_mark_keeps_inside_the_frame_where_the_words_fill_their_line() {
            const text = exitRow.text
            const wide = exitCard.width
            try {
                exitRow.text = "Leave this commit out"
                const sentence = root.find(exitRow, item => item.text === exitRow.text && item.lineCount !== undefined)
                tryVerify(() => exitRow.width > 0 && sentence.lineCount === 1, undefined, "the sentence on one line")
                spoil(exitRow, () => { exitRow.holdPresses = Metrics.holdPressesPlain + 3 })
                const mark = root.find(exitRow, root.isBang)
                const gaps = []
                for (let width = wide; width > wide - 120; width--) {
                    exitCard.width = width
                    verify(waitForItemPolished(exitColumn), "the card laid out at " + width)
                    gaps.push(sentence.width - exitRow.lastLineEnd)
                    if (sentence.lineCount === 1 && sentence.width - exitRow.lastLineEnd < 1)
                        break
                }
                verify(sentence.lineCount === 1 && sentence.width - exitRow.lastLineEnd < 1,
                       "a width the words fill their line at: " + gaps.map(gap => gap.toFixed(1)).join(" "))
                const ink = inkOf(mark, exitCard)
                verify(ink.right <= root.box(exitCard).right - Theme.borderWidth - Theme.spaceXs / 2 + slack(),
                       "half a gap inside the card's frame, at " + exitCard.width)
                verify(ink.under <= 24, "nothing of the sentence under the `!`'s ink, a step of " + ink.under)
            } finally {
                exitCard.width = wide
                exitRow.text = text
            }
        }

        /// A row the card scrolls under its top edge takes its `!` along, cut by the list as the row is — never held at
        /// the edge over the rows that follow.
        function test_a_scrolled_rows_mark_goes_with_its_row() {
            verify(menu.offer())
            try {
                tryVerify(() => menu.opened && wordsRow.width > 0)
                spoil(wordsRow, () => { wordsRow.premise = "scrolled" })
                const mark = root.find(wordsRow, root.isBang)
                const atRest = mark.mapToItem(wordsRow, Qt.point(0, 0)).y
                menu.height = menu.height - Theme.rowHeight
                tryVerify(() => menu.contentItem.interactive, undefined, "the card scrolls")
                for (const under of [Theme.spaceXs, Theme.rowHeight / 2, Theme.rowHeight - Theme.spaceXs]) {
                    menu.contentItem.contentY = wordsRow.y + under
                    verify(waitForItemPolished(menu.contentItem), "the card scrolled")
                    compare(mark.mapToItem(wordsRow, Qt.point(0, 0)).y, atRest,
                            "the `!` where it stands on its row, the row " + under + " under the card's top")
                }
            } finally {
                menu.contentItem.contentY = 0
                menu.height = undefined
                menu.dismiss()
                tryVerify(() => !menu.visible)
            }
        }

        /// Over words with no chip in a row the `!` stands alike wherever they end — a menu row's words, the last
        /// line a stopped operation's sentence wraps to, a working tree file's name with room to spare: its box on the
        /// line's top, so as high over the line's baseline, and as far into the words' trailing bearing (デザイン規約
        /// 「`!` の席」). Each read off the picture against where its own line runs and ends.
        function test_a_bare_words_mark_stands_alike_in_a_menu_and_on_a_wrapped_line() {
            const shoulder = (row, mark, line) => {
                const ink = inkOf(mark, row)
                return { rise: line.baseline - ink.top, gap: ink.left - line.end }
            }
            verify(menu.offer())
            tryVerify(() => menu.opened && wordsRow.width > 0)
            spoil(wordsRow, () => { wordsRow.premise = "c" })
            const label = root.find(wordsRow, item => item.text === wordsRow.words && item.contentWidth !== undefined)
            const inMenu = shoulder(wordsRow, root.find(wordsRow, root.isBang), {
                baseline: label.mapToItem(root, Qt.point(0, label.baselineOffset)).y,
                end: label.mapToItem(root, Qt.point(label.leftPadding + label.contentWidth, 0)).x
            })
            menu.dismiss()
            tryVerify(() => !menu.visible)
            tryVerify(() => exitRow.width > 0 && exitRow.lastLineTop > 0, undefined, "the sentence on two lines")
            spoil(exitRow, () => { exitRow.holdPresses = Metrics.holdPressesPlain + 2 })
            const sentence = root.find(exitRow, item => item.text === exitRow.text && item.lineCount !== undefined)
            const wrapped = shoulder(exitRow, root.find(exitRow, root.isBang), {
                baseline: sentence.mapToItem(root, Qt.point(0, exitRow.lastLineTop + sentence.baselineOffset)).y,
                end: sentence.mapToItem(root, Qt.point(exitRow.lastLineEnd, 0)).x
            })
            const fileRow = fileRows.children.find(row => row.name === "a.txt")
            const name = root.find(fileRow, item => item.text === "a.txt" && item.lineCount !== undefined)
            const listed = shoulder(fileRow, root.find(fileRow, root.isBang), {
                baseline: name.mapToItem(root, Qt.point(0, name.baselineOffset)).y,
                end: name.mapToItem(root, Qt.point(name.implicitWidth, 0)).x
            })
            const all = JSON.stringify([inMenu, wrapped, listed])
            // Alike is not enough: the three could stand alike off the line's top. The file's box is on its line's top.
            fuzzyCompare(root.find(fileRow, root.isBang).mapToItem(root, Qt.point(0, 0)).y,
                         name.mapToItem(root, Qt.point(0, 0)).y, 0.5, "a file's mark's box on its name's line top")
            fuzzyCompare(wrapped.rise, inMenu.rise, 2 * slack(), "as high over the baseline: " + all)
            fuzzyCompare(listed.rise, inMenu.rise, 2 * slack(), "a file's as high: " + all)
            fuzzyCompare(wrapped.gap, inMenu.gap, 2 * slack(), "as far past the words' end: " + all)
            fuzzyCompare(listed.gap, inMenu.gap, 2 * slack(), "a file's as far: " + all)
        }

        /// A working tree file's line-ending `!` stands on the name's shoulder, half a gap into its bearing where the
        /// name has room; a name that reaches the column's end is cut sooner, so the mark's ink stands clear of its
        /// letters — in letters and figures, in Japanese, renamed — and inside the row.
        function test_a_files_line_ending_mark_stands_clear_of_a_cut_name() {
            const rows = []
            tryVerify(() => {
                rows.length = 0
                for (const row of fileRows.children) {
                    if (row.eol_mark === true && row.width > 0)
                        rows.push(row)
                }
                return rows.length === 4
            }, undefined, "the four rows")
            for (const row of rows) {
                const mark = root.find(row, root.isBang)
                verify(mark !== null, row.name + ": the `!`")
                const ink = inkOf(mark, row)
                verify(ink.under <= 24, row.name + ": nothing of the name under the `!`'s ink, a step of " + ink.under)
                const body = root.find(row, item => item.boxSeat !== undefined)
                const end = root.box(body).right
                verify(ink.right <= end + slack(),
                       row.name + ": inside the row's columns, " + (end - ink.right).toFixed(2))
            }
        }
    }
}
