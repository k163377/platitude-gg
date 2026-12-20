import QtQuick
import QtTest
import platitude.ui.words

// What is said of a worktree a tab was sent to and git would not open (`OpenWords.worktreeNotOpened`): the same heading
// for every reason, and under it what became of the worktree, then its folder (デザイン規約 §リポジトリを開く).
Item {
    TestCase {
        name: "OpenWords"

        function test_a_worktree_that_did_not_open_is_named_then_told_of_data() {
            const at = " — C:/work/topic"
            return [
                { tag: "gone", line: "The folder is gone" + at },
                { tag: "not-a-worktree", line: "It is not a worktree now" + at },
                { tag: "timed-out", line: "git did not answer in time" + at },
                // With no sentence of their own here: what the other seats head them with.
                { tag: "untrusted", line: OpenWords.openFailure("untrusted") + at },
                { tag: "config", line: OpenWords.openFailure("config") + at },
                { tag: "other", line: OpenWords.openFailure("other") + at }
            ]
        }
        function test_a_worktree_that_did_not_open_is_named_then_told_of(row) {
            compare(OpenWords.worktreeNotOpened("topic"), "topic was not opened")
            compare(OpenWords.worktreeNotOpenedWhy(row.tag, "C:/work/topic"), row.line)
        }
    }
}
