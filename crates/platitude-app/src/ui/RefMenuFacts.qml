import QtQuick
import platitude
import platitude.ui

// ---- what a ref's menu stands on ------------------------------------
// Read off the sections in one place for both entrances — the sidebar's (`RefRowMenu.standOn`) and the graph row's
// (`CommitMenuState.standRow`) — so the two menus on one ref offer the same rows for the same reasons. The rules
// are core's (`GitFacts.menuOn`); this part only asks the sections what those rules read, and hands their records
// on whole.
//
// A `QtObject`: it holds no child, and the entrances hold it as a property value (rules-refs/app-ui.md「Item の中に
// 置く `QtObject` 製の部品は読み取り専用プロパティの値にする」).
QtObject {
    id: refMenuFacts

    required property RepoTab repoTab
    required property GraphModel graphModel
    /// Where the row leads (`leadOf`), the WORKTREE card's worktree and where a new one would go.
    required property NavSectionModel worktreesModel
    /// What a branch's or a tag's card stands on (`cardOf`), a branch's push, whether the row's local branch is there,
    /// and whose a local branch's upstream is (`overThere`).
    required property NavSectionModel branchesModel
    /// The local branch the row lands on (`landsOn` — the one entrance for it), and whose a remote row's reading is
    /// (`overThere`).
    required property NavSectionModel remotesModel
    /// Where the tag here points (`tagAt`).
    required property NavSectionModel tagsModel

    /// The entries, where a stash's rule is kept (`hides`).
    required property NavSectionModel stashesModel

    /// The left-menu section listing things of `kind`, where the graph's rules on them are kept and pressed.
    function sectionOf(kind) {
        return kind === "branch" ? refMenuFacts.branchesModel
             : kind === "remote" ? refMenuFacts.remotesModel
             : kind === "worktree" ? refMenuFacts.worktreesModel
             : kind === "stash" ? refMenuFacts.stashesModel : refMenuFacts.tagsModel
    }
    /// Whether the rules hide the thing `name` of `kind` from the graph, as its left row's eye says it
    /// (`NavSectionModel.graphEyeOf`), and the press on a menu's row that turns it the other way (`HideMenuItem`).
    function hides(kind, name) {
        return name !== "" && refMenuFacts.sectionOf(kind).graphEyeOf(name, false) === "hidden"
    }
    function toggleGraph(kind, name) {
        refMenuFacts.sectionOf(kind).toggleGraph(name, false)
    }

    /// Reads the row `full` of `kind` on the commit `oidHex` off `tree` — the reading the menu stands on, handed to
    /// `GitFacts` as it is — as the menu opens and each time it stands again, never by a binding. `seen` is which row
    /// was right-clicked, by core's word (`menu::Seen::from_word`): `listed` for a row of the left pane, `graph` for a
    /// graph row, `provisional` for one the discard log's picked entry draws. `aim` is a remote the
    /// reader named on its own, which the TAG card acts on (empty for its default). `branchAt` is where the BRANCH
    /// card's branch points: the graph row's menu stands on the row's commit, which the branch may have moved off
    /// (`CommitMenuState.aimedAt`). `worktreePath` is the WORKTREES row the menu was opened on, whose worktree the
    /// WORKTREE card stands on; left out, the one the worktrees section names for the row (`RowLead.card`).
    ///
    /// One answer the menu and its cards read by name:
    /// - `lead`: the row and where it leads (`NavSectionModel.leadOf` — `path`, `called`, `home`), and
    ///   the WORKTREE card's worktree (`card`), whether the tab stands in it and where the row's own branch would go
    ///   out (`place`);
    /// - `pulled`: the branch an `aside` pull moves, led the same way — a branch row's own, a remote row's reader;
    /// - `menu`: core's answer for every row and card (`GitFacts.menuOn`): the rows there are and why each is greyed
    ///   (`lines`, read through `MenuLines`), and what some presses send;
    /// - `card`: the record the row's card stands on, the kind picking it in core (`NavSectionModel.cardOf`) — a
    ///   branch's upstream on a branch's or a remote branch's row, a tag's menu on a tag's, `undefined` on any other;
    /// - `oid`, `push`, `merged`: the row's commit, and the BRANCH card's push row (`NavSectionModel.branchPushFacts`,
    ///   which core's answer reads too) and plain delete off the commits read for the graph
    ///   (`GraphModel.branchDeleteMerged`);
    /// - `tagAt`: the commit the tag here points at now (`RefTagMenu`);
    /// - `hides`, `treeHides`: whether the rules hide the row's own thing, and the WORKTREE card's worktree, from the
    ///   graph (`HideMenuItem`).
    /// `under` is what the writes the menu stands under may change (`MenuLines.under`).
    function stand(seen, kind, full, oidHex, tree, aim, branchAt, worktreePath, under) {
        const lead = refMenuFacts.leadOf(kind, full, worktreePath === undefined ? "" : worktreePath)
        const card = refMenuFacts.branchesModel.cardOf(kind, full, refMenuFacts.repoTab.defaultRemote, aim)
        const open = refMenuFacts.repoTab.state === "open"
        const push = kind === "branch"
                     ? refMenuFacts.branchesModel.branchPushFacts(full, refMenuFacts.repoTab.defaultRemote, open, tree)
                     : undefined
        // How the branch HEAD is on has the row's commit, off the commits read for the graph: a graph row's rewrites
        // grey off it, and any row's merge and rebase of a commit the branch has already (`menu::History`).
        const history = open ? refMenuFacts.graphModel.historyOf(oidHex, tree.headOid) : ""
        // What the commit is, what it sits on and what git can record (`menu::Why::MergeCommit` / `IntoMerge` /
        // `UnfetchedBase` / `FirstCommit` / `NoIdentity`): a missing name or email greys only once the read has said
        // so — not read yet, or the read failed, nothing is known —, each person apart (`RepoTab.authorMissing` /
        // `committerMissing`, `identity::Needs`); and whether a merge into HEAD's branch makes a merge commit where it
        // could fast-forward (`RepoTab.mergeMakesCommit`, as the identity's read last found `merge.ff`). Whether the
        // commit only moves HEAD's branch forward is a walk over the drawn rows (`GraphModel.fastForwards`) that a row
        // reads only where git lacks a person its press needs (`menu::Reading::no_identity_unless_forward`): with both
        // there it is not walked (`menu::tests::identity`).
        const tab = refMenuFacts.repoTab
        const forward = open && (tab.authorMissing || tab.committerMissing)
                        ? refMenuFacts.graphModel.fastForwards(oidHex, tree.headOid) : ""
        // A remote row's reader: the local branch whose upstream its reading is — the one its line names
        // (`trackedBy`), with the counts the line carries for it —, which its `pull` row moves, held or not as that
        // branch's own row is (`menu::Reader`).
        const readerName = kind === "remote" ? refMenuFacts.remotesModel.trackedBy(full) : ""
        const reader = readerName === "" ? undefined : refMenuFacts.leadOf("branch", readerName, "")
        const readerCounts = reader === undefined ? undefined : refMenuFacts.remotesModel.countsOf(full)
        const menu = GitFacts.menuOn(seen, oidHex, history, open, tree, lead, card, refMenuFacts.landsListed(lead),
                                     reader, readerCounts, push, under === undefined ? [] : under,
                                     refMenuFacts.graphModel.parentCount(oidHex),
                                     refMenuFacts.graphModel.firstParentParents(oidHex),
                                     refMenuFacts.graphModel.shallowAt(oidHex), forward,
                                     tab.authorMissing, tab.committerMissing, tab.mergeMakesCommit(tree.branch),
                                     refMenuFacts.cardChanged(lead))
        return {
            "lead": lead,
            "pulled": reader === undefined ? lead : reader,
            "menu": menu,
            "card": card,
            "oid": oidHex,
            "push": push,
            "merged": !open || kind !== "branch" ? ""
                      : refMenuFacts.graphModel.branchDeleteMerged(branchAt, card.upstreamOid, tree.headOid),
            "tagAt": kind === "tag" ? refMenuFacts.tagsModel.oidOfName(full) : "",
            "hides": refMenuFacts.hides(kind, full),
            "treeHides": lead.card !== undefined && refMenuFacts.hides("worktree", lead.card.full),
            "fetchers": refMenuFacts.overThere(kind).fetchedBy(kind, full),
            "source": refMenuFacts.overThere(kind).fetchedFrom(kind, full)
        }
    }

    /// The WORKTREE card's worktree holds uncommitted work, as its last reading found it, its row drawn on the graph or
    /// hidden by the rules (`GraphModel.carriesWork`, `menu::Why::WorktreeChanged`): git keeps a worktree that holds
    /// any. One read clean, or not read yet, greys nothing, and git answers at the press.
    function cardChanged(lead) {
        return lead.card !== undefined && refMenuFacts.graphModel.carriesWork(lead.card.full)
    }
    /// The row `full` of `kind` and where it leads (`NavSectionModel.leadOf`), off the local branch it lands on
    /// (`landsOn` — the one entrance for it), whose the reading it reaches over there is (`owning`, asked of
    /// `overThere`) and the commit a remote row shows there (`oidOfName` — what a press makes the branch at); `opened`
    /// the WORKTREES row a menu was opened on, empty for none. What a menu stands on and a press on a ref weighs
    /// (`RepoPage.switchToRef`) alike.
    function leadOf(kind, full, opened) {
        const remotes = refMenuFacts.remotesModel
        return refMenuFacts.worktreesModel.leadOf(kind, full, remotes.landsOn(kind, full),
                                                  refMenuFacts.overThere(kind).owning(kind, full),
                                                  kind === "remote" ? remotes.oidOfName(full) : "", opened)
    }
    /// The section that reads the reading a row of `kind` reaches over there (`NavSectionModel.owning` / `fetchedBy`):
    /// a local branch's upstream the branches', a remote row's own the remotes'.
    function overThere(kind) {
        return kind === "branch" ? refMenuFacts.branchesModel : refMenuFacts.remotesModel
    }
    /// Whether the local branch that lead lands on is there — a remote row whose local one is takes its way through
    /// that row (`GitFacts.menuOn` / `switchMove`).
    function landsListed(lead) {
        return lead.local !== "" && refMenuFacts.branchesModel.oidOfName(lead.local) !== ""
    }
}
