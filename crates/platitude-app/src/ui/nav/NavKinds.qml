pragma Singleton

import QtQuick
import platitude.ui

// The left menu's sections in the order they stack, each by its kind: its name, the mark it wears, the colour that mark
// is drawn in wherever the section speaks — its heading (`NavHeader`), its cell on the folded rail (`NavRail`, which
// draws the mark alone and says the name to a screen reader), its eye (`NavEye`) —, and that colour a step down
// (デザイン規約 §暗く落とした段). A grey's step down is `borderStrong`.
QtObject {
    id: kinds

    readonly property var all: [
        { kind: "branch", caption: qsTr("BRANCHES"), icon: "branch", tint: Theme.accent, dim: Theme.accentDim },
        { kind: "remote", caption: qsTr("REMOTES"), icon: "remote", tint: Theme.textSecondary,
          dim: Theme.borderStrong },
        { kind: "worktree", caption: qsTr("WORKTREES"), icon: "tree", tint: Theme.success, dim: Theme.successDim },
        { kind: "stash", caption: qsTr("STASHES"), icon: "stash", tint: Theme.textSecondary, dim: Theme.borderStrong },
        { kind: "tag", caption: qsTr("TAGS"), icon: "tag", tint: Theme.refTag, dim: Theme.refTagDim }
    ]

    /// The section of `kind`. An unknown kind gets the first — a binding outlives the choice it was made for.
    function of(kind) {
        return kinds.all.find(section => section.kind === kind) ?? kinds.all[0]
    }
}
