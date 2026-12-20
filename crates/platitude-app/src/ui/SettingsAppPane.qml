import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import platitude
import platitude.ui
import platitude.ui.face
import platitude.ui.words

// The settings screen's `Application` category: what Platitude GG keeps in its own settings file (規約 §設定の画面).
// One file per category, since a category is one place values are stored.
ColumnLayout {
    id: pane

    /// The page the avatar candidates are read off (its repository's authors).
    property var curPage: null

    /// The author an avatar's badge was pressed on, handed down by the screen for the entry.
    property string prefillName: ""
    property string prefillEmail: ""

    /// The number boxes' width: their share of the chapter column, which the pane fills (`Theme.settingsBoxShare`).
    /// The REFRESH chapter's chooser takes it too.
    readonly property real boxWidth: pane.width * Theme.settingsBoxShare
    /// The narrowest the pane lays out at (`SettingsDialog.chapterFloor`): the `Current worktree` row, whose three
    /// boxes (its word stands in the chooser's width) take shares of the pane while its two words and five gaps do not,
    /// and a pixel a box on top — the boxes are laid out in whole pixels. Read off those words, not the row's width,
    /// which follows the pane's: under this floor the pane takes the row's width and the row the pane's, and the two
    /// step down a polish pass at a time.
    readonly property real floorWidth: (refreshTo.implicitWidth + refreshSeconds.implicitWidth
                                        + 5 * refreshRow.spacing + 3) / (1 - 3 * Theme.settingsBoxShare)

    /// Enter in one of the number fields. The way out belongs to the screen, so it is asked for.
    signal accepted()

    /// Stands in for the pointer on one row's Remove, which headless cannot inject.
    property int pointedAtRow: -1

    /// What the avatar verbs (finished by `WindowAutoActDriver`) wait on — the list's output side.
    readonly property int autoAvatarRows: avatarRepeater.count
    readonly property bool autoAvatarComboOpen: avatarWho.popup.opened
    /// Whether this category is showing, for the verb that presses the rail — reading back the screen's `category`
    /// would report the run's own press.
    readonly property bool autoAppShown: fetchField.visible
    /// The version chip can be grabbed (`CodeChip.grabbable`), which a picture cannot show.
    readonly property bool autoVersionGrabbed: gitVersionChip.grabbed
    function autoAvatarRowLit(at) {
        const row = avatarRepeater.itemAt(at)
        return !!row && row.lit
    }
    function autoAvatarRowPainted(at) {
        const row = avatarRepeater.itemAt(at)
        return !!row && row.pictureReady()
    }
    /// Through the press's own door (`AppCombo.pressField`), including its turn of the loop before the list.
    function autoAvatarOfferCombo() {
        avatarWho.pressField()
    }
    /// Typing into that box and Enter, which the offscreen platform does not deliver: the text goes where typing
    /// writes it (`AppCombo.wanted`, as `focusPrefill` does), and Enter is the box's own `accepted` (`tst_appcombo`).
    function autoTypeAvatarWho(who) {
        avatarWho.wanted = who
        avatarWho.editText = who
    }
    function autoEnterAvatarWho() {
        avatarWho.accepted()
    }
    /// Whether the keyboard stands on `Choose avatar…` (`focusPrefill`).
    readonly property bool autoChooseAvatarFocused: chooseAvatar.activeFocus
    /// `visible`, not `opened`: a `FileDialog` is a platform window, not a `Popup` — and it is in neither PNG.
    readonly property bool autoAvatarPickerOpen: avatarPicker.visible
    /// Why the last file was not taken, as the chapter says it — nothing while it says nothing.
    readonly property string autoAvatarRefusal: avatarRefusal.visible ? avatarRefusal.text : ""
    /// Runs the row's hold to its end. False where the list has no such row yet, or its button takes no press yet,
    /// so the caller waits for it.
    function autoAvatarHoldRemove(at) {
        const row = avatarRepeater.itemAt(at)
        return row !== null && row.holdRemove()
    }

    /// Assignments as the settings file holds them (`AppBackend.avatars` — `{email, name, url}`). A picture filed
    /// under no name is shown by its address.
    readonly property var assigned: AppBackend.avatars.map(assignment => ({
        email: assignment.email,
        name: assignment.name !== "" ? assignment.name : assignment.email,
        url: assignment.url
    }))

    /// Who the entry offers, read once as the screen opens — bound, it would reorder under an open popup as the
    /// graph moves.
    property var authorChoices: []
    function readAuthorChoices() {
        // `GraphModel.author_choices` dedupes, sorts and formats, with the prefill so its address shows once.
        pane.authorChoices = pane.curPage
                           ? pane.curPage.pageGraph.authorChoices(pane.prefillName, pane.prefillEmail)
                           : pane.prefillEmail !== ""
                             ? [GitFacts.identityText(pane.prefillName, pane.prefillEmail)] : []
    }

    /// The address and name the picker files under, split out of the entry: `Name <address>`, or either half typed
    /// alone (`platitude_core::trailers::split_identity`).
    readonly property var chosen: GitFacts.identityOf(avatarWho.wanted)
    /// The one body the button and the box's Enter share, guarded as the button is: a picker opened over nobody
    /// would file against an empty address. Headless `avatar-enter`.
    function openAvatarPicker() {
        if (pane.chosen.email === "")
            return
        avatarPicker.open()
    }

    /// The version git printed, in git's own spelling — the chip at the head of the line. Empty where git printed
    /// none.
    readonly property string gitPathChip:
        AppBackend.gitPathState === "ok" || AppBackend.gitPathState === "old"
        ? "git " + AppBackend.gitPathVersion : ""
    /// What the git at the path said, as one sentence — empty where the chip says it all. The version chip is its
    /// subject (user decision): a chip floating alone over a paragraph reads as an unfinished lead-in. The words live
    /// here (rules-refs/app-ui.md「Rust に文言を置かない」); `version::Probe` sends which answer it was. The two
    /// `missing` sentences differ: an empty box means the git on PATH, a written path is a file that is not there —
    /// mixing them sends the reader to fix the wrong thing. A git that ran and is not git is given git's or the OS's
    /// own words.
    readonly property string gitPathWord: {
        switch (AppBackend.gitPathState) {
        case "checking":
            return qsTr("Asking for the version…")
        case "ok":
            // The chip alone is the whole answer: with one version on the line, a sentence about it says it twice.
            return ""
        case "old":
            // The `OLD GIT` badge's words, less the version the chip carries (規約 §git が無い時・古い時).
            return qsTr("is older than the %1 this app is built for.").arg(AppBackend.minimumGit)
        case "missing":
            return AppBackend.gitPath === "" ? qsTr("git was not found on PATH.")
                                             : qsTr("Nothing to run at that path.")
        case "failed":
            return AppBackend.gitPathError
        }
        return ""
    }
    /// `warning` where git is old, and not dropped a step (`fontMd`): a warning is no footnote. `danger` where git did
    /// not answer; otherwise the help text's ink — a version that came back is ordinary (規約 §状態).
    readonly property color gitPathInk: {
        switch (AppBackend.gitPathState) {
        case "old":
            return Theme.warning
        case "missing":
        case "failed":
            return Theme.danger
        }
        return Theme.textSecondary
    }

    /// The git box's state in one reading — shown, stored, and what the binary said — none of it readable off a
    /// picture. Automation-only, the same exposure as `GraphPane.view` (rules-refs/app-ui.md).
    function gitPathTally() {
        // The flags stay together, ahead of `state=`: each verb-table row claims a run of them as one substring
        // (`verify::verbs`). `named` is a placeholder there at all — `native` alone passes an empty one. `native` is a
        // backslash (Windows' own separator) in what the box shows, its value or its placeholder (規約 §パスの区切り).
        // `answered` folds `ok` and `old` so the supported minimum and the newest git read alike. `runs` is the window
        // naming the version the box's git answered, `waits` that git coming into force on the way out, `undo` the
        // button that takes the change back standing, `told` its tip out.
        return "shown=" + gitPathField.text + " stored=" + AppBackend.gitPath
             + " named=" + (gitPathField.placeholder !== "")
             + " native=" + (gitPathField.text.includes("\\") || gitPathField.placeholder.includes("\\"))
             + " answered=" + (AppBackend.gitPathState === "ok" || AppBackend.gitPathState === "old")
             + " runs=" + (AppBackend.gitVersion === AppBackend.gitPathVersion)
             + " waits=" + AppBackend.gitPathWaits
             + " undo=" + gitUndo.visible
             + " told=" + pane.autoGitUndoTold
             + " state=" + AppBackend.gitPathState
             + " version=" + AppBackend.gitPathVersion
             + " inUse=" + AppBackend.gitVersion
    }
    /// Opens the chooser beside a git — on a machine with several, the nearest useful start: the one the box names.
    function openGitPicker() {
        const near = GitFacts.folderUrlOf(gitPathField.text !== "" ? gitPathField.text : gitPathField.placeholder)
        if (near !== "")
            gitPicker.currentFolder = near
        gitPicker.open()
    }

    /// The chooser's answer, a `file:` URL, put in the box and written — the box's one way in besides the store.
    function takeGitPick(url) {
        gitPathField.text = GitFacts.pickedPath(url)
        pane.applyGitPath()
    }
    /// What the git box held as the screen opened, which the way out has not changed yet: where `Undo` puts it back
    /// (user decision — ask before changing). The path it held is nothing a reader remembers, and an empty box cannot
    /// be chosen again.
    property string gitPathOpened: ""
    /// The same, as the box showed it: an empty one names the git on PATH.
    readonly property string gitPathBefore: pane.gitPathOpened !== "" ? pane.gitPathOpened : AppBackend.gitOnPath
    /// Where `Undo` goes, which its one word has no room for (user decision).
    function undoSentence(path) {
        return qsTr("Goes back to the previous git — %1").arg(path)
    }
    function undoGitPath() {
        gitPathField.text = pane.gitPathOpened
        pane.applyGitPath()
    }
    /// Answers in the chooser's place, through its door (`url` from `Harness.fileUrl`): the box spells a path only as
    /// the chooser's answer reads — a bare path would photograph a box spelled with `\` on Windows. Writing
    /// `AppBackend.gitPath` straight would pass with the wiring cut (app-ui.md §UI 自動化).
    function autoPickGitPath(url) {
        pane.takeGitPick(url)
    }
    function autoPressGitUndo() {
        gitUndo.click()
    }
    /// The hand over that button, and whether its tip is out with the path it goes back to.
    function autoPointGitUndo() {
        gitUndo.pointedAt = true
    }
    readonly property bool autoGitUndoTold: gitUndo.tipShown && gitUndo.tip.endsWith(pane.gitPathBefore)

    /// The count's box, typed the way a hand leaves a box: the text, then the edit finished. Empty is the default.
    function autoTypeProcesses(concurrency) {
        concurrencyField.text = concurrency
        pane.applyConcurrency()
    }
    /// What the store holds for that chapter: the count and whether it is this machine's default (the number itself
    /// varies by machine).
    function processesTally() {
        return "concurrency=" + AppBackend.gitConcurrency
               + " default=" + (AppBackend.gitConcurrency === AppBackend.gitConcurrencyDefault)
    }
    /// The `REFRESH` chapter worked the way a hand works it: this repository's two boxes, the worktrees' reading
    /// through the chooser's own door (`pickWorktreesReading`), then the boxes that reading shows — the two bounds, or
    /// the one interval. An empty part is left alone.
    function autoTypeRefresh(floor, ceiling, reading, first, second) {
        if (floor !== "" || ceiling !== "") {
            if (floor !== "")
                refreshFloorField.text = floor
            if (ceiling !== "")
                refreshCeilingField.text = ceiling
            pane.applyRefreshBounds()
        }
        if (reading !== "")
            pane.pickWorktreesReading(pane.worktreesValues.indexOf(reading))
        if (AppBackend.worktreesReading === "fixed" && first !== "") {
            worktreesField.text = first
            pane.applyWorktrees()
        } else if (AppBackend.worktreesReading === "auto" && (first !== "" || second !== "")) {
            if (first !== "")
                worktreesFloorField.text = first
            if (second !== "")
                worktreesCeilingField.text = second
            pane.applyWorktreesBounds()
        }
    }
    /// The four bound boxes holding these texts as the way out is taken: typed and never finished, an empty one
    /// emptied — a validator with a floor sends no `editingFinished` for an empty box, so only the way out writes it.
    function autoLeaveBounds(floor, ceiling, first, second) {
        refreshFloorField.text = floor
        refreshCeilingField.text = ceiling
        worktreesFloorField.text = first
        worktreesCeilingField.text = second
    }
    /// What the store holds for that chapter.
    function refreshStore() {
        return "refresh=" + AppBackend.refreshFloorSecs + "-" + AppBackend.refreshCeilingSecs
               + " worktrees=" + AppBackend.worktreesReading
               + " worktrees_bounds=" + AppBackend.worktreesFloorSecs + "-" + AppBackend.worktreesCeilingSecs
               + " worktrees_secs=" + AppBackend.worktreesIntervalSecs
    }
    /// The store, with what the chooser shows and which boxes stand beside it — a box that is not there is an absence
    /// a picture leaves to the eye.
    function refreshTally() {
        const boxes = worktreesFloorField.visible ? "bounds" : worktreesField.visible ? "every" : "none"
        return pane.refreshStore() + " shown=" + worktreesChooser.wanted + " boxes=" + boxes
    }

    /// The readings and their words at matching indexes (`settings::WorktreesReading::word`).
    readonly property var worktreesValues: ["auto", "fixed", "off"]
    readonly property var worktreesWords: [qsTr("Automatic"), qsTr("Fixed"), qsTr("Off")]
    /// Picking the row at `index`; the chooser's handler is one line onto it, so a run takes the same road as a hand.
    /// The box's number goes with it, so a number typed and not yet finished is not lost to the pick.
    function pickWorktreesReading(index) {
        if (index < 0)
            return
        AppBackend.setWorktreesReading(pane.worktreesValues[index],
                                       worktreesField.text === "" ? 0 : Number(worktreesField.text))
        worktreesField.text = String(AppBackend.worktreesIntervalSecs)
    }

    /// Puts the fields back to what the store says, for the screen that just opened.
    function load() {
        fetchField.text = AppBackend.autoFetchMinutes > 0 ? String(AppBackend.autoFetchMinutes) : ""
        concurrencyField.text = String(AppBackend.gitConcurrency)
        pane.showRefreshBounds()
        pane.showWorktreesBounds()
        worktreesField.text = String(AppBackend.worktreesIntervalSecs)
        wholeHistoryBox.checked = AppBackend.initialCommits === 0
        commitsField.text = AppBackend.initialCommits > 0 ? String(AppBackend.initialCommits) : ""
        gitPathField.text = AppBackend.gitPath
        pane.gitPathOpened = AppBackend.gitPath
        // One `git --version` for the path shown, on every opening: the file on disk can change with nobody retyping.
        // A path that does not answer is said in red under the box, in words the reader can act on — at startup it
        // only fell back to PATH's git (`hub::life::resolve_git`), since this screen lies past the startup gate.
        AppBackend.openGitPathScreen()
        pane.readAuthorChoices()
    }
    /// Opened from an avatar, the entry is filled and focus goes to choosing the picture — the only focus this
    /// screen places as it opens (`SettingsDialog.onOpened`).
    function focusPrefill() {
        if (pane.prefillEmail === "") {
            avatarWho.wanted = ""
            avatarWho.editText = ""
            return
        }
        const who = GitFacts.identityText(pane.prefillName, pane.prefillEmail)
        avatarWho.wanted = who
        avatarWho.editText = who
        chooseAvatar.forceActiveFocus()
    }

    // Empty is off.
    function applyFetch() {
        AppBackend.setAutoFetchMinutes(fetchField.text === "" ? 0 : Number(fetchField.text))
    }
    // Empty is the default (zero at once is meaningless). Also written from `applyFields`: a validator with a floor
    // rejects an empty string, so `onEditingFinished` never fires for an emptied field.
    function applyConcurrency() {
        AppBackend.setGitConcurrency(concurrencyField.text === "" ? 0 : Number(concurrencyField.text))
    }
    // The fixed interval, kept whichever reading is chosen. Empty keeps the number held, and the box shows it again.
    function applyWorktrees() {
        AppBackend.setWorktreesReading(AppBackend.worktreesReading,
                                       worktreesField.text === "" ? 0 : Number(worktreesField.text))
        worktreesField.text = String(AppBackend.worktreesIntervalSecs)
    }
    // A pair is written whole: the ceiling is held to the floor by core (`session::PaceSecs`), so its boxes
    // show what came back. Empty is that bound's default. Each pair puts back only its own boxes — the way out writes
    // one pair after the other, and the second's boxes may hold an edit nobody finished.
    function applyRefreshBounds() {
        AppBackend.setRefreshBounds(pane.boxSecs(refreshFloorField), pane.boxSecs(refreshCeilingField))
        pane.showRefreshBounds()
    }
    function applyWorktreesBounds() {
        AppBackend.setWorktreesBounds(pane.boxSecs(worktreesFloorField), pane.boxSecs(worktreesCeilingField))
        pane.showWorktreesBounds()
    }
    function boxSecs(field) {
        return field.text === "" ? 0 : Number(field.text)
    }
    function showRefreshBounds() {
        refreshFloorField.text = String(AppBackend.refreshFloorSecs)
        refreshCeilingField.text = String(AppBackend.refreshCeilingSecs)
    }
    function showWorktreesBounds() {
        worktreesFloorField.text = String(AppBackend.worktreesFloorSecs)
        worktreesCeilingField.text = String(AppBackend.worktreesCeilingSecs)
    }
    // Two controls, one value: the box asks for no window at all (core's `0`); the field answers only while the box
    // is clear, empty being the default. Written from `applyFields` too, as `applyConcurrency` is.
    function applyCommits() {
        AppBackend.setInitialCommits(wholeHistoryBox.checked ? 0
                                     : commitsField.text === "" ? AppBackend.initialCommitsDefault
                                     : Number(commitsField.text))
    }
    // Writing the path also asks the binary. Empty is an answer (the git `PATH` resolves), so nothing is guarded.
    function applyGitPath() {
        AppBackend.setGitPath(gitPathField.text)
    }
    /// Writes every field, for the way out of the screen. The one writer of an emptied number box whose validator has a
    /// floor (`Initial commits`, the fetch's `Interval`, …): empty is Intermediate there, so Qt sends no
    /// `editingFinished` on Enter or on focus out.
    function applyFields() {
        pane.applyFetch()
        pane.applyRefreshBounds()
        pane.applyWorktrees()
        pane.applyWorktreesBounds()
        pane.applyConcurrency()
        pane.applyCommits()
        pane.applyGitPath()
    }

    Layout.fillWidth: true
    spacing: Theme.spaceXl

    HelpText {
        text: qsTr("Kept by Platitude GG in its own settings file. Nothing here is written to your git configuration.")
    }

    // Which git this app runs (user decision — ask before changing): on a machine with several, the reader picks the
    // one. One box and, under it, what the binary at that path answered. First, because every other chapter decides
    // how often and how much to ask, and this one whom all of it is asked of. Global only: no repository overrides it
    // yet (P3-確認事項 §app). Order (user decision): help → box → the version line → what closing does, `Undo` beside
    // the two. Headless: `settings-git-path` / `settings-git-leave`.
    //
    // A git that answers comes into force as the screen closes, an old one too, and the tab in front is opened again
    // on it (`AppBackend::leave_settings`, `TabsModel::reopen`): no press to apply, no restart, nothing held meanwhile
    // (user decision — ask before changing).
    SettingsSection {
        caption: qsTr("GIT EXECUTABLE")
        HelpText {
            // Wording follows other GUIs (four looked at): none says "which git to run", so the first sentence opens
            // on the term of art; the heading `GIT EXECUTABLE` matches two of them. The answer always stands under
            // the box, so no `Test` button (IntelliJ has one).
            text: qsTr("Path to the git executable this app runs, in every repository. Empty is the one found on PATH, which the box names.")
        }
        // The box is the chooser (user decision — ask before changing) — a typed path one letter wrong names a binary
        // that is not there. It keeps a typing box's ground (user decision), the one exception to §選ぶ欄と打つ欄: bare
        // among grounded boxes it reads as disabled.
        // Full width: a path has no fixed length (デザイン規約 §レイアウト初期値).
        FormField {
            id: gitPathField
            Layout.fillWidth: true
            choosing: true
            // The git an empty box means (`Hub::path_git`), given as the resolved path itself: "the git on PATH" is
            // nowhere a reader can look. It is the first on PATH — Git for Windows' launcher on a stock install.
            // Spelled with `/` where it comes in (規約 §パスの区切り).
            placeholder: AppBackend.gitOnPath
            onPicking: pane.openGitPicker()
        }
        // `Undo` stands in the middle of the lines it is about, as a notice's `OK` does (`NoticeBar`): what the change
        // comes to, and the way back from it (user decision — ask before changing).
        RowLayout {
            Layout.fillWidth: true
            spacing: Theme.spaceMd
            visible: pane.gitPathChip !== "" || pane.gitPathWord !== ""
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Theme.spaceXs
                // What the git at that path said (`version::Probe`), below the box: the explanation above, what is
                // true now below (`SettingsSection`). The version wears the chip (規約 §git 用語のコード表記) — a bare
                // lowercase `git` opening a line reads as a typo. One line beside the chip: a chip cannot flow inside
                // wrapping text (rich text would drop 同 §'s decision), so a longer sentence would hang its second line
                // off the chip's right edge.
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Theme.spaceXs
                    CodeChip {
                        id: gitVersionChip
                        spells: "command"
                        visible: pane.gitPathChip !== ""
                        word: pane.gitPathChip
                        tint: pane.gitPathInk
                        // The one chip in this window that is a value, not decoration — a field like every word in
                        // the column (`SettingsDialog`): its spelling is what a reader copies into a bug report.
                        grabbable: true
                        // On the sentence's first line — the tail may wrap to two — both on one baseline: the two
                        // hang from the top and the one whose word stands higher comes down (`WordFace.baselineDrop`).
                        Layout.alignment: Qt.AlignTop
                        Layout.topMargin: gitVersionWords.visible
                                          ? WordFace.baselineDrop(gitVersionChip.baselineOffset,
                                                                  gitVersionWords.baselineOffset) : 0
                    }
                    CardText {
                        id: gitVersionWords
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignTop
                        Layout.topMargin: gitVersionChip.visible
                                          ? WordFace.baselineDrop(gitVersionWords.baselineOffset,
                                                                  gitVersionChip.baselineOffset) : 0
                        visible: pane.gitPathWord !== ""
                        color: pane.gitPathInk
                        pixelSize: Theme.fontMd
                        text: pane.gitPathWord
                    }
                }
                // What the way out does with the choice above, and why, while there is one it has to take (user
                // decision — ask before changing): the tab in front is read again from the start. With no tab open
                // nothing is read again, and nothing is said.
                CardText {
                    Layout.fillWidth: true
                    visible: AppBackend.gitPathWaits && pane.curPage !== null
                    color: Theme.warning
                    pixelSize: Theme.fontMd
                    text: qsTr("When you close the settings, the current tab reloads to use this git.")
                }
            }
            ActionButton {
                id: gitUndo
                Layout.alignment: Qt.AlignVCenter
                implicitHeight: Theme.controlHeight
                visible: AppBackend.gitPath !== pane.gitPathOpened
                words: qsTr("Undo")
                tip: pane.undoSentence(pane.gitPathBefore)
                readonly property var tipMarks: Words.marksOf(pane.undoSentence, [[pane.gitPathBefore, "file"]])
                // A plain frame in a form (rules-refs/app-ui.md「肯定側のボタンは枠で名乗り」).
                frameColor: Theme.borderDefault
                activeFocusOnTab: true
                onActivated: pane.undoGitPath()
            }
        }

        FileDialog {
            id: gitPicker
            title: qsTr("Choose git")
            // The folder is set on the way in (`openGitPicker`), not bound: a dialog re-homing itself mid-walk would
            // take the reader's place away. No name filter: git has no extension off Windows, a wrapper script is fine,
            // and the version written back says whether the choice was a git.
            onAccepted: pane.takeGitPick(selectedFile.toString())
        }
    }

    SettingsSection {
        caption: qsTr("AUTOMATIC FETCH")
        HelpText {
            text: qsTr("Runs git fetch --prune on every open repository, at most once per interval. Empty means off; %1 minutes is the longest interval.")
                  .arg(AppBackend.autoFetchMaxMinutes)
        }
        LabeledField {
            caption: qsTr("Interval")
            RowLayout {
                Layout.fillWidth: true
                spacing: Theme.spaceSm
                FormField {
                    id: fetchField
                    implicitWidth: pane.boxWidth
                    placeholder: qsTr("off")
                    inputMethodHints: Qt.ImhDigitsOnly
                    validator: IntValidator {
                        bottom: 1
                        top: AppBackend.autoFetchMaxMinutes
                    }
                    // On Enter or focus out — per keystroke would pass through "1" on the way to "10".
                    onEditingFinished: pane.applyFetch()
                    onAccepted: pane.accepted()
                }
                // A field one line long, as the value beside it is: a `CardText` files the face's leading under its
                // line, so centred beside the value the unit stands half of it high (3px on macOS).
                LineText {
                    text: qsTr("minutes")
                    color: Theme.textSecondary
                }
                Item { Layout.fillWidth: true }
            }
        }
    }

    // Beside the fetch: the other thing done on its own while a repository is open (`session::pace`). Said once at the
    // head, before both rows (`SettingsSection`). Never "a higher ceiling makes it lighter": where the
    // machine cannot keep up, the range is only a target. A file with no reading key reads `Automatic`, the fixed
    // interval kept for a return to `Fixed`. Headless: `settings-refresh <floor>:<ceiling>:<reading>:<first>:<second>`
    // / `settings-refresh-leave` (each pair puts back only its own boxes).
    SettingsSection {
        caption: qsTr("REFRESH")
        HelpText {
            text: qsTr("Applies to all repositories. Automatic intervals adapt to how long refreshes take. Shorter intervals update sooner but use more resources.")
        }
        // Both rows are a mode, then its boxes, in the same columns. This worktree is always read automatically, so its
        // mode is a word standing where the other row's chooser stands, its letters where the chooser's letters are —
        // not a disabled chooser, nor an item nobody can pick.
        LabeledField {
            caption: qsTr("Current worktree")
            // `floorWidth` counts this row's boxes, words and gaps: a part added or taken away here is one there too.
            RowLayout {
                id: refreshRow
                Layout.fillWidth: true
                spacing: Theme.spaceSm
                LineText {
                    Layout.leftMargin: worktreesChooser.leftPadding + worktreesChooser.contentItem.leftPadding
                    Layout.preferredWidth: worktreesChooser.implicitWidth - Layout.leftMargin
                    text: qsTr("Automatic")
                    color: Theme.textPrimary
                }
                FormField {
                    id: refreshFloorField
                    implicitWidth: pane.boxWidth
                    inputMethodHints: Qt.ImhDigitsOnly
                    validator: IntValidator {
                        bottom: AppBackend.paceMinSecs
                        top: AppBackend.paceMaxSecs
                    }
                    onEditingFinished: pane.applyRefreshBounds()
                    onAccepted: pane.accepted()
                }
                LineText {
                    id: refreshTo
                    text: qsTr("to")
                    color: Theme.textSecondary
                }
                FormField {
                    id: refreshCeilingField
                    implicitWidth: pane.boxWidth
                    inputMethodHints: Qt.ImhDigitsOnly
                    validator: IntValidator {
                        bottom: AppBackend.paceMinSecs
                        top: AppBackend.paceMaxSecs
                    }
                    onEditingFinished: pane.applyRefreshBounds()
                    onAccepted: pane.accepted()
                }
                LineText {
                    id: refreshSeconds
                    text: qsTr("seconds")
                    color: Theme.textSecondary
                }
                Item { Layout.fillWidth: true }
            }
        }
        LabeledField {
            caption: qsTr("Other worktrees")
            RowLayout {
                Layout.fillWidth: true
                spacing: Theme.spaceSm
                // Picking only: these three are the whole set (デザイン規約 §選ぶ欄と打つ欄).
                AppCombo {
                    id: worktreesChooser
                    implicitWidth: pane.boxWidth
                    pickOnly: true
                    model: pane.worktreesWords
                    wanted: pane.worktreesWords[Math.max(0, pane.worktreesValues.indexOf(AppBackend.worktreesReading))]
                    onActivated: index => pane.pickWorktreesReading(index)
                }
                // Each reading shows only the boxes it reads: the two bounds, the one interval, or none — `Off`
                // reads no worktree at all, and a number or a unit beside it would say otherwise.
                FormField {
                    id: worktreesFloorField
                    visible: AppBackend.worktreesReading === "auto"
                    implicitWidth: pane.boxWidth
                    inputMethodHints: Qt.ImhDigitsOnly
                    validator: IntValidator {
                        bottom: AppBackend.paceMinSecs
                        top: AppBackend.paceMaxSecs
                    }
                    onEditingFinished: pane.applyWorktreesBounds()
                    onAccepted: pane.accepted()
                }
                LineText {
                    visible: worktreesFloorField.visible
                    text: qsTr("to")
                    color: Theme.textSecondary
                }
                FormField {
                    id: worktreesCeilingField
                    visible: worktreesFloorField.visible
                    implicitWidth: pane.boxWidth
                    inputMethodHints: Qt.ImhDigitsOnly
                    validator: IntValidator {
                        bottom: AppBackend.paceMinSecs
                        top: AppBackend.paceMaxSecs
                    }
                    onEditingFinished: pane.applyWorktreesBounds()
                    onAccepted: pane.accepted()
                }
                FormField {
                    id: worktreesField
                    visible: AppBackend.worktreesReading === "fixed"
                    implicitWidth: pane.boxWidth
                    inputMethodHints: Qt.ImhDigitsOnly
                    validator: IntValidator {
                        bottom: AppBackend.worktreesIntervalMin
                        top: AppBackend.worktreesIntervalMax
                    }
                    onEditingFinished: pane.applyWorktrees()
                    onAccepted: pane.accepted()
                }
                LineText {
                    visible: worktreesFloorField.visible || worktreesField.visible
                    text: qsTr("seconds")
                    color: Theme.textSecondary
                }
                Item { Layout.fillWidth: true }
            }
        }
    }

    // Beside the fetch interval: the same kind of answer, about this machine (規約 §設定の画面). In force at once
    // (`Hub::set_git_concurrency`); empty is this machine's default (`process::default_concurrency`). Headless:
    // `settings-processes <n>`.
    SettingsSection {
        caption: qsTr("GIT PROCESSES")
        HelpText {
            text: qsTr("The number of git commands that may run in parallel, across all repositories. If set to 1, background refreshes and everything else run in sequence, so actions wait longer. The maximum is %1.")
                  .arg(AppBackend.gitConcurrencyMax)
        }
        LabeledField {
            caption: qsTr("In parallel")
            RowLayout {
                Layout.fillWidth: true
                spacing: Theme.spaceSm
                FormField {
                    id: concurrencyField
                    implicitWidth: pane.boxWidth
                    placeholder: String(AppBackend.gitConcurrencyDefault)
                    inputMethodHints: Qt.ImhDigitsOnly
                    validator: IntValidator {
                        bottom: 1
                        top: AppBackend.gitConcurrencyMax
                    }
                    onEditingFinished: pane.applyConcurrency()
                    onAccepted: pane.accepted()
                }
                LineText {
                    text: qsTr("commands")
                    color: Theme.textSecondary
                }
                Item { Layout.fillWidth: true }
            }
        }
    }

    // The number of commits a graph opens with (`session::DEFAULT_LOG_LIMIT` by default; floor and no ceiling,
    // `session::log_limit`): the `Initial commits` box and, under it, the `Load the whole history` box (user decision
    // — ask before changing). How the rest loads in steps is 規約 §グラフ・インタラクション定数「読み込み窓の切れ目」.
    SettingsSection {
        caption: qsTr("COMMIT GRAPH")
        HelpText {
            text: qsTr("How much history a graph opens with. The rest is loaded from the row at the bottom of it, a quarter of this at a time — with the whole history there is no such row. %1 is the smallest window.")
                  .arg(AppBackend.initialCommitsMin)
        }
        LabeledField {
            caption: qsTr("Initial commits")
            RowLayout {
                Layout.fillWidth: true
                spacing: Theme.spaceSm
                FormField {
                    id: commitsField
                    implicitWidth: pane.boxWidth
                    // Disabled, not cleared, under the whole history (§無効): unchecking gives the number back.
                    enabled: !wholeHistoryBox.checked
                    placeholder: String(AppBackend.initialCommitsDefault)
                    inputMethodHints: Qt.ImhDigitsOnly
                    // No top: the only ceiling is the property's own type (`session::log_limit`).
                    validator: IntValidator {
                        bottom: AppBackend.initialCommitsMin
                    }
                    onEditingFinished: pane.applyCommits()
                    onAccepted: pane.accepted()
                }
                LineText {
                    text: qsTr("commits")
                    color: commitsField.enabled ? Theme.textSecondary : Theme.textMuted
                }
                Item { Layout.fillWidth: true }
            }
        }
        // The whole history is said by a box (user decision — ask before changing): a yes or no, and the number box
        // takes numbers only — empty there already means the default, its placeholder showing it. Checked, the number
        // box is disabled keeping what was typed, and the graph's tail footer does not appear at all.
        AppCheckBox {
            id: wholeHistoryBox
            words: qsTr("Load the whole history")
            // `onToggled`, not `onCheckedChanged`: that would also fire for `load()` putting the box back, and write.
            onToggled: pane.applyCommits()
        }
    }

    // The one place avatars are assigned, replaced and removed (the other way in is a face's pen, `AvatarButton`). A
    // picture is written the moment it is picked: this chapter has no Save. The list is a table — face, name, address,
    // `Remove` — whose name column is shared, so every address starts on one x (`AvatarAssignRow`).
    SettingsSection {
        caption: qsTr("AVATARS")
        HelpText {
            text: qsTr("An avatar for anyone whose commits you read. The list offers this repository's authors. Nothing is fetched: it comes from one of your own files, copied in beside these settings.")
        }
        Repeater {
            id: avatarRepeater
            /// The widest row's name, so every address starts on the same x (as `AppMenu.codeColW`). Settled by the
            /// rows' own seat changes: a binding re-runs only on `count`, and a same-size reassignment replaces every
            /// row.
            property real nameColW: 0
            function settleNameColW() {
                let widest = 0
                for (let i = 0; i < avatarRepeater.count; i++) {
                    const row = avatarRepeater.itemAt(i)
                    if (row && row.nameSeat !== undefined)
                        widest = Math.max(widest, row.nameSeat)
                }
                nameColW = widest
            }
            onItemRemoved: settleNameColW()
            model: pane.assigned
            delegate: AvatarAssignRow {
                Layout.fillWidth: true
                nameColW: avatarRepeater.nameColW
                pointedAtRow: pane.pointedAtRow
                onNameSeatChanged: avatarRepeater.settleNameColW()
                onRemoveAccepted: (email, url) => leaving.accept(email, url)
                onRemoveLanded: email => leaving.give(email)
            }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: Theme.spaceSm
            AppCombo {
                id: avatarWho
                Layout.fillWidth: true
                placeholder: qsTr("name or email")
                model: pane.authorChoices
                // Enter opens the picker, as the button beside it does (user decision — ask before changing): once the
                // name is settled, choosing the picture is all this row can do. Nothing while no name is there, the
                // same condition that lowers the button. The git box's Enter rule (`FormField.answerKey`) for a box
                // that also takes typing.
                onSubmitted: pane.openAvatarPicker()
            }
            ActionButton {
                id: chooseAvatar
                implicitHeight: Theme.controlHeight
                // The feature's one word (デザイン規約 §アバターを与える); a bare noun for a kind about to be chosen
                // (§長さ).
                words: qsTr("Choose avatar…")
                // A plain frame in a form row next to a combo (rules-refs/app-ui.md「肯定側のボタンは枠で名乗り」).
                frameColor: Theme.borderDefault
                activeFocusOnTab: true
                enabled: pane.chosen.email !== ""
                onActivated: pane.openAvatarPicker()
                // Text in the box with no address in it says why the press is down: nothing else on screen does
                // (§無効). By the button's own tip, which a greyed button still raises under the hand
                // (`HoverToolButton`). An empty box needs no word. The address is read off the text alone (`chosen`):
                // a name typed bare is not looked up in the list.
                tip: chooseAvatar.enabled || avatarWho.wanted === "" ? ""
                     //: %1 is what was typed in the box, which holds no email address — a name typed alone.
                     : qsTr("No email address for \"%1\" — avatars are matched by email").arg(avatarWho.wanted)
            }
        }
        CardText {
            id: avatarRefusal
            Layout.fillWidth: true
            visible: AppBackend.avatarErrorKind !== ""
            color: Theme.danger
            pixelSize: Theme.fontSm
            // Our words off core's kind and facts; an OS failure adds its own line under ours (`Words.avatarFailure`).
            text: Words.avatarFailure(AppBackend.avatarErrorKind,
                                      AppBackend.avatarErrorFacts,
                                      AppBackend.avatarErrorSaid)
        }
    }

    FileDialog {
        id: avatarPicker
        title: qsTr("Choose avatar")
        // Patterns from the store so the two cannot drift; the words are ours (rules-refs/app-ui.md「Rust に文言を置かない」).
        // They name the two formats — a category word would be a second name for the avatar (デザイン規約
        // §アバターを与える) — so these words and `avatar::EXTENSIONS` (with what `picture` decodes) change together.
        nameFilters: [qsTr("PNG and JPEG (%1)").arg(AppBackend.avatarPatterns)]
        onAccepted: AppBackend.assignAvatar(pane.chosen.email, pane.chosen.name, selectedFile.toString())
    }
    // The rows' removals, kept here: a row is rebuilt with every assignment that lands.
    readonly property AvatarRemovals leaving: AvatarRemovals {
        id: leaving
        filed: AppBackend.avatars
        onRemove: email => AppBackend.removeAvatar(email)
    }
}
