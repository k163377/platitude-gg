import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude
import platitude.ui
import platitude.ui.words

// Where a remote is written down — a name and a URL — or its URL corrected (デザイン規約 §リモートを書き留める). A
// dialog, because this is repository configuration (デザイン規約 §可否・警告の出し場所); a question that called it
// waits in its bar and comes back with the new remote picked (`PublishFlow`).
//
// The repository over there is made on the host's web page: git has no repository creation, and public / private
// exists only in a forge API (実装計画.md §1 スコープ外), so the answer under git alone is to have the URL of the
// repository made there typed in. One dialog adds and corrects — the two differ only in which field is already
// filled; renaming is the left menu's (both here would make one sheet two).
AppDialog {
    id: remoteDialog

    /// The remote being corrected; empty means one is being made.
    property string editing: ""
    /// Names this repository already has — git's own refusal of a duplicate would land after the dialog closed.
    property var taken: []
    /// Whether this remote is origin (`RepoTab.markedOrigin`), and whether that mark is this repository's own: one
    /// set for every repository cannot be cleared here, git having no local spelling for "not set".
    property bool marked: false
    property bool markLocal: true

    /// The repository the remote is written down in: its rules for a name (`RepoTab.nameFault`) — a remote's
    /// tracking branches go under its name — and whether its refs are files (`refsAsFiles`).
    required property RepoTab repoTab
    /// What is typed, as git takes it: trimmed, and composed where git composes it (`GitFacts.namesComposed`).
    readonly property string wantedName: GitFacts.namesComposed() ? nameField.text.trim().normalize("NFC")
                                                                   : nameField.text.trim()
    readonly property string wantedUrl: urlField.text.trim()
    readonly property bool nameClashes:
        remoteDialog.editing === "" && remoteDialog.wantedName !== ""
        && remoteDialog.taken.indexOf(remoteDialog.wantedName) >= 0
    /// Why a name git's rules turn down is (`a b`, `x..y`, and `con` on Windows — `Words.nameFault`): said under the
    /// box, as the branch boxes say theirs, before the press rather than in a notice after the dialog closed.
    /// **`nameRulesSeq` is read on purpose**: a binding does not follow a slot call, and the path limit the dialog asks
    /// for as it opens lands after.
    readonly property string nameFault: {
        remoteDialog.repoTab.nameRulesSeq
        return remoteDialog.editing === "" && remoteDialog.wantedName !== ""
               ? Words.nameFault(remoteDialog.repoTab, "remote", remoteDialog.wantedName) : ""
    }
    readonly property bool nameRefused: remoteDialog.nameFault !== ""
    /// The remote whose name differs from the typed one only in letter case (`GitFacts.caseTwin`): git takes it, and a
    /// case-insensitive disk then mixes the two remotes' tracking branches. Said as the same name taken (user
    /// decision): on such a disk it is one. Where the refs are in a reftable, the two keep theirs apart.
    readonly property string caseTwin:
        remoteDialog.editing === "" && remoteDialog.wantedName !== "" && !remoteDialog.nameClashes
        && remoteDialog.repoTab.refsAsFiles ? GitFacts.caseTwin(remoteDialog.wantedName, remoteDialog.taken) : ""

    /// The remote was written down, the URL as typed: `git remote add` contacts nothing — an unreachable URL is
    /// registered with exit 0, and a wrong one shows only at the next push. The remote then stays: correcting what is
    /// there (this dialog's correction form) is the way back.
    signal submitted(string name, string url)
    /// The box was left changed. Its own signal: it writes config keys, not the remote.
    signal markChanged(string name, bool marked)

    /// The heading while a remote is corrected, naming it — one spelling for the words and the seat of its mark.
    function whereIs(name) {
        return qsTr("Where %1 is").arg(name)
    }
    function start(name, url, takenNames, marked, markLocal) {
        remoteDialog.editing = name
        remoteDialog.taken = takenNames
        remoteDialog.marked = marked === true
        remoteDialog.markLocal = markLocal !== false
        markBox.checked = remoteDialog.marked
        // `origin` only while there is no remote at all: the name clone gives the first one, and nothing to clash
        // with. With any remote the box is empty — a prefill would be a taken name or an invention — and the caret
        // goes to it (`onOpened`).
        nameField.text = name !== "" ? name : takenNames.length === 0 ? "origin" : ""
        urlField.text = url
        remoteDialog.open()
    }
    // The caret goes to the URL, unless the name is left to type.
    onOpened: {
        (remoteDialog.editing === "" && nameField.text === "" ? nameField : urlField).forceActiveFocus()
        // Where Git for Windows draws the whole path here, read as each dialog opens (`RepoTab.readNameRules`).
        remoteDialog.repoTab.readNameRules()
    }

    /// Automation: typing, which no injected key reaches offscreen. An empty half leaves what `start` put there.
    function setFields(name, url) {
        if (name !== "")
            nameField.text = name
        if (url !== "")
            urlField.text = url
    }

    function submit() {
        if (!actions.acceptEnabled)
            return
        const name = remoteDialog.editing !== "" ? remoteDialog.editing : remoteDialog.wantedName
        const url = remoteDialog.wantedUrl
        const marked = markBox.checked
        remoteDialog.close()
        remoteDialog.submitted(name, url)
        // After `submitted`: on the add form the remote exists only once that has run, and the write queue keeps
        // the order.
        if (markBox.offered && marked !== remoteDialog.marked)
            remoteDialog.markChanged(name, marked)
    }

    contentItem: ColumnLayout {
        spacing: Theme.spaceLg

        // The remote it corrects behind the cloud, a sign on the name (デザイン規約 §ref の種別「名前の印」) — a field,
        // since only one says where a name stands. `Add remote` is the bare word with no article (§長さ): it names
        // the kind about to be made. No chip either — `remote` is a noun here, where the chip rule
        // (§git 用語のコード表記) loosens by that one word. Every door to this form says the same words
        // (`Words.addRemote`).
        CardText {
            Layout.fillWidth: true
            text: remoteDialog.editing === "" ? qsTr("Add remote") : remoteDialog.whereIs(remoteDialog.editing)
            marks: remoteDialog.editing === "" ? []
                   : Words.marksOf(remoteDialog.whereIs, [[remoteDialog.editing, "remote"]])
            // A heading: a long name is cut at the name ceiling, whole under the hand (デザイン規約 §寸法「名前の天井」).
            holdsNames: true
            pixelSize: Theme.fontXl
            weight: Theme.fontWeightStrong
            ground: Theme.bgElevated
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            color: Theme.textSecondary
            // One line saying only what is asked. `the repository on your host` carries "it already exists over
            // there" in its article; that `git remote add` contacts nothing stays off screen (§長さ). Shared by the
            // add and correction forms, so it cannot tell someone correcting a URL to create anything.
            text: qsTr("Enter the URL of the repository on your host.")
        }

        // A corrected remote keeps its name: renaming belongs to the left menu.
        LabeledField {
            visible: remoteDialog.editing === ""
            caption: qsTr("Name")
            FormField {
                id: nameField
                Layout.fillWidth: true
                // Never a name Add would refuse (デザイン規約 §リモートを書き留める).
                placeholder: remoteDialog.taken.indexOf("origin") >= 0 ? "" : "origin"
                onAccepted: remoteDialog.submit()
            }
            PlainTextLabel {
                visible: remoteDialog.nameClashes || remoteDialog.nameRefused || remoteDialog.caseTwin !== ""
                text: remoteDialog.nameRefused ? remoteDialog.nameFault
                    : qsTr("Remote already exists")
                color: Theme.warning
                font.pixelSize: Theme.fontSm
            }
        }
        LabeledField {
            caption: qsTr("URL")
            FormField {
                id: urlField
                Layout.fillWidth: true
                placeholder: qsTr("git@github.com:you/your-repo.git")
                onAccepted: remoteDialog.submit()
            }
        }

        // Which remote is origin (both keys: `remote::OriginMarks`). Not on the first remote's add form: every push
        // goes there anyway. The words put `origin` first and the role in a parenthesised phrase (user decision — ask
        // before changing): `origin` is far better known than `default remote`, so the words stay even where a
        // remote is called `origin`; a phrase, not a name (§タイポグラフィ「丸括弧に入るのは『数』か『添え書きの句』だけ —— 名前は入れない」).
        // The line under it says only what the push side loses — `checkout.defaultRemote` only answers a `switch`
        // git refused as ambiguous. One mark only (one value per key): it moves by marking another, and only this box
        // takes it off. A mark from the global config cannot be taken off here (git has no local "unset"), so the
        // box stands out of reach and the line, in `warning`, names the one move left.
        ColumnLayout {
            id: markRow
            Layout.fillWidth: true
            spacing: 0
            visible: markBox.offered
            AppCheckBox {
                id: markBox
                readonly property bool offered: remoteDialog.editing !== "" || remoteDialog.taken.length > 0
                words: qsTr("Mark as origin (default remote)")
                enabled: remoteDialog.markLocal || !remoteDialog.marked
            }
            Label {
                Layout.fillWidth: true
                // Under the box's words: past the box and its step (`AppCheckBox`).
                leftPadding: Theme.iconMd + Theme.spaceXs
                wrapMode: Text.Wrap
                font.pixelSize: Theme.fontSm
                color: markBox.enabled ? Theme.textSecondary : Theme.warning
                text: !markBox.enabled
                      ? qsTr("Set for every repository — marking another remote is what moves it.")
                      : markBox.checked
                        ? qsTr("Each branch goes back to pushing where it tracks.")
                        : qsTr("Every branch pushes here, whatever it tracks.")
            }
        }

        DialogActions {
            id: actions
            cancelText: Words.cancel
            acceptKind: remoteDialog.editing === "" ? "plus" : "check"
            acceptText: remoteDialog.editing === "" ? qsTr("Add") : qsTr("Save")
            acceptEnabled: remoteDialog.wantedUrl !== ""
                           && (remoteDialog.editing !== ""
                               || (remoteDialog.wantedName !== ""
                                   && !remoteDialog.nameClashes && !remoteDialog.nameRefused
                                   && remoteDialog.caseTwin === ""))
            onCancelled: remoteDialog.close()
            onAccepted: remoteDialog.submit()
        }
    }
}
