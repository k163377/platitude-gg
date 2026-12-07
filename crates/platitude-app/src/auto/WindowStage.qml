/// An operation of the window's driver (`WindowHarness`, `WindowAutoActDriver` and the `Window*Acts` it builds): every
/// sampler there is one.
StageTimer {
    id: op
    owner: "window"

    /// **The one way a window verb makes a write**, as `AutoActDriver.pressWrite` is a page verb's: `tab`'s watch armed
    /// for `what` and `press` — the product's own input path, answering whether the input went in — in one call, so
    /// the run waits on its own answer by the id the watch holds (`RepoTab.watchedAnswer`, `wroteThrough`). Answers
    /// the same; an arm that is a breach ends the run (`repo_tab::write_watch`).
    ///
    /// Not before the page's dispatch, which arms the same watch for the run's act once the page is ready
    /// (`AutoActDriver.prepareCompletion`): a write pressed ahead of it is taken off the watch by that arm. A watch
    /// still asleep is one no dispatch has armed yet, so the input does not go in and the beat after tries again.
    // reach(press; 2=press)
    function pressWrite(tab, what, press) {
        if (tab.writeWatchStage() === "asleep")
            return false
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
