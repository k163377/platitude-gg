import QtQuick
import platitude
import platitude.ui

// ---- what the commit menu is standing on ----------------------------
// The row the menu was opened on and the answers its rows stand on: read in `openRowMenu`, and read again on the tree
// as it is while the menu stands (`standAgain`), its rows kept (デザイン規約 §メニュー). Which rows the menu has and why
// each greys are core's (`menu::lines`), drawn by `MenuLines`.
//
// A `QtObject`: it holds no child (rules-refs/structure.md「切り出した非表示のホストは `Item` にする」). The menu
// itself is declared on the page, which gives it an item to measure the window through (「描かないホスト」).
QtObject {
    id: menuState

    required property RepoTab repoTab
    required property WorktreeModel worktree
    /// The worktree as it stood when the write out that may move the tree or HEAD was asked (`RepoPage.treeAtAsk`);
    /// null while none is. Back to null with the menu up, the rows stand on what the write left (`MenuLines.treeHeld`)
    /// — a menu up as it ran, waiting for it or not.
    property var treeAtAsk: null
    /// What the rows are read off, set by the door that stands them: the worktree's `reading` — or, for a menu raised
    /// under a command, `treeAtAsk`. Handed to `GitFacts` as it is, never built here. Null before the first door, not
    /// bound: nothing reads it outside a door, and a binding would build the record on every status drain.
    property var tree: null
    /// Moves each time what the rows stand on has been read again and moved (`RepoPage.menuReadRevision`): a menu
    /// standing follows it (`MenuLines.moved`).
    property int readRevision: 0
    required property GraphModel graphModel
    /// What the rows on the name the menu is aimed at and the cards at the foot stand on, read through `menuFacts`;
    /// where the name points now (`aimedAt`) and what it was renamed to (`standAgain`) off the sections themselves.
    required property NavSectionModel worktreesModel
    required property NavSectionModel branchesModel
    required property NavSectionModel tagsModel
    required property NavSectionModel remotesModel
    required property NavSectionModel stashesModel
    /// What the GITHUB card at the foot stands on.
    required property GitHubLinks githubLinks
    /// The menu these answers are handed to, and the one this opens.
    required property CommitRowMenu menu
    /// What the rows on the menu's name and every card stand on, read in one place for this entrance and the
    /// sidebar's (`RefRowMenu.menuFacts`).
    readonly property RefMenuFacts menuFacts: RefMenuFacts {
        id: menuFacts
        repoTab: menuState.repoTab
        graphModel: menuState.graphModel
        worktreesModel: menuState.worktreesModel
        branchesModel: menuState.branchesModel
        remotesModel: menuState.remotesModel
        tagsModel: menuState.tagsModel
        stashesModel: menuState.stashesModel
    }

    property string menuOid: ""
    // The stash, by its commit ("" on an ordinary commit); a stash gets its own menu (デザイン規約 §グラフ行の右クリック).
    property string menuStashRef: ""
    // Whether a remote already has the menu's commit — the rewrite rows say so with a tag and do not ask
    // (デザイン規約 §回数押し「ローカルの履歴書き換えはクリック」). Read off the row (`GraphModel.publishedAt`), so it is
    // in hand as the menu opens (デザイン規約 §行が読む答えはどこから来るか).
    property bool menuPublished: false
    /// Whether a rebase onto the menu's commit would rewrite a commit a remote has (`<ref>..HEAD`), off the same rows
    /// (`GraphModel.rebaseRewritesPublished`) — the `rebase` row's warning, as `RefRowMenu.rebasePublished`.
    property bool menuRebasePublished: false
    /// The rows the menu and its cards have on the reading they stand on (`standRow`), and why each is greyed, as
    /// core's type answered the stand (`MenuLines`): a commit row's — its commit's, its name's and the cards' —, or a
    /// stash's —, drawn into the first level the menu raises (`CommitRowMenu.standFresh`), and when it stands again
    /// (`standAgain`).
    readonly property MenuLines lines: MenuLines {
        id: lines
        moved: menuState.readRevision
        treeHeld: menuState.treeAtAsk !== null
        tab: menuState.repoTab
        outRevision: menuState.repoTab.writesOutRevision || 0
        onStandAgain: again => menuState.standAgain(again)
    }
    /// Whether the move to the row's name asks first.
    property bool menuSwitchAsks: false
    /// …or leads to another worktree instead: the name the one holding that name goes by, empty when none does
    /// (`RefRowMenu.heldLeaf`).
    property string menuHeldLeaf: ""
    /// That worktree is the repository's own (`RefRowMenu.heldHome`).
    property bool menuHeldHome: false
    /// What the `pull` row runs on that name, and the remote branch its `own` reason names — the same answer
    /// `RefRowMenu`'s `pull` row reads.
    property string menuPullRuns: ""
    property string menuPullUpstream: ""
    /// Whether what the `--hard` row takes besides the commits holds a file the discard record cannot copy, off the
    /// reading the rows stand on — read with them, not bound to the model, so its tone comes and goes as the menu
    /// stands again (デザイン規約 §メニュー). Whether it takes any is core's, on the row's line (`menu::Warn`).
    property bool menuHardResetNotCopied: false
    /// The operation stopped in that reading, which the rows greyed for it name (`AppMenu.opName`).
    property string menuOpName: ""
    /// The rules hide the stash the menu stands on from the graph (`RefMenuFacts.stand`).
    property bool menuStashHides: false
    /// That stash's message, which the row hiding it names (`HideMenuItem`).
    property string menuStashName: ""

    /// The menu on another worktree's uncommitted row (デザイン規約 §別の worktree を読む), at `path` as the row names
    /// it — read off the tree as `openRowMenu` reads it, its rows waiting for the writes out that meet them as every
    /// menu's do (`MenuLines`).
    function openCarriedMenu(path, name) {
        const menu = menuState.menu
        menu.standFresh("carried")
        menuState.tree = menuState.treeAtAsk !== null ? menuState.treeAtAsk : menuState.worktree.reading
        menu.carriedPath = path
        menu.carriedName = name
        const carried = menuState.graphModel.carriedAt(menuState.carriedRow())
        menu.carriedHome = carried !== undefined && carried.home
        menuState.standCarried()
        menu.offerCarried()
    }
    /// The row the menu's worktree is drawn on now, or -1 where it is gone (`GraphModel.rowOfKey`).
    function carriedRow() {
        return menuState.graphModel.rowOfKey(GitFacts.worktreeKey(menuState.menu.carriedPath))
    }
    /// What that worktree's menu offers, as core's type answers it (`GitFacts.carriedMenu`): its door, and its work
    /// brought here, greyed while a conflict stands on either side (`menu::Row::ApplyChanges`) — that worktree's count
    /// the row's own.
    function standCarried() {
        const carried = menuState.graphModel.carriedAt(menuState.carriedRow())
        const there = carried === undefined || carried.tally === undefined ? 0 : carried.tally.conflicted
        lines.answer = GitFacts.carriedMenu(menuState.repoTab.state === "open", menuState.tree, there, lines.under())
    }

    function openRowMenu(oidHex) {
        menuState.menu.standFresh(menuState.graphModel.stashRefOf(oidHex) !== "" ? "stash" : "commit")
        menuState.tree = menuState.treeAtAsk !== null ? menuState.treeAtAsk : menuState.worktree.reading
        const facts = menuState.standRow(oidHex, oidHex)
        if (facts === null) {
            menuState.menu.offerStash()
            return
        }
        menuState.menu.standGithub(
            menuState.githubLinks.ofRef(oidHex, menuState.menu.targetKind, menuState.menu.targetName, facts.card))
        menuState.menu.offerCommit(facts)
    }

    /// The menu stands again with the menu up (`MenuLines.standAgain`, whose `again` says why): what the rows stand on
    /// is read again off the tree as it now is, the menu keeping its shape (`AppMenu.holdShape`) — the stash on its own
    /// commit, the warnings and the presses off where HEAD now is, the BRANCH card off where its branch
    /// now points, the rows an operation stopped meanwhile takes away greyed. A row gone off the graph (a stash popped,
    /// a commit dropped), or the name the menu was aimed at taken away, leaves the menu nothing to act on. The pair's
    /// menu reads nothing of the tree: its links name the two commits, and it starts no git.
    function standAgain(again) {
        const menu = menuState.menu
        // Another worktree's row: gone where that worktree went clean, its apply read again otherwise.
        // No test reaches this branch: `tst_commitrowmenu` covers the menu's side (the wait, the shape,
        // `withdraw`), and choosing between withdrawing and reading again needs a graph model with the row.
        if (menu.carriedShowing) {
            if (menuState.carriedRow() < 0) {
                menu.withdraw()
                return
            }
            menuState.tree = menuState.treeAtAsk !== null ? menuState.treeAtAsk : menuState.worktree.reading
            menuState.standCarried()
            return
        }
        const wasStash = menuState.menuStashRef !== ""
        // The branch the menu was aimed at renamed outside with the menu up answers to its new name, as on the left
        // menu (`RefRowMenu.standAgain`): the chip on the row says it now.
        if (menu.targetKind === "branch" && menuState.branchesModel.oidOfName(menu.targetName) === "") {
            const to = menuState.branchesModel.renamedTo(menu.targetName)
            if (to !== "") {
                menu.branchCard.renamed(menu.targetName, to)
                menu.targetName = to
            }
        }
        const aimAt = menuState.aimedAt()
        if (menuState.graphModel.rowOf(menuState.menuOid) < 0 || aimAt === ""
                || (menuState.graphModel.stashRefOf(menuState.menuOid) !== "") !== wasStash) {
            menu.withdraw()
            return
        }
        // On the tree as the write out that may move it was asked, as at the opening (`RefRowMenu.standAgain`).
        menuState.tree = menuState.treeAtAsk !== null ? menuState.treeAtAsk : menuState.worktree.reading
        const facts = menuState.standRow(menuState.menuOid, aimAt)
        if (facts !== null)
            menu.standCards(facts, aimAt, again)
    }
    /// Where the name the menu was aimed at points now, empty where it is gone: a local branch may have moved off the
    /// row (a commit takes the current branch with it) and its card goes with it. So does a remote branch that moved —
    /// a fetch outside, or the one the menu waited for (デザイン規約 §hover「外乱で閉じない」): its `push --delete`
    /// stays leased to where it stood as the menu went up and greys, since on the new tip it would take commits the
    /// menu never showed (`RefBranchMenu.standOn`). The rest stand on the row's commit — a tag's chip may be one
    /// remote's reading, and the WORKTREE card's rows act on the commit.
    function aimedAt() {
        const kind = menuState.menu.targetKind
        const name = menuState.menu.targetName
        if (kind === "branch")
            return menuState.branchesModel.oidOfName(name)
        if (kind === "remote")
            return menuState.remotesModel.oidOfName(name)
        const there = kind === "tag" ? menuState.tagsModel.oidOfName(name) !== ""
                    : kind !== "worktree" || menuState.worktreesModel.worktreeFacts(name) !== undefined
        return there ? menuState.menuOid : ""
    }

    /// Reads everything the rows stand on off `tree`, for the row `oidHex` with its name at `aimAt`, and stands them
    /// on it: what the cards stand on, or null for a stash's row, which has no cards.
    function standRow(oidHex, aimAt) {
        menuState.menuOid = oidHex
        menuState.menuStashRef = menuState.graphModel.stashRefOf(oidHex)
        // No running write is asked about: the rows it may change wait for it (`MenuLines.under`), so the menu has one
        // shape whenever it is opened. A stash's row is the stash's, as its left row is.
        if (menuState.menuStashRef !== "") {
            const stash = menuFacts.stand("graph", "stash", menuState.menuStashRef, oidHex, menuState.tree, "",
                                          oidHex, undefined, lines.under())
            lines.answer = stash.menu
            menuState.menuStashHides = stash.hides
            menuState.menuStashName = menuState.stashesModel.nameOfFull(menuState.menuStashRef)
            return null
        }
        menuState.menuPublished = menuState.graphModel.publishedAt(oidHex)
        menuState.menuRebasePublished = menuState.graphModel.rebaseRewritesPublished(oidHex, menuState.tree.headOid)
        menuState.menuHardResetNotCopied = menuState.tree.hardResetNotCopied
        menuState.menuOpName = menuState.tree.opName
        // The commit's rows, and the name the menu is aimed at: its `switch` and `pull` rows and every card at the
        // foot, the BRANCH card where its branch points (`aimAt`). A chip drawing one remote's reading of a tag names
        // that remote on its own, so the TAG card's `push` and deletes act on it (user decision — ask before changing;
        // `NavSectionModel.tagAimAt`); the copy here and a reading several remotes share on this commit name none, and
        // the card's default stands.
        const kind = menuState.menu.targetKind
        const name = menuState.menu.targetName
        const seen = menuState.graphModel.provisionalAt(menuState.graphModel.rowOf(oidHex)) ? "provisional" : "graph"
        const facts = menuFacts.stand(seen, kind, name, oidHex, menuState.tree,
                                      kind === "tag" ? menuState.tagsModel.tagAimAt(name, oidHex) : "", aimAt,
                                      undefined, lines.under())
        const menu = facts.menu
        lines.answer = menu
        menuState.menuSwitchAsks = menu.switchAsks
        menuState.menuHeldLeaf = facts.lead.called
        menuState.menuHeldHome = facts.lead.home
        menuState.menuPullUpstream = kind === "branch" ? facts.card.remoteCounterpart : ""
        menuState.menuPullRuns = menu.pullRuns
        return facts
    }
}
