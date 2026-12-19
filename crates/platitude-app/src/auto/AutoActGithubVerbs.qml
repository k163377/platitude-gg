pragma ComponentBehavior: Bound

import QtQuick
import platitude
import platitude.ui

/// The links to GitHub's pages (デザイン規約 §GitHub のページへのリンク): the GITHUB card on a graph row's menu
/// (`github-card`), on the menu of a choice of two commits (`github-choice`), on a commit diff's selected lines
/// (`diff-github`), on the left menu's ref rows (`github-ref`) and REMOTES rows (`github-remote`), and on a commit's
/// changed file (`github-file`). Each stops with the card standing — and, given `others`, the card behind OTHER
/// REMOTES — and says which remote leads each link and which wait behind (`github_card leads= others=`): a row missing
/// for a remote that has the thing, and one standing for a remote that has not, draw alike. Shot on `--preset github`:
/// `origin` / `upstream` carry GitHub URLs and `url.<bare>.insteadOf` sends git alone to the bare beside them, so
/// nothing goes on the network. Headless, the cards stand at the window's top-left. `commit-path-card` goes in by the
/// same door as `github-file` and opens the path card beside the GITHUB card instead (`CopyPathMenu`), on any remotes.
// An `Item` only because `QtObject` has no default property to hold the timers below.
Item {
    id: acts

    /// `var` because naming its type would be a circle: the driver is the file that builds this one.
    required property var driver

    readonly property var page: driver.page
    readonly property var graphModel: driver.graphModel
    readonly property var graphPane: driver.graphPane
    readonly property var diffPane: driver.diffPane
    readonly property var detailsModel: driver.detailsModel
    readonly property var commitRowMenu: driver.commitRowMenu
    readonly property var diffRowMenu: driver.diffRowMenu
    readonly property var refRowMenu: driver.refRowMenu
    readonly property var remoteRowMenu: driver.remoteRowMenu
    readonly property var commitFileMenu: driver.commitFileMenu
    readonly property var detailsPane: driver.detailsPane

    /// Runs `act` if it is one of this family's, and says whether it was (`AutoActDriver` asks each family in turn).
    function run(act, arg) {
        // `others` anywhere in the argument opens the second card too; the rest is the verb's own.
        const parts = arg === "" ? [] : arg.split(":")
        const others = parts.indexOf("others") >= 0
        const named = parts.filter(p => p !== "others")
        if (act === "github-card") {
            // `<row>`: the graph row the menu is raised on, its first chip the name the cards are about — as a
            // right-click anywhere along the row aims it (`RepoPage.openRowMenu`). On a tag's row, a fetch of its own
            // first (`fetchForTag`).
            cardTimer.row = named.length > 0 ? Number(named[0]) : 0
            cardTimer.others = others
            const chip = page.rowChipAt(graphModel.oidAt(cardTimer.row))
            cardTimer.fetched = acts.fetchForTag(chip !== null && chip !== undefined
                                                 && GitFacts.namedKind(chip.kind) === "tag")
            cardTimer.start()
        } else if (act === "github-ref") {
            // `<kind>:<name>`: the left menu raised on that row (`RepoPage.openRefMenu`) — `branch`, `remote` (its
            // name whole, `upstream/main`) or `tag` — with a tag's fetch first as `github-card` has.
            refTimer.kind = named.length > 0 ? named[0] : "branch"
            refTimer.refName = named.slice(1).join(":")
            refTimer.others = others
            refTimer.fetched = acts.fetchForTag(refTimer.kind === "tag")
            refTimer.start()
        } else if (act === "github-remote") {
            // `<remote>`: the menu its REMOTES row raises (`RepoPage.openRemoteMenu`).
            remoteTimer.remote = named.length > 0 ? named[0] : "origin"
            remoteTimer.others = others
            remoteTimer.start()
        } else if (act === "github-file" || act === "commit-path-card") {
            // `<row>:<path>`: the commit on that graph row, and a right-click on its changed file's row. The second
            // opens the path card on that menu instead (`CopyPathMenu`), whatever the remotes are.
            fileTimer.begin(named.length > 0 ? Number(named[0]) : 0, named.slice(1).join(":"), others,
                            act === "commit-path-card")
        } else if (act === "github-choice") {
            // `<row>:<row>`: a plain press on the first and a Ctrl press on the second, then a right-click on the
            // second through the row's own door (`GraphRowDelegate.askMenu`).
            choiceTimer.begin(named.length >= 2 ? [Number(named[0]), Number(named[1])] : [1, 4], others)
        } else if (act === "diff-github") {
            // `<row>:<path>`: the commit on that graph row, its file's diff, and a drag over its first lines.
            diffTimer.begin(named.length > 0 ? Number(named[0]) : 0, named.slice(1).join(":"), others)
        } else {
            return false
        }
        return true
    }

    /// Opens `card` off `menu` — and the card behind OTHER REMOTES where `others` asks.
    function stand(menu, card, others) {
        menu.openSub(card)
        if (others)
            card.openSub(card.othersCard)
    }
    /// What stands on `card`, as `name`'s lines: which remote leads each link and which wait behind, then the links
    /// themselves — ids differ per machine, so nothing judges that second line.
    function standLines(name, card) {
        return [name + " opened=" + card.opened
                + " leads=" + acts.spelled(card.leads)
                + " others=" + acts.spelled(card.others),
                name + "_urls " + card.leads.concat(card.others).map(row => row.url).join(" ")]
    }
    /// Bracketed, so a line that wants these rows cannot pass on the prefix of one that has more.
    function spelled(rows) {
        return "[" + rows.map(row => row.kind + "@" + row.remote).join(",") + "]"
    }
    /// Whether the run's own fetch is through where one went out, and nothing is out that would raise a menu greyed
    /// (`AutoActDriver.menusLive`), named as `verb`'s observation where not.
    function menuLive(verb, fetched) {
        return Awaited.all(verb, { "fetch": !fetched || driver.wroteAndSettled(), "live": driver.menusLive() })
    }
    /// Which remotes carry a tag is read off every remote's listing, which only a fetch brings, and the opening's may
    /// not be through yet (`tagMenuTimer`'s `read`): on a tag, a fetch of its own goes out. Says whether one did.
    function fetchForTag(onTag) {
        if (onTag)
            driver.pressFetch()
        return onTag
    }
    /// Presses the graph's `row` with `modifiers` once its delegate is built. A row far down has none until the view
    /// is over it: the view is sent there and the press answers false, to go in on a later beat.
    function clickRow(row, modifiers) {
        const view = graphPane.view
        const item = view.itemAtIndex(row)
        if (item === null) {
            view.positionViewAtIndex(row, ListView.Contain)
            return false
        }
        item.leftClick(modifiers)
        return true
    }

    PageStage {
        id: cardTimer
        name: "github_card"
        order: ["opened"]
        property int row: 0
        property bool others: false
        /// Whether a fetch went out for this run, to wait out.
        property bool fetched: false
        onTriggered: {
            if (!Awaited.all("github_card_ready", { "ready": acts.menuLive("github_card", cardTimer.fetched) }))
                return
            cardTimer.input("opened", () => {
                page.openRowMenu(graphModel.oidAt(cardTimer.row))
                acts.stand(commitRowMenu.menu, commitRowMenu.githubCard, cardTimer.others)
            })
            cardTimer.complete({ "when": () => ({}),
                                 "report": () => acts.standLines("github_card", commitRowMenu.githubCard) })
        }
    }

    // The same waits as `cardTimer`'s, and the name on its own section's rows.
    PageStage {
        id: refTimer
        name: "github_ref"
        order: ["opened"]
        property string kind: ""
        /// The ref's name, whole.
        property string refName: ""
        property bool others: false
        property bool fetched: false
        onTriggered: {
            const section = refTimer.kind === "tag" ? driver.tagsModel
                          : refTimer.kind === "remote" ? driver.remotesModel : driver.branchesModel
            const oid = section.oidOfName(refTimer.refName)
            if (!acts.menuLive("github_ref", refTimer.fetched) || !Awaited.all("github_ref", { "row": oid !== "" }))
                return
            refTimer.input("opened", () => {
                // The left menu's own door, as its row's right-click takes it (`area`: the panel's rows).
                page.openRefMenu(refTimer.kind, refTimer.refName, refTimer.refName, oid, "sidebar")
                acts.stand(refRowMenu.menu, refRowMenu.githubCard, refTimer.others)
            })
            refTimer.complete({ "when": () => ({}),
                                "report": () => acts.standLines("github_ref", refRowMenu.githubCard) })
        }
    }

    PageStage {
        id: remoteTimer
        name: "github_remote"
        order: ["opened"]
        property string remote: ""
        property bool others: false
        onTriggered: {
            if (!Awaited.all("github_remote_ready", { "ready": acts.menuLive("github_remote", false) }))
                return
            remoteTimer.input("opened", () => {
                page.openRemoteMenu(remoteTimer.remote)
                acts.stand(remoteRowMenu.menu, remoteRowMenu.githubCard, remoteTimer.others)
            })
            remoteTimer.complete({ "when": () => ({}),
                                   "report": () => acts.standLines("github_remote", remoteRowMenu.githubCard) })
        }
    }

    // The row pressed and its card read, then the right-click on the file's row once the list has built it — the row's
    // own door (`FileRowDelegate.askMenu`), which reads the file first — and the card once that read has landed.
    PageStage {
        id: fileTimer
        name: "github_file"
        order: ["row_clicked", "menu_asked", "opened"]
        property int row: 0
        property string path: ""
        property bool others: false
        /// The path card is opened instead of the GITHUB card (`commit-path-card`).
        property bool paths: false
        function begin(row, path, others, paths) {
            fileTimer.row = row
            fileTimer.path = path
            fileTimer.others = others
            fileTimer.paths = paths
            fileTimer.start()
        }
        onTriggered: {
            const op = fileTimer
            if (op.at("start")) {
                op.input("row_clicked", () => acts.clickRow(op.row, Qt.NoModifier))
                return
            }
            if (op.at("row_clicked")) {
                if (!Awaited.all("github_file", {
                    "card": driver.cardSettled && detailsModel.shaHex === graphModel.oidAt(op.row)
                }))
                    return
                // The file's row once the list has built it: none yet, nothing goes in.
                op.input("menu_asked", () => {
                    const file = detailsPane.filesWalk.rowFor("", op.path)
                    if (file === null)
                        return false
                    file.askMenu()
                    return true
                })
                return
            }
            // The menu's read is a git subprocess away (`RepoPage.openCommitFileMenu`): ended before it lands, the run
            // is photographed and recorded over whichever of the diff's rows the scheduler let in. With no menu
            // standing there is no card to wait for: the line below says so, and the run is judged on it.
            if (!Awaited.all("github_file", {
                "diff": !commitFileMenu.showing || (page.diffPath === op.path && diffPane.diffSettled()),
                "page": PageSettled.settled(page)
            }))
                return
            op.input("opened", () => {
                if (op.paths)
                    commitFileMenu.menu.openSub(commitFileMenu.copyCard)
                else
                    acts.stand(commitFileMenu.menu, commitFileMenu.githubCard, op.others)
            })
            op.complete({ "when": () => ({}),
                          "report": () => ["github_file_menu open=" + commitFileMenu.showing + " read=" + page.diffPath]
                                          .concat(op.paths ? driver.pathCardLines(commitFileMenu.copyCard)
                                                  : acts.standLines("github_file", commitFileMenu.githubCard)) })
        }
    }

    // The two presses go in one per tick, as `graph-choose` puts them; the right-click waits for the right pane to
    // compare the two — the menu takes them in its order (`DetailsModel.compareFrom` / `compareTo`).
    PageStage {
        id: choiceTimer
        name: "github_choice"
        order: ["first_press", "second_press", "opened"]
        /// The two rows: pressed plain, then with Ctrl; the menu is raised on the second.
        property var rows: []
        property bool others: false
        function begin(rows, others) {
            choiceTimer.rows = rows
            choiceTimer.others = others
            choiceTimer.start()
        }
        onTriggered: {
            const op = choiceTimer
            const pressing = op.at("start") ? 0 : op.at("first_press") ? 1 : -1
            if (pressing >= 0) {
                // The row built is what the press stands on: one far down is sent for and pressed on a later tick.
                op.input(pressing === 0 ? "first_press" : "second_press",
                         () => acts.clickRow(op.rows[pressing], pressing === 0 ? Qt.NoModifier : Qt.ControlModifier))
                return
            }
            const item = graphPane.view.itemAtIndex(op.rows[op.rows.length - 1])
            if (!Awaited.all("github_choice", { "row": item !== null,
                                                 "chosen": page.chosenCount === 2,
                                                 "comparing": detailsModel.comparing,
                                                 "page": PageSettled.settled(page) }))
                return
            op.input("opened", () => {
                item.askMenu()
                acts.stand(commitRowMenu.choiceLevel, commitRowMenu.choiceGithubCard, op.others)
            })
            op.complete({ "when": () => ({}),
                          "report": () => ["github_choice_menu choice=" + commitRowMenu.choiceShowing
                                           + " chosen=" + page.chosenCount]
                                          .concat(acts.standLines("github_choice", commitRowMenu.choiceGithubCard)) })
        }
    }

    // The row pressed, its card read, the file asked for, and its rows laid out before the drag — each from the one
    // that answers it.
    PageStage {
        id: diffTimer
        name: "diff_github"
        order: ["row_clicked", "diff_opened", "picked"]
        property int row: 0
        property string path: ""
        property bool others: false
        function begin(row, path, others) {
            diffTimer.row = row
            diffTimer.path = path
            diffTimer.others = others
            diffTimer.start()
        }
        onTriggered: {
            const op = diffTimer
            if (op.at("start")) {
                op.input("row_clicked", () => acts.clickRow(op.row, Qt.NoModifier))
                return
            }
            if (op.at("row_clicked")) {
                // The card of the row pressed, not of a row before it: a root commit's has no parent to wait for.
                if (!Awaited.all("diff_github", {
                    "card": driver.cardSettled && detailsModel.shaHex === graphModel.oidAt(op.row)
                }))
                    return
                op.input("diff_opened", () => {
                    page.openDiff("commit", op.path, "")
                })
                return
            }
            // The rows are in once a changed line is.
            if (!Awaited.all("diff_github", { "rows": diffPane.firstChangedLine(0) >= 0 }))
                return
            op.input("picked", () => {
                // From the head of the first line, under the heading, to the end of the last: the lines a link spans.
                const last = diffPane.view.count - 1
                diffPane.pickText(0, 1, 0, last, driver.pastLineEnd)
                diffPane.askCodeMenu(0, last, 0)
                acts.stand(diffRowMenu.menu, diffRowMenu.githubCard, op.others)
            })
            op.complete({ "when": () => ({}), "report": () => {
                const span = diffPane.diffModel.selectionLines()
                const lines = span === undefined ? "none"
                                                 : (span.newer ? "new " : "old ") + span.first + "-" + span.last
                // `says=`: the leading rows' sentences, which carry the lines' numbers from the link to the row
                // (`GitHubLinks.ofLines` → `GitHubMenu.standOn`); last, being words.
                const stood = acts.standLines("diff_github", diffRowMenu.githubCard)
                stood[0] += " says=" + diffRowMenu.githubCard.leads.map(row => row.sentence).join("|")
                return ["diff_github_menu open=" + diffRowMenu.showing + " lines=" + lines].concat(stood)
            } })
        }
    }
}
