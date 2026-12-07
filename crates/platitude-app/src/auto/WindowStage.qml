/// An operation of the window's driver (`WindowHarness`, `WindowAutoActDriver` and the `Window*Acts` it builds): every
/// sampler there is one.
StageTimer {
    id: op
    owner: "window"

    /// The page's dispatch, which every window write joins (`pressWrite`).
    readonly property string dispatched: "page/act/dispatched"

    /// **The one way a window verb makes a write**, as `AutoActDriver.pressWrite` is a page verb's, on the contract
    /// both keep (`WriteContract.press`): `tab`'s watch armed for `what` and `press` — the product's own input path,
    /// answering `true` where it took the input — in one call, so the run waits on its own answer by the id the watch
    /// holds (`RepoTab.watchedAnswer`, `wroteThrough`). Answers the same; a breach ends the run.
    ///
    /// The operation that presses joins the page's dispatch first (`after: ["page/act/dispatched"]`, `joined`): the
    /// dispatch arms the same watch for the run's act (`AutoActDriver.prepareCompletion`), and a write pressed ahead
    /// of it is taken off the watch by that arm, the run waiting on nothing. A press that has not joined is a breach,
    /// said before it goes in.
    ///
    /// **`git-wait` presses its push bare** (`WindowWaitActs`): its run opens two tabs, and the page that claimed the
    /// run can go with the first one before it dispatches, so there is no dispatch to join — and nothing of it waits
    /// on the push's answer by id: the road's dialog, git let go, and the bar the page in front raises are what it
    /// reads.
    // reach(press; 3=press)
    function pressWrite(window, tab, what, press) {
        if (!op.after.includes(op.dispatched) || !op.joined()) {
            Awaited.breach(op, "pressed the write " + what + " before joining the page's dispatch (`after: [\""
                               + op.dispatched + "\"]`, `joined`), whose arm takes it off the watch")
            return false
        }
        return WriteContract.press(window, tab, what, press)
    }
}
