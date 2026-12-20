import QtQuick
import platitude.ui.input

/// The press-count state machine every confirmed control shares (デザイン規約 §回数押し). The owner keeps its gestures and
/// its paint; this owns the count, the progress and the completion's phases.
///
/// A press counts the moment it lands, so quick presses go through (user decision — ask before changing): no wait
/// after the first — a control that needs a pause feels like click, mode switch, double-click, and the quick second
/// press is swallowed. Counted on the input side, never waiting for the paint. `AbstractButton` delivers a fast second
/// press as a press and adds the double-click on another path (`qquickabstractbutton.cpp` `handlePress` /
/// `mouseDoubleClickEvent`), so every part counts one per press. The count goes back to zero when the hand leaves the
/// control ([`leave`]: the pointer moving off between presses; a press carried off held down — and back on —, judged
/// on every move the window was dealt against the part as it stood when pressed, [`moved`]; a finger lifted between
/// its taps has not left, [`hoverEnded`]) or after `holdResetMs` with no press (`idle`), both sliding the fill back
/// over `holdBackMs`, and at once when focus leaves a keyboard count ([`focusLost`]). The first press fixes the count
/// and the target; the last locks.
///
/// `holdResetMs` is the time between two presses as the hand made them (`InputTimes`), not as the window deals them: a
/// frozen window deals presses made far apart together, before the idle timer's turn, and they would press a delete
/// through. A hand's press made that long after the press counted before it, or longer, starts over ([`startsOver`]) —
/// the deadline renewed by every press counted, whichever device made each: the window system stamps them all on one
/// clock —, and so does one whose time cannot be compared with that press's (either has none): nothing says the count
/// before it still holds. So does one made after the hand pressed a pointer anywhere else: a tap elsewhere is a finger
/// leaving, which no hover tells, and a click elsewhere is the keys' count given up. A key pressed between is no press
/// elsewhere — a modifier held for nothing, a key the control does not take —, and one that moves the focus gives a
/// keyboard count up as the focus leaves ([`focusLost`]). One dealt after the idle timer has given
/// the count up is a first press however soon after the last it was made: a count given up on, its fill slid back, is
/// not brought back. The idle timer slides the fill back on its own, and alone times `runOut`'s presses and a handler
/// called with nothing dealt, which no hand made.
///
/// The fill stops part way at each press: full at the first, it reads as "did it run?". At the last it fills, takes
/// the tone's dimmed step at once ([`dimmed`] — the work is running), holds `holdFloorMs` so the full fill is seen, and
/// past the floor the owner turns the ring in the mark's seat while its work is out ([`loading`]); then zero at once.
///
/// What runs is decided at the last press and runs there ([`finished`]). An answer arriving during the floor (not
/// merged, refused), a swapped target or a closed menu does not change it: answered after the floor, a consent to a
/// plain delete would run as a forced one, and a card reopened on another target would take the old confirmation.
/// Owners take one of three shapes. One that waits on its own work (a toolbar button, an exit card's row) runs it under
/// the full fill and turns to the ring past the floor; the diff's `Discard hunk` does not wait — it settles at the
/// floor and the hunk goes with the diff's reread. One whose leaving is all that waits (a menu row's menu closing, the
/// ask bar's pill going up) leaves at [`landed`]; the work runs behind and its progress is said where it lands (graph,
/// left menu, log). One whose answer takes it off the screen at once (the settings avatar's `Remove`, the plan's
/// `Discard` and run) accepts at the last press — its content fixed there, and through the floor it takes no edit, swap
/// or other button — and gives that content once at [`landed`]. It calls the answer off only when the target expired
/// (the plan closed: the tip moved, an operation started, the tab moved to another worktree; the person's picture
/// changed or went), never because the control went unpressable or busy, which the operation itself mostly causes; an
/// expired answer neither comes back nor lands on another target.
QtObject {
    id: drive

    /// How many presses confirm. Zero disarms the control; every entry point checks it, so owners drive this
    /// unconditionally.
    property int holdPresses: 0
    /// Presses counted in the gesture under way.
    property int count: 0
    /// The fill and the mark, 0 to 1: a step of `1 / presses` per press, 1 once the last press lands.
    property real progress: 0
    /// The last press landed: the answer. **Every owner acts here**, while the gesture's latches still hold — what runs
    /// is what was pressed for, whatever has moved since. Nothing answering it may take the control away: an owner
    /// whose answer would (its row leaving the list) keeps the answer here and gives it at [`landed`].
    signal finished()
    /// The floor after the last press has passed (or, automated, right after [`finished`]): the full fill has been
    /// seen. Owners let go here — a menu closes, a question goes back up — and **decide nothing**: the latches are
    /// already released, so anything read now may belong to whatever replaced the gesture's target.
    signal landed()

    /// A hand or a key is down on the control ([`downs`]).
    readonly property bool pressed: drive.downs.length > 0
    /// The last press has landed: the control is full and takes no more presses until it settles.
    property bool done: false
    /// Full after the last press: the fill steps down to the tone's dimmed step — the work is running.
    readonly property bool dimmed: drive.done && drive.progress >= 1
    /// The owner's work is still out (`ActionButton.busy`). Past the floor the full fill waits on it.
    property bool waiting: false
    /// The floor has passed since the last press.
    property bool floorPassed: false
    /// Past the floor and still waiting: the owner turns the ring in the mark's seat.
    readonly property bool loading: drive.done && drive.floorPassed && drive.waiting
    /// Before the floor: the full fill has to be seen, so nothing blanks it.
    readonly property bool settling: drive.done && !drive.floorPassed

    /// A gesture is under way — a hand down (a plain press too), presses counted, the fill moving, or the completion
    /// still on screen. The latches below hold through all of it.
    readonly property bool gesturing: drive.pressed || drive.count > 0 || drive.progress > 0 || drive.done

    /// The count the gesture under way was given; the live `holdPresses` between gestures. Owners whose wording or
    /// frame follows the same condition read this too (rules-refs/app-ui.md「回数押しか否かは最初の押下で確定する」).
    property int armedPresses: drive.holdPresses
    readonly property Binding arm: Binding {
        target: drive
        property: "armedPresses"
        value: drive.holdPresses
        when: !drive.gesturing
        restoreMode: Binding.RestoreNone
    }
    /// What the presses are aimed at besides their count (tab, branch, destination, list row). A control whose target
    /// can be swapped out between presses must set it, or the last press fires at the new target. Empty: nothing can
    /// re-point this control — or, on one that sets it, what it points at is not read yet.
    property string premise: ""
    property string armedPremise: drive.premise
    readonly property Binding armTarget: Binding {
        target: drive
        property: "armedPremise"
        value: drive.premise
        when: !drive.gesturing
        restoreMode: Binding.RestoreNone
    }
    /// The count or the premise moved before the last press: the presses so far are dropped, and a release still under
    /// the hand answers nothing (owners read this before treating a release as a plain click). Latched until the next
    /// [`begin`]: compared with the live values instead, a target that went and came back would revive the gesture.
    /// What decides `holdPresses` moves in the background (a fetch's answer, the reach walk, git's refusal), so read
    /// between presses it would change the presses' meaning half way (`tst_holdlatch`).
    property bool stale: false
    onHoldPressesChanged: drive.noteSpoiled()
    onPremiseChanged: drive.noteSpoiled()
    function noteSpoiled() {
        if (drive.done)
            return
        // A part of the change that dropped the presses: whole a turn after the last of them.
        if (drive.spoiled && !drive.spoilSettled)
            spoilSettle.restart()
        if (!drive.gesturing) {
            // Pointed elsewhere with nothing pressed — another tab's push, a pooled row taken for another: what was
            // told was about where it pointed. Not by what the drop's own change still brings ([`spoilSettled`]).
            if (drive.spoiled && drive.spoilSettled)
                drive.unspoil()
            return
        }
        if (drive.holdPresses !== drive.armedPresses || drive.premise !== drive.armedPremise) {
            // Said only where presses were under way — counted, or a plain press still down — and not dropped yet: a
            // fill sliding back after the hand left or the count lapsed was given up on, and a hand still down on
            // presses already dropped has lost nothing more.
            const pressedFor = drive.count > 0 || (drive.pressed && drive.armedPresses <= 0 && !drive.stale)
            drive.stale = true
            // Told before the presses go: an owner that builds this driver only while a gesture is under way keeps it
            // for the telling (`AppMenuItem.holdSeat`), and the gesture ends with the drop.
            if (pressedFor) {
                drive.spoilPointed = drive.armedPremise !== ""
                drive.spoil(drive.progress)
            }
            drive.drop()
        }
    }

    /// The presses under way were dropped because what they would do changed under them ([`noteSpoiled`]), and every
    /// owner says so (デザイン規約 §回数押し「押している間に的が変わったら」 — `ActionButton`, `AskBar`'s pill,
    /// `OpExitRow`, `AppMenuItem`): the control shakes ([`spoilShift`]), red pushes its fill back from the right
    /// ([`spoilSweep`]), its tip opens at once with `Words.pressesCancelled` over its own sentence (`TipAsk.lead`)
    /// and a `!` stands off the end of its words. The next press starts its count at once, its fill coming in where
    /// the red was ([`stopSpoilRun`]); the line and the mark stay — a hand that bounces would take them before they
    /// were read — until presses go through ([`complete`], or a plain press: [`press`]), the control is pointed
    /// elsewhere with nothing pressed ([`noteSpoiled`]) or goes off screen (a menu closing, a question going up: the
    /// owner's [`unspoil`]), or for as long as a tooltip stays up to be read (`tipReadMs`), counted again from each
    /// drop. Presses given up on (the hand or the focus leaving, the idle reset) slide back unsaid: the person knows
    /// why.
    property bool spoiled: false
    /// The change that dropped the presses has landed whole: a turn has passed since the last of its parts, and what
    /// the control points at now is read. Presses dropped off a target onto none (`premise` gone empty) wait for what
    /// comes in with a read behind the change — a branch switched outside is HEAD's report first, and where its push
    /// goes with the status after (`BandPushButton`).
    property bool spoilSettled: false
    /// The presses dropped were aimed at something by name ([`premise`]).
    property bool spoilPointed: false
    /// How long ago the presses were dropped, while the drop's motion runs; -1 at rest. The shake, the red and the fill
    /// it pushes back are all read off this one clock: a driver stands in every confirmed row of a card.
    property real spoiledMs: -1
    /// The fill the dropped presses had reached, 0 to 1.
    property real spoilReached: 0
    /// That fill, standing while the red comes over it in one press's step (`HoldFill.kept`).
    readonly property real spoilKept:
        drive.spoiledMs >= 0 && drive.spoiledMs < Metrics.holdStepMs ? drive.spoilReached : 0
    /// How far the red has come from the right, 0 to 1 — over the whole control in one press's step, as a press's
    /// fill steps (`OutCubic`) — and how strongly it is drawn: held, then faded (`InQuad`), for the longest ruled
    /// length each (`animLongMs`), the step counted in the hold (`HoldFill.sweep`).
    readonly property real spoilSweep:
        drive.spoiledMs < 0 ? 0 : 1 - Math.pow(1 - Math.min(1, drive.spoiledMs / Metrics.holdStepMs), 3)
    readonly property real spoilSweepFade:
        drive.spoiledMs < 0 ? 0
        : 1 - Math.pow(Math.max(0, drive.spoiledMs - Metrics.animLongMs) / Metrics.animLongMs, 2)
    /// The red, or the fill it pushes back, is on the control: words and marks over it lift as over the presses' own.
    readonly property bool spoilPainted: drive.spoilKept > 0 || (drive.spoilSweep > 0 && drive.spoilSweepFade > 0)
    /// The shake's sideways shift, which the owner moves the control by: JetBrains' `DialogEarthquakeShaker`'s sine,
    /// `(int)(Math.sin(angle) * 10)` (`Metrics.shakeReach`), timed by a press's step — two whole turns over
    /// `holdStepMs`, so it is back at rest just as the red has come over the control (user decision — ask before
    /// changing).
    readonly property int spoilShift: drive.spoiledMs < 0 || drive.spoiledMs >= Metrics.holdStepMs ? 0
        : Math.trunc(Math.sin(drive.spoiledMs / Metrics.holdStepMs * 4 * Math.PI) * Metrics.shakeReach)
    function spoil(reached) {
        drive.spoiled = true
        drive.spoilSettled = false
        spoilSettle.restart()
        spoilTold.restart()
        drive.spoilReached = reached
        // Set here, not left to the animation's first tick: the red is on the control from this press's frame.
        drive.spoiledMs = 0
        spoilRun.restart()
    }
    /// The shake and the red stop where they are: a press after a drop is answered by its own fill.
    function stopSpoilRun() {
        spoilRun.stop()
        drive.spoiledMs = -1
    }
    /// The drop is no longer told: presses went through, the control points elsewhere, or its time is up. `spoiled`
    /// goes last, and nothing touches the driver after it: an owner that keeps the driver for the telling lets it go
    /// there (`AppMenuItem.holdSeat`).
    function unspoil() {
        spoilTold.stop()
        drive.stopSpoilRun()
        drive.spoiled = false
    }
    /// The presses so far go, and the fill with them; a hand still down keeps the latches until it lets go, so its
    /// release is judged against the gesture it began.
    function drop() {
        drive.count = 0
        idle.stop()
        step.stop()
        back.stop()
        drive.progress = 0
    }
    /// Focus left: a key still down is let go where the focus went, whoever counts — on a plain control too —, and a
    /// count the keys made goes, being their gesture's. A pointer's count stays (it leaves with the pointer —
    /// [`leave`]), and so does a pointer still down.
    function focusLost() {
        const keyed = drive.byKey && !drive.done && drive.gesturing
        drive.keepDowns(down => !down.key)
        if (!keyed)
            return
        drive.stale = true
        drive.drop()
    }
    property bool byKey: false
    /// Set by [`runOut`]: the gesture had no hand behind it, and its floor is not waited out.
    property bool automated: false
    /// The press counted last, as it was dealt (`InputTimes.pressed`): what the next press's time is measured from.
    property var lastPress: InputTimes.unknown
    /// The presses down on the control, each until it is let go: `made`, the press as dealt (`InputTimes.pressed`);
    /// `key`, whether a key made it — the input dealt says, a key's press a button answers with its own `pressed`
    /// included; with nothing dealt, whether the owner named no part —; `on`, for a pointer's, the part it landed on
    /// as that stood then (`InputTimes.standing`) — what its way is measured against ([`moved`]) —, null once it was
    /// found to have left the control, and for a key's. **One per press**, a pointer's and a key's down at once
    /// included, a held key's repeats being its first press's: a press ends at its own release, never another's, and
    /// one press's leaving counts once.
    property var downs: []

    /// A press landed (a pointer's or a key's), read inside the delivery of that press: count it. Presses after the
    /// last one are dropped until the control settles — the last press locks it. `area` is the part a pointer pressed,
    /// none for a key. A pointer still down that went off the control left it before this press landed: its count goes
    /// first, and this press does not add to it ([`moved`]).
    function begin(area) {
        const made = InputTimes.pressed()
        drive.moved()
        const key = InputTimes.heard(made) ? made.kind === InputTimes.keyDown : area === undefined
        if (!InputTimes.heard(made) || !drive.downs.some(down => InputTimes.ofPress(made, down.made)))
            drive.downs = drive.downs.concat([{ "made": made, "key": key,
                                                "on": key || area === undefined ? null : InputTimes.standing(area) }])
        drive.press(made)
    }
    /// Whether the hand's press `made` starts the count over rather than adding to it: it cannot be shown to come
    /// inside `holdResetMs` of the press counted before it — made that long after it or longer, whether or not the
    /// idle timer's turn has come, or either of the two with no time to compare —, or the hand pressed a pointer
    /// elsewhere between the two. A press no hand made (`runOut`'s, a handler called with nothing dealt): no — the
    /// idle timer decides.
    function startsOver(made) {
        if (!InputTimes.heard(made))
            return false
        const since = InputTimes.apart(drive.lastPress, made)
        return since === undefined || since >= Metrics.holdResetMs || InputTimes.pressedBetween(drive.lastPress, made)
    }
    /// One press counted. `made` is the press as dealt (`InputTimes.pressed`); none — `runOut`'s presses, which no
    /// hand made — is timed by the idle timer alone.
    function press(made) {
        if (drive.done)
            return
        const heard = made === undefined ? InputTimes.unknown : made
        // Given up on as the idle timer gives a count up (`cancel`): this press starts over.
        if (drive.count > 0 && drive.startsOver(heard))
            drive.cancel()
        drive.lastPress = heard
        if (drive.count === 0) {
            drive.stale = false
            drive.byKey = false
            drive.stopSpoilRun()
        }
        if (drive.armedPresses <= 0) {
            // A plain press is the try itself, answered at its release: the drop before it is over.
            drive.unspoil()
            return
        }
        drive.count += 1
        back.stop()
        if (drive.count >= drive.armedPresses) {
            drive.complete()
            return
        }
        idle.restart()
        step.to = drive.count / drive.armedPresses
        step.duration = Metrics.holdStepMs
        step.restart()
    }
    /// The last press. **Nothing here touches the driver after its last signal**: a `landed` answer can take the
    /// control away with it (a list row's delegate going with the entry it removed).
    function complete() {
        drive.done = true
        idle.stop()
        const fire = !drive.stale
        // Pressed through: the try a drop asked for is made. How it goes is the owner's to say (`ActionButton.alert`).
        if (fire)
            drive.unspoil()
        if (drive.automated) {
            // Settled first: nothing is left to do after the signals. The run is synchronous, so nothing the latches
            // held can have moved before `finished` reads it.
            drive.settle()
            if (fire)
                drive.finished()
            drive.landed()
            return
        }
        step.to = 1
        // The last step is the quicker half: the full fill and its dimmed step are what this press is answered with.
        step.duration = Metrics.holdStepMs / 2
        step.restart()
        floor.restart()
        if (fire)
            drive.finished()
    }
    /// The hand moved, or the part heard of it — a move, its hover ending, its own press state going —, or a press
    /// lands or ends: every pointer's press still down is judged on its way so far, against the part it landed on as
    /// that stood then (`InputTimes.strayed`), and one that went off it has left the control ([`leave`]), once. Every
    /// move the window was dealt counts: a finger carried off and back inside one frame reaches no part as having left,
    /// since Qt Quick merges the moves the window is dealt between two frames into one, and a press that went off is
    /// found so however the frames fell, by its next move, its release or the next press. Measured where the part stood
    /// as it was pressed, a part laid out anew under a still hand — a bar coming down — is not left by it, whether the
    /// frame that laid it out fell before the hand's next move or after.
    function moved() {
        let left = false
        const downs = drive.downs.map(down => {
            if (down.on === null || !InputTimes.strayed(down.made, down.on))
                return down
            left = true
            return { "made": down.made, "key": false, "on": null }
        })
        if (!left)
            return
        drive.downs = downs
        drive.leave()
    }
    /// A pointer let go, or its press taken away: the press is judged on its way ([`moved`]) and is no longer down
    /// ([`letGo`]). Presses are counted as they land, so nothing else is done here. A button says the release of its
    /// own key by the same signal (`released`): the input dealt tells the two apart.
    function letUp() {
        drive.letGo(InputTimes.dealt().kind === InputTimes.keyUp)
    }
    /// A press of a pointer's (`key` false) or a key's let go: the presses down are judged on their ways first, and
    /// the one the input being dealt ends (`InputTimes.ofPress`) is no longer down — with no input of its own to say
    /// which (a grab taken away, a run's), every press of that kind, and every press no window was dealt.
    function letGo(key) {
        drive.moved()
        const now = InputTimes.dealt()
        const own = drive.downs.findIndex(down => InputTimes.ofPress(now, down.made))
        drive.keepDowns((down, at) => own >= 0 ? at !== own : down.key !== key && InputTimes.heard(down.made))
    }
    /// The presses down go but for the ones `keep` answers for. Written only where one goes: the last one let go can
    /// bring, inside `pressed`'s own change, what takes the control's presses and its focus away (a report that waited
    /// for the answer to be over, `AskBar.answering`), and a write of `downs` there is a binding loop.
    function keepDowns(keep) {
        const kept = drive.downs.filter(keep)
        if (kept.length < drive.downs.length)
            drive.downs = kept
    }
    /// The pointer left the control part way: the count goes back to zero.
    function leave() {
        if (drive.done || drive.count === 0)
            return
        drive.cancel()
    }
    /// The control's hover of the hand ended — an owner hears the hand going by its hover (`hovered`, a `MouseArea`'s
    /// `exited`). A finger hovers by its contact, and Qt Quick ends that hover inside the lift's own delivery
    /// (`InputTimes.dealt().lifts`): a tap over, the finger gone from no control — the count stands for the next tap.
    /// With a pointer's press down, the press's way says whether the hand left ([`moved`]): a hover ending under a
    /// still hand — the part laid out anew — is no leaving. Any other end is the hand leaving ([`leave`]).
    function hoverEnded() {
        if (InputTimes.dealt().lifts)
            return
        if (drive.downs.some(down => !down.key)) {
            drive.moved()
            return
        }
        drive.leave()
    }
    /// Back to zero with the fill sliding back — the answer a gesture given up on gets.
    function cancel() {
        drive.count = 0
        idle.stop()
        step.stop()
        if (drive.progress > 0)
            back.restart()
    }
    /// Called off with nothing to slide back for (whatever was pressed has gone). A completion is left alone while its
    /// floor runs or its work is out — the control going deaf under its own work is what the full fill is there for.
    function blank() {
        drive.keepDowns(() => false)
        if (drive.settling || (drive.done && drive.waiting))
            return
        drive.settle()
    }
    /// The completion is over: back to rest at once — the work has gone out, and nothing is left to say.
    function settle() {
        drive.count = 0
        drive.done = false
        drive.floorPassed = false
        drive.automated = false
        idle.stop()
        floor.stop()
        step.stop()
        back.stop()
        drive.progress = 0
    }
    onWaitingChanged: if (drive.done && drive.floorPassed && !drive.waiting) drive.settle()
    /// Automation: the whole gesture at once, with no hand behind it and no floor waited out — `finished` and
    /// `landed` are both out before it returns, so a verb that compares a count across the write counts before
    /// calling it (`avatar-remove`).
    function runOut() {
        if (drive.done || drive.holdPresses <= 0)
            return
        drive.automated = true
        // Counted up front, and nothing after the loop: the last press settles the control and may take it away.
        const left = (drive.count === 0 ? drive.holdPresses : drive.armedPresses) - drive.count
        for (let i = 0; i < left; i++)
            drive.press()
    }
    /// The keys that stand in for the press (デザイン規約 §回数押し).
    function holdKey(key) {
        return key === Qt.Key_Space || key === Qt.Key_Return || key === Qt.Key_Enter
    }
    /// One of those keys, arriving fresh. Owners with their own answer for the same key ask this too.
    function ownsKey(event) {
        return !event.isAutoRepeat && drive.holdKey(event.key)
    }
    /// One of those keys held down and repeating, on a control whose presses are counted — or were, for the gesture
    /// under way: taken and dropped, its press and its release alike (a held key repeats its press on every platform,
    /// and on some sends a release ahead of each repeat). Counted, one key held would press the control through; let
    /// through, the control under the count reads it as a press of its own — `AbstractButton` says `pressed` at each,
    /// which the owner counts; a `MenuItem` runs on its release, past the count.
    function repeatTaken(event) {
        if (!event.isAutoRepeat || !drive.holdKey(event.key) || (drive.holdPresses <= 0 && drive.armedPresses <= 0))
            return false
        event.accepted = true
        return true
    }
    /// A press from the keyboard, taking the event when the control is armed and the key is its own, a repeat of it
    /// taken and dropped ([`repeatTaken`]); answers whether it took it. Accepting it keeps `AbstractButton` from
    /// reading Space as a press too, which would count it twice.
    function pressKey(event) {
        if (drive.repeatTaken(event))
            return true
        if (drive.holdPresses <= 0 || !drive.ownsKey(event))
            return false
        drive.begin()
        // This key's press began the count — fresh, or after the presses before it lapsed: the count is the keyboard's.
        if (drive.count === 1 && !drive.done)
            drive.byKey = true
        event.accepted = true
        return true
    }
    /// Whether a key that went down on the control is down still — asked as a key comes up, before [`releaseKey`] ends
    /// its press. A release with none down is of a key that went down somewhere else, the focus having come here with
    /// it held: no press of this control's. Qt's buttons ask the same of their own `pressed`; a control that answers a
    /// plain key itself asks here, having told its press by [`begin`] as it tells its mouse's (`AskBar`'s pill).
    function keyHeld() {
        return drive.downs.some(down => down.key)
    }
    /// The release: the key's press ends ([`letGo`]), and — judged against [`armedPresses`] as it stood with the key
    /// down — a key taken at the press is answered here whatever changed since, or the control underneath reads it as a
    /// plain click. A plain control answers its own, and the press ends here all the same: Qt's buttons say nothing of
    /// a key let go after a pointer pressed with it was (`QQuickAbstractButton::keyReleaseEvent`).
    function releaseKey(event) {
        if (drive.repeatTaken(event))
            return true
        if (!drive.ownsKey(event))
            return false
        const counted = drive.armedPresses > 0
        drive.letGo(true)
        if (counted)
            event.accepted = true
        return counted
    }

    readonly property NumberAnimation step: NumberAnimation {
        target: drive
        property: "progress"
        easing.type: Easing.OutCubic
    }
    readonly property NumberAnimation back: NumberAnimation {
        target: drive
        property: "progress"
        to: 0
        duration: Metrics.holdBackMs
        easing.type: Easing.OutCubic
    }
    /// No press for this long: the count goes back to zero.
    readonly property Timer idle: Timer {
        interval: Metrics.holdResetMs
        onTriggered: drive.cancel()
    }
    readonly property TurnLater spoilSettle: TurnLater {
        onTriggered: drive.spoilSettled = drive.premise !== "" || !drive.spoilPointed
    }
    readonly property Timer spoilTold: Timer {
        interval: Metrics.tipReadMs
        onTriggered: drive.spoiled = false
    }
    readonly property NumberAnimation spoilRun: NumberAnimation {
        target: drive
        property: "spoiledMs"
        from: 0
        to: 2 * Metrics.animLongMs
        duration: 2 * Metrics.animLongMs
        onFinished: drive.spoiledMs = -1
    }
    /// The full fill stays this long after the last press, whatever the work does.
    readonly property Timer floor: Timer {
        interval: Metrics.holdFloorMs
        // Settled before it says so, and nothing after: the answer may take the control away (`complete`).
        onTriggered: {
            drive.floorPassed = true
            if (!drive.waiting)
                drive.settle()
            drive.landed()
        }
    }
}
