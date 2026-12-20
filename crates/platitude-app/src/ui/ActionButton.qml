import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.words

// Toolbar action named twice over: an icon to find it by shape, the word to be sure of it.
//
// The wait's ring turns in the icon's seat (`ActionButtonSeat.busy`, the seat putting its own marks away); the button
// holds no ring of its own. The word drops to `textMuted` (`fg`), the marks and the frame to `toneDim` (`markFg`), the
// failure `!` with the marks. Not a ring after the word (every state wider by the ring, always), not over the word
// (unreadable), not icon and ring side by side in the seat (two `iconSm` marks too tight) — user decision, ask before
// changing. Headless: `fetch-busy` (no frame), `force-push-hold` (framed).
HoverToolButton {
    id: actionBtn
    property string kind: ""
    /// Colour of both halves while the button is live.
    property color tone: Theme.textPrimary
    /// The state's colour a step down, worn by the ring, the frame and the marks while git is on the network
    /// (デザイン規約 §暗く落とした段). Where only the frame and the mark carry a warning it follows the frame, not the
    /// word; a plain button has no darker step and takes `textMuted`.
    property color toneDim: Theme.textMuted
    /// git is on the network for this button — or, for the band's fetch and push, what it brought is still on its
    /// way to the screen (`BandFetchButton`): the ring takes the icon's seat, the word drops to the disabled colour,
    /// and presses are ignored — with `enabled` kept, since dropping it takes the focus from a keyboard press
    /// (デザイン規約 §進行中・回数押しの定数).
    property bool busy: false
    /// How many presses fire `held()`; zero for an ordinary click button (デザイン規約 §進行中・回数押しの定数).
    property int holdPresses: 0
    /// How far into the presses the button has got, 0 to 1.
    readonly property alias holdProgress: holdDrive.progress
    /// The count the gesture under way was given (`HoldDriver.armedPresses`; the live one between gestures). An owner
    /// that dresses itself from the same condition as the count reads this, so nothing changes between presses
    /// (rules-refs の「回数押しか否かは最初の押下で確定する」の行).
    readonly property alias armedPresses: holdDrive.armedPresses
    /// A gesture is under way, its completion included (`HoldDriver.gesturing`) — what an owner latches on when it
    /// dresses itself from an answer other than the count.
    readonly property alias gesturing: holdDrive.gesturing
    /// The ring turns in the mark's seat: git is on the network for this button, and the full fill of the press that
    /// started it has had its floor (`HoldDriver.loading`).
    readonly property bool ringing: actionBtn.busy && !holdDrive.settling
    /// What this button's press is aimed at (`HoldDriver.premise`) — set it wherever the target can be swapped out
    /// from under the hand without the count moving: a band button re-pointed at another tab, a list delegate re-used
    /// for another row.
    property alias premise: holdDrive.premise
    /// Frame drawn around the button. Transparent leaves the button bare.
    property color frameColor: "transparent"
    /// The last go at this button's action failed: a mark standing clear of the word's last letter.
    property bool alert: false
    /// The mark's colour, where it is not the word's.
    property color alertTone: actionBtn.fg
    /// The mark stands: the last go failed, or the presses were just dropped under the hand (`HoldDriver.spoiled`).
    readonly property bool alertShown: actionBtn.alert || holdDrive.spoiled
    /// …drawn a step down while busy, like every mark (デザイン規約 §進行中・回数押しの定数), and lifted over a fill as
    /// the words are.
    readonly property color alertInk: actionBtn.busy ? actionBtn.toneDim
                                      : actionBtn.overFill ? Theme.textOnAccent : actionBtn.alertTone
    /// The fill's colour — the frame's by default. A bare button names its own and fills edge to edge like a confirmed
    /// menu row (the hunk heading's `Discard hunk` — デザイン規約 §回数押し).
    property color holdTone: actionBtn.frameColor
    /// The hold mark's colour while it is not over the fill or waiting: what pressing through costs, the fill's, beside
    /// grey words too (デザイン規約 §回数押しの色). The hunk heading's asleep `Discard hunk` names its grey words' instead.
    property color holdHue: actionBtn.holdTone
    readonly property bool framed: actionBtn.frameColor.a > 0
    /// The whole label is a git command in git's own spelling and wears the code chip (デザイン規約 §git 用語のコード表記);
    /// `words` are then left untranslated.
    property bool code: false
    /// The word over the mark rather than beside it — the operation panel's shape, two lines deep. The height does not
    /// move: narrowing, a stacked button gives up its word and the mark grows into the room the word was in
    /// (`stackSeat.step`). Only the shape drawn is built (`shape`): a change rebuilds the content.
    property bool stacked: false
    /// The mark's step under its word in such a button: the mark is what it is read by, so it takes a lone band mark's
    /// step (規約 §寸法).
    readonly property int stackStep: Theme.iconLg
    /// The line box of the word over the mark (`ActionButtonLabel.lineBox`), which is that word's whole depth.
    readonly property int stackLine: Theme.fontSmLine
    /// How deep the word over the mark is, the word given up or not: the word's line and the seat at the step it has
    /// under a word. Whoever holds the button to a depth of its own keeps it at least this (`TopBar.actionDepth`) —
    /// in a shallower frame the word stands on the frame's top line. Answered in either shape: the depth rule is the
    /// seat's (`ActionButtonSeat.depthAt`), asked of whichever seat is built — the line alone while none is.
    readonly property real stackDepth:
        actionBtn.stackLine + (shape.item ? shape.item.shownSeat.depthAt(actionBtn.stackStep) : 0)
    property int wordWeight: Font.Normal
    /// The label is a phrase with a command at each end — a chip, `words` between them, and a second chip in a colour
    /// of its own (`ActionButtonLabel.phraseHead`). Empty is the ordinary single-wording button.
    property string phraseHead: ""
    property string phraseCount: ""
    property string phraseTail: ""
    property color phraseTailTint: actionBtn.fg
    /// The mark the tail's name wears (`ActionButtonLabel.phraseTailMark`); empty for none.
    property string phraseTailMark: ""
    /// A short warning after the phrase's words — a menu row's tag brought inside the phrase
    /// (`ActionButtonLabel.phraseNote`).
    property string phraseNote: ""
    property color phraseNoteTint: Theme.warning
    /// The colour that note is drawn in: its own, and the words' where they have one of their own — lifted over the
    /// fill, grey while the button waits or cannot be pressed (a lit tag beside grey words reads as the part that still
    /// works, デザイン規約 §無効).
    readonly property color phraseNoteInk: actionBtn.holdResting && actionBtn.enabled ? actionBtn.phraseNoteTint
                                                                                      : actionBtn.fg
    /// Whom the action will be attributed to, at the end of the phrase, and how many more it credits
    /// (`ActionButtonLabel.phraseFace`).
    property int phraseFace: -1
    property string phraseFaceUrl: ""
    /// The author the action keeps where that is someone else, stacked over that face
    /// (`ActionButtonLabel.phraseKeptFace`).
    property int phraseKeptFace: -1
    property string phraseKeptFaceUrl: ""
    /// The opaque ground the button stands on — the right pane's unless handed in; a face the button wears
    /// (`faceColor`) stands over it. What those faces' ring is cut from (`ActionButtonLabel.ground`).
    property color ground: Theme.bgSurface
    property int phraseMates: 0
    property string phraseSignature: ""
    property string phraseSignatureTip: ""
    /// Stands in for the pointer on that tick, so its one line can be photographed — hover cannot be injected.
    property bool phraseSignaturePointedAt: false
    readonly property bool phraseSignatureTipShown: actionBtn.lineWord !== null
                                                    && actionBtn.lineWord.phraseSignatureTipShown
    /// The icon is a mark beside the word: drawn to its letters (`ActionButtonSeat.wordSize`, デザイン規約 §アイコンの席
    /// の文頭記号) in an `iconSm` box rather than `iconMd`, and the seat shrinks to the icon — the wide seat holds the
    /// icon and the hold mark side by side, a pairing a click-only button cannot have (デザイン規約 §回数押し). The
    /// toolbar keeps the wide seat: its buttons can pair.
    property bool besideWord: false
    /// The wording the label's box is measured for, and whether it is a command (the two families measure
    /// differently), so a button whose wording changes with its state does not move its neighbours.
    property string widestText: ""
    property bool widestCode: false
    /// A cell the operation panel lays out (`TopBar`), which can be narrower than its word. False, the default, is a
    /// button measured to its own content — every one outside the panel.
    property bool laidByBand: false
    /// Told from outside that the operation panel has reached the width where the words go, whether or not this cell
    /// is short of room yet (`TopBar.actionsFolded` / `findFolded`). The button also gives up on its own when the cell
    /// it was handed cannot hold its word whole.
    property bool foldRequested: false
    /// The word on the line every width below is measured off: the one-line shape's drawn word, and in a stacked
    /// button a ruler — the same word at the button's own step (`font.pixelSize`), measured and never drawn: the
    /// panel lays its stacked cells out as that line (`TopBar.actionCap`), not as the word over the mark. Null only
    /// while the shape is being built.
    readonly property ActionButtonLabel lineWord: shape.item ? shape.item.lineWord : null
    /// The seat beside that word. None stacked: the mark stands under the word and takes no room on the line.
    readonly property ActionButtonSeat lineSeat: shape.item ? shape.item.lineSeat : null
    /// The step between the seat and the word on that line.
    readonly property int lineStep: Theme.spaceXs
    /// The seat's share of the line: its own width, which a seat out of sight answers as 0.
    readonly property real lineSeatWidth: actionBtn.lineSeat ? actionBtn.lineSeat.implicitWidth : 0
    /// The shared box the word sits in (`ActionButtonLabel.box`).
    readonly property real wordBox: actionBtn.lineWord ? actionBtn.lineWord.box : 0
    /// The line's own width, before any slack: the drawn row's. Stacked, the step and the word: the mark under the word
    /// takes no room on the line but keeps its step before the word (a stacked button always has a mark — it is the
    /// word over its mark), and the stack centres itself, so `centred` adds no spacers there.
    readonly property real lineWidth:
        !shape.item ? 0
        : actionBtn.stacked ? actionBtn.lineStep + (actionBtn.lineWord ? actionBtn.lineWord.implicitWidth : 0)
        : shape.item.implicitWidth
    /// The room the word gets in this cell once the marks and the air either side are paid for. Read off the style's
    /// fixed `padding`: `leftPadding` / `rightPadding` are answered from here (through `slack`), and reading them back
    /// would close a loop.
    readonly property real wordRoom:
        !actionBtn.laidByBand ? actionBtn.wordBox
        : Math.max(0, actionBtn.width - 2 * actionBtn.padding - actionBtn.lineSeatWidth - actionBtn.lineStep)
    /// Down to the icon: the word no longer fits whole — it is never cut to a `…`, which takes the room and still
    /// cannot be read (user decision — ask before changing) — or the panel has said so. Nothing said is lost: each of
    /// the panel's buttons says what it does in its tooltip (規約 §hover のツールチップ). The warning stays whole folded —
    /// frame, mark and colour (§回数押し「警告の色は枠と印が持つ」); the `!` moves to the mark's shoulder
    /// (`ActionButtonSeat.cornerAlert`). The mark grows into the word's line, centred in the cell — a hold's fraction
    /// does not grow (§回数押し) — and the wash fills the whole cell.
    readonly property bool folded: actionBtn.laidByBand
        && (actionBtn.foldRequested || actionBtn.wordRoom < actionBtn.wordWant)
    /// The widest this button is ever drawn, and the narrowest it is drawn with its word on it. Neither moves with
    /// whether the word is shown — the row lays the cell out from these, so giving the word up cannot change the width
    /// that decides whether to give it up (`TopBar`).
    readonly property real naturalWidth:
        2 * actionBtn.padding + actionBtn.lineSeatWidth + actionBtn.lineStep + actionBtn.wordBox
    /// The wording this state says, whole, with the air around it. The set folds on the widest of the three
    /// (`TopBar.actionFold`).
    readonly property real foldWidth:
        2 * actionBtn.padding + actionBtn.lineSeatWidth + actionBtn.lineStep + actionBtn.wordWant
    /// Automation: the ink the word takes (`_PGG_AUTO_ACT=band-actions`).
    readonly property real wordInk: actionBtn.lineWord ? actionBtn.lineWord.inkWidth : 0
    /// …and the width this state's wording wants, whole: what the set folds against (`foldWidth`).
    readonly property real wordWant: actionBtn.lineWord ? actionBtn.lineWord.wantWidth : 0
    /// Icon and word centred as a pair, for a button told to fill a pane's width — packed from the left, the word
    /// would sit adrift from its icon.
    property bool centred: false
    /// What the shared box (the longest wording of the set) hands this state past its own wording. Split between the
    /// two ends with the phrase moving whole: all of it behind the word stretches the wash, the frame and the fill past
    /// the last letter, and centring the word alone would open the icon-to-word step (デザイン規約 §余白).
    ///
    /// A cell narrower than the box has no slack, and one narrower than its word folds (`folded`). Measured against the
    /// *wanted* width: the painted width is what this arithmetic produces.
    readonly property real slack:
        actionBtn.folded ? 0
        : Math.max(0, Math.min(actionBtn.wordBox, actionBtn.wordRoom) - actionBtn.wordWant, actionBtn.floorSlack)
    /// What a framed button is short of `Theme.buttonMinWidth`, taken as slack like any other — a short word in a
    /// frame reads as a chip, not a button.
    ///
    /// Framed only: on a bare button the floor stretches the wash and the fill past the word. Not for a phrase: its
    /// cell asks for no width (`ActionButtonLabel.phraseRoom`), so the floor would charge the padding a whole
    /// `buttonMinWidth` out of the room the phrase elides into. Not once folded: a box round a mark takes the mark's
    /// size (規約 §寸法 の `buttonMinWidth`) — floored, a 36px cell would come out 80px.
    readonly property real floorSlack:
        actionBtn.framed && !(actionBtn.lineWord && actionBtn.lineWord.phrased) && !actionBtn.folded
        ? Theme.buttonMinWidth - actionBtn.lineWidth - 2 * actionBtn.padding : 0
    /// The air each end already holds (デザイン規約 §余白「印が自分で持っている余白は、隣の詰めに数える」): a lone mark
    /// centred in the two-mark seat, a chip reaching half a gap past its last letter. Taken off before the halves are
    /// cut, so the ink comes out even.
    ///
    /// `headInk` is read off the seat's width, the air the frame's side gives back (`MarkSeat.leadWidth`) included,
    /// so that air is split between the ends too (Windows headless, the plan's `Discard`: frame to mark 8.6, word to
    /// frame 8.0). **On a hold seat it is negative** (the seat is narrower than the mark's box) and cancels against
    /// `tailInk`, which does not count the air right of the last letter: replace one with a measured value and the
    /// other must follow. The seat's paired fraction (`ActionButtonSeat.paired`) is drawn on no line yet (only the
    /// panel's two-line push has a hold and a mark both); a caller that draws it re-measures the split — that box is a
    /// pixel wider than the seat at each end.
    readonly property real headInk: actionBtn.lineSeat && actionBtn.lineSeat.visible
                                    ? (actionBtn.lineSeat.implicitWidth - actionBtn.lineSeat.step) / 2 : 0
    // Off the word the widths are measured from, as `headInk` is off its seat: the drawn label lives in the shape's
    // component, whose ids this root cannot see.
    readonly property real tailInk: actionBtn.lineWord ? actionBtn.lineWord.hangAfter : 0
    /// The last press landed, raised at once: the answer is decided here, and the work starts under the full fill.
    signal held()
    /// The floor after it has passed (`HoldDriver.landed`). For an owner whose answer takes this button off the
    /// screen at once — the row leaving its list, the pane closing: it accepted the answer at `held`, its content
    /// taken and its target locked there, and gives it now, so the full fill is seen first (`HoldDriver`).
    /// Nothing is decided here, and nothing this button turned into meanwhile (busy, disabled) calls the answer off.
    signal landed()
    /// The ordinary action: a plain press let go. A confirmed button raises it on no release.
    signal activated()
    /// A fill is under the words: the presses', or the red of presses dropped under the hand and the fill it pushes
    /// back (`HoldDriver.spoilPainted`).
    readonly property bool overFill: actionBtn.holdProgress > 0 || holdDrive.spoilPainted
    /// Over the fill the words lift to `textOnAccent`, the wait included: the full fill stays while the work runs.
    readonly property color fg: actionBtn.overFill ? Theme.textOnAccent
                                : actionBtn.busy ? Theme.textMuted : enabled ? tone : Theme.textMuted
    /// The marks' colour: while busy, the state a step down like the ring and the frame
    /// (デザイン規約 §進行中・回数押しの定数「リング・枠・印は、そのボタンが待つ前に着ていた色の 1 段下」) — over the fill, the
    /// words' lift. Apart from `fg` because a dimmed word has one colour only (§無効), while a mark keeps its hue so a
    /// wait says which button waits.
    readonly property color markFg: actionBtn.overFill ? Theme.textOnAccent
                                    : actionBtn.busy ? actionBtn.toneDim : actionBtn.fg
    /// Off (not busy — a wait has its own step down), the hold mark keeps the colour it wears when the button can be
    /// pressed ([`holdHue`]), a step down, while the words and an icon beside them grey: the grey says it cannot be
    /// pressed, the mark what pressing it would cost (`AppMenuItem.holdOff`). An asleep heading's grey mark stays grey
    /// (`HoldIcon.ink`).
    readonly property bool holdOff: !actionBtn.enabled && !actionBtn.busy && !actionBtn.overFill
    /// Neither over the fill nor waiting: the hold mark wears [`holdHue`], which [`holdOff`] dims (`HoldIcon.off`).
    readonly property bool holdResting: !actionBtn.overFill && !actionBtn.busy
    /// The hold mark's colour in a seat: at rest [`holdHue`], else the marks'.
    readonly property color holdInk: actionBtn.holdResting ? actionBtn.holdHue : actionBtn.markFg
    /// A press lands only with git off the network for this button.
    readonly property bool live: actionBtn.enabled && !actionBtn.busy

    /// Automation: where the word's baseline stands, in `item`'s y. Buttons side by side are read as one line of words,
    /// one with the hold mark beside it and one without (`DiffRowDelegate`'s hunk tools).
    function wordBase(item) {
        return shape.item ? shape.item.shownWord.wordBase(item) : 0
    }

    /// Automation: every press at once without a hand, gated the way a hand's press is (`onPressed`). Answers
    /// whether it went in, so a run that met the button busy presses again later rather than counting presses nothing
    /// can land.
    function completeHold() {
        if (!actionBtn.live)
            return false
        holdDrive.runOut()
        return true
    }

    // A press-less click — the one Qt's key gives — runs only on a live, plain button (`onClicked`).
    pressRuns: actionBtn.live && actionBtn.holdPresses <= 0
    // Only confirmed buttons join the tab order (デザイン規約 §回数押し).
    activeFocusOnTab: actionBtn.holdPresses > 0 || actionBtn.countedInFocus
    /// The button has been counted while holding the focus it holds now. One left plain there stays a stop until the
    /// focus goes: Qt refuses to take the item in focus out of the tab order and warns, and the refused value would
    /// stand from then on. Not `activeFocus` itself: a click gives a plain button the focus too, and Tab from there
    /// starts at the window's first stop.
    property bool countedInFocus: false
    function noteCountInFocus() {
        actionBtn.countedInFocus = actionBtn.activeFocus && (actionBtn.countedInFocus || actionBtn.holdPresses > 0)
    }
    onHoldPressesChanged: actionBtn.noteCountInFocus()
    // A phrase is named whole, in the order the label draws it (`ActionButtonLabel`'s phrase row): `words` alone is
    // its middle ("files to"). The faces after `by` have no words to say.
    Accessible.name: actionBtn.phraseHead === "" ? actionBtn.words
        : [actionBtn.phraseHead, actionBtn.phraseCount, actionBtn.words, actionBtn.phraseNote, actionBtn.phraseTail]
              .filter(part => part !== "").join(" ")
    Accessible.description: actionBtn.holdPresses > 0 ? Words.pressToActivate(actionBtn.holdPresses) : ""
    // The hand left part way through the presses: back to zero (`HoldDriver.hoverEnded`, which a finger's lift is not).
    onHoveredChanged: if (!actionBtn.hovered) holdDrive.hoverEnded()
    // Carried off the button held down — the mouse or a finger, whose hover the button does not follow while the press
    // holds it — leaves the presses: the button lets `pressed` go where the hand is no longer over it, as it stands
    // now, and the driver asks the press's way, against the button as it stood when pressed (`HoldDriver.moved`).
    onPressedChanged: {
        if (!actionBtn.pressed)
            holdDrive.moved()
    }

    /// Whether the press just let go was a plain one, judged before the latch opens — the click follows the release in
    /// the same delivery, when the count is live again. `clickJudged` says there was a press at all: `clicked()` is
    /// also raised with no press behind it (`TopBar.stashNow` / `fetchNow` / `findNow`), and that
    /// one is answered from the live count.
    property bool clickWanted: false
    property bool clickJudged: false
    onClicked: {
        if (!actionBtn.live)
            return
        const plain = actionBtn.clickJudged ? actionBtn.clickWanted : actionBtn.holdPresses <= 0
        actionBtn.clickJudged = false
        if (plain)
            actionBtn.activated()
    }
    /// Gone deaf under the hand (git went onto the network, or the state it acts on went): the count blanks and no
    /// signal is raised. The press that sent the work keeps its full fill (`HoldDriver.blank`).
    onLiveChanged: if (!actionBtn.live) {
        // Both, so a following press-less `clicked()` is judged from the live count.
        actionBtn.clickWanted = false
        actionBtn.clickJudged = false
        holdDrive.blank()
    }
    // A press counts at the button's `pressed`, which comes once per press of the hand: `down` also comes back with
    // the hand carried off and back held down, which is no press. Only the press is gated: the release has nothing
    // left to start.
    onPressed: {
        if (!actionBtn.live)
            return
        // Whatever the count: a plain press is answered from the latch too, and a press that never closed it can
        // still change meaning under the hand.
        actionBtn.clickJudged = false
        holdDrive.begin(actionBtn)
    }
    onReleased: {
        // A confirmed button reports no click, and a press whose premise went reports nothing (`HoldDriver.stale` —
        // デザイン規約 §回数押し).
        actionBtn.clickWanted = holdDrive.armedPresses <= 0 && !holdDrive.stale
        actionBtn.clickJudged = true
        holdDrive.letUp()
    }
    // Let go where the button no longer had it, or the press taken from it: no click comes, and the press ends as any
    // release ends it (`HoldDriver.letUp`).
    onCanceled: holdDrive.letUp()
    // The press's other hand (`HoldDriver.pressKey`), offered only while `live`: a button waiting on git answers no
    // key either.
    Keys.onPressed: event => {
        if (actionBtn.live)
            holdDrive.pressKey(event)
    }
    Keys.onReleased: event => {
        if (actionBtn.live)
            holdDrive.releaseKey(event)
    }
    onActiveFocusChanged: {
        actionBtn.noteCountInFocus()
        // Keys counted elsewhere are another gesture: the focus moved away drops them (`HoldDriver.focusLost`).
        if (!actionBtn.activeFocus)
            holdDrive.focusLost()
    }
    // The work goes out at the last press; the full fill waits on it past the floor, and the ring takes over from
    // there. An answer that takes the button away is given at the floor's end (`landed`).
    readonly property HoldDriver holdDrive: HoldDriver {
        id: holdDrive
        holdPresses: actionBtn.holdPresses
        waiting: actionBtn.busy
        onFinished: actionBtn.held()
        onLanded: actionBtn.landed()
    }
    // Presses dropped under the hand (`HoldDriver.spoiled`): the tip opens at once with the line saying so over its own
    // sentence (`TipAsk.lead`), and the button shakes. Disabled, it says no line: a button that cannot be pressed has
    // no "try again" to offer.
    tipLead: holdDrive.spoiled && actionBtn.enabled ? Words.pressesCancelled : ""
    transform: Translate {
        x: holdDrive.spoilShift
    }
    /// The frame's height once folded: the depth the button had with its word, handed down by whoever sets that depth.
    /// Folding gives up the word, not the depth — only the width changes (user decision — ask before changing).
    property real foldedDepth: 0
    /// How far in from the cell's top and bottom the frame is drawn. A folded cell fills the band's height like the ☰
    /// and the window's three, and the frame keeps `foldedDepth` — a line along the band's top edge reads as a box
    /// glued to the window. The wash still fills the whole cell: that is the target. Headless: `band-actions*`'
    /// `deep=`.
    readonly property real frameInset:
        actionBtn.folded ? Math.max(0, (actionBtn.height - actionBtn.foldedDepth) / 2) : 0
    /// The frame's inner edges — its top line's foot and its right line's left — in the button's coordinates: what a
    /// `!` on a word's shoulder keeps half a gap inside (`WordShoulderMark.frameTop` / `frameRight`).
    readonly property real innerTop: actionBtn.frameInset + Theme.borderWidth
    readonly property real innerRight: actionBtn.width - Theme.borderWidth
    /// The fill inside the frame, for a button that has to read as a box laid on its ground (the operation panel's).
    /// Under the wash, so the hand still lights it.
    property color faceColor: "transparent"

    background: Rectangle {
        id: btnGround
        color: "transparent"
        radius: Theme.radiusSm
        // The frame and the presses' fill: its own item, so a cell taller than the box washes edge to edge with the
        // frame still round the box (`frameInset`).
        Rectangle {
            anchors.fill: parent
            anchors.topMargin: actionBtn.frameInset
            anchors.bottomMargin: actionBtn.frameInset
            color: actionBtn.faceColor
            // While busy, or once the last press has filled it, the frame goes a step down rather than to grey (grey
            // would take its warning back for the whole wait), and a button with no frame grows none
            // (デザイン規約 §進行中・回数押しの定数).
            border.color: (actionBtn.busy || holdDrive.dimmed) && actionBtn.framed ? actionBtn.toneDim
                                                                                      : actionBtn.frameColor
            border.width: Theme.borderWidth
            radius: Theme.radiusSm
            HoldFill {
                progress: actionBtn.holdProgress
                tone: actionBtn.holdTone
                dimmed: holdDrive.dimmed
                inset: actionBtn.framed ? Theme.borderWidth : 0
                kept: holdDrive.spoilKept
                sweep: holdDrive.spoilSweep
                sweepFade: holdDrive.spoilSweepFade
            }
        }
        // `HoverToolButton`'s wash (`washColor`), redrawn because a background handed in replaces the one that carried
        // it. Over the face (an opaque face would hide it) and under the focus ring, across the whole cell so the
        // target matches its neighbours'. Only while `live` (デザイン規約 §進行中・回数押しの定数): the hand that pressed
        // stays on the button, so with `busy` let through it would stay lit for the whole wait — and a timer's fetch,
        // which raises no `busyCount`, would light up under every passing hand. The frame is kept or not as at rest:
        // the ring says the wait.
        Rectangle {
            anchors.fill: parent
            radius: Theme.radiusSm
            color: actionBtn.live ? actionBtn.washColor : "transparent"
        }
        // Outside the frame: the frame's colour is saying this button is the dangerous one (デザイン規約 §回数押し).
        // `visualFocus`, not `activeFocus`: a click gives focus too and nothing on the band takes it back, so the ring
        // would come up on a click and stay.
        Rectangle {
            anchors.fill: parent
            anchors.margins: -Theme.spaceXs / 2
            color: "transparent"
            border.color: Theme.borderFocus
            border.width: Theme.borderWidth
            radius: Theme.radiusMd
            visible: actionBtn.visualFocus
        }
    }
    // A pressed word's step (デザイン規約 §タイポグラフィ).
    font.pixelSize: Theme.fontMd

    // The slack goes into the button's own air, so the width stays the one the set was measured for
    // (`TopBar.widestAction`), **split between both ends**: packed left, all of it falls behind the word, and what the
    // button covers drifts off what it says. Split around the ink (規約 §余白「印が自分で持っている余白は、隣の詰めに数える」).
    // The trailing side takes what is left: `floor` beside `ceil` on a
    // fractional wording makes the button a pixel wider than its box, and the odd pixel lands by the `alert` mark.
    //
    // Only a button with slack (a shared box or the frame's floor) reads the ink off its ends: on one sized to its
    // content that would move every button in the app. Stacked, a command stands on the frame's middle itself, its
    // ground hanging alike either side (`stackCol`); this sets only the room around it.
    readonly property real headAir:
        actionBtn.folded ? 0
        : (actionBtn.wordBox > 0 || actionBtn.floorSlack > 0)
          ? Math.floor((actionBtn.slack - actionBtn.headInk - actionBtn.tailInk) / 2)
          : 0
    // Folded, no padding: the mark is centred in an end-cell-wide cell like the ☰'s (`TopBar`'s header: the band's
    // two ends are built alike).
    leftPadding: actionBtn.folded ? 0 : actionBtn.padding + actionBtn.headAir
    rightPadding: actionBtn.folded ? 0 : actionBtn.padding + (actionBtn.slack - actionBtn.headAir)
    // Stacked, nothing over or under the pair: the row already keeps its own step (`opsBarHeight`).
    topPadding: actionBtn.stacked ? 0 : actionBtn.padding
    bottomPadding: actionBtn.stacked ? 0 : actionBtn.padding

    /// A band-laid button's `implicitWidth` does not move with its shape, like `naturalWidth` / `foldWidth`. The
    /// Control's own is content plus paddings, both answered from the width the row handed over (`wordRoom` →
    /// `folded` → `slack`), and until the row sets a width `setImplicitWidth` writes one — a binding loop at startup.
    /// Asked off that one, the request would also shrink the moment the word went, and a folded button never unfold.
    /// No size moves: the row sets the cell's `width` itself (`TopBar.actionCap`), so nothing reads this one.
    ///
    /// Only where the row lays the cell out: elsewhere it would leave the wording adrift in a box it was never
    /// measured for.
    Binding {
        target: actionBtn
        property: "implicitWidth"
        value: actionBtn.naturalWidth
        when: actionBtn.laidByBand
    }

    contentItem: Item {
        implicitWidth: shape.item ? shape.item.implicitWidth : 0
        implicitHeight: shape.item ? shape.item.implicitHeight : 0

        // Only the shape drawn is built: built both, every button would hold the other's word and seat unseen. Each
        // answers the same four: `lineWord` / `lineSeat`, the line the widths are measured off, and `shownWord` /
        // `shownSeat`, what is drawn.
        //
        // At its own depth about the cell's middle, where the cell is shallower: a button held to `controlHeight` leaves
        // between its paddings less than a line of words, and a layout given less than its line hangs it from the top.
        Loader {
            id: shape
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            height: Math.max(parent.height, shape.implicitHeight)
            sourceComponent: actionBtn.stacked ? stackShape : lineShape
        }

        Component {
            id: lineShape
            RowLayout {
                id: btnRow

                readonly property ActionButtonLabel lineWord: btnLabel
                readonly property ActionButtonSeat lineSeat: seat
                readonly property ActionButtonLabel shownWord: btnLabel
                readonly property ActionButtonSeat shownSeat: seat

                spacing: actionBtn.lineStep
                Item {
                    Layout.fillWidth: true
                    // Hidden for a phrase, which fills the row and centres itself — spacers would split the slack
                    // three ways and set it off-centre. Shown when folded, so the lone mark centres like its
                    // neighbours'.
                    visible: (actionBtn.centred || actionBtn.folded) && !btnLabel.phrased
                }
                ActionButtonSeat {
                    id: seat
                    kind: actionBtn.kind
                    // A phrase carries the hold's mark itself (`ActionButtonLabel.phraseHoldPresses`): this seat sits
                    // at the row's left edge, apart from the centred phrase. A plain held button keeps it here
                    // (`discard-hunk-go`; the panel's stacked push keeps it in `stackSeat`, `force-push-hold`).
                    holdPresses: btnLabel.phrased ? 0 : actionBtn.armedPresses
                    besideWord: actionBtn.besideWord
                    holdProgress: actionBtn.holdProgress
                    busy: actionBtn.ringing
                    tint: actionBtn.markFg
                    holdTint: actionBtn.holdInk
                    holdOff: actionBtn.holdOff
                    // Folded, the `!` comes to the mark's corner: the warning survives the fold
                    // (規約 §回数押し「警告の色は枠と印が持つ」).
                    cornerAlert: actionBtn.folded && actionBtn.alertShown
                    cornerAlertTone: actionBtn.alertInk
                    // Beside its word, the head of it (デザイン規約 §アイコンの席 の文頭記号); folded, it stands alone.
                    wordSize: actionBtn.folded || btnLabel.phrased || btnLabel.head === "" ? 0 : btnLabel.fontSize
                    wordBase: btnLabel.y + btnLabel.headBase - seat.y
                    wordHang: btnLabel.hangBefore
                    wordStep: btnRow.spacing
                    Layout.alignment: Qt.AlignVCenter
                }
                ActionButtonLabel {
                    id: btnLabel
                    // Out of the row once folded: a zero-width child still takes `spacing` on both sides and pulls
                    // the mark half a gap off centre. Its bindings keep answering while hidden.
                    //
                    // This cannot unfold the button: the fold is decided by `wordRoom`, which never reads this row —
                    // a fold read off the row would hand the word its room back by hiding it. To measure the
                    // centring, give every cell a throwaway frame (the frame colour `folded ? borderStrong`): a
                    // frameless cell shows no edge, and its mark alone gives no centre to count from.
                    visible: !actionBtn.folded
                    text: actionBtn.words
                    code: actionBtn.code
                    wordWeight: actionBtn.wordWeight
                    widestText: actionBtn.widestText
                    widestCode: actionBtn.widestCode
                    folded: actionBtn.folded
                    tint: actionBtn.fg
                    alert: actionBtn.alertShown
                    alertTone: actionBtn.alertInk
                    alertFrameTop: actionBtn.innerTop - actionBtn.topPadding - shape.y - btnRow.y - btnLabel.y
                    alertFrameRight: actionBtn.innerRight - actionBtn.leftPadding - shape.x - btnRow.x - btnLabel.x
                    fontSize: actionBtn.font.pixelSize
                    phraseHead: actionBtn.phraseHead
                    phraseHoldPresses: actionBtn.armedPresses
                    phraseHoldProgress: actionBtn.holdProgress
                    phraseHoldTint: actionBtn.holdResting ? actionBtn.holdHue : actionBtn.fg
                    phraseHoldOff: actionBtn.holdOff
                    phraseCount: actionBtn.phraseCount
                    phraseTail: actionBtn.phraseTail
                    phraseTailTint: actionBtn.phraseTailTint
                    phraseTailMark: actionBtn.phraseTailMark
                    phraseNote: actionBtn.phraseNote
                    phraseNoteTint: actionBtn.phraseNoteInk
                    phraseFace: actionBtn.phraseFace
                    phraseFaceUrl: actionBtn.phraseFaceUrl
                    phraseKeptFace: actionBtn.phraseKeptFace
                    phraseKeptFaceUrl: actionBtn.phraseKeptFaceUrl
                    // The layers under the words, as `btnGround` lays them: the face where the button wears one, then
                    // the wash.
                    ground: Qt.colorEqual(actionBtn.faceColor, "transparent") ? actionBtn.ground : actionBtn.faceColor
                    groundOverlay: actionBtn.live ? actionBtn.washColor : "transparent"
                    phraseMates: actionBtn.phraseMates
                    phraseSignature: actionBtn.phraseSignature
                    phraseSignatureTip: actionBtn.phraseSignatureTip
                    phraseSignaturePointedAt: actionBtn.phraseSignaturePointedAt
                }
                Item {
                    Layout.fillWidth: true
                    visible: (actionBtn.centred || actionBtn.folded) && !btnLabel.phrased
                }
            }
        }

        // The word over the mark (`stacked`), as its own pair: a `RowLayout` cannot be turned, and the layout that can
        // took the window's floor down with it.
        Component {
            id: stackShape
            Item {
                id: stackPane

                readonly property ActionButtonLabel lineWord: lineRuler
                readonly property ActionButtonSeat lineSeat: null
                readonly property ActionButtonLabel shownWord: stackLabel
                readonly property ActionButtonSeat shownSeat: stackSeat

                implicitWidth: stackCol.implicitWidth
                implicitHeight: stackCol.implicitHeight

                // The line the panel measures this cell as (`lineWord`): the word at the button's own step, in the
                // drawn word's settings, never drawn. A stacked button says no phrase — the word over the mark is the
                // plain wording.
                ActionButtonLabel {
                    id: lineRuler
                    visible: false
                    text: actionBtn.words
                    code: actionBtn.code
                    wordWeight: actionBtn.wordWeight
                    widestText: actionBtn.widestText
                    widestCode: actionBtn.widestCode
                    folded: actionBtn.folded
                    fontSize: actionBtn.font.pixelSize
                }
                // Where the middle of the room the split leaves puts the column: anchors stand a centred item of an odd
                // width on a whole pixel, not a half (`alignWhenCentered`), which a computed half would not.
                Item {
                    id: roomMiddle
                    width: stackCol.width
                    anchors.horizontalCenter: parent.horizontalCenter
                }
                ColumnLayout {
                    id: stackCol
                    // Centred, not filling the cell: a layout shares extra room out between its cells, and each
                    // button would draw its mark at a height of its own. A command centres on the frame, not on the
                    // room the split leaves (`headAir`): alone on its line, its ground hangs alike either side, so the
                    // column's box is its ink, and the split — which takes the hang off the tail alone — set it up to
                    // a pixel left. The leading side takes the whole pixels of its half and the trailing side the
                    // rest, as the split gives it to the `!`. Plain words stand in the middle of the room, their ink
                    // not their box; folded, the lone mark does, as the ☰ at the band's other end does (the two ends
                    // are built alike).
                    x: actionBtn.code && !actionBtn.folded
                       ? Math.floor((actionBtn.width - stackCol.width) / 2) - actionBtn.leftPadding
                       : roomMiddle.x
                    anchors.verticalCenter: parent.verticalCenter
                    // No spacing: the word's descent and the seat's step over its ink are already air between the
                    // lines, and more puts the mark further from the word than the word is from the frame — the three
                    // airs (frame to word, word to mark, mark to frame) are kept even.
                    spacing: 0

                    ActionButtonLabel {
                        id: stackLabel
                        Layout.alignment: Qt.AlignHCenter | Qt.AlignBottom
                        visible: !actionBtn.folded
                        text: actionBtn.words
                        code: actionBtn.code
                        // The step's line, not the family's, so the marks under the words stand on one row
                        // (`ActionButtonLabel.lineBox`).
                        lineBox: actionBtn.stackLine
                        wordWeight: actionBtn.wordWeight
                        widestText: actionBtn.widestText
                        widestCode: actionBtn.widestCode
                        folded: actionBtn.folded
                        tint: actionBtn.fg
                        alert: actionBtn.alertShown
                        alertTone: actionBtn.alertInk
                        alertFrameTop: actionBtn.innerTop - actionBtn.topPadding - shape.y - stackCol.y
                                       - stackLabel.y
                        alertFrameRight: actionBtn.innerRight - actionBtn.leftPadding - shape.x - stackCol.x
                                         - stackLabel.x
                        // A step under the band's: two lines in a two-line row, and the word is the half a reader
                        // already knows.
                        fontSize: Theme.fontSm
                    }
                    ActionButtonSeat {
                        id: stackSeat
                        // Folded, on the button's middle: held to the top it would sit in the upper half of a
                        // two-line box.
                        Layout.alignment: actionBtn.folded ? Qt.AlignHCenter | Qt.AlignVCenter
                                                           : Qt.AlignHCenter | Qt.AlignTop
                        kind: actionBtn.kind
                        holdPresses: actionBtn.armedPresses
                        // Folded, the mark grows into the word's room.
                        step: actionBtn.folded ? Theme.iconXl : actionBtn.stackStep
                        besideWord: false
                        holdProgress: actionBtn.holdProgress
                        busy: actionBtn.ringing
                        tint: actionBtn.markFg
                        holdTint: actionBtn.holdInk
                        holdOff: actionBtn.holdOff
                        cornerAlert: actionBtn.folded && actionBtn.alertShown
                        cornerAlertTone: actionBtn.alertInk
                    }
                }
            }
        }
    }
}
