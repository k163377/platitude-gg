pragma ComponentBehavior: Bound

import QtQuick
// For the attached types alone (rules-refs/app-ui.md carries what an unimported one answers).
import QtQuick.Controls.Fusion
import platitude
import platitude.ui.hover

/// The cards and tooltips put out under a pointer — signature, stash, path, author, co-authors. Hover cannot be
/// injected, so each verb names its target. Built by `AutoActDriver` only when a verb was given.
// An `Item` only because `QtObject` has no default property to hold the timers below.
Item {
    id: acts

    /// `var`, because naming the driver's type would be a circle: it is the file that builds this one.
    required property var driver

    readonly property var page: driver.page
    readonly property var worktree: driver.worktree
    readonly property var graphModel: driver.graphModel
    readonly property var detailsModel: driver.detailsModel
    readonly property var unstagedModel: driver.unstagedModel
    readonly property var graphPane: driver.graphPane
    readonly property var detailsPane: driver.detailsPane
    readonly property var wipPane: driver.wipPane
    readonly property var carriedPane: driver.carriedPane

    /// Runs `act` if it is this family's and says whether it was; each verb belongs to one family (`AutoActDriver`).
    function run(act, arg) {
        if (act === "signature") {
            page.activateRow(graphModel.oidAt(Number(arg)), Number(arg))
            signatureTimer.start()
        } else if (act === "signature-tip") {
            // `<row>[:<width>]`, as `details-parents`.
            driver.readRowAt("" + arg)
            signatureTipTimer.start()
        } else if (act === "stash-tip") {
            // Why the box refuses the caret — the row decides which refusal (`offers::message_edit`): a stash's says
            // rename it in the left list, an older commit's that only the tip can be rewritten (`--preset stashes`:
            // rows 0–2 are stashes). `older` is the row under HEAD's — not a number, which bets on the preset's order:
            // one that lands on HEAD leaves the box writable, so no refusal comes and the run is silent to the
            // watchdog. Pair `older` with a preset without stashes (`--preset co-authors`); a stash there shows the
            // other refusal. `head` is HEAD's own row, refused only while an operation stands (`--preset
            // others-merging`). `why=` is the sentence itself.
            const headRow = graphModel.rowOf(worktree.headOid)
            const tipRow = arg === "older" ? headRow + 1 : arg === "head" ? headRow : Number(arg)
            page.activateRow(graphModel.oidAt(tipRow), tipRow)
            stashTipTimer.start()
        } else if (act === "path-tip") {
            // Row 0 is the elided leaf, or the folder chain with `-tree`. The argument picks the pane as `corner`
            // does, plus `carried:<worktree>`, named by the worktree's name (`driver.rowOfWorktree`).
            // A worktree whose folder ends in `-tree` would be misread; the presets hold none. `@<row>` points at a
            // later row, one with rows on both sides.
            const rowAt = ("" + arg).indexOf("@")
            pathTipTimer.row = rowAt >= 0 ? Number(("" + arg).slice(rowAt + 1)) : 0
            const named = rowAt >= 0 ? ("" + arg).slice(0, rowAt) : "" + arg
            const wantsTree = named.endsWith("-tree")
            const pane = wantsTree ? named.slice(0, -5) : named
            pathTipTimer.carried = pane.startsWith("carried:") ? pane.slice(8) : ""
            pathTipTimer.wipSide = pane === "" || pane === "wip"
            pathTipTimer.order = pathTipTimer.carried !== "" ? ["stood", "pointed"] : ["pointed"]
            if (pathTipTimer.carried !== "") {
                // The worktree is stood on by the timer's first stage; its list does not exist before that.
                page.setWipTreeView(wantsTree)
            } else if (pathTipTimer.wipSide) {
                page.showWip()
                unstagedModel.setTreeView(wantsTree)
            } else {
                page.activateRow(graphModel.oidAt(Number(pane)), Number(pane))
                detailsModel.setTreeView(wantsTree)
            }
            pathTipTimer.start()
        } else if (act === "tip-copy" || act === "tip-sweep") {
            // `path-tip`'s plain row: the flattened view's whole path is the longest tooltip (the tree's is one word).
            page.showWip()
            unstagedModel.setTreeView(false)
            if (act === "tip-sweep")
                tipSweepTimer.start()
            else
                tipCopyTimer.start()
        } else if (act === "author-card" || act === "author-card-open") {
            // `-open` writes what the hover handler writes; read the pair together — "stayed shut" means something
            // only beside a run where it opened. `<row>[:<width>]`, as `details-parents`.
            driver.readRowAt("" + arg)
            authorCardTimer.order = act === "author-card-open" ? ["shown"] : []
            authorCardTimer.start()
        } else if (act === "co-authors" || act === "co-authors-open") {
            // Same pairing as author-card. At the pane's floor (`:min`) the credit folds (`CoAuthorLine.folded`).
            driver.readRowAt("" + arg)
            coAuthorTimer.order = act === "co-authors-open" ? ["shown"] : []
            coAuthorTimer.start()
        } else if (act === "date-tip") {
            // `<row>[:<width>]`. The tip stands only beside a date drawn short of its stamp, so the row is one the
            // pane's floor squeezes: `16:min --preset octopus-mates`, the row squeezed hardest (`details-align`). A row
            // whose date stands whole raises none: the run says so (`short=false`) and goes red on its claim.
            driver.readRowAt("" + arg)
            dateTipTimer.start()
        } else {
            return false
        }
        return true
    }
    // Waits for gpg / ssh-keygen's verdict, which decides the mark. The argument is a commit's row, and the wait is
    // `signatureIsForSelection`: a row with no mark to judge never satisfies it, so that run goes silently to the
    // watchdog. Row 0 of `--preset signed` is the worktree's — `signature 1 --preset signed` is the newest commit.
    PageStage {
        id: signatureTimer
        name: "signature"
        onTriggered: {
            signatureTimer.complete({
                "name": "signature_ready",
                "when": () => ({ "ready": page.signatureIsForSelection }),
                "report": () => "signature kind=" + page.selectedSignatureKind
                                + " code=" + page.selectedSignatureCode
                                + " signer=" + page.selectedSignatureSigner })
        }
    }
    // signature-tip / stash-tip: pointed at only once the state has landed, reported once the tip is shown.
    // signature-tip's argument is a commit's row; its judged `E` stands only on `--preset errsig`'s row 0, and only
    // with a gpg binary to ask — without one the same commit reads `N` (Windows has Git's own, the Linux image installs
    // one). `tip=` is the window's box standing for that mark (`TipAsk.shown`).
    PageStage {
        id: signatureTipTimer
        name: "signature_tip"
        order: ["pointed"]
        onTriggered: {
            if (signatureTipTimer.at("start")) {
                if (!Awaited.all("signature_tip_ready", { "signature": page.signatureIsForSelection }))
                    return
                signatureTipTimer.input("pointed", () => {
                    detailsPane.signaturePointedAt = true
                })
                return
            }
            signatureTipTimer.complete({
                "name": "signature_tip_report_ready",
                "when": () => ({ "ready": detailsPane.signatureTipShown }),
                "report": () => "signature_tip code=" + page.selectedSignatureCode
                                + " tip=" + detailsPane.signatureTipShown })
        }
    }
    PageStage {
        id: stashTipTimer
        name: "stash_tip"
        order: ["pointed"]
        onTriggered: {
            if (stashTipTimer.at("start")) {
                if (!Awaited.all("stash_tip_ready", { "card": driver.cardSettled }))
                    return
                stashTipTimer.input("pointed", () => {
                    detailsPane.summaryPointedAt = true
                })
                return
            }
            stashTipTimer.complete({
                "name": "stash_tip_report_ready",
                "when": () => ({ "ready": detailsPane.summaryTipShown }),
                "report": () => "stash_tip blocked=" + (detailsPane.editBlocked !== "")
                                + " tip=" + detailsPane.summaryTipShown + " why=" + detailsPane.editBlocked })
        }
    }
    // path-tip: pointed at once the list has landed. The report reads the shared tooltip itself, the one thing that
    // also says its words. The tip says the whole path at any length, and its hover has no condition: a run with no tip
    // standing is a cut wiring. `--preset longpaths` is for a picture where the row really is elided — one such path in
    // both the worktree (row 0) and a commit (row 1: `path-tip 1` for the details pane). `aside=` (judged) is the box
    // standing outside the row's target, beside it, clear of the rows above and below (規約 §hover のツールチップ
    // 「行の的は、行の横に立つ」) — row 0 has no row above, so the seat is pictured at `wip@2 --preset dirty`, a row with
    // neighbours on both sides. `mark=` is the marks the box draws in front of the path, read off its words
    // (`CardText.marks`): `file` on a file's row, `folder` on a folder's (デザイン規約 §ref の種別「ファイルの名前の印」),
    // `none` for none.
    PageStage {
        id: pathTipTimer
        name: "path_tip"
        property bool wipSide: true
        /// The worktree this run is pointing into, empty for the two panes of this window's own tree.
        property string carried: ""
        /// The row pointed at.
        property int row: 0
        onTriggered: {
            const op = pathTipTimer
            if (op.carried !== "" && op.at("start")) {
                // Presses the worktree's graph row once, so the row's own decision is taken (verify-ui
                // §壊れない動詞の実装と反復).
                const row = driver.rowOfWorktree(op.carried)
                const item = row < 0 ? null : graphPane.view.itemAtIndex(row)
                if (!Awaited.all("path_tip_worktree", { "graph": graphModel.finishCount !== 0,
                                                        "loaded": worktree.loaded,
                                                        "row": row >= 0,
                                                        "built": item !== null }))
                    return
                op.input("stood", () => {
                    item.leftClick(Qt.NoModifier)
                })
                return
            }
            if (!op.at("pointed")) {
                if (op.carried !== "") {
                    // Until the worktree's own files arrive the pane holds this window's.
                    const files = page.wipUnstaged
                    if (!Awaited.all("path_tip_carried", { "path": page.carriedPath !== "",
                                                           "files": files.carriedAt === page.carriedPath,
                                                           "total": files.total !== 0,
                                                           // Null until the pane first stands (`carriedSeat`).
                                                           "rows": carriedPane !== null
                                                                   && carriedPane.view.count > op.row }))
                        return
                    op.input("pointed", () => {
                        carriedPane.pointedTipRow = op.row
                    })
                    return
                }
                if (!Awaited.all("path_tip_list", { "files": !op.wipSide || unstagedModel.total !== 0,
                                                    "card": op.wipSide || driver.cardSettled }))
                    return
                op.input("pointed", () => {
                    if (op.wipSide)
                        wipPane.pointedTipRow = op.row
                    else
                        detailsPane.pointedTipRow = op.row
                })
                return
            }
            op.complete({
                "name": "path_tip_report_ready",
                "when": () => ({ "ready": Tips.box.visible }),
                "report": () => {
                    const tip = Tips.box
                    return "path_tip pane="
                           + (op.carried !== "" ? "carried"
                              : op.wipSide ? "wip" : "details")
                           + " tree=" + (op.carried !== "" ? page.wipUnstaged.treeView
                                         : op.wipSide ? unstagedModel.treeView : detailsModel.treeView)
                           + " tip=" + tip.visible
                           + " aside=" + driver.tipAside(tip)
                           + " mark=" + (tip.contentItem.marks.length === 0 ? "none"
                                         : tip.contentItem.marks.map(mark => mark[1]).join(","))
                           + " text=" + tip.text
                } })
        }
    }
    // A tooltip's words are a field (`CardText`): all selected, and what `Ctrl+C` takes of the selection
    // (`CardText.copiedText`, the names' mark rooms left out) compared with the tip's text. Asked of the
    // contentItem as-is — a tip back on the style's `Text` has no `selectAll` and dies. No picture answers it (a `Text`
    // frames identically). Scope: the clipboard is the platform's and outside it; the hand's walk from the row into the
    // tip cannot be injected and is held by a throwaway qmltestrunner scene (rules-refs/app-ui.md). `--preset
    // longpaths` gives the longest words.
    PageStage {
        id: tipCopyTimer
        name: "tip_copy"
        order: ["pointed", "selected"]
        onTriggered: {
            const op = tipCopyTimer
            if (!Awaited.all("tip_copy_ready", { "ready": !(unstagedModel.total === 0) }))
                return
            if (op.at("start")) {
                op.input("pointed", () => {
                    wipPane.pointedTipRow = 0
                })
            }
            if (op.at("pointed")) {
                if (!Awaited.all("tip_copy_shown", { "tip": Tips.box.visible }))
                    return
                op.input("selected", () => {
                    Tips.box.contentItem.selectAll()
                })
            }
            op.complete({
                "name": "tip_copy_shown",
                "when": () => ({ "tip": Tips.box.visible }),
                "report": () => {
                    const tip = Tips.box
                    return "tip_copy tip=" + tip.visible
                           + " copied=" + (tip.contentItem.copiedText() === tip.text)
                           + " text=" + tip.text
                } })
        }
    }
    // ...and the same words grabbed from the tip's padding (規約 §hover のツールチップ), sampled over the air only
    // (`SweepPad.airPoints`): the tip's middle is on the words, where the field takes the press itself, so a start
    // there passes with the pad gone. Reached off the tip's own parts as `tip-copy` is: a ground that lost its pad
    // dies here.
    PageStage {
        id: tipSweepTimer
        name: "tip_sweep"
        order: ["pointed", "swept"]
        onTriggered: {
            const op = tipSweepTimer
            if (!Awaited.all("tip_sweep_ready", { "ready": !(unstagedModel.total === 0) }))
                return
            if (op.at("start")) {
                op.input("pointed", () => {
                    wipPane.pointedTipRow = 0
                })
            }
            if (op.at("pointed")) {
                if (!Awaited.all("tip_sweep_shown", { "tip": Tips.box.visible, "wide": Tips.box.width > 0 }))
                    return
                // What the sweep answered, read as it went over the air.
                op.input("swept", () => {
                    op.witness("answer", Tips.box.background.pad.sweepAir(7))
                })
            }
            op.complete({
                "name": "tip_sweep_shown",
                "when": () => ({ "tip": Tips.box.visible, "wide": Tips.box.width > 0 }),
                "report": () => "tip_sweep " + op.witnessed("answer") })
        }
    }
    // Waits for the details. `cut=` leads, so must_say reads it as one run of words (`verify::verbs::must_say`). A cut
    // that breaks goes green on one OS only, so this run is worth both. `open=` is the card's own visibility.
    // `--preset authorship`, from row 0: another hand three days later (`other=true later=true`); another hand at the
    // same moment, a forge's squash whose bot address is too wide for the pane's rest, so its card drops into the
    // window's room (規約 §hover のツールチップ) (`other=true later=false`); the same hand two days later, an amend or a
    // rebase (`other=false later=true`); rows 3 and 4 ordinary.
    PageStage {
        id: authorCardTimer
        name: "author_card"
        readonly property bool opens: Harness.autoAct === "author-card-open"
        onTriggered: {
            const op = authorCardTimer
            if (!Awaited.all("author_card_ready", { "ready": driver.cardSettled }))
                return
            if (op.opens && op.at("start")) {
                op.input("shown", () => {
                    detailsPane.messageBlock.showAuthor(true)
                })
            }
            op.complete({
                "name": "author_card_open",
                "when": () => ({ "open": !op.opens || detailsPane.authorCards.authorCardOpen }),
                "report": () => "author_card cut=" + detailsPane.messageBlock.nameClipped
                                + " open=" + detailsPane.authorCards.authorCardOpen
                                + " author=" + detailsPane.details.authorEmail
                                + " committer=" + detailsPane.details.committerEmail
                                + " other=" + detailsPane.details.committerDiffers
                                + " later=" + detailsPane.details.commitTimeDiffers })
        }
    }
    // Waits for the details, which carry the credit line, and for the row to stop moving: a width asked for arrives a
    // polish pass after the row it resizes.
    PageStage {
        id: coAuthorTimer
        name: "co_author"
        readonly property bool opens: Harness.autoAct === "co-authors-open"
        onTriggered: {
            const op = coAuthorTimer
            if (!Awaited.all("co_author_ready", { "ready": !(!driver.cardSettled || detailsPane.width <= 0) }))
                return
            const geom = Math.round(detailsPane.width) + "/" + Math.round(detailsPane.valueRow.width)
                + "/" + detailsPane.messageBlock.matesFolded
            if (!op.still("co_author_geom", geom))
                return
            if (op.opens && op.at("start")) {
                op.input("shown", () => {
                    detailsPane.messageBlock.showCoAuthors(true)
                })
            }
            // `open=` is the card's own visibility; the input that asked for it would go green with the binding cut.
            // `folded=` / `said=` are the credit as drawn: the name and the count of the rest, or folded, the face and
            // that same count (`-` for one, whose face stands alone).
            op.complete({
                "name": "co_author_open",
                "when": () => ({ "open": !op.opens || detailsPane.authorCards.matesCardOpen }),
                "report": () => "co_authors count=" + detailsPane.messageBlock.coAuthorRecords.length
                                + " cut=" + detailsPane.messageBlock.matesClipped
                                + " first=" + detailsPane.messageBlock.coAuthorName(0)
                                + " open=" + detailsPane.authorCards.matesCardOpen
                                + " folded=" + detailsPane.messageBlock.matesFolded
                                + " said=" + detailsPane.messageBlock.matesSaid
                                // Unjudged: which step the date beside the credit came out at is the face's answer
                                // (`CommitAuthorRow.dateSaid`).
                                + " date=" + detailsPane.messageBlock.valueRow.dateSaid
                                + " pane=" + Math.round(detailsPane.width) })
        }
    }
    // date-tip: pointed at once the row stands still at its width with its date short, reported once the tip is up.
    // `said=` (judged) is the window's box carrying the date's whole stamp, day to minute — the date field's own value,
    // which keeps the stamp whole however the line cut it (`CommitAuthorRow.dateTip`, `LineText`);
    // `left=` (judged) the box standing wholly left of the date, off the name's line above it; `date=` the step the
    // date came out at, which is the face's (`CommitAuthorRow.dateSaid`).
    PageStage {
        id: dateTipTimer
        name: "date_tip"
        order: ["pointed"]
        onTriggered: {
            const op = dateTipTimer
            const row = detailsPane.valueRow
            if (op.at("start")) {
                if (!Awaited.all("date_tip_ready", { "ready": driver.cardSettled && detailsPane.width > 0 }))
                    return
                // A width asked for arrives a polish pass after the row it resizes.
                const geom = Math.round(detailsPane.width) + "/" + Math.round(row.width) + "/" + row.dateSaid
                if (!op.still("date_tip_geom", geom))
                    return
                // Settled, a whole date is the answer, not a wait (rules-refs/app-ui.md「欠けた前提は言って止まる」).
                if (!row.dateClipped) {
                    op.complete({ "name": "date_tip_whole", "when": () => ({}),
                                  "report": () => "date_tip short=false date=" + row.dateSaid })
                    return
                }
                op.input("pointed", () => {
                    row.datePointedAt = true
                })
                return
            }
            op.complete({
                "name": "date_tip_up",
                "when": () => ({ "up": row.dateTip.shown }),
                "report": () => {
                    const said = row.dateTip.shown ? Tips.box.text : ""
                    const box = Tips.box
                    return "date_tip said=" + (said !== "" && said === row.fieldFor("date").text)
                           + " left=" + (box.visible && box.parent === row.fieldFor("date") && box.x + box.width <= 0)
                           + " date=" + row.dateSaid + " tip=" + said
                } })
        }
    }
}
