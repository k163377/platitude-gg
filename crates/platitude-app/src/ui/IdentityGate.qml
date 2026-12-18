import QtQuick
import platitude
import platitude.ui

// The identity gate and the state that opens it — part of a tab's opening: asked once the repository in front has
// answered that git has no identity to commit with there, until it is answered or waved away; one already set is
// edited in the settings screen. An Item filling the window, since the dialog measures the window through it
// (rules-refs/structure.md「描かないホスト」). The window forwards `dismissIdentity` for the harness
// (`WindowDialogActs`).
Item {
    id: identityGate

    /// The page in front (`Main`). Its repository is where the next commit is made, and only a read asked there counts
    /// what the repository side gives (`includeIf`, its own file, `config.worktree` — `RepoTab.identityMissing`, read
    /// first as the tab opens). With no page nothing has said a commit would fail, so nothing is asked.
    required property var page
    /// For the window's harness (`WindowAutoActDriver.identityDialog`): null until the gate first stands, or up front
    /// with [`keepBuilt`].
    readonly property var dialog: dialogSeat.item
    /// The dialog built up front, for a caller that reads it before it opens (the harness, `WindowHarness`). False in
    /// every window a person opens: most never ask, so the card is built on the first want
    /// (rules-refs/app-ui.md「窓が黙って実体化するダイアログは Loader の後ろに置く」).
    property bool keepBuilt: false

    /// The settings screen is up. A half-landed save there would otherwise raise the gate over the screen making that
    /// write; the gate stands once the screen closes.
    property bool settingsOpen: false

    /// Waved away: for the window's session, whichever tab asked — a person who said "Not now" once is not asked
    /// again by the next tab.
    property bool identityDismissed: false
    /// The repository in front has answered that git cannot record a commit there (the read landed and said so; one
    /// that did not open or whose read failed has said nothing). A switch's page and the next tab ask again as they
    /// open: each is read anew.
    readonly property bool repoMissing: identityGate.page !== null && identityGate.page.pageTab.identityMissing
    // The repository's answer asks; the window's own (where no repository is) only says whether the form can answer
    // it — the form writes the global identity, so where that has one and the repository still cannot commit, the
    // repository's own settings are at fault (the band's SET IDENTITY). Headless: `identity-included` /
    // `identity-no-tab` / `identity`. `identityUnsaved` too: a half-landed save leaves an identity that is set, and
    // `missing` alone would close the gate at the one moment it has something to say.
    readonly property bool identityWanted: AppBackend.gitState === "ok"
                                           && (identityGate.repoMissing && AppBackend.identityState === "missing"
                                               || AppBackend.identityUnsaved)
                                           && !identityDismissed && !settingsOpen

    /// The settings screen at its git chapter; the window opens it (`WindowDialogSeat.openSettingsAt`).
    signal settingsAtGitRequested()

    /// A close while the question is still wanted is the person's "Not now" (the button, Escape). One the want's own
    /// fall made — the tab's read failed or moved to another worktree, the settings screen opened, the identity was
    /// saved — waves nothing away: the question stands again if it is wanted again.
    function dismissIdentity() {
        if (identityGate.identityWanted)
            identityGate.identityDismissed = true
    }

    // Opened and closed by hand, not a `visible` binding: Escape's close would break the binding and the state could
    // not reopen it. Every close tells the state (`dismissed`), which counts only the person's. The want builds the
    // seat, then opens in the same turn: the build is synchronous. The seat fills the gate, which the dialog sizes off.
    Loader {
        id: dialogSeat
        anchors.fill: parent
        active: identityGate.keepBuilt
        sourceComponent: IdentityDialog {
            onDismissed: identityGate.dismissIdentity()
        }
    }
    Connections {
        target: identityGate
        function onIdentityWantedChanged() {
            if (identityGate.identityWanted) {
                dialogSeat.active = true
                dialogSeat.item.open()
            } else if (dialogSeat.item !== null) {
                dialogSeat.item.close()
            }
        }
    }

    /// Automation-only: the gate itself never asks for the settings screen.
    function askSettingsAtGit() {
        identityGate.settingsAtGitRequested()
    }
}
