pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui.input
import platitude.ui.still

/// The whole of the window's harness in one part, loaded by name through `HarnessSeat`. Everything the verbs and the
/// measurements act on is handed over here, since a file of its own cannot see `Main.qml`'s ids; the window's calls
/// in — `begin`, `claimPageAct`, `finish` — are forwarded from here.
Item {
    id: harness

    anchors.fill: parent

    /// Automation-only exposures, as `GraphPane.view` is (rules-refs/app-ui.md).
    required property var window
    required property var tabsModel
    required property var pageRepeater
    required property var topBar
    required property var chrome
    required property var mainUi
    required property var gate
    /// The window's edge, drawn outside `mainUi` — the scene picture lays it over the body (`WindowShotMirrors`).
    required property var windowEdge
    required property var windowShape
    required property var windowTip
    required property var folderDialog
    /// The seats the window's dialogs are built in, only once asked for — this file asks ([`screensUp`]).
    required property var identityGate
    required property var dialogSeat
    required property var quitGate
    required property var leaveGate

    /// The tab in front — the one seat that moves, so the window keeps writing it (`Main.qml`'s `Binding`).
    property var page: null

    /// The screens have been asked for, so the verbs that read them may be built. Two phases, because the order two
    /// siblings finish building in is Qt's; both end inside the window's own completion handler (`HarnessSeat`).
    property bool screensUp: false
    /// The window said the verbs may start, and whether they have (`begin`). One way: verbs open tabs of their own,
    /// and a gate that closed again would take the running verb down.
    property bool beginAsked: false
    property bool begun: false
    /// Whether the window's blank page has stood in this run (`window-floor`'s `blank=`). Noted from before the strip
    /// starts: one built while a tab is on its way is taken down under that tab's page a turn later
    /// (`WindowBody.blankDue`).
    property bool blankStood: false
    function noteBlankPage() {
        const page = harness.window.floorPage
        if (page !== null && page.index === -1)
            harness.blankStood = true
    }
    readonly property var cloneModel: harness.dialogSeat.cloneModel
    readonly property var cloneDialog: harness.dialogSeat.cloneDialog
    readonly property var settingsDialog: harness.dialogSeat.settingsDialog
    readonly property var openFailedDialog: harness.dialogSeat.openFailedDialog
    readonly property var identityDialog: harness.identityGate.dialog
    readonly property var quitWaitDialog: harness.quitGate.dialog
    readonly property var leaveWaitDialog: harness.leaveGate.dialog

    Component.onCompleted: {
        harness.noteBlankPage()
        // Only for a verb or the identity hook, which read a dialog before it opens (`WindowDialogSeat`).
        const readsFirst = Harness.autoAct !== "" || Harness.autoIdentity !== ""
        harness.dialogSeat.keepBuilt = readsFirst
        harness.identityGate.keepBuilt = readsFirst
        harness.quitGate.keepBuilt = readsFirst
        harness.leaveGate.keepBuilt = readsFirst
        // The band's cards too, as the page's menus are (`PageHarness`): a verb's window has every card built, whatever
        // it opens first. Their readings answer for a card never built as well (`TopBar.standDoor` …).
        harness.topBar.keepBuilt = Harness.autoAct !== ""
        // The offscreen platform reports an 800x800 screen, which would cut every picture down to fit.
        harness.windowShape.keepSavedSize = Harness.automated
        // A run has no hand, yet the offscreen cursor rests on the window's top-left cell and cannot be taken back
        // (rules-refs/app-ui.md「ヘッドレスの窓には手が乗っている」).
        Hand.away = Harness.automated
        // A turning ring photographs differently every time.
        Motion.stilled = Harness.shotDir !== ""
        // The window whose polish passes the waits on a layout stand on (`Awaited.polishes`) and whose frames the
        // pictures wait out, and the route every completion takes (`CompletionRoute`).
        Awaited.window = harness.window
        Awaited.route = completionRoute
        harness.screensUp = true
    }

    // A tip that opens beside the hand is told where a run's would be: a quarter across the target, so the picture
    // says which of the two the seat was read from.
    Binding {
        target: harness.windowTip
        property: "handAcross"
        value: Harness.autoAct !== "" ? 0.25 : -1
    }
    // A seeded write can land while the shot is still grabbing the wait, and the dialog's own close would take the
    // window and the PNGs down (`finishAutoAct` ends the run alone). `git-wait` is the run whose subject is the
    // dialog's answer: its write fails, which leaves the window up.
    Binding {
        target: harness.quitWaitDialog
        property: "selfCloses"
        value: Harness.autoAct === "" || Harness.autoAct === "git-wait"
    }
    // _PGG_AUTO_OPEN: ';'-separated repositories are the tabs, opened in order.
    Connections {
        target: harness.window
        function onStartingTabs() {
            if (Harness.autoOpen === "")
                return
            harness.window.tabsClaimed = true
            const paths = Harness.autoOpen.split(";")
            for (let i = 0; i < paths.length; i++) {
                if (paths[i] !== "")
                    harness.tabsModel.openRepositoryPath(paths[i])
            }
        }
        function onFloorPageChanged() {
            harness.noteBlankPage()
        }
    }

    /// The window is up: the verbs may start, and the shot clock with them — once the strip holds every folder the
    /// run named, since the tabs arrive over later frames (デザイン規約 §タブの所作). One gate for every window verb,
    /// so none has to remember it. The verbs are built here, not told to start: a `SampleTimer` runs off its own
    /// `running`.
    function begin() {
        harness.beginAsked = true
        harness.beginOnceTheStripStands()
    }
    /// The half of [`begin`] that runs when nothing is left to place — now, or on the answer that empties the
    /// queue (`TabsModel.opening`).
    function beginOnceTheStripStands() {
        if (harness.begun || !harness.beginAsked || harness.tabsModel.opening)
            return
        // `actsLoader` builds inside this write, so its item exists by the line below.
        harness.begun = true
        if (actsLoader.item)
            actsLoader.item.begin()
        shotDriver.begin()
    }
    Connections {
        target: harness.tabsModel
        function onOpeningChanged() {
            harness.beginOnceTheStripStands()
        }
    }
    /// One run has one owner of the page-level act (rules/app-ui.md §UI 自動化).
    function claimPageAct() {
        return shotDriver.claimPageAct()
    }

    /// Every completion's route (`Awaited.route`), over the page's reads: once it has read the report it completes
    /// through the window's door, so the quit gate yields to the run (`finish`).
    CompletionRoute {
        id: completionRoute
        owed: () => census.pageMissing()
        unsized: () => census.pageUnsized()
        onReadied: harness.window.finishAutoAct()
    }
    /// One run has one ending: the parts standing are walked in the completing turn (`WindowCensus.markCompletion`)
    /// and the completion said by name with what the page still owed (`Awaited.completed`); then the pictures wait
    /// for one swapped frame (`settle`) — the frame a view builds its rows in, and the frame a read landing in the
    /// completing turn would draw — so that what the completion left moving is in the picture, and the picture's walk
    /// against the completion's names it (`WindowCensus.reportAt`). The walk is not taken again: a run that
    /// completed on a moving scene fails, naming what moved, instead of settling into a state it never claimed.
    /// Reached once the route read the report (`onReadied`) — a breach's end reaches it the same way
    /// (`Awaited.endBroken`).
    function finish() {
        if (Harness.faultHoldAct)
            return
        if (Harness.autoAct === "") {
            shotDriver.finish()
            return
        }
        if (harness.settlingFrom >= 0 || census.atCompletion !== null)
            return
        census.markCompletion()
        Awaited.completed(Harness.autoAct, completionRoute.completing, completionRoute.owedAtRead,
                          completionRoute.witnessesRead)
        harness.settlingFrom = Awaited.frames
        harness.window.update()
        // What the completion stood on of the run's write in the log; records still held were waited on by nothing,
        // and come in now.
        if (Harness.faultHoldRecords) {
            harness.sayRecords()
            harness.letRecordsThrough("after-completion")
        }
    }
    /// The page's reads a picture waits out, never named by the verb. Each can be owed again after the completion's
    /// hold has passed it: `placing` (the view re-centring once its rows are laid out, `FrameLater`, the rows dashing
    /// to a row or the lanes to a node), `readings` (the pacer's reads of other worktrees), `records` (the command
    /// log's receipt for a write that settles after the completion: a fetch nobody pressed, or the run's own where its
    /// verb completes with the write still out — `arriving`) and `fetching` (`owedNow`).
    ///
    /// `records` is owed where the tab has heard of a settle and the log has not taken its receipt: the two travel on
    /// feeds of their own, and no contract of theirs rules that order out (`xtask::verify::records_check` forces it on
    /// a run's own write). A receipt that never comes holds the picture to the watchdog, which names it
    /// (`page missing=records`).
    ///
    /// `fault` is the read a check injects into a picture's readings under no name of the page's (`faultRead`),
    /// waited out while that check runs. A read injected under one of the page's own names is waited out only as the
    /// page's own is: `shot-check`'s cases of those names go red with the name out of this list.
    readonly property var ambientTerms: ["placing", "readings", "records", "fetching"]
                                        .concat(harness.faultRead === "fault" ? ["fault"] : [])
    /// What the page in front owes a picture, by name: its reads (`PageSettled.missing`), and `fetching` — a fetch,
    /// whoever asked for it, until what it left is in the models (`RepoTab.fetching`: the fetch button's ring, the
    /// counts, the clouds on the tags the remotes carry). Not a read the page settles on, since a verb no fetch
    /// concerns completes with the opening's or the interval's still out (`PageSettled.openingFetchIn` is for the
    /// others): it is the pictures' to wait for, or one run's could stand on the two sides of its answer.
    function owedNow() {
        const page = harness.window.curPage
        return census.pageMissing().concat(page !== null && page.pageTab.fetching ? ["fetching"] : [])
    }
    /// The frame the completion waits out, -1 while no completion is settling.
    property int settlingFrom: -1
    function settle() {
        if (Awaited.frames <= harness.settlingFrom)
            return
        // The frame swapped. The page may owe an ambient read again (the pacer's, the re-centring, a late receipt, a
        // fetch), which the picture waits out; anything else owed is the picture's to say (`WindowCensus.reportAt`).
        // Said as an observation's terms are: no picture is under way yet to say it, and the ceiling's `awaited` would
        // still read the completion's.
        const owed = harness.owedNow()
        const holds = harness.holdsPicture(owed)
        Awaited.note("pictures waiting=" + (holds ? owed.join(",") : "nothing"))
        if (holds) {
            harness.settlingFrom = Awaited.frames
            harness.window.update()
            return
        }
        harness.settlingFrom = -1
        shotDriver.finish()
    }
    /// Whether a picture waits for the page: an ambient read is owed, and nothing else the verb did not name
    /// (`Awaited.expects`). An ambient read the completion named in its `arriving` by name — not through `*` — is
    /// the verb's subject and photographed on its way: `walk-silent`'s `readings`, which the walk it holds never
    /// lets settle.
    function holdsPicture(owed) {
        const from = completionRoute.completing
        const named = from !== null ? from.arriving : []
        const waited = owed.filter(term => named.indexOf(term) < 0)
        return waited.some(term => harness.ambientTerms.indexOf(term) >= 0)
            && waited.every(term => harness.ambientTerms.indexOf(term) >= 0 || Awaited.expects(term))
    }
    /// The page as the shot driver reads it for a picture (`AutoShotDriver.pictureOwed`), and the one fault injected
    /// there: `_PGG_FAULT_OWED_AT_SHOT=<artifact>-<when>[-<read>]` has that picture's readings say a read is on its
    /// way at its first reading (`before`: the page not settled as the picture is called for) or at the reading its
    /// grab answers in (`during`: a read landing as the grab answers), and stands a mark in the content (`faultMark`)
    /// from the first reading until the one after the fault — the readings a careless driver's texture would be drawn
    /// in. The grab's reading is the one taken while the attempt is `grabbing` (`AutoShotDriver.Attempt.stage`), not a
    /// count: the page's own ambient reads can hold the attempt's settling for any number of readings first. The
    /// injected read comes first in what the reading owes, so the attempt's line starts with it (`waiting=fault` /
    /// `held=fault`) whatever else the page owes then. A saved picture with the mark is one the driver should have
    /// thrown away, and `cargo xtask shot-check` decodes the pictures for it (`xtask::verify::shot_check`). `shown`
    /// stands the mark and says no fault: the proof that the mark reaches a picture at all.
    readonly property string faultArtifact: Harness.faultOwedAtShot.split("-")[0]
    readonly property string faultWhen: Harness.faultOwedAtShot.split("-")[1] || ""
    /// The name the injected read goes by: empty with the knob unset; `fault` where the value names none — a name the
    /// page has none of, so the picture's wait for it is the check's own (`ambientTerms`); or the page's own read the
    /// value names third, which the picture waits out, or does not, exactly as it would the page's.
    readonly property string faultRead: Harness.faultOwedAtShot === "" ? ""
                                        : Harness.faultOwedAtShot.split("-")[2] || "fault"
    /// Where the injection stands for the faulted picture: `idle` before its first reading, `marked` from it, `owed`
    /// once the fault was said and `spent` from the reading after (the mark down).
    property string faultStage: "idle"
    property bool faultMarked: false
    function owedForPicture(artifact) {
        const owed = harness.owedNow()
        if (artifact !== harness.faultArtifact || harness.faultStage === "spent")
            return owed
        if (harness.faultStage === "owed") {
            harness.faultStage = "spent"
            harness.faultMarked = false
            return owed
        }
        const first = harness.faultStage === "idle"
        harness.faultStage = "marked"
        harness.faultMarked = true
        const due = harness.faultWhen === "before" ? first
                  : harness.faultWhen === "during" && shotDriver[artifact].stage === "grabbing"
        if (!due)
            return owed
        harness.faultStage = "owed"
        return [harness.faultRead].concat(owed)
    }
    // Inside the content, so the window's picture and the scene's mirror of it draw it; the colour is the one
    // `shot-check` looks for, a hue the theme has nowhere.
    Rectangle {
        id: faultMark
        parent: harness.mainUi
        visible: harness.faultMarked
        width: 24
        height: 24
        z: 100000
        color: "#ff00ff"
    }

    WindowCensus {
        id: census
        window: harness.window
        harnessBranch: harness
    }

    // The command log's records held back (`_PGG_FAULT_HOLD_RECORDS`; `xtask::verify::records_check`) are let through
    // once a wait stands on them alone: a sampler's whole wait the page, and the page owing nothing but them — the
    // proof that the completion waited for the record and nothing else. A completion that never waited on them lets
    // them in at its walk (`finish`), and the picture after it says what it gained.
    Connections {
        target: Awaited
        enabled: Harness.faultHoldRecords
        function onWaited(name, missing) {
            const owed = census.pageMissing()
            if (missing.every(term => term === "page" || term === "page:records")
                    && owed.length === 1 && owed[0] === "records")
                harness.letRecordsThrough("held name=" + name)
        }
    }
    function sayRecords() {
        const page = harness.window.curPage
        if (!page)
            return
        const write = page.pageTab.watchedWriteId()
        Awaited.note("fault_records op=" + write + " recorded=" + page.pageCommands.recorded(write)
                     + " rows=" + page.pageCommands.rowsOf(write))
    }
    function letRecordsThrough(how) {
        const page = harness.window.curPage
        if (!page)
            return
        const held = page.pageCommands.letRecordsThrough()
        if (held !== undefined)
            Awaited.note("fault_records released=" + how + " held=" + held)
    }

    // The frames the completion's pictures wait out (`settle`) and the ceiling's line counts — no layout wait's
    // boundary (`Awaited.polishes`).
    Connections {
        target: harness.window
        function onFrameSwapped() {
            Awaited.frames++
            if (harness.settlingFrom >= 0)
                harness.settle()
        }
    }

    WindowPerfDriver {
        window: harness.window
        page: harness.page
    }

    // The stand-ins a headless shot is grabbed from, behind everything the window draws (the seat carries the `z`).
    WindowShotMirrors {
        id: shotMirrors
        anchors.fill: parent
        window: harness.window
        mainUi: harness.mainUi
        gate: harness.gate
        windowEdge: harness.windowEdge
    }

    AutoShotDriver {
        id: shotDriver
        window: harness.window
        overlayMirror: shotMirrors.overlayMirror
        sceneMirror: shotMirrors.sceneMirror
        pageOwed: () => harness.owedNow()
        pictureOwed: artifact => harness.owedForPicture(artifact)
        pictureHeld: owed => harness.holdsPicture(owed)
        mainUi: harness.mainUi
        gate: harness.gate
        chrome: harness.chrome
        // The claims and the walk in the picture's own turn: a frame later is the stretch a read could land in.
        onPictured: (artifact, owed) => {
            Awaited.pictured(artifact)
            census.reportAt(artifact, owed)
        }
    }

    Loader {
        id: actsLoader
        active: harness.screensUp && harness.begun && Harness.autoAct !== ""
        sourceComponent: WindowAutoActDriver {
            window: harness.window
            tabsModel: harness.tabsModel
            pageRepeater: harness.pageRepeater
            topBar: harness.topBar
            chrome: harness.chrome
            mainUi: harness.mainUi
            windowShape: harness.windowShape
            blankStood: harness.blankStood
            gate: harness.gate
            openFailedDialog: harness.openFailedDialog
            identityDialog: harness.identityDialog
            cloneModel: harness.cloneModel
            cloneDialog: harness.cloneDialog
            folderDialog: harness.folderDialog
            settingsDialog: harness.settingsDialog
            quitWaitDialog: harness.quitWaitDialog
            leaveWaitDialog: harness.leaveWaitDialog
        }
    }

    // Off its own knob: the identity hooks run with no verb (`WindowIdentityActs`).
    Loader {
        active: harness.screensUp && Harness.autoIdentity !== ""
        sourceComponent: WindowIdentityActs {
            identityGate: harness.identityGate
            identityDialog: harness.identityDialog
            page: harness.page
        }
    }
}
