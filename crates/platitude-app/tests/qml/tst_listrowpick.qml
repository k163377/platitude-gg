import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui
import "chips.js" as Chips

// A double-click on a row of the card a chip unfolds into goes where that row leads (デザイン規約 §グラフ行のダブルクリック
// 「カードの行も、行の上と同じ所作で答える」): a branch another worktree holds goes to that worktree, as the graph row's
// double-click does; a worktree with no branch goes into it, on a new branch under its folder's name
// (`WorktreeBranchFlow`); the current branch, a tag and the detached HEAD go nowhere. In at the row's own
// `doubleClick`, where a row takes or turns away the press, for every kind of row: this runner's taps are never a
// double-tap (`tst_tapmodifiers`). Real presses on a card's row — which pair is a double-tap, and what a spaced pair
// does — are the app's `presses::reclick`'s.
Item {
    id: root
    width: 400
    height: 300

    property var picked: []

    RefListPopup {
        id: card
        chipRoom: 300
        onPicked: chip => root.picked = root.picked.concat([chip.key])
    }

    TestCase {
        name: "ListRowPick"
        when: windowShown

        function doubleClickRow(i) {
            card.listRoom = root.height
            card.layOutRows()
            card.open()
            tryCompare(card, "opened", true)
            verify(card.doubleClickRow(i))
            card.close()
            tryCompare(card, "opened", false)
        }

        function test_each_row_goes_where_it_leads() {
            card.records = [Chips.chip("branch", "main", { "isHead": true }),
                            Chips.chip("branch", "topic", { "held": true }), Chips.chip("worktree", "topic-twin"),
                            Chips.chip("branch", "side"), Chips.chip("tag", "v1.0"),
                            Chips.chip("head", "HEAD", { "isHead": true })]
            for (let i = 0; i < card.records.length; i++)
                doubleClickRow(i)
            compare(root.picked, ["branch:topic", "worktree:topic-twin", "branch:side"])
        }
    }
}
