pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui.hover

/// The pictures given to commit authors (the avatar store): the face on the commit's details with its badge, and the
/// settings screen's `AVATARS` chapter, where the window finishes the run (`WindowSettingsActs`).
// `Item` because `QtObject` has no default property to hold the timers below.
Item {
    id: acts

    /// `var`: typing it `AutoActDriver` would be circular — that file builds this one.
    required property var driver

    // The driver's own names, read once so the verbs can name them bare.
    readonly property var page: driver.page
    readonly property var graphModel: driver.graphModel
    readonly property var detailsModel: driver.detailsModel
    readonly property var detailsPane: driver.detailsPane

    /// Runs `act` if it is one of this family's, and says whether it was.
    function run(act, arg) {
        if (act === "avatar-rest" || act === "avatar-hover"
                   || act === "avatar-assign" || act === "avatar-badge"
                   || act === "avatar-tip") {
            // The first ordinary commit — row 0 is WIP. `avatar-rest` is the identicon; `-hover` the pen badge
            // (`DetailsPane.avatarPointedAt`); `-badge` the badge pressed, opening the settings card, where the window
            // finishes the run (`WindowSettingsActs.avatarBadgeTimer`).
            page.activateRow(graphModel.oidAt(1), 1)
            if (act === "avatar-assign") {
                detailsPane.avatarPointedAt = true
                avatarAssignTimer.start()
            } else if (act === "avatar-badge") {
                avatarBadgeTimer.start()
            } else if (act === "avatar-tip") {
                avatarTipTimer.start()
            } else {
                // The details pane arrives a git subprocess later; a shot at the ask frames it loading.
                avatarShownTimer.hovers = act === "avatar-hover"
                avatarShownTimer.order = avatarShownTimer.hovers ? ["pointed"] : []
                avatarShownTimer.start()
            }
        } else if (act === "avatar-settings" || act === "avatar-combo"
                   || act === "avatar-row-lit" || act === "avatar-remove"
                   || act === "avatar-refused" || act === "avatar-enter") {
            // The store starts empty each run, so the argument is filed first. The card and its completion are the
            // window's (`WindowAutoActDriver`).
            //
            // The argument (here and `avatar-assign`'s) is the picture's path, made a `file:` URL whole by the
            // product's own conversion (`Harness.fileUrl` = `urlpath::file_url`) and handed to `assignAvatar` as the
            // file picker's answer is. A path given by hand is one OS's (the container sees only `/work` and `/out`;
            // Git Bash rewrites `/work/…` into a Windows path — spell it `//work/…`), so such a run is no registered
            // line; xtask makes the picture when the argument is left out (`verify::repos`).
            page.activateRow(graphModel.oidAt(1), 1)
            if (arg !== "")
                avatarSeedTimer.start()
            else
                page.settingsDialogRequested()
        } else {
            return false
        }
        return true
    }
    // The hover mark goes on once the face it marks is there.
    PageStage {
        id: avatarShownTimer
        name: "avatar_shown"
        property bool hovers: false
        onTriggered: {
            if (avatarShownTimer.hovers && avatarShownTimer.at("start")) {
                if (!Awaited.all("avatar_shown_ready", { "card": driver.cardSettled }))
                    return
                avatarShownTimer.input("pointed", () => {
                    detailsPane.avatarPointedAt = true
                })
            }
            avatarShownTimer.complete({ "name": "avatar_shown_ready", "when": () => ({ "card": driver.cardSettled }),
                                        "report": () => driver.verbReport() })
        }
    }
    // The badge's sentence, up only after `Metrics.tipDelayMs`. Read off the shared instance: the address it names
    // arrives late (`%1`), and a picture cannot tell a filled sentence from an empty one.
    PageStage {
        id: avatarTipTimer
        name: "avatar_tip"
        order: ["pointed"]
        onTriggered: {
            if (avatarTipTimer.at("start")) {
                if (!Awaited.all("avatar_tip_ready", { "card": driver.cardSettled }))
                    return
                avatarTipTimer.input("pointed", () => {
                    detailsPane.avatarPointedAt = true
                })
                return
            }
            avatarTipTimer.complete({
                "name": "avatar_tip_report_ready",
                "when": () => ({ "ready": Tips.box.visible }),
                "report": () => {
                    const tip = Tips.box
                    return "avatar_tip tip=" + tip.visible
                           + " named=" + (detailsModel.authorEmail !== ""
                                          && tip.text.indexOf(detailsModel.authorEmail) >= 0)
                           + " text=" + tip.text
                } })
        }
    }
    // The picture is filed against the details' author, so the details land first. It is read off disk
    // asynchronously, a beat after the write. The badge's sentence too (`avatar-tip`): the hand is on the face from the
    // start, the sentence comes up a rest after the face can take a picture (the author's address), and a write that
    // lands inside that rest would end the run before it. Read off the shared instance as `avatar-tip` reads it:
    // nothing else in this run asks for a tip.
    PageStage {
        id: avatarAssignTimer
        name: "avatar_assign"
        order: ["assigned"]
        onTriggered: {
            if (avatarAssignTimer.at("start")) {
                if (!Awaited.all("avatar_assign_ready", { "author": detailsModel.authorEmail !== "" }))
                    return
                avatarAssignTimer.input("assigned", () => {
                    AppBackend.assignAvatar(detailsModel.authorEmail,
                                            detailsModel.authorName,
                                            Harness.fileUrl(Harness.autoActArg))
                })
                return
            }
            avatarAssignTimer.complete({
                "name": "avatar",
                "when": () => ({ "picture": detailsModel.avatarUrl !== "" || AppBackend.avatarErrorKind !== "",
                                 "tip": Tips.box.visible }),
                "report": () => "avatar email=" + detailsModel.authorEmail
                                + " details=" + (detailsModel.avatarUrl !== "")
                                + " rows=" + graphModel.avatarRowCount()
                                + " error=" + AppBackend.avatarErrorKind })
        }
    }
    // The window completes the run (`WindowSettingsActs.avatarBadgeTimer`).
    PageStage {
        id: avatarBadgeTimer
        name: "avatar_badge"
        order: ["clicked"]
        onTriggered: {
            if (!Awaited.all("avatar_badge_ready", { "card": driver.cardSettled }))
                return
            avatarBadgeTimer.input("clicked", () => {
                detailsPane.avatarClicked()
            })
            avatarBadgeTimer.stop()
        }
    }
    // The picture is filed against the details' author, so the details land first; the window completes the run.
    PageStage {
        id: avatarSeedTimer
        name: "avatar_seed"
        order: ["seeded"]
        onTriggered: {
            if (!Awaited.all("avatar_seed_ready", { "author": detailsModel.authorEmail !== "" }))
                return
            avatarSeedTimer.input("seeded", () => {
                AppBackend.assignAvatar(detailsModel.authorEmail,
                                        detailsModel.authorName,
                                        Harness.fileUrl(Harness.autoActArg))
                page.settingsDialogRequested()
            })
            avatarSeedTimer.stop()
        }
    }
}
