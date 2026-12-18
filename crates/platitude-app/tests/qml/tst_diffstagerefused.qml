import QtQuick
import QtTest
import platitude.ui

// The diff band's whole-file word greys where git would turn the press down for good, as the file's row's mark does
// (`DiffPaneHeader.refusedWhy`, `WipPane.stageWhy`): off, it says why. Driven by the band's own inputs.
Item {
    id: root
    width: 600
    height: 100

    DiffPaneHeader {
        id: header
        width: root.width
        title: "art/cover.psd"
        tallyPlus: "+1"
        tallyMinus: "-1"
        tallyPlusCut: "+1"
        tallyMinusCut: "-1"
        fromWorktree: true
        staged: false
        writable: true
        worktreeName: ""
        conflicted: false
        busy: false
        split: false
    }

    TestCase {
        name: "DiffStageRefused"
        when: windowShown

        function test_a_refusal_greys_the_word_and_its_absence_lights_it() {
            header.refusedWhy = ""
            verify(header.stageOffered, "nothing refuses: the word takes a press")
            header.refusedWhy = "Git LFS is not installed"
            verify(!header.stageOffered, "git would refuse: the word is greyed")
            header.staged = true
            verify(!header.stageOffered, "the staged side's word too")
            header.refusedWhy = ""
            verify(header.stageOffered)
        }
    }
}
