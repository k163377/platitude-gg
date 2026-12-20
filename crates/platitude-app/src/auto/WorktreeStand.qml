pragma Singleton
import QtQuick
import platitude

/// The tab stood in another worktree from the WORKTREES list, and where a page stands: one press and one reading for
/// every window verb that moves the tab (`WindowTabActs`, `WindowWaitActs`).
QtObject {
    /// Whether `page` is reading the worktree at `path`, asked of the session's own answer (`RepoTab.repoPath`).
    /// Folded as the product folds a path (`GitFacts.samePath`): `git worktree list` and `rev-parse --show-toplevel`
    /// can spell one folder in different letter case and separators on Windows.
    function standsIn(page, path) {
        return GitFacts.samePath(path, page.pageTab.repoPath)
    }
    /// Whether the tab has answered for the worktree at `path`, where it now stands (`RepoTab.standing`).
    function arrived(page, path) {
        return page !== null && page.pageTab.state === "open" && !page.pageTab.standing
               && page.pageWorktree.loaded && standsIn(page, path)
    }
    /// Whether the graph's current row is the one the right pane of `page` reads (`RepoPage.readKey`); false too where
    /// the graph draws no row for it.
    function lightsTheRead(page) {
        const row = page.pageGraph.rowOfKey(page.readKey)
        return row >= 0 && page.pageGraphPane.view.currentIndex === row
    }
    /// The first worktree listed that `page` does not stand in, by its path; empty before the list holds one.
    function elsewhere(page) {
        const trees = page.pageSidebar.worktreesModel
        for (let row = 0; row < trees.shown(); row++) {
            if (!standsIn(page, trees.fullAt(row)))
                return trees.fullAt(row)
        }
        return ""
    }
    /// The row naming the worktree at `path`, through the pane's own door — the one its double-click calls
    /// (`SidebarRowGestures.activateRow`). Answers whether the row was there.
    function standIn(page, path) {
        const trees = page.pageSidebar.worktreesModel
        for (let row = 0; row < trees.shown(); row++) {
            const full = trees.fullAt(row)
            if (GitFacts.samePath(full, path)) {
                page.pageSidebar.activateRow("worktree", trees.nameAt(row), full, trees.headOfWorktree(full))
                return true
            }
        }
        return false
    }
}
