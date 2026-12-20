import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import platitude.ui.hover
import platitude.ui.words
import "turn.js" as Turn

// The real `BandStateGroup`, driven by its own inputs: the wiring between the share-out and what the band draws
// (the steps: `BandStateGroup`'s header). Why `tst_bandshare.qml` alone is not enough: with the group's `badgeMinW`
// wiring pinned to 0, that table and the three UI verbs still pass (`BandStateGroup`'s header has the layers).
//
// Nothing here recomputes a cap or a floor: the numbers come off the group, and a second `BandStateMetrics` outside
// it witnesses that the floor it reports is a real measurement.
//
// A control, to hand the badges the window's font as `Main` does: the box is cut against `Theme.uiFamily`'s capitals,
// and words drawn in a default face with another ascent stand a pixel off the band's line.
Control {
    id: root
    width: 600
    height: 100
    font.family: Theme.uiFamily
    font.pixelSize: Theme.fontMd

    /// A stopped merge with conflicts: two badges, in the page's shape the group reads (`curPage.pageWorktree` / …).
    /// The old-git badge reads `AppBackend`, whose stand-in has nothing to say of it, so it stays down.
    readonly property QtObject worktree: QtObject {
        id: worktree
        property string opText: "MERGING"
        readonly property bool opStanding: opText !== ""
        property string opAlso: ""
        property int opStep: 0
        property int opSteps: 0
        property bool hasConflicts: true
        readonly property int conflictCount: hasConflicts ? 1 : 0
        property int lfsNeeded: 0
    }
    readonly property QtObject graph: QtObject {
        id: graph
        property bool failed: false
        property bool stale: false
        property bool silent: false
        property string error: ""
    }
    readonly property QtObject tab: QtObject {
        id: tab
        property bool identityMissing: false
    }
    readonly property QtObject page: QtObject {
        id: page
        property var pageWorktree: worktree
        property var pageGraph: graph
        property var pageTab: tab
    }

    BandStateGroup {
        id: group
        curPage: page
        // The floor and the strip's crowd held off (the strip wants a quarter of its run), so only the cap can fold.
        windowAtFloor: false
        tabContentWidth: 100
        tabRunAvail: 400
        tabCount: 1
        controlPadding: 6
        cellFolded: false
        // Off the pixel grid, as a name's centred line can stand: the boxes have to land on it whole.
        lineBaseline: 25.6
        width: 400
        height: Theme.toolbarHeight
    }

    SignalSpy {
        id: identityAsked
        target: group
        signalName: "identityEditRequested"
    }

    /// The hand over the band, as `TopBar`'s `bandHand`: handed to the group only by the case that reads it.
    HandWatch {
        id: hand
    }

    /// A menu standing in the window, clear of the group (`OutsidePress`): what the state card is behind.
    AppMenu {
        id: menu
        x: 450
        AppMenuItem {
            words: "Act"
        }
    }

    /// The floor measured again outside the group: a group handing its share-out some other number would report
    /// that number as its own.
    BandStateMetrics {
        id: witness
        stateWorktree: worktree
        hasAlso: false
        hasStep: false
        minChars: group.stateMinChars
    }

    TestCase {
        id: testCase
        name: "BandGroup"
        when: windowShown

        /// The page's inputs too: a case failing part-way would hand the next the state it stopped in.
        function init() {
            group.hand = null
            group.x = 0
            group.width = 400
            group.room = Qt.binding(() => group.width)
            group.windowAtFloor = false
            group.cellFolded = false
            group.tabContentWidth = 100
            group.tabRunAvail = 400
            group.tabCount = 1
            worktree.opText = "MERGING"
            worktree.hasConflicts = true
            worktree.lfsNeeded = 0
            graph.failed = false
            graph.stale = false
            graph.silent = false
            tab.identityMissing = false
            identityAsked.clear()
            // The hand off the group and no menu standing, for the case that hovers.
            mouseMove(root, root.width - 1, root.height - 1)
            if (menu.visible)
                menu.dismiss()
            tryVerify(() => !menu.visible && !group.stateCardOpen, undefined, "nothing stands")
        }

        function badgesStanding() {
            for (let i = 0; i < group.children.length; i++) {
                const row = group.children[i]
                if (!row.visible || row.children === undefined)
                    continue
                let badges = []
                for (let j = 0; j < row.children.length; j++) {
                    const badge = row.children[j]
                    if (badge.visible && badge.naturalW !== undefined)
                        badges.push(badge)
                }
                if (badges.length > 0)
                    return badges
            }
            return []
        }

        function badgesDrawn() {
            return badgesStanding().map(badge => badge.width)
        }

        /// The first word drawn in a badge: the one item in its words' row with a baseline.
        function firstWord(badge) {
            for (let i = 0; i < badge.children.length; i++) {
                const row = badge.children[i]
                for (let j = 0; row.children !== undefined && j < row.children.length; j++) {
                    if (row.children[j].visible && row.children[j].baselineOffset > 0)
                        return row.children[j]
                }
            }
            return null
        }

        /// The widest width at which the group has folded — swept, since the boundary in pixels is the platform
        /// font's.
        function widestFolded() {
            for (let w = 400; w >= 16; w--) {
                group.width = w
                if (group.stateMarkShown)
                    return w
            }
            return -1
        }

        /// The folded mark answers a press with the card, a dismissed one too (`stateMouse` → `HoverSeat.press`): a
        /// menu standing takes the card down under the hand on the mark, and once it has gone the card stays down for
        /// that hand — the press brings it back.
        function test_a_press_on_the_folded_mark_brings_back_the_card_a_menu_took_down() {
            group.width = widestFolded()
            verify(group.stateMarkShown, "folded: the mark stands")
            // The band has placed the group (`placed`, which the row's first layout sets).
            group.placed = true
            const mark = Qt.point(group.width - group.foldedWidth / 2, group.height / 2)
            mouseMove(group, mark.x, mark.y)
            tryVerify(() => group.stateCardOpen, undefined, "the card unfolds at once for the hand on the mark")
            menu.offerHere()
            tryVerify(() => menu.visible && !group.stateCardOpen, undefined, "a menu standing takes the card down")
            menu.dismiss()
            tryVerify(() => !menu.visible)
            // Qt hands the hover back a frame after the menu goes: the latch is weighed once it has.
            tryVerify(() => hand.known, undefined, "the hand is heard again on the mark")
            compare(Turn.deciding(testCase, Hovers), [], "nothing hover puts out is on its way")
            verify(!group.stateCardOpen, "the menu gone, the card stays down for the hand on the mark")
            mouseClick(group, mark.x, mark.y)
            tryVerify(() => group.stateCardOpen, undefined, "the press on the mark brings it back")
        }

        /// The group moves under a hand that does not — a read adding badges, a narrower window — and the marks that
        /// came under it wait for the hand's own next move (`movedUnderHand`; 規約 §hover のツールチップ「手が動いて
        /// いない所へ来た行は開かない」). Qt hands the hover to what arrives under a still pointer, so the group asks.
        function test_marks_that_came_under_a_still_hand_wait_for_it_to_move() {
            group.hand = hand
            group.placed = true
            const spot = Qt.point(group.width + 40, group.height / 2)
            mouseMove(root, spot.x, spot.y)
            tryVerify(() => hand.known, undefined, "the band hears the hand")
            verify(!group.asking, "off the group, nothing asks")
            group.x = 80
            tryVerify(() => group.asking, undefined, "the group came under the hand")
            compare(Turn.deciding(testCase, Hovers), [], "nothing hover puts out is on its way")
            verify(!group.stateCardOpen, "the marks came under a still hand: nothing opens")
            mouseMove(root, spot.x + 1, spot.y)
            tryVerify(() => group.stateCardOpen, undefined, "the hand's own move opens it")
        }

        /// The reported floor first: had it drifted from the measurement, every case below would agree with itself.
        function test_the_floor_the_group_reports_is_a_real_measurement() {
            verify(witness.minW > 0, "the measurer answered")
            compare(group.stateBadgeMinW, witness.minW)
        }

        /// Both sides of the boundary, which has to sit on the floor the group reports.
        function test_the_words_go_where_the_measured_floor_is() {
            const folded = widestFolded()
            verify(folded > 0, "the group never gave its words up at any width down to 16")

            group.width = folded
            verify(!group.stateWordsShown, "at the fold the words are gone")
            verify(group.stateMarkShown, "and the mark is standing in their place")
            verify(group.stateCapW >= 0, "which the cap got to say, not the floor or the strip")
            verify(group.stateCapW < group.stateBadgeMinW,
                   "the fold sits under the measured floor, not somewhere else: cap "
                   + group.stateCapW + " against " + group.stateBadgeMinW)

            group.width = folded + 1
            verify(group.stateWordsShown, "one pixel wider the words are back")
            verify(!group.stateMarkShown, "and the mark is gone")
            verify(group.stateCapW >= group.stateBadgeMinW,
                   "the last width with words is the last at or above the floor: cap "
                   + group.stateCapW + " against " + group.stateBadgeMinW)
        }

        /// The cap reaches the boxes, not just the report.
        function test_the_narrowed_badges_are_drawn_at_the_cap() {
            const folded = widestFolded()
            // One pixel over the fold: the words kept, the badges cut.
            group.width = folded + 1
            const drawn = badgesDrawn()
            compare(drawn.length, 2, "the stopped operation and its conflicts")
            for (const w of drawn)
                compare(w, group.stateCapW, "every badge comes down to the one width")

            // With room to spare nothing is cut (`-1`), and the boxes are at their measured widths.
            group.width = 400
            compare(group.stateCapW, -1)
            compare(badgesDrawn(), [group.opBadgeW, group.conflictBadgeW])
        }

        /// Folded, the group is laid out at its mark alone (`TopBar`), so a fold read off its own width would never
        /// come undone (`BandStateGroup.room`, `TopBar`'s `bandAsked`).
        function test_the_fold_reads_the_room_handed_in_not_the_width_drawn() {
            const folded = widestFolded()
            verify(folded > 0, "the group never gave its words up at any width down to 16")
            group.room = folded
            group.width = group.foldedWidth
            verify(group.stateMarkShown, "short of room, the mark stands")
            verify(group.markFitted, "and the group is drawn at the mark and nothing more")

            group.room = 400
            verify(group.stateWordsShown, "handed room, the words come back while the group is still drawn narrow")
            verify(!group.stateMarkShown)
        }

        function test_a_crowd_on_the_strip_folds_the_group_at_a_width_that_was_not_short() {
            compare(group.width, 400)
            verify(group.stateWordsShown, "room for every word")
            const wide = group.width

            // Six tabs wanting three times the run they have: two of them stand, and three is the floor.
            group.tabContentWidth = 600
            group.tabRunAvail = 200
            group.tabCount = 6
            compare(group.width, wide, "the window did not move")
            verify(!group.stateWordsShown, "the words went with the strip's crowd")
            verify(group.stateMarkShown)
            compare(group.stateCapW, -1, "and the group itself was never short")

            // The same crowd given room for three tabs is not a crowd.
            group.tabRunAvail = 300
            compare(group.width, wide)
            verify(group.stateWordsShown, "the words come back without the window moving either")
            verify(!group.stateMarkShown)
        }

        /// Files that need Git LFS where git cannot run it raise their own badge, drawn after the rest of the page's
        /// (only `OLD GIT` would follow it), with room asked for it — and in yellow: the mark turns red only for a
        /// conflict or a stale graph (`BandStateGroup.tint`).
        function test_files_that_need_git_lfs_raise_their_own_badge_last_among_the_pages() {
            verify(!group.lfsBadgeShown, "nothing needs Git LFS")
            const without = group.naturalWidth

            worktree.lfsNeeded = 2
            verify(group.lfsBadgeShown, "two files need it")
            compare(group.naturalWidth, without + Theme.spaceXs + group.lfsBadgeW, "and the group asks for its room")
            compare(badgesDrawn(), [group.opBadgeW, group.conflictBadgeW, group.lfsBadgeW],
                    "after the operation and its conflicts")

            worktree.opText = ""
            worktree.hasConflicts = false
            verify(group.stateShown, "it stands the group up on its own")
            compare(badgesDrawn(), [group.lfsBadgeW])
            group.windowAtFloor = true
            verify(group.stateMarkShown)
            verify(Qt.colorEqual(group.stateMarkColor, Theme.warning), "folded, its mark is yellow")

            worktree.lfsNeeded = 0
            verify(!group.lfsBadgeShown)
            verify(!group.stateShown)
        }

        /// The badges but `OLD GIT` read the page in front, so a page state handed in answers them; that a real
        /// repository's state reaches the model is the headless runs' half.
        function test_which_badge_stands_is_the_page_state_handed_in() {
            verify(group.opBadgeShown, "a stopped operation")
            verify(group.conflictBadgeShown, "and the conflicts under it")
            verify(!group.staleBadgeShown, "and a graph that is this repository's")
            verify(group.stateShown, "so the group stands")

            graph.stale = true
            verify(group.staleBadgeShown, "a graph that has gone out of date says so")
            graph.stale = false
            graph.failed = true
            verify(group.staleBadgeShown, "and so does a walk that gave up part-way — the same badge")
            graph.failed = false
            graph.silent = true
            verify(group.staleBadgeShown, "and a walk git has said nothing in past its budget — the same badge")
            graph.silent = false
            verify(!group.staleBadgeShown)

            tab.identityMissing = true
            verify(group.identityBadgeShown, "a repository with nobody to commit as")
            tab.identityMissing = false
            verify(!group.identityBadgeShown)

            worktree.hasConflicts = false
            verify(!group.conflictBadgeShown)
            worktree.opText = ""
            verify(!group.opBadgeShown)
            verify(!group.stateShown, "with nothing the matter the group is not there at all")
            verify(!group.visible)
        }

        /// The folded mark's frame as drawn: the one bordered box in a cell standing in the group (folded, the badges'
        /// row is down).
        function markFrame() {
            for (let i = 0; i < group.children.length; i++) {
                const cell = group.children[i]
                if (!cell.visible || cell.children === undefined)
                    continue
                for (let j = 0; j < cell.children.length; j++) {
                    const box = cell.children[j]
                    if (box.border !== undefined && box.border.width > 0)
                        return box
                }
            }
            return null
        }

        /// The words stand on the band's line, a whole pixel, and each box is cut round the capitals: as much air
        /// over them as under the baseline (`BandStateMetrics`' badge box). The baseline is the drawn word's own;
        /// the cap height is the second measurer's.
        function test_the_words_stand_on_the_bands_line_in_a_box_cut_round_the_capitals() {
            const badges = badgesStanding()
            compare(badges.length, 2, "the stopped operation and its conflicts")
            const line = Math.round(group.lineBaseline)
            for (const badge of badges) {
                const word = firstWord(badge)
                verify(word !== null, "the badge draws a word")
                compare(word.mapToItem(group, Qt.point(0, word.baselineOffset)).y, line,
                        "on the band's line: " + word.text)
                const top = badge.mapToItem(group, Qt.point(0, 0)).y
                compare(top, Math.round(top), "the box on whole pixels: " + word.text)
                const over = line - witness.capRows - (top + Theme.borderWidth)
                const under = top + badge.height - Theme.borderWidth - line
                compare(over, under, "as much air over the capitals as under the baseline: " + word.text)
                verify(badge.height <= Theme.iconXl, "within the band's box step: " + badge.height)
            }
        }

        /// Folded, the frame is the badges' box where they stood, in the band's own cell and in an end cell alike: a
        /// frame the cell's depth lies along the band's top and bottom edges (`BandStateGroup.foldedDepth`).
        /// Read against the second measurer, not the group's `foldedDepth`.
        function test_the_folded_mark_keeps_the_badges_box_clear_of_the_bands_edges() {
            const standing = badgesStanding()[0].mapToItem(group, Qt.point(0, 0)).y
            group.windowAtFloor = true
            verify(group.stateMarkShown)
            for (const endCell of [false, true]) {
                group.cellFolded = endCell
                const frame = markFrame()
                verify(frame !== null, "the folded mark draws its frame (end cell: " + endCell + ")")
                compare(frame.height, witness.boxHeight, "a badge's box height (end cell: " + endCell + ")")
                compare(frame.mapToItem(group, Qt.point(0, 0)).y, standing,
                        "where the badges stood (end cell: " + endCell + ")")
                verify(frame.height < group.height, "clear of the band's edges")
                verify(group.markDeep, "and the run's reading agrees")
            }
        }

        /// The folded mark says to a screen reader what it is, its cut mark being no word, and a reader's press opens
        /// the card a hand's does (.claude/rules-refs/app-ui.md「手で組んだ押せる物は役割・名前・押下を自分で言う」) —
        /// and, with no hand on the mark to leave it, puts it away again.
        function test_the_folded_mark_is_a_button_that_turns_the_card() {
            group.windowAtFloor = true
            const mark = markFrame().parent
            compare([mark.Accessible.role, mark.Accessible.name], [Accessible.Button, "What needs attention here"])
            verify(!group.stateCardOpen)
            mark.Accessible.pressAction()
            tryVerify(() => group.stateCardOpen)
            mark.Accessible.pressAction()
            tryVerify(() => !group.stateCardOpen)
        }

        /// The card's button of that name, or null.
        function cardButton(name) {
            const under = item => {
                for (const child of item.children) {
                    if (child.Accessible.role === Accessible.Button && child.Accessible.name === name)
                        return child
                    const found = under(child)
                    if (found !== null)
                        return found
                }
                return null
            }
            for (const child of group.children) {
                if (child instanceof Loader)
                    return under(child.item.contentItem)
            }
            return null
        }

        /// The one badge that is a way somewhere is a button to it, in the band and on the folded mark's card, under
        /// the word it draws: a reader's press asks for the name and email.
        function test_the_identity_badge_is_a_button_to_the_question() {
            worktree.opText = ""
            worktree.hasConflicts = false
            tab.identityMissing = true
            const badges = badgesStanding()
            compare(badges.length, 1)
            compare([badges[0].Accessible.role, badges[0].Accessible.name],
                    [Accessible.Button, Words.badgeSetIdentity])
            badges[0].Accessible.pressAction()
            compare(identityAsked.count, 1, "from the band")

            group.windowAtFloor = true
            const mark = markFrame().parent
            mark.Accessible.pressAction()
            tryVerify(() => group.stateCardOpen)
            const button = cardButton(Words.badgeSetIdentity)
            verify(button !== null, "the card's row is a button of the same name")
            button.Accessible.pressAction()
            compare(identityAsked.count, 2, "and from the card")
            mark.Accessible.pressAction()
            tryVerify(() => !group.stateCardOpen)
        }

        function test_the_window_on_its_floor_takes_the_words() {
            verify(group.stateWordsShown)
            group.windowAtFloor = true
            verify(!group.stateWordsShown)
            verify(group.stateMarkShown)
            compare(group.stateCapW, -1, "nothing here was about the group being short")
        }
    }
}
