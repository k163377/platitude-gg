import QtQuick
import QtTest
import platitude.ui
import platitude.ui.words

// What the discard log says of an entry (`RecoverEntries`): what the operation did, what each
// part took, and what the restore makes of it — and the time, the moment first.
Item {
    id: root

    readonly property RecoverEntries shown: RecoverEntries {
        id: shown
    }

    TestCase {
        name: "RecoverWords"

        /// A test that names worktrees through `calledOf` hands the default back however it ends.
        function cleanup() {
            shown.calledOf = path => null
        }

        function part(restore, fields) {
            const made = { restore: restore, name: "", with: "", look: "commit", tip: "1a2b3c4d", remote: "",
                           lost: 0, files: 0, notCopied: 0 }
            for (const key in fields)
                made[key] = fields[key]
            return made
        }
        function row(kind, name, parts, remote) {
            return { kind: kind, name: name, remote: remote === undefined ? "" : remote, worktree: "", at: 0, lost: 0,
                     parts: parts }
        }

        /// The name first, then what was done to it: a row cut at its end loses the doing first.
        function test_the_title_names_the_thing_then_says_what_was_done() {
            const one = [part("branch", { name: "x", lost: 2 })]
            compare(shown.titleOf(row("reset", "main", one)), "main reset")
            compare(shown.titleOf(row("amend", "main", one)), "main amended")
            compare(shown.titleOf(row("rebase", "topic", one)), "topic rebased", "a rebase moves its branch alone")
            compare(shown.titleOf(row("rebase", "base, topic", one)), "base and topic rebased")
            compare(shown.titleOf(row("rebase", "a, b, c", one)), "a, b and c rebased")
            compare(shown.titleOf(row("moved", "spike", one)), "spike moved")
            compare(shown.titleOf(row("left-detached", "c", one)), "Detached HEAD left behind")
            compare(shown.titleOf(row("reset", "", one)), "Detached HEAD reset", "moved on no branch")
            compare(shown.titleOf(row("amend", "", one)), "Detached HEAD amended")
            compare(shown.titleOf(row("rebase", "", one)), "Detached HEAD rebased")
            compare(shown.titleOf(row("deleted", "3.x", one)), "3.x deleted")
            compare(shown.titleOf(row("deleted", "3.x", one, "origin")), "3.x deleted both locally and on origin")
            compare(shown.titleOf(row("deleted-remote-branch", "feature", one, "origin")), "origin/feature deleted")
            compare(shown.titleOf(row("force-pushed", "main", one, "origin")), "origin/main force-pushed")
            // The kind is the mark's to say: a tag and a worktree with no word for what they are.
            compare(shown.titleOf(row("deleted-tag", "v1", one)), "v1 deleted")
            compare(shown.titleOf(row("deleted-tag", "v1", one, "origin")), "v1 deleted both locally and on origin")
            compare(shown.titleOf(row("deleted-remote-tag", "v1", one, "origin")), "v1 deleted on origin")
            compare(shown.titleOf(row("force-pushed-tag", "v1", one, "origin")), "v1 force-pushed to origin")
            compare(shown.titleOf(row("removed-worktree", "side", one)), "side removed")
            // A remote's name says what it is: the cloud is its branches' mark too.
            compare(shown.titleOf(row("removed-remote", "fork", one)), "Remote fork removed")
            compare(shown.titleOf(row("dropped-stash", "On main: x", one)), "Stash dropped")
            compare(shown.titleOf(row("popped-stash", "On main: x", one)), "Stash popped")
        }

        /// The left menu's row opens on the kind's mark, so it names every thing by its own name — a stash by its
        /// message — and says the rest as the sentence does.
        function test_a_row_of_the_list_names_the_thing_itself() {
            const one = [part("branch", { name: "x", lost: 2 })]
            compare(shown.listTitleOf(row("dropped-stash", "On main: x", one)), "On main: x dropped")
            compare(shown.listTitleOf(row("popped-stash", "On main: x", one)), "On main: x popped")
            for (const kind of ["reset", "deleted-tag", "removed-worktree", "left-detached"])
                compare(shown.listTitleOf(row(kind, "side", one)), shown.titleOf(row(kind, "side", one)), kind)
        }

        /// The row's first line is its name, and what was done goes to its own line: the lead is the name the list
        /// title opens with, none where it opens on no name.
        function test_a_row_of_the_list_leads_with_the_name_it_opens_on() {
            const one = [part("branch", { name: "x", lost: 2 })]
            compare(shown.listLeadOf(row("reset", "main", one)), "main".length)
            compare(shown.listLeadOf(row("popped-stash", "On main: x", one)), "On main: x".length)
            compare(shown.listLeadOf(row("force-pushed", "main", one, "origin")), "origin/main".length)
            compare(shown.listLeadOf(row("removed-remote", "fork", one)), "Remote fork".length,
                    "a remote's word and name are one name")
            compare(shown.listLeadOf(row("reset", "", one)), 0, "Detached HEAD is no name")
            compare(shown.listLeadOf(row("left-detached", "c", one)), 0)
            compare(shown.listLeadOf(row("discarded", "", [part("changes", { files: 2 })])), 0)
        }

        /// Work thrown away alone is told by the row itself (`2 files discarded`): its part says nothing more in the
        /// open row. A stash's part is the row's too; one copy of several, or one that lost files, is said apart.
        function test_the_part_the_row_says_is_not_said_again() {
            const changes = part("changes", { files: 2 })
            compare(shown.inRowOf(row("discarded", "", [changes]), changes), true)
            compare(shown.inRowOf(row("discarded", "", [changes, changes]), changes), false)
            compare(shown.inRowOf(row("discarded", "", [part("changes", { files: 2, notCopied: 1 })]),
                                  part("changes", { files: 2, notCopied: 1 })), false)
            const stash = part("stash", { name: "On main: x" })
            compare(shown.inRowOf(row("dropped-stash", "On main: x", [stash]), stash), true)
            const branch = part("branch", { name: "x", lost: 2 })
            compare(shown.inRowOf(row("reset", "main", [branch]), branch), false)
        }

        /// The folds go by how long before the log opened an entry was taken, not by the clock: the first day, three
        /// days, a week, and older — one taken since stands in the first.
        function test_a_fold_is_how_long_before_the_log_opened() {
            const since = 1790000000
            compare(shown.bucketOf(since - 86399, since), "day")
            compare(shown.bucketOf(since - 86400, since), "days3")
            compare(shown.bucketOf(since - 3 * 86400 + 1, since), "days3")
            compare(shown.bucketOf(since - 3 * 86400, since), "week")
            compare(shown.bucketOf(since - 7 * 86400 + 1, since), "week")
            compare(shown.bucketOf(since - 7 * 86400, since), "older")
            compare(shown.bucketOf(since + 60, since), "day", "taken after the log opened")
            // What the log is read from first is the first fold, to its last second.
            compare(shown.bucketOf(shown.firstFoldFrom(since), since), "day")
            compare(shown.bucketOf(shown.firstFoldFrom(since) - 1, since), "days3")
        }

        /// The row's names are code with no mark of their own — the row's mark says the kind.
        function test_a_row_of_the_list_sets_its_names_as_code_with_no_mark() {
            const one = [part("branch", { name: "x", lost: 2 })]
            const stash = shown.listMarksOf(row("dropped-stash", "On main: x", one))
            compare(stash.map(mark => [mark[0], mark[1], mark[3]]), [[0, "", 10]], "the stash's message, first")
            const both = shown.listMarksOf(row("deleted-tag", "v1", one, "origin"))
            compare(both.map(mark => [mark[0], mark[1], mark[3]]), [[0, "", 2], [31, "", 6]], "the tag and the remote")
            const moved = row("rebase", "a, b, c", one)
            compare(shown.listMarksOf(moved).map(mark => shown.listTitleOf(moved).substr(mark[0], mark[3])),
                    ["a", "b", "c"], "each of a rebase's names on its own")
            compare(shown.listMarksOf(row("left-detached", "c", one)), [], "a detached HEAD has no name")
        }

        function test_thrown_away_work_is_counted_by_its_paths_and_goes_back_where_it_was() {
            const work = part("changes", { name: "repo", look: "uncommitted", files: 2 })
            const discarded = row("discarded", "main", [work])
            compare(shown.titleOf(discarded), "2 files discarded")
            const entry = shown.entryOf(discarded)
            compare(entry.mark, "minus", "the deleted file's mark")
            compare(entry.parts[0].text, "2 uncommitted")
            compare(entry.parts[0].restore, "back into repo")
            compare(shown.titleOf(row("deleted-untracked", "main", [work])), "2 untracked files deleted")
            work.files = 1
            compare(shown.titleOf(row("discarded", "main", [work])), "1 file discarded")
            compare(shown.titleOf(row("deleted-untracked", "main", [work])), "1 untracked file deleted")
            work.notCopied = 1
            compare(shown.takenOf(row("discarded", "main", [work]), work), "1 uncommitted, 1 not copied")
            compare(shown.titleOf(row("discarded", "main", [work])), "2 files discarded", "uncopied files count")
            work.files = 0
            compare(shown.takenOf(row("discarded", "main", [work]), work), "1 not copied", "nothing copied")
        }

        /// A worktree is named as everything else names it (`calledOf`): the repository's own by the branch it has
        /// out, behind the house; another by its folder, behind the tree.
        function test_a_worktree_is_named_as_everything_else_names_it() {
            shown.calledOf = path => path === "C:/work/repo" ? { called: "main", home: true }
                                                             : { called: "side", home: false }
            const into = part("changes", { name: "repo", look: "uncommitted", files: 2, worktreePath: "C:/work/repo" })
            const work = shown.entryOf(row("discarded", "main", [into]))
            compare(work.parts[0].restore, "back into main", "the repository's own, by its branch")
            compare(work.parts[0].restoreMarks.map(mark => mark[1]), ["home"])

            const ownRow = row("reset", "main", [part("branch", { name: "main", lost: 1 })])
            ownRow.worktree = "repo"
            ownRow.worktreePath = "C:/work/repo"
            const own = shown.entryOf(ownRow)
            compare(own.worktree, "main", "read from a linked worktree: in the repository's own")
            compare(own.worktreeMark, "home")
            const sideRow = row("reset", "topic", [part("branch", { name: "topic", lost: 1 })])
            sideRow.worktree = "side"
            sideRow.worktreePath = "C:/work/side"
            compare(shown.entryOf(sideRow).worktreeMark, "tree")
            compare(shown.entryOf(row("reset", "main", [part("branch", { name: "main", lost: 1 })])).worktree, "",
                    "this worktree's own is not said")
        }

        /// The title's names each wear their kind's mark: the branch, the tag, the folder; a remote's branch is one
        /// name behind the one cloud; a rebase's names each behind their own. A restore's line names its branch and
        /// what it tracks behind theirs.
        function test_the_title_s_names_wear_their_kinds_marks() {
            const one = [part("branch", { name: "x", lost: 1 })]
            const kindsOf = r => shown.titleMarksOf(r).map(mark => mark[1])
            compare(kindsOf(row("reset", "main", one)), ["branch"])
            compare(kindsOf(row("deleted-tag", "v1.0", one)), ["tag"])
            compare(kindsOf(row("removed-worktree", "side", one)), ["tree"])
            const removed = row("removed-remote", "fork", one)
            compare(kindsOf(removed), ["remote"])
            compare(shown.titleOf(removed).substr(shown.titleMarksOf(removed)[0][0], 4), "fork",
                    "the cloud on the remote's own name, the word before it")
            compare(kindsOf(row("rebase", "topic", one)), ["branch"], "a rebase of one branch")
            for (const [name, each] of [["base, topic", ["base", "topic"]], ["a, b, c", ["a", "b", "c"]]]) {
                const moved = row("rebase", name, one)
                compare(shown.titleMarksOf(moved).map(mark => mark[1]), each.map(() => "branch"), "each behind its own")
                compare(shown.titleMarksOf(moved).map(mark => shown.titleOf(moved).substr(mark[0], mark[3])), each)
            }
            // A folder's name may hold what joins a rebase's names: it stays one name.
            compare(kindsOf(row("removed-worktree", "a, b", one)), ["tree"], "a worktree's folder")
            compare(shown.titleOf(row("removed-worktree", "a, b", one)), "a, b removed")
            for (const kind of ["force-pushed", "deleted-remote-branch"]) {
                const pushed = row(kind, "topic", one, "origin")
                const marks = shown.titleMarksOf(pushed)
                compare(marks.map(mark => mark[1]), ["remote"], kind + ": one cloud")
                compare(shown.titleOf(pushed).substr(marks[0][0], marks[0][3]), "origin/topic", kind + ": one name")
            }
            const own = part("branch", { name: "spike", with: "origin/spike", lost: 2 })
            const restore = shown.entryOf(row("deleted", "spike", [own], "origin")).parts[0]
            compare(restore.restoreMarks.map(mark => mark[1]), ["branch", "remote"])
            compare(restore.restoreMarks.map(mark => restore.restore.substr(mark[0], mark[3])),
                    ["spike", "origin/spike"])
        }

        function test_each_part_says_what_it_took_and_what_comes_back() {
            const own = part("branch", { name: "spike", with: "origin/spike", lost: 2 })
            const theirs = part("branch", { name: "spike-pgg-restored", remote: "origin", lost: 1 })
            const entry = shown.entryOf(row("deleted", "spike", [own, theirs], "origin"))
            compare(entry.parts[0].text, "2 commits")
            compare(entry.parts[0].restore, "as spike, tracking origin/spike")
            compare(entry.parts[0].mark, "branch")
            compare(entry.parts[1].text, "1 commit")
            compare(entry.parts[1].restore, "as spike-pgg-restored")
            compare(entry.parts[1].mark, "remote", "a remote's branch wears the remote's mark")

            const merged = part("branch", { name: "done", lost: 0 })
            compare(shown.takenOf(row("deleted", "done", [merged]), merged), "No commits of its own")
            const tag = part("tag", { name: "v1" })
            compare(shown.entryOf(row("deleted-tag", "v1", [tag])).parts[0].text, "At 1a2b3c4d")
            compare(shown.restoredAs(tag), "as v1")
            const stash = part("stash", { name: "On main: try", look: "stash", files: 1 })
            compare(shown.restoredAs(stash), "back to the stashes")
            const worktree = part("worktree", { name: "C:/work/side", with: "side-work" })
            compare(shown.restoredAs(worktree), "as a worktree there, on side-work")
            // A remote keeps no commit of the remote's: what it took is where it fetched from.
            const fork = part("remote", { name: "fork", with: "https://example.invalid/fork.git", look: "absent" })
            const remote = shown.entryOf(row("removed-remote", "fork", [fork])).parts[0]
            compare(remote.text, "https://example.invalid/fork.git")
            compare(remote.restore, "as fork")
            compare(remote.mark, "remote")
            compare(remote.restoreMarks.map(mark => mark[1]), ["remote"])
        }

        // Where it was taken, in the mark (`RecoverMark`): a remote's tag alone wears the cloud on the
        // shoulder a step down; here and on a remote at once is the pair; a remote's branch is the cloud itself.
        function test_the_mark_says_where_it_was_taken() {
            const tag = part("tag", { name: "v1" })
            const theirTag = part("tag", { name: "v1", remote: "origin" })
            const branch = part("branch", { name: "x", lost: 1 })
            const cases = [
                [row("deleted-tag", "v1", [tag]), "tag", false, false, Theme.refTag],
                [row("deleted-remote-tag", "v1", [theirTag], "origin"), "tag", true, false, Theme.refTagDim],
                [row("force-pushed-tag", "v1", [theirTag], "origin"), "tag", true, false, Theme.refTagDim],
                [row("deleted-tag", "v1", [tag], "origin"), "tag", false, true, Theme.refTag],
                [row("deleted", "x", [branch], "origin"), "branch", false, true, Theme.accent],
                [row("deleted", "x", [branch]), "branch", false, false, Theme.accent],
                [row("deleted-remote-branch", "x", [branch], "origin"), "remote", false, false, Theme.textSecondary],
                [row("force-pushed", "x", [branch], "origin"), "remote", false, false, Theme.textSecondary],
                [row("removed-remote", "fork", [branch]), "remote", false, false, Theme.textSecondary]
            ]
            for (const [given, mark, badged, paired, tint] of cases) {
                const entry = shown.entryOf(given)
                compare(entry.mark, mark, given.kind + " " + given.remote)
                compare(entry.badged, badged, given.kind + " " + given.remote + " badged")
                compare(entry.paired, paired, given.kind + " " + given.remote + " paired")
                compare(Qt.colorEqual(entry.tint, tint), true, given.kind + " " + given.remote + " tint")
            }
            // A part is one thing: the remote's tag of a delete that reached two objects wears the cloud, the one
            // here does not.
            const both = shown.entryOf(row("deleted-tag", "v1", [tag, theirTag], "origin"))
            compare(both.parts[0].badged, false)
            compare(both.parts[1].badged, true)
            compare(Qt.colorEqual(both.parts[1].tint, Theme.refTagDim), true)
        }

        function test_the_moment_comes_first_then_how_long_ago() {
            const now = 1790000000
            compare(shown.ago(now - 30, now), "Just now")
            compare(shown.ago(now - 120, now), "2m ago")
            compare(shown.ago(now - 3 * 3600, now), "3h ago")
            compare(shown.whenWords(now - 120, now), Words.stamp(now - 120) + " (2m ago)")
        }

        function test_the_rows_are_worded_whole() {
            shown.rows = [row("reset", "main", [part("branch", { name: "main-pgg-restored", lost: 2 })])]
            compare(shown.entries.length, 1)
            compare(shown.entries[0].title, "main reset")
            compare(shown.entries[0].parts[0].text, "2 commits")
            shown.rows = []
        }
    }
}
