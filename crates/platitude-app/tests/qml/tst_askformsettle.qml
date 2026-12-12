import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui

// The question bar's `<destination>/<name>` forms come to rest: a box picking a remote is as wide as its value whole
// (`AppCombo.implicitWidth`), not as cut to its room.
//
// Whether a box comes out a fraction short of its value is the face's: a control hands the forms the window's face, as
// `Main` does.
Item {
    id: root
    width: 640
    height: 400

    /// The remote the forms below hold, set before one is built.
    property string remoteName: "origin"

    Control {
        id: face
        anchors.fill: parent
        font.family: Theme.uiFamily
        font.pixelSize: Theme.fontMd
    }

    Component {
        id: publishForm
        PublishForm {
            choices: [root.remoteName, "gh", "Add remote…"]
            remote: root.remoteName
            branch: "main"
        }
    }
    Component {
        id: upstreamForm
        UpstreamForm {
            remotes: [root.remoteName, "gh"]
            branches: ["main"]
            remote: root.remoteName
            branch: "main"
        }
    }
    Component {
        id: freshBar
        AskBar {
            width: root.width
            label: "main where?"
            accept: "Go"
            neutral: true
            open: true
        }
    }

    TestCase {
        name: "AskFormSettle"
        when: windowShown

        function init() {
            root.remoteName = "origin"
        }

        /// Every layout in the window has had its pass: what a value put in moves is all moved.
        function laidOut(what) {
            verify(waitForPolish(root.Window.window), what)
        }

        function test_a_bar_opened_on_a_short_remote_loops_no_binding_data() {
            const rows = []
            for (const name of ["o", "x", "io", "ii"]) {
                rows.push({ tag: "publish " + name, form: publishForm, remote: name })
                rows.push({ tag: "upstream " + name, form: upstreamForm, remote: name })
            }
            return rows
        }

        /// A picked remote of a letter or two, in a box no layout has sized yet: as wide as its value cut to its room,
        /// the box would work its width out from itself.
        function test_a_bar_opened_on_a_short_remote_loops_no_binding(data) {
            failOnWarning(/Binding loop/)
            root.remoteName = data.remote
            const bar = createTemporaryObject(freshBar, face, { form: data.form })
            tryVerify(() => bar.settled && bar.formItem !== null)
            laidOut("the bar is laid out")
            compare(bar.formItem.remotePick.contentItem.text, data.remote, "the remote stands whole")
        }
    }
}
