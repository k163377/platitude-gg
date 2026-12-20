import QtQuick

// Stands in for the app's `RepoTab` (`cargo xtask qmltest` stages it into the `platitude` module), for a part that
// names the type for the tab it is handed: what those parts read of it, which the test writes, and the writes they ask
// of it, which the test hears.
QtObject {
    property string state: "open"
    property string repoPath: ""
    property bool standing: false
    property bool refsAsFiles: true
    property int writesOutRevision: 0
    property int nameRulesSeq: 0
    property var pressesOut: ({ "doorsHeld": false })

    signal branchAsked(string name, string at, bool switchTo)

    function createBranch(name, at, switchTo) {
        branchAsked(name, at, switchTo)
    }
    function doorWaits(door, subject) {
        return false
    }
}
