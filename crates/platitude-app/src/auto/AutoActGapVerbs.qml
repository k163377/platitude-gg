pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui

/// The verbs that open the lines a diff hides (`DiffGapOpener`, デザイン規約 §diff の省略を開く), each named for the
/// way it opens: `gap-up`, `gap-down`. Each opens one file's diff as `diff-file` does, waits for the openers
/// (they come behind the rows, with the side they open onto — `DiffModel.gapsSettled`), presses the first opener of its
/// way through the button's own `clicked`, and completes once the lines are in with their colours: no read, no write
/// (`DiffModel.openGap`).
///
/// `opened=` is how many rows came in — the lines, and the empty heading over lines opened up where more can open
/// (`encode::gap_rows`; a footer goes on down with what it opens) — and `left=` what the pressed gap still hides: the
/// gap the pressed row stands at (`DiffRowDelegate.gapOver`: over a hunk, or after the last, -1). On `--preset gaps`'
/// `src/flow.rs` (a gap of 37 over the first hunk, 43 between the two, 26 after) `gap-up` presses the first heading
/// and `gap-down` the first hunk's footer, each bringing twenty lines, up with an empty heading over them; on
/// `--preset manyhunks`' `notes.txt` (five over the first) `gap-up` brings all five and no row. The picture is the
/// lines in, coloured.
///
/// `gap-hover` presses nothing: it lays a hand on the first heading's `up` opener (`HoverToolButton.pointedAt`, as
/// hover cannot be injected) in its hunk (`DiffPane.showLineTools`), and the picture is its wash, its tip and the
/// heading's count awake — completed once the tip is up, so the picture has it on every machine. `apart=` is how far
/// the count's field stands past the wash's right edge, in pixels — about what parts the count's two words (デザイン
/// 規約 §diff の省略を開く); `level=` how far the count's baseline stands from `Discard hunk`'s, to a whole pixel;
/// `copied=` what a selection of the whole count takes, put down again before the picture (`LineTally`).
// `Item` because `QtObject` has no default property to hold the timers below.
Item {
    id: acts

    /// `var`: naming its type would be a cycle — the driver is the file that builds this one.
    required property var driver

    readonly property var page: driver.page
    readonly property var unstagedModel: driver.unstagedModel
    readonly property var diffPane: driver.diffPane
    /// The way the run's verb opens (`up` of `gap-up`), empty for every other verb.
    readonly property string way: Harness.autoAct === "gap-up" || Harness.autoAct === "gap-hover" ? "up"
                                  : Harness.autoAct === "gap-down" ? "down" : ""

    /// Runs `act` if it is one of this family's, and says whether it was.
    function run(act, arg) {
        if (act !== "gap-up" && act !== "gap-down" && act !== "gap-hover")
            return false
        // `[<bucket>:]<path>`, opened as `diff-file` opens it (`AutoActDiffVerbs.run`).
        const file = FileArg.read(arg)
        if (file.path === "") {
            argRefused.start()
            return true
        }
        page.showWip()
        page.toggleDiff(file.bucket, file.path, unstagedModel.origOf(file.path))
        if (act === "gap-hover")
            hoverTimer.start()
        else
            gapTimer.start()
        return true
    }

    DiffArgRefused { id: argRefused; name: "gap_arg" }

    /// `gap-hover`'s row, its opener and its count, read afresh at every ask; `null` where there is none.
    function hoverRow() {
        return diffPane.view.itemAtIndex(diffPane.gapRow(acts.way))
    }
    function hoverOpener() {
        const row = acts.hoverRow()
        return row ? row.gapOpener(acts.way) : null
    }
    function hoverCount() {
        const row = acts.hoverRow()
        return row ? row.headCount() : null
    }
    /// How far the count's baseline stands from the heading's `Discard hunk`'s, in the row's pixels; NaN with none.
    function hoverLevel() {
        const row = acts.hoverRow()
        const count = acts.hoverCount()
        return row && count && row.discardButton
               ? Math.round(count.mapToItem(row, 0, count.baselineOffset).y - row.discardButton.wordBase(row)) : NaN
    }
    /// How far the count's field stands past the opener's right edge, in the row's pixels.
    function hoverApart() {
        const row = acts.hoverRow()
        const opener = acts.hoverOpener()
        const count = acts.hoverCount()
        return row && opener && count
               ? Math.round(count.mapToItem(row, 0, 0).x - opener.mapToItem(row, opener.width, 0).x) : -1
    }

    PageStage {
        id: hoverTimer
        name: "gap_hover"
        onTriggered: {
            const op = hoverTimer
            if (op.at("start")) {
                if (!Awaited.all("gap_openers", { "settled": diffPane.diffSettled(),
                                                  "count": acts.hoverOpener() !== null && acts.hoverCount() !== null }))
                    return
                op.input("lit", () => {
                    const row = acts.hoverRow()
                    const count = acts.hoverCount()
                    acts.hoverOpener().pointedAt = true
                    diffPane.showLineTools(row.hunk, -1)
                    count.selectAll()
                    op.witness("copied", count.selected)
                    count.deselect()
                })
                return
            }
            if (!op.at("lit"))
                return
            op.complete({
                "when": () => ({ "lit": acts.hoverOpener() !== null && acts.hoverOpener().lit,
                                 "tip": acts.hoverOpener() !== null && acts.hoverOpener().tipShown,
                                 "awake": acts.hoverCount() !== null && acts.hoverCount().awake,
                                 "settled": diffPane.diffSettled() }),
                "report": () => "gap_hover lit=" + acts.hoverOpener().lit + " awake=" + acts.hoverCount().awake
                                + " apart=" + acts.hoverApart() + " level=" + acts.hoverLevel()
                                + " copied=" + op.witnessed("copied") })
        }
    }

    PageStage {
        id: gapTimer
        name: "gap_open"
        onTriggered: {
            const op = gapTimer
            if (op.at("start")) {
                if (!Awaited.all("gap_openers", { "settled": diffPane.diffSettled(),
                                                  "opener": diffPane.gapRow(acts.way) >= 0 }))
                    return
                op.input("opened", () => {
                    const row = diffPane.gapRow(acts.way)
                    const item = diffPane.view.itemAtIndex(row)
                    op.witness("hunk", item ? item.gapOver : -1)
                    op.witness("before", diffPane.view.count)
                    return op.witness("pressed", diffPane.pressGapOpener(row, acts.way))
                })
                return
            }
            if (!op.at("opened"))
                return
            op.complete({
                "when": () => ({ "opened": diffPane.view.count > op.witnessed("before"),
                                 "settled": diffPane.diffSettled() }),
                "report": () => "gap_open way=" + acts.way + " pressed=" + op.witnessed("pressed")
                                + " opened=" + (diffPane.view.count - op.witnessed("before"))
                                + " left=" + diffPane.diffModel.gapHidden(op.witnessed("hunk")) })
        }
    }
}
