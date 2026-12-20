pragma Singleton

import QtQuick

// What is said of a folder that would not open (デザイン規約 §リポジトリを開く): where it is said is the road's, the words
// the kind's, so every seat reads them here.
QtObject {
    /// Why a folder would not open, from the kind core answered with (`plain` / `bare` / `untrusted` / `config` /
    /// `other`), for both the picker's dialog and a tab's failed screen (デザイン規約 §リポジトリを開く). `untrusted`
    /// is a folder another account owns (`safe.directory`), whose heading is this application's and whose way out —
    /// the `git config --global --add safe.directory` line — is in git's own words underneath (user decision — ask
    /// before changing). `config` is a configuration file git could not open, named in git's words underneath (user
    /// decision), with the reader's step between (`openFailureNext`). `other` says only that much: what
    /// happened is git's to say, quoted underneath; it is as unopenable as the rest, so seat and ways out are theirs.
    /// `plain`'s heading is git's own words for it (setup.c `not a git repository`, as 2.43.0 to 2.56.0 write them),
    /// and only for a folder holding no `.git` of its own (`platitude_core::repo::open`): a broken repository is never
    /// called absent. One line each (規約 §長さ): "not a repository" already covers what git says of parent folders.
    function openFailure(kind) {
        switch (kind) {
        case "bare": return qsTr("A bare repository has nothing to show")
        case "untrusted": return qsTr("git does not trust this folder's owner")
        case "config": return qsTr("git could not read its configuration")
        case "other": return qsTr("Could not open this folder")
        default: return qsTr("Not a git repository")
        }
    }

    /// What to do before the folder can open, where the kind has a step of the reader's own; empty for the rest. It
    /// stands between the path and git's words, which name the file.
    function openFailureNext(kind) {
        if (kind !== "config")
            return ""
        return qsTr("Fix what keeps git from reading the file named below, then open the folder again")
    }

    /// Whether the folder's failure comes with git's own words to show under the heading (`openFailure`).
    function openFailureQuotesGit(kind) {
        return kind === "other" || kind === "untrusted" || kind === "config"
    }

    /// The heading of the notice on a tab sent to a worktree that would not open (`RepoPage.refuseWorktree`), the same
    /// for every reason; which is said under it (`worktreeNotOpenedWhy`; both user decisions — ask before changing).
    function worktreeNotOpened(name) {
        //: A press that goes to another worktree; %1 is that worktree's name.
        return qsTr("%1 was not opened").arg(name)
    }
    /// …and the line under it: what became of the worktree, then its folder — one form for every reason, git's words
    /// never in it (user decision — ask before changing). `why` is `OpenMsg::Refused`'s `worktree_why`; one with no
    /// sentence of its own here borrows the heading its kind has on the other seats (`openFailure`).
    function worktreeNotOpenedWhy(why, path) {
        switch (why) {
        //: A worktree whose folder was deleted or moved; %1 is the folder's full path.
        case "gone": return qsTr("The folder is gone — %1").arg(path)
        //: The folder is there, and git no longer takes it for a worktree; %1 is the folder's full path.
        case "not-a-worktree": return qsTr("It is not a worktree now — %1").arg(path)
        //: %1 is the worktree's folder, as a full path.
        case "timed-out": return qsTr("git did not answer in time — %1").arg(path)
        //: %1 is why the folder would not open, %2 the folder's full path.
        default: return qsTr("%1 — %2").arg(OpenWords.openFailure(why)).arg(path)
        }
    }
}
