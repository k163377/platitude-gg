pragma ComponentBehavior: Bound

import QtQuick

/// A part of `AutoActDriver` in a file of its own, built there: a family of verbs, where a press leaves the reader
/// (`AutoActLandings`), what the page's own wiring says it did (`PageReports`). A part takes `driver` alone and reads
/// back what the driver was handed, its `navProbe` and its barriers, so that the part's code names each thing bare:
/// here what three or more parts read, in the part itself what fewer do. What the driver does and keeps for the run is
/// named through it. It holds its barriers by id and publishes them under other names — an alias cannot take the name
/// of an id —; a read-back gives each its own again (`barrierWrite` → `writeBarrier`).
// `Item`: `QtObject` has no default property to hold the timers a part is made of, and what stands among the driver's
// children is an item (rules-refs/app-ui.md「Item の中に置く `QtObject` 製の部品」).
Item {
    /// `var`: typing it `AutoActDriver` would be circular — that file builds the parts.
    required property var driver

    readonly property var page: driver.page
    readonly property var repoTab: driver.repoTab
    readonly property var worktree: driver.worktree
    readonly property var graphModel: driver.graphModel
    readonly property var detailsModel: driver.detailsModel
    readonly property var branchesModel: driver.branchesModel
    readonly property var remotesModel: driver.remotesModel
    readonly property var unstagedModel: driver.unstagedModel
    readonly property var worktreesModel: driver.worktreesModel
    readonly property var stashesModel: driver.stashesModel
    readonly property var tagsModel: driver.tagsModel

    readonly property var graphPane: driver.graphPane
    readonly property var sidebarPane: driver.sidebarPane
    readonly property var detailsPane: driver.detailsPane
    readonly property var diffPane: driver.diffPane
    readonly property var wipPane: driver.wipPane
    readonly property var carriedPane: driver.carriedPane
    readonly property var navProbe: driver.navProbe

    readonly property var refMenu: driver.refMenu
    readonly property var refRowMenu: driver.refRowMenu
    readonly property var refBranchCard: driver.refBranchCard
    readonly property var refWorktreeCard: driver.refWorktreeCard
    readonly property var refTagCard: driver.refTagCard
    readonly property var remoteRowMenu: driver.remoteRowMenu
    readonly property var commitMenu: driver.commitMenu
    readonly property var commitMenuState: driver.commitMenuState
    readonly property var commitRowMenu: driver.commitRowMenu
    readonly property var commitBranchCard: driver.commitBranchCard
    readonly property var commitTagCard: driver.commitTagCard
    readonly property var resetMenu: driver.resetMenu
    readonly property var fileMenu: driver.fileMenu
    readonly property var fileRowMenu: driver.fileRowMenu
    readonly property var diffRowMenu: driver.diffRowMenu

    readonly property var refList: driver.refList
    readonly property var rowCard: driver.rowCard
    readonly property var rowHost: driver.rowHost
    readonly property var clipboard: driver.clipboard

    readonly property var writeBarrier: driver.barrierWrite
    readonly property var noticeBarrier: driver.barrierNotice
}
