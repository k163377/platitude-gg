import QtQuick
import QtTest
import platitude.ui.words

// What a worktree's rename box says of the folder name typed into it (`Words.worktreeRenameRefused`), and a new
// worktree's row and box of the folder it would go in (`Words.worktreePlaceTaken`), from the place
// `NavSectionModel.renamedWorktreeFor` / `newWorktreeFor` answered: what Windows keeps out of a name names the part it
// keeps, and a name with nothing in its way says nothing (デザイン規約 §worktree を作る / §worktree の名前を変える).
Item {
    TestCase {
        name: "FolderWords"

        function place(taken, kept) {
            return { path: "C:/work/x", name: "x", taken: taken, kept: kept === undefined ? "" : kept }
        }

        function test_what_windows_keeps_out_names_the_part_it_keeps() {
            const said = [["why?", "character", "?", "Not a folder name on Windows — ? is not allowed"],
                          ["con.txt", "device", "con", "Not a folder name on Windows — con is kept for a device"],
                          ["dot.", "trailing", ".", "Not a folder name on Windows — it cannot end in a dot"]]
            for (const [typed, taken, kept, words] of said) {
                compare(Words.worktreeRenameRefused(typed, place(taken, kept)), words)
                compare(Words.worktreePlaceTaken(place(taken, kept)), words)
            }
        }

        /// Where the second click opens no box, the notice bar says the folder cannot be renamed, then what the
        /// worktree is (`ReportWords.cannotRename`, `Words.worktreeRenameWhy`).
        function test_a_worktree_the_click_cannot_rename_says_why() {
            compare(ReportWords.cannotRename("vaulted"), "vaulted cannot be renamed")
            compare(Words.worktreeRenameWhy("locked"), "This worktree is locked")
            compare(Words.worktreeRenameWhy("gone"), "This worktree's folder is missing")
            compare(Words.worktreeRenameWhy("not-a-worktree"), "It is not a worktree now")
            compare(Words.worktreeRenameWhy("box"), "", "a box opens: nothing to say")
        }

        function test_the_tree_mark_stands_only_on_a_folder_in_the_way() {
            for (const taken of ["character", "device", "trailing"]) {
                const p = place(taken, "?")
                compare(Words.worktreeRenameMark(Words.worktreeRenameRefused("x", p), p), "", taken)
                compare(Words.worktreeNameMark(Words.worktreePlaceTaken(p), p), "", taken)
            }
            for (const taken of ["listed", "folder"]) {
                const there = place(taken)
                compare(Words.worktreeRenameMark(Words.worktreeRenameRefused("x", there), there), "x", taken)
                compare(Words.worktreeNameMark(Words.worktreePlaceTaken(there), there), "x", taken)
            }
        }

        function test_a_free_name_says_nothing() {
            compare(Words.worktreeRenameRefused("loose", place("")), "")
            compare(Words.worktreeRenameRefused("a/b", undefined), "Not a folder name")
            compare(Words.worktreeRenameRefused(" ", place("")), "A name is needed")
            compare(Words.worktreePlaceTaken(place("")), "")
            compare(Words.worktreePlaceTaken(undefined), "", "no place is known yet")
        }
    }
}
