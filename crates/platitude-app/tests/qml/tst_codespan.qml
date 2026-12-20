import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import platitude.ui.face
import "chips.js" as Chips

// What stands next to what along a line of words, read off the laid-out items (デザイン規約 §余白「印が自分で持っている
// 余白は、隣の詰めに数える」、§アイコンの席、§git 用語のコード表記): each gap between two neighbours is paid once — by the
// seat a mark holds, by the half gap a code ground hangs into, by a row's step — never twice and never with a
// leftover. A hold mark heads its word in the middle of a seat of the word's letters that ends where the word's ground
// starts; a word after a code ground stands half a gap past it, two words a gap apart; a mark that goes takes its
// seat with it; a name's marks stand in their seats and its count a half gap past the last.
// Twice the parts' reach each way: at a scale a grabbed picture holds the window's top-left share alone
// (rules-refs/app-ui.md「`grabImage(item)` は窓の絵を item の `x` / `y` で切るだけ」).
Control {
    id: root
    width: 2800
    height: 1520
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd
    background: Rectangle {
        color: Theme.bgBase
    }

    // The commit button's phrase, held and at rest: a hold mark, a command, a count, words, a branch behind its mark.
    ActionButton {
        id: heldPhrase
        x: 10
        y: 10
        width: 460
        phraseHead: "commit"
        phraseCount: "2"
        words: "files to"
        phraseTail: "fly/jog"
        phraseTailMark: "branch"
        holdPresses: Metrics.holdPressesPlain
    }
    ActionButton {
        id: phrase
        x: 10
        y: 60
        width: 460
        phraseHead: "commit"
        phraseCount: "2"
        words: "files to"
        phraseTail: "fly/jog"
        phraseTailMark: "branch"
    }
    // The phrase at the steps a line box of an odd height is set at, which anchors stand on a whole pixel off the
    // middle (`alignWhenCentered`).
    ActionButton {
        id: smallPhrase
        x: 10
        y: 640
        width: 460
        font.pixelSize: Theme.fontSm
        phraseHead: "commit"
        phraseCount: "2"
        words: "files to"
        phraseTail: "fly/jog"
        phraseTailMark: "branch"
    }
    ActionButton {
        id: largePhrase
        x: 10
        y: 690
        width: 460
        font.pixelSize: Theme.fontLg
        phraseHead: "commit"
        phraseCount: "2"
        words: "files to"
        phraseTail: "fly/jog"
        phraseTailMark: "branch"
    }
    // The toolbar's held `push -f`, and a held button whose words are no command.
    ActionButton {
        id: heldPush
        x: 500
        y: 10
        words: "push -f"
        code: true
        holdPresses: Metrics.holdPressesWarned
        holdTone: Theme.danger
    }
    ActionButton {
        id: heldWords
        x: 660
        y: 10
        words: "Discard hunk"
        holdPresses: Metrics.holdPressesPlain
        holdTone: Theme.textPrimary
    }
    // A card: a row with the hold mark in the card's head seat, a command's chip and a sentence naming a branch — and
    // the same row with nothing to press through, for where its chip stands.
    AppMenu {
        id: heldMenu
        x: 900
        y: 10
        AppMenuItem {
            id: heldMenuRow
            code: "stash"
            refSentence: "%1 here"
            refName: "fly/jog"
            refTint: Theme.textPrimary
            refMark: "branch"
            holdPresses: Metrics.holdPressesPlain
        }
        AppMenuItem {
            id: menuRow
            code: "stash"
            refSentence: "%1 here"
            refName: "fly/jog"
            refTint: Theme.textPrimary
            refMark: "branch"
        }
    }
    // A card's rows that set code beside their words: a command and a name behind its mark, and words and a name.
    AppMenu {
        id: nameMenu
        x: 900
        y: 300
        AppMenuItem {
            id: commandNameRow
            code: "branch --delete"
            nameMark: "branch"
            codeName: "fly/jog"
        }
        AppMenuItem {
            id: wordsNameRow
            words: "Rebase onto"
            nameMark: "branch"
            codeName: "fly/jog"
        }
    }
    // A stopped operation's way out: a command, and the sentence beside it.
    OpExitRow {
        id: exitRow
        x: 900
        y: 420
        width: 420
        code: "rebase --continue"
        text: "Continue the rebase"
    }
    // The question bar's pill, held: a command, and words.
    AskBar {
        id: heldAsk
        y: 110
        width: 640
        code: "push"
        label: "Push it where?"
        accept: ""
        hold: true
    }
    AskBar {
        id: heldWordAsk
        y: 230
        width: 640
        label: "Replace it?"
        accept: "Replace"
        hold: true
    }
    // The toolbar's `push` and `Resume` with the refusal's `!`, each in a box shared with a wider wording
    // (`TopBar.widestAction`), and the question bar's pills saying the same: a command, and words.
    ActionButton {
        id: alertPush
        x: 10
        y: 360
        words: "push"
        code: true
        widestText: "push -f"
        widestCode: true
        alert: true
    }
    ActionButton {
        id: alertResume
        x: 120
        y: 360
        words: "Resume"
        widestText: "Resume all"
        alert: true
    }
    AskBar {
        id: alertAsk
        y: 420
        width: 640
        code: "push"
        label: "Push it where?"
        accept: ""
        alert: true
    }
    AskBar {
        id: alertWordAsk
        y: 540
        width: 640
        label: "Replace it?"
        accept: "Resume"
        alert: true
    }
    // Front cards of a commit's names: bare, behind a padlock, with the cloud after the name, with a count after it.
    Column {
        x: 700
        y: 110
        spacing: 6
        RefChip {
            id: bareChip
            records: [Chips.chip("branch", "fly/jog")]
        }
        RefChip {
            id: lockedChip
            records: [Chips.chip("branch", "fly/jog", { "held": true, "locked": true })]
        }
        RefChip {
            id: cloudChip
            records: [Chips.chip("branch", "fly/jog", { "hasRemote": true })]
        }
        RefChip {
            id: countedChip
            records: [Chips.chip("branch", "fly/jog", { "hasRemote": true }), Chips.chip("tag", "v1.0")]
        }
        RefChip {
            id: dressedChip
            records: [Chips.chip("branch", "fly/jog", { "hasRemote": true, "held": true, "locked": true }),
                      Chips.chip("tag", "v1.0")]
        }
    }
    // Cards as the chip's list draws them (`RefListPopup`): wrapped in a room too narrow for the name, reading
    // something with ahead / behind — a branch reading its upstream, the measure on the name's line; a remote branch
    // read by a local one with a long name, the measure on the line under it.
    Column {
        x: 1100
        y: 300
        spacing: 6
        RefChip {
            id: readingBranch
            wrapped: true
            maxWidth: 180
            records: [Chips.chip("branch", "feature/keep-the-measure-clear-of-the-name")]
            mate: ({ "mark": "remote", "markTint": Theme.textSecondary, "text": "origin/feature/keep",
                     "tone": Theme.textSecondary, "counts": { "ahead": 12, "behind": 3, "level": false } })
        }
        RefChip {
            id: readRemote
            wrapped: true
            maxWidth: 180
            records: [Chips.chip("remote", "origin/topic", { "here": false })]
            mate: ({ "mark": "branch", "markTint": Theme.accent, "text": "feature/keep-the-measure-clear-of-the-name",
                     "tone": Theme.textSecondary, "counts": { "ahead": 12, "behind": 3, "level": false } })
        }
        // The same two readings with a name whose later line holds scripts the face lacks, set in the faces it falls
        // back to — taller than the first line, on Windows (Nirmala UI) and on Ubuntu (a Tibetan face) alike
        // (`RefChip.linesAfterFirst`).
        RefChip {
            id: readingTall
            wrapped: true
            maxWidth: 180
            records: [Chips.chip("branch", "feature/keep-the-measure-clear-of-\u0939\u093F\u0928\u094D\u0926\u0940-"
                                           + "\u0F56\u0F7C\u0F51")]
            mate: ({ "mark": "remote", "markTint": Theme.textSecondary, "text": "origin/feature/keep",
                     "tone": Theme.textSecondary, "counts": { "ahead": 12, "behind": 3, "level": false } })
        }
        RefChip {
            id: readTall
            wrapped: true
            maxWidth: 180
            records: [Chips.chip("remote", "origin/topic", { "here": false })]
            mate: ({ "mark": "branch", "markTint": Theme.accent,
                     "text": "feature/keep-the-measure-clear-of-\u0939\u093F\u0928\u094D\u0926\u0940-"
                             + "\u0F56\u0F7C\u0F51",
                     "tone": Theme.textSecondary, "counts": { "ahead": 12, "behind": 3, "level": false } })
        }
        // The same two readings beside names of one line: what the measure stands level with.
        RefChip {
            id: readingShort
            wrapped: true
            maxWidth: 180
            records: [Chips.chip("branch", "feature/keep")]
            mate: ({ "mark": "remote", "markTint": Theme.textSecondary, "text": "origin/feature/keep",
                     "tone": Theme.textSecondary, "counts": { "ahead": 12, "behind": 3, "level": false } })
        }
        RefChip {
            id: readShort
            wrapped: true
            maxWidth: 180
            records: [Chips.chip("remote", "origin/topic", { "here": false })]
            mate: ({ "mark": "branch", "markTint": Theme.accent, "text": "feature/keep",
                     "tone": Theme.textSecondary, "counts": { "ahead": 12, "behind": 3, "level": false } })
        }
        // The same two readings at a width between: a name too long for the legs side by side, short enough for one
        // line beside them stacked — the width found by the test, as the faces decide it.
        RefChip {
            id: readingEdge
            wrapped: true
            maxWidth: 400
            records: [Chips.chip("branch", "feature/keep-the-measure")]
            mate: ({ "mark": "remote", "markTint": Theme.textSecondary, "text": "origin/feature/keep",
                     "tone": Theme.textSecondary, "counts": { "ahead": 12, "behind": 3, "level": false } })
        }
        RefChip {
            id: readEdge
            wrapped: true
            maxWidth: 400
            records: [Chips.chip("remote", "origin/topic", { "here": false })]
            mate: ({ "mark": "branch", "markTint": Theme.accent, "text": "feature/keep-the-measure",
                     "tone": Theme.textSecondary, "counts": { "ahead": 12, "behind": 3, "level": false } })
        }
    }
    // A branch's ahead / behind: one leg, the other, both.
    Column {
        x: 1000
        y: 110
        spacing: 6
        HeadTrack {
            id: aheadOnly
            counts: ({ "ahead": 2, "behind": 0, "level": false })
        }
        HeadTrack {
            id: behindOnly
            counts: ({ "ahead": 0, "behind": 3, "level": false })
        }
        HeadTrack {
            id: bothLegs
            counts: ({ "ahead": 2, "behind": 3, "level": false })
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
    /// `item`'s box in the root's coordinates.
    function box(item) {
        const at = item.mapToItem(root, Qt.point(0, 0))
        return { left: at.x, top: at.y, right: at.x + item.width, bottom: at.y + item.height }
    }
    /// A hold mark's ink across, in the root's x: the disc, in the middle of its box (`HoldIcon.inkWidth`).
    function holdInk(mark) {
        const b = root.box(mark)
        const air = (mark.width - mark.inkWidth) / 2
        return { left: b.left + air, right: b.right - air }
    }
    /// A drawn mark's ink across, in the root's x (`NavIcon.inkLeft` / `inkRight`, which `tst_iconink` holds to the
    /// pixels).
    function markInk(mark) {
        return { left: mark.mapToItem(root, Qt.point(mark.inkLeft, 0)).x,
                 right: mark.mapToItem(root, Qt.point(mark.inkRight, 0)).x }
    }
    function isGround(item) {
        return item.wordBaseline !== undefined && item.visible
    }
    function isHold(item) {
        return item.presses !== undefined && item.progress !== undefined && item.visible
    }
    /// The code chip of `host` saying `word`.
    function chipOf(host, word) {
        return root.find(host, item => item.word === word && item.markRoom !== undefined)
    }
    /// The visible label of `host` reading `text`.
    function labelOf(host, text) {
        return root.find(host, item => item.text === text && item.visible && item.implicitWidth > 0)
    }

    /// The words a card's measure measures: the branch's own name, or the local name under a remote's.
    function measuredName(chip) {
        return chip.trackOnName
            ? root.find(chip, item => item.text === chip.recName && item.wrapMode !== undefined)
            : root.find(chip, item => item.text === chip.mate.text && item.visible)
    }
    /// How far the measure's middle stands below the middle of those words' lines, and how many lines they take.
    function offMiddle(chip) {
        const track = root.box(root.find(chip, item => item.ahead !== undefined && item.visible))
        const name = root.measuredName(chip)
        const lines = root.box(name)
        return { lines: name.lineCount, off: (track.top + track.bottom) / 2 - (lines.top + lines.bottom) / 2 }
    }

    TestCase {
        name: "CodeSpan"
        when: windowShown

        function initTestCase() {
            heldAsk.open = true
            heldWordAsk.open = true
            tryVerify(() => heldAsk.settled && heldWordAsk.settled && heldPhrase.width > 0 && phrase.width > 0
                            && heldPush.width > 0 && dressedChip.width > 0
                            && bothLegs.width > 0)
        }

        /// A hold mark heading its word stands in the middle of the seat of the word's letters (`MarkSeat`), which
        /// ends where the word's ground starts — or the word itself, where it wears none: the seat's air is all that
        /// parts mark and word, never a row's step on top (デザイン規約 §アイコンの席 の名指し). An odd pixel goes to the
        /// seat's head. Within a pixel: the mark's box stands on a whole one.
        function test_a_hold_mark_heads_its_word_in_the_seat_of_its_letters() {
            const cell = MarkSeat.cell(Theme.fontMd)
            for (const [host, word, what] of [[heldPhrase, "commit", "the phrase's command"],
                                               [heldPush, "push -f", "the toolbar's command"],
                                               [heldAsk.pill, "push", "the pill's command"]]) {
                const mark = root.holdInk(root.find(host, root.isHold))
                const ground = root.box(root.find(host, item => root.isGround(item)
                                                           && item.parent.visible))
                const before = mark.left - (ground.left - cell)
                const after = ground.left - mark.right
                verify(after >= before - 0.01 && after <= before + 1.01,
                       what + ": the mark in the middle of the seat ending at the ground, air " + before.toFixed(2)
                       + " before and " + after.toFixed(2) + " after")
            }
            for (const [host, text, what] of [[heldWordAsk.pill, "Replace", "the pill's words"],
                                               [heldWords, "Discard hunk", "a button's words"]]) {
                const mark = root.holdInk(root.find(host, root.isHold))
                const word = root.box(root.labelOf(host, text))
                const before = mark.left - (word.left - cell)
                const after = word.left - mark.right
                verify(after >= before - 0.01 && after <= before + 1.01,
                       what + ": the mark in the middle of the seat ending at the words, air " + before.toFixed(2)
                       + " before and " + after.toFixed(2) + " after")
            }
        }

        /// A phrase's words stand on one baseline, a command's and a ref's in the code face as much as the words in the
        /// window's: centred each on its own box, a code face's line box stands its baseline elsewhere (Cascadia Mono a
        /// pixel over Noto Sans JP at 14px on Windows).
        function test_a_phrases_words_stand_on_one_baseline() {
            for (const [button, what] of [[heldPhrase, "held"], [phrase, "at rest"], [smallPhrase, "fontSm"],
                                          [largePhrase, "fontLg"]]) {
                const baseOf = item => item.mapToItem(root, Qt.point(0, item.baselineOffset)).y
                const words = root.labelOf(button, "2")
                verify(words !== null, what + ": the phrase's count")
                for (const [chip, name] of [[root.chipOf(button, "commit"), "the command"],
                                            [root.chipOf(button, "fly/jog"), "the ref"]]) {
                    verify(chip !== null, what + ": " + name)
                    fuzzyCompare(baseOf(chip), baseOf(words), 0.01, what + ": " + name + " on the words' baseline")
                }
            }
        }

        /// A hold mark heading its word stands as high over the word's baseline on a toolbar button, a pill and a
        /// phrase, the word code or not: on the capitals' middle of the words it heads (`WordFace.drawnCapitalMiddle`),
        /// to the pixel its box is rounded to.
        function test_a_hold_mark_stands_alike_over_every_word_it_heads() {
            const middleOf = host => {
                const mark = root.find(host, root.isHold)
                return mark.mapToItem(root, Qt.point(0, mark.height / 2)).y
            }
            const baseOf = item => item.mapToItem(root, Qt.point(0, item.baselineOffset)).y
            const headBaseOf = button => {
                const label = root.find(button, item => item.headBase !== undefined && item.visible)
                return label.mapToItem(root, Qt.point(0, label.headBase)).y
            }
            const heights = [
                ["the toolbar's command", headBaseOf(heldPush) - middleOf(heldPush)],
                ["a button's words", headBaseOf(heldWords) - middleOf(heldWords)],
                ["the pill's command", baseOf(root.chipOf(heldAsk.pill, "push")) - middleOf(heldAsk.pill)],
                ["the pill's words", baseOf(root.labelOf(heldWordAsk.pill, "Replace")) - middleOf(heldWordAsk.pill)],
                ["the phrase's command", baseOf(root.chipOf(heldPhrase, "commit")) - middleOf(heldPhrase)]]
            for (const [what, height] of heights)
                fuzzyCompare(height, heights[0][1], 0.5, what + ": " + height.toFixed(2) + " over its baseline, the "
                             + heights[0][0] + "'s " + heights[0][1].toFixed(2))
        }

        /// A menu row's code stands on the baseline of its words — the command and a name set as code as much as the
        /// sentence round a name: centred each on its own box, a code face's line box stands its baseline elsewhere
        /// (Cascadia Mono a pixel over Noto Sans JP at 14px on Windows). The words' line is there with no words too.
        function test_a_menu_rows_code_stands_on_its_words_baseline() {
            const baseOf = item => item.mapToItem(root, Qt.point(0, item.baselineOffset)).y
            const wordsBaseOf = row => baseOf(root.find(row, item => item.cutWords !== undefined))
            const read = []
            for (const [menu, at, rows] of [
                    [heldMenu, 10, [[menuRow, row => root.labelOf(row, "stash"), "a command before a sentence"]]],
                    [nameMenu, 300, [[commandNameRow, row => root.labelOf(row, "branch --delete"),
                                      "a command before a name"],
                                     [commandNameRow, row => root.chipOf(row, "fly/jog"), "a name after a command"],
                                     [wordsNameRow, row => root.chipOf(row, "fly/jog"), "a name after words"]]]]) {
                menu.offer(root, 900, at)
                tryVerify(() => rows.every(([row]) => row.visible && row.width > 0), undefined, "the card stands")
                for (const [row, partOf, what] of rows) {
                    const part = partOf(row)
                    read.push([what, part !== null ? baseOf(part) - wordsBaseOf(row) : NaN])
                }
                menu.dismiss()
            }
            for (const [what, off] of read)
                fuzzyCompare(off, 0, 0.01, what + ": " + off.toFixed(2) + " off the words' baseline")
        }

        /// A stopped operation's way out stands its command on the baseline of the sentence beside it, as a menu row
        /// stands its own (`test_a_menu_rows_code_stands_on_its_words_baseline`).
        function test_a_way_outs_command_stands_on_its_sentences_baseline() {
            tryVerify(() => exitRow.width > 0)
            const baseOf = item => item.mapToItem(root, Qt.point(0, item.baselineOffset)).y
            const command = root.labelOf(exitRow, "rebase --continue")
            const sentence = root.labelOf(exitRow, "Continue the rebase")
            verify(command !== null && sentence !== null, "the row draws its command and its sentence")
            fuzzyCompare(baseOf(command), baseOf(sentence), 0.01, "the command on the sentence's baseline")
        }

        /// Along a phrase, every gap is paid once: a word after a command's ground stands the half of the row's gap
        /// the ground left (the ground hangs into the other half), two words a whole gap apart, and a name behind its
        /// mark grounds from its seat's head a whole gap past the words — the seat holds the mark's air, so the ground
        /// hangs nothing into the gap before it (`CodeGround`).
        function test_a_phrase_pays_each_gap_once() {
            for (const [button, what] of [[heldPhrase, "held"], [phrase, "at rest"]]) {
                const head = root.chipOf(button, "commit")
                const tail = root.chipOf(button, "fly/jog")
                const headGround = root.box(root.find(head, root.isGround))
                const tailGround = root.box(root.find(tail, root.isGround))
                const count = root.box(root.labelOf(button, "2"))
                const words = root.find(button, item => item.text === "files to" && item.closed !== undefined)
                const wordsBox = root.box(words)
                fuzzyCompare(count.left - headGround.right, Theme.spaceXs / 2, 0.01,
                             what + ": the count half a gap past the command's ground")
                fuzzyCompare(wordsBox.left - count.right, Theme.spaceXs, 0.01,
                             what + ": the words a gap past the count")
                fuzzyCompare(tailGround.left - wordsBox.right, Theme.spaceXs, 0.01,
                             what + ": the name's ground a gap past the words")
                const mark = root.find(tail, item => item.inkLeft !== undefined && item.visible)
                compare(root.box(mark).left, tailGround.left, what + ": the name's mark seat at its ground's head")
            }
        }

        /// The refusal's `!` stands on its word's right shoulder the same in the toolbar and in the question bar's pill
        /// (デザイン規約 §git 用語のコード表記「`!` の席」; `PublishFlow.publishUnsure`): its ink half a gap over the
        /// ground the word stands on — a command's, or the one words with no chip would stand on
        /// (`WordFace.codeGroundTop`) — or half a gap inside the frame wherever the frame stands nearer: the frame wins
        /// (`WordShoulderMark.frameTop`). Read against each frame as drawn — the toolbar's 28px button and the pill —,
        /// and as far past the word's end on both.
        function test_the_refusals_mark_stands_alike_on_a_button_and_a_pill() {
            alertAsk.open = true
            alertWordAsk.open = true
            tryVerify(() => alertAsk.settled && alertWordAsk.settled && alertPush.width > 0 && alertResume.width > 0)
            const half = Theme.spaceXs / 2
            const bangOf = host => root.find(host, item => item.kind === "bang" && item.visible)
            const inkOf = host => {
                const bang = bangOf(host)
                const at = bang.mapToItem(root, Qt.point(bang.inkLeft, bang.inkTop))
                return { left: at.x, top: at.y, right: bang.mapToItem(root, Qt.point(bang.inkRight, 0)).x }
            }
            // A frame's inner edges, as drawn: the toolbar's lines inside its cell (`innerTop`), the pill's its own.
            const frameOf = host => host.innerTop !== undefined
                ? { top: root.box(host).top + host.innerTop, right: root.box(host).left + host.innerRight }
                : { top: root.box(host).top + Theme.borderWidth, right: root.box(host).right - Theme.borderWidth }
            const placed = (host, groundTop, end, what) => {
                const ink = inkOf(host)
                const frame = frameOf(host)
                const clear = ink.top - frame.top
                verify(clear >= half - 0.01, what + ": half a gap inside the frame's top, " + clear.toFixed(2))
                fuzzyCompare(ink.top, Math.max(groundTop - half, frame.top + half), 0.01,
                             what + ": half a gap over the ground or inside the frame, the frame winning — "
                             + (groundTop - ink.top).toFixed(2) + " over the ground, " + clear.toFixed(2)
                             + " under the frame")
                verify(ink.right <= frame.right - half + 0.01,
                       what + ": half a gap inside the frame's right, " + (frame.right - ink.right).toFixed(2))
                return ink.left - end
            }
            const commandOf = (host, frame, what) => {
                const ground = root.box(root.find(host, root.isGround))
                return placed(frame, ground.top, ground.right, what)
            }
            const toolbar = commandOf(alertPush, alertPush, "the toolbar's command")
            const pill = commandOf(alertAsk.pill, alertAsk.pill, "the pill's command")
            fuzzyCompare(pill, toolbar, 0.01, "as far past the ground's end")
            const wordsOf = (host, frame, word, what) => {
                const label = root.find(host, item => item.text === word && item.visible && item.baselineOffset > 0)
                const end = label.mapToItem(root, Qt.point(label.implicitWidth, label.baselineOffset))
                return placed(frame, WordFace.codeGroundTop(end.y, label.font.pixelSize), end.x, what)
            }
            const words = wordsOf(alertResume, alertResume, "Resume", "the toolbar's words")
            const pillWords = wordsOf(alertWordAsk.pill, alertWordAsk.pill, "Resume", "the pill's words")
            fuzzyCompare(pillWords, words, 0.01, "as far past their advance")
        }

        /// A menu row's hold mark stands in the card's head seat (`AppMenu.leadSeat`), apart from the words: the
        /// command's chip stands where it stands on a row with nothing to press through, so the card's chips keep one
        /// column, and the mark's ink stays clear of the chip's ground by the half gap the row's padding leaves it.
        function test_a_menu_rows_hold_mark_leaves_its_chip_in_the_column() {
            verify(heldMenu.offer())
            tryVerify(() => heldMenu.opened && heldMenuRow.width > 0 && menuRow.width > 0)
            const held = root.find(heldMenuRow, root.isGround)
            const bare = root.find(menuRow, root.isGround)
            fuzzyCompare(held.mapToItem(heldMenuRow, Qt.point(0, 0)).x, bare.mapToItem(menuRow, Qt.point(0, 0)).x, 0.01,
                         "the chip in the column")
            const mark = root.holdInk(root.find(heldMenuRow, root.isHold))
            verify(root.box(held).left - mark.right >= Theme.spaceXs / 2,
                   "the mark's ink clear of the chip's ground: " + (root.box(held).left - mark.right).toFixed(2))
            heldMenu.dismiss()
        }

        /// A front card's marks each take their seat (`MarkSeat`), so the name starts the padding in where the card
        /// wears no padlock — its seat gone with it, the frame's side of it given back to the padding where it does —
        /// the cloud's seat starts where the name ends, and the count stands half a gap past whatever ends the name:
        /// the cloud's seat, or the name itself once the cloud is gone.
        function test_a_cards_marks_take_their_seats_and_go_with_them() {
            const nameOf = chip => root.box(root.find(chip, item => item.text === "fly/jog"
                                                                  && item.wrapMode !== undefined))
            for (const [chip, what] of [[bareChip, "bare"], [cloudChip, "a cloud"], [countedChip, "a count"]]) {
                fuzzyCompare(nameOf(chip).left - root.box(chip).left, Theme.spaceXs, 0.01,
                             what + ": the name the padding in")
            }
            const picture = grabImage(root)
            const s = root.Window.window.devicePixelRatio
            // Where an item's ink runs, read off the picture: the columns of its box whose brightest pixel rises
            // halfway from the box's darkest column to its brightest.
            const inkOf = item => {
                const b = root.box(item)
                const columns = []
                for (let x = Math.floor(b.left * s); x < Math.ceil(b.right * s); x++) {
                    let brightest = 0
                    for (let y = Math.ceil(b.top * s); y < Math.floor(b.bottom * s); y++)
                        brightest = Math.max(brightest, picture.red(x, y), picture.green(x, y), picture.blue(x, y))
                    columns.push([x, brightest])
                }
                const dark = Math.min(...columns.map(column => column[1]))
                const peak = Math.max(...columns.map(column => column[1]))
                const inked = columns.filter(column => column[1] > (dark + peak) / 2)
                return { left: inked[0][0] / s, right: (inked[inked.length - 1][0] + 1) / s }
            }
            for (const [chip, what] of [[lockedChip, "a padlock"], [dressedChip, "every mark"]]) {
                const lock = root.find(chip, item => item.kind === "lock" && item.visible)
                const seat = root.box(lock)
                const ink = inkOf(lock)
                const frame = root.box(chip).left
                verify(seat.left - frame < Theme.spaceXs, what + ": the seat's frame side given back to the padding, "
                       + (seat.left - frame))
                verify(ink.left - frame >= Theme.spaceXs,
                       what + ": the padding parts the padlock's ink from the frame, " + (ink.left - frame))
                fuzzyCompare(ink.left - seat.left, seat.right - ink.right, 1.01, what + ": the padlock's ink mid-seat")
                compare(root.box(lock).right, nameOf(chip).left, what + ": the padlock's seat ends at the name")
            }
            for (const [chip, what] of [[cloudChip, "a cloud"], [countedChip, "a count"],
                                        [dressedChip, "every mark"]]) {
                const cloud = root.find(chip, item => item.kind === "remote" && item.visible)
                compare(root.box(cloud).left, nameOf(chip).right, what + ": the cloud's seat starts at the name's end")
            }
            const count = chip => root.box(root.find(chip, item => item.text === "+1" && item.visible))
            for (const [chip, what] of [[countedChip, "a count"], [dressedChip, "every mark"]]) {
                const cloud = root.box(root.find(chip, item => item.kind === "remote" && item.visible))
                fuzzyCompare(count(chip).left - cloud.right, Theme.spaceXs / 2, 0.01,
                             what + ": the count half a gap past the cloud's seat")
            }
            countedChip.records = [Chips.chip("branch", "fly/jog"), Chips.chip("tag", "v1.0")]
            countedChip.layOutNow()
            fuzzyCompare(count(countedChip).left - nameOf(countedChip).right, Theme.spaceXs / 2, 0.01,
                         "the cloud gone, the count half a gap past the name")
            countedChip.records = [Chips.chip("branch", "fly/jog", { "hasRemote": true }), Chips.chip("tag", "v1.0")]
        }

        /// A wrapped name steps its frame by its own lines (`RefChip.linesAfterFirst`): the line under it stands as
        /// far off its last line as off a one-line name, however many lines the name runs to.
        function test_a_wrapped_names_lines_step_the_frame_as_they_step_data() {
            return [{ tag: "one face", chip: readingBranch },
                    { tag: "a later line in faces it falls back to", chip: readingTall }]
        }
        function test_a_wrapped_names_lines_step_the_frame_as_they_step(data) {
            tryVerify(() => data.chip.width > 0 && readRemote.width > 0)
            data.chip.layOutNow()
            readRemote.layOutNow()
            const gapUnder = chip => {
                const name = root.find(chip, item => item.text === chip.recName && item.wrapMode !== undefined)
                const words = root.find(chip, item => item.text === chip.mate.text && item.visible)
                return { lines: name.lineCount, gap: root.box(words).top - root.box(name).bottom }
            }
            const wrapped = gapUnder(data.chip)
            const oneLine = gapUnder(readRemote)
            verify(wrapped.lines > 1, "the long name wrapped")
            compare(oneLine.lines, 1, "the short name took one line")
            fuzzyCompare(wrapped.gap, oneLine.gap, 0.01, "the line under the name, off the name's last line")
        }

        /// A card whose name reads something keeps its ahead / behind clear of the words on its line, a step apart
        /// (`RefChip.trackRoom`), however long the name: on the name's own line, the name wraps short of it; on the
        /// line under it, the reading's words wrap short of it, and the frame grows by their lines as they step them
        /// (`RefChip.linesAfterFirst`): it stands as far off the last line of a reading run on as off a reading of one.
        function test_a_cards_measure_stands_clear_of_the_words_on_its_line() {
            tryVerify(() => readingBranch.width > 0 && readRemote.width > 0)
            readingBranch.layOutNow()
            readRemote.layOutNow()
            const trackOf = chip => root.box(root.find(chip, item => item.ahead !== undefined && item.visible))
            for (const [chip, words, what] of [
                    [readingBranch, root.find(readingBranch, item => item.text === readingBranch.recName
                                                                     && item.wrapMode !== undefined), "the name"],
                    [readRemote, root.find(readRemote, item => item.text === readRemote.mate.text
                                                                && item.visible), "the reading"]]) {
                const track = trackOf(chip)
                const frame = root.box(chip)
                verify(root.box(words).right + Theme.spaceSm <= track.left + 0.01,
                       what + " ends at " + root.box(words).right.toFixed(2) + ", the measure starts at "
                       + track.left.toFixed(2))
                verify(track.right <= frame.right - Theme.spaceXs + 0.01, what + ": the measure inside the frame")
            }
            const roomUnder = chip => {
                const words = root.find(chip, item => item.text === chip.mate.text && item.visible)
                return { lines: words.lineCount, room: root.box(chip).bottom - root.box(words).bottom }
            }
            const oneLine = roomUnder(readingBranch)
            compare(oneLine.lines, 1, "the short reading took one")
            for (const [chip, what] of [[readRemote, "one face"],
                                        [readTall, "a later line in faces it falls back to"]]) {
                chip.layOutNow()
                const runOn = roomUnder(chip)
                verify(runOn.lines > 1, what + ": the long reading ran on to more lines")
                fuzzyCompare(runOn.room, oneLine.room, 0.01, what + ": the frame off the reading's last line")
            }
        }

        /// A card's measure stands in the middle of the name it measures where that name runs on to more lines, as it
        /// stands level with a name of one line (`RefChip.mateTrack`, user decision): beside the branch's own name,
        /// and beside the local name under a remote's — its legs one under the other, a chip's line apart, the arrows
        /// in one column (`RefChip.trackStacked`, user decision), and side by side beside a name of one line.
        function test_a_cards_measure_stands_in_the_middle_of_the_name_it_measures() {
            tryVerify(() => readingBranch.width > 0 && readRemote.width > 0 && readingShort.width > 0
                            && readShort.width > 0 && readingTall.width > 0 && readTall.width > 0)
            for (const chip of [readingBranch, readRemote, readingShort, readShort, readingTall, readTall])
                chip.layOutNow()
            const offMiddle = chip => root.offMiddle(chip)
            for (const [wrapped, oneLine, what] of [[readingBranch, readingShort, "the branch's own name"],
                                                    [readRemote, readShort, "the local name under a remote's"],
                                                    [readingTall, readingShort, "the branch's own, taller later"],
                                                    [readTall, readShort, "the local one, taller later"]]) {
                const runOn = offMiddle(wrapped)
                const level = offMiddle(oneLine)
                verify(runOn.lines > 1, what + ": the long name ran on to more lines")
                compare(level.lines, 1, what + ": the short name took one")
                // Half a pixel: each stands on a whole one.
                verify(Math.abs(runOn.off - level.off) <= 0.51, what + ": the measure stands " + runOn.off.toFixed(2)
                       + " off the middle of the lines, " + level.off.toFixed(2) + " off a line of its own")
                const legsOf = chip => root.findAll(root.find(chip, item => item.ahead !== undefined && item.visible),
                                                    item => item.turn !== undefined && item.count !== undefined
                                                            && item.visible).map(leg => root.box(leg))
                const stacked = legsOf(wrapped)
                compare(stacked.length, 2, what + ": both legs")
                verify(wrapped.trackStacked, what + ": the legs stacked beside the name run on")
                fuzzyCompare(stacked[1].top - stacked[0].top, Theme.fontChipLine, 0.5,
                             what + ": a chip's line apart")
                fuzzyCompare(stacked[1].left, stacked[0].left, 0.01, what + ": the arrows in one column")
                const side = legsOf(oneLine)
                verify(!oneLine.trackStacked, what + ": side by side beside a name of one line")
                fuzzyCompare(side[1].top, side[0].top, 0.5, what + ": on one line")
            }
        }

        /// A name too long for its measure's legs side by side, short enough for one line beside them stacked, stands
        /// in the middle of the two legs (`RefChip.stackDown`, user decision) as a name of one line stands level with
        /// the legs side by side: beside the branch's own name, and beside the local name under a remote's.
        function test_a_name_of_one_line_stands_in_the_middle_of_its_stacked_measure() {
            tryVerify(() => readingEdge.width > 0 && readEdge.width > 0 && readingShort.width > 0
                            && readShort.width > 0)
            for (const [edge, level, what] of [[readingEdge, readingShort, "the branch's own name"],
                                               [readEdge, readShort, "the local name under a remote's"]]) {
                let width = 400
                edge.maxWidth = width
                while (width > 60 && !(edge.trackStacked && root.measuredName(edge).lineCount === 1)) {
                    width -= 1
                    edge.maxWidth = width
                }
                verify(width > 60, what + ": a width that stacks the legs beside a name of one line")
                edge.layOutNow()
                level.layOutNow()
                const track = root.find(edge, item => item.ahead !== undefined && item.visible)
                verify(waitForItemPolished(track), what + ": the measure laid out")
                const legs = root.findAll(track, item => item.turn !== undefined && item.count !== undefined
                                                         && item.visible).map(leg => root.box(leg))
                compare(legs.length, 2, what + ": both legs")
                fuzzyCompare(legs[1].top - legs[0].top, Theme.fontChipLine, 0.5, what + ": a line apart")
                const stacked = root.offMiddle(edge)
                const side = root.offMiddle(level)
                compare(stacked.lines, 1, what + ": the name on one line")
                // Half a pixel: each stands on a whole one.
                verify(Math.abs(stacked.off - side.off) <= 0.51, what + ": the legs' middle stands "
                       + stacked.off.toFixed(2) + " off the name's, " + side.off.toFixed(2) + " side by side")
            }
        }

        /// A branch's ahead / behind: each leg its arrow's cell and its count with no step between, the two legs a gap
        /// apart, and a leg not drawn takes its gap with it.
        function test_a_tracks_legs_are_a_gap_apart_and_go_with_their_gap() {
            const legsOf = track => root.findAll(track, item => item.turn !== undefined && item.count !== undefined
                                                              && item.visible)
            for (const [track, what] of [[aheadOnly, "ahead"], [behindOnly, "behind"]]) {
                const legs = legsOf(track)
                compare(legs.length, 1, what + ": one leg")
                compare(track.implicitWidth, legs[0].implicitWidth, what + ": no gap for the leg not drawn")
            }
            const legs = legsOf(bothLegs)
            compare(legs.length, 2, "both legs")
            fuzzyCompare(root.box(legs[1]).left - root.box(legs[0]).right, Theme.spaceXs, 0.01, "a gap apart")
            for (const leg of legs) {
                const arrow = root.find(leg, item => item.kind === "arrow")
                const count = root.find(leg, item => item.text === String(leg.count))
                compare(root.box(count).left, root.box(arrow).left + arrow.wordCell, "the count right after its arrow")
            }
        }
    }
}
