pragma Singleton

import QtQuick
import platitude.ui

// The left menu's sections in the order they stack, each by its kind: the mark it wears, the colour that mark is drawn
// in wherever the section speaks — its heading (`NavHeader`), its cell on the folded rail (`NavRail`), its eye
// (`NavEye`) —, and that colour a step down (デザイン規約 §暗く落とした段). A grey's step down is `borderStrong`.
QtObject {
    id: kinds

    readonly property var all: [
        { kind: "branch", icon: "branch", tint: Theme.accent, dim: Theme.accentDim },
        { kind: "remote", icon: "remote", tint: Theme.textSecondary, dim: Theme.borderStrong },
        { kind: "worktree", icon: "tree", tint: Theme.success, dim: Theme.successDim },
        { kind: "stash", icon: "stash", tint: Theme.textSecondary, dim: Theme.borderStrong },
        { kind: "tag", icon: "tag", tint: Theme.refTag, dim: Theme.refTagDim }
    ]

    /// The section of `kind`. An unknown kind gets the first — a binding outlives the choice it was made for.
    function of(kind) {
        return kinds.all.find(section => section.kind === kind) ?? kinds.all[0]
    }
}
