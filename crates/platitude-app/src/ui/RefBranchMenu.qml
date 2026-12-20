import QtQuick
import platitude
import platitude.ui

// The BRANCH card: the branch's upstream set and taken off, and whether the graph draws it (デザイン規約 §メニュー の入れ子). The
// rows a branch is used through often — sent to its remote (`BranchPushRow`) and the delete table, local / remote /
// both (`BranchDeleteRow` / `BranchRemoteDeleteRow` / `BranchBothDeleteRow`) — stand on the level above, reading this
// card's answers (`state`) (規約 §メニュー「第 1 階層か入れ子かは、使う頻度で決める」). Every entrance carries this card nested, so those answers
// are in hand as the menu opens, whether or not the card is ever opened.
//
// The delete table is a fixed table (user decision — ask before changing): a row that cannot be done right now stays,
// greyed. The current branch, and a branch another worktree holds, keep their local and both rows greyed
// (`deleteAsked`) — taken away, a right-click on the current branch in the stacked chips' list would do nothing at all
// (an empty menu does not open, and that list has nothing to fall back on). A branch with no remote reading (its
// upstream, the one the cloud badge resolves) has neither remote row in its class (user decision).
//
// **One card, two entrances** (`RefRowMenu` / `CommitMenuState`), so both offer the same thing, letter for letter (user
// decision — ask before changing) — one part both menus carry, standing on its own answers, leaves no room to wire one
// entrance and forget the other; the first-level push and delete rows are carried the same way. Only a local
// branch's class has its upstream rows (`MenuLines` writes which stand): the sidebar row itself, or on a graph row the
// name its chip draws. A remote branch's has the graph's row alone; its delete is a row of the first-level table. **It
// reads no model and runs no write**: the entrance reads the facts (`RefMenuFacts`), `standOn` stands the card on them
// as the menu opens and as it stands again, and the card and the rows on it signal what was pressed (rules/app-ui.md
// の「配線」). Standing on plain values is what lets `tests/qml/tst_branchcard.qml` drive the real card, the only place the
// sentences are checked (see `holderLeaf`).
AppMenu {
    id: branchCard

    /// git's answers to the plain delete the menu stayed up for (`BranchDeleteRow`), handed down by the carrying menu.
    /// Live, not frozen: they land while the menu stands (`forceDeleteBranch`).
    property string refusedDelete: ""
    property string landedDelete: ""
    /// The branch the early check was asked about and what git answered for it (`yes` / `no` / `unknown`, empty for
    /// nobody asked) — `RepoTab.branchDeleteAsked` / `branchDeleteMerged` at the entrance.
    property string checkedBranch: ""
    property string checkedMerged: ""

    /// The branch this card is about, set by `standOn`. `kind` is `branch` or `remote` — the delete table on the
    /// level above stands on either —, empty on a row that names no branch.
    readonly property alias kind: state.kind
    readonly property alias refId: state.refId
    readonly property alias refName: state.refName
    /// Whether the plain delete's answer was in hand off the graph's rows as the menu opened, and what it was. For the
    /// automation (`delete-branch-early`, which leaves `from=` out of its claim: which road answers is the refs'
    /// timing — git's road is `delete-branch-early-far`, `--preset deep-parked`); the delete rows read `refused`.
    readonly property alias deleteAnswered: state.deleteAnswered
    readonly property alias deleteMerged: state.deleteMerged
    /// Whether the delete row has an answer coming at all (off the rows, or asked of git). False when the delete is
    /// out (current branch, held by another worktree); set by `standOn`, so no answer comes for a stand that asked
    /// none. Only the automation reads it, as "did the input land".
    readonly property alias deleteAsked: state.deleteAsked
    /// The folder the other worktree stands in, as the blocked row names it. The automation reads this as the
    /// witness that the worktree was looked up.
    readonly property alias holderLeaf: state.holderLeaf

    /// The branch git has just refused to delete while the menu stands, so the delete row turns into the held `-D`
    /// where the hand already is (`BranchDeleteRow.onHeld`). Written off `refusedDelete`, cleared as the card stands
    /// on another branch, on another commit, afresh, or again once a command it waited for ends (`standOn`).
    /// The menu answers for itself — refused, the rows turn (`refused`); landed, the delete row closes every level
    /// (`BranchDeleteRow.landing`) — so neither entrance has to know which one raised it
    /// (rules-refs/app-ui.md「メニューを閉じるのは自分」). Each answer has its own line: the landing is
    /// `delete-branch base`'s `was=true menu=false`, the refusal `delete-branch-go`'s `forced=true` — a row a refusal
    /// meets already wears `-D` from the check at open, so picture and press count cannot tell a refusal that never
    /// arrived.
    property string forceDeleteBranch: ""
    /// Whether the branch's plain delete is one git refuses: refused while the menu stood, or the check at open came
    /// back unmerged (off the rows, else git's echo). Only `"no"` counts: `"unknown"` is a read that fell over, offered
    /// plain. The delete table's local row and its pair read it (`BranchDeleteRow` / `BranchBothDeleteRow`).
    readonly property bool refused:
        state.kind === "branch"
        && (branchCard.forceDeleteBranch === state.refId
            || (state.deleteAnswered ? !state.deleteMerged
                : (state.askedAs !== "" && branchCard.checkedBranch === state.askedAs
                   && branchCard.checkedMerged === "no")))

    /// The plain delete, for the page; git's answer comes back by name (`refusedDelete` / `landedDelete`). The row
    /// leaves the list ahead of that answer out of the same slot as the write, so the card writes no page state
    /// (`ops_delete`, デザイン規約 §消す操作は先に画面から消す).
    signal deleteRequested(string kind, string id, string name, string oidHex)
    /// Set upstream: the page opens the question in the window's one question bar (`UpstreamFlow`), starting from
    /// `counterpart`, the remote branch this one already reads. `unsettable`: it has an upstream to take off, which an
    /// emptied name asks to do.
    signal upstreamRequested(string branch, string counterpart, bool unsettable)
    /// The upstream taken off (`RepoTab.unsetUpstream`), for the carrying menu, which holds the tab.
    signal unsetUpstreamRequested(string branch)
    /// The branch taken off the graph, or put back on it (`RefMenuFacts.toggleGraph`).
    signal graphRequested(string kind, string name)
    /// The branch sent where its marks and upstream say (`RepoTab.pushNamed`): `force` `""` or `"lease"`, `expect` the
    /// commit the card showed the far side on — the lease's pin, as the slot names it. Where it goes the tab decides
    /// off the branches the sidebar drew (`hub::branch_push_spec`).
    signal pushRequested(string branch, string force, string expect)
    /// Its first push: the page asks where it goes, in the window's one question bar (`PublishFlow.startPublishAsk`),
    /// opening on `upstream`, where the branch already points.
    signal publishRequested(string branch, string upstream)
    /// Requests to the carrying menu, which holds the tab (rules/app-ui.md の「配線」): the early `merged` check, the
    /// held `-D` after a refusal, the remote delete alone, and the pair. A remote branch goes by its row's name, whole
    /// (`RepoTab.deleteRemoteBranch`).
    signal checkDeleteRequested(string branch)
    signal forceDeleteRequested(string branch, string oidHex)
    signal deleteRemoteRequested(string remoteRef, string expect)
    signal deleteEverywhereRequested(string branch, string remoteRef, bool forced, string expect, string oidHex)

    /// The automation's handles into these rows, passed on by the carrying menu.
    readonly property alias upstreamItem: refUpstreamItem
    readonly property alias unsetUpstreamItem: refUnsetUpstreamItem
    readonly property alias graphItem: refGraphItem
    /// The push row's standing word (`state.push`), empty where the row has no seat — for the automation's report.
    readonly property string pushState: state.push !== undefined ? state.push.state : ""

    /// Everything this card and the rows it lends the level above read (`BranchPushRow` / `BranchDeleteRow` /
    /// `BranchRemoteDeleteRow` / `BranchBothDeleteRow`), set by `standOn` alone: as the menu opens, and as it stands
    /// again.
    readonly property QtObject state: QtObject {
        id: state
        property string kind: ""
        property string refId: ""
        property string refName: ""
        property string refOid: ""
        /// The rules hide it from the graph (`RefMenuFacts.stand`).
        property bool hides: false
        property string remoteCounterpart: ""
        /// The remotes that fetch into the reading the row reaches over there, by name, and the ref over there its one
        /// remote fetches it from — what the deletes over there's reasons name (`NavSectionModel.fetchedBy` /
        /// `fetchedFrom`, `Words.menuWhy`).
        property var fetchers: []
        property string source: ""
        /// The upstream the branch is configured with, listed or gone — what taking it off names —, and where that
        /// name stands (`remote` / `local` / `current`), which is the colour it wears (デザイン規約 §ref の種別).
        property string upstream: ""
        property string upstreamWhere: ""
        /// The commit that reading showed as the menu opened: the lease of every delete that reaches it
        /// (`NavSectionModel.cardOf`'s `remoteCounterpartOid`, kept through the menu standing again, so a
        /// fetch behind the open menu leaves the press on the tip the reader saw — or greys it, `remoteMoved`).
        /// Headless: `delete-both-go side` / `delete-upstream-go next`, `--preset stack` — a lease that misses fails
        /// the write.
        property string remoteCounterpartOid: ""
        /// The reading as the tree has it now, which `Set upstream…` starts from: the delete rows keep the one the menu
        /// went up with (`remoteCounterpart`), the upstream rows read the tree as it is.
        property string readingNow: ""
        /// The menu stood again on a reading where the remote branch the delete rows are leased to — the local
        /// branch's reading, or a remote branch's own row — has moved from that commit or been pointed elsewhere:
        /// they no longer say what a press would take, and grey asking for the menu to be opened again (`standOn`'s
        /// `again`).
        property bool remoteMoved: false
        /// The rows the card and the rows it lends have, and why each is greyed, as core answered the stand
        /// (`MenuLines`).
        readonly property MenuLines lines: MenuLines {
            id: lines
        }
        /// The name the worktree holding this branch goes by, read at the entrance (`RefRowMenu.heldLeaf`).
        property string holderLeaf: ""
        /// That worktree is the repository's own: its name wears the house (デザイン規約 §ref の種別).
        property bool holderHome: false
        /// The plain delete's merged check off the rows: whether answered, and whether the tip is reachable from the
        /// branch's reference point. Merged until answered, so a card still waiting on git wears the plain row.
        property bool deleteAnswered: false
        property bool deleteMerged: true
        property bool deleteAsked: false
        /// The name git's early check was asked under (`checkDeleteRequested`), which its answer comes back by
        /// (`checkedBranch`): a rename with the menu up leaves it, the commits being the same (`renamed`).
        property string askedAs: ""
        /// What the push row stands on, whole (`NavSectionModel.branchPushFacts` — the toolbar's record,
        /// `encode::PushRecord`: its standing, where it goes, the commit an overwrite is leased to, the upstream the
        /// first push's question opens on, and what a press does there); `undefined` where core's answer has no `push`
        /// row (`standOn`).
        property var push: undefined
        /// The menu stood again on a reading where the push's far side has moved from the commit the row is leased to
        /// or names another place: the row keeps what it showed and greys asking for the menu to be opened again
        /// (`standOn`'s `again`).
        property bool pushMoved: false
    }

    /// Stands the card on that branch. `facts` is what the carrying menu read for it (`RefMenuFacts.stand`): `lead`
    /// the other worktree holding this row's local branch (`path`), the name it goes by (`called`) and whether it is
    /// the repository's own (`home`); `card` what the branch reads of its upstream (`NavSectionModel.cardOf` —
    /// `remoteCounterpart` the reading a local branch speaks for and `remoteCounterpartOid` its commit, `upstream` the
    /// one it is configured with, a gone one too); `menu` core's answer for the rows (`GitFacts.menuOn` — the rows
    /// there are and why each greys, `lines`, and `upstreamWhere`, where that upstream stands); `merged` what the
    /// commits read for the graph say about the plain delete (`yes` / `no`, empty for a tip or a reference older than
    /// the window, whose answer only git has), and `push` what the push row stands on
    /// (`NavSectionModel.branchPushFacts`, the record `state.push` holds). Every `facts` a branch card stands on
    /// carries all of them, a QML test's hand-built ones too: they are written below as they come, and the unset row
    /// stands on `upstream` / `upstreamWhere`.
    ///
    /// `again`: why the menu stands again with the card up (`MenuLines.standAgain`) — `follow`, on what moved while it
    /// stood, or `wait`, on what the command it waited for left —; empty as the menu is raised. Every value is worked
    /// out first and written once: a row read part-way, its push or delete answer emptied for a moment, would grey and
    /// blank the presses under way (`AppMenuItem.onBlockedChanged`). Following on the same branch at the same commit,
    /// a refusal git gave while the menu stood holds, and so does git's answer to the plain delete — asked again on
    /// every move, it would blank between the ask and the answer; after a wait both are asked again, since the command
    /// may have merged the branch.
    /// What reaches over there stays on what the menu went up with either way (デザイン規約 §メニュー「表示も押下も開いた
    /// 時」): the remote branch the delete rows are leased to (the reading, or a remote branch's own row) and the push's
    /// far side. That moved or was pointed elsewhere since — a fetch outside, or the one the menu waited for — the rows
    /// keep what they showed and grey asking for the menu to be opened again (`remoteMoved`, `pushMoved`): a press
    /// would take or overwrite commits they never showed. The branch here moving is not that: the card stands on it
    /// where it is.
    function standOn(kind, name, full, oidHex, facts, again) {
        const sameRef = (again === "follow" || again === "wait") && kind === state.kind && full === state.refId
        const answersHold = again === "follow" && sameRef && oidHex === state.refOid
        if (!answersHold || kind !== "branch")
            branchCard.forceDeleteBranch = ""
        // The rows first, once: what the rest is worked out from. A row that is no branch's has none of this card's.
        lines.answer = facts.menu
        if (!GitFacts.namesBranch(kind)) {
            state.kind = kind
            state.refName = name
            state.refId = full
            state.refOid = oidHex
            state.remoteCounterpart = ""
            state.upstream = ""
            state.upstreamWhere = ""
            state.remoteCounterpartOid = ""
            state.readingNow = ""
            state.remoteMoved = false
            state.holderLeaf = ""
            state.holderHome = false
            state.deleteAnswered = false
            state.deleteMerged = true
            state.deleteAsked = false
            state.push = undefined
            state.pushMoved = false
            return
        }
        const menu = facts.menu
        const card = facts.card
        // A remote branch's own delete is leased to the commit its row stood on (`BranchDeleteRow`); a local branch's
        // remote rows to its reading as it was, name and commit (`BranchRemoteDeleteRow` / `BranchBothDeleteRow`).
        const ownLease = sameRef && kind === "remote"
        const readingHeld = sameRef && kind === "branch" && state.remoteCounterpart !== ""
        const remoteMoved = ownLease ? state.remoteMoved || oidHex !== state.refOid
                          : readingHeld && (state.remoteMoved || card.remoteCounterpart !== state.remoteCounterpart
                                            || card.remoteCounterpartOid !== state.remoteCounterpartOid)
        // Whether the row has a seat is core's (the type's `push` row): a local branch the worktree is not on — the
        // one it is on has the toolbar's own button (デザイン規約 §メニュー「そこにしか入口が無いものだけ」) —, greyed
        // saying why where no press reaches: no commits yet, nothing to send (`clean`; user decision —
        // `Words.pushClean`), a push that would stay in this repository (§リモートへ送る) or a listing not caught up
        // with the tree (`closed`). Its far side is where it goes and the commit over there an overwrite is leased to
        // (`lease`, counted against in every form). A closed answer names no far side and asks the reader to wait for
        // the read (`menu::Why::Unread`), so it holds nothing: the first answer read after it is the row's own. One
        // that named a far side and reads closed again has lost it.
        const push = kind === "branch" && lines.has("push") ? facts.push : undefined
        const pushHeld = sameRef && kind === "branch" && state.push !== undefined && state.push.state !== "closed"
        const farSide = push !== undefined ? push.target + "\n" + push.lease : ""
        const farSideThen = state.push !== undefined ? state.push.target + "\n" + state.push.lease : ""
        const pushMoved = pushHeld && (state.pushMoved || farSide !== farSideThen
                                       || (push !== undefined && push.state === "closed"))
        // Whether the plain delete would be refused, answered at open so the row wears `-D` from the start: the
        // commits read for the graph answer first (規約 §行が読む答えはどこから来るか), git only where they cannot
        // (→ `checkedMerged`).
        const asks = kind === "branch" && lines.live("delete-branch")
        const told = asks && facts.merged !== ""
        const keeps = asks && !told && answersHold && state.deleteAsked
        state.kind = kind
        state.refName = name
        state.refId = full
        state.refOid = ownLease ? state.refOid : oidHex
        state.hides = facts.hides === true
        state.holderLeaf = facts.lead.called
        state.holderHome = facts.lead.home
        state.fetchers = facts.fetchers === undefined ? [] : facts.fetchers
        state.source = facts.source === undefined ? "" : facts.source
        state.upstream = card.upstream
        state.upstreamWhere = menu.upstreamWhere
        state.remoteMoved = remoteMoved
        state.remoteCounterpart = readingHeld ? state.remoteCounterpart : card.remoteCounterpart
        state.remoteCounterpartOid = readingHeld ? state.remoteCounterpartOid : card.remoteCounterpartOid
        state.readingNow = card.remoteCounterpart
        state.pushMoved = pushMoved
        state.push = pushMoved ? state.push : push
        state.deleteMerged = told ? facts.merged === "yes" : keeps ? state.deleteMerged : true
        state.deleteAnswered = told || (keeps && state.deleteAnswered)
        state.deleteAsked = asks
        state.askedAs = keeps ? state.askedAs : asks && !told ? full : ""
        if (asks && !told && !keeps)
            branchCard.checkDeleteRequested(full)
    }

    /// The branch the card stands on renamed with the menu up (`NavSectionModel.renamedTo`): the card goes on standing
    /// on it under the new name, and the stand that follows treats it as the same branch — what reaches over there
    /// keeps its lease, and git's answers about the plain delete hold as they would on the same commit (`standOn`),
    /// the early check's under the name it was asked by (`askedAs`). Presses under way on the rows that name the branch
    /// count for nothing (`AppMenuItem.premise`).
    function renamed(from, to) {
        if (state.kind !== "branch" || state.refId !== from)
            return
        state.refId = to
        state.refName = to
        if (branchCard.forceDeleteBranch === from)
            branchCard.forceDeleteBranch = to
    }

    /// Whether an answer that names a branch is about the one this card stands on.
    function answersHere(name) {
        return name !== "" && state.kind === "branch" && name === state.refId
    }

    // A landing closes the menu through the delete row itself (`BranchDeleteRow.landing`).
    onRefusedDeleteChanged: {
        if (branchCard.answersHere(branchCard.refusedDelete))
            branchCard.forceDeleteBranch = branchCard.refusedDelete
    }

    /// The sentence a row of the delete table greys with, for core's word on `row` (`MenuLines.why`): the table's
    /// three rows name the same holder and the same reading.
    readonly property var deleteNames: ({ "holder": state.holderLeaf, "counterpart": state.remoteCounterpart,
                                           "fetchers": state.fetchers, "source": state.source })

    titleKind: "branch"
    titleTint: Theme.accent
    words: qsTr("BRANCH")
    word: "branch"

    // Set upstream (デザイン規約 §ブランチが測られる相手を決める). Words and a `…`, no code: the flag's value is not
    // settled until the question is answered (§git 用語のコード表記). Only a local branch: a remote-tracking ref has
    // no upstream of its own.
    AppMenuItem {
        id: refUpstreamItem
        words: qsTr("Set upstream…")
        word: "set-upstream"
        onTriggered: branchCard.upstreamRequested(state.refId, state.readingNow, lines.has("unset-upstream"))
    }
    // The upstream taken off (デザイン規約 §ブランチが測られる相手を決める): the one word `Unset`, the pair of
    // `Set upstream…`, the same word as the emptied question's heading and pill (user decision — ask before
    // changing). Words, no chip — git's spelling is the card's longest chip and would push every row's words over, and
    // a flag alone is no command (§git 用語のコード表記). It names what goes, as the delete rows do
    // (§メニュー「例外は削除行だけ」) — the upstream, not the branch, as code behind its mark. The plain delete's two
    // presses in the plain ink (user decision — ask before changing): what goes is one setting, and `Set upstream…`
    // puts it back (§回数押しの色). The press runs
    // `unsetUpstreamRequested` → the carrying menu → `RepoTab.unsetUpstream` → `NameWrite::UnsetUpstream`
    // (`AfterWrite::Config`). Headless: `unset-upstream [chip:]<branch>` reads the row, `unset-upstream-go` presses it
    // through until the list's `cardOf` names no upstream.
    AppMenuItem {
        id: refUnsetUpstreamItem
        //: Followed by the upstream it takes off: "Unset upstream origin/feature".
        refSentence: qsTr("Unset upstream %1")
        // As code, in its own colour where it is the branch stood on (`Words.nameInk`).
        refName: state.upstream
        refTint: state.upstreamWhere === "current" ? Theme.textLink : Theme.textPrimary
        refMark: state.upstreamWhere === "current" || state.upstreamWhere === "local" ? "branch" : "remote"
        // No chip to fall back on: with the upstream taken off while the menu stood, the sentence goes with its name
        // (`AppMenuItem.sentence`) and the row keeps its words, greyed where it stands.
        //: The same row once the branch has no upstream left to name, taken off with the menu up.
        words: state.upstream !== "" ? refUnsetUpstreamItem.sentence.arg(state.upstream)
                                     : qsTr("Unset upstream")
        // The name is data: it does not widen the menu (`growsForText`).
        growsForText: false
        word: "unset-upstream"
        holdPresses: Metrics.holdPressesPlain
        holdTone: Theme.textPrimary
        // The upstream it names: git takes off whatever the branch has by the last press.
        premise: state.refId + "\n" + state.upstream
        onHeld: {
            refUnsetUpstreamItem.closeMenu()
            branchCard.unsetUpstreamRequested(state.refId)
        }
    }
    HideMenuItem {
        id: refGraphItem
        word: "hide-branch"
        refName: state.refId
        refMark: state.kind === "remote" ? "remote" : "branch"
        hides: state.hides
        onTriggered: branchCard.graphRequested(state.kind, state.refId)
    }
}
