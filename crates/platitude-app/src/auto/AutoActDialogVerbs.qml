pragma ComponentBehavior: Bound

import QtQuick
import platitude

/// The doors a page keeps on the window's dialogs: the folder picker, whose run the window completes
/// (`WindowDialogActs`), and the settings screen on each of its two categories.
// `Item`, not `QtObject`: it stands among the driver's children (rules-refs/app-ui.md
// 「Item の中に置く `QtObject` 製の部品」).
Item {
    id: acts

    /// `var`: typing it `AutoActDriver` would be circular — that file builds this one.
    required property var driver

    // The driver's own names, read once so the verbs can name them bare.
    readonly property var page: driver.page

    /// Runs `act` if it is one of this family's, and says whether it was.
    function run(act, arg) {
        if (act === "open-picker") {
            page.openRepositoryPicker()
        } else if (act === "settings") {
            page.settingsDialogRequested()
            AppBackend.setAutoFetchMinutes(Number(arg))
        } else if (act === "settings-git") {
            // The screen's other category, entered by the door the conflict menu and the app menu both use.
            page.gitSettingsRequested()
        } else {
            return false
        }
        return true
    }
}
