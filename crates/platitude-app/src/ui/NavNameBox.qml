import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui
import platitude.ui.nav
import platitude.ui.words

// The box a sidebar row's name goes into — new branch, new tag, new branch in a worktree of its own or rename, told
// apart by the mode (`SidebarRowGestures`). Drawn outside the list so it can grow past the pane over the graph, head
// held where it opens (`headBack`): a box too narrow for its text says nothing
// (デザイン規約 §グラフ行のダブルクリック「箱のプレースホルダは全文」).
//
// In the name's own place — a change of what is shown is enough here (規約 §可否・警告の出し場所). It opens with all of it
// selected; Enter commits, Escape and a click elsewhere cancel, dropping what was typed without asking: all that is
// lost is a few seconds of retyping.
SlimField {
    id: box

    /// The row this box stands on, and the seat in it — the name's column — that the box's least width runs to the end
    /// of and its head is measured back from (`headBack`).
    required property Item row
    required property Item seat
    /// Where the box is drawn (`NavList.boxLayer`); null keeps it in its seat, for a floating panel.
    property Item drawnIn: null
    /// In that layer: across, where this row's columns begin; down, where the list's rows begin, scrolled — the row's
    /// own `y` is added here. Then the list's own top and height — so the box scrolls with its row and leaves with it
    /// (`NavList`).
    property point rowsAt: Qt.point(0, 0)
    property real rowsTop: 0
    property real rowsHeight: 0
    /// Whether this row is being typed into, for what ("branch" / "tag" / "worktree" / "rename"), and with what — held
    /// by the sidebar, since the delegate is recycled.
    property bool editing: false
    property string mode: ""
    property string carried: ""
    /// How many folds in the row stands (`NavItemDelegate.depth`): the folders over it in BRANCHES, its remote's row
    /// and the folders under that in REMOTES; 0 in the lists that do not fold (`headBack`).
    property int folds: 0
    property string refusedWhy: ""
    /// A worktree's folder in `refusedWhy`, empty for none: the tip stands the tree mark in front of it
    /// (`TipAsk.markWord`, デザイン規約 §ref の種別「名前の印」).
    property string refusedMark: ""
    readonly property string tipMarkWord: box.refusedMark
    /// The branch, tag or remote in `refusedWhy`, behind their marks (`TipAsk.marksNow` reads them off the box).
    property var refusedMarks: []
    readonly property var tipMarks: box.refusedMarks
    /// The kind of name being typed — the mode, or the row's kind on a rename — which the frame and the placeholder
    /// say (`SlimField.focusTone` — §ref の種別: 枠 = 種別).
    property string namesKind: ""

    /// `submitted`, not `accepted`: that is the field's own Enter signal.
    signal typed(string text)
    signal submitted(string text)
    signal cancelled()

    readonly property real rowTop: box.rowsAt.y + box.row.y
    readonly property bool rowInView: box.rowTop >= box.rowsTop
        && box.rowTop + box.row.height <= box.rowsTop + box.rowsHeight
    /// What the box opened holding, latched: a right edge that walks under the caret cannot be aimed at
    /// (rules/app-ui.md「測って押し出す値は、元のプロパティを自分で読み直す関数にする」). The box wants room for that and for the placeholder whole.
    property string inkText: ""
    readonly property real wantWidth:
        Math.ceil(Math.max(ink.implicitWidth, placeholderInk.implicitWidth)) + box.leftPadding + box.rightPadding
    /// How far ahead of its seat the box's head stands. **A rename starts from one place in its list, in a folder or
    /// not and however deep: the list's head, the mark seat where the top folds' chevrons stand** (`origin`'s in
    /// REMOTES; user decision — ask before changing). The box holds the name whole, folders and all: nested under the
    /// folders its own text names, it would read as inside them twice. A list that neither folds nor seats a mark
    /// (TAGS, STASHES, WORKTREES) has its head where the row's name begins. A new name's box stands in the row's name.
    /// The row's columns begin at its name cell (`NavRowBody.boxSeat`), the seat `x` in from there, and stand as far
    /// in from the list's head as its folds set them (`NavColumns.rowAt`): the way back to the list's head.
    readonly property real headBack:
        box.mode === "rename" ? box.seat.x + NavColumns.rowAt(box.folds) - NavColumns.rowAt(0) : 0

    // Filled here on open and on rebuild, not from the row's handler: that can run before this `editing` catches up,
    // leaving the box empty and without the keyboard.
    onEditingChanged: box.takeFocus()
    Component.onCompleted: box.takeFocus()
    function takeFocus() {
        if (!box.editing)
            return
        box.text = box.carried
        box.inkText = box.carried
        box.selectAll()
        box.forceActiveFocus()
    }

    /// Whether the box is drawn out in the layer — whenever there is one, not only while editing: a reparent drops
    /// the keyboard.
    readonly property bool out: box.drawnIn !== null
    /// Where that layer stands in the window: at its left edge for the left menu, a rail's width in for the folded
    /// rail's peek (`SectionPeekPopup`). Read as the box is drawn out: a layer does not move while a name is typed.
    readonly property real layerAt: box.drawnIn !== null ? box.drawnIn.mapToItem(null, 0, 0).x : 0
    parent: box.out ? box.drawnIn : box.seat
    visible: box.editing && (!box.out || box.rowInView)
    x: (box.out ? box.rowsAt.x + box.seat.x : 0) - box.headBack
    y: (box.out ? box.rowsAt.y + box.row.y : 0) + (box.row.height - box.height) / 2
    // At least the seat from the head on, at most the window's edge less the cards' cap (デザイン規約 §メニュー) — in the
    // window's x: `x` is the layer's, which stands `layerAt` in.
    width: !box.out ? box.seat.width + box.headBack
         : Math.max(box.seat.width + box.headBack,
                    Math.min(box.wantWidth, box.Window.width - box.layerAt - box.x - Theme.spaceXxl))
    font.pixelSize: Theme.fontMd
    // A tag has a colour to say, and so does a worktree — a branch made out in another one, or a worktree's own folder
    // (that worktree's green, as the graph's box wears it — `GraphRowChips`); the others would read as the plain focus
    // ring anyway.
    focusTone: box.namesKind === "tag" ? Theme.refTag
             : box.namesKind === "worktree" || box.namesKind === "worktreeFolder" ? Theme.success : Theme.borderFocus
    // What goes in the box, by kind — a rename rubbed out shows it too. A new worktree's and a remote's are branch
    // names; a stash's name is its message, a worktree on no branch is named by its folder
    // (デザイン規約 §グラフ行のダブルクリック「箱のプレースホルダ」).
    placeholderText: box.namesKind === "tag" ? qsTr("Tag name")
                   : box.namesKind === "stash" ? qsTr("Stash name")
                   : box.namesKind === "worktreeFolder" ? qsTr("Worktree name") : Words.branchName
    onTextEdited: box.typed(box.text)
    // Refused: Enter does nothing, and the frame and tooltip say why.
    onAccepted: {
        if (!box.refused)
            box.submitted(box.text)
    }
    Keys.onEscapePressed: box.cancelled()
    // Why Enter did nothing (規約 §hover のツールチップ).
    /// The refusal is up on this box — the seat's own answer (`TipAsk.shown`), for the row and the runs.
    readonly property bool tipShown: refusalTip.shown
    readonly property TipAsk refusalTip: TipAsk {
        id: refusalTip
        target: box
        asked: box.tipTyped
        typed: true
        words: box.refusedWhy
        markWord: box.refusedMark
    }
    /// That tip answers what is typed, not a hand: it stands until the typing changes it (`TipAsk.typed`) — a hand
    /// walking elsewhere, another target's hover and a held scroll bar leave it standing (in the folded rail's peek the
    /// box stays open while the peek's own bar is used to look through the names). Asks `visible`, not focus: carried
    /// from its seat into the layer (`parent`), the box gives the keyboard up and takes it back, and that hand-off
    /// lands inside this binding's own write — Qt reads it as `Binding loop detected` and drops the update, so on
    /// `activeFocus` whether the tip rises hangs on somebody asking next. Only a carried box has this (the graph's
    /// `GraphRowChips.nameField` stays put and asks `activeFocus`); the box on screen is the one typed into.
    readonly property bool tipTyped: box.refused && box.visible && box.refusedWhy !== ""

    /// Where the box came out (_PGG_AUTO_ACT=nav-branch-box / nav-rename-box): a clipped or scrolled-away box is
    /// nothing a picture answers.
    readonly property string cameOut:
        Math.round(box.x) + "," + Math.round(box.y)
        + " row=" + Math.round(box.rowTop) + " list=" + Math.round(box.rowsTop)
        + "+" + Math.round(box.rowsHeight) + " out=" + box.out

    // Measure `inkText` and the placeholder apart from the field, whose own layout needs a width first.
    PlainTextLabel {
        id: ink
        visible: false
        text: box.inkText
        font: box.font
    }
    PlainTextLabel {
        id: placeholderInk
        visible: false
        text: box.placeholderText
        font: box.font
    }
}
