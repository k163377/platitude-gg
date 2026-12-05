pragma Singleton

import QtQuick
import platitude
import platitude.ui
import platitude.ui.words

/// What a row of the left panel opens under itself: every section that opens, as one table
/// (デザイン規約 §左メニューの所作). What each section says is here, not in the shared list, row and lines
/// (`NavList` / `NavItemDelegate` / `NavRowFacts` / `NavFactLine`), so none of them tests which section it is in.
///
/// The table, under the row's own line (its name shown whole in place, `NameCell.whole`) — each line only when there
/// is something for it: BRANCHES — the worktree holding the branch, the upstream. REMOTES — the local branch reading
/// this ref with its measure, and the worktree holding that local; which local is git's configuration alone (a branch
/// of the same name is another branch, 規約 §ref の種別), so a ref nobody tracks opens on its name only. WORKTREES — the
/// branch it has out with its measure, that branch's upstream as BRANCHES says it, and `Folder is gone`; the path is
/// the supplement, never a line (`NavRowFacts.path`). TAGS — one line per remote carrying the name, in name order;
/// which of them stands on the right reading is said by colour, not by order (`carrierLine`). STASHES — no line: the
/// message whole is all a stash's row has folded. The remote's own row and fold rows do not open
/// (`NavItemDelegate.expands`).
///
/// The relations are one read from different ends — a branch names its worktree and its reading, a remote-tracking
/// ref the branch reading it and that branch's worktree, a worktree its branch — so the lines are the same parts in a
/// different order. A new section, or one more line, is one more row of this table. The sticky stand-in asks it too,
/// handing over a BRANCHES row's worth of values as a plain object (`HeadPinRow.gatherFacts`).
QtObject {
    id: navFacts

    /// The fill and rim of the band a line that goes somewhere wears under the hand (`NavRowFacts.aimBand`), and of
    /// the same line on a stacked card (`RefChip`). The row's own wash once more over the row's: lit the same as the
    /// row, nothing would change under the hand (user decision — ask before changing). Not taken: `bgPressed`'s wash
    /// (3.85:1 for the words on a card), `bgSelected` (1.01:1 on a card — a hue alone), an `accent` rim with no fill,
    /// an underline alone (the row's fill unchanged). A rim with no alpha draws none.
    readonly property color aimFill: Theme.bgHover
    readonly property color aimRim: "transparent"

    /// The answers one row opens with, read as it opens (slots freeze in a binding — rules/app-ui.md). Every field is
    /// filled for every section; the ones a section does not answer stay empty, which decides the lines. Asked of the
    /// row, which carries the models (`sectionModel` / `worktreesModel` / `branchesModel`).
    function answers(row) {
        const leaf = !row.folder
        const kind = row.kindHint
        // The branch measured against this reading, or — on a worktree's row — the branch that worktree holds. Both
        // name a BRANCHES row.
        const local = kind === "remote" && leaf && row.sectionModel !== null
                    ? row.sectionModel.trackedBy(row.fullName) : ""
        const branch = kind === "worktree" && leaf ? row.bucket : ""
        // What that branch reads, and whether git can reach it (`readingOf`): a branch row asks its own section, a row
        // naming another's branch asks that branch's.
        const asked = kind === "worktree" && branch !== "" && row.branchesModel !== null ? branch : ""
        // The branch's measure: its own row carries it as a role (a fetch moves it); a row naming another's asks.
        const counts = asked !== "" ? row.branchesModel.countsOf(asked) : row.counts
        const reads = kind === "branch" ? navFacts.readingOf(row.sectionModel, row.fullName)
                    : navFacts.readingOf(asked !== "" ? row.branchesModel : null, asked)
        // The remotes carrying this tag, each `{remote, apart}` — apart from where the remote this window acts on has
        // it (`NavSectionModel.tagRemotes`). One call for both halves, so they cannot disagree. Not
        // `remoteTagDrift`, which measures against the copy here. Headless: `nav-open-tag` on `--preset tagremotes`.
        const tagged = kind === "tag" && leaf && row.sectionModel !== null
        const remotes = tagged ? row.sectionModel.tagRemotes(row.fullName, row.pushRemote) : []
        // The copy here, weighed by the same test as those remotes: its own commit against the right reading
        // (`NavSectionModel.tagApartAt`). A name only a remote has has no copy here to weigh.
        const hereApart = tagged && !row.only_remote
                        && row.sectionModel.tagApartAt(row.fullName, row.oid_hex, row.pushRemote)
        // Who that reading belongs to, as the note of a holder apart from it names them; empty where the remotes
        // disagree and nobody decides (`NavSectionModel.tagWeighedAgainst`).
        const by = tagged ? row.sectionModel.tagWeighedAgainst(row.fullName, row.pushRemote) : ""
        // The worktree holding the branch this row is about: its own on a BRANCHES row, the one named above on a
        // REMOTES row — asked by that local's name, since a remote-tracking ref is nobody's checkout. A worktree's row
        // asks nobody — it is the worktree. A REMOTES row with all three lines (a reading, a local tracking it, another
        // worktree holding that local) is built only by `--preset tracked-elsewhere` (headless `nav-open`).
        const holds = kind === "branch" ? row.fullName : kind === "remote" ? local : ""
        const held = row.folder || holds === "" || row.worktreesModel === null ? ""
                   : row.worktreesModel.worktreeHolding(holds)
        // The commit each named line stands on — where a press on it takes the graph.
        const named = local !== "" ? local : branch
        const tip = named === "" || row.branchesModel === null ? "" : row.branchesModel.oidOfName(named)
        return {
            // A worktree is named by its folder and lives at a path, a stash by its message (git knows it by its
            // selector, `stash@{0}`); every other row is named by its full name.
            "name": (kind === "worktree" || kind === "stash") && leaf ? row.name : row.fullName,
            "path": kind === "worktree" && leaf ? row.fullName : "",
            "remotes": remotes,
            // The remote this window's tag rows act on, and who the right reading belongs to. TAGS only.
            "against": kind === "tag" ? row.pushRemote : "",
            "by": by,
            // Why a holder apart from that reading wears the warning — one sentence for every holder of this name.
            "note": tagged ? navFacts.apartNote(by) : "",
            // The copy here stands apart from it: the row's own name wears the carriers' warning, and a rest on it
            // says why (`nameNote`).
            "hereApart": hereApart,
            "nameNote": hereApart ? navFacts.apartNote(by) : "",
            "local": local,
            "branch": branch,
            // Shown as the folder the path ends in. Asked only when there is one, so this table runs where `GitFacts`
            // is absent (`tests/qml/tst_navrowlight.qml`).
            // By its folder, the repository's own worktree too — the one exception to the rule of naming it by its
            // branch (デザイン規約 §ref の種別「リポジトリ自身の worktree の呼び名」), on BRANCHES' and REMOTES' opened
            // lines: the row above already says that branch, and the same word twice says nothing (user decision —
            // ask before changing).
            "heldBy": held === "" ? "" : GitFacts.pathLeaf(held),
            // The holder is the repository's own worktree, which wears the house (`NavSectionModel.homeBranch`).
            "heldHome": held !== "" && holds === row.worktreesModel.homeBranch,
            "upstream": reads.upstream,
            "gone": reads.gone,
            "upstreamHere": reads.upstreamHere,
            // The commit the row itself stands on — a line going there is the row's own (`joined`).
            "at": row.oid_hex,
            // Where a press on the line naming each of them goes (`place`).
            "branchTo": navFacts.place("branch", named, tip),
            "heldTo": held === "" ? null : navFacts.place("worktree", held, row.worktreesModel.headOfWorktree(held)),
            "upstreamTo": reads.upstreamTo,
            "counts": counts,
            // The state git noted on a checkout, and the words that came with it (`Role::Change` / `Role::OrigPath`).
            "state": kind === "worktree" && leaf ? row.change : "",
            "why": kind === "worktree" && leaf ? row.orig_path : ""
        }
    }

    /// Those answers as the lines they draw, in reading order — the table. A line nobody filled is left out.
    function lines(kind, a) {
        const drawn = kind === "branch" ? [navFacts.worktreeLine(a), navFacts.readingLine(a)]
                    : kind === "remote" ? [navFacts.branchLine(a.local, a.counts, a.branchTo),
                                           navFacts.worktreeLine(a)]
                    // The repository's own worktree is already named by its branch (`NavRowBody.homeWorktree`), so
                    // the line naming it again is left out; its measure goes to the row's own line (`NavRowBody`'s
                    // track seat).
                    : kind === "worktree" ? [a.state === "MAIN" ? null
                                                                : navFacts.branchLine(a.branch, a.counts, a.branchTo),
                                             navFacts.readingLine(a), navFacts.stateLine(a)]
                    // One line per remote carrying the tag — the one section whose lines are a list.
                    : kind === "tag" ? a.remotes.map(carried => navFacts.carrierLine(carried, a.note))
                    : []
        return navFacts.joined(drawn.filter(line => line !== null), a.at)
    }
    /// Two ways to one commit are one target — a press goes to a commit, so two targets for it ask one question twice:
    /// a line going where the row stands drops its `to` (its press is the row's click), and one going where the line
    /// above goes shares that band (`withAbove`). Only neighbours are compared — the table's order already puts every
    /// such pair side by side.
    function joined(lines, at) {
        for (let i = 0; i < lines.length; i++) {
            if (lines[i].to && lines[i].to.oid === at)
                lines[i].to = null
        }
        for (let j = 0; j < lines.length; j++) {
            const to = lines[j].to
            const above = j > 0 ? lines[j - 1].to : null
            lines[j].withAbove = !!to && !!above && above.oid === to.oid
        }
        return lines
    }

    /// Where a line goes when pressed: the commit, and the row of this panel that is that name (its key,
    /// `NavList.keyOf`). Null where there is no commit — the line is then the row's own to click.
    function place(section, full, oid) {
        return full === "" || oid === "" ? null : { "key": section + ":" + full, "oid": oid }
    }

    /// A BRANCHES branch named from elsewhere: that section's mark and colour, and the measure its own row draws
    /// (`counts`, as `NavSectionModel.countsOf` answers it). `to` is where a press on the name goes (`place`).
    function branchLine(name, counts, to) {
        return name === "" ? null
             : { "mark": "branch", "markTint": Theme.accent, "text": name, "tone": Theme.textSecondary,
                 "counts": counts, "note": "", "to": to }
    }
    /// The worktree holding the branch this row is about, in the WORKTREES section's mark and colour
    /// (規約 §ref の種別).
    function worktreeLine(a) {
        return a.heldBy === "" ? null
             : { "mark": a.heldHome ? "home" : "tree", "markTint": Theme.success, "text": a.heldBy,
                 "tone": Theme.textSecondary, "note": "", "to": a.heldTo }
    }
    /// What branch `name` is measured against, asked of the branches' section `model` (`NavSectionModel.readingOf`),
    /// wherever it stands: a reading listed on a remote, a branch here (`remote = .`), or gone from the listing.
    /// `upstreamHere` names the section the upstream is a row of: its mark, and where a press goes (`readingLine`). A
    /// null `model`, or a branch measured against nothing, reads an empty `upstream`.
    function readingOf(model, name) {
        const read = model === null ? undefined : model.readingOf(name)
        if (read === undefined)
            return { "upstream": "", "gone": false, "upstreamHere": false, "upstreamTo": null }
        const section = read.upstreamHere ? "branch" : "remote"
        return { "upstream": read.upstream, "gone": read.gone, "upstreamHere": read.upstreamHere,
                 "upstreamTo": navFacts.place(section, read.upstream, read.upstreamOid) }
    }
    /// What that branch is measured against (`readingOf`), in the mark and colour of the section it is a row of — a
    /// remote's reading, or a branch here in BRANCHES' (規約 §ref の種別). One git cannot reach says so in git's word
    /// (`gone`), the whole line in `warning`, and goes nowhere: the row's far-end mark wears `!`, but a mark cannot
    /// tell "nothing to follow" from "something to follow", so the line says it in words. Name first, since every
    /// line's words start in one column.
    function readingLine(a) {
        if (a.upstream === "")
            return null
        const tone = a.gone ? Theme.warning : Theme.textSecondary
        return { "mark": a.upstreamHere ? "branch" : "remote",
                 "markTint": a.gone ? Theme.warning : a.upstreamHere ? Theme.accent : Theme.textSecondary,
                 "text": a.gone ? qsTr("%1 is gone").arg(a.upstream) : a.upstream,
                 "tone": tone, "note": "", "to": a.gone ? null : a.upstreamTo }
    }
    /// One remote carrying this tag, by name alone. Whether it stands on the right reading is said by colour, `warning`
    /// (user decision; デザイン規約 §状態), and why by the note a rest opens — a clause on one line would make
    /// the column ragged. It goes nowhere: a remote is not a row of this panel. But it names that remote on its own, so
    /// a menu asked for on it acts on that remote (`aim`, `NavRowFacts.lineMenu`).
    function carrierLine(carried, note) {
        const tint = carried.apart ? Theme.warning : Theme.textSecondary
        return { "mark": "remote", "markTint": tint, "text": carried.remote,
                 "tone": tint,
                 "note": carried.apart ? note : "", "to": null, "aim": carried.remote }
    }
    /// Why a holder of a tag wears the warning, given who the right reading belongs to (`by`, as a sentence lists
    /// them): its reading stands elsewhere — or, with nobody to name, the remotes disagree and every holder does. One
    /// sentence for every holder — a remote's line, the copy here (the row's own name), a reading in a chip's card —
    /// and the same one the menus' delete rows say (`Words.differsFrom`).
    function apartNote(by) {
        return by !== "" ? Words.differsFrom(by) : Words.remotesDisagree
    }
    /// The same said inside a chip's card, as the line under a tag's name (`RowHoverHost.mateOf`): nothing can hover
    /// over a card that hover opened (デザイン規約 §hover のツールチップ), so the reason stands on the card itself,
    /// in the shape a gone upstream's line has there. It goes nowhere: it names no ref.
    function apartLine(note) {
        return { "mark": "remote", "markTint": Theme.warning, "text": note,
                 "tone": Theme.warning, "note": "", "to": null }
    }
    /// The one state a mark cannot name: a folder git can no longer find (`!` names nothing). A lock's padlock says it
    /// all — its reason is the locker's words, not this panel's (デザイン規約 §左メニューの所作). Read off `change`, the
    /// slot the row's lead mark is drawn from (`NavRowBody.seatMark`), so the mark and the line cannot disagree.
    function stateLine(a) {
        return a.state !== "PRUNABLE" ? null
             : { "mark": "", "markTint": Theme.warning, "text": qsTr("Folder is gone"),
                 "tone": Theme.warning, "note": "", "to": null }
    }
}
