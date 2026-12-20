import QtQuick
import QtTest
import platitude.ui
import platitude.ui.hover
import platitude.ui.nav
import "turn.js" as Turn

// The left menu's eyes (`NavEye`), pressed by a real pointer: a row's press area and a heading's cover the whole line,
// so the eye has to stand over it to take its own click — and a click beside it is still the row's, or the fold's.
Item {
    id: root
    width: 700
    height: 240

    HandWatch { id: hand }
    // The window's tooltip, as `Main` keeps it.
    TipSeat {
        host: root
        hand: hand
    }
    // The panel's keeper through a read, with no list of rows to weigh here.
    readonly property RowKeep keep: RowKeep { hand: hand }

    Column {
        id: menu
        width: 260

        NavHeader {
            id: heading
            width: 260
            height: Theme.rowHeight
            kind: "branch"
            caption: "BRANCHES"
            count: 3
            eye: "shown"
            paneHand: hand
            rows: rows
        }
        Column {
            id: rows
            width: 260
            NavItemDelegate {
                id: hidden
                index: 0
                name: "feature"
                full: "feature"
                oid_hex: ""
                change: ""
                bucket: ""
                orig_path: ""
                orig_name: ""
                is_head: false
                has_remote: false
                only_remote: false
                has_pr: false
                depth: 0
                folder: true
                eol_mark: false
                counts: ({ "ahead": 0, "behind": 0, "level": true })
                graph_eye: "hidden"
                wont_open: ""
                listWidth: 260
                height: Theme.rowHeight
                paneHand: hand
                kindHint: "branch"
                leadRoom: NavColumns.eyeLead
            }
            NavItemDelegate {
                id: shown
                index: 1
                name: "topic-a"
                full: "feature/topic-a"
                oid_hex: "c0ffee"
                change: ""
                bucket: ""
                orig_path: ""
                orig_name: ""
                is_head: false
                has_remote: true
                only_remote: false
                has_pr: false
                depth: 1
                folder: false
                eol_mark: false
                counts: ({ "ahead": 0, "behind": 0, "level": true })
                graph_eye: "shown"
                wont_open: ""
                listWidth: 260
                height: Theme.rowHeight
                paneHand: hand
                kindHint: "branch"
                leadRoom: NavColumns.eyeLead
            }
            NavItemDelegate {
                id: standing
                index: 2
                name: "main"
                full: "main"
                oid_hex: "c0ffee"
                change: ""
                bucket: ""
                orig_path: ""
                orig_name: ""
                is_head: true
                has_remote: false
                only_remote: false
                has_pr: false
                depth: 0
                folder: false
                eol_mark: false
                counts: ({ "ahead": 0, "behind": 0, "level": true })
                graph_eye: "hidden"
                wont_open: ""
                listWidth: 260
                height: Theme.rowHeight
                paneHand: hand
                kindHint: "branch"
                leadRoom: NavColumns.eyeLead
            }
            NavItemDelegate {
                id: locked
                index: 3
                name: "hotfix"
                full: "C:/worktrees/hotfix"
                oid_hex: "c0ffee"
                change: "LOCKED"
                bucket: "hotfix/urgent"
                orig_path: ""
                orig_name: ""
                is_head: false
                has_remote: false
                only_remote: false
                has_pr: false
                depth: 0
                folder: false
                eol_mark: false
                counts: ({ "ahead": 0, "behind": 0, "level": true })
                graph_eye: "shown"
                wont_open: ""
                listWidth: 260
                paneHand: hand
                kindHint: "worktree"
                leadRoom: NavColumns.eyeLead
            }
        }
    }

    SignalSpy { id: headToggled; target: heading; signalName: "graphToggled" }
    SignalSpy { id: headFolded; target: heading; signalName: "toggled" }
    SignalSpy { id: hiddenToggled; target: hidden; signalName: "graphToggled" }
    SignalSpy { id: hiddenClicked; target: hidden; signalName: "rowClicked" }
    SignalSpy { id: shownToggled; target: shown; signalName: "graphToggled" }
    SignalSpy { id: shownClicked; target: shown; signalName: "rowClicked" }
    SignalSpy { id: shownAsked; target: shown; signalName: "factsAsked" }
    SignalSpy { id: shownLed; target: shown; signalName: "activateRequested" }
    SignalSpy { id: lockedAsked; target: locked; signalName: "factsAsked" }

    TestCase {
        id: testCase
        name: "RowEye"
        when: windowShown

        function init() {
            shown.pointedTipRow = -1
            shown.pooled = false
            shown.graph_eye = "shown"
            shown.opensFacts = false
            shown.rowKey = shown.openKey = shown.editKey = ""
            locked.pointedTipRow = -1
            locked.graph_eye = "shown"
            locked.opensFacts = false
            locked.rowKey = locked.openKey = ""
            heading.eye = "shown"
            menu.y = 0
            mouseMove(root, root.width - 1, root.height - 1)
            tryVerify(() => !Tips.box.visible, undefined, "no box left from the case before")
            for (const spy of [headToggled, headFolded, hiddenToggled, hiddenClicked, shownToggled, shownClicked,
                               shownLed, shownAsked, lockedAsked])
                spy.clear()
        }

        /// Where the row's eye stands, in the row's own coordinates.
        function eyeAt(row) {
            return row.graphEye.mapToItem(row, row.graphEye.width / 2, row.graphEye.height / 2)
        }

        function test_a_hidden_row_keeps_its_eye_and_the_eye_takes_its_click() {
            verify(hidden.graphEye !== null, "a hidden row's eye stands without a hand on it")
            const at = eyeAt(hidden)
            verify(at.x < NavColumns.rowAt(0, NavColumns.eyeLead), "ahead of the row's columns")
            mouseClick(hidden, at.x, at.y)
            compare(hiddenToggled.count, 1, "the eye's own press")
            compare(hiddenToggled.signalArguments[0][0], "feature")
            compare(hiddenToggled.signalArguments[0][1], true, "a folder row toggles the folder")
            compare(hiddenClicked.count, 0, "not the row's click under it")
        }

        function test_a_shown_row_puts_its_eye_out_under_the_hand() {
            verify(shown.graphEye === null, "no eye on a shown row at rest")
            shown.pointedTipRow = shown.index
            verify(shown.graphEye !== null, "out under the hand")
            const at = eyeAt(shown)
            mouseClick(shown, at.x, at.y)
            compare(shownToggled.count, 1)
            compare(shownToggled.signalArguments[0][0], "feature/topic-a")
            compare(shownToggled.signalArguments[0][1], false)
            compare(shownClicked.count, 0, "not the row's click under it")
        }

        /// Two quick presses on the eye turn it and back: the row's own double-click, which switches to the branch,
        /// is made of neither.
        function test_two_quick_presses_on_an_eye_do_not_lead_where_the_row_leads() {
            const middle = shown.height / 2
            mouseMove(shown, NavColumns.eyeMiddle, middle)
            tryVerify(() => shown.graphEye !== null && shown.graphEye.lit)
            mouseDoubleClickSequence(shown, NavColumns.eyeMiddle, middle)
            compare([shownToggled.count, shownClicked.count, shownLed.count], [2, 0, 0])
            mouseDoubleClickSequence(shown, 100, middle)
            compare(shownLed.count, 1, "beside it they do")
        }

        /// The mark of `kind` drawn under `item`.
        function markOf(item, kind) {
            const stack = [item]
            while (stack.length > 0) {
                const at = stack.pop()
                if (at instanceof NavIcon && at.kind === kind && at.visible)
                    return at
                for (const child of at.children)
                    stack.push(child)
            }
            return null
        }

        /// The words `text` as drawn under `item`.
        function wordsOf(item, text) {
            const stack = [item]
            while (stack.length > 0) {
                const at = stack.pop()
                if (at.text === text && at.visible)
                    return at
                for (const child of at.children)
                    stack.push(child)
            }
            return null
        }

        /// How strong `item` is drawn, with all it stands in.
        function strength(item) {
            let strong = 1
            for (let at = item; at !== null && at !== root; at = at.parent)
                strong *= at.opacity
            return strong
        }

        /// A row's eye is drawn to the name's letters, as the cloud beside it is: one scale, one line.
        function test_a_rows_eye_is_as_large_as_its_cloud() {
            shown.pointedTipRow = shown.index
            const cloud = markOf(shown, "remote")
            const eye = markOf(shown.graphEye, "eye")
            verify(cloud !== null && eye !== null)
            compare(eye.unit, cloud.unit)
            compare(eye.pen, cloud.pen)
            const middle = mark => mark.mapToItem(shown, 0, mark.inkTop + mark.inkDown / 2).y
            fuzzyCompare(middle(eye), middle(cloud), 1)
        }

        /// A worktree's state and its eye hold one frame by turns, so the name begins where a list of plain names does:
        /// the state at rest, the eye under the hand.
        function test_a_worktrees_state_gives_its_frame_to_the_eye_under_the_hand() {
            const lock = markOf(locked, "lock")
            verify(lock !== null, "the padlock at rest")
            verify(locked.graphEye === null)
            verify(markOf(locked, "slash") === null, "nothing shared on a row the graph draws")
            locked.pointedTipRow = locked.index
            verify(markOf(locked, "lock") === null, "gone under the hand")
            verify(markOf(locked.graphEye, "eye") !== null, "the eye in its place")
        }

        /// Hidden, with the hand off it, the row says both: the state, whole, and the struck eye either side of a line,
        /// as dim as a hidden row's eye, clear of the name. Under the hand it is the eye alone.
        function test_a_hidden_worktree_says_its_state_and_its_eye() {
            locked.graph_eye = "hidden"
            const lock = markOf(locked, "lock")
            const line = markOf(locked, "slash")
            const eye = markOf(locked, "eye-off")
            verify(lock !== null && line !== null && eye !== null)
            verify(!lock.struck, "a struck padlock reads as an unlocked one")
            verify(locked.graphEye === null, "no press to take without a hand")
            const at = mark => mark.mapToItem(root, (mark.inkLeft + mark.inkRight) / 2, mark.inkTop + mark.inkDown / 2)
            verify(at(lock).x < at(line).x && at(line).x < at(eye).x)
            verify(at(lock).y < at(line).y && at(line).y < at(eye).y)
            compare(lock.parent.parent.parent.opacity, Metrics.dimFade)
            verify(eye.mapToItem(root, eye.inkRight, 0).x < NavColumns.rowAt(0, NavColumns.eyeLead), "off the name")
            locked.pointedTipRow = locked.index
            verify(markOf(locked, "lock") === null && markOf(locked, "slash") === null)
            verify(markOf(locked.graphEye, "eye-off") !== null)
        }

        /// A hidden row's eye stands as dim as the words beside it until the hand is on the row, then at full strength.
        function test_a_hidden_rows_eye_lights_under_the_hand() {
            const tint = NavKinds.of("branch").tint
            const rests = hidden.graphEye.toneFade
            compare(rests, Metrics.dimFade, "at rest")
            compare(hidden.graphEye.tone, tint)
            hidden.pointedTipRow = hidden.index
            compare(hidden.graphEye.toneFade, 1, "under the hand")
            compare(hidden.graphEye.tone, tint)
            hidden.pointedTipRow = -1
            compare(hidden.graphEye.toneFade, rests)
        }

        /// A hidden row's words light with its eye, a folder's too, which opens nothing to be read.
        function test_a_hidden_rows_words_light_with_its_eye() {
            const arrow = markOf(hidden, "chevron")
            verify(hidden.folder && hidden.dimmed, "at rest")
            compare(strength(arrow), Metrics.dimFade)
            hidden.pointedTipRow = hidden.index
            verify(!hidden.dimmed, "under the hand")
            compare(strength(arrow), 1)
            compare(hidden.graphEye.toneFade, 1)
            hidden.pointedTipRow = -1
            verify(hidden.dimmed)
        }

        /// A row whose name is being typed keeps to its box: a shown one puts no eye out beside it, a hidden one says
        /// what it says at rest.
        function test_a_row_being_named_puts_no_eye_out() {
            shown.pointedTipRow = shown.index
            verify(shown.graphEye !== null)
            shown.rowKey = shown.editKey = "branch:feature/topic-a"
            verify(shown.editing && shown.graphEye === null)
            shown.editKey = ""
            verify(shown.graphEye !== null, "back with the row's own line")
            // …and a hidden one's says nothing.
            shown.pointedTipRow = -1
            shown.graph_eye = "hidden"
            shown.editKey = shown.rowKey
            mouseMove(shown, NavColumns.eyeMiddle, Theme.rowHeight / 2)
            tryVerify(() => shown.graphEye !== null && shown.graphEye.lit)
            compare(Turn.deciding(testCase, Hovers), [], "nothing hover puts out is on its way")
            verify(!Tips.box.visible)
        }

        /// Each eye says what its press takes: a section whole, a folder with what is in it, one thing by its name as
        /// code behind its kind's mark — the words the row's menu says.
        function test_an_eye_names_what_it_takes() {
            compare(heading.sectionEye.tip, "Hide all branches")
            heading.eye = "hidden"
            compare(heading.sectionEye.tip, "Show all branches")
            compare(hidden.graphEye.tip, "Show all in feature/")
            shown.pointedTipRow = shown.index
            compare(shown.graphEye.tip, "Hide feature/topic-a")
            compare(shown.graphEye.tipMarks, [["Hide ".length, "branch", undefined, "feature/topic-a".length]])
            compare(shown.graphEye.Accessible.name, shown.graphEye.tip)
        }

        function boxSays(words, why) {
            tryVerify(() => Tips.box.visible && Tips.box.text === words, undefined, why)
        }

        /// Where the box out stands in `item`'s coordinates, once it has its words' size.
        function boxIn(item) {
            const box = Tips.box
            tryVerify(() => box.width === box.implicitWidth && box.height === box.implicitHeight, undefined,
                      "the box takes its words' size")
            return box.background.mapToItem(item, Qt.rect(0, 0, box.width, box.height))
        }
        /// The box stands on `row`'s eye, over it with no gap for the hand to cross.
        function verifyOverItsEye(row) {
            const at = boxIn(row.graphEye)
            fuzzyCompare(at.y + at.height, 0, 0.5, "its foot on the eye's top")
            verify(at.x < row.graphEye.width / 2 && at.x + at.width > row.graphEye.width / 2, "over it")
        }

        /// What a row says is of what the hand is on: on the eye what pressing that does, over the eye; on the name the
        /// name in full, beside the row — back and forth without leaving the row.
        function test_a_row_says_what_the_hand_is_on() {
            menu.y = 60
            const at = eyeAt(hidden)
            mouseMove(hidden, at.x, at.y)
            boxSays("Show all in feature/", "on the eye")
            verifyOverItsEye(hidden)
            mouseMove(hidden, 100, at.y)
            boxSays("feature", "on the name, the hand having come off the eye")
            verify(boxIn(root).x >= hidden.width, "out of the list")
            mouseMove(hidden, at.x, at.y)
            boxSays("Show all in feature/", "back on the eye")
            verifyOverItsEye(hidden)
        }

        function test_the_hand_walks_from_an_eye_into_its_box_data() {
            return [
                // Its own name is said on a rest on it, a hair's breadth of the walk.
                { "tag": "a folder", "row": hidden, "says": "Show all in feature/", "name": "feature/" },
                // Its eye is out only with the hand on the row.
                { "tag": "a shown row", "row": shown, "says": "Hide feature/topic-a", "name": "feature/topic-a" },
                // Its lines say a path, asked for from the row's own line too.
                { "tag": "an open worktree", "row": locked, "says": "Hide hotfix", "name": "hotfix" },
            ]
        }
        /// The name in the box is there to be copied (デザイン規約 §hover のツールチップ「hover が出した字は選べて、コピー
        /// できる」): the hand goes from the eye to it aslant, over the row's own name, and the box, the eye and the row
        /// stand for as long as it is in there.
        function test_the_hand_walks_from_an_eye_into_its_box(data) {
            const row = data.row
            menu.y = 60
            locked.opensFacts = true
            locked.rowKey = locked.openKey = "worktree:hotfix"
            const middle = Theme.rowHeight / 2
            mouseMove(row, NavColumns.eyeMiddle, middle)
            boxSays(data.says, "on the eye")
            verifyOverItsEye(row)
            const box = Tips.box
            const words = box.contentItem
            const nameAt = words.mapToItem(row, words.width - 4, words.height / 2)
            const across = NavColumns.rowAt(0, NavColumns.eyeLead) + 4
            mouseMove(row, across, 4)
            verify(row.stillPointed && !row.eyePointed, "on the row's own name")
            compare([box.visible, box.text], [true, data.says], "the box waits for a hand on its way")
            mouseMove(row, nameAt.x, nameAt.y)
            tryVerify(() => words.pointed, undefined, "the hand is on the words")
            compare(Turn.deciding(testCase, Hovers), [], "nothing hover puts out is on its way")
            compare([box.visible, box.text], [true, data.says])
            verify(row.graphEye !== null && row.pointed, "the eye the box hangs off, and the row lit")
            // A press on the name and a sweep back over it: what a copy takes.
            mouseDoubleClickSequence(row, nameAt.x, nameAt.y)
            verify(words.copiedText() !== "" && data.name.indexOf(words.copiedText()) >= 0,
                   "taken: " + words.copiedText())
            mouseMove(root, root.width - 1, root.height - 1)
            tryVerify(() => !box.visible && !row.pointed, undefined, "let go of with the hand out of it")
            locked.openKey = ""
            compare(row.graphEye !== null, row.graph_eye === "hidden", "a shown row's eye goes with it")
        }

        /// A key that opens the row's name box takes a shown row's eye away with its box out, and the row lets go of
        /// both: nothing keeps it lit once the hand is elsewhere.
        function test_an_eye_taken_away_under_its_box_leaves_nothing_standing() {
            menu.y = 60
            mouseMove(shown, NavColumns.eyeMiddle, Theme.rowHeight / 2)
            boxSays("Hide feature/topic-a", "on the eye")
            shown.rowKey = shown.editKey = "branch:feature/topic-a"
            verify(shown.graphEye === null)
            tryVerify(() => !Tips.box.visible, undefined, "the box goes with it")
            mouseMove(root, root.width - 1, root.height - 1)
            tryVerify(() => !shown.pointed)
            shown.editKey = ""
        }

        /// A row that opens to say its name is opened by a hand on its line, not by one on its eye: one pointer opens
        /// one thing.
        function test_a_hand_on_the_eye_does_not_open_the_row() {
            shown.opensFacts = true
            shown.rowKey = "branch:feature/topic-a"
            verify(shown.expands && !shown.factsOpen)
            const middle = shown.height / 2
            mouseMove(shown, NavColumns.eyeMiddle, middle)
            boxSays("Hide feature/topic-a", "what the eye does")
            compare(Tips.box.contentItem.marks, [["Hide ".length, "branch", undefined, "feature/topic-a".length]])
            compare(shownAsked.signalArguments[shownAsked.count - 1][0], false, "no rest is left counting")
            mouseMove(shown, 100, middle)
            tryVerify(() => shownAsked.signalArguments[shownAsked.count - 1][0] === true, undefined,
                      "from its line it is")
        }

        /// An open row stays open under a hand on its eye, which has not left it, and the box says the eye's words over
        /// the eye in place of the lines' own — a worktree's path, asked for anywhere else on the row.
        function test_an_open_row_gives_its_box_to_the_eye() {
            menu.y = 60
            locked.opensFacts = true
            locked.rowKey = locked.openKey = "worktree:hotfix"
            verify(locked.factsOpen)
            const middle = Theme.rowHeight / 2
            mouseMove(locked, 100, middle)
            boxSays("C:/worktrees/hotfix", "on the name")
            mouseMove(locked, NavColumns.eyeMiddle, middle)
            boxSays("Hide hotfix", "on the eye")
            verifyOverItsEye(locked)
            verify(lockedAsked.count > 0 && lockedAsked.signalArguments.every(asked => asked[0]), "never let go of")
            mouseMove(locked, 100, middle)
            boxSays("C:/worktrees/hotfix", "back on the name")
        }

        /// A row pooled with the hand on its eye lets go as it goes, and says nothing after: Qt takes the hover off
        /// the eye in its own time, when the row may stand open under the hand in another delegate.
        function test_a_pooled_row_lets_go_of_nothing_later() {
            shown.graph_eye = "hidden"
            shown.opensFacts = true
            shown.rowKey = shown.openKey = "branch:feature/topic-a"
            mouseMove(shown, NavColumns.eyeMiddle, Theme.rowHeight / 2)
            boxSays("Show feature/topic-a", "on the eye")
            shown.ListView.pooled()
            compare(shownAsked.signalArguments[shownAsked.count - 1][0], false, "let go of as it went")
            shownAsked.clear()
            verify(shown.graphEye.lit, "the hover is Qt's to take off")
            mouseMove(root, root.width - 1, 5)
            tryVerify(() => !shown.graphEye.lit)
            compare(shownAsked.count, 0)
        }

        /// …and used again at once for another row, it is dark: the box was the row's before.
        function test_a_row_used_again_does_not_carry_the_light_of_its_box() {
            menu.y = 60
            mouseMove(shown, NavColumns.eyeMiddle, Theme.rowHeight / 2)
            boxSays("Hide feature/topic-a", "on the eye")
            shown.ListView.pooled()
            shown.ListView.reused()
            compare([shown.pointed, shown.graphEye], [false, null])
        }

        /// Every mark in the column of eyes stands on one line down its middle, whatever its size: the eyes, and the
        /// state an eye takes the place of.
        function test_the_column_of_eyes_has_one_middle() {
            shown.pointedTipRow = shown.index
            const middleOf = mark => mark.mapToItem(root, mark.inkLeft + mark.inkWidth / 2, 0).x
            for (const eye of [heading.sectionEye, hidden.graphEye, shown.graphEye, standing.graphEye])
                fuzzyCompare(middleOf(eye.contentItem), NavColumns.eyeMiddle, 0.01)
            for (const [state, wont, kind] of [["LOCKED", "", "lock"], ["PRUNABLE", "gone", "bang"],
                                               ["MAIN", "", "home"]]) {
                locked.change = state
                locked.wont_open = wont
                fuzzyCompare(middleOf(markOf(locked, kind)), NavColumns.eyeMiddle, 0.01, kind)
            }
            locked.change = "LOCKED"
            locked.wont_open = ""
            verify(markOf(hidden.graphEye, "eye-off").inkAcross < markOf(heading.sectionEye, "eye").inkAcross)
        }

        /// A heading's chevron stands a seat gap past the eye, ink to ink.
        function test_the_chevron_stands_a_gap_past_the_eye() {
            const chevron = markOf(heading, "chevron")
            const eye = heading.sectionEye
            const gap = chevron.mapToItem(root, chevron.inkLeft, 0).x
                      - eye.contentItem.mapToItem(root, eye.contentItem.inkRight, 0).x
            fuzzyCompare(gap, NavColumns.seatGap, 1)
            // Lit, the eye's wash stands clear of it too; the press reaches further than the wash.
            const wash = eye.background
            const washEnds = eye.mapToItem(root, wash.x + wash.width, 0).x
            verify(chevron.mapToItem(root, chevron.inkLeft, 0).x - washEnds >= 2, "the wash off the chevron")
            verify(wash.width < eye.width)
        }

        function test_a_click_beside_the_eye_is_the_rows() {
            mouseClick(hidden, 40, hidden.height / 2)
            compare(hiddenToggled.count, 0)
            compare(hiddenClicked.count, 1, "the row's own click")
        }

        /// A hidden row steps down whole, but for the branch HEAD is on: the graph draws that one whatever is hidden.
        function test_a_hidden_row_is_dimmed_but_the_branch_head_is_on() {
            verify(hidden.offGraph)
            verify(!shown.offGraph)
            verify(!standing.offGraph)
            verify(standing.graphEye !== null, "its eye says it is hidden all the same")
        }

        /// A heading's eye stands at rest, a step down, and lights while the hand is on the heading or on its rows.
        function test_a_headings_eye_lights_with_the_hand_in_its_section() {
            const eye = heading.sectionEye
            verify(eye.visible)
            verify(!eye.handNear, "at rest")
            mouseMove(heading, 40, heading.height / 2)
            tryVerify(() => eye.handNear, undefined, "on the heading")
            mouseMove(shown, 40, shown.height / 2)
            verify(eye.handNear, "on a row under it")
            mouseMove(root, root.width - 1, 5)
            tryVerify(() => !eye.handNear, undefined, "beside the panel")
        }

        /// A read that moves the sections under a still hand takes the light along, as it does the rows': the hand is
        /// weighed against where the section stands now.
        function test_a_headings_eye_follows_a_still_hand_as_the_sections_move() {
            mouseMove(shown, 100, shown.height / 2)
            tryVerify(() => heading.handNear && shown.handOn)
            menu.y = root.height
            hand.rowsMoved(true)
            verify(!shown.handOn, "the row went from under the hand")
            verify(!heading.handNear, "and its section with it")
            menu.y = 0
            hand.rowsMoved(true)
            verify(shown.handOn && heading.handNear, "back under it")
        }

        /// The same for a hand on the heading itself, where the read's keeper has no row to keep.
        function test_a_headings_eye_follows_a_read_that_took_the_heading_away() {
            mouseMove(heading, 100, heading.height / 2)
            tryVerify(() => heading.handNear)
            keep.arriving()
            menu.y = root.height
            keep.arrived()
            tryVerify(() => !heading.handNear)
            keep.arriving()
            menu.y = 0
            keep.arrived()
            tryVerify(() => heading.handNear)
        }

        function test_a_headings_eye_takes_its_click_and_the_band_keeps_the_fold() {
            const eye = heading.sectionEye
            const at = eye.mapToItem(heading, eye.width / 2, eye.height / 2)
            mouseClick(heading, at.x, at.y)
            compare(headToggled.count, 1)
            compare(headFolded.count, 0, "not the fold under it")
            mouseClick(heading, 40, heading.height / 2)
            compare(headFolded.count, 1)
            compare(headToggled.count, 1)
        }

        function test_a_heading_says_its_section_is_hidden() {
            const chevron = markOf(heading, "chevron")
            const icon = markOf(heading, NavKinds.of(heading.kind).icon)
            verify(!heading.offGraph)
            compare(chevron.parent.opacity, 1)
            heading.eye = "hidden"
            verify(heading.offGraph)
            compare(heading.sectionEye.mark, "eye-off")
            const drawn = [icon, chevron, wordsOf(heading, "BRANCHES"), wordsOf(heading, "(3)")]
            for (const part of drawn)
                compare(strength(part), Metrics.dimFade, "its marks and words a step down")
            mouseMove(heading, 60, heading.height / 2)
            tryVerify(() => heading.handNear)
            for (const part of drawn)
                compare(strength(part), 1, "at full strength under the hand")
        }
    }
}
