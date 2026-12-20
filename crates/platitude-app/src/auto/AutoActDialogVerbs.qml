pragma ComponentBehavior: Bound

import QtQuick
import platitude

/// The doors a page keeps on the window's dialogs: the folder picker, whose run the window completes
/// (`WindowDialogActs`), and the settings screen on each of its two categories.
AutoActPart {
    id: acts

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
