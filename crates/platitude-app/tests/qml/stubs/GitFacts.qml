pragma Singleton

import QtQuick

// Stands in for the app's `GitFacts` under `qmltestrunner`, which registers no Rust type (`cargo xtask qmltest` stages
// it into the `platitude` module): the argument-only facts, and of those only the ones read by a part some test stands,
// so that the part can stand there at all. The rules are Rust's (`models::facts`, `encode`, tested there); a test that
// leans on an answer here is testing this stand-in, not the app.
QtObject {
    /// `offers::worktree_rename`'s word for a worktree's row word (`models::nav`) and why it will not open: the
    /// repository's own has none.
    function worktreeRename(state, wontOpen) {
        return state === "MAIN" ? "" : state === "LOCKED" ? "locked" : state !== "PRUNABLE" ? "box"
             : wontOpen === "gone" ? "gone" : "not-a-worktree"
    }
    /// `session::same_path_key` through `samePath`, for paths spelled one way: the same folder, and none where empty.
    function samePath(one, other) {
        return one !== "" && one === other
    }
    /// `System::Mac` through `namesComposed`: no other system composes a ref's name.
    function namesComposed() {
        return false
    }
    /// `encode::chips_shown`: the chips less the ones `gone` names by key, a held mark gone with its worktree
    /// taken off. `gone` is left undefined by a stand-in view with no model behind it.
    function chipsShown(chips, gone) {
        const out = []
        const taken = gone === undefined || gone === null ? [] : gone
        for (const chip of chips || []) {
            if (taken.indexOf(chip.key) >= 0)
                continue
            if (chip.held && taken.indexOf("held:" + chip.name) >= 0)
                out.push(Object.assign({}, chip, { "held": false, "locked": false }))
            else
                out.push(chip)
        }
        return out
    }
    /// `TreeStanding::is_current`: whether `name` is the branch HEAD is on — none while HEAD is on no branch.
    function isCurrent(tree, name) {
        return tree.branch !== "" && name === tree.branch
    }
    /// `encode::ref_kind_word`: the ref a chip's word names, `""` for the two markers.
    function refKind(kind) {
        return kind === "branch" || kind === "remote" || kind === "tag" ? kind : ""
    }
    /// `RefKind::names_branch`: a local or a remote branch's word.
    function namesBranch(kind) {
        return kind === "branch" || kind === "remote"
    }
    /// `encode::named_kind_word`: `refKind`, and `worktree` for the chip of a worktree with no branch (named by its
    /// folder).
    function namedKind(kind) {
        return kind === "worktree" ? "worktree" : refKind(kind)
    }
    /// `encode::shown_matches`: whether a filter's line is in any of the words an entry shows, case folded; a line of
    /// nothing but whitespace leaves every entry in.
    function shownMatches(shown, line) {
        if (line.trim() === "")
            return true
        const needle = line.toLowerCase()
        return shown.some(words => String(words).toLowerCase().indexOf(needle) >= 0)
    }
    /// `encode::row_click_key`: what a click on a graph row is a click on — its chip's key, else its commit's, else "".
    function rowClickKey(oidHex, chipKey) {
        return chipKey !== "" ? chipKey : oidHex !== "" ? "commit:" + oidHex : ""
    }
    /// `encode::file_key`: `<bucket>:<path>`, the key a file row goes by in the pane.
    function fileKey(bucket, path) {
        return bucket + ":" + path
    }
    /// `encode::file_of_key`: that key taken apart at its first colon, `undefined` without one.
    function fileOfKey(key) {
        const cut = key.indexOf(":")
        return cut < 0 ? undefined
                       : { "bucket": key.substring(0, cut), "path": key.substring(cut + 1) }
    }
    /// `identity::IdentityValues` through `identityGiven`: the two boxes' pair as git is handed it, each half trimmed.
    function identityGiven(name, email) {
        return { "name": name.trim(), "email": email.trim() }
    }
    /// `identity::IdentityValues::name_refused` through `identityNameRefused`: nothing but the characters git drops
    /// from a name — ASCII controls and blanks, `,` `:` `;` `<` `>` `"` `\` `'`.
    function identityNameRefused(name) {
        return /^[\x00-\x20,:;<>"\\']*$/.test(name)
    }
    /// `identity::Needs::of_commit` through `commitNeeds`: an amend keeping HEAD's author, and a commit ending a
    /// cherry-pick, record the committer alone.
    function commitNeeds(amend, resetAuthor, opCommand) {
        return (amend && !resetAuthor) || (!amend && opCommand === "cherry-pick") ? "committer" : "both"
    }
    /// `identity::Needs::of_continue` through `continueNeeds`: a stopped rebase's or cherry-pick's step keeps the
    /// stopped commit's author, and records the committer alone.
    function continueNeeds(opCommand) {
        return opCommand === "rebase" || opCommand === "cherry-pick" ? "committer" : "both"
    }
    /// `trailers` through `coAuthorsOf`: whoever a message being typed credits — no one, in the runs that stand a
    /// commit box with nothing typed.
    function coAuthorsOf(body) {
        return []
    }
    /// `menu::lines` through `remoteMenu`: where the remote is, the origin mark, greyed on the remote the keys already
    /// name, the graph's row, and the remote taken away; every row greyed while the tab opens.
    /// `under`: the writes the menu stands under, as footprint words (`RepoTab.menuUnder`). Every row but the graph's
    /// relies on the remotes and the removal on the remote branches too (`menu::decide`), so a footprint naming what a
    /// row relies on — or everything — has it wait, after the mark's own reason (`menu::lines`).
    function remoteMenu(open, remote, markedOrigin, under) {
        const rows = ["remote-url", "mark-origin", "hide-remote", "remove-remote"]
        if (!open)
            return seated({ "rows": rows, "whys": rows.map(() => "opening") })
        const marked = remote !== "" && remote === markedOrigin
        const words = under || []
        const settings = words.some(word => word === "remotes" || word === "everything")
        const listed = settings
            || words.some(word => word === "tracking" || word === "published" || word.startsWith("tracking:"))
        const running = settings ? "running" : ""
        return seated({ "rows": rows, "whys": [running, marked ? "already-origin" : running, "",
                                                 listed ? "running" : ""] })
    }
    /// Each row's seat, as `encode::MenuAnswer` carries it (`menu::Row::place`): its first-level group, its card and
    /// the card's group, and whether it acts on the worktree itself (`menu::Row::on_worktree`) — in core's drawing
    /// order. The app's encode test holds this table to core's, row by row and in order
    /// (`the_test_double_seats_every_row`).
    readonly property var seats: ({
        "branch-here": ["start", "", "", false],
        "reach": ["start", "", "", false],
        "cherry-pick": ["copy", "", "", false],
        "revert": ["copy", "", "", false],
        "apply-changes": ["copy", "", "", false],
        "apply-stash": ["copy", "", "", false],
        "pop-stash": ["copy", "", "", false],
        "squash": ["rewrite", "", "", false],
        "drop": ["rewrite", "", "", false],
        "rebase-interactive": ["rewrite", "", "", false],
        "merge": ["into-here", "", "", false],
        "rebase": ["into-here", "", "", false],
        "reset-soft": ["into-here", "reset", "move", false],
        "reset-mixed": ["into-here", "reset", "move", false],
        "reset-hard": ["into-here", "reset", "move", false],
        "pull": ["sync", "", "", false],
        "push": ["sync", "", "", false],
        "delete-branch": ["delete", "", "", false],
        "delete-remote-branch": ["delete", "", "", false],
        "delete-both": ["delete", "", "", false],
        "drop-stash": ["delete", "", "", false],
        "set-upstream": ["branch-card", "branch", "upstream", false],
        "unset-upstream": ["branch-card", "branch", "upstream", false],
        "hide-branch": ["branch-card", "branch", "graph", false],
        "worktree-here": ["worktree-card", "worktree", "make", false],
        "worktree-add": ["worktree-card", "worktree", "make", false],
        "remove-worktree": ["worktree-card", "worktree", "delete", true],
        "hide-worktree": ["worktree-card", "worktree", "graph", true],
        "tag-here": ["tag-card", "tag", "make", false],
        "push-tag": ["tag-card", "tag", "send", false],
        "delete-tag": ["tag-card", "tag", "delete", false],
        "delete-remote-tag": ["tag-card", "tag", "delete", false],
        "delete-tag-both": ["tag-card", "tag", "delete", false],
        "hide-tag": ["tag-card", "tag", "graph", false],
        "keep-ours": ["resolve", "", "", false],
        "take-theirs": ["resolve", "", "", false],
        "merge-tool": ["resolve", "", "", false],
        "stash-files": ["clear", "", "", false],
        "discard": ["clear", "", "", false],
        "step-pick": ["keep", "", "", false],
        "step-reword": ["keep", "", "", false],
        "step-edit": ["keep", "", "", false],
        "step-squash": ["fold", "", "", false],
        "step-fixup": ["fold", "", "", false],
        "step-drop": ["leave", "", "", false],
        "remote-url": ["configure", "", "", false],
        "mark-origin": ["configure", "", "", false],
        "remove-remote": ["remove", "", "", false],
        "hide-stash": ["graph", "", "", false],
        "hide-remote": ["graph", "", "", false]
    })
    /// A hand-built answer (`rows` / `whys`, in any order, `warns` by row, and any other field) as core's comes: its
    /// `lines` in drawing order, each with its seat and what its press takes beyond its words
    /// (`encode::MenuLine`).
    function seated(answer) {
        const order = Object.keys(seats)
        const at = answer.rows.map((row, i) => i)
                              .sort((a, b) => order.indexOf(answer.rows[a]) - order.indexOf(answer.rows[b]))
        const warns = answer.warns || {}
        const lines = at.map(i => {
            const seat = seats[answer.rows[i]]
            return { "word": answer.rows[i], "why": answer.whys[i], "running": answer.whys[i] === "running",
                     "group": seat[0], "card": seat[1], "cardGroup": seat[2], "onWorktree": seat[3],
                     "warn": warns[answer.rows[i]] || "" }
        })
        const out = Object.assign({}, answer, { "lines": lines })
        delete out.rows
        delete out.whys
        delete out.warns
        return out
    }
}
