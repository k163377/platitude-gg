import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui

// The plan's one door onto the repository, in the commit button's seat (the exit card takes it if the run stops
// part-way — §進行中の操作から出る: compose, run and stop follow in one seat). Three faces: plain — `accent` frame,
// `rebase -i` + the count, a click; pushed commits in the range — `warning` frame and the yellow note
// `%n already pushed` (the count says the fact), the words staying white since the frame and the note carry the
// warning, still a click: the remote is not broken until a push, and force push holds that gate; a drop with nothing
// else holding the tip — `warning` frame, yellow words, the ring, a hold, generalising the single drop's (the rewritten
// tip comes back from the branch's reflog, 規約 §回数押し の色の表). The hold follows the drop table
// (§履歴を合流させる「見るのは先端」). Pressable only on a plan that asks for something — a run always does something
// (`dirty`: not all `pick` in the original order, and a `reword` with no message counts as `pick`).
Item {
    id: bar

    /// The plan whose run this fires.
    required property var plan
    /// The rewrite warning's count for the plan's own range (`RepoPage.planPushed`).
    required property int pushedCount
    /// Whether anything besides this branch still reaches the tip — with the drops, what decides the hold.
    required property bool tipHeldElsewhere
    /// The tab is running a git command — the run keeps out of an unknown write's way.
    required property bool busy
    /// A held run accepted at its last press, waiting out the floor (`RebasePlanModel.acceptRun`); 0 = none.
    property int runTicket: 0

    height: runButton.implicitHeight + Theme.spaceMd
    /// A hold: rows leave the history and nothing else reaches the tip.
    readonly property bool holds: bar.plan.dropCount > 0 && !bar.tipHeldElsewhere

    ActionButton {
        id: runButton
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.bottomMargin: Theme.spaceSm
        centred: true
        phraseHead: "rebase -i"
        // A phrase for each count — `commit(s)` would reach the reader as written (デザイン規約 §タイポグラフィ).
        words: bar.plan.stepCount === 1 ? qsTr("%n commit", "", bar.plan.stepCount)
                                        : qsTr("%n commits", "", bar.plan.stepCount)
        // The warning is a clause at the end of the phrase, not a second line in the seat.
        phraseNote: bar.pushedCount > 0 ? qsTr("%n already pushed", "", bar.pushedCount) : ""
        // The frame carries the warning; only a hold colours the word (§回数押し). `warning` held too: the commits a
        // rewrite leaves come back from the branch's reflog (デザイン規約 §回数押し の色の表). The dressing reads
        // `armedPresses`, not `holds`: `tipHeldElsewhere` follows a fetch that keeps running, and could drop the colour
        // between presses.
        frameColor: runButton.armedPresses > 0 || bar.pushedCount > 0 ? Theme.warning : Theme.accent
        tone: runButton.armedPresses > 0 ? Theme.warning : Theme.textPrimary
        holdPresses: bar.holds ? Metrics.holdPressesWarned : 0
        // Not over an answer already taken (a held `Discard`, or this run's own): the plan is locked behind it.
        enabled: bar.plan.dirty && !bar.busy && !bar.plan.locked
        onActivated: bar.plan.runPlan()
        // The draft is put away as the run is queued, and this bar with it: a held run takes the todo and locks the
        // plan at its last press, and runs it as taken once the full fill has been seen.
        onHeld: bar.runTicket = bar.plan.acceptRun()
        onLanded: {
            const ticket = bar.runTicket
            bar.runTicket = 0
            if (ticket !== 0)
                bar.plan.giveAccepted(ticket)
        }
    }
}
