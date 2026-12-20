// Graph / interaction constants, each beside the reason it is that number. The design document's
// グラフ・インタラクション定数 and 進行中・回数押しの定数 tables quote these values (`cargo xtask docs --sync`).
//
// Tiered like `Theme` (規約 §トークンの三層). Nothing here belongs to one named screen, so there is no 個別 tier — a
// per-screen number goes to `Theme`'s third block.
pragma Singleton

import QtQuick
import platitude.ui

QtObject {
    id: metrics

    // ---- 1. 基礎: how a gesture is answered, anywhere it is made ----
    readonly property real iconStroke: 1.5
    // A mark set beside words is drawn as a letter of their face (デザイン規約 §アイコンの席), in shares of the words'
    // pixel size. Its line is the face's stem: a regular-weight upright, measured off Noto Sans JP at 14px (1.3px),
    // so a mark weighs what the letters beside it weigh.
    readonly property real markStem: 0.093
    // A heading's mark a step over its capitals: it opens the section the way the capitals name it, and is centred on
    // their middle, as every head is.
    readonly property real markHead: 1.25
    // The three lengths an animation takes (デザイン規約 §QML 実装ルール): short, standard, and the long one, kept to
    // what falls back and to the blink. The ring's turn and the scroll sends (`ScrollSend`: a notch's or a bar's
    // glide, the lanes' and the rows' dashes) keep lengths of their own.
    readonly property int animShortMs: 120
    readonly property int animStandardMs: 200
    readonly property int animLongMs: 400
    readonly property int spinMs: 1000
    // Presses that confirm a control that takes something away (デザイン規約 §回数押し): one to start, two more to mean it.
    // Danger asks no more than warning — the colour says what is lost, the count only that it was meant.
    readonly property int holdPressesWarned: 3
    // The same for a plain (white) delete: a second press is enough to rule out the stray one.
    readonly property int holdPressesPlain: 2
    // One press's step of the fill and the mark. A double-click lands well inside it, so presses never wait on the
    // drawing.
    readonly property int holdStepMs: animShortMs
    // How long the full fill stays after the last press, whatever the work does: long enough to be seen, short enough
    // not to be waited on.
    readonly property int holdFloorMs: 150
    // No press for this long and the count goes back to zero.
    readonly property int holdResetMs: 4000
    readonly property int holdFillMin: Theme.spaceXs
    readonly property int holdBackMs: animStandardMs
    // How far sideways presses dropped under the hand because what they would do changed (`HoldDriver.spoiled`) shake
    // the control: JetBrains' `DialogEarthquakeShaker` (intellij-community `platform/platform-api` @4943b683), a sine
    // of this reach, chosen over GitHub Desktop's, GNOME Shell's and KDE Plasma's, held side by side (user decision —
    // ask before changing). Its time is a press's step (`HoldDriver.spoilShift`).
    readonly property int shakeReach: 10
    // The one opacity anything is dimmed to — the 45% the `*Dim` colours are (デザイン規約 §暗く落とした段).
    readonly property real dimFade: 0.45
    // How much of a round wash's radius is its rim, over which the paint falls to `dimFade` (`CloseToolButton`).
    // Less and the disc has an edge again, more and it stops being a disc.
    readonly property real washRimShare: 0.25
    // One delay everywhere a tooltip opens, so one gesture is answered the same wherever it is made.
    readonly property int tipDelayMs: 600
    // How long something told in a tooltip that goes by itself stays up to be read: Qt's own tooltip's
    // (`QTipLabel::restartExpireTimer`, qtbase `src/widgets/kernel/qtooltip.cpp`) for text of up to 100 characters. Its
    // step for longer text is not taken: what is told so is a short line (user decision — ask before changing).
    readonly property int tipReadMs: 10000
    // How long something opened by hover waits before closing, for the hand to finish crossing to the next target.
    // `Qt.callLater` is too short: the two hovers change on different frames, and a callLater between them closes it.
    readonly property int hoverKeepMs: 150
    // One on or off of a blink — what points at a place something just went (the discard log's seat, the git commands'
    // seat). The longest ruled length (user decision): the blink calls the eye over to a place, and a shorter one goes
    // by unread.
    readonly property int blinkMs: animLongMs

    // ---- 2. ベーシック: the ordinary window — its graph column, its rows, its menus ----
    // The share of the screen's width and of its height a window never sized before opens at (user decision): a
    // share, so a large screen gets a large window. 0.8 and not 0.75: height is what this window runs short of first
    // (graph rows, the left menu's sections, the log), and 0.75 gives a 1920x1080 screen 810 of its 1080. Under 0.9:
    // GNOME maximises a first window over 80% of the work area's area (mutter `MAX_UNMAXIMIZED_WINDOW_AREA`), so the
    // first window would come up maximised there and windowed everywhere else.
    readonly property real firstWindowShare: 0.8
    readonly property int laneW: Theme.iconLg
    readonly property int laneInset: Theme.spaceXs
    readonly property int nodeIcon: Theme.iconLg
    readonly property int laneStroke: 2
    readonly property real identiconFill: 0.72
    // The rows a wheel notch sends: the person's own setting where the OS has one (Windows `SPI_GETWHEELSCROLLLINES`,
    // KDE's `WheelScrollLines`), Qt's 3 elsewhere — the browser's notch on Windows reads the same setting.
    readonly property int wheelRows: Application.styleHints.wheelScrollLines
    // The three below are one curve, read through `handSent`.
    //
    // Pixels per millisecond per distance^`middleScrollCurve` — Chromium's own (`autoscroll_controller.cc`:
    // `pow(fabs(distance), 2.2) * -0.000008`).
    readonly property real middleScrollGain: 0.000008
    // A curve, not a line: fine control near the anchor, out of the way far out.
    readonly property real middleScrollCurve: 2.2
    // The pad around the anchor where the hand is holding still — without it a pixel of drift is a speed. Per axis,
    // so a hand going straight down does not creep sideways.
    readonly property int middleScrollDeadZone: 15
    // The two below are a drag of text sending its frame, read through `selectPast` and `selectSent` — the browser's
    // selection autoscroll, not the middle-click hand's curve: a frame against the screen's edge leaves the hand no
    // room past it.
    //
    // How far inside a frame's edge the sending starts. Chromium's own (`layout_box.cc`: `kAutoscrollBeltSize`).
    readonly property int selectScrollBelt: 20
    // Pixels per millisecond per pixel past the belt's line: Chromium sends a selection that whole distance every
    // frame (`LayoutBox::Autoscroll`), sixty frames a second.
    readonly property real selectScrollGain: 0.06
    // How long a wheel notch takes to land, so the eye can follow the rows across; `ScrollSend` glides it on
    // Chromium's ease-in-out. The length is Chromium's keyboard scroll (`scroll_offset_animation_curve.cc`,
    // `kConstantDuration`: 9 frames / 60), not its wheel's, which takes 12 frames for a notch under 120 px and 6 from
    // 480 px (`kInverseDelta*`).
    readonly property int wheelGlideMs: 150
    // How long the lanes take to dash sideways to a node a press, a step or a jump lands on
    // (`GraphColumnMetrics.laneSend`). Shorter than a notch (user decision — ask before changing): the lanes answer a
    // press rather than pace a reading, and at a notch's length they trail the hand that sent them.
    readonly property int laneDashMs: 50
    // How long the rows take to dash to a row a search, a jump or a pick lands on (`GraphList.dashToRow`): a notch's
    // length on the jump's curve (`ScrollSend.dashTo`), so a jump reads as quicker than the wheel at the same length.
    readonly property int jumpDashMs: 150
    // The most of a view a dash is seen going over (`ScrollSend.dashTo`): one farther starts that far short of its
    // aim (user decision — ask before changing). A quarter keeps a row brought to the middle of the view inside it
    // from the first frame.
    readonly property real dashLandShare: 0.25
    // A scroll bar's arrow: a press sends one step, glided like a notch (`wheelGlideMs`); held, a run starts after a
    // pause and goes at one speed until the hand lets go or leaves the arrow. All three are Chromium's Fluent bar,
    // measured: the same whatever the view's height, and whether it is the page or a box inside it.
    readonly property int arrowStep: 40
    readonly property int arrowRepeatDelayMs: 250
    // Pixels per second: a step twenty times a second.
    readonly property int arrowRepeatSpeed: 800
    // A press on a scroll bar's track sends this share of the view, glided; held, pages run on twenty a second after
    // the arrow's pause, until the thumb reaches the hand. Chromium's Fluent bar, measured (787 of a 900 view, 437 of
    // 500).
    readonly property real trackPageShare: 0.875
    // The chip column's default, in characters (user decision): what a pushed branch's or tag's chip — its cloud after
    // the name, the commonest dress — keeps of its name whole, `n`s of the chip's own face in the strong weight the
    // current branch wears, read at run time (`GraphColumnMetrics.labelColW`). In Windows' and Linux's faces a family
    // told apart at its end (`deps/2026-11-30/before` / `after`), a type and two words (`feature/search-bar`) and their
    // remote's read whole (`tst_refstack.qml`); its floor is a character count too. A name beside a menu's words bids
    // as many of its own face's (`AppMenuItem`).
    readonly property int labelColChars: 20
    readonly property int graphDefaultLanes: 12
    readonly property int messageMinW: 160
    readonly property int askFieldMinW: 160
    // A find box's own width (デザイン規約 §レイアウト初期値; user decision): the letters' size times the characters a
    // query is expected to run to. There is no font size to set, so one width on every screen — a wider screen gives
    // the box nothing to hold. The graph's box rests at it and the query grows it; the diff strip's box takes it as its
    // floor and fills the strip up to four of it.
    readonly property int findBoxW: 160
    // The share of its place a find box gives way to once the place is under four `findBoxW` (user decision): a quarter
    // keeps three quarters of the graph's list uncovered by the card that hangs over it.
    readonly property real findBoxShare: 0.25
    readonly property int hoverBodyRows: 4
    readonly property int detailsAvatar: 40
    // Arrow presses closer together than this are one walk, read once they stop; a press after a pause reads at once
    // (`GraphRowWalk.noteStep`, `FileRowWalk.noteStep`). A held key is not weighed against it — its repeats say so
    // and its release says where it stopped, whatever pace the person set the OS's repeat to.
    readonly property int keyStepSettleMs: 150
    // How often the repository is read while the page is on screen is the session's, not a constant here: the pace
    // follows how heavy the reads are (`session::pace`).
    // The badge's `n/m` while a replay runs. It reads two files and starts no process; faster than this costs the
    // notify side — the worktree model's one `changed()` re-pulls every binding on the page.
    readonly property int opProgressMs: 250
    // Wide enough that a press-count fill crossing it in steps reads as progress.
    readonly property int menuMinW: 160
    // 1 on, 1 off — the dashes of a WIP or stash edge, a WIP node's outline, and the lane between two chosen commits
    // with others between them.
    readonly property var laneDash: [1, 1]

    // ---- outside the tiers: nothing is drawn with this ----
    // How often the window offers its shape to be written down (only if something moved) — short enough that a crash
    // loses nothing anyone would miss. Not drawn, so the design document has no seat for it.
    readonly property int stateFlushMs: 2000

    /// How far a hand pointing `away` pixels past what it can reach sends the thing under it in `ms` milliseconds
    /// (デザイン規約 §中クリックの自動スクロール / §タブの所作). Signed like `away`, zero inside the dead zone. The one curve for
    /// both the middle-click autoscroll and a tab carried past the band's edge.
    function handSent(away, ms) {
        const off = Math.abs(away)
        if (off <= metrics.middleScrollDeadZone)
            return 0
        return Math.sign(away) * Math.pow(off, metrics.middleScrollCurve) * metrics.middleScrollGain * ms
    }
    /// How far a drag of text standing `at` along one axis of a frame `length` long is past the belt inside the
    /// nearer edge (デザイン規約 §右のペインの字は掴める): signed toward that edge, zero between the belts. The diff's
    /// and the log's text (`DiffTextSelect`, `CommandsTextSelect`); `selectSent` turns it into a send.
    function selectPast(at, length) {
        const belt = metrics.selectScrollBelt
        return at < belt ? at - belt : at > length - belt ? at - (length - belt) : 0
    }
    /// How far a drag `past` the belt's line (`selectPast`) sends its frame in `ms` milliseconds. Signed like `past`.
    function selectSent(past, ms) {
        return past * metrics.selectScrollGain * ms
    }
}
