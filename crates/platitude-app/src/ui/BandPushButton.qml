import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui
import platitude.ui.words

// Push, in whichever shape this branch's standing with its remote allows (デザイン規約 §リモートへ送る). The shared
// width box stays the band's to assign.
ActionButton {
    id: pushButton

    /// The RepoPage of the active tab (null while no tab is open).
    property var curPage: null
    /// What the push stands on, whole (`RepoPage.pushFacts`); null while no tab is open.
    readonly property var facts: pushButton.curPage !== null ? pushButton.curPage.pushFacts : null
    /// The standing's word, which only the words below branch on.
    readonly property string mode: pushButton.facts !== null ? pushButton.facts.state : "closed"
    /// The last push of this branch was refused (remembered per branch: `PublishFlow.pushFails`). Over any standing,
    /// a `warning` frame and a `!` past the word: the frame too, since nothing happens until someone presses again.
    /// The word stays — a refused push is still one click, and `push -f`'s warning colour would borrow the hold's look
    /// with it (規約 §回数押し「警告の色は枠と印が持つ」). git's words end the tip. Two stages only: unlike fetch's
    /// `Resume`, nothing pushes by itself, so nothing stopped and there is no new move to offer.
    readonly property bool failed: pushButton.curPage !== null && pushButton.curPage.pushFailed
    /// Where an overwrite is the only send there is — which standings those are is core's
    /// (`remote::PushStanding::overwrites`, `pushFacts.overwrites`). There the button takes the hold and a click does
    /// nothing, and the hold is the confirmation (no dialog — the lease guards it, §相手の履歴を置き換える). What it costs
    /// is the far side's `behind` commits, said in one sentence for both standings (`sentenceTo`). Out of reach, the way
    /// back from a history sent and then regretted would leave the screen.
    readonly property bool forceShape: pushButton.facts !== null && pushButton.facts.overwrites
    /// A send there is, but another write holds its doors (`PublishFlow.pushDoorsOpen`) — the button is down for that.
    readonly property bool doorShut: pushButton.curPage !== null && !pushButton.curPage.planShown
                                     && (pushButton.facts.sendsPlain || pushButton.facts.overwrites)
                                     && !pushButton.curPage.canPush && !pushButton.curPage.canForcePush
    /// The shape as the press under way was given it, settled when the button goes down (デザイン規約 §回数押し): `mode`
    /// moves between presses with the fetch behind every press. Everything the shape decides reads this
    /// (`ActionButton.armedPresses`); a press whose shape went is dropped (`HoldDriver.stale`).
    readonly property bool shownForce: pushButton.armedPresses > 0
    /// The frame's warning: an overwrite, or the last push refused. The word takes it only for the overwrite.
    readonly property bool warned: pushButton.shownForce || pushButton.failed

    kind: "push"
    // The ring turns until what the push left is on screen — the counts, the remote's chip on its new row — not until
    // git's answer, as fetch's does (`RepoTab.pushing`, `BandFetchButton`; user decision — ask before changing). The
    // `!` of a refusal comes at the answer all the same (`failed`). It turns only for a push this one waits for
    // (`RepoTab.pushTurnsFor`): a ring takes no press, and a delete of another remote branch leaves the push to be
    // pressed (user decision — ask before changing). A tag's push and another branch's leave it too: its door waits
    // for no write it does not meet (規約 §メニュー). A page back on the tab while its push is out turns none — the
    // press that waited went with the page that left — and the door keeps the button grey until the push lands (user
    // decision — ask before changing).
    busy: pushButton.curPage !== null && pushButton.curPage.pageTab.pushing
          && pushButton.curPage.pageWorktree.readingRevision >= 0
          && pushButton.curPage.pageTab.pushTurnsFor(pushButton.facts.target)
    // The command in every state; a first push is not called `Publish` (規約 §リモートへ送る). No counts: the label would
    // change width with them and move the panel's row — they are on the sidebar's `↑N ↓M` and in the tip. Every state
    // is the shared box's width (`TopBar.widestAction`).
    words: pushButton.shownForce ? "push -f" : "push"
    code: true
    // Only the overwrite colours its word (デザイン規約 §回数押し「警告の色は枠と印が持つ」).
    tone: pushButton.shownForce ? Theme.warning : Theme.textPrimary
    // Through the wait: ring and frame a step down, the word the disabled step (デザイン規約 §暗く落とした段 / §無効).
    toneDim: pushButton.warned ? Theme.warningDim : Theme.textMuted
    // Framed in every state, like the two beside it (`BandFetchButton`); what the warning owns is the colour.
    frameColor: pushButton.warned ? Theme.warning : Theme.borderStrong
    // The canvas inside the frame, like the two beside it (`BandFetchButton`).
    faceColor: Theme.bgSurface
    // The `!` tells "did not land" apart from the diverged shape, which wears the same frame — so a diverged branch
    // whose push was refused wears both. It says only that: why, when the far side's own rules said no, comes down on
    // the notice bar and stays in the log (規約 §答えの要らない報せ).
    alert: pushButton.failed
    alertTone: Theme.warning
    holdPresses: pushButton.forceShape ? Metrics.holdPressesWarned : 0
    // Tab, branch, destination and the far side's commit the overwrite is leased to (`HoldDriver.premise`): the band
    // outlives the page, so a tab switch between presses would aim the last press at another repository
    // (`tst_holdlatch`); two local branches can track one remote branch, so the destination alone does not name what
    // is sent; and a fetch between presses that moves the far side changes what the overwrite drops — the presses were
    // made for the commits the tip named (the drop is told: `HoldDriver.spoiled`). Empty while the branch HEAD moved to
    // has no push read yet (`WorktreeModel.headPush`): its name comes ahead of where it goes, and taken as it came the
    // button would point elsewhere twice. `:` cannot occur in a ref name.
    premise: pushButton.curPage === null || !pushButton.curPage.pageWorktree.headPush.settled
             ? ""
             : pushButton.curPage.tab_id + ":" + pushButton.curPage.pageWorktree.branch
               + ":" + pushButton.facts.target + ":" + pushButton.facts.lease
    // Down while a rebase plan is composed: it rewrites the very commits a push would send.
    enabled: pushButton.curPage !== null && !pushButton.curPage.planShown
             && (pushButton.curPage.canPush || pushButton.curPage.canForcePush)
    onHeld: pushButton.curPage.forcePush()
    tip: {
        if (pushButton.curPage === null)
            return ""
        // Said though disabled: nothing else on screen says the plan is what holds it down.
        if (pushButton.curPage.planShown)
            return qsTr("A rebase plan is being composed — it rewrites the very commits a push would send")
        // A send there is, held by another write (`PublishFlow.pushDoorsOpen`): what the press would send is no answer
        // to a press that does nothing now — the wait is, as the stash beside it says it (規約 §無効). The fetch
        // waits on no write (`doors::Door::Fetch`).
        if (pushButton.doorShut)
            return Words.otherCommandRunning
        const what = pushButton.sentenceTo(pushButton.facts.target)
        // What git said, under what the button would do next (`failed`).
        const why = pushButton.curPage.pushFailReason
        if (pushButton.failed && why !== "")
            return what + "\n\n" + why
        return what
    }
    /// Where that sentence names the branch it goes to, behind the remote's cloud (デザイン規約 §ref の種別「名前の印」,
    /// `TipAsk.marksNow`).
    readonly property var tipMarks: pushButton.curPage === null || pushButton.curPage.planShown
                                    || pushButton.doorShut ? []
        : Words.standSeats(pushButton.sentenceTo(Words.stand), pushButton.facts.target)
              .map(at => [at, "remote", undefined, pushButton.facts.target.length])
    /// What the button would do next, with `to` where it goes.
    function sentenceTo(to) {
        // The counts the standing read: the destination's own where the push goes elsewhere.
        const ahead = pushButton.facts.ahead
        const behind = pushButton.facts.behind
        // A sentence for each count — `commit(s)` would reach the reader as written (デザイン規約 §タイポグラフィ).
        const what = pushButton.mode === "unborn"
                     ? qsTr("No commits yet — git has no branch to send")
                   : pushButton.mode === "publish"
                     ? qsTr("This branch has not been sent anywhere yet — asks where it goes")
                   // The push would stay in this repository, which is no send (`remote::PushStanding::StaysHere`).
                   : pushButton.mode === "stays-here"
                     ? Words.pushStaysHere
                   // No count: nothing here tracks the branch over there, so the press stays plain and the tip
                   // names the destination only (`remote::PushStanding::Elsewhere`).
                   : pushButton.mode === "elsewhere"
                     ? qsTr("Push to %1").arg(to)
                   : pushButton.mode === "ready"
                     ? (ahead === 1 ? qsTr("Push %n commit to %1", "", ahead)
                                    : qsTr("Push %n commits to %1", "", ahead)).arg(to)
                   : pushButton.mode === "clean"
                     ? Words.pushClean(to)
                   // One sentence for both overwrite standings (`forceShape`). A count says when it is from, in a short
                   // bracket (`as of the last fetch`; 規約 §hover のツールチップ).
                   : pushButton.forceShape
                     ? (behind === 1
                        ? qsTr("%1 to overwrite %2, dropping %n commit it has (as of the last fetch)", "", behind)
                        : qsTr("%1 to overwrite %2, dropping %n commits it has (as of the last fetch)", "", behind))
                       .arg(Words.pressCount(Metrics.holdPressesWarned)).arg(to)
                   : ""
        return what
    }
    onActivated: pushButton.curPage.pushNow()
}
