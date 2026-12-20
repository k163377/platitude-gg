import QtQuick
import QtTest
import platitude.ui
import platitude.ui.words

// The row of a worktree on no branch, renamed by its folder: the box, or why there is none — what the worktree is, as
// its row's mark and hover have it (`NavItemDelegate.renameNames`).
Item {
    id: root
    width: 300
    height: 100

    HandWatch { id: hand }

    NavItemDelegate {
        id: row
        index: 0
        name: "topic"
        full: "C:/worktrees/topic"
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
        folder: false
        eol_mark: false
        counts: ({ "ahead": 0, "behind": 0, "level": true })
        graph_eye: ""
        wont_open: ""
        listWidth: root.width
        height: Theme.rowHeight
        paneHand: hand
        kindHint: "worktree"
    }

    TestCase {
        name: "WorktreeRename"

        function test_a_worktree_with_no_box_is_called_what_it_is_data() {
            return [
                { tag: "whole", change: "", wont: "", says: "" },
                { tag: "locked", change: "LOCKED", wont: "", says: "This worktree is locked" },
                { tag: "locked, its folder gone", change: "LOCKED", wont: "gone", says: "This worktree is locked" },
                { tag: "its folder gone", change: "PRUNABLE", wont: "gone",
                  says: "This worktree's folder is missing" },
                { tag: "its folder without its .git", change: "PRUNABLE", wont: "not-a-worktree",
                  says: "It is not a worktree now" },
            ]
        }
        function test_a_worktree_with_no_box_is_called_what_it_is(data) {
            row.change = data.change
            row.wont_open = data.wont
            const asked = row.renameNames()
            compare(asked.refused === undefined, data.says === "", "a box opens on one that stands whole alone")
            compare(Words.worktreeRenameWhy(asked.refused), data.says)
        }
    }
}
