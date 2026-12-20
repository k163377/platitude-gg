import QtQuick
import QtQuick.Controls.Fusion
import platitude
import platitude.ui

// The two bars of the page's middle (`NoticeBar`, `AskBar`) coming with the keyboard while a key is still down: a bar
// opens by handing its pill the focus and by taking the window's Escape, so what is left of a press made before it
// stood — the key's repeats, which QML's `TestCase` cannot send and which no window is dealt of an Escape
// (`held_escape`), and its release — is dealt to it. A report over a question, wired as `RepoPage` wires the two, over
// a page that answers the Escape nothing on it took. Each case says what came of the held key until it came up (`held`)
// and of a press of the bar's own after it (`fresh`): a report read (`read`), a question answered or left (`answered`,
// `left`), a held Escape's repeat gone past the bar to the page (`past`).
Window {
    id: root
    width: 640
    height: 480
    visible: true

    /// What is held down, as the window system names it and types it.
    readonly property var keys: ({
        "enter": { "code": Qt.Key_Return, "text": 13 },
        "escape": { "code": Qt.Key_Escape, "text": 27 }
    })
    /// Each key held as each thing comes: a report, over nothing; the report behind the one the key read; the question
    /// that one stood over; the same with a form, whose box answers the Enter that finishes it
    /// (`AskBar.answerFromForm`).
    readonly property var cases: {
        const all = []
        for (const key of ["enter", "escape"])
            for (const comes of ["report", "next-report", "question", "form"])
                all.push({ "name": comes + "-under-" + key, "comes": comes, "key": root.keys[key] })
        return all
    }
    property int at: -1
    /// What the case's key did so far, in order, and the reports still waiting behind the one standing.
    property var done: []
    property int behind: 0
    /// When the case's keys are made from, on the window system's clock.
    readonly property real start: (root.at + 1) * 100000

    /// The window shown, given the focus and its size — the two come in turns of their own, either first.
    readonly property bool shown: root.active && root.contentItem.width > 0 && root.contentItem.height > 0
    /// Each bar stands at its height with the keyboard on its pill.
    readonly property bool reportUp: notice.settled && notice.pill !== null && notice.pill.activeFocus
    readonly property bool questionUp: bar.settled && bar.pill !== null && bar.pill.activeFocus
    /// …or, with a form, in its box.
    readonly property bool formUp: bar.settled && bar.formItem !== null && bar.formItem.branchField.activeFocus
    readonly property bool bothGone: notice.shut && bar.shut && elsewhere.activeFocus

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
    function raiseReport(behind) {
        root.behind = behind
        notice.wear({ "label": "Nothing was pushed", "detail": "The remote said no.", "tone": "danger" }, behind)
        notice.open = true
    }
    /// The case's key, through the window system's road: Qt Gui tries a bar's Escape (`Shortcut`) with it first.
    function key(down, ms, repeat) {
        const key = root.cases[root.at].key
        hand.systemKey(down, key.code, root.start + ms, 0, key.text, repeat)
    }
    function nextCase() {
        root.at += 1
        if (root.at === root.cases.length) {
            Qt.quit()
            return
        }
        root.done = []
        const comes = root.cases[root.at].comes
        if (comes === "report") {
            // Down on something else: the last press of the write the report is about, say.
            root.key(true, 0, false)
            root.raiseReport(0)
            root.whenSo("reportUp", root.holdOut)
            return
        }
        root.raiseReport(comes === "next-report" ? 1 : 0)
        bar.form = comes === "form" ? publishForm : null
        bar.open = comes !== "next-report"
        // Down on the report, which it reads.
        root.whenSo("reportUp", () => {
            root.key(true, 0, false)
            root.whenSo(comes === "next-report" ? "reportUp" : comes === "form" ? "formUp" : "questionUp",
                        root.holdOut)
        })
    }
    /// The rest of a key down since 0: its repeats — one with a release ahead of it, as some platforms send them — and
    /// its release. Then a press of its own on the bar standing.
    function holdOut() {
        root.key(true, 500, true)
        root.key(false, 529, true)
        root.key(true, 530, true)
        root.key(false, 600, false)
        const held = root.done.join(" ")
        root.done = []
        root.key(true, 1000, false)
        root.key(false, 1010, false)
        hand.say(root.cases[root.at].name, "held[" + held + "] fresh[" + root.done.join(" ") + "]")
        notice.open = false
        bar.open = false
        elsewhere.forceActiveFocus()
        root.whenSo("bothGone", root.nextCase)
    }

    onShownChanged: {
        if (!root.shown || root.at >= 0)
            return
        elsewhere.forceActiveFocus()
        root.guarded(root.nextCase)
    }

    PressHand {
        id: hand
    }
    // The page under the bars, whose Escape takes down what stands on it (`RepoPage.escapePressed`).
    FocusScope {
        anchors.fill: parent
        Keys.onEscapePressed: event => {
            if (event.isAutoRepeat)
                root.note("past")
        }

        Item {
            id: elsewhere
        }
        NoticeBar {
            id: notice
            width: root.width
            givesWay: bar.open
            onAcknowledged: {
                root.note("read")
                if (root.behind > 0)
                    root.raiseReport(root.behind - 1)
                else
                    notice.open = false
            }
        }
        AskBar {
            id: bar
            y: 200
            width: root.width
            label: "Move topic to origin/topic?"
            accept: "Move"
            held: !notice.shut
            onConfirmed: {
                root.note("answered")
                bar.open = false
            }
            onCancelled: {
                root.note("left")
                bar.open = false
            }
        }
    }
    Component {
        id: publishForm
        PublishForm {
            choices: ["origin"]
            remote: "origin"
            branch: "topic"
        }
    }
}
