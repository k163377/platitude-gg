import QtQuick
import QtQuick.Controls.Fusion
import QtTest
import platitude.ui

// The question bar's `<destination>/<name>` forms come to rest: neither a box nor a form works its width out from
// itself. A box picking a remote is as wide as its value whole (`AppCombo.implicitWidth`), not as cut to its room; a
// form is as wide as its two values whole (`AskPairRow.naturalWidth`), not as shared out in the width it stands at.
//
// Whether a box comes out a fraction short of its value is the face's: a control hands the forms the window's face, as
// `Main` does, and the root the default one.
Item {
    id: root
    width: 640
    height: 400

    /// The remote and the branch name the forms below hold, set before one is built.
    property string remoteName: "origin"
    property string branchName: "main"
    /// A branch name wider than its box's floor (`askFieldMinW`) in any face.
    readonly property string longBranch: "feature/a-branch-name-wider-than-the-floor-of-its-box"
    /// How many times a form's width may change before the case hands it a width of its own and fails: a form that
    /// works its width out from itself changes it every pass and never stops.
    readonly property int widthChangesCap: 50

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
            branch: root.branchName
        }
    }
    Component {
        id: upstreamForm
        UpstreamForm {
            remotes: [root.remoteName, "gh"]
            branches: ["main"]
            remote: root.remoteName
            branch: root.branchName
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
            root.branchName = "main"
        }

        /// Every layout in the window has had its pass: what a value put in moves is all moved.
        function laidOut(what) {
            verify(waitForPolish(root.Window.window), what)
        }

        /// Counts `form`'s width changes from here on. Past the cap the form is handed a width of its own, which ends
        /// a loop that never would by itself, so a red ends the case instead of holding it.
        function watchWidth(form) {
            const watch = { changes: 0, stopped: false }
            const seen = () => {
                watch.changes++
                if (watch.changes > root.widthChangesCap && !watch.stopped) {
                    watch.stopped = true
                    form.width = form.width
                }
            }
            form.widthChanged.connect(seen)
            watch.end = () => form.widthChanged.disconnect(seen)
            return watch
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

        /// The `/` between the boxes in `row` (`AskPairRow`).
        function slashOf(row) {
            for (let i = 0; i < row.children.length; i++) {
                if (row.children[i].text === "/")
                    return row.children[i]
            }
            return null
        }

        function test_a_form_with_no_width_given_comes_to_rest_data() {
            const rows = []
            for (const at of [{ tag: "window face", parent: face }, { tag: "default face", parent: root }]) {
                for (const branch of ["main", root.longBranch]) {
                    const tag = at.tag + ", " + (branch === "main" ? "a short name" : "a name past its floor")
                    rows.push({ tag: "publish, " + tag, form: publishForm, name: "branchField", parent: at.parent,
                                branch: branch })
                    rows.push({ tag: "upstream, " + tag, form: upstreamForm, name: "branchPick", parent: at.parent,
                                branch: branch })
                }
            }
            return rows
        }

        /// Built with no width, a form stands at its own, where both values stand whole. Picking another remote under
        /// the floor leaves that width as it was, and a narrower width handed in from outside leaves it too — the
        /// boxes give way inside the width they are handed.
        function test_a_form_with_no_width_given_comes_to_rest(data) {
            root.branchName = data.branch
            const form = createTemporaryObject(data.form, data.parent)
            const remote = form.remotePick
            const name = form[data.name]
            const row = remote.parent
            laidOut("the form is laid out")
            const natural = form.implicitWidth
            // The row counts the `/` at the width its layout seats it, a whole pixel up from a fractional advance
            // (rules-refs/app-ui.md「子の入札から自分の幅を決める入れ物」): counted at its advance, a fill box comes
            // up short of its value by the fraction where the face's `/` has one.
            compare(row.between - 2 * row.spacing, slashOf(row).width, "the row counts the slash as it is seated")
            const origin = remote.wantedWidth

            const watch = watchWidth(form)
            form.remote = "gh"
            laidOut("the form is laid out again")
            watch.end()
            verify(!watch.stopped, "the form's width kept changing: " + watch.changes + " times, stopped at "
                   + form.width)
            verify(origin < Metrics.askFieldMinW && remote.wantedWidth < Metrics.askFieldMinW,
                   "gh and origin both stand on the floor: " + origin + ", " + remote.wantedWidth)
            compare(watch.changes, 0, "so the form's width stays")
            compare(form.implicitWidth, natural)
            compare(form.width, natural, "a form handed no width stands at its own")
            verify(remote.width >= remote.wantedWidth && name.width >= name.wantedWidth,
                   "both values whole: " + remote.width + "/" + remote.wantedWidth + ", "
                   + name.width + "/" + name.wantedWidth)
            verify(name.x + name.width <= form.width + 0.5, "inside the form: " + (name.x + name.width))

            form.width = natural - 40
            laidOut("the form is laid out in the narrower width")
            compare(form.implicitWidth, natural, "the form's own width is not the width it was handed")
            verify(name.x + name.width <= form.width + 0.5,
                   "the boxes give way inside it: " + (name.x + name.width) + " of " + form.width)
        }
    }
}
