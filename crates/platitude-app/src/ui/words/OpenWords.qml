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
}
