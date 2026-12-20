import QtQuick
import QtQuick.Controls.Fusion
import platitude
import platitude.ui

// One Escape held down over what answers it, each the way the app's own take it: the page, by a key handler that takes
// down one thing at a time (`RepoPage.escapePressed`); a screen over the window whose way out asks first, by a
// `Shortcut` of its own (`SettingsDialog`); and a box being written in, under its menu, which hands the caret back as
// it closes (`FieldMenu`). Each case says what the key did until it came up (`held`) and what a press of its own did
// after it (`fresh`).
Window {
    id: root
    width: 640
    height: 480
    visible: true

    /// The cases: how each stands, the property true once it does, and the one true once its first press was answered.
    readonly property var cases: [
        { "name": "page", "stand": root.standPage, "up": "pageUp", "answered": "pageAnswered" },
        { "name": "screen", "stand": root.standScreen, "up": "screenUp", "answered": "screenAnswered" },
        { "name": "box", "stand": root.standBox, "up": "menuUp", "answered": "boxUp" }
    ]
    property int at: -1
    /// What the key did so far, in order.
    property var done: []

    /// What stands on the page, topmost first.
    property var standing: []
    /// The screen's way out was asked once, over an edit it would drop.
    property bool asking: false

    readonly property bool shown: root.active && root.contentItem.width > 0 && root.contentItem.height > 0
    readonly property bool pageUp: root.standing.length === 2 && pageFocus.activeFocus
    readonly property bool pageAnswered: root.standing.length === 1
    readonly property bool screenUp: screen.opened && !root.asking
    readonly property bool screenAnswered: root.asking
    readonly property bool menuUp: boxMenu.item !== null && boxMenu.item.opened && !box.activeFocus
    readonly property bool boxUp: box.activeFocus

    /// Runs the scene's own `step` in a turn of its own once the property `name` holds.
    function whenSo(name, step) {
        if (root[name]) {
            Qt.callLater(root.guarded, step)
            return
        }
        const changed = root[name + "Changed"]
        const heard = () => {
            if (!root[name])
                return
            changed.disconnect(heard)
            Qt.callLater(root.guarded, step)
        }
        changed.connect(heard)
    }
    /// Where a step throws, the scene says so (`error`, which fails the run) and ends — unguarded, it would stop there
    /// and say nothing until the parent gave up on its silence.
    function guarded(step) {
        try {
            step()
        } catch (e) {
            hand.say("error", String(e) + " " + e.stack)
            Qt.quit()
        }
    }

    function note(what) {
        root.done = root.done.concat([what])
    }
    function standPage() {
        root.standing = ["diff", "panel"]
        pageFocus.forceActiveFocus()
    }
    function standScreen() {
        screen.open()
    }
    function standBox() {
        box.forceActiveFocus()
        boxMenu.offer()
    }
    /// Escape through the window system's road, which tries a `Shortcut` with it before the window is dealt it.
    function key(down, ms, repeat) {
        hand.systemKey(down, Qt.Key_Escape, (root.at + 1) * 100000 + ms, 0, 27, repeat)
    }
    function nextCase() {
        root.at += 1
        if (root.at === root.cases.length) {
            Qt.quit()
            return
        }
        const each = root.cases[root.at]
        root.done = []
        each.stand()
        root.whenSo(each.up, () => {
            root.key(true, 0, false)
            root.whenSo(each.answered, () => root.holdOut(each.name))
        })
    }
    /// The rest of the key down since 0: its repeats — one with a release ahead of it, as some platforms send them —
    /// and its release. Then a press of its own.
    function holdOut(name) {
        root.key(true, 500, true)
        root.key(false, 529, true)
        root.key(true, 530, true)
        root.key(false, 600, false)
        const held = root.done.join(" ")
        root.done = []
        root.key(true, 1000, false)
        root.key(false, 1010, false)
        hand.say(name, "held[" + held + "] fresh[" + root.done.join(" ") + "]")
        Qt.callLater(root.guarded, root.nextCase)
    }

    onShownChanged: {
        if (root.shown && root.at < 0)
            root.guarded(root.nextCase)
    }

    PressHand {
        id: hand
    }
    FocusScope {
        anchors.fill: parent
        Keys.onEscapePressed: event => {
            event.accepted = root.standing.length > 0
            if (!event.accepted)
                return
            root.note(root.standing[0])
            root.standing = root.standing.slice(1)
        }

        Item {
            id: pageFocus
        }
        TextField {
            id: box
            width: 200
            text: "topic"
            Keys.onEscapePressed: root.note("left")
            FieldMenuSeat {
                id: boxMenu
                editor: box
            }
            Connections {
                target: boxMenu.item
                function onClosed() {
                    root.note("menu")
                }
            }
        }
    }
    AppDialog {
        id: screen
        fills: true
        contentItem: Item {
            Shortcut {
                sequences: [StandardKey.Cancel]
                enabled: screen.opened
                onActivated: {
                    root.note(root.asking ? "dropped" : "asked")
                    if (root.asking)
                        screen.close()
                    root.asking = true
                }
            }
        }
    }
}
