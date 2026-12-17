import QtQuick
import QtTest
import platitude.ui

// How many notices stand behind takes no width from the words of the one in front (`NoticeFace`'s `okSeat`), at every
// width the column under the bar can have, whatever the notice says.
Item {
    id: root
    width: 900
    height: 900

    readonly property string far: "feature/long-running-topic-with-a-long-name"
    /// A line of plain words, a long one, one with a link, names in both lines, and a heading alone.
    readonly property var notices: [
        { "label": "Pushing failed", "detail": "Read the log" },
        { "label": "Fetching failed", "detail": "git has no credentials for the remote — set up a credential helper" },
        { "label": "Pushing failed", "detail": "See the log for details.", "place": "the log" },
        { "label": "origin would not update " + root.far, "marks": [[0, "remote", undefined, 6],
                                                                  [24, "branch", undefined, root.far.length]],
          "detail": "A rule on origin turned it down — see the log", "place": "the log",
          "detailMarks": [[10, "remote", undefined, 6]] },
        { "label": "The upstream of " + root.far + " was not set", "detail": "" }
    ]

    Component {
        id: faceOf
        NoticeFace {
            property var notice: ({})
            label: notice.label
            detail: notice.detail
            marks: notice.marks || []
            detailMarks: notice.detailMarks || []
            detailPlace: notice.place || ""
            detailHref: detailPlace === "" ? "" : "place"
            height: implicitHeight
            lineHeight: 19
        }
    }

    TestCase {
        name: "NoticeFit"
        when: windowShown

        function find(item, asked) {
            if (asked(item))
                return item
            for (const child of item.children) {
                const found = find(child, asked)
                if (found !== null)
                    return found
            }
            return null
        }
        /// Where the pieces stand in the bar: the words' column, the `OK`, and the count where there is one.
        function seats(face) {
            verify(!isPolishScheduled(face) || waitForItemPolished(face))
            const at = item => face.mapFromItem(item, 0, 0, item.width, item.height)
            const count = find(face, item => item.visible && item.text === face.behind + " more")
            return { "words": at(find(face, item => String(item).startsWith("CappedLines"))), "ok": at(face.pill),
                     "count": count === null ? null : at(count) }
        }
        function made(notice, width, behind, room) {
            return createTemporaryObject(faceOf, root, { "notice": notice, "width": width, "behind": behind,
                                                         "room": room === undefined ? Infinity : room })
        }
        function apart(a, b) {
            return a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y
        }

        /// Beside the `OK` only where the words stand there unbroken — as high as they do with nothing behind — and
        /// under it otherwise, where the words have all the width they had but what the count is wider than the `OK`.
        function test_the_count_takes_no_width_from_the_words() {
            const stood = { "beside": 0, "under": 0 }
            for (const notice of root.notices) {
                for (let width = 220; width <= 880; width += 60) {
                    const alone = seats(made(notice, width, 0))
                    compare(alone.count, null)
                    for (const behind of [2, 12]) {
                        const said = notice.label + " at " + width + " with " + behind
                        const face = made(notice, width, behind)
                        const now = seats(face)
                        verify(now.count !== null, said)
                        verify(apart(now.count, now.ok) && apart(now.count, now.words) && apart(now.ok, now.words),
                               said + ": nothing stands on another")
                        compare(now.ok.x + now.ok.width, alone.ok.x + alone.ok.width, said + ": the OK keeps its edge")
                        verify(now.count.x + now.count.width <= now.ok.x + now.ok.width, said)
                        verify(now.count.y >= 0 && now.count.y + now.count.height <= face.height, said)
                        if (now.count.y >= now.ok.y + now.ok.height) {
                            stood.under++
                            compare(now.words.width,
                                    alone.words.width - Math.max(0, now.count.width - now.ok.width), said)
                        } else {
                            stood.beside++
                            compare(now.words.height, alone.words.height, said + ": no line broke for the count")
                        }
                    }
                }
            }
            verify(stood.beside > 0 && stood.under > 0, JSON.stringify(stood))
        }

        /// A notice with nothing to say under its heading is its heading alone, as a question's is: no empty line
        /// keeps a place under it.
        function test_a_heading_alone_keeps_no_line_under_it() {
            const heading = root.notices[4]
            for (const width of [220, 880]) {
                const face = made(heading, width, 0)
                const words = seats(face).words
                compare(words.height, find(face, item => item.text === heading.label).height, "at " + width)
                const said = made({ "label": heading.label, "detail": "Read the log" }, width, 0)
                verify(seats(said).words.height > words.height)
            }
        }

        /// A column too short for the two, one over the other, keeps the bar as low as it was.
        function test_a_short_column_keeps_the_count_beside() {
            const long = root.notices[1]
            const tall = seats(made(long, 300, 2))
            verify(tall.count.y >= tall.ok.y + tall.ok.height)
            const face = made(long, 300, 2, 2 * Theme.spaceMd + Theme.controlHeight)
            const short = seats(face)
            verify(short.count.x + short.count.width <= short.ok.x)
            compare(face.implicitHeight, 2 * Theme.spaceMd + Theme.controlHeight)
        }
    }
}
