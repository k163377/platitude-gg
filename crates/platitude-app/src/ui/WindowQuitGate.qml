import QtQuick
import platitude
import platitude.ui

// The close that arrived while git was still writing, and the wait that makes good on it: `onClosing` asks the gate,
// the gate vetoes and stands the dialog up, the dialog takes itself down when the queue settles (`GitWaitDialog`),
// and the gate closes the window.
//
// The app has one close gate (user decision — ask before changing: asked writes run to completion, local or over the
// network; one failing keeps the window, and its page says why; the person can walk away from the close, the window
// staying and the writes running on, or discard them and go at once). Each git command a network one runs still stops
// at its time budget (`remote::DEFAULT_NETWORK_TIMEOUT`).
// The ☰'s Exit and the band's ✕ both go `TopBar.closeRequested` → `root.close()`, and a stop from outside (a
// launcher's console on Windows, `app_backend/console.rs`; a signal elsewhere, `app_backend/signals.rs`) goes
// `AppBackend.exitRequested` → `root.close()`, so every way out reaches `Main.onClosing`, which asks
// `AppBackend.readyToQuit()` (= `Hub::writes_settled`: the open tabs' `asked_writes_pending`, the `parked_writes`
// closed tabs left behind and the settings screen's saves, `hub::saves`). A write counts until git has answered it, not
// through the reads behind it (user decision): those stop with the close, so a graph walk git says nothing in holds no
// window open (`session::write::git_answered`). A failure is a rise in `AppBackend.writesFailed()` across the wait
// (`Hub::writes_failed`), and the discard gives up every write still out (`Hub::abandon_writes`). The gate, the
// dialog and the yield are this one part. The harness's `Qt.quit()` comes through close as well: an automated run is
// let through only after `finishAutoAct` (`yields`), and writes after that are guarded by the `take_write_join` join in
// `Hub::shutdown`. `readyToQuit` and `writesFailed` are slots that read hidden state, the recorded exception: only
// events and timers call them. A qproperty cannot work — a write a closed tab left behind has no drain to notify it.
// Headless: `quit-waits` / `quit-locked` / `walk-silent-quit` / `git-wait quit:refused` / `git-wait quit:cancel`; the
// discard's close is no run's (the window would go before its picture).
//
// The user must `anchors.fill` it over the window: the dialog sizes off its parent (the `WindowDialogSeat` trap).
Item {
    id: gate

    /// The window whose close this gates — `close()` is re-entered when the wait is over, and passes then.
    property var window
    /// Set by a finished headless run (`Main.finishAutoAct`): its shots are saved and `Hub::shutdown` waits the
    /// write out. Spent by the close it lets through, so a process that outlives its run gets its gate back.
    property bool yields: false
    /// The harness's door to the dialog (`WindowAutoActDriver`): null until a close is first turned away, or up front
    /// with [`keepBuilt`].
    readonly property var dialog: dialogSeat.item
    /// The dialog built up front, for a caller that reads it before a close (the harness, `WindowHarness`). False in
    /// every window a person opens: a close that waits is rare, so the dialog is built by the first veto
    /// (rules-refs/app-ui.md「窓が黙って実体化するダイアログは Loader の後ろに置く」).
    property bool keepBuilt: false
    /// The failures counted as the close was turned away: a rise past it is one of the writes waited for failing.
    property int failedAtVeto: 0
    /// The discard was pressed through: the close it makes is let through, writes or not. Spent by that close.
    property bool discarding: false

    function yieldToRun() {
        gate.yields = true
    }

    /// From the window's `onClosing`. Every way out arrives here — ✕, the ☰'s Exit, and even the harness's
    /// `Qt.quit()`, which this runner routes through close.
    function gateClose(close) {
        if (gate.yields) {
            gate.yields = false
            return
        }
        if (gate.discarding) {
            gate.discarding = false
            return
        }
        if (AppBackend.readyToQuit())
            return
        close.accepted = false
        // The build is synchronous, so the dialog is there on the next line.
        dialogSeat.active = true
        // A close turned away while the dialog is up keeps the count it started from.
        if (!dialogSeat.item.opened)
            gate.failedAtVeto = AppBackend.writesFailed()
        dialogSeat.item.noteVeto()
        dialogSeat.item.open()
    }

    /// The dialog's question: a failure first — git answering the last write with a refusal settles the wait too.
    function waited() {
        if (AppBackend.writesFailed() > gate.failedAtVeto)
            return "failed"
        return AppBackend.readyToQuit() ? "done" : "waiting"
    }

    Loader {
        id: dialogSeat
        anchors.fill: parent
        active: gate.keepBuilt
        sourceComponent: GitWaitDialog {
            purpose: "quit"
            check: gate.waited
            onSettled: gate.window.close()
            onDiscarded: {
                AppBackend.abandonWrites()
                gate.discarding = true
                gate.window.close()
            }
        }
    }
}
