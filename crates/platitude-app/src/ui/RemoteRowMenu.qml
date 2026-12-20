import QtQuick
import platitude
import platitude.ui

// What a remote itself offers, from its REMOTES row — configuration, so a menu of its own. No chips: the mark row
// runs `git config`, a word only the command log spells (デザイン規約 §git 用語のコード表記). Which rows there are and
// whether each can be pressed is the type's answer (`GitFacts.remoteMenu` — core's `menu::On::Remote`).
//
// The origin mark (デザイン規約 §リモートを書き留める) has two doors with one sentence and one slot: this menu's row
// and `RemoteDialog`'s box, both `RepoTab.markOrigin` (`remote.pushDefault` and `checkout.defaultRemote` together; an
// empty name clears both). The row's badge reads `pushDefault`, its hover the same `markedOrigin` as the row here and
// the box (`NavItemDelegate.pushesHere` / `holdsOrigin`). Headless: `push-default` / `remote-menu` / `remote-url` /
// `remove-remote`.
Item {
    id: remoteRowMenu

    required property var repoTab
    /// What the GITHUB card at the foot stands on (`GitHubLinks.ofRemote`).
    required property var githubLinks
    /// The REMOTES section, where the graph's rules on this remote's branches are kept (`NavSectionModel.graphEyeOf`).
    required property var remotesModel

    /// Why both rows are out while the write doors are held (`RepoPage.doorsHeldWhy`): configuration, but still a
    /// write (`AppMenu.heldReason`).
    property string heldReason: ""

    /// The remote the menu stands on.
    property string remote: ""
    /// The rules hide this remote's branches from the graph, as the row's eye says it (`HideMenuItem`).
    property bool hides: false
    /// The rows and why each is greyed, read as the menu opens and as it stands again (デザイン規約 §メニュー), drawn
    /// into the menu — and when it stands again: on what the rows read (`standsOn`), outside too (`follow`;
    /// デザイン規約 §メニュー「今の内容」). A remote taken away leaves the menu nothing to act on.
    readonly property MenuLines lines: MenuLines {
        menu: remoteRowMenu.menu
        moved: remoteRowMenu.standsOn
        treeAtAsk: remoteRowMenu.treeAtAsk
        tab: remoteRowMenu.repoTab
        outRevision: remoteRowMenu.repoTab.writesOutRevision || 0
        onStandAgain: {
            if (remoteRowMenu.repoTab.remoteNames.indexOf(remoteRowMenu.remote) < 0)
                remoteRowMenu.menu.dismiss()
            else
                remoteRowMenu.standOn()
        }
    }

    readonly property alias menu: menu
    readonly property alias githubCard: githubMenu
    /// The rows automation presses: `Where <remote> is…` (`remote-url`), the mark (`push-default`) and
    /// `remote remove` (`remove-remote`).
    readonly property alias urlItem: urlItem
    readonly property alias markItem: markItem
    readonly property alias removeRemoteItem: removeItem
    /// The row that hides or shows the remote's branches (`nav-eye-menu`).
    readonly property alias graphItem: graphItem
    readonly property alias opened: menu.opened
    /// Whether the menu is up, for the pane that holds still under it.
    readonly property bool showing: menu.opened
    /// What the rows read off the tab, which the menu standing follows (`MenuLines.moved`).
    readonly property string standsOn: remoteRowMenu.repoTab.markedOrigin + "\n"
                                       + remoteRowMenu.repoTab.remoteNames.join("\n")
    /// The worktree as the write out that may move the tree or HEAD was asked (`RepoPage.treeAtAsk`); null while none
    /// is. While it stands, the rows keep what they stood on, as every opener's (`MenuLines.treeAtAsk`); back to null,
    /// they stand on what the write left.
    property var treeAtAsk: null

    /// The form for this remote's URL — the same dialog `Add remote…` opens, with the half that is already known
    /// filled in (デザイン規約 §リモートを書き留める).
    signal urlRequested(string name)
    /// A link on its way to the clipboard (`GitHubMenu`); the page owns the clipboard.
    signal copyRequested(string text)

    /// The one door in. Says whether it opened.
    function offerOn(name) {
        remoteRowMenu.lines.release()
        remoteRowMenu.remote = name
        remoteRowMenu.standOn()
        // Only as the menu opens, as every GITHUB card (`CommitRowMenu.standGithub`).
        githubMenu.standOn(remoteRowMenu.githubLinks.ofRemote(name))
        return menu.offer()
    }
    function standOn() {
        remoteRowMenu.hides = remoteRowMenu.remotesModel.graphEyeOf(remoteRowMenu.remote, true) === "hidden"
        remoteRowMenu.lines.answer = GitFacts.remoteMenu(remoteRowMenu.repoTab.state === "open",
                                                         remoteRowMenu.remote, remoteRowMenu.repoTab.markedOrigin,
                                                         remoteRowMenu.lines.under())
    }

    AppMenu {
        id: menu
        heldReason: remoteRowMenu.heldReason

        AppMenuItem {
            id: urlItem
            //: Opens the form that holds this remote's URL. Says the same words as the form's own heading.
            refSentence: qsTr("Where %1 is…")
            refName: remoteRowMenu.remote
            refTint: Theme.textPrimary
            refMark: "remote"
            word: "remote-url"
            onTriggered: remoteRowMenu.urlRequested(remoteRowMenu.remote)
        }
        AppMenuItem {
            id: markItem
            words: qsTr("Mark as origin (default remote)")
            word: "mark-origin"
            onTriggered: remoteRowMenu.repoTab.markOrigin(remoteRowMenu.remote)
        }
        // A plain delete, as `worktree remove`: two presses in the plain ink (デザイン規約 §回数押しの色) — it takes
        // this repository's settings and its copies of the remote's branches, nothing over there; the discard log
        // brings the settings back with what named the remote, and the fetch after them the branches
        // (`discards::removed_remote`). Its own group (core's `menu::Group::Remove`). The remote's rows leave
        // the sidebar and the graph at the press (`RemoteWrite::RemoveRemote`), the menu with them (`lines`).
        AppMenuItem {
            id: removeItem
            code: "remote remove"
            // The name, readable where the row is (デザイン規約 §メニュー「例外は削除行だけ」), behind the mark every
            // remote's name wears.
            nameMark: "remote"
            codeName: remoteRowMenu.remote
            growsForText: false
            word: "remove-remote"
            holdPresses: Metrics.holdPressesPlain
            holdTone: Theme.textPrimary
            premise: remoteRowMenu.remote
            onHeld: {
                removeItem.closeMenu()
                remoteRowMenu.repoTab.removeRemote(remoteRowMenu.remote)
            }
        }
        AppMenuSeparator {}
        // The remote's repository on GitHub, under every row that acts here: it leaves the window (デザイン規約 §GitHub
        // のページへのリンク).
        GitHubMenu {
            id: githubMenu
            onCopyRequested: text => remoteRowMenu.copyRequested(text)
        }
        // The remote's own row is the folder of its branches (`platitude_core::hiding`).
        HideMenuItem {
            id: graphItem
            word: "hide-remote"
            refName: remoteRowMenu.remote
            refMark: "remote"
            hides: remoteRowMenu.hides
            onTriggered: remoteRowMenu.remotesModel.toggleGraph(remoteRowMenu.remote, true)
        }
    }
}
