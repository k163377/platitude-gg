import QtQuick
import QtTest
import platitude.ui

// The notices nobody has read, walked through the orders they arrive, are read and are over in (`NoticeStack`): order
// is the whole rule, and a picture holds the front one alone. That the page dresses the bar off them is the verbs'
// (`notice-stack`, `fetch-recover`).
Item {
    id: root
    width: 200
    height: 100

    readonly property NoticeStack stack: NoticeStack {
        id: stack
    }

    TestCase {
        id: paths
        name: "NoticeStack"

        function init() {
            stack.unread = []
        }
        function notice(label, more) {
            return Object.assign({ "label": label }, more)
        }
        /// The front one's words and how many stand behind it, as the bar wears them.
        function stands() {
            return stack.front === null ? "none" : stack.front.label + " +" + stack.behind
        }

        function test_the_newest_stands_in_front_and_reading_it_brings_the_one_before_back() {
            stack.add(paths.notice("push"))
            stack.add(paths.notice("pull"))
            compare(paths.stands(), "pull +1")
            stack.read()
            compare(paths.stands(), "push +0")
            stack.read()
            compare(paths.stands(), "none")
            compare(stack.behind, 0)
            stack.read()
            compare(paths.stands(), "none", "nothing to read is no error: Escape can be pressed twice")
        }

        function test_the_same_words_twice_are_two() {
            stack.add(paths.notice("pull"))
            stack.add(paths.notice("pull"))
            compare(paths.stands(), "pull +1")
        }

        /// The same failure pressed into again is told again, in front, and once: the older one says nothing more. One
        /// that says another thing, or does not fold, is its own.
        function test_one_that_folds_takes_the_place_of_the_same_unread() {
            const fetch = (detail, at) => paths.notice("fetch", { "detail": detail, "folds": true, "href": at })
            stack.add(fetch("no key", "first"))
            stack.add(paths.notice("push", { "detail": "no key" }))
            verify(stack.add(fetch("no key", "second")), "told, so the bar shows it happen")
            compare(paths.stands(), "fetch +1")
            compare(stack.front.href, "second", "its link goes to the newest one's row")
            stack.add(fetch("no credentials", "third"))
            compare(paths.stands(), "fetch +2", "another reason is another notice")
            stack.read()
            stack.read()
            compare(paths.stands(), "push +0")
            stack.add(paths.notice("push", { "detail": "no key" }))
            compare(paths.stands(), "push +1", "and what does not fold is stacked")
        }

        function test_what_is_over_goes_from_wherever_it_stands_and_nothing_else_does() {
            stack.add(paths.notice("fetch", { "about": "fetch" }))
            stack.add(paths.notice("push", { "about": "" }))
            stack.add(paths.notice("merge"))
            verify(!stack.over("fetch"), "the one in front stays")
            compare(paths.stands(), "merge +1")
            stack.add(paths.notice("fetch", { "about": "fetch" }))
            verify(stack.over("fetch"), "the one in front went")
            compare(paths.stands(), "merge +1")
            verify(!stack.over("fetch"), "nothing about it left")
        }

        function test_nothing_over_with_nothing_unread() {
            verify(!stack.over("fetch"))
        }

        function test_one_piece_of_standing_news_is_stacked_once_until_it_is_read() {
            verify(stack.add(paths.notice("reads", { "once": "reads" })))
            stack.add(paths.notice("push"))
            verify(!stack.add(paths.notice("reads", { "once": "reads" })), "unread still, behind another")
            compare(paths.stands(), "push +1")
            stack.read()
            stack.read()
            verify(stack.add(paths.notice("reads", { "once": "reads" })), "read, so news again")
        }
    }
}
