pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.nav
import platitude.ui.hover

// A changed-file row (commit file list): tree view shows indented, collapsible directory rows with leaf names;
// path view shows flat full paths.
Item {
    id: fileRow
    /// What its list sets ahead of the columns of its own (`NavColumns.leadOf`); 0 for none.
    property real leadRoom: 0
    required property var model
    /// Its place in the list's model, which follows its row as the model tells its inserts and removes — what a read's
    /// keeper brings the row back by (`RowKeep.land`).
    readonly property int index: fileRow.model.index
    property real listWidth: 200

    readonly property string changeText: model.change ?? ""
    readonly property string nameText: model.name ?? ""
    /// The whole path — what a diff is asked for by, what the hover says, what the walk finds a row by. **Its own
    /// property**, as `NameCell.folded` is: a commit's changed files spell it `path` (`models::details::FileItem`,
    /// the answer below), a worktree's `full` (`models::nav::Role`), so that pane says so. A role the model does
    /// not answer reads back `undefined` silently — every row then holds the same empty string: all of them light
    /// while nothing is read, and none while a file is. A folder row handed its fold key here would say `whole:src`
    /// wherever it names itself.
    property string pathText: model.path ?? ""
    /// Which side of the index this row's bytes are on, empty for a commit's changed files. Half of what addresses
    /// the file (`Bucket::routing_of`): the page opens the diff by the pair.
    property string bucket: ""
    /// What a folder row folds by — its own key: a commit's files keep one field for both (the answer here), a
    /// worktree's model folds by `<run>:<path>`, so that pane says which is which.
    property string foldKey: fileRow.pathText
    readonly property string origPathText: model.orig_path ?? ""
    /// The source written the way this row writes names — what the row shows; `origPathText` addresses the diff.
    readonly property string origNameText: model.orig_name ?? ""
    readonly property bool isFolder: (model.folder ?? false) === true
    /// A shut folder row — a field of its own here; the sidebar's model packs it into the change code, so that pane
    /// says so (`NameCell.folded`).
    property bool isFolded: (model.collapsed ?? false) === true
    /// The path the middle pane is reading, handed down by the pane. Never a folder: a folder has no diff.
    property string readPath: ""
    readonly property bool selected: !fileRow.isFolder && fileRow.pathText === fileRow.readPath
    /// What the walk over this list calls this row, empty on a folder (`FileRowWalk`).
    readonly property string walkKey: fileRow.isFolder ? "" : fileRow.pathText
    /// Automation: that name while the row is painted as read, off the rectangle's own `visible` — reading the
    /// condition back would go green with the rectangle unwired.
    readonly property string litKey: selectedBox.visible ? fileRow.walkKey : ""
    /// Automation: the same rectangle as a bare answer, for counting (`FileRowWalk.litRows`).
    readonly property bool litNow: selectedBox.visible
    /// Automation: the turn this row's fold arrow is drawn at, -1 on a file row (`NameCell.foldTurn`).
    readonly property real foldTurn: nameCell.foldTurn

    /// Stands in for the pointer where headless cannot put one (_PGG_AUTO_ACT=path-tip). -1 points at no row.
    property int pointedTipRow: -1
    /// **`>= 0` first**: a pooled delegate reports `index` -1 (rules-refs/app-ui.md「プールへ戻された delegate は」).
    readonly property bool tipPointedAt: fileRow.pointedTipRow >= 0
                                         && fileRow.pointedTipRow === fileRow.model.index

    signal activated(string bucket, string path, string origPath)
    signal folderToggled(string key)
    /// The menu on this file, asked of the list's owner — a list with none leaves it unanswered.
    signal menuRequested(string path, string origPath, string change)

    /// A press on this row — a folder folds, a file is read. The handler below and a headless run both enter here
    /// (verify-ui §壊れない動詞の実装と反復): a run that handed the model's answer past the row would go green with the
    /// row reading nothing.
    function press() {
        if (fileRow.isFolder)
            fileRow.folderToggled(fileRow.foldKey)
        else
            fileRow.activated(fileRow.bucket, fileRow.pathText, fileRow.origPathText)
    }
    /// A right-click on this row, and the menu key on it (`DetailsPane.menuFromKeys`). A folder has none.
    function askMenu() {
        if (!fileRow.isFolder)
            fileRow.menuRequested(fileRow.pathText, fileRow.origPathText, fileRow.changeText)
    }

    width: listWidth
    height: Theme.rowHeight

    /// Pooled, the delegate stays `visible` where its row last stood (`NavItemDelegate.pooled`): the row it showed
    /// left the list or the screen, and its tip goes with it — but for the box the hand is reading (`Tips.dropIn`).
    property bool pooled: false
    ListView.onPooled: {
        fileRow.pooled = true
        Tips.dropIn(fileRow)
    }
    ListView.onReused: fileRow.pooled = false

    // The row whose diff is on screen, under the hover wash, which is an overlay colour. Lit (user decision — ask
    // before changing): with the middle pane on a file's diff and no mark in the list, nothing in the window but the
    // reader's memory says which file is being read. Files only (a folder has no diff), and out when the diff closes —
    // the light means "being read", the same in both lists (`FileRowWalk`).
    Rectangle {
        id: selectedBox
        anchors.fill: parent
        color: Theme.bgSelected
        visible: fileRow.selected
    }
    Rectangle {
        anchors.fill: parent
        color: Theme.bgHover
        visible: fileMouse.containsMouse
    }

    NameCell {
        id: nameCell
        anchors.fill: parent
        // In the columns every list stands its rows in (`NavColumns`): a file's name stands where a branch's does.
        anchors.leftMargin: NavColumns.rowAt(fileRow.model.depth ?? 0, fileRow.leadRoom)
        // The pane's scroll bar gutter — anything short stands an elided name's last glyph under the bar
        // (the sidebar row's right edge, `NavItemDelegate`).
        anchors.rightMargin: Theme.navBarGutter
        folder: fileRow.isFolder
        folded: fileRow.isFolded
        change: fileRow.changeText
        name: fileRow.nameText
        origPath: fileRow.origNameText
    }
    MouseArea {
        id: fileMouse
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        // Or a click with a tremor hands the grab to the list (rules-refs/app-ui.md「行は渡されたドラッグを手放さない」).
        preventStealing: true
        onClicked: mouse => {
            if (mouse.button === Qt.RightButton)
                fileRow.askMenu()
            else
                fileRow.press()
        }
    }
    /// The path the box says, as code behind the file's mark — a folder row's behind the folder (デザイン規約 §ref の種別
    /// 「ファイルの名前の印」); read by the box off its target (`TipAsk.marksNow`).
    readonly property var tipMarks: fileRow.pathText === "" ? []
                                    : [[0, fileRow.isFolder ? "folder" : "file", undefined, fileRow.pathText.length]]
    readonly property TipAsk rowTip: TipAsk {
        target: fileRow
        // Hover always says the path (デザイン規約 §hover のツールチップ), on every row — CHANGES and a commit's files,
        // folder rows their own path. Even where the shown name is the path (paths view): the test that would tell
        // (name equals path, label not elided) is not readable off the screen, and one row would tip or not by path
        // length and pane width. Not the menus' rule, where a row's elision only stands in for a missing reason
        // (§メニュー). Behind a standing menu the window's seat holds
        // the box down (`TipSeat`'s machine, `HoverSeat.blockedBy`, §メニュー), not this ask: an ask that fell for the
        // menu reads as the hand leaving the row, and the box would come back under the still hand the moment the menu
        // went.
        asked: fileMouse.containsMouse || fileRow.tipPointedAt
        words: fileRow.pathText
        // Out of the list, never over the rows either side.
        rowSide: "left"
    }
}
