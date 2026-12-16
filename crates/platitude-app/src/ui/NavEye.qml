import QtQuick
import platitude.ui
import platitude.ui.nav
import platitude.ui.words

// The left menu's eye: whether the graph draws what it stands ahead of (`platitude_core::hiding`) — a section's heading
// (`NavHeader`), a ref's, a folder's, a worktree's or a stash's row (`NavItemDelegate`) — and the press that turns it
// the other way. It stands in the menu's column of eyes (`NavColumns.eyeMiddle`).
//
// The shape says which way it stands, `eye-off` for hidden, whatever the hand is doing: the tint only says whether the
// hand is there to press it (`handNear`). Until then it is a step down (user decision — ask before changing): the eyes
// stand on every heading and down every hidden row, and at full strength they outweigh the names. Hidden, it is dimmed
// and lit with the words beside it, by `dimFade`: the kind's `dim` keeps twice the light and would stand out of what it
// is part of (デザイン規約 §暗く落とした段). An eye, since a flag would read as a tag itself.
MarkToolButton {
    id: eye

    /// The section's kind (`NavKinds`), whose colour it wears.
    property string kind: "branch"
    /// What it says (`NavSectionModel.graphEye`, a row's `graph_eye`): `shown`, `hidden`, or empty where no rule is
    /// about the thing.
    property string says: "shown"
    /// What it stands ahead of, for the words: empty on a section's heading. `nameMark` the mark that name wears
    /// (デザイン規約 §ref の種別「名前の印」), `folder` for a folder of refs, which a press turns whole.
    property string name: ""
    property string nameMark: ""
    property bool folder: false
    /// The hand is on what it stands ahead of.
    property bool handNear: false
    readonly property bool hidden: eye.says === "hidden"
    /// The name in what it says (`tip`), as code behind its mark (`TipAsk.marksNow`).
    readonly property var tipMarks: Words.marksOf(name => Words.eyePress(eye.hidden, eye.kind, name, eye.folder),
                                                  [[eye.name, eye.nameMark]])

    mark: eye.hidden ? "eye-off" : "eye"
    tone: eye.handNear || eye.hidden ? NavKinds.of(eye.kind).tint : NavKinds.of(eye.kind).dim
    toneFade: eye.hidden && !eye.handNear ? Metrics.dimFade : 1
    // The press hangs out of the column either side of the ink, as far as the heading's chevron; the wash is the mark's
    // own box, so lit it stands clear of that chevron (規約 §QML 実装ルール「広げるのは判定だけ」).
    x: NavColumns.eyeMiddle - eye.width / 2
    topInset: eye.padding
    bottomInset: eye.padding
    leftInset: eye.padding
    rightInset: eye.padding
    // What a press does, in the words the thing's menu says (`HideMenuItem`). In a box on the eye itself, over or under
    // it, a row's eye too (user decision — ask before changing): beside the row as the row's own words are, it would
    // stand the whole name away from the eye, and fall before a hand going to copy the name in it got there.
    tip: Words.eyePress(eye.hidden, eye.kind, eye.name, eye.folder)
    Accessible.name: eye.tip
}
