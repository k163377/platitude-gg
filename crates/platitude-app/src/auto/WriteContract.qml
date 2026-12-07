pragma Singleton
import QtQuick
import platitude

/// **The one write contract a run keeps with a tab's watch** (`repo_tab::write_watch`), whichever side presses — the
/// page's driver (`AutoActDriver.pressWrite`) or a window verb (`WindowStage.pressWrite`): arm, press, the input's
/// answer, the tab the ceiling's line reads, and the breach, each said one way.
///
/// - **Arm and press are one call** (`press`), so no verb arms after its own press (rules-refs/app-ui.md「書き込みを頼む
///   口は動詞側に 1 つだけ」): armed after it, the watch waits for the next ask, the verb's own is already gone, and the
///   run goes silent to the watchdog. A write whose input takes time arms (`arm`) and says when the input went
///   (`went`).
/// - **The input's answer is `true` where the input path took it and `false` where it did not yet** — the verb presses
///   again on its next beat. Anything else is a breach: a press that forgot to answer is read neither way, and taken as
///   "not yet" its write would go in again on every beat (`StageTimer.input` reads nothing as "went in"). A press that
///   cannot fail says `true`.
/// - **The ceiling's line** (`AutoShotDriver`'s `write state`) is read off the tab when the ceiling comes (`state`):
///   the arm hands the window the tab (`note`), not its words, so a watch that moved since — standing elsewhere puts it
///   to sleep — is said as it stands.
/// - **A breach ends the run**, said once as `write_contract verb= broke=` — the line the parent fails on whatever else
///   the run says (`verify::outcome`'s `contract_broken`, which `--allow-write-failure` does not excuse). It ends as a
///   stage breach ends one (`Awaited.endBroken`), so nothing said after it is a second failure; `broken` tells the
///   samplers waiting on the write to stop.
QtObject {
    id: contract

    /// The breach has been said: what a sampler waits on for the write will not come.
    signal broken()

    /// Whether the breach has been said: the tab's own `writeContractBroken` is already true when it is, so a sampler
    /// still ticking needs something that was false before.
    property bool saidBroken: false

    /// Arms `tab`'s watch for the press `what` names. Answers whether the arm took: arming over a pressed write not yet
    /// waited out is a breach.
    // reach(press)
    function arm(window, tab, what) {
        const breach = tab.watchNextWrite(what)
        if (breach !== "")
            return contract.broke(window, tab, breach)
        contract.note(window, tab)
        return true
    }

    /// The input this run put in for `tab`'s write has gone, where `went` is `true`.
    // reach(press)
    function went(window, tab, went) {
        if (went !== true && went !== false)
            return contract.breakSeen(window, tab, "the input path answered " + went
                                                   + " — say true where it took the input, false where not yet")
        if (!went)
            return false
        tab.writeInputWent()
        return true
    }

    /// `press` — the product's own input path, answering `true` where it took the input — as `tab`'s write `what`
    /// names, armed first. Answers whether it went in.
    // reach(press; 3=press)
    function press(window, tab, what, press) {
        if (!contract.arm(window, tab, what))
            return false
        return contract.went(window, tab, press())
    }

    /// Hands the window `tab`, whose watch this run's write is on, for the ceiling's line (`state`).
    // reach(beat, press)
    function note(window, tab) {
        window.noteAutoActWrite(tab)
    }

    /// `tab`'s write as the ceiling's line says it: `verb= press= run= watch= id=`. All four: `id=0` alone does not
    /// tell an arm out of order from an input not yet in or an ask the queue turned down.
    function state(tab) {
        return "verb=" + Harness.autoAct + " press=" + tab.writeWanted() + " run=" + tab.writeRunStage()
               + " watch=" + tab.writeWatchStage() + " id=" + tab.watchedWriteId()
    }

    /// A breach the run saw and the tab could not — an input that answered neither way, an input that went in with
    /// nothing accepted for it: the tab's watch breaks too, and the run ends as `broke` ends it.
    // reach(beat, press)
    function breakSeen(window, tab, breach) {
        tab.breakWriteContract(breach)
        return contract.broke(window, tab, breach)
    }

    /// The contract broke: said once, with the verb's name on it, and the run ends. Answers false, for a press to pass
    /// on.
    // reach(beat, press)
    function broke(window, tab, breach) {
        if (contract.saidBroken)
            return false
        contract.saidBroken = true
        Harness.report("write_contract verb=" + Harness.autoAct + " broke=" + breach)
        contract.note(window, tab)
        contract.broken()
        Awaited.endBroken()
        return false
    }
}
