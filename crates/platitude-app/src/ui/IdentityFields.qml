import QtQuick
import QtQuick.Layouts
import platitude
import platitude.ui

// The identity form (user.name / user.email): the two boxes, their marks, the line over them and git's words on a
// failed write. One form for the gate (`IdentityDialog`) and both settings chapters; what the pair is read from and
// written to is the caller's, and so are the save (`saveIdentity`) and whether to close once it lands — only the gate
// closes. Every default is the global pair (`AppBackend`).
ColumnLayout {
    id: fields

    property alias nameText: nameField.text
    property alias emailText: emailField.text
    /// The pair the boxes hold as a write hands it to git and git reports it back (`GitFacts.identityGiven`) — what is
    /// compared with git's and what a Save sends (`AppBackend.saveIdentity` / `RepoConfigModel.save`).
    readonly property var given: GitFacts.identityGiven(nameField.text, emailField.text)
    /// The name box holds a name git takes no commit by — nothing but the characters git drops (`,;`, quotes,
    /// `GitFacts.identityNameRefused`). An empty box is not this: it says itself, and in the repository chapter it
    /// inherits. Every Save waits on it, and the line under the box says why.
    readonly property bool nameRefused: fields.given.name !== "" && GitFacts.identityNameRefused(fields.given.name)
    /// Both boxes hold something, the name one git takes. Not asked where empty is an answer (the repository chapter:
    /// "not set here").
    readonly property bool filled: fields.given.name !== "" && !fields.nameRefused && fields.given.email !== ""
    /// The boxes differ from what git holds, whoever put it there — a trailing space is no difference git would keep.
    readonly property bool differs: fields.given.name !== fields.heldName || fields.given.email !== fields.heldEmail
    /// Somebody typed and it differs from git: the settings screen's one unsaved edit (`SettingsDialog.escapeOut`) and
    /// what both Saves are lit by (`GLOBAL`: `filled && dirty`; `REPOSITORY OVERRIDE`: `state === "ready" && dirty`).
    /// `touched` is asked first — git answers late, answers again, and empties the boxes on the way to another
    /// repository, none of which is an edit — so a resting screen never stands on the comparison: `differs` is not
    /// even evaluated while the boxes hold git's answer. Compared alone, `filled && differs` can light in a real window
    /// over boxes holding git's own answer while headless stays dark (it rides on the bindings' evaluation order).
    /// Checked by `settings-escape` (`save=false`) and `settings-leave` (`save=true`).
    readonly property bool dirty: fields.touched && fields.differs

    /// What `load()` fills the boxes from: what git holds now, wherever the caller reads it.
    property string heldName: AppBackend.identityName
    property string heldEmail: AppBackend.identityEmail

    /// What an empty box stands for: an example for the global pair; a repository's override says `inherited`, the
    /// value it falls back to being said under the boxes (`SettingsRepoPane`).
    property string namePlaceholder: qsTr("Ada Lovelace")
    property string emailPlaceholder: qsTr("ada@example.com")

    /// The check beside one box, shown only when the save half-landed (both landing says nothing).
    property bool nameMarked: AppBackend.identityUnsaved && AppBackend.identityNameSaved
    property bool emailMarked: AppBackend.identityUnsaved && AppBackend.identityEmailSaved

    /// git's own words, unedited; a sentence of our own where a write did not take and git raised nothing.
    property string errorText: AppBackend.identityError !== ""
                               ? AppBackend.identityError
                               : AppBackend.identityUnsaved
                                 ? qsTr("git still reports a different identity. A setting in the repository this window was started in can sit over this one.")
                                 : ""

    /// The line over the boxes (what a thing is goes first — `SettingsSection`). The default, for the
    /// gate, says how far the write reaches; the settings screen's warning says that, so there it only names the keys.
    property string note: qsTr("Saved for every repository on this computer (user.name and user.email).")

    /// Enter was pressed in one of the boxes.
    signal submitted()

    /// A person typed in one of the boxes — from `textEdited`, so `load()` filling them raises nothing (as
    /// `AppCombo.wanted`).
    signal edited()

    /// Somebody typed since the last `load()` (see `dirty`).
    property bool touched: false
    // Through `Connections`: an `onEdited` in this body would be replaced by the caller's (`SettingsRepoPane` writes
    // one), and die silently.
    Connections {
        target: fields
        function onEdited() { fields.touched = true }
    }
    // Untouched boxes follow git's late answers: without this, an answer arriving after the screen opened would read
    // as an edit, and the way out would stay shut for good. **From the form's completion on**: an answer the form is
    // built over arrives as its first value, inside the first evaluation of `differs` — a load there writes the box
    // that evaluation is reading (`Binding loop detected for property "differs"`, a form built after git answered).
    // Every owner loads the boxes as it opens them, so nothing is lost by waiting.
    property bool completed: false
    Component.onCompleted: fields.completed = true
    onHeldNameChanged: if (fields.completed && !fields.touched) fields.load()
    onHeldEmailChanged: if (fields.completed && !fields.touched) fields.load()

    /// Fills the boxes from git's answer: on open, and whenever it moves under untouched boxes.
    function load() {
        nameField.text = fields.heldName
        emailField.text = fields.heldEmail
        fields.touched = false
    }
    /// The gate's caret (`IdentityDialog` alone): the settings screen opens with none (`SettingsDialog.onOpened`).
    function focusName() {
        nameField.forceActiveFocus()
    }
    /// Automation: types into the name box; `edited()` by hand, since code-set text raises no `textEdited`.
    function autoTypeName(text) {
        nameField.text = text
        fields.edited()
    }

    Layout.fillWidth: true
    spacing: Theme.spaceLg

    HelpText {
        text: fields.note
    }
    LabeledField {
        caption: qsTr("Name")
        RowLayout {
            Layout.fillWidth: true
            spacing: Theme.spaceSm
            FormField {
                id: nameField
                Layout.fillWidth: true
                placeholder: fields.namePlaceholder
                onAccepted: fields.submitted()
                onTextEdited: fields.edited()
                // The characters git drops from an author line; keeping them out keeps the config agreeing with
                // commits.
                validator: RegularExpressionValidator {
                    regularExpression: /[^<>\r\n]*/
                }
            }
            // `opacity`, not `visible`, so the field keeps its width.
            NavIcon {
                Layout.alignment: Qt.AlignVCenter
                kind: "check"
                tint: Theme.success
                opacity: fields.nameMarked ? 1 : 0
            }
        }
        // Why the Save waits, under the box it is about — as the remote dialog's name says its refusal.
        PlainTextLabel {
            visible: fields.nameRefused
            text: qsTr("Name needs a letter or number")
            color: Theme.warning
            font.pixelSize: Theme.fontSm
        }
    }
    LabeledField {
        caption: qsTr("Email address")
        RowLayout {
            Layout.fillWidth: true
            spacing: Theme.spaceSm
            FormField {
                id: emailField
                Layout.fillWidth: true
                placeholder: fields.emailPlaceholder
                onAccepted: fields.submitted()
                onTextEdited: fields.edited()
                validator: RegularExpressionValidator {
                    regularExpression: /[^<>\r\n]*/
                }
            }
            NavIcon {
                Layout.alignment: Qt.AlignVCenter
                kind: "check"
                tint: Theme.success
                opacity: fields.emailMarked ? 1 : 0
            }
        }
    }
    // The settings screen's one edit waiting for a Save, said beside that Save (デザイン規約 §可否・警告の出し場所); the
    // way out brings the reader here (`SettingsDialog.escapeOut`).
    CardText {
        Layout.fillWidth: true
        visible: fields.dirty
        color: Theme.warning
        text: qsTr("Not given to git yet.")
    }
    // A `CardText` so git's words can be taken away (デザイン規約 §右のペインの字は掴める).
    CardText {
        Layout.fillWidth: true
        visible: text !== ""
        color: Theme.danger
        text: fields.errorText
    }
}
