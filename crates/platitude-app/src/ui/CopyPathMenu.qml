pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui

// The ways a file's path goes on the clipboard, one card at every entrance that names files: a worktree file row's
// menu, a commit's changed file's, and the diff's own text (its file). Shaped on IntelliJ's `Copy Path/Reference…`
// (user decision — ask before changing): the forms wait one level down, so the first level keeps one row for them all.
// GitHub's links are not among them (user decision — the menus' cards stay as they were split): they leave for the
// web, and stand on their own card (`GitHubMenu`).
//
// The rows, IntelliJ's in IntelliJ's order, each saying the form it puts there: the absolute path in the platform's
// spelling, the file name, the path from the repository root as git names it, and — only where lines are named, the
// diff's selection — the reference (`path:7`, `path:3-4`). What each row copies is Rust's (`urlpath::PathForm`). A
// row's noun takes the number of files (`Absolute paths`); the title is the card's name and keeps its one spelling.
// Several files go one a line.
//
// It reads no model: the carrying menu stands it on its files and lines as it opens (`standOn`), and again where the
// carrying menu follows what moved with it up (`FileRowMenu.standOn`). Reading what is on screen only, so a running
// command holds none of the rows.
AppMenu {
    id: copyMenu

    /// The worktree the files lie in: the tab's own (`RepoTab.repoPath`), or the one a diff on screen was read from
    /// (`RepoPage.openCodeMenu`).
    property string worktreePath: ""
    /// The files, as git names them from that worktree's root.
    property var paths: []
    /// The new file's lines a reference names, first and last; 0 names none.
    property int firstLine: 0
    property int lastLine: 0
    readonly property int files: copyMenu.paths.length

    /// What a row puts on the clipboard; the page owns the clipboard.
    signal copyRequested(string text)

    function standOn(worktreePath, paths, firstLine, lastLine) {
        copyMenu.worktreePath = worktreePath
        copyMenu.paths = paths
        copyMenu.firstLine = firstLine
        copyMenu.lastLine = lastLine
    }
    /// What the row of `form` (`urlpath::PathForm`'s word) puts on the clipboard.
    function copied(form) {
        return GitFacts.pathCopy(form, copyMenu.worktreePath, copyMenu.paths, copyMenu.firstLine, copyMenu.lastLine)
    }

    //: The card of the forms a file's path can be copied in, as IntelliJ names its own: an absolute path, the file
    //: name, the path from the repository root, a `path:line` reference.
    words: qsTr("Copy path/reference")
    applies: copyMenu.files > 0
    // No row here is held, so the card fits its rows (`AppMenu.widthFloor`).
    widthFloor: 0

    // Each row names its form once, read by its press and by the headless report alike
    // (`AutoActDriver.pathCardLines`).
    AppMenuItem {
        id: absoluteRow
        readonly property string form: "absolute"
        words: copyMenu.files > 1 ? qsTr("Absolute paths") : qsTr("Absolute path")
        startsCommand: false
        onTriggered: copyMenu.copyRequested(copyMenu.copied(absoluteRow.form))
    }
    AppMenuItem {
        id: nameRow
        readonly property string form: "name"
        words: copyMenu.files > 1 ? qsTr("File names") : qsTr("File name")
        startsCommand: false
        onTriggered: copyMenu.copyRequested(copyMenu.copied(nameRow.form))
    }
    AppMenuItem {
        id: relativeRow
        readonly property string form: "relative"
        words: copyMenu.files > 1 ? qsTr("Paths from repository root") : qsTr("Path from repository root")
        startsCommand: false
        onTriggered: copyMenu.copyRequested(copyMenu.copied(relativeRow.form))
    }
    AppMenuItem {
        id: referenceRow
        readonly property string form: "reference"
        //: The file and its line, `src/main.rs:7`, as compilers and IDEs name a place in a file.
        words: qsTr("Reference")
        offered: copyMenu.firstLine > 0
        startsCommand: false
        onTriggered: copyMenu.copyRequested(copyMenu.copied(referenceRow.form))
    }
}
