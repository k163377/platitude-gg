pragma Singleton
import QtQuick
import platitude

/// **The one write contract a run keeps with a tab's watch** (`repo_tab::write_watch`), whichever side presses — the
/// page's driver (`AutoActDriver.pressWrite`) or a window verb (`WindowStage.pressWrite`): arm, press, the input's
/// answer, the line a ceiling leaves, and the breach, each said one way.
///
/// - **Arm and press are one call** (`press`), so no verb arms after its own press (rules-refs/app-ui.md「書き込みを頼む
///   口は動詞側に 1 つだけ」): armed after it, the watch waits for the next ask, the verb's own is already gone, and the
///   run goes silent to the watchdog. A write whose input takes time arms (`arm`) and says when the input went
///   (`went`).
/// - **The input's answer is `true` where the input path took it and `false` where it did not yet** — the verb presses
///   again on its next beat. Anything else is a breach: a press that forgot to answer is read neither way, and taken as
///   "not yet" its write would go in again on every beat (`StageTimer.input` reads nothing as "went in"). A press that
///   cannot fail says `true`.
/// - **A press the tab's door took nothing of is a breach** (`taken`) — the session closed, a gate shut, a pin naming
///   no object: the watch says so (`turned-down`), and no answer is coming for anything to wait on. Asked where a press
///   has gone in (`went`) and at the end of a dispatch that pressed by itself (`AutoActDriver.dispatchFinished`). A
///   verb that presses again over a door still shut answers `false` for it (`AutoActPublishVerbs`' `push-retry`).
/// - **The ceiling's line** (`AutoShotDriver`'s `write state`) is read off the tab last armed when the ceiling comes
///   (`line`), so a watch that moved since — standing elsewhere puts it to sleep — is said as it stands.
/// - **A breach ends the run**, said once as `write_contract verb= broke=` — the line the parent fails on whatever else
///   the run says (`verify::outcome`'s `contract_broken`, which `--allow-write-failure` does not excuse). It ends as a
///   stage breach ends one (`Awaited.endBroken`), so nothing said after it is a second failure.
QtObject {
    id: contract

    /// The tab whose watch the run's write was last armed on, for the ceiling's line: null again where that tab has
    /// closed.
    property QtObject tab: null
    /// Whether the run has armed a tab at all — what tells a run that armed nothing from one whose tab has closed
    /// since.
    property bool hasArmed: false

    /// Arms `tab`'s watch for the press `what` names. Answers whether the arm took: arming over a pressed write not yet
    /// waited out is a breach, and a run a breach has ended arms nothing — its write would go in after the end.
    // reach(press)
    function arm(tab, what) {
        if (Awaited.broken)
            return false
        contract.tab = tab
        contract.hasArmed = true
        const breach = tab.watchNextWrite(what)
        if (breach !== "")
            return contract.broke(breach)
        return true
    }

    /// The input this run put in for `tab`'s write has gone, where `went` is `true`.
    // reach(press)
    function went(tab, went) {
        if (went !== true && went !== false) {
            // A breach only the run sees: the tab's watch is told, as it is of one it saw itself.
            const breach = "the input path answered " + went
                           + " — say true where it took the input, false where not yet"
            tab.breakWriteContract(breach)
            return contract.broke(breach)
        }
        if (!went || !contract.taken(tab))
            return false
        tab.writeInputWent()
        return true
    }

    /// Whether `tab`'s door took the press the run made, or has heard none yet: another model's press reaches the watch
    /// a drain later (`TabMsg::Pressed`). False is the breach, said here.
    // reach(beat, press)
    function taken(tab) {
        if (tab.writeWatchStage() !== "turned-down")
            return true
        const breach = "the tab took nothing of the press (" + tab.writeWanted() + "), so no write answers it"
        tab.breakWriteContract(breach)
        return contract.broke(breach)
    }

    /// `press` — the product's own input path, answering `true` where it took the input — as `tab`'s write `what`
    /// names, armed first. Answers whether it went in.
    // reach(press; 2=press)
    function press(tab, what, press) {
        if (!contract.arm(tab, what))
            return false
        return contract.went(tab, press())
    }

    /// The write as the ceiling's line says it: `verb= press= run= watch= id=` off the tab last armed — all four, since
    /// `id=0` alone does not tell an arm out of order from an input not yet in or an ask the queue turned down —, `-`
    /// for a run that armed nothing, `gone` for one whose tab has closed since.
    function line() {
        if (!contract.hasArmed)
            return "-"
        if (contract.tab === null)
            return "gone"
        const tab = contract.tab
        return "verb=" + Harness.autoAct + " press=" + tab.writeWanted() + " run=" + tab.writeRunStage()
               + " watch=" + tab.writeWatchStage() + " id=" + tab.watchedWriteId()
    }

    /// The contract broke: said once, with the verb's name on it, and the run ends — unless a breach already ended it.
    /// Answers false, for a press to pass on.
    // reach(beat, press)
    function broke(breach) {
        if (Awaited.broken)
            return false
        Harness.report("write_contract verb=" + Harness.autoAct + " broke=" + breach)
        Awaited.endBroken()
        return false
    }
}
