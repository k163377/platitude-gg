/// An operation of the window's driver (`WindowHarness`, `WindowAutoActDriver` and the `Window*Acts` it builds): every
/// sampler there is one.
StageTimer {
    id: op
    owner: "window"

    /// **The one way a window verb makes a write**, as `AutoActDriver.pressWrite` is a page verb's: `tab`'s watch armed
    /// for `what` and `press` — the product's own input path, answering whether the input went in — in one call, so
    /// the run waits on its own answer by the id the watch holds (`RepoTab.watchedAnswer`, `wroteThrough`). Answers
    /// the same; an arm that is a breach ends the run (`repo_tab::write_watch`).
    // reach(press; 2=press)
    function pressWrite(tab, what, press) {
        const breach = tab.watchNextWrite(what)
        if (breach !== "") {
            Awaited.breach(op, breach)
            return false
        }
        if (press() === false)
            return false
        tab.writeInputWent()
        return true
    }
}
