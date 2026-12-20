.pragma library

// "It does not come" — and "it does not go" — told by state, never by a clock (.claude/rules/core.md §非同期・並行
// テスト「もう起きない」): a wait of so many milliseconds cannot tell a machine that stopped from one that is late, and
// under load it passes on either. What a test reads instead is the turn the work already handed to the event loop
// having passed, and then that nothing counts a time that would move the state on.

/// The calls put off before this one have had their turn: `Qt.callLater` runs its queue in order, so a call queued
/// now runs after every one queued before it — what an input reached, a turn later (`TurnLater`, `TipAsk.leadDue`).
function passed(test) {
    let turned = false
    Qt.callLater(() => turned = true)
    test.tryVerify(() => turned, undefined, "the turn after the calls put off has passed")
}

/// The hover seats still deciding once the calls put off before now have run (`Hovers.deciding`): empty, nothing hover
/// puts out — a card, a list, an open row, a tip — comes or goes by itself from here, as a rest and a beat are the only
/// clocks they wait on. Two things it does not answer for: the hover Qt hands out on a frame — after the scene moved
/// under a still hand (a scroll, rows moved or rewritten, a popup come or gone), the caller waits first for the hand to
/// be heard where it is now (the row that came under it lit, `HandWatch.known`), or for a frame it asked for
/// (`window.update()`, then `waitForRendering`) — and a frozen seat, whose thaw decides again (`HoverSeat.frozen`).
/// `hovers` is the `Hovers` singleton, which this library cannot import; the caller compares, so a failure names the
/// caller's line.
function deciding(test, hovers) {
    passed(test)
    return hovers.deciding()
}
