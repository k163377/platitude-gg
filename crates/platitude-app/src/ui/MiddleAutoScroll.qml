pragma ComponentBehavior: Bound

import QtQuick
import platitude.ui
import platitude.ui.input

// Middle-click autoscroll: the pointer's distance from the anchor sets the speed, and any click exits. What the drift
// means — which list moves, and how far — is the surface's (`drifted`). Every surface that scrolls has one
// (デザイン規約 §中クリックの自動スクロール).
//
// A surface with nowhere to send starts nothing: a ring and arrows over a list that fits, with nothing moving, looks
// broken (`AppListView` seats its hand only while the bar is up). Not on the tab strip, whose middle click closes a tab
// (規約 §タブの所作): an overflowing strip is all tabs, with no place left for the drift.
//
// It stands over what the surface draws and steps aside for two things (`claimedAt`); rows, buttons, checks,
// selectable text and scroll bars are the drift's. Waiting under the surface it
// would never hear the press: Qt's text controls take every middle button (on Linux a read-only `TextEdit` too).
// Controls' `TextField` / `TextArea` call `setAcceptedMouseButtons(Qt::AllButtons)` (`qquicktextarea.cpp`) and take
// focus on a middle press; a plain `TextEdit` takes `Left | Middle` wherever there is a selection clipboard. The
// paste on release itself happens only for `TextEditable && supportsSelection()` (`qquicktextcontrol.cpp`) — hence
// `readOnly === false` in `claimedAt`.
//
// Placement: `AppListView` holds one; a pane that lays another hand over its rows (graph, diff, log) turns that one
// off (`AppListView.ownsHand`) and declares its own after the hand it overlays; a bare `Flickable` (the right pane's
// two blocks, settings chapters, the discard band) and a combo card's `ListView` seat one of their own; a text frame
// (`DescriptionBox`, `MessageEditor`'s summary) seats one over the words, standing only while they overflow, and does
// not hand the drift on to the block it sits in (unlike the wheel's `wheelPastEnd`): the ring is one point on the
// screen, and a block moving under it would carry frame and ring away from the finger. While a gesture runs, the list's
// bar goes dark: the latch takes hover, so the `Flickable`'s `HoverHandler` (`inArea`) drops. Pinned by
// `tests/qml/tst_middlehand.qml` (the paste side runs in the Linux container); verbs `middle-hand <surface>` /
// `settings-hand <chapters|tools>`, `middle-scroll` for the graph's sideways pan (`GraphPane.startAutoScroll`).
//
// The gesture starts at the press and ends two ways, as a browser's does (Chromium `autoscroll_controller.cc`) — the
// form people already send pages with daily, so nothing to depart from: let go without travelling and the drift stays
// latched; held while travelling, it ends when the hand lets go — else a press-drag-release hand is left holding the
// drift it just made. Answered at the release instead, nothing happens while the button is down and the release point
// becomes the anchor.
Item {
    id: autoScroll

    /// Where the column that goes sideways begins and ends in this frame; a gesture started between them pans too.
    /// None unless a surface names one (the graph, the diff).
    property real panFrom: 0
    property real panTo: 0
    /// Whether there is anywhere sideways to go at all.
    property bool canPan: false
    /// Whether a middle click in text being written pastes on this platform (the primary selection, Linux alone).
    /// A browser gives that click to the text as well (Firefox, bugzilla 1716068).
    readonly property bool middlePastes: Qt.platform.os === "linux"

    property bool scrolling: false
    /// Where the gesture started and where the pointer is now, in this frame — copies, not the events' points.
    property point anchorPosition: Qt.point(0, 0)
    property point currentPosition: Qt.point(0, 0)
    /// Whether this gesture pans too — decided by the one point the press landed on and kept for the whole gesture,
    /// wherever the pointer goes after (the graph's reason: `GraphPane`'s hand). The cursor says which (below).
    property bool panning: false
    /// Whether the hand left the dead zone with the button still down — what tells the two exits apart (`letGo`).
    property bool travelled: false
    /// Drift ticks since this gesture began. Automation only: a run proving the dead zone moves nothing has to know
    /// the ticker ran.
    property int ticks: 0

    /// How far the drift has travelled since the last tick, on each axis. `by.x` is 0 unless this gesture pans and
    /// there is room to pan in.
    signal drifted(point by)

    /// A middle press at a point in this frame: starts the gesture, or steps aside for what claimed it (`claimedAt`).
    /// Answers whether the hand took it. The press and a run both come in here.
    function press(position) {
        if (autoScroll.claimedAt(position))
            return false
        autoScroll.start(position)
        return true
    }
    /// Whether a middle press at this point belongs to something under the hand: text being written where the platform
    /// pastes (`middlePastes`), or a surface inside this one with a hand of its own. Walks the items the press would
    /// land on, top down.
    function claimedAt(position) {
        let item = autoScroll.parent
        let at = autoScroll.mapToItem(item, position)
        while (item !== null) {
            if (item !== autoScroll.parent && item.middlePastes !== undefined)
                return true
            if (autoScroll.middlePastes && item.cursorPosition !== undefined && item.readOnly === false)
                return true
            const next = autoScroll.topChildAt(item, at)
            if (next !== null)
                at = item.mapToItem(next, at)
            item = next
        }
        return false
    }
    /// The child a press at this point of `item` lands on: visible, holding the point, highest `z`, last declared
    /// among equals. Not `childAt`, which ignores `z` (`DiffPane.doorOnTop`). This hand is passed over — it is asking.
    function topChildAt(item, position) {
        const kids = item.children
        let top = null
        for (let i = 0; i < kids.length; i++) {
            const kid = kids[i]
            if (kid === autoScroll || !kid.visible || !kid.contains(item.mapToItem(kid, position)))
                continue
            if (top === null || kid.z >= top.z)
                top = kid
        }
        return top
    }
    /// Starts autoscroll from a point in this frame; the press and the automation hook both come through here.
    function start(position) {
        autoScroll.anchorPosition = position
        autoScroll.currentPosition = position
        autoScroll.panning = position.x >= autoScroll.panFrom && position.x < autoScroll.panTo
        autoScroll.travelled = false
        autoScroll.ticks = 0
        autoScroll.scrolling = true
    }
    /// Where the pointer has drifted to (the ticker reads its distance from the anchor as speed), and whether it has
    /// left the dead zone (`travelled`). The pointer and a run both come in here.
    function drift(position) {
        autoScroll.currentPosition = position
        if (Math.abs(position.x - autoScroll.anchorPosition.x) > Metrics.middleScrollDeadZone
                || Math.abs(position.y - autoScroll.anchorPosition.y) > Metrics.middleScrollDeadZone)
            autoScroll.travelled = true
    }
    /// The gesture is over: a click, the wheel, Escape (`MiddleHand`), another surface's gesture, or this surface
    /// leaving the screen. What it did is left standing until `start` — cleared here, it would be gone before anything
    /// read it.
    function stop() {
        autoScroll.scrolling = false
    }
    /// The middle button was let go. Which exit this is was decided while it was down (`travelled`).
    function letGo() {
        if (autoScroll.travelled)
            autoScroll.stop()
    }

    // Over the rows and the view's bar (`AutoScrollBar` is at 1), so a running gesture takes the click that ends it
    // wherever it lands. Waiting, it takes the middle button alone and no hover, so everything underneath answers.
    z: 2
    // A surface taken off the screen takes its gesture with it, or the drift runs on for when the reader comes back.
    onVisibleChanged: {
        if (!autoScroll.visible)
            autoScroll.stop()
    }
    // The window's one gesture (`MiddleHand`): a hand that starts takes the place of whichever was running, and one
    // that stops gives the place up — here, so every way a gesture ends is counted.
    onScrollingChanged: {
        if (autoScroll.scrolling) {
            if (MiddleHand.running !== null && MiddleHand.running !== autoScroll)
                MiddleHand.running.stop()
            MiddleHand.running = autoScroll
        } else if (MiddleHand.running === autoScroll) {
            MiddleHand.running = null
        }
    }
    // A surface can be taken down in the middle of its gesture — a tab closed from the keyboard — and the window's one
    // gesture must not go on naming it.
    Component.onDestruction: {
        if (MiddleHand.running === autoScroll)
            MiddleHand.running = null
    }

    // The middle button while nothing is latched. It holds the grab until the button comes up, so the overlay below
    // never sees a hand dragging with the button down.
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.MiddleButton
        // Left unaccepted, the press goes on to what lies under the hand (`press`).
        onPressed: mouse => mouse.accepted = autoScroll.press(Qt.point(mouse.x, mouse.y))
        onPositionChanged: mouse => autoScroll.drift(Qt.point(mouse.x, mouse.y))
        onReleased: autoScroll.letGo()
    }
    MouseArea {
        visible: autoScroll.scrolling
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        // The cursor says which ways this gesture goes, so lanes staying put under a sideways drift do not look broken.
        cursorShape: autoScroll.panning ? Qt.SizeAllCursor : Qt.SizeVerCursor
        onPositionChanged: mouse => autoScroll.drift(Qt.point(mouse.x, mouse.y))
        onPressed: mouse => {
            autoScroll.stop()
            mouse.accepted = true
        }
        // A hand on the wheel has stopped pointing: the gesture ends, and the notch, left unaccepted, still reaches the
        // surface underneath.
        onWheel: wheel => {
            autoScroll.stop()
            wheel.accepted = false
        }
        // A step each animation frame, as far as the time since the last one sends
        // (rules-refs/app-ui.md「押さえた手の送りはフレームで進める」).
        FrameAnimation {
            id: drift
            running: autoScroll.scrolling
            onTriggered: {
                autoScroll.ticks++
                const ms = drift.frameTime * 1000
                const from = autoScroll.anchorPosition
                const at = autoScroll.currentPosition
                const dy = Metrics.handSent(at.y - from.y, ms)
                const dx = autoScroll.panning && autoScroll.canPan ? Metrics.handSent(at.x - from.x, ms) : 0
                autoScroll.drifted(Qt.point(dx, dy))
            }
        }
        Rectangle {
            x: autoScroll.anchorPosition.x - Theme.iconMd / 2
            y: autoScroll.anchorPosition.y - Theme.iconMd / 2
            width: Theme.iconMd
            height: Theme.iconMd
            radius: Theme.iconMd / 2
            color: "transparent"
            border.color: Theme.borderStrong
            border.width: Theme.borderWidth
            Rectangle {
                anchors.centerIn: parent
                width: Theme.spaceXs
                height: Theme.spaceXs
                radius: Theme.spaceXs / 2
                color: Theme.borderStrong
            }
        }
    }
}
