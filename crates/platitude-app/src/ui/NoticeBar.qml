pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.bars
import platitude.ui.words

// A report with nothing to decide (デザイン規約 §答えの要らない報せ): the question bar's shape, with the pill turned into
// the one word that takes it back up. One report stands at a time, the rest unread behind it (`NoticeStack`, `behind`),
// and a standing question waits its turn behind them all (`AskBar.held`): one bar comes down over the middle of the
// page at a time, the upper first.
//
// `OK` only says "read": one click takes the report off — the bar goes up, or the one behind takes its place
// (`wear`) —, and Escape does the same — a count of presses is for an answer that loses something (§回数押し). No ✕: the
// question bar's ✕ walks away without answering, and a report has nowhere to walk away to.
Rectangle {
    id: bar

    /// The heading, in this application's words: what did not happen (`Words.writeReported`), or for a report that
    /// is no refusal, what came out (デザイン規約 §答えの要らない報せ).
    property string label: ""
    /// Why, in this application's words too — for a refusal, who said no and where their own words are
    /// (`Words.writeReportedWhy`).
    property string detail: ""
    /// The hairline's state colour, `danger` or `warning`, off what the report says
    /// (デザイン規約 §状態「何に当てるか」): `Words.reportTone` for a refusal core recorded (`RepoPage.showReport`), and
    /// named where it is raised for the rest. Empty only before the first report.
    property string tone: ""
    /// The names in the heading that wear their kind's mark in front of them (デザイン規約 §ref の種別「名前の印」) —
    /// a worktree's, a branch's, a tag's, the remote's — at the seat the heading's own sentence gives the name
    /// (`Words.reportMarks`), so a translation that moves the name moves the mark with it (`CardText.marks`). Empty for
    /// none.
    property var marks: []
    /// The same for the line under it.
    property var detailMarks: []
    /// Automation: whether the heading names a worktree — the report whose name is a folder's, not a ref's.
    readonly property bool namesWorktree: bar.marks.some(mark => mark[1] === "tree" || mark[1] === "home")
    /// The one word of `detail` that is a place to go, and where (デザイン規約 §hover のツールチップ「2 行目の中の 1 語は
    /// 行き先にできる」, `Words.commandsHref` / `discardsHref`); empty for none.
    property string detailPlace: ""
    property string detailHref: ""
    /// How many reports nobody has read stand behind this one (`NoticeStack.behind`), said beside the `OK`; nothing
    /// where there is none.
    property int behind: 0

    /// Puts `notice` (`RepoPage.stackNotice`) on the bar, `behind` unread behind it. While the bar stands, the two
    /// change places in it (user decision — ask before changing): **the one that stood goes up and off as the next
    /// comes down, in front of it** — one that just came in and one uncovered by `OK` alike, since words written over
    /// words would show nothing at all of the same write failing twice. The graph takes no part in it (`RowsStill`):
    /// the bar itself only goes from the one's height to the other's. A bar still out of sight has nothing to send off.
    function wear(notice, behind) {
        if (bar.open && bar.height > 0)
            bar.trade()
        bar.label = notice.label
        bar.detail = notice.detail
        bar.tone = notice.tone
        bar.marks = notice.marks === undefined ? [] : notice.marks
        bar.detailMarks = notice.detailMarks === undefined ? [] : notice.detailMarks
        bar.detailPlace = notice.place === undefined ? "" : notice.place
        bar.detailHref = bar.detailPlace === "" ? "" : notice.href === undefined ? Words.commandsHref : notice.href
        bar.behind = behind
    }
    /// The sheet going, as it was said (`NoticeFace`'s names) and as tall as it stood; null until the first.
    property var gone: null
    /// How far the trade has come, 0 to 1.
    property real traded: 1
    readonly property bool trading: bar.traded < 1
    /// The report on the bar is about to give its place to another: the rows under it are to stay (`RowsStill`).
    signal tradeBegan()
    function trade() {
        bar.gone = { "label": bar.label, "detail": bar.detail, "tone": bar.tone, "marks": bar.marks,
                     "detailMarks": bar.detailMarks, "detailPlace": bar.detailPlace, "detailHref": bar.detailHref,
                     "behind": bar.behind, "height": bar.height }
        goneFace.active = true
        bar.tradeBegan()
        // The bar travels to the next one's height beside it, and not in one frame.
        bar.travelling = true
        bar.traded = 0
        tradeRun.restart()
    }
    NumberAnimation {
        id: tradeRun
        target: bar
        property: "traded"
        from: 0
        to: 1
        duration: Metrics.animStandardMs
    }
    /// That word was pressed; the page goes there (`RepoPage.tipLinkAsked`).
    signal linkAsked(string href)
    /// Automation (`_PGG_AUTO_ACT=notice-link`): presses the place word at its own signal — the glyphs are the one part
    /// a run cannot press (`Main.pressTipLink`). Answers whether there was one to press.
    function pressDetailLink() {
        // Only a line that drew its link has one to press: the place word missing from the sentence leaves it plain.
        if (bar.detailPlace === "" || bar.detailHref === "" || noticeBody.item === null
                || !noticeBody.item.linkDrawn)
            return false
        bar.linkAsked(bar.detailHref)
        return true
    }
    /// Whether the report stands. **The words stay put while the bar goes back up** (`AskBar.open`).
    property bool open: false
    /// Something waits behind the report to take the middle (`RepoPage.centreColumn`): read, it goes in one frame
    /// rather than back up, and what comes takes its place at its height (`BarTravel`).
    property bool givesWay: false
    /// The height of the bar this report takes the place of, gone in the same frame (`AskBar.givesWay`, the hand-over
    /// in place). Read once and put down; 0 for a report coming down from nothing.
    property real enterFrom: 0

    /// Read and taken down. Nothing else follows from it — the write it is about is long over.
    signal acknowledged()
    /// The one body the `OK` pill and Escape both enter, so a headless run presses what a hand presses
    /// (`AskBar.dismiss`). Nothing while two trade places: the one coming has not been read by a press made before it
    /// stood — a double click's second, or one meant for the report it came in over.
    function dismiss() {
        if (!bar.trading)
            bar.acknowledged()
    }

    /// The most the bar may stand at: what its column leaves it with the graph's rows kept, the one bar standing there
    /// (`RepoPage.centreColumn`, デザイン規約 §窓の床). Past it the words scroll, a line of them at the least; the `OK` stays on
    /// the bar's middle.
    property real room: Infinity
    /// The bar at its least — a line of the heading beside the `OK` — which the column and the window's floor keep for
    /// it (`PageLayout.panesMinHeight`), whatever words it holds (`lineRuler`).
    readonly property real leastHeight: Math.ceil(2 * Theme.spaceMd
                                                  + Math.max(lineRuler.setLineHeight, Theme.controlHeight))
    /// What the window's floor keeps for it: its least, the same whatever it says.
    readonly property real floorHeight: bar.leastHeight
    /// The height the words ask for, and the two edges a run photographs on (as `AskBar.settled` / `shut`). It grows
    /// by the wrapped line up to `room`, and a run shoots that as `AskBar.openHeight` says.
    readonly property real openHeight: bar.open && noticeBody.item !== null
                                       ? noticeBody.item.implicitHeight : 0
    readonly property bool settled: bar.openHeight > 0 && bar.implicitHeight === bar.openHeight && !bar.trading
    readonly property bool shut: !bar.open && bar.implicitHeight === 0
    /// Automation: whether either line lost its tail. **Read off the fields**: a wrapped bar and a cut one can be the
    /// same height (`tests/qml/tst_reportdress.qml`). The heading is a `CardText` that wraps; only a name in it is cut,
    /// at the name ceiling (`holdsNames`).
    readonly property bool wordsCut: noticeBody.item !== null && noticeBody.item.wordsCut
    /// Automation: whether some of the words are a scroll away (`room`) — kept, not cut.
    readonly property bool wordsScroll: noticeBody.item !== null && noticeBody.item.wordsScroll
    /// Automation: whether the heading's first mark found its word, and where that word stands against the heading.
    readonly property var markSeat: noticeBody.item !== null ? noticeBody.item.markSeat : Qt.rect(0, 0, 0, 0)
    readonly property bool markShown: bar.markSeat.width > 0 || bar.markSeat.height > 0
    /// …and the mark's room in front of the name: the seat as the heading lays it out (`CardText.seatWidth`).
    readonly property real markCell: noticeBody.item !== null ? noticeBody.item.markCell : 0
    /// Automation: the one control, so a run can read where it stands — the middle of the bar, however many lines
    /// the words take. Null until the first report (`noticeBody`).
    readonly property var pill: noticeBody.item !== null ? noticeBody.item.pill : null

    clip: true
    // The ground is the sheets' own (`NoticeFace`): between two trading places the bar shows the graph's.
    color: Theme.bgSurface
    implicitHeight: bar.openHeight
    /// Animates only the travel down and back up, and from one report to the next (`AskBar.travelling`): a standing
    /// report handed longer words takes the room in the pass that draws them, or the clip shears the extra lines.
    property bool travelling: false
    onSettledChanged: if (bar.settled) bar.travelling = false
    onShutChanged: if (bar.shut) bar.travelling = false
    Behavior on implicitHeight {
        enabled: bar.travelling
        NumberAnimation { duration: Metrics.animStandardMs }
    }
    // A line of the heading with a name on it, never shown: a name is set in git's face beside the words' and stands
    // the line taller than words alone, so a field's own line moves with what it says (`CardText.lineHeight`). What a
    // line stands at whatever the bar holds — the least the column and the window's floor keep — is read here
    // (`CardText.setLineHeight`).
    CardText {
        id: lineRuler
        visible: false
        text: "main"
        marks: [[0, "branch", Theme.textLink, 4]]
        holdsNames: true
        pixelSize: Theme.fontMd
        weight: Theme.fontWeightStrong
    }

    // Other words start at their first line, wherever the last ones were scrolled to: the heading says what it is
    // about.
    onLabelChanged: if (noticeBody.item !== null) noticeBody.item.toTop()
    onDetailChanged: if (noticeBody.item !== null) noticeBody.item.toTop()

    // Opening hands the pill the focus — a tick later, or the gesture still being delivered takes it back (`AskBar`).
    onOpenChanged: {
        // First, ahead of the height binding (`travelling`) — and the first report builds the words (`noticeBody`),
        // ahead of it too. Giving way, it goes in one frame (`givesWay`).
        bar.travelling = bar.open || !bar.givesWay
        if (bar.open) {
            noticeBody.active = true
            if (bar.enterFrom > 0)
                BarTravel.standThenTravel(bar, bar.enterFrom, () => bar.openHeight)
            bar.enterFrom = 0
            // A bar built open hears this while it is still completing, its words not built yet: it takes the
            // opening as it completes (`Component.onCompleted`).
            if (noticeBody.item !== null)
                noticeBody.item.takeOpening()
        }
    }

    // The sheet going, for the frames of its going (`wear`): a picture, out of the hand's reach, behind the one coming.
    Loader {
        id: goneFace
        width: bar.width
        height: bar.gone === null ? 0 : bar.gone.height
        y: -bar.traded * goneFace.height
        visible: bar.trading
        enabled: false
        active: false
        sourceComponent: NoticeFace {
            label: bar.gone.label
            detail: bar.gone.detail
            tone: bar.gone.tone
            marks: bar.gone.marks
            detailMarks: bar.gone.detailMarks
            detailPlace: bar.gone.detailPlace
            detailHref: bar.gone.detailHref
            behind: bar.gone.behind
            room: bar.room
            lineHeight: lineRuler.setLineHeight
        }
    }
    // The words and the `OK`, built by the first report and kept (rules-refs/app-ui.md — the `WindowDialogSeat`
    // line): most pages never report one, and a report going back up keeps its words while the bar travels
    // (`open`). What the column and the window's floor read stays out here (`leastHeight` off `lineRuler`).
    Loader {
        id: noticeBody
        width: bar.width
        // Its hairline closes the bar wherever the bar's travel stands; trading places it is whole, and the sheet is
        // what travels.
        height: bar.trading ? bar.openHeight : bar.height
        y: bar.trading ? -(1 - bar.traded) * noticeBody.height : 0
        active: false
        sourceComponent: NoticeFace {
            label: bar.label
            detail: bar.detail
            tone: bar.tone
            marks: bar.marks
            detailMarks: bar.detailMarks
            detailPlace: bar.detailPlace
            detailHref: bar.detailHref
            behind: bar.behind
            room: bar.room
            lineHeight: lineRuler.setLineHeight
            // Closed, the `OK` leaves the tab order by going disabled — Qt refuses to clear `activeFocusOnTab` on the
            // item holding the focus (`AskBar`).
            answers: bar.open
            onLinkAsked: href => bar.linkAsked(href)
            onRead: bar.dismiss()
        }
    }
    // Escape as a shortcut: the focus may be back on the list underneath (`AskBar`). A standing question's lives only
    // while it is on screen, which it is not while this stands (`AskBar.held`), so the window never holds both
    // (rules-refs/app-ui.md「Esc は窓に 1 本しか生きられない」).
    Shortcut {
        id: escapeKey
        // `sequences`: Cancel is more than one key on some platforms, and `sequence` takes only the first.
        sequences: [StandardKey.Cancel]
        enabled: bar.open
        // A held key's repeats read nothing, as the `OK`'s (`NoticeFace`): the key went down before this report stood.
        // Qt takes them for this shortcut all the same, so the page under the bar is not dealt them either.
        autoRepeat: false
        onActivated: bar.dismiss()
    }
    /// A bar built open heard `open` change before its words could be built: they stand once it completes, and it
    /// takes the opening then (as `AskBar`; `tests/qml/tst_noticeopening.qml`).
    Component.onCompleted: {
        if (!bar.open)
            return
        noticeBody.active = true
        noticeBody.item.takeOpening()
    }
    /// Automation: whether Escape is this bar's to take at this moment (`AskBar.escapes`, read the same way).
    readonly property alias escapes: escapeKey.enabled
}
