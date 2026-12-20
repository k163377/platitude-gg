import QtQuick
import QtTest
import platitude.ui
import platitude.ui.words

// The dress a report wears: the three answers `ReportWords` gives for one kind, and what a real `NoticeBar` does with
// them (デザイン規約 §答えの要らない報せ). Which report arrives is the page's and the headless verbs prove it; the
// switch over the kind is asked here, every arm in one process
// (rules-refs/app-ui.md「その条件表は QML 部品テストへ移し」). Every expected line is the source text — `qsTr`
// returns it with no translator installed, and `qmltestrunner` installs none — never another answer of `ReportWords`;
// the log's own title and link (`Words.commandsTitle` / `commandsHref`) are names the lines point at, read as they are.
Item {
    id: root
    width: 420
    height: 200

    /// The longest second line the screen says with no name in it, wider than the bar (`stale-stage`), and the
    /// sentence as `ReportWords` gives it.
    readonly property string longLine: "The file changed on disk since these rows were read. It has been read again —"
                                       + " make the selection on the rows that are there now."

    NoticeBar {
        id: bar
        width: root.width
    }
    SignalSpy {
        id: acknowledged
        target: bar
        signalName: "acknowledged"
    }
    SignalSpy {
        id: linked
        target: bar
        signalName: "linkAsked"
    }
    /// Somewhere else for the focus to go, since the bar hands the pill the focus as it opens.
    Item { id: elsewhere }

    TestCase {
        name: "ReportDress"
        when: windowShown

        function init() {
            bar.open = false
            bar.room = Infinity
            acknowledged.clear()
            elsewhere.forceActiveFocus()
            // Fully shut first: a case reading the height mid-animation would read the previous one.
            tryVerify(() => bar.shut)
        }

        /// A copy of the page's door (`RepoPage.showReport`): heading, our second line, tone. It proves nothing about
        /// the real door — one dropping an answer leaves every case here green; that claim is carried by
        /// `report-tone half-rename`.
        function dress(kind, remote, name, fact) {
            bar.label = ReportWords.writeReported(kind, remote, name)
            bar.detail = ReportWords.writeReportedWhy(kind, remote, name, fact)
            bar.tone = ReportWords.reportTone(kind)
            bar.marks = ReportWords.reportMarks(kind, remote, name, ReportWords.reportNamesWorktree(kind) ? "tree" : "")
            bar.detailPlace = ReportWords.reportPlace(kind)
            bar.detailHref = bar.detailPlace === "" ? "" : Words.commandsHref
            bar.open = true
        }

        /// A worktree the removal left standing: the gesture's colour, and the worktree's name in the heading behind
        /// the tree mark every worktree's name wears (デザイン規約 §ref の種別「名前の印」). Both kinds, and a
        /// report naming no worktree, since a bar that marks every heading passes the first half alone.
        function test_a_worktree_git_kept_is_named_behind_the_tree_mark() {
            compare(ReportWords.reportTone("worktree-kept"), "warning")
            compare(ReportWords.reportTone("worktree-half"), "warning")
            compare(ReportWords.writeReported("worktree-kept", "", "topic"), "topic was not removed")
            compare(ReportWords.writeReported("worktree-half", "", "topic"), "topic was not removed completely")
            compare(ReportWords.writeReportedWhy("worktree-kept"), "It has uncommitted changes.")
            verify(!ReportWords.reportNamesWorktree("rename"), "a branch's name wears no tree")

            dress("worktree-kept", "", "topic", "")
            tryVerify(() => bar.settled && bar.markShown && bar.markCell > 0)
            // The name opens the sentence, where rich text drops a lone leading space: the room must still be there,
            // the seat wide, or the mark is drawn over the name's first letter.
            fuzzyCompare(bar.markSeat.x, bar.markCell, 0.5, "the name was pushed by the whole seat")

            dress("update-rule", "origin", "main", "")
            tryVerify(() => bar.settled)
            compare(bar.marks.map(mark => mark[1]), ["remote"], "no worktree named, no tree: the remote's cloud alone")
        }

        /// The mark goes in front of the name where the sentence says it — last in a tip or first in one about it, at
        /// the seat a heading's own sentence gives it — and never into a word that only holds the same letters (`work`
        /// and `tree` in `worktree`).
        function test_the_tree_mark_stands_before_the_name_and_nowhere_else() {
            compare(Words.tipNameSeat("Checked out in another worktree — tree", "tree"), 34)
            compare(Words.tipNameSeat("Checked out in another worktree — work", "work"), 34)
            compare(Words.tipNameSeat("Checked out in another worktree — rework", "work"), -1,
                    "the letters, not the word")
            compare(Words.tipNameSeat("Den Ordner topic gibt es", "topic"), -1, "a translation that moved it: none")
            compare(Words.tipNameSeat("topic has no commits yet", "topic"), 0, "a tip may open with what it is about")
            compare(Words.tipNameSeat("topics have no commits yet", "topic"), -1, "the letters, not the word")
            compare(Words.tipNameSeat("Checked out in another worktree — Checked", "Checked"), 34,
                    "the seat after the conclusion before the sentence's first word")
            compare(Words.tipNameSeat("anything", ""), -1)
            // A heading's: the seat its own sentence gives the name, first or within, its length with it.
            compare(ReportWords.reportMarks("worktree-kept", "", "removed", "tree"), [[0, "tree", undefined, 7]],
                    "a name that is also a word of the heading: its own seat")
            compare(ReportWords.reportMarks("carried-in-the-way", "", "topic", "tree")[0].slice(0, 2), [13, "tree"])
            compare(ReportWords.reportMarks("update-rule", "origin", "main", "")[0].slice(0, 2),
                    [ReportWords.writeReported("update-rule", "origin", "main").indexOf("origin"), "remote"])
        }

        /// Another worktree's changes not applied here: the worktree's yellow, its name behind the tree mark inside
        /// the heading's sentence, and our own line under it — git's says which files, the log keeps it.
        function test_changes_not_applied_name_their_worktree_inside_the_heading() {
            for (const kind of ["carried-in-the-way", "carried-file-in-the-way", "carried-unread", "carried-refused"]) {
                compare(ReportWords.reportTone(kind), "warning", kind)
                verify(ReportWords.reportNamesWorktree(kind), kind)
                compare(ReportWords.writeReported(kind, "", "topic"), "Changes from topic were not applied", kind)
            }
            compare(ReportWords.writeReportedWhy("carried-in-the-way"),
                    "Uncommitted changes in this worktree would be overwritten.")
            compare(ReportWords.writeReportedWhy("carried-file-in-the-way"),
                    "Files in this worktree would be overwritten.")
            compare(ReportWords.writeReportedWhy("carried-unread"), "Not all of its changes could be read.")
            compare(ReportWords.writeReportedWhy("carried-refused"), "git did not apply them — see GIT COMMANDS")
            dress("carried-in-the-way", "", "topic", "")
            tryVerify(() => bar.settled && bar.markShown && bar.markCell > 0)
        }

        /// A report whose line sends the reader to the command log names it as a place to go, pressed through to the
        /// page with the log's href; a line of its own holds nothing to press.
        function test_a_line_sending_the_reader_to_the_log_names_it_as_a_place_to_go() {
            linked.clear()
            dress("carried-refused", "", "topic", "")
            tryVerify(() => bar.settled)
            verify(bar.pressDetailLink(), "the place word is there to press")
            compare(linked.count, 1)
            compare(linked.signalArguments[0][0], Words.commandsHref)

            dress("carried-in-the-way", "", "topic", "")
            tryVerify(() => bar.settled)
            verify(!bar.pressDetailLink(), "a line naming no place has nothing to press")
            compare(linked.count, 1)
        }

        /// The mark stands where the heading's sentence puts the name, not on the first word spelled like it: a
        /// worktree called `from` is marked where `zzzz`, a name no word of the sentence spells, is.
        function test_a_worktree_named_like_a_word_of_the_heading_is_marked_at_its_own_seat() {
            dress("carried-in-the-way", "", "zzzz", "")
            tryVerify(() => bar.settled && bar.markShown)
            const seat = bar.markSeat.x
            dress("carried-in-the-way", "", "from", "")
            tryVerify(() => bar.settled && bar.markShown)
            compare(bar.markSeat.x, seat)
        }

        /// A worktree that was not made — or made with its hook failed: the same yellow, the same mark, in the
        /// heading the folder would have been (デザイン規約 §worktree を作る). The second line is the screen's, a
        /// branch git left behind named in it.
        function test_a_worktree_not_made_is_named_behind_the_tree_mark_in_yellow() {
            for (const kind of ["worktree-not-added", "worktree-folder-taken", "worktree-place-taken",
                                "worktree-branch-left"]) {
                compare(ReportWords.reportTone(kind), "warning", kind)
                verify(ReportWords.reportNamesWorktree(kind), kind)
                compare(ReportWords.writeReported(kind, "", "hotfix-patch"), "hotfix-patch was not created", kind)
            }
            compare(ReportWords.writeReportedWhy("worktree-folder-taken", "", "", ""), "The folder is not empty.")
            compare(ReportWords.writeReportedWhy("worktree-not-added", "", "", ""),
                    "git turned it down — see GIT COMMANDS")
            compare(ReportWords.writeReportedWhy("worktree-place-taken", "", "", ""),
                    "It is taken by another worktree.")
            compare(ReportWords.writeReportedWhy("worktree-branch-left", "", "hotfix-patch", "hotfix/patch"),
                    "The branch hotfix/patch was made anyway — see GIT COMMANDS")
            compare(ReportWords.reportTone("worktree-hook"), "warning")
            compare(ReportWords.writeReported("worktree-hook", "", "hotfix-patch"),
                    "hotfix-patch was opened in this tab, but its post-checkout hook failed")
            compare(ReportWords.writeReportedWhy("worktree-hook", "", "", ""),
                    "See GIT COMMANDS for what the hook said.")
            compare(ReportWords.reportMarks("worktree-hook", "", "hotfix-patch", "tree")[0].slice(0, 2), [0, "tree"])
            dress("worktree-branch-left", "", "hotfix-patch", "hotfix/patch")
            tryVerify(() => bar.settled && bar.markShown)
            compare(bar.detail, "The branch hotfix/patch was made anyway — see GIT COMMANDS")
        }

        /// A worktree git would not remove, by what kept it: changes, a lock — never its owner's reason —, anything
        /// else, and a removal that stopped part way. Each line the screen's own.
        function test_a_worktree_kept_says_what_kept_it() {
            for (const kind of ["worktree-kept", "worktree-locked", "worktree-refused"]) {
                compare(ReportWords.writeReported(kind, "", "topic"), "topic was not removed", kind)
                compare(ReportWords.reportTone(kind), "warning", kind)
            }
            compare(ReportWords.writeReportedWhy("worktree-locked", "", "topic", ""), "It is locked.")
            compare(ReportWords.writeReportedWhy("worktree-refused", "", "topic", ""),
                    "git turned it down — see GIT COMMANDS")
            compare(ReportWords.writeReportedWhy("worktree-half", "", "topic", ""),
                    "git could not delete everything — see GIT COMMANDS")
        }

        /// A worktree whose folder kept its name: the same yellow and mark, the folder as it still is. git's turning
        /// down sends the reader to the log; what stood at the new path is said here, nobody to quote
        /// (デザイン規約 §worktree の名前を変える).
        function test_a_worktree_not_renamed_is_named_behind_the_tree_mark_and_says_where_to_look() {
            for (const kind of ["worktree-not-renamed", "worktree-rename-taken"]) {
                compare(ReportWords.reportTone(kind), "warning", kind)
                verify(ReportWords.reportNamesWorktree(kind), kind)
                compare(ReportWords.writeReported(kind, "", "loose"), "loose was not renamed", kind)
            }
            compare(ReportWords.writeReportedWhy("worktree-not-renamed"), "git turned it down — see GIT COMMANDS")
            compare(ReportWords.reportPlace("worktree-not-renamed"), Words.commandsTitle)
            compare(ReportWords.writeReportedWhy("worktree-rename-taken"), "Something is already there.")
            compare(ReportWords.reportPlace("worktree-rename-taken"), "", "a line of its own sends nobody anywhere")
            dress("worktree-not-renamed", "", "loose", "")
            tryVerify(() => bar.settled && bar.markShown)
            compare(bar.detail, "git turned it down — see GIT COMMANDS")
            compare(bar.detailPlace, Words.commandsTitle)
        }

        /// Both arms, because either alone passes against a bar painted one colour.
        function test_the_gesture_that_is_still_going_wears_the_other_colour() {
            for (const kind of ["rename", "rename-locked", "half-rename",
                                "rename-unfinished", "stash-rename", "stash-rename-locked", "stash-half",
                                "stash-left-out", "stash-kept", "stash-left-staged",
                                "carried-locked"])
                compare(ReportWords.reportTone(kind), "warning", kind)
            for (const kind of ["update-rule", "delete-rule", "outdated", "pre-push", "pre-push-delete",
                                "commit", "commit-hook", "commit-unsigned",
                                "commit-locked", "stash-gone", "stash-work-in-the-way", "stash-staged-unapplied",
                                "stale-stage", "stage-locked",
                                "unstage-locked",
                                "discard-locked", "conflicted-part", "tip-moved", "op-standing", "pre-rebase",
                                "rewrite-unsigned", "rewrite-commit-hook", "rewrite-locked", "rewrite-untracked",
                                "head-left", "head-moved", "branch-moved", "branch-gone", "tag-moved",
                                "tag-gone", "stop-moved", "stop-ended", "move-stop-moved", "move-stop-ended",
                                "move-standing", "commit-stop-moved", "commit-stop-ended", "amend-stop-moved",
                                "amend-stop-ended", "commit-standing", "amend-standing", "reset-standing",
                                "reword-standing", "stage-standing", "unstage-standing", "stash-standing",
                                "merge-standing", "rebase-standing", "squash-standing", "drop-standing",
                                "pull-standing",
                                "pull-untracked", "restore-remote-taken", "restore-worktree-gone"])
                compare(ReportWords.reportTone(kind), "danger", kind)
            compare(ReportWords.reportTone(""), "danger", "a kind nobody spelled still says so in colour")
        }

        /// A refused rename keeps its box open holding the name: nothing moved and the row is there (デザイン規約
        /// §答えの要らない報せ「改名の箱は書き込みが着いてから閉じる」). A stash that left the list has no row to
        /// stand on.
        function test_a_rename_git_turned_down_keeps_its_box() {
            for (const kind of ["rename", "rename-locked", "stash-rename", "stash-rename-locked"])
                verify(ReportWords.renameStillOpen(kind), kind)
            for (const kind of ["half-rename", "rename-unfinished", "stash-gone", "commit", ""])
                verify(!ReportWords.renameStillOpen(kind), kind)
        }

        /// A stash's files said as a sentence says them, for one, two, three and more: the first ones named whole,
        /// however long the path, the rest counted (`ReportWords.fileList`); a name holding `%2` stays as it is.
        function test_a_stash_landing_names_its_files_and_counts_the_rest() {
            const long = "src/very/deep/folder/with/a/long/path/to/the/settings/file.json"
            const lists = [["u.txt"], ["a/u.txt", "b/u.txt"], ["%2.txt", "b.txt", long],
                           ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"]]
            const named = ["u.txt", "a/u.txt and b/u.txt", "%2.txt, b.txt and " + long, "a.txt, b.txt, c.txt"]
            const leftOut = ["The stash was applied, except one file", "The stash was applied, except 2 files",
                             "The stash was applied, except 3 files", "The stash was applied, except 5 files"]
            const left = [named[0] + " already exists and was not overwritten.",
                          named[1] + " already exist and were not overwritten.",
                          named[2] + " already exist and were not overwritten.",
                          named[3] + " and 2 more already exist and were not overwritten."]
            const kept = [named[0] + " has a conflict", named[1] + " have conflicts", named[2] + " have conflicts",
                          named[3] + " and 2 more have conflicts"]
            const overwritten = ["Uncommitted changes in " + named[0] + " would be overwritten",
                                 "Uncommitted changes in " + named[1] + " would be overwritten",
                                 "Uncommitted changes in " + named[2] + " would be overwritten",
                                 "Uncommitted changes in " + named[3] + " and 2 more would be overwritten"]
            for (let at = 0; at < lists.length; ++at) {
                const files = lists[at]
                compare(ReportWords.fileList(files), named[at], at)
                compare(ReportWords.writeReported("stash-left-out", "", "", files), leftOut[at], at)
                compare(ReportWords.writeReportedWhy("stash-left-out", "", "", "", files), left[at], at)
                compare(ReportWords.writeReported("stash-kept", "", "", files), kept[at], at)
                compare(ReportWords.writeReportedWhy("stash-work-in-the-way", "", "", "", files),
                        overwritten[at] + " — commit those changes first.", at)
            }
            const deleted = [named[0] + " is staged for deletion and also untracked",
                             named[1] + " are staged for deletion and also untracked",
                             named[2] + " are staged for deletion and also untracked",
                             named[3] + " and 2 more are staged for deletion and also untracked"]
            for (let at = 0; at < lists.length; ++at)
                compare(ReportWords.writeReportedWhy("stash-deletion-untracked", "", "", "", lists[at]),
                        deleted[at] + (at === 0 ? " — commit or unstage the deletion first."
                                                : " — commit or unstage the deletions first."), at)
            const conflicts = [named[0] + " has a conflict — resolve it first.",
                               named[1] + " have conflicts — resolve them first.",
                               named[2] + " have conflicts — resolve them first.",
                               named[3] + " and 2 more have conflicts — resolve them first."]
            for (let at = 0; at < lists.length; ++at)
                compare(ReportWords.writeReportedWhy("stash-over-conflicts", "", "", "", lists[at]), conflicts[at], at)
            const ignored = [named[0] + " is ignored, so a file there could be overwritten.",
                             named[1] + " are ignored, so files there could be overwritten.",
                             named[2] + " are ignored, so files there could be overwritten.",
                             named[3] + " and 2 more are ignored, so files there could be overwritten."]
            for (let at = 0; at < lists.length; ++at)
                compare(ReportWords.writeReportedWhy("stash-over-ignored", "", "", "", lists[at]), ignored[at], at)
            const staged = [named[0] + " was staged", named[1] + " were staged", named[2] + " were staged",
                            named[3] + " and 2 more were staged"]
            for (let at = 0; at < lists.length; ++at) {
                for (const kind of ["stash-left-staged", "stash-staged-unapplied"])
                    compare(ReportWords.writeReportedWhy(kind, "", "", "", lists[at]),
                            staged[at] + " to apply the stash and could not be unstaged — see GIT COMMANDS",
                            kind + " " + at)
            }
            compare(ReportWords.writeReported("stash-kept", "", "", []), "The stash conflicted",
                    "a recorded resolution settled every conflict")
            compare(ReportWords.writeReportedWhy("stash-work-in-the-way", "", "", "", []),
                    "Uncommitted changes would be overwritten — commit those changes first.",
                    "git's reason was none the status names")
        }

        /// The subject is whoever decided: the far side for what it decided, the thing that did not move for the
        /// rest. The far side's refusals are two words, and the heading turns on the first whatever the second.
        function test_the_heading_names_what_did_not_happen() {
            compare(ReportWords.writeReported("delete-rule", "origin", "v1.0"), "origin would not delete v1.0")
            compare(ReportWords.writeReported("delete-current", "origin", "main"), "origin would not delete main")
            compare(ReportWords.writeReported("update-rule", "origin", "main"), "origin would not update main")
            compare(ReportWords.writeReported("update-too-large", "origin", "main"), "origin would not update main")
            for (const kind of ["outdated", "pre-push"])
                compare(ReportWords.writeReported(kind, "origin", "main"), "main was not sent to origin", kind)
            compare(ReportWords.writeReported("pre-push-delete", "origin", "main"), "main was not deleted from origin")
            compare(ReportWords.writeReported("rename", "origin", "main"), "main was not renamed")
            compare(ReportWords.writeReported("rename-locked", "origin", "main"), "main was not renamed")
            compare(ReportWords.writeReported("half-rename", "origin", "main"), "The rename did not finish")
            compare(ReportWords.writeReported("rename-unfinished", "", "renamed"), "The rename did not finish")
            for (const kind of ["stash-rename", "stash-rename-locked"])
                compare(ReportWords.writeReported(kind, "", ""), "The stash was not renamed", kind)
            for (const kind of ["stash-gone", "stash-work-in-the-way", "stash-over-conflicts", "stash-index-changed",
                                "stash-over-ignored"])
                compare(ReportWords.writeReported(kind, "", ""), "Nothing was done to the stash", kind)
            for (const kind of ["carried-over-conflicts", "carried-index-changed", "carried-over-ignored"])
                compare(ReportWords.writeReported(kind, "", "side"), "Changes from side were not applied", kind)
            compare(ReportWords.writeReported("stash-half", "", ""), "The stash was not applied completely")
            compare(ReportWords.writeReported("stash-deletion-untracked", "", ""), "Nothing was stashed")
            compare(ReportWords.writeReported("stash-left-staged", "", ""),
                    "The stash was applied, but some changes stayed staged")
            compare(ReportWords.writeReported("stash-staged-unapplied", "", ""),
                    "Nothing was done to the stash, but some changes stayed staged")
            for (const kind of ["stale-stage", "stage-locked"])
                compare(ReportWords.writeReported(kind, "", ""), "Nothing was staged", kind)
            for (const kind of ["stale-unstage", "unstage-locked"])
                compare(ReportWords.writeReported(kind, "", ""), "Nothing was unstaged", kind)
            for (const kind of ["stale-discard", "discard-locked"])
                compare(ReportWords.writeReported(kind, "", ""), "Nothing was discarded", kind)
            compare(ReportWords.writeReported("conflicted-part", "", ""), "Nothing was taken from this file")
            compare(ReportWords.writeReported("carried-locked", "", "topic"), "Changes from topic were not applied")
            for (const kind of ["commit", "commit-hook", "commit-unsigned", "commit-locked", ""])
                compare(ReportWords.writeReported(kind, "", ""), "The commit was not made", kind)
        }

        /// One heading over every refused rewrite (five the plan's own, two the world as the press found it, five
        /// something after git started); the line underneath says which.
        function test_every_refused_rewrite_says_the_same_thing_did_not_happen() {
            const kinds = ["across-merge", "off-branch", "fold-first", "unfetched-base", "drop-all",
                           "tip-moved", "op-standing", "pre-rebase", "rewrite-unsigned",
                           "rewrite-commit-hook", "rewrite-locked", "rewrite-untracked"]
            for (const kind of kinds)
                compare(ReportWords.writeReported(kind, "origin", "main"), "The history was not rewritten", kind)
        }

        /// A write held to where HEAD was as it was pressed (`session::HeadSeen`) says which write it was — the
        /// report can come down after other presses were made —, and the line underneath what stands otherwise now,
        /// by the branch the press was made on. A report's lines, not a rewrite's: the plan's door is never refused
        /// so and owes them none.
        function test_a_write_held_to_its_head_says_which_write_and_what_stands_now() {
            const undone = {
                "merge": "Nothing was merged", "pull": "Nothing was pulled", "rebase": "Nothing was rebased",
                "cherry-pick": "Nothing was cherry-picked", "revert": "Nothing was reverted",
                "reset": "Nothing was reset", "commit": "The commit was not made",
                "amend": "The commit was not amended", "squash": "The history was not rewritten",
                "drop": "The history was not rewritten", "reword": "The history was not rewritten"
            }
            for (const asked in undone)
                for (const kind of ["head-left", "head-moved"]) {
                    compare(ReportWords.writeReported(kind, "", "main", [], asked), undone[asked], kind + " " + asked)
                    compare(ReportWords.rewriteRefusedWhy(kind), "", kind + ": not the plan's")
                }
            compare(ReportWords.writeReportedWhy("head-left", "", "main", "merge"),
                    "main is no longer the current branch.")
            compare(ReportWords.writeReportedWhy("head-left", "", "", "commit"), "HEAD is no longer detached.")
            compare(ReportWords.writeReportedWhy("head-moved", "", "main", "amend"), "main is on another commit now.")
            compare(ReportWords.writeReportedWhy("head-moved", "", "", "reset"), "HEAD is on another commit now.")
            // The branch wears its mark in the line; the heading names none.
            for (const kind of ["head-left", "head-moved"]) {
                verify(ReportWords.reportNamesRef(kind), kind)
                compare(ReportWords.reportMarks(kind, "", "main", "branch", [], "merge"), [], kind)
                compare(ReportWords.reportWhyMarks(kind, "", "main", "merge", "branch", [])
                             .map(seat => seat.slice(0, 2)), [[0, "branch"]], kind)
            }
        }

        /// A delete held to the commit its row showed the name on says the name was not deleted, and where the name
        /// is now — on another commit —, the name behind its mark in both lines; gone, that nothing was deleted, and
        /// the line alone names it.
        function test_a_delete_held_to_its_row_names_what_was_not_deleted_and_where_it_is() {
            for (const kind of ["branch-moved", "branch-gone", "tag-moved", "tag-gone"]) {
                // A name that is gone is not said to have been kept: the heading names none, the line does.
                const gone = kind.endsWith("-gone")
                compare(ReportWords.writeReported(kind, "", "topic"),
                        gone ? "Nothing was deleted" : "topic was not deleted", kind)
                verify(ReportWords.reportNamesRef(kind), kind)
                compare(ReportWords.rewriteRefusedWhy(kind), "", kind + ": not the plan's")
                const mark = kind.startsWith("tag") ? "tag" : "branch"
                compare(ReportWords.reportMarks(kind, "", "topic", mark, []).map(seat => seat.slice(0, 2)),
                        gone ? [] : [[0, mark]], kind)
                compare(ReportWords.reportWhyMarks(kind, "", "topic", "", mark, []).map(seat => seat.slice(0, 2)),
                        [[0, mark]], kind)
            }
            for (const kind of ["branch-moved", "tag-moved"])
                compare(ReportWords.writeReportedWhy(kind, "", "topic"), "topic is on another commit now.", kind)
            for (const kind of ["branch-gone", "tag-gone"])
                compare(ReportWords.writeReportedWhy(kind, "", "topic"), "topic is already gone.", kind)
        }

        /// The same refusal again is the same news (`NoticeStack.folds`); what went part of the way, or landed with
        /// something to tell, is told each time.
        function test_a_report_of_nothing_done_folds_and_one_that_left_something_does_not() {
            for (const kind of ["half-rename", "rename-unfinished", "stash-half", "stash-left-out", "stash-kept",
                                "stash-left-staged", "stash-staged-unapplied", "worktree-half", "worktree-branch-left",
                                "worktree-hook"])
                verify(!ReportWords.reportDidNothing(kind), kind)
            for (const kind of ["pre-push", "update-rule", "delete-rule", "outdated", "commit-hook", "stage-locked",
                                "rename", "stash-gone", "worktree-kept", "worktree-not-added", "carried-in-the-way",
                                "across-merge", "head-left", "branch-moved", "stop-ended", "move-stop-ended",
                                "move-standing", "commit-stop-ended", "commit-standing", "reset-standing",
                                "pull-untracked", "restore-remote-taken"])
                verify(ReportWords.reportDidNothing(kind), kind)
        }

        /// What this end turns down before git ran is the gesture's plain failure over the reason, and the reason's
        /// name — a branch, a remote, a worktree — wears its mark like any other.
        function test_a_refusal_of_this_ends_own_seats_the_name_it_says() {
            const cases = [["pull-untracked", "", "topic", "branch", "Pulling failed",
                            "topic tracks no branch to pull from."],
                           ["restore-remote-taken", "fork", "", "remote", "Bringing it back failed",
                            "This repository already has a remote called fork."],
                           ["restore-worktree-gone", "", "wt", "tree", "Bringing it back failed",
                            "The worktree wt is gone."]]
            for (const [kind, remote, name, mark, heading, why] of cases) {
                compare(ReportWords.writeReported(kind, remote, name, []), heading, kind)
                compare(ReportWords.writeReportedWhy(kind, remote, name), why, kind)
                compare(ReportWords.reportMarks(kind, remote, name, mark, []), [], kind)
                compare(ReportWords.reportWhyMarks(kind, remote, name, "", mark, []).map(seat => seat.slice(0, 2)),
                        [[why.indexOf(remote + name), mark]], kind)
                compare(ReportWords.reportPlace(kind), "", kind + ": the log has nothing to add")
            }
        }

        /// A way out of a stopped operation that did nothing names the operation its card showed, and what became of
        /// it: the rebase on another commit, or the operation no longer in progress.
        function test_a_way_out_held_to_its_stop_names_the_operation_and_what_became_of_it() {
            const ops = { "rebase": "the rebase", "merge": "the merge", "cherry-pick": "the cherry-pick",
                          "revert": "the revert" }
            for (const op in ops) {
                for (const kind of ["stop-moved", "stop-ended"])
                    compare(ReportWords.writeReported(kind, "", "", [], op),
                            "Nothing was done to " + ops[op], kind + op)
                const over = ops[op][0].toUpperCase() + ops[op].slice(1) + " is no longer in progress."
                compare(ReportWords.writeReportedWhy("stop-ended", "", "", op), over, op)
            }
            compare(ReportWords.writeReportedWhy("stop-moved", "", "", "rebase"),
                    "The rebase is on another commit now.")
        }

        /// A move held to the stop its question showed says where it did not go, the branch behind its mark, over
        /// what became of that stop — or, asked over conflicts alone, over the operation it found standing. No line
        /// of these names the branch again.
        function test_a_move_held_to_its_stop_says_where_it_did_not_go_and_what_stands() {
            const cases = [["move-stop-ended", "cherry-pick", "The cherry-pick is no longer in progress."],
                           ["move-stop-moved", "rebase", "The rebase is on another commit now."],
                           ["move-standing", "rebase", "You are still rebasing. Finish it or put it down first."]]
            const heading = "Did not switch to topic"
            for (const [kind, op, why] of cases) {
                compare(ReportWords.writeReported(kind, "", "topic", [], op), heading, kind)
                compare(ReportWords.writeReportedWhy(kind, "", "topic", op), why, kind)
                verify(ReportWords.reportNamesRef(kind), kind)
                compare(ReportWords.reportMarks(kind, "", "topic", "branch", [], op).map(seat => seat.slice(0, 2)),
                        [[heading.indexOf("topic"), "branch"]], kind)
                compare(ReportWords.reportWhyMarks(kind, "", "topic", op, "branch", []), [], kind)
                compare(ReportWords.rewriteRefusedWhy(kind), "", kind + ": not the plan's")
            }
        }

        /// A press git would have act on a stopped operation, held to the one on screen, says what it did not do as
        /// one held to HEAD does, over what became of that stop — or, none having been on screen, over the operation
        /// it found standing.
        function test_a_press_held_to_its_stop_says_what_it_did_not_do_and_what_became_of_the_stop() {
            const undone = { "commit": "The commit was not made", "amend": "The commit was not amended",
                             "reword": "The history was not rewritten", "stage": "Nothing was staged",
                             "unstage": "Nothing was unstaged", "stash": "Nothing was stashed" }
            for (const asked in undone) {
                const lines = { "-stop-ended": ["merge", "The merge is no longer in progress."],
                                "-stop-moved": ["rebase", "The rebase is on another commit now."],
                                "-standing": ["merge", "You are still merging. Finish it or put it down first."] }
                for (const became in lines) {
                    const [op, why] = lines[became]
                    const kind = asked + became
                    compare(ReportWords.writeReported(kind, "", "", [], op), undone[asked], kind)
                    compare(ReportWords.writeReportedWhy(kind, "", "", op), why, kind)
                    verify(!ReportWords.reportNamesRef(kind), kind)
                }
            }
        }

        /// A press offered with no operation standing, turned down over one found there, says what it did not do, over
        /// which one stands.
        function test_a_press_over_an_operation_found_standing_names_it() {
            const undone = { "reset": "Nothing was reset", "merge": "Nothing was merged",
                             "cherry-pick": "Nothing was cherry-picked", "revert": "Nothing was reverted",
                             "rebase": "Nothing was rebased", "squash": "The history was not rewritten",
                             "drop": "The history was not rewritten", "pull": "Nothing was pulled" }
            const ops = { "merge": "merging", "cherry-pick": "cherry-picking", "revert": "reverting",
                          "rebase": "rebasing" }
            for (const asked in undone) {
                const kind = asked + "-standing"
                for (const op in ops) {
                    compare(ReportWords.writeReported(kind, "", "", [], op), undone[asked], kind + op)
                    compare(ReportWords.writeReportedWhy(kind, "", "", op),
                            "You are still " + ops[op] + ". Finish it or put it down first.", kind + op)
                }
                verify(!ReportWords.reportNamesRef(kind), kind)
            }
        }

        /// A write turned down over files needing Git LFS where git cannot run it (`ReportKind::NeedsLfs`): the
        /// heading says which write, from what was asked; the line is the reason the presses it meets grey with.
        function test_a_write_over_files_needing_lfs_says_which_write_and_why() {
            compare(ReportWords.writeReported("needs-lfs", "", "", [], "reset"), "Nothing was reset")
            compare(ReportWords.writeReportedWhy("needs-lfs", "", "", "reset"), Words.lfsStuck)
            compare(ReportWords.reportTone("needs-lfs"), "danger")
            verify(ReportWords.reportDidNothing("needs-lfs"))
        }

        /// A write turned down over changes git would not copy for a reason not known to be Git LFS's
        /// (`ReportKind::CopyRefused`): the same heading, and git's reason in the log the line sends the reader to.
        function test_a_write_over_changes_git_would_not_copy_sends_the_reader_to_the_log() {
            compare(ReportWords.writeReported("copy-refused", "", "", [], "reset"), "Nothing was reset")
            compare(ReportWords.writeReportedWhy("copy-refused", "", "", "reset"),
                    "Some changes could not be copied — see " + Words.commandsTitle)
            compare(ReportWords.reportPlace("copy-refused"), Words.commandsTitle)
            compare(ReportWords.reportTone("copy-refused"), "danger")
            verify(ReportWords.reportDidNothing("copy-refused"))
        }

        /// A merge or a rebase of a ref's row that landed with the ref pointing to another commit
        /// (`RepoPage.tellRowMoved`): the heading names the ref, the line what went wrong — the write took the
        /// row's commit but the ref had been updated.
        function test_a_write_whose_rows_ref_moved_names_the_ref_and_what_it_took() {
            compare(ReportWords.rowMovedHeading("release"), "release is on another commit now")
            compare(ReportWords.rowMovedLine(false, "abc12345", "release"),
                    "The merge took abc12345, but release had been updated.")
            compare(ReportWords.rowMovedLine(true, "abc12345", "release"),
                    "The rebase went onto abc12345, but release had been updated.")
            // The page seats the names off the same sentences: the ref behind its kind's mark, the commit as code.
            const heading = name => ReportWords.rowMovedHeading(name)
            const marks = Words.marksOf(heading, [["origin/release", "remote"]])
            compare(marks.length, 1)
            compare(marks[0].slice(0, 2), [0, "remote"])
            const named = [["abc12345", Words.unmarked], ["origin/release", "remote"]]
            const took = Words.marksOf((r, n) => ReportWords.rowMovedLine(false, r, n), named)
            compare(took.map(seat => seat.slice(0, 2)), [[15, ""], [29, "remote"]])
        }

        /// The files a stash's report names are seated as code behind the file's mark where its sentences name them
        /// (`reportMarks` / `reportWhyMarks` → `fileMarks`): each named one at its own place, the counted ones
        /// nowhere — a pop's conflicts in the heading, the files left out or in the way on the line under it.
        function test_a_stash_reports_files_are_seated_where_its_sentences_name_them() {
            const files = ["a.txt", "dir/b.txt", "c.txt", "d.txt"]
            const seats = (sentence, marks) => marks.map(seat => sentence.substr(seat[0], seat[3]) + ":" + seat[1])
            const named = ["a.txt:file", "dir/b.txt:file", "c.txt:file"]
            const kept = ReportWords.writeReported("stash-kept", "", "", files)
            compare(kept, "a.txt, dir/b.txt, c.txt and 1 more have conflicts")
            compare(seats(kept, ReportWords.reportMarks("stash-kept", "", "", "", files)), named)
            for (const kind of ["stash-left-out", "stash-work-in-the-way", "stash-deletion-untracked",
                                "stash-left-staged", "stash-staged-unapplied", "stash-over-conflicts",
                                "stash-over-ignored"]) {
                const line = ReportWords.writeReportedWhy(kind, "", "", "", files)
                compare(seats(line, ReportWords.reportWhyMarks(kind, "", "", "", "", files)), named, kind)
            }
        }

        /// Every second line is ours, never anybody's message (デザイン規約 §答えの要らない報せ). Where git ran and
        /// something said no, the line says who and sends the reader to the log, where its words are — and the one
        /// word that goes there is the log's title, read off the line itself (`reportPlace`).
        function test_who_said_no_is_said_and_the_log_is_where_their_words_are() {
            const owed = {
                "pre-push": "The pre-push hook turned it down — see GIT COMMANDS",
                "pre-push-delete": "The pre-push hook turned it down — see GIT COMMANDS",
                "update-rule": "A rule on origin turned it down — see GIT COMMANDS",
                "delete-rule": "A rule on origin turned it down — see GIT COMMANDS",
                "update-rewrite": "origin does not take pushes that rewrite its history — see GIT COMMANDS",
                "delete-no-deletes": "origin does not let branches be deleted — see GIT COMMANDS",
                "update-checked-out": "origin has main checked out in a working tree of its own — see GIT COMMANDS",
                "delete-current": "main is the current branch of origin — see GIT COMMANDS",
                "update-too-large": "The push is larger than origin accepts — see GIT COMMANDS",
                "update-shallow": "origin does not take pushes from a shallow clone — see GIT COMMANDS",
                "update-locked": "Another git process seems to be running on origin — see GIT COMMANDS",
                "delete-refused": "origin turned it down — see GIT COMMANDS",
                "update-refused": "origin turned it down — see GIT COMMANDS",
                "commit": "git turned it down — see GIT COMMANDS",
                "commit-hook": "A commit hook turned it down — see GIT COMMANDS",
                "commit-unsigned": "The commit could not be signed — see GIT COMMANDS",
                "commit-locked": "Another git process seems to be running — see GIT COMMANDS",
                "pre-rebase": "The pre-rebase hook turned it down — see GIT COMMANDS",
                "rewrite-unsigned": "The commit could not be signed — see GIT COMMANDS",
                "rewrite-commit-hook": "A commit hook turned it down — see GIT COMMANDS",
                "rewrite-locked": "Another git process seems to be running — see GIT COMMANDS",
                "rewrite-untracked": "Untracked files would be overwritten — see GIT COMMANDS",
                "rename": "git turned it down — see GIT COMMANDS",
                "rename-locked": "Another git process seems to be running — see GIT COMMANDS",
                "rename-unfinished": "The branch has its new name, but git stopped before the rest moved"
                                     + " — see GIT COMMANDS",
                "half-rename": "The new name was made, but the old one is still there — see GIT COMMANDS",
                "stash-rename": "git turned it down — see GIT COMMANDS",
                "stash-rename-locked": "Another git process seems to be running — see GIT COMMANDS",
                "stash-gone": "It is no longer in the stash list.",
                "stash-index-changed": "Another git process changed the staged files at the same time — try again.",
                "carried-over-conflicts": "This worktree has conflicts — resolve them first.",
                "carried-index-changed": "Another git process changed the staged files at the same time — try again.",
                "carried-over-ignored": "Ignored files in this worktree could be overwritten.",
                "stash-kept": "The stash was kept.",
                "stash-half": "git could not write all of its new files, which the stash still has"
                              + " — see GIT COMMANDS",
                "stage-locked": "Another git process seems to be running — see GIT COMMANDS",
                "unstage-locked": "Another git process seems to be running — see GIT COMMANDS",
                "discard-locked": "Another git process seems to be running — see GIT COMMANDS",
                "carried-refused": "git did not apply them — see GIT COMMANDS",
                "carried-locked": "Another git process seems to be running — see GIT COMMANDS",
                "worktree-hook": "See GIT COMMANDS for what the hook said.",
                "outdated": "origin has commits that this push would drop.",
                "worktree-kept": "It has uncommitted changes."
            }
            for (const kind in owed) {
                compare(ReportWords.writeReportedWhy(kind, "origin", "main", ""), owed[kind], kind)
                compare(ReportWords.reportPlace(kind), owed[kind].indexOf("GIT COMMANDS") >= 0 ? "GIT COMMANDS" : "",
                        kind + ": the place word is the line's own")
            }
            compare(ReportWords.writeReportedWhy("", "", "", ""), "", "a kind nobody spelled is owed no line")
        }

        /// The refusals a read answers, told apart by what the remote turned out to be: holding commits the push would
        /// drop, changed since the last fetch (sending or deleting, a branch or a tag alike), or holding the tag on
        /// another commit. Source text, as below.
        function test_a_refusal_a_read_answers_says_what_the_remote_turned_out_to_be() {
            const said = {
                "outdated": ["origin", "main", "main was not sent to origin",
                             "origin has commits that this push would drop."],
                "moved": ["origin", "main", "main was not sent to origin",
                          "origin has changed since the last fetch."],
                "moved-delete": ["origin", "next", "next was not deleted from origin",
                                 "origin has changed since the last fetch."],
                "tag-elsewhere": ["origin", "v6.3", "v6.3 was not sent to origin",
                                  "origin already has v6.3 on another commit."]
            }
            for (const kind in said) {
                const [remote, name, heading, why] = said[kind]
                compare(ReportWords.writeReported(kind, remote, name), heading, kind)
                compare(ReportWords.writeReportedWhy(kind, remote, name), why, kind)
                compare(ReportWords.reportTone(kind), "danger", kind)
            }
        }

        /// The three the plan turns down reach the row menu's door with the same line: the list is delegated whole
        /// (`ReportWords.rewriteRefusedWhy`). Asked of both doors against the source text, so a door that spells its
        /// own copy differently fails here.
        function test_the_rewrites_say_the_same_line_at_both_doors() {
            const owed = {
                "across-merge": "A merge sits in the history this would replay, and a replay drops merges."
                                + " What came back would be flattened.",
                "off-branch": "This commit is not in the current branch's history."
                              + " Switch to a branch that has it first.",
                "unfetched-base": "The commit below this one is not in this clone. Replaying from here would cut"
                                  + " the branch off from the rest of its history."
            }
            for (const kind in owed) {
                compare(ReportWords.writeReportedWhy(kind), owed[kind], kind + ": the row menu's door")
                compare(ReportWords.rewriteRefusedWhy(kind), owed[kind], kind + ": the plan's door")
            }
        }

        /// Which line belongs to which refusal: the cases above pass under any mapping, e.g. off-branch and
        /// unfetched-base swapped. The expectation is the source text — `qsTr` returns it with no translator
        /// installed, and `qmltestrunner` installs none.
        function test_each_refused_rewrite_says_its_own_reason() {
            const owed = {
                "across-merge": "A merge sits in the history this would replay, and a replay drops merges."
                                + " What came back would be flattened.",
                "off-branch": "This commit is not in the current branch's history."
                              + " Switch to a branch that has it first.",
                "fold-first": "This is the first commit, so there is nothing before it to fold into.",
                "unfetched-base": "The commit below this one is not in this clone. Replaying from here would cut"
                                  + " the branch off from the rest of its history.",
                "drop-all": "This is the last commit, and a branch cannot be left with no history at all.",
                "tip-moved": "The branch moved after this was worked out."
            }
            for (const kind in owed) {
                compare(ReportWords.rewriteRefusedWhy(kind), owed[kind], kind)
                compare(ReportWords.writeReportedWhy(kind), owed[kind], kind)
            }
            compare(ReportWords.rewriteRefusedWhy("no-such-kind"), "", "a kind nobody spelled is owed no line")
            // The operation found standing is core's fact, said as the badge says it, as the greyed rows do.
            compare(ReportWords.rewriteRefusedWhy("op-standing", "merge"),
                    "You are still merging. Finish it or put it down first.")
            compare(ReportWords.writeReportedWhy("op-standing", "", "", "cherry-pick"),
                    "You are still cherry-picking. Finish it or put it down first.")
        }

        /// The plan's own door names the history in its heading (`RepoPage.onRefusedPlan`, `ReportWords.planRefused`):
        /// unlike the row menu, it has no pressed row on screen to say which. Source text, as above.
        function test_each_refused_plan_says_which_history_stopped_it() {
            compare(ReportWords.planRefused("across-merge"), "Cannot rewrite past a merge commit")
            compare(ReportWords.planRefused("off-branch"), "Not on this branch")
            compare(ReportWords.planRefused("unfetched-base"), "Cannot rewrite the oldest fetched commit")
        }

        /// A row menu greys a rewrite of the plan's shapes in the plan door's heading (`Words.menuWhy`): a range past
        /// a merge, one under a shallow clone's edge. A squash on a merge says it folds into one: no merge stands
        /// above the row. Source text, as above.
        function test_a_greyed_rewrite_says_the_plan_doors_heading() {
            compare(Words.menuWhy("past-merge"), ReportWords.planRefused("across-merge"))
            compare(Words.menuWhy("unfetched-base"), ReportWords.planRefused("unfetched-base"))
            compare(Words.menuWhy("into-merge"), "Cannot squash into a merge commit")
        }

        /// The two doors part on the heading and meet on the line — one case, because either half alone passes a
        /// wrong implementation.
        function test_the_plan_door_parts_from_the_row_menu_on_the_heading_only() {
            for (const kind of ["across-merge", "off-branch", "unfetched-base"]) {
                verify(ReportWords.planRefused(kind) !== ReportWords.writeReported(kind, "origin", "main"),
                       kind + ": the range's own heading, not the pressed row's")
                compare(ReportWords.rewriteRefusedWhy(kind), ReportWords.writeReportedWhy(kind),
                        kind + ": and one line under both")
            }
            // Unreachable (`PlanRefusal` is exhaustive on both sides of the bridge), but a general heading beats an
            // empty one over a lowered bar.
            compare(ReportWords.planRefused("no-such-kind"), "The history was not rewritten")
        }

        /// The hairline carries the whole of the colour; the words stay in their own.
        function test_the_hairline_takes_the_tone_and_the_words_do_not() {
            dress("half-rename", "origin", "main", "")
            // All the way down, which is where the hairline is the width of the bar.
            tryVerify(() => bar.settled)
            compare(bar.label, "The rename did not finish")
            compare(bar.detail, "The new name was made, but the old one is still there — see GIT COMMANDS")
            compare(bar.tone, "warning")
            const rule = findRule()
            compare(rule.color, Theme.warning)

            dress("update-rule", "origin", "main", "")
            compare(bar.tone, "danger")
            compare(rule.color, Theme.danger)
            compare(bar.detail, "A rule on origin turned it down — see GIT COMMANDS", "our own line, never theirs")

            bar.tone = ""
            compare(rule.color, Theme.borderSubtle, "a report in no state at all still closes with an edge")
        }

        /// A line with no place to go and no name in it is drawn as plain text, the screen's sentence whole.
        function test_a_line_without_a_place_is_drawn_as_plain_text() {
            dress("worktree-locked", "", "topic", "")
            tryVerify(() => bar.settled)
            compare(bar.detail, "It is locked.")
            const field = findDetail()
            compare(field.textFormat, Text.PlainText)
            compare(field.text, bar.detail)
        }

        /// Quoted whole (デザイン規約 §答えの要らない報せ). Both halves are the claim: `wordsCut` for the words, and
        /// the height, since a bar wrapping inside a height it never grew shows as much as one that elided.
        function test_a_long_line_wraps_and_the_bar_grows_by_it() {
            failOnWarning(/TypeError|ReferenceError/)
            dress("worktree-locked", "", "topic", "")
            tryVerify(() => bar.settled)
            const oneLine = bar.openHeight
            verify(!bar.wordsCut, "a line that fits is not cut either")

            dress("stale-stage", "", "", "")
            // Both: the words ask for their room a frame before the bar gets it, and the bar animates there.
            tryVerify(() => bar.openHeight > oneLine && bar.settled)
            verify(!bar.wordsCut, "and not one word of it was cut")
            compare(bar.detail, root.longLine, "with the whole of it still in the field")
        }

        /// `OK` keeps the middle of the bar (`NoticeBar`). Asked on a bar the words made taller
        /// than the pill: on one line, every rule about the pill's place answers the same.
        function test_the_pill_keeps_the_middle_however_many_lines_the_words_take() {
            dress("worktree-locked", "", "topic", "")
            tryVerify(() => bar.settled)
            fuzzyCompare(pillMiddle(), bar.height / 2, 1, "centred while the line is one line")
            const oneLine = bar.openHeight

            dress("stale-stage", "", "", "")
            tryVerify(() => bar.openHeight > oneLine && bar.settled)
            verify(bar.height > bar.pill.height + 2 * Theme.spaceMd,
                   "the words, not the pill, are what the bar is now as tall as: " + bar.height)
            fuzzyCompare(pillMiddle(), bar.height / 2, 1, "and it is still the middle it keeps")
        }

        function pillMiddle() {
            return bar.pill.mapToItem(bar, Qt.point(0, bar.pill.height / 2)).y
        }
        /// The first item under `item` that `is` answers true for, null for none.
        function under(item, is) {
            for (const child of item.children) {
                if (is(child))
                    return child
                const found = under(child, is)
                if (found !== null)
                    return found
            }
            return null
        }

        /// Other words in a standing bar start at their first line, wherever the reader had scrolled the last ones to:
        /// the heading is what says what the report is about.
        function test_new_words_open_at_their_first_line() {
            dress("stale-stage", "", "", "")
            tryVerify(() => bar.settled && bar.openHeight > bar.leastHeight + 10)
            bar.room = bar.leastHeight
            const view = under(bar, item => item.contentY !== undefined && item.contentHeight !== undefined)
            tryVerify(() => bar.settled && bar.wordsScroll && view.contentHeight > view.height + 10)
            view.contentY = 10
            compare(view.contentY, 10)
            dress("conflicted-part", "", "", "")
            tryCompare(view, "contentY", 0, undefined, "the new report's first line")
        }

        /// A column short of room hands the bar less room (`NoticeBar.room`, デザイン規約 §窓の床): it comes down to
        /// it and the words scroll inside, never cut, down to a line of the heading beside the `OK`, which keeps the
        /// bar's middle. The least is the same whatever the bar says: the window's floor is built on it.
        function test_a_short_column_scrolls_the_words_and_keeps_the_ok() {
            dress("worktree-locked", "", "topic", "")
            tryVerify(() => bar.settled)
            const least = bar.leastHeight
            // The heading and two lines of the words at the least, taller than the room handed below.
            dress("stale-stage", "", "", "")
            tryVerify(() => bar.settled && bar.openHeight > least + 10)
            compare(bar.leastHeight, least, "the least does not move with the words")

            bar.room = least + 10
            tryVerify(() => bar.settled && bar.wordsScroll && bar.openHeight >= least && bar.openHeight <= least + 10,
                      undefined, "down to the room it has, in whole lines")
            verify(!bar.wordsCut, "the rest a scroll away, not cut")
            bar.room = 0
            tryCompare(bar, "openHeight", least, undefined, "down to its least")
            fuzzyCompare(pillMiddle(), bar.height / 2, 1, "the OK still on the middle")
            bar.room = Infinity
            tryVerify(() => bar.settled && !bar.wordsScroll && bar.openHeight > least + 10, undefined,
                      "whole again with the room back")
        }

        /// The pill and the key walk the same body (`dismiss`), which is what a headless run presses — and neither
        /// lowers the bar: that is the page's.
        function test_the_pill_and_the_key_both_answer_for_the_reader() {
            dress("update-rule", "origin", "main", "")
            // The pill is pressed where it is standing, so the bar has to be all the way down first.
            tryVerify(() => bar.settled)
            verify(bar.escapes, "the report takes Escape while it stands")

            mouseClick(bar, bar.width - 40, bar.height / 2)
            compare(acknowledged.count, 1)
            verify(bar.open, "the bar is the page's to lower")

            bar.dismiss()
            compare(acknowledged.count, 2, "the key walks the pill's own body")
        }

        /// The second line's field when it names no place, found by what it shows: the one visible text item holding
        /// the line.
        function findDetail() {
            const stack = [bar]
            while (stack.length > 0) {
                const item = stack.pop()
                if (item !== bar && item.visible && item.text === bar.detail && item.textFormat !== undefined)
                    return item
                for (let i = 0; i < item.children.length; i++)
                    stack.push(item.children[i])
            }
            fail("no field shows the second line")
            return null
        }

        /// The bar's closing hairline, found by shape rather than name: the one at the border's own thickness across
        /// the whole bar, on the sheet that says the report (`NoticeFace`) and at the bar's foot.
        function findRule() {
            const stack = [bar]
            while (stack.length > 0) {
                const item = stack.pop()
                if (item.height === Theme.borderWidth && item.color !== undefined && item.width === bar.width
                        && item.mapToItem(bar, Qt.point(0, item.height)).y === bar.height)
                    return item
                for (const child of item.children)
                    stack.push(child)
            }
            fail("the bar closes with no hairline")
            return null
        }
    }
}
