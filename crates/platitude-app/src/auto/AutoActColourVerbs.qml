pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui

/// The diff pane's colours landing under a reader (`colour-place`).
// An `Item` only because `QtObject` has no default property to hold the timers.
Item {
    id: acts

    /// `var`: typing it would be circular — `AutoActDriver` is the file that builds this one.
    required property var driver

    readonly property var page: driver.page
    readonly property var diffPane: driver.diffPane

    /// Runs `act` if it is this family's and says whether it was; `AutoActDriver` asks each family in turn.
    function run(act, arg) {
        if (act !== "colour-place")
            return false
        page.showWip()
        page.toggleDiff("unstaged", arg, "")
        colourPlaceTimer.since = PerfProbe.clockMs()
        colourPlaceTimer.start()
        return true
    }

    // colour-place: a reader scrolled before the colours land. They rewrite every row (`DiffModel::repaint_rows`),
    // which must cost neither the place nor the width. `held=`: rows are markup either way (`markup::styled`), so the
    // colour tags are neither drawn nor measured and `rows_gen` does not move — a row measured in another format reads
    // its `<font …>` tags as letters, and a reading counted as new drops every filed width. Read row by row
    // (`DiffReach.seen`): every row filed before the colours files the same width after them, in the same reading. Not
    // the widest of them: the cache buffer's rows are built a frame at a time after the viewport's and file theirs on
    // their own time, so a wider line just under the viewport would read as the colours' doing.
    //
    // The scroll waits for the side the gaps open onto as well (`DiffModel.gapsSettled`): it lays the rows again, a
    // reading of its own. The reach before the colours is witnessed: as the scroll left it (`scrolled`) — a small diff
    // can be coloured within one look, and a row that answered `firstChangedLine` is already built and measured — and
    // once the rows the scroll brought in stood across a polish pass (`looked`), null where the colours came first.
    //
    // The real run is `src/steps.rs --preset coloured`. A `.txt` is painted in the plain colour alone, which tries no
    // theme's runs; the bare run is the default preset's four-row diff, where `held=` says no more than that four rows
    // did not move.
    // A repository of one's own: `demo-repo basic --at <under the seat's target>`, commit a `.rs` of some thousands
    // of lines, rewrite some of them (every 200th), pass it with `--repo`. On Linux build it right under the worktree
    // (the container cannot see `target/`, which the build volume covers) and `git remote remove origin` first: the
    // demo's origin is a Windows path, and the opening fetch to it is a write failure.
    PageStage {
        id: colourPlaceTimer
        name: "colour_place"
        order: ["opened", "scrolled", "looked", "coloured"]
        /// When the dispatch asked for the file (`PerfProbe.clockMs`), for the report's `waited=` — a diagnosis,
        /// compared with nothing.
        property real since: 0
        /// Whether the pane is reading this run's file.
        function reading() {
            return page.diffShown && page.diffKey === GitFacts.fileKey("unstaged", Harness.autoActArg)
        }
        /// Both halves of the reach as they stand, and what each row filed in which reading.
        function reach() {
            return { "measured": diffPane.codeMeasured, "drawn": diffPane.codeDrawn,
                     "rows": Object.assign({}, diffPane.reachTally.seen), "gen": diffPane.diffModel.rowsGen }
        }
        /// The reach as the colours left it, against the reading before them.
        function line() {
            const op = colourPlaceTimer
            const looked = op.witnessed("looked")
            const was = looked !== null ? looked : op.witnessed("scrolled")
            const now = diffPane.reachTally.seen
            const filed = Object.keys(was.rows)
            const held = filed.length > 0 && diffPane.diffModel.rowsGen === was.gen
                    && filed.every(row => now[row] === was.rows[row])
                    && Math.round(diffPane.codeMeasured) === Math.round(was.measured)
            return "colour_place coloured=" + diffPane.diffModel.coloured
                   + " at=" + Math.round(diffPane.view.contentY)
                   + " held=" + held
                   + " rows=" + diffPane.view.count
                   + " waited=" + Math.round(PerfProbe.clockMs() - op.since)
                   + " measured0=" + Math.round(was.measured)
                   + " measured=" + Math.round(diffPane.codeMeasured)
                   + " drawn0=" + Math.round(was.drawn)
                   + " drawn=" + Math.round(diffPane.codeDrawn)
        }
        onTriggered: {
            const op = colourPlaceTimer
            if (op.at("start")) {
                // The open asked again while the pane is not reading this file: one asked once can be lost, and
                // nothing else brings the rows.
                const opened = op.input("opened", () => {
                    if (!op.reading())
                        page.openDiff("unstaged", Harness.autoActArg, "")
                    return op.reading()
                })
                if (!opened)
                    return
            }
            if (op.at("opened")) {
                // Scroll as soon as the rows are there, before the colours.
                if (!Awaited.all("colour_place", { "rows": diffPane.firstChangedLine(0) >= 0,
                                                   "side": diffPane.diffModel.gapsSettled }))
                    return
                op.input("scrolled", () => {
                    diffPane.scrollTo(driver.readY)
                    op.witness("scrolled", op.reach())
                })
                return
            }
            if (op.at("scrolled")) {
                const coloured = diffPane.diffModel.coloured
                if (!Awaited.all("colour_place_looked", {
                        "looked": coloured || op.still("colour_place_before", driver.diffReach()) }))
                    return
                op.witness("looked", coloured ? null : op.reach())
                op.advance("looked")
            }
            if (op.at("looked")) {
                if (!Awaited.all("colour_place_coloured", { "coloured": diffPane.diffModel.coloured }))
                    return
                op.advance("coloured")
            }
            // The rows are rewritten as the colours land: read once the reach has stood across a polish pass since.
            if (!Awaited.all("colour_place_still", { "still": op.still("colour_place_reach", driver.diffReach()) }))
                return
            op.complete({ "when": () => ({ "coloured": diffPane.diffModel.coloured }), "report": () => op.line() })
        }
    }
}
