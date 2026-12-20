import QtQuick
import platitude.ui

// The toolbar's push for a branch the worktree is not on, in the toolbar's forms (デザイン規約 §リモートへ送る): a
// plain click where git would take it; the leased overwrite, held, where the far side has commits this branch
// lacks; and a first push that asks where it goes. The flag long, as every menu row's (§git 用語のコード表記).
// Out, in the first push's words, where the push would stay here: there is no remote to send it to. Out where core
// says no press reaches, saying why (`AppMenuItem.why`).
//
// On the first level beside `pull`, standing on the BRANCH card's answers (`RefBranchMenu.state`): both
// entrances carry the row and the card it reads, so the two cannot disagree. The branch the worktree is on gets no row
// (`RefsSnapshot::branch_push` answers nothing for it): its push's one door is the toolbar
// (規約 §メニュー「そこにしか入口が無いもの」). Nor does a remote branch's row: it is a reading of what is over there, with
// nothing to send. A branch another worktree has out keeps the row: git pushes a branch checked out anywhere.
// The forms are read off the branch's own counts and marks — against its upstream, or against the
// tracking ref of where a mark sends it (`remote::standing`). The destination is named as the remote branch
// (`origin/feature/x`); `…` says the question comes first.
//
// The press is answered by the toolbar's owner (`RepoTab.pushAnswers` → `PublishFlow.pushFails`), not as a ref row's
// push, which no press takes: a refusal is about the branch, whichever door sent it. The press sends where the row
// shows it going, decided off the keys the row draws from (`hub::branch_push_spec`): the write holds back only what
// reads that, so another branch's push stays pressable while this one is out (`menu::decide`'s `Push`). A first push
// asks through `RepoPage.startPublishAskFor`: the question names this branch, marks its row, and checks the far name
// against its history. The table: `tst_branchcard`; headless `push-branch-menu` / `-ask` / `-go` (`[chip:]<branch>`,
// `--preset others-behind`).
AppMenuItem {
    id: pushRow

    required property RefBranchMenu card
    readonly property QtObject facts: pushRow.card.state
    /// What the row stands on, whole (`RefBranchMenu.state.push`); `undefined` where it has no seat.
    readonly property var push: pushRow.facts.push
    readonly property bool answered: pushRow.push !== undefined

    /// A press asks where the branch goes first — the toolbar's rule (`remote::PushStanding::asks`).
    readonly property bool publishing: pushRow.answered && pushRow.push.asks
    /// The push would stay in this repository: out, in the first push's words, saying why.
    readonly property bool staysHere: pushRow.answered && pushRow.push.state === "stays-here"
    /// The first push's words: where it goes is asked — or, out, there is nowhere to name.
    readonly property bool firstPushWords: pushRow.publishing || pushRow.staysHere
    /// Only the held overwrite reaches — the toolbar's rule (`remote::PushStanding::overwrites`).
    readonly property bool overwrites: pushRow.answered && pushRow.push.overwrites
    /// Where it goes, `<remote>/<branch>`; empty where nowhere.
    readonly property string target: pushRow.answered ? pushRow.push.target : ""
    /// The commit over there an overwrite is leased to; empty for git's own tracking ref.
    readonly property string lease: pushRow.answered ? pushRow.push.lease : ""
    // Off the running press's length, so the chip cannot change under a hand already on the row
    // (`AppMenuItem.armedPresses`, デザイン規約 §回数押し).
    code: pushRow.armedPresses <= 0 ? "push" : "push --force"
    // Where it goes, behind its kind's mark; the first push asks it, which the `…` says
    // (デザイン規約 §はじめてリモートへ送る).
    //: Follows the `push` chip: "push to origin/feature".
    refSentence: pushRow.firstPushWords ? "" : qsTr("to %1")
    refName: pushRow.target
    refTint: Theme.textPrimary
    refMark: "remote"
    //: Follows the `push` chip: "push to…", where the branch goes being asked first.
    // Nowhere to name — a branch with no commits yet, greyed — leaves the chip alone (`AppMenuItem.sentence`).
    words: pushRow.firstPushWords ? qsTr("to…")
        : pushRow.sentence === "" ? "" : pushRow.sentence.arg(pushRow.refName)
    // Out wherever core says no press reaches, saying why: no commits yet, the push would stay here, or the far side
    // has it all.
    word: "push"
    whyNames: ({ "target": pushRow.target })
    // Leased to the far side the menu went up on: moved since, the row stops applying and greys where it stands
    // (`RefBranchMenu.state.pushMoved`).
    leaseMoved: pushRow.facts.pushMoved
    holdPresses: pushRow.overwrites ? Metrics.holdPressesWarned : 0
    // Reaching past this machine is the warning tone (デザイン規約 §状態).
    holdTone: Theme.warning
    // What goes, where to and the commit over there it is leased to: the branch here moved part way would send others.
    premise: [pushRow.facts.refId, pushRow.facts.refOid, pushRow.target, pushRow.lease].join("\n")
    onTriggered: {
        if (pushRow.publishing)
            pushRow.card.publishRequested(pushRow.facts.refId, pushRow.push.upstream)
        else
            pushRow.card.pushRequested(pushRow.facts.refId, "", "")
    }
    onHeld: {
        pushRow.closeMenu()
        pushRow.card.pushRequested(pushRow.facts.refId, "lease", pushRow.lease)
    }
}
