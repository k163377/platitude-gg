import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import platitude.ui.hover
import "turn.js" as Turn

// The discard log as it stands over the left menu (`RecoverPane`): nothing the hand does over it reaches the menu
// underneath, its `✕` is the band's whole right end, a ring says the reflogs are being read, an empty answer is its
// headings at `(0)`, every fold's heading stays on screen, a rest on an entry opens its row in place, the words of a
// row are swept from where the press went down, and the keyboard it takes from the graph walks nothing there.
Item {
    id: root
    width: 300
    height: 400

    /// How many Escapes reached the page's own handler.
    property int escapes: 0

    /// What lies under the list in the left menu — the filter, its fold block, the sections. Anything it hears through
    /// the list is a leak; the strip right of the list leaves some of it bare, for the hand to start from.
    MouseArea {
        id: under
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        property int presses: 0
        property int wheels: 0
        onPressed: under.presses++
        onWheel: wheel => under.wheels++
    }
    /// Where a case puts the keyboard out of the list's reach.
    Item {
        id: elsewhere
    }

    readonly property RecoverEntries words: RecoverEntries {
        id: words
    }

    /// The page's side of the list, in the shape `RecoverPane` and `RecoverToggle` read.
    readonly property QtObject page: QtObject {
        id: page
        property var recoverEntries: []
        property int recoverPick: -1
        property bool recoverAnswered: true
        property bool recoverReading: false
        property bool recoverRestUnread: false
        property bool recoverFailed: false
        property string recoverError: ""
        property bool recoverOpen: true
        property bool recoverLit: false
        property var recoverWords: words
        property real recoverNow: 1790000000
        property real recoverSince: page.recoverNow
        property var recoverFolds: ({ "day": true, "days3": false, "week": false, "older": false })
        function toggleRecover() {
            page.recoverOpen = !page.recoverOpen
        }
        function toggleRecoverFold(bucket) {
            const folds = Object.assign({}, page.recoverFolds)
            folds[bucket] = folds[bucket] !== true
            page.recoverFolds = folds
        }
        /// The entries pressed since a case cleared this, in order.
        property var pickPresses: []
        function pickRecover(index) {
            page.pickPresses = page.pickPresses.concat([index])
            page.recoverPick = page.recoverPick === index ? -1 : index
        }
    }

    /// The page's shape around the list: a focus scope, which catches a keyboard let go in it, with its handler on the
    /// key's way up (`RepoPage`).
    FocusScope {
        anchors.fill: parent
        Keys.onEscapePressed: event => {
            root.escapes++
            event.accepted = true
        }
        RecoverPane {
            id: pane
            anchors.left: parent.left
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            width: 260
            curPage: page
        }
    }

    TestCase {
        id: testCase
        name: "RecoverPane"
        when: windowShown

        /// An entry thrown away `ago` seconds before the moment the list reads its times against — two minutes unless
        /// said: in the first fold.
        function entry(title, ago) {
            return { key: "reset " + title,
                     kind: "reset", mark: "branch", tint: Theme.accent, badged: false, paired: false, title: title,
                     titleMarks: [], listTitle: title, listMarks: [],
                     at: page.recoverNow - (ago === undefined ? 120 : ago),
                     worktree: "", worktreeMark: "tree",
                     parts: [{ mark: "branch", tint: Theme.accent, text: "2 commits",
                               restore: "as main-pgg-restored", restoreMarks: [], look: "commit" }] }
        }

        /// The rows the first fold's list holds on screen — not the ones it pooled — as `<key>@<y>`.
        function standingRows() {
            const kids = pane.entryList.contentItem.children
            const out = []
            for (let i = 0; i < kids.length; i++) {
                if (kids[i].key !== undefined && kids[i].visible && kids[i].pooled !== true)
                    out.push(kids[i].key + "@" + kids[i].y)
            }
            return out.join(",")
        }
        function init() {
            pane.visible = true
            page.recoverEntries = []
            page.recoverFolds = ({ "day": true, "days3": false, "week": false, "older": false })
            // The list laid out empty before the case writes its own rows: emptied and filled again with no layout
            // between, the last case's delegates can stay standing.
            tryVerify(() => pane.entryList.count === 0 && standingRows() === "", undefined, "the list emptied")
            // A hand the last case left held (a read moved the rows under it while a row was open) lets go with a move
            // of its own, over the pane — its first place heard there is where the hold is measured from
            // (`HandWatch.stillHeld`).
            mouseMove(pane, pane.width / 2, pane.height - 4)
            mouseMove(pane, pane.width / 2 + 2, pane.height - 4)
            tryVerify(() => !pane.hand.stillHeld, undefined, "no hold left over")
            // The hand parked off the pane: rows read in under a hand that stayed would hold it
            // (`HandWatch.rowsMoved`).
            mouseMove(root, root.width - 1, root.height - 1)
            tryVerify(() => !pane.hand.known)
            page.recoverPick = -1
            page.recoverNow = 1790000000
            page.recoverSince = page.recoverNow
            page.recoverAnswered = true
            page.recoverReading = false
            page.recoverRestUnread = false
            page.recoverFailed = false
            page.recoverError = ""
            page.recoverOpen = true
            page.pickPresses = []
            under.presses = 0
            under.wheels = 0
            root.escapes = 0
            elsewhere.forceActiveFocus()
            pane.filterText = ""
        }

        /// Every visible item under `item` that `pick` answers for, depth first — not inside a row the list pooled,
        /// which stays `visible` where it last stood, undrawn (`EntryRow.pooled`).
        function found(item, pick) {
            const out = []
            for (let i = 0; i < item.children.length; i++) {
                const child = item.children[i]
                if (child.pooled === true)
                    continue
                if (child.visible && pick(child))
                    out.push(child)
                out.push(...found(child, pick))
            }
            return out
        }
        /// Where each turning ring stands, down the pane.
        function rings() {
            return found(pane, item => item.kind === "spinner").map(ring => ring.mapToItem(pane, Qt.point(0, 0)).y)
        }
        /// The folds' headings on screen, top to bottom.
        function headings() {
            return found(pane, item => item.caption !== undefined && item.count !== undefined
                                       && item.onToggled !== undefined)
        }
        /// The counts the folds' headings write, top to bottom.
        function countsWritten() {
            return found(pane, item => typeof item.text === "string" && /^\(\d+\)$/.test(item.text))
                .map(item => item.text)
        }
        /// Words drawn under the last fold's heading: an empty list is its headings at `(0)`, said nowhere again.
        function wordsUnderTheFolds() {
            const heads = headings()
            const last = heads[heads.length - 1]
            const floor = last.mapToItem(pane, Qt.point(0, last.height)).y
            return found(pane, item => typeof item.text === "string" && item.text !== ""
                                       && item.mapToItem(pane, Qt.point(0, 0)).y >= floor).map(item => item.text)
        }

        function test_nothing_the_hand_does_over_the_list_reaches_the_menu_under_it() {
            page.recoverEntries = [entry("main reset")]
            verify(waitForRendering(pane))
            // The band's empty middle — between the seat and the `✕`, wherever the font puts the seat's end — the
            // strip along its foot where the filter runs on, and the ground below the folds.
            const seat = found(pane, item => item.captioned !== undefined)[0]
            const gap = (seat.width + pane.width - Theme.headerHeight) / 2
            verify(seat.width < gap - 1 && gap + 1 < pane.width - Theme.headerHeight, "the band has a gap")
            // Where, and whether the list is still up after the press there: the band's whole width is the close.
            for (const [x, y, stays] of [[gap, 10, false], [gap, Theme.headerHeight - 2, false], [gap, 360, true]]) {
                page.recoverOpen = true
                // Hover is handed out on the next frame: the hand starts on the bare menu, so a list that takes it
                // is seen taking it — the menu lets go.
                mouseMove(root, root.width - 10, y)
                tryVerify(() => under.containsMouse, undefined, "the bare menu has the hand")
                mouseMove(pane, x, y)
                tryVerify(() => !under.containsMouse, undefined, "hover reached the menu at " + [x, y])
                mouseClick(pane, x, y)
                compare(page.recoverOpen, stays, "a press at " + [x, y] + (stays ? " closed the list" : " missed the close"))
                mouseWheel(pane, x, y, 0, -120)
            }
            compare(under.presses, 0)
            compare(under.wheels, 0)
        }

        function test_the_close_is_the_bands_whole_right_end() {
            // The block's far corner, where the fold block's own corner lies under it.
            mouseClick(pane, pane.width - 2, 2)
            verify(!page.recoverOpen)
            page.recoverOpen = true
            mouseClick(pane, pane.width - Theme.headerHeight + 2, Theme.headerHeight - 2)
            verify(!page.recoverOpen)
            compare(under.presses, 0)
        }

        function test_a_ring_says_the_reflogs_are_being_read() {
            page.recoverAnswered = false
            page.recoverReading = true
            verify(waitForRendering(pane))
            const first = rings()
            compare(first.length, 1, "one ring before the first answer")
            verify(first[0] > Theme.headerHeight, "in the list, under the band")

            page.recoverEntries = [entry("main reset")]
            verify(waitForRendering(pane))
            const again = rings()
            compare(again.length, 1, "one ring over the entries already up")
            verify(again[0] < Theme.headerHeight, "beside the heading")

            page.recoverReading = false
            page.recoverAnswered = true
            compare(rings().length, 0)
        }

        /// The first fold's entries, read ahead of the rest (`RepoPage.recoverRestUnread`): every heading stands, the
        /// first with its count, and each fold past it turns a ring where its count will stand — none beside the
        /// list's own heading — and answers a press before its rows come. The whole answer counts them.
        function test_the_folds_past_the_first_turn_a_ring_until_they_are_read() {
            page.recoverAnswered = false
            page.recoverReading = true
            verify(waitForRendering(pane))
            compare(rings().length, 1, "the list's own ring before the first answer")

            // A first answer with nothing in it: the headings stand all the same, the list's own ring gone.
            page.recoverRestUnread = true
            verify(waitForRendering(pane))
            compare(headings().map(head => head.reading), [false, true, true, true])
            compare(countsWritten(), ["(0)"], "the first fold's count alone is written")
            compare(rings().length, 3)

            page.recoverEntries = [entry("main reset")]
            verify(waitForRendering(pane))
            const heads = headings()
            compare(heads.map(head => head.reading), [false, true, true, true])
            compare(heads[0].count, 1)
            compare(countsWritten(), ["(1)"], "no count beside a ring")
            compare(pane.entryList.count, 1, "the first fold's row is up")
            const turning = rings()
            compare(turning.length, 3, "a ring a fold past the first, and none beside the list's heading")
            for (let i = 0; i < 3; i++) {
                const top = heads[i + 1].mapToItem(pane, Qt.point(0, 0)).y
                verify(turning[i] >= top && turning[i] < top + heads[i + 1].height, "in the heading of fold " + (i + 1))
            }
            verify(heads[1].takesClick, "an unread fold turns before its rows come")
            heads[1].tap()
            compare(page.recoverFolds["days3"], true)

            page.recoverEntries = [entry("main reset"), entry("topic reset", 2 * 86400)]
            page.recoverRestUnread = false
            page.recoverReading = false
            page.recoverAnswered = true
            verify(waitForRendering(pane))
            compare(rings().length, 0)
            compare(headings().map(head => head.count), [1, 1, 0, 0])
            compare(headings().map(head => head.reading), [false, false, false, false])
            compare(countsWritten(), ["(1)", "(1)", "(0)", "(0)"])
        }

        /// An answer with nothing in it read again: the folds' headings stand on at `(0)`, and the ring beside the
        /// heading says the read, as over entries already up.
        function test_a_read_again_of_an_empty_log_keeps_its_headings() {
            tryVerify(() => headings().length === 4, undefined, "four headings")
            // The model goes from its answer to reading at once (`DiscardModel.state`): never neither between.
            page.recoverReading = true
            page.recoverAnswered = false
            verify(waitForRendering(pane))
            compare(headings().length, 4, "the headings stand through the read")
            const again = rings()
            compare(again.length, 1, "one ring")
            verify(again[0] < Theme.headerHeight, "beside the heading")

            // A read that failed leaves no answer to stand on, for itself or the read after it.
            page.recoverReading = false
            page.recoverFailed = true
            verify(waitForRendering(pane))
            compare(headings().length, 0, "a failed read takes them down")
            page.recoverFailed = false
            page.recoverReading = true
            verify(waitForRendering(pane))
            compare(headings().length, 0, "and the next read has none to keep")
            page.recoverReading = false
            page.recoverAnswered = true
        }

        function test_an_empty_answer_is_its_headings_at_zero() {
            tryVerify(() => headings().length === 4, undefined, "four headings")
            compare(headings().map(head => head.count), [0, 0, 0, 0])
            verify(waitForRendering(pane))
            compare(wordsUnderTheFolds(), [])
        }

        /// Every fold's heading stands once the log is read, an empty one's at `(0)`, and however long the folds above
        /// it run, each stays on screen: a fold's list scrolls inside its own share (`FoldSection`).
        function test_every_folds_heading_stays_on_screen() {
            const entries = manyEntries(30)
            for (let i = 0; i < 30; i++)
                entries.push(entry("older-" + i + " reset", 40 * 86400))
            page.recoverFolds = ({ "day": true, "days3": true, "week": true, "older": true })
            showEntries(entries)
            tryVerify(() => headings().length === 4, undefined, "four headings")
            const heads = headings()
            compare(heads.map(head => head.count), [30, 0, 0, 30], "each fold counts its own, an empty one at 0")
            for (const section of pane.sections) {
                const top = section.mapToItem(pane, Qt.point(0, 0)).y
                verify(top + section.height <= pane.height + 0.5,
                       section.fold + " stands on screen: " + [top, section.height, pane.height])
            }
            verify(pane.sections[0].list.contentHeight > pane.sections[0].list.height, "the first fold scrolls")
        }

        /// The folds go by the moment the log opened (`RepoPage.recoverSince`): the clock running on while it stands
        /// moves no entry to another fold, though each row's time says how long ago it is now.
        function test_the_clock_running_on_moves_no_entry_between_folds() {
            showEntries(manyEntries(3))
            tryVerify(() => headings().length === 4, undefined, "four headings")
            page.recoverNow = page.recoverSince + 2 * 86400
            const said = words.ago(page.recoverEntries[0].at, page.recoverNow)
            verify(said.endsWith("days ago"), said)
            tryVerify(() => found(rowAt(0), item => item.text === said).length === 1, undefined,
                      "the row's time moved on")
            compare(headings().map(head => head.count), [3, 0, 0, 0], "every entry stays in the first fold")
            compare(pane.entryList.count, 3, "and its rows with it")
        }

        /// A press on a fold's heading folds or opens it, by the page's own word for the fold.
        function test_a_press_on_a_folds_heading_folds_it() {
            showEntries(manyEntries(3))
            tryVerify(() => headings().length === 4, undefined, "four headings")
            const head = headings()[0]
            const at = head.mapToItem(pane, Qt.point(head.width / 2, head.height / 2))
            mouseClick(pane, at.x, at.y)
            compare(page.recoverFolds.day, false, "the first fold folded")
            tryVerify(() => pane.entryList.count === 0, undefined, "its rows went")
            mouseClick(pane, at.x, at.y)
            compare(page.recoverFolds.day, true, "and opened again")
            tryVerify(() => pane.entryList.count === 3, undefined, "its rows are back")
        }

        function test_a_rest_on_an_entry_opens_its_row_in_place_and_the_row_keeps_its_time() {
            page.recoverEntries = [entry("feature/a-branch-name-long-enough-to-be-cut-at-the-time rebased")]
            verify(waitForRendering(pane))
            const titles = found(pane, item => item.pieces !== undefined
                                        && item.text === "feature/a-branch-name-long-enough-to-be-cut-at-the-time rebased")
            compare(titles.length, 1, "one row")
            verify(titles[0].cutting, "its name cut as it rests")
            compare(found(pane, item => item.text === "2m ago").length, 1, "the row's time")
            verify(pane.restOnShown(0))
            tryVerify(() => pane.rowOpen, undefined, "the row opened")
            compare(pane.openAt, 0)
            const whole = found(pane, item => item.sweepable === true
                                        && item.text === "feature/a-branch-name-long-enough-to-be-cut-at-the-time rebased")
            compare(whole.length, 1, "its name whole, in a field")
            compare(found(pane, item => item.sweepable === true && item.text === "2 commits").length, 1,
                    "what it took, on a line of its own")
            compare(found(pane, item => item.sweepable === true && item.text === "2m ago").length, 1,
                    "its time, in a field too")
        }

        /// Enough entries to overflow the list.
        function manyEntries(n) {
            const out = []
            for (let i = 0; i < n; i++)
                out.push(entry("main-" + i + " reset"))
            return out
        }
        /// The log as `entries`, laid out from the first fold's first row — its origin moves as rows come and go above
        /// what is on screen (Qt keeps those rows where they stand).
        function showEntries(entries) {
            page.recoverEntries = entries
            const first = entries.filter(one => page.recoverSince - one.at < 86400).length
            tryVerify(() => pane.entryList.count === first && !pane.rowKeep.busy, undefined, "the rows are in")
            pane.entryList.positionViewAtBeginning()
            pane.entryList.forceLayout()
            // The folds take the rows' height at their column's next polish: a hand put down before it has the folds
            // move under it, which the pane rightly tells as rows moved under the hand.
            verify(waitForItemPolished(pane.entryList.parent.parent), "the folds are laid out round the rows")
        }
        /// The list scrolled `rows` rows down from its first row — its origin read laid out, which a layout owed moves.
        function scrollTo(rows) {
            pane.entryList.forceLayout()
            pane.entryList.contentY = pane.entryList.originY + rows * Theme.rowHeight
            pane.entryList.forceLayout()
        }
        /// The row at `index` of the list, as the real pointer reaches it.
        function rowAt(index) {
            return pane.entryList.itemAtIndex(index)
        }
        /// How far down its list a row stands, its landing on the window's pixels left out: at a scale the list's top
        /// can stand on a share of one, and the rows are drawn up to half a pixel off it (`AppListView.contentMove`).
        function rowTop(index) {
            return rowAt(index).mapToItem(pane.entryList, Qt.point(0, 0)).y - pane.entryList.contentMove.y
        }
        function restOnRow(index) {
            tryVerify(() => rowAt(index) !== null, undefined, "row " + index + " is built")
            const row = rowAt(index)
            const list = pane.entryList
            const y = index * Theme.rowHeight + Theme.rowHeight / 2 - (list.contentY - list.originY)
            mouseMove(list, list.width / 2, y)
            tryVerify(() => row.handOn, undefined, "the hand is on the row")
            tryVerify(() => pane.rowOpen && pane.openAt === index, undefined, "it opens after the rest")
            // Laid out open, its time inside it: the lines it opens are a layout's, sized at the next polish, and until
            // then the rows below stand where they stood, over its foot.
            tryVerify(() => {
                const time = found(row, item => item.sweepable === true && item.text === "2m ago")
                return time.length === 1 && time[0].mapToItem(row, Qt.point(0, time[0].height)).y <= row.height + 0.5
            }, undefined, "the open row is laid out round its time")
        }

        /// The rows read the hand off the pane, as the graph's do: the row the hand walked onto lights and opens after
        /// the rest.
        function test_a_hand_that_walks_to_an_entry_lights_it_and_opens_it() {
            showEntries(manyEntries(30))
            restOnRow(2)
        }

        /// The list scrolling under a still hand: the open row closes, the row that came under the hand lights, and it
        /// opens only once the hand has moved.
        function test_the_rows_scrolling_under_a_still_hand_open_nothing() {
            showEntries(manyEntries(30))
            restOnRow(2)
            scrollTo(3)
            tryVerify(() => !pane.rowOpen, undefined, "the row closed with the move")
            verify(pane.hand.stillHeld, "the hand is held")
            const under = rowAt(5)
            verify(under !== null, "the row that came under the hand is built")
            tryVerify(() => under.handOn, undefined, "the row that came under the hand is lit")
            compare(Turn.deciding(testCase, Hovers), [], "nothing hover puts out is on its way")
            verify(!pane.rowOpen, "nothing opened under a hand that did not move")
            // A tremor is the hand's own move: the row opens after the rest.
            mouseMove(pane.entryList, pane.entryList.width / 2 + 2, 2 * Theme.rowHeight + Theme.rowHeight / 2)
            tryVerify(() => pane.rowOpen && pane.openAt === 5, undefined, "a move asks for the row under it")
            verify(under.handOn, "and the row stays lit")
        }

        /// The entries the filter leaves typed under a still hand: the rows moving under it are the reader's — the row
        /// closes, and the row that came under the hand opens only once the hand has moved.
        function test_the_rows_a_filter_moves_under_a_still_hand_open_nothing() {
            showEntries(manyEntries(30))
            restOnRow(2)
            pane.filterText = "main-1"
            tryVerify(() => !pane.rowOpen, undefined, "the row closed with the rows")
            verify(pane.hand.stillHeld, "the hand is held")
            // "main-1" and "main-10" to "main-19" are left: the third of them is where the hand rests.
            tryVerify(() => rowAt(2) !== null && rowAt(2).handOn, undefined,
                      "the row the filter left under the hand is lit")
            compare(Turn.deciding(testCase, Hovers), [], "nothing hover puts out is on its way")
            verify(!pane.rowOpen, "nothing opened under a hand that did not move")
            pane.filterText = ""
        }

        /// A list of `n` entries with a fresh one written in at `at` — what a read of the log brings when something was
        /// thrown away since (the newest first).
        function withFresh(n, at) {
            const all = manyEntries(n)
            all.splice(at, 0, entry("fresh reset"))
            return all
        }

        /// A read that writes an entry in above the screen moves nothing under the hand (Qt keeps the rows on
        /// screen where they stand): the row stays open, on the entry it was of — whose number moved
        /// (デザイン規約 §hover のツールチップ「外乱では閉じない」).
        function test_an_entry_read_in_above_the_screen_moves_nothing_under_the_hand() {
            showEntries(manyEntries(30))
            scrollTo(3)
            restOnRow(5)
            const row = rowAt(5)
            page.recoverEntries = withFresh(30, 0)
            tryVerify(() => !pane.rowKeep.busy, undefined, "the read is weighed")
            verify(pane.rowOpen, "the row stays open")
            compare(pane.openAt, 6, "on its entry, one down the log now")
            verify(row.handOn, "the hand is on the same row")
            verify(!pane.hand.stillHeld, "and nothing moved under it")
        }

        /// …and one written in between the top of the screen and the hand's row is taken back by the scroll: the row
        /// stays under the hand.
        function test_an_entry_read_in_above_the_hand_is_taken_back_by_the_scroll() {
            showEntries(manyEntries(30))
            scrollTo(3)
            restOnRow(6)
            const row = rowAt(6)
            const at = row.mapToItem(pane, Qt.point(0, 0)).y
            const from = pane.entryList.contentY
            page.recoverEntries = withFresh(30, 4)
            tryVerify(() => !pane.rowKeep.busy, undefined, "the read is weighed")
            compare(row.mapToItem(pane, Qt.point(0, 0)).y, at, "the row stands where it stood")
            compare(pane.entryList.contentY, from + Theme.rowHeight, "the list went down by the entry written in")
            verify(pane.rowOpen && pane.openAt === 7, "the row stays open on its entry")
            verify(!pane.hand.stillHeld, "nothing moved under the hand")
        }

        /// A list too short to scroll cannot take it back: the rows move under the hand as the read's, and the open row
        /// stays open where the read put it until the hand moves (`entryKeep.hold("reread")`).
        function test_a_read_moving_the_open_row_from_under_a_still_hand_leaves_it_open() {
            showEntries(manyEntries(5))
            restOnRow(2)
            // The fold under the grown one stands lower once the folds are laid out round the read: its move is the
            // read's too.
            const below = headings()[1]
            const belowAt = below.mapToItem(pane, 0, 0).y
            page.recoverEntries = withFresh(5, 0)
            tryVerify(() => !pane.rowKeep.busy, undefined, "the read is weighed")
            verify(pane.hand.stillHeld, "the rows moved under the hand, as the read's")
            compare(Turn.deciding(testCase, Hovers), [], "nothing hover puts out is on its way")
            tryVerify(() => below.mapToItem(pane, 0, 0).y > belowAt, undefined, "the fold below is laid out lower")
            verify(waitForRendering(pane))
            verify(pane.rowOpen && pane.openAt === 3, "the row stays open, on its entry")
        }

        /// A row opened in a fold under one that overflows: its fold grows into the share the fold above scrolls in,
        /// and moves up with the row — the hand still on it, which stays open.
        function test_a_row_opened_under_an_overflowing_fold_stays_open() {
            const entries = manyEntries(30)
            for (let i = 0; i < 3; i++)
                entries.push(entry("week-" + i + " reset", 5 * 86400))
            page.recoverFolds = ({ "day": true, "days3": false, "week": true, "older": false })
            showEntries(entries)
            const week = pane.sections[2]
            verify(pane.sections[0].list.contentHeight > pane.sections[0].list.height, "the first fold overflows")
            tryVerify(() => week.list.itemAtIndex(1) !== null, undefined, "the row is built")
            const top = week.mapToItem(pane, 0, 0).y
            const row = week.list.itemAtIndex(1)
            const at = row.mapToItem(pane, row.width / 2, row.height / 2)
            mouseMove(pane, at.x, at.y)
            tryVerify(() => pane.rowOpen && pane.openAt === 31, undefined, "it opens after the rest")
            // Laid out open, its time inside it, and its fold placed round it — or closed on the way.
            const said = words.ago(entries[31].at, page.recoverNow)
            tryVerify(() => {
                if (!pane.rowOpen)
                    return true
                const time = found(row, item => item.sweepable === true && item.text === said)
                return time.length === 1 && time[0].mapToItem(row, Qt.point(0, time[0].height)).y <= row.height + 0.5
                       && week.mapToItem(pane, 0, 0).y < top
            }, undefined, "the open row is laid out, its fold moved up into the fold above")
            verify(pane.rowOpen && pane.openAt === 31, "the row stays open")
        }

        /// An entry a read takes out of the log closes its open row with it: what it said is gone.
        function test_an_entry_read_away_closes_its_row() {
            showEntries(manyEntries(5))
            restOnRow(2)
            const left = manyEntries(5)
            left.splice(2, 1)
            page.recoverEntries = left
            tryVerify(() => !pane.rowOpen, undefined, "the row closed with its entry")
        }

        /// The keyboard the list takes from the graph: the arrows walk nothing there, and move no row of the view.
        function test_the_keyboard_comes_to_the_list_and_the_arrows_go_nowhere() {
            showEntries(manyEntries(30))
            pane.takeKeyboard()
            verify(pane.keysHeld, "the folds have the keyboard")
            const y = pane.entryList.contentY
            const current = pane.entryList.currentIndex
            keyClick(Qt.Key_Down)
            keyClick(Qt.Key_Down)
            compare(pane.entryList.currentIndex, current, "the arrows walked the rows")
            compare(pane.entryList.contentY, y, "the arrows moved the view")
        }

        /// A caret in the filter is where the reader is typing: the keyboard is here already.
        function test_a_caret_in_the_filter_stays_where_it_is() {
            pane.filterBox.forceActiveFocus()
            verify(pane.filterBox.activeFocus)
            pane.takeKeyboard()
            verify(pane.filterBox.activeFocus, "the caret was taken out of the filter")
        }

        /// Escape climbs to the page's handler from either place the keyboard can be in the list, so the next one is
        /// still heard.
        function test_escape_climbs_to_the_page_from_the_list_and_from_the_filter() {
            pane.takeKeyboard()
            keyClick(Qt.Key_Escape)
            compare(root.escapes, 1, "from the folds")
            pane.filterBox.forceActiveFocus()
            keyClick(Qt.Key_Escape)
            compare(root.escapes, 2, "from the filter")
        }

        /// Off screen — the list shut, the left menu folded — it takes no keyboard, and lets go of what it held: Qt
        /// keeps active focus on an item it made invisible.
        function test_a_list_off_screen_takes_no_keyboard_and_lets_go_of_what_it_held() {
            pane.visible = false
            pane.takeKeyboard()
            pane.visible = true
            verify(!pane.keysHeld, "a list off screen took the keyboard")
            pane.takeKeyboard()
            verify(pane.keysHeld)
            pane.visible = false
            verify(!pane.keysHeld, "the folds kept the keyboard off screen")
            elsewhere.forceActiveFocus()
            pane.visible = true
            verify(!pane.keysHeld, "the folds took the keyboard back by coming on screen")
        }

        /// The band's `✕` holds the keyboard after its press, as a button does, and goes off screen with the list it
        /// closed: Space opens nothing again, and the next Escape still climbs to the page.
        function test_space_after_the_close_opens_nothing() {
            mouseClick(pane, pane.width - 2, 2)
            verify(!page.recoverOpen)
            pane.visible = false
            keyClick(Qt.Key_Space)
            verify(!page.recoverOpen, "Space on the hidden close opened the list again")
            keyClick(Qt.Key_Escape)
            compare(root.escapes, 1, "Escape went quiet")
        }

        /// The stand-in's own row, off the rows: whether it stands, for which entry, and at which edge of the list.
        function pinAt(place, title) {
            const pin = pane.pickStandIn
            tryCompare(pane, "pinPlace", place, undefined, "where the stand-in stands")
            verify(pin.visible, "it stands")
            compare(pin.entry.listTitle, title, "for the entry picked")
        }
        /// The list's y of the stand-in's middle.
        function pinMiddle() {
            return pane.pickStandIn.y + Theme.rowHeight / 2
        }

        /// The row picked scrolled off, its stand-in rides the edge it went out of, whole, and steps aside as the row
        /// comes back: never two of the same entry on screen.
        function test_the_picked_row_scrolled_off_stands_in_at_that_edge() {
            showEntries(manyEntries(30))
            page.recoverPick = 3
            pane.entryList.forceLayout()
            tryVerify(() => pane.pinned.key !== "", undefined, "the pick is weighed")
            compare(pane.pinPlace, "none", "the row is on screen")
            verify(!pane.pickStandIn.visible, "so nothing stands in for it")

            scrollTo(3.5)
            pinAt("top", "main-3 reset")
            compare(pane.pickStandIn.y, 0, "cut by the edge, it is whole there")
            scrollTo(10)
            pinAt("top", "main-3 reset")
            scrollTo(3)
            compare(pane.pinPlace, "none", "back on screen, whole")
            verify(!pane.pickStandIn.visible)

            page.recoverPick = 29
            scrollTo(0)
            pinAt("bottom", "main-29 reset")
            compare(pane.pickStandIn.y + pane.pickStandIn.height, pane.entryList.height, "on the foot of the list")
            pane.entryList.positionViewAtEnd()
            pane.entryList.forceLayout()
            compare(pane.pinPlace, "none", "at the list's end, the row is on screen")

            page.recoverPick = -1
            tryVerify(() => pane.pinned.key === "", undefined, "the pick is weighed")
            compare(pane.pinPlace, "none", "nothing picked, nothing stands in")
        }

        /// A read that moves the picked entry's number, the page moving the pick after it, leaves the stand-in on the
        /// entry.
        function test_a_read_above_the_picked_entry_leaves_the_stand_in_on_it() {
            showEntries(manyEntries(30))
            page.recoverPick = 3
            scrollTo(10)
            pinAt("top", "main-3 reset")
            page.recoverEntries = withFresh(30, 0)
            page.recoverPick = 4
            tryVerify(() => !pane.rowKeep.busy && pane.pinned.at === 4, undefined, "the read is weighed")
            pinAt("top", "main-3 reset")
            compare(pane.pinned.row, 4, "its row one further down")
        }

        /// A filter leaving the picked entry's row out: the stand-in takes a row's height at its fold's head, and the
        /// rows go down by it — the first of them whole under it. The same with a filter that leaves nothing, every
        /// heading at `(0)` with nothing under them.
        function test_a_filter_that_leaves_the_picked_row_out_seats_the_stand_in() {
            // Rows left over the list's height, the first where it stood: a list too short to scroll, or a first row
            // gone with the filter, has the view placing the rows anew whatever the seat does.
            showEntries(withFresh(30, 4))
            page.recoverPick = 4
            pane.filterText = "main-"
            tryVerify(() => pane.pinSeated, undefined, "the row went with the filter")
            pinAt("seat", "fresh reset")
            compare(pane.pickStandIn.y, 0)
            tryVerify(() => rowAt(0) !== null && Math.abs(rowTop(0) - Theme.rowHeight) < 0.01, undefined,
                      "the first row the filter left is under the seat")

            pane.filterText = "zzz"
            tryVerify(() => headings().every(head => head.count === 0), undefined, "the filter left nothing")
            pinAt("seat", "fresh reset")
            verify(waitForRendering(pane))
            compare(wordsUnderTheFolds(), [])

            pane.filterText = ""
            tryVerify(() => pane.pinned.row === 4, undefined, "the row is back")
            pane.entryList.forceLayout()
            compare(pane.entryList.topMargin, 0, "and the seat gone")
            compare(pane.entryList.contentY, pane.entryList.originY, "the rows up by the row it took")
            compare(pane.pinPlace, "none", "with the row on screen")
        }

        /// The seat opening with no row moving — the entry picked under a filter that already leaves it out, as a run
        /// does it — takes the rows down by itself all the same.
        function test_a_seat_opening_over_rows_at_rest_takes_them_down() {
            showEntries(withFresh(30, 4))
            pane.filterText = "main-"
            tryVerify(() => pane.entryList.count === 30, undefined, "the filter left the rest")
            pane.entryList.forceLayout()
            fuzzyCompare(rowTop(0), 0, 0.01, "the first row stands at the list's head")
            page.recoverPick = 4
            pinAt("seat", "fresh reset")
            tryVerify(() => Math.abs(rowTop(0) - Theme.rowHeight) < 0.01, undefined, "the row is under the seat")
        }

        /// A fold that leaves the picked entry folded away seats its stand-in under its heading, where the hand opens
        /// it as its row.
        function test_a_folded_fold_seats_the_picked_entrys_stand_in_under_its_heading() {
            showEntries(manyEntries(5))
            page.recoverPick = 2
            tryVerify(() => pane.pinned.key !== "", undefined, "the pick is weighed")
            page.toggleRecoverFold("day")
            tryVerify(() => pane.entryList.count === 0, undefined, "the fold's rows went")
            pinAt("seat", "main-2 reset")
            // The folds laid out folded — the first down to its heading and the seat — before the hand comes: the folds
            // under it moving up would hold a hand that was already there.
            const first = pane.sections[0]
            const head = headings()[0]
            tryVerify(() => Math.abs(first.height - (head.height + Theme.rowHeight + Theme.borderWidth)) < 0.5,
                      undefined, "the folds are laid out")
            mouseMove(pane.entryList, pane.entryList.width / 2, pinMiddle())
            tryVerify(() => pane.pickStandIn.handOn, undefined, "the hand is on the stand-in")
            tryVerify(() => pane.rowOpen && pane.openAt === 2, undefined, "it opens as its row after the rest")
        }

        /// The hand on the stand-in is on the stand-in: the row under it neither lights nor asks, and the row that
        /// opens is the picked entry's. Off it, the hand is on the row again.
        function test_a_hand_on_the_stand_in_is_not_on_the_row_under_it() {
            showEntries(manyEntries(30))
            page.recoverPick = 3
            scrollTo(10)
            pinAt("top", "main-3 reset")
            const under = rowAt(10)
            verify(under !== null, "a row lies under it")

            mouseMove(pane.entryList, pane.entryList.width / 2, pinMiddle())
            tryVerify(() => pane.pickStandIn.handOn, undefined, "the hand is on the stand-in")
            verify(!under.handOn, "not on the row under it")
            tryVerify(() => pane.rowOpen, undefined, "it opens after the rest")
            compare(pane.openAt, 3, "the picked entry's")

            mouseMove(root, root.width - 1, root.height - 1)
            tryVerify(() => !pane.rowOpen && !pane.pickStandIn.handOn, undefined, "the hand left, and it closed")
            mouseMove(pane.entryList, pane.entryList.width / 2, 3 * Theme.rowHeight + Theme.rowHeight / 2)
            tryVerify(() => rowAt(13) !== null && rowAt(13).handOn, undefined, "the hand is on the row it came to")
        }

        /// The stand-in coming over the row under a still hand takes the hand, and going gives it back — with no row
        /// moving, so nothing but the stand-in says the hand has something else under it.
        function test_the_stand_in_coming_and_going_takes_a_still_hand_and_gives_it_back() {
            showEntries(manyEntries(30))
            scrollTo(10)
            mouseMove(pane.entryList, pane.entryList.width / 2, Theme.rowHeight / 2)
            tryVerify(() => rowAt(10) !== null && rowAt(10).handOn, undefined, "the hand is on the row")
            page.recoverPick = 3
            tryVerify(() => pane.pickStandIn.handOn, undefined, "the stand-in came under it")
            verify(!rowAt(10).handOn, "and the row under the stand-in has lost it")
            // Off again with a move of its own, so a hold left from its coming cannot answer for its going.
            mouseMove(pane.entryList, pane.entryList.width / 2 + 2, Theme.rowHeight / 2)
            tryVerify(() => !pane.hand.stillHeld, undefined, "the hand moved")
            page.recoverPick = -1
            tryVerify(() => rowAt(10).handOn, undefined, "the stand-in went: the row has it again")
            verify(!pane.pickStandIn.handOn)
            verify(pane.hand.stillHeld, "the row came under a hand that did not move")
            compare(Turn.deciding(testCase, Hovers), [], "nothing hover puts out is on its way")
            verify(!pane.rowOpen, "so nothing opens until the hand moves")
        }

        /// The stand-in going from elsewhere is nothing to the hand: the row it is on stays open.
        function test_the_stand_in_going_from_elsewhere_leaves_the_open_row_under_the_hand() {
            showEntries(manyEntries(30))
            page.recoverPick = 3
            scrollTo(10)
            pinAt("top", "main-3 reset")
            mouseMove(pane.entryList, pane.entryList.width / 2, 5.5 * Theme.rowHeight)
            tryVerify(() => pane.rowOpen && pane.openAt === 15, undefined, "the row opens after the rest")
            // No press: the entry put down from the keyboard.
            page.recoverPick = -1
            tryCompare(pane, "pinPlace", "none")
            verify(!pane.hand.stillHeld, "nothing moved under the hand")
            compare(Turn.deciding(testCase, Hovers), [], "nothing hover puts out is on its way")
            verify(pane.rowOpen, "the row stays open")
        }

        /// A read leaves the seated stand-in open: its entry is still there and still on screen, with no row to its
        /// name (デザイン規約 §hover のツールチップ「外乱では閉じない」).
        function test_a_read_leaves_the_seated_stand_in_open() {
            showEntries(withFresh(30, 4))
            page.recoverPick = 4
            pane.filterText = "main-"
            tryCompare(pane, "pinPlace", "seat")
            mouseMove(pane.entryList, pane.entryList.width / 2, Theme.rowHeight / 2)
            tryVerify(() => pane.rowOpen, undefined, "the seat opens after the rest")
            const more = withFresh(30, 4)
            more.unshift(entry("main-newer reset"))
            page.recoverEntries = more
            page.recoverPick = 5
            tryVerify(() => !pane.rowKeep.busy, undefined, "the read is weighed")
            compare(Turn.deciding(testCase, Hovers), [], "nothing hover puts out is on its way")
            verify(pane.rowOpen, "it stays open")
            compare(pane.openAt, 5, "on its entry, one down the log now")
        }

        /// A read moves the picked entry's number and the page moves the pick after it, one at a time: the stand-in
        /// stays on the entry through that, open under the hand on it, and the hand's leaving still closes it.
        function test_a_read_moving_the_picked_number_leaves_the_hand_on_the_stand_in() {
            showEntries(manyEntries(30))
            page.recoverPick = 3
            scrollTo(10)
            tryCompare(pane, "pinPlace", "top")
            mouseMove(pane.entryList, pane.entryList.width / 2, Theme.rowHeight / 2)
            tryVerify(() => pane.rowOpen, undefined, "it opens after the rest")
            page.recoverEntries = withFresh(30, 0)
            page.recoverPick = 4
            tryVerify(() => !pane.rowKeep.busy, undefined, "the read is weighed")
            compare(Turn.deciding(testCase, Hovers), [], "nothing hover puts out is on its way")
            verify(pane.rowOpen, "it stays open")
            compare(pane.openAt, 4, "on its entry")
            verify(pane.pickStandIn.handOn, "with the hand on the stand-in")
            mouseMove(root, root.width - 1, root.height - 1)
            tryVerify(() => !pane.rowOpen, undefined, "the hand gone, it closes")
        }

        /// The second click of a double-click is no press of its own: the stand-in gone with the first, it would pick
        /// the row that came under the hand, and on a row it would put down what the first picked.
        function test_a_double_click_is_one_press() {
            showEntries(manyEntries(30))
            page.recoverPick = 3
            scrollTo(10)
            tryCompare(pane, "pinPlace", "top")
            page.pickPresses = []
            // A delay, so the stand-in goes between the clicks as it does under a hand.
            mouseDoubleClickSequence(pane.entryList, pane.entryList.width / 2, Theme.rowHeight / 2, Qt.LeftButton,
                                     Qt.NoModifier, 10)
            compare(page.pickPresses, [3], "on the stand-in")
            compare(page.recoverPick, -1, "the entry put down, and no other picked")
            page.pickPresses = []
            mouseDoubleClickSequence(pane.entryList, pane.entryList.width / 2, 2.5 * Theme.rowHeight, Qt.LeftButton,
                                     Qt.NoModifier, 10)
            compare(page.pickPresses, [12], "on a row")
            compare(page.recoverPick, 12, "picked, and left picked")
        }

        /// A press that moves goes for the words; one held still with a tremor is a click (rules-refs/app-ui.md「行は渡
        /// されたドラッグを手放さない」) — and neither slides the list.
        function test_a_hand_that_trembles_on_a_row_still_picks_it() {
            showEntries(manyEntries(30))
            scrollTo(10)
            const from = pane.entryList.contentY
            const x = pane.entryList.width / 2
            const y = 2 * Theme.rowHeight + Theme.rowHeight / 2
            mousePress(pane.entryList, x, y)
            mouseMove(pane.entryList, x + 1, y + 1, -1, Qt.LeftButton)
            mouseRelease(pane.entryList, x + 1, y + 1)
            compare(page.recoverPick, 12, "the row is picked")
            compare(pane.entryList.contentY, from, "and the list did not slide")
        }

        /// A press on the stand-in is a press on the row it stands for — the entry put down — and on nothing under it.
        function test_a_press_on_the_stand_in_answers_as_its_row_and_only_that() {
            showEntries(manyEntries(30))
            page.recoverPick = 3
            scrollTo(10)
            pinAt("top", "main-3 reset")
            page.pickPresses = []
            mouseClick(pane.entryList, pane.entryList.width / 2, pinMiddle())
            compare(page.pickPresses, [3], "one press, on the entry it stands for — none on the row under it")
            compare(page.recoverPick, -1, "the entry is put down")
            tryCompare(pane, "pinPlace", "none")
            verify(!pane.pickStandIn.visible)
            compare(under.presses, 0)
            // Gone from there, the same place is the row's again.
            mouseClick(pane.entryList, pane.entryList.width / 2, pinMiddle())
            compare(page.pickPresses, [3, 10], "the row it stood over answers now")
        }

        /// The bar stands over the stand-in as it does over the rows: a press on it is the bar's, and the entry stays.
        function test_a_press_on_the_bar_over_the_stand_in_is_the_bars() {
            showEntries(manyEntries(30))
            page.recoverPick = 3
            scrollTo(10)
            pinAt("top", "main-3 reset")
            const bar = pane.entryList.ScrollBar.vertical
            tryVerify(() => bar.visible, undefined, "the bar stands")
            page.pickPresses = []
            const from = pane.entryList.contentY
            mouseClick(pane.entryList, pane.entryList.width - bar.width / 2, pinMiddle())
            // The page the press sends glides on after the release, into whatever comes next.
            tryVerify(() => pane.entryList.contentY < from && !bar.stepping, undefined, "the bar paged the list")
            compare(page.pickPresses, [], "no press on the entry")
            compare(page.recoverPick, 3, "it stays picked")
        }

        /// A wheel over the stand-in scrolls the list under it.
        function test_a_wheel_over_the_stand_in_scrolls_the_list() {
            showEntries(manyEntries(30))
            page.recoverPick = 3
            scrollTo(10)
            pinAt("top", "main-3 reset")
            const from = pane.entryList.contentY
            mouseWheel(pane.entryList, pane.entryList.width / 2, pinMiddle(), 0, -120)
            tryVerify(() => pane.entryList.contentY > from && !pane.entryList.moving, undefined, "the rows moved")
            compare(pane.pinPlace, "top")
        }

        // ---- the words a row is swept for (規約 §hover のツールチップ「hover が出した字は選べて、コピーできる」) ----

        /// A drag over `item` from `from` to `to` in its own coordinates, in steps as a hand makes it.
        function sweep(item, from, to) {
            mousePress(item, from.x, from.y)
            for (let i = 1; i <= 6; i++)
                mouseMove(item, from.x + (to.x - from.x) * i / 6, from.y + (to.y - from.y) * i / 6, -1, Qt.LeftButton)
            mouseRelease(item, to.x, to.y)
        }
        /// The middle of the first visible item under `row` saying `text` — a field or a label — in the row.
        function middleOf(row, text) {
            const said = found(row, item => item.text === text)
            verify(said.length > 0, "the row says " + text)
            return said[0].mapToItem(row, Qt.point(said[0].width / 2, said[0].height / 2))
        }

        /// A press on a closed row's time that goes on into a drag opens the row and sweeps the time — the words that
        /// were under the press, though the open row moves them — and picks nothing.
        function test_a_drag_from_a_closed_rows_time_sweeps_the_time() {
            showEntries(manyEntries(5))
            const row = rowAt(1)
            verify(!pane.rowOpen, "nothing open")
            const at = middleOf(row, "2m ago")
            sweep(row, Qt.point(at.x + 12, at.y), Qt.point(at.x - 12, at.y))
            verify(pane.rowOpen && pane.openAt === 1, "the drag opened the row")
            verify(row.tookWords !== "" && "2m ago".indexOf(row.tookWords) >= 0, "the time was swept: " + row.tookWords)
            compare(page.pickPresses, [], "a drag that took words picks nothing")
        }

        /// …and one on a closed row's name sweeps the name.
        function test_a_drag_from_a_closed_rows_name_sweeps_the_name() {
            showEntries(manyEntries(5))
            const row = rowAt(1)
            const at = middleOf(row, "main-1 reset")
            sweep(row, Qt.point(at.x - 20, at.y), Qt.point(at.x + 20, at.y))
            verify(row.tookWords !== "" && "main-1 reset".indexOf(row.tookWords) >= 0, "the name was swept: "
                   + row.tookWords)
            compare(page.pickPresses, [])
        }

        /// The air left of an open row's time, on its line, is the time's: a drag from there sweeps the time, not the
        /// line beside it.
        function test_a_drag_from_the_air_beside_an_open_rows_time_sweeps_the_time() {
            showEntries(manyEntries(5))
            restOnRow(1)
            const row = rowAt(1)
            const time = found(row, item => item.sweepable === true && item.text === "2m ago")
            compare(time.length, 1, "the open row's time is a field")
            const left = time[0].mapToItem(row, Qt.point(-6, time[0].height / 2))
            const right = time[0].mapToItem(row, Qt.point(time[0].width - 1, time[0].height / 2))
            sweep(row, left, right)
            verify(row.tookWords !== "" && "2m ago".indexOf(row.tookWords) >= 0, "the time was swept: " + row.tookWords)
            compare(page.pickPresses, [], "a drag that took words picks nothing")
        }

        /// A press that takes no words is the row's click: it picks the entry, as it does a closed row's.
        function test_a_click_on_an_open_rows_time_picks_the_entry() {
            showEntries(manyEntries(5))
            restOnRow(1)
            const row = rowAt(1)
            const at = middleOf(row, "2m ago")
            mouseClick(row, at.x, at.y)
            compare(page.pickPresses, [1], "the entry picked")
        }
    }
}
