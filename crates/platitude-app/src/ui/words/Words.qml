pragma Singleton

import QtQuick
import platitude
import platitude.ui

// Wording that more than one place has to say the same way — a second copy of a sentence drifts from the first.
QtObject {
    /// The application's name, as the window title and both empty states write it.
    readonly property string appName: qsTr("Platitude GG")

    /// How many presses run a confirmed control, as the sentence saying so opens ("Press three times to …"). Every such
    /// sentence takes the count from here, handed `Metrics`' own number. The words are for the two counts `Metrics`
    /// holds (`holdPressesPlain` / `holdPressesWarned`); a count other than those needs its words here first.
    function pressCount(presses) {
        return presses === 2 ? qsTr("Press twice") : qsTr("Press three times")
    }

    /// A confirmed control's answer to a screen reader, wherever a HoldDriver drives one: how many presses run it.
    function pressToActivate(presses) {
        return qsTr("%1 to activate").arg(Words.pressCount(presses))
    }
    /// A mark's tip that names the key pressing it too, the key in brackets after the name. A screen reader takes the
    /// two apart — the name as the control's `Accessible.name`, the key as its `Accessible.description` —: Qt gives a
    /// QML item no slot of its own for a key (`QAccessibleQuickItem::text` answers nothing for `Accelerator`).
    function withKey(words, key) {
        //: %1 is what the control is called, %2 the key that presses it too, e.g. "Match case (Alt+C)".
        return qsTr("%1 (%2)").arg(words).arg(key)
    }
    /// A key as this platform writes it, from its Windows and Linux spelling (`Ctrl+Enter`, `Alt+C`; `Enter` is the
    /// main key, Qt's `Return`), which those two keep. macOS writes the modifiers as marks run together in Qt's order —
    /// ⌃ ⌥ ⇧ ⌘, where ⌘ is the key Qt calls Ctrl there and ⌥ is Alt — and Enter as ↩, the mark its menus draw (Qt's
    /// own native text draws ↵); any other key keeps its name.
    function keyName(portable) {
        if (Qt.platform.os !== "osx" && Qt.platform.os !== "macos")
            return portable
        const names = portable.split("+")
        const key = names.pop()
        const marks = [["Meta", "⌃"], ["Alt", "⌥"], ["Shift", "⇧"], ["Ctrl", "⌘"]]
        return marks.filter(mark => names.indexOf(mark[0]) >= 0).map(mark => mark[1]).join("")
               + (key === "Enter" ? "↩" : key)
    }
    /// A confirmed control's tip, its first line, while the presses it had counted stand dropped because what they
    /// would do changed under them (`HoldDriver.spoiled`); the control's own sentence follows on the next line.
    readonly property string pressesCancelled: qsTr("Cancelled — the target changed; try again")

    /// The menu-row tag on anything that replays commits a remote already has — the rebase entries; the amend-family
    /// rows say `already pushed` (デザイン規約 §回数押し).
    readonly property string rewritesPushed: qsTr("rewrites pushed commits")

    /// Why a push is out where it would stay in this repository (`remote::PushStanding::StaysHere`): the toolbar's tip
    /// and a branch's `push` row alike.
    readonly property string pushStaysHere: qsTr("Cannot push — its upstream is not supported")
    /// …and where the far side already has every commit (`Clean`; user decision — ask before changing), `to` naming
    /// where it goes.
    function pushClean(to) {
        //: %1 is where the push goes, e.g. origin/feature/login.
        return qsTr("Nothing to push — %1 is up to date").arg(to)
    }

    /// Starting a branch where the row stands, from the graph row's menu and the sidebar's ref menu
    /// (デザイン規約 §メニュー「入口が違っても同じ操作は同じ文」); the TAG card's `Create tag here…` (`RefTagMenu`) is
    /// worded to match.
    readonly property string createBranchHere: qsTr("Create branch here…")
    /// Its sibling: a new branch on this commit, out in a worktree of its own — from both menus
    /// (デザイン規約 §worktree を作る).
    readonly property string createWorktreeHere: qsTr("Create worktree here…")

    /// A thing taken off the graph, or put back on it (`platitude_core::hiding`), as a menu's row (`HideMenuItem`) and
    /// the left menu's eye (`NavEye`) both say it: the name of a branch, a tag, a worktree, a remote or a stash goes at
    /// `%1`.
    readonly property string hideNamed: qsTr("Hide %1")
    readonly property string showNamed: qsTr("Show %1")
    /// What a press of that eye does, `hidden` the way what it stands ahead of is now: a section by its `kind` where
    /// `name` is empty, a `folder` with everything in it, else the one thing.
    function eyePress(hidden, kind, name, folder) {
        if (name !== "")
            return folder ? (hidden ? qsTr("Show all in %1") : qsTr("Hide all in %1")).arg(name)
                          : (hidden ? Words.showNamed : Words.hideNamed).arg(name)
        switch (kind) {
        case "remote": return hidden ? qsTr("Show all remote branches") : qsTr("Hide all remote branches")
        case "worktree": return hidden ? qsTr("Show all worktrees") : qsTr("Hide all worktrees")
        case "stash": return hidden ? qsTr("Show all stashes") : qsTr("Hide all stashes")
        case "tag": return hidden ? qsTr("Show all tags") : qsTr("Hide all tags")
        default: return hidden ? qsTr("Show all branches") : qsTr("Hide all branches")
        }
    }

    /// A name box's refusal of a name the rules turn down — a branch's, a tag's or a remote's —, in the graph's box,
    /// the left menu's, the new worktree's and the remote dialog's alike: the rule it breaks, "" for none, so the
    /// reader sees what to change. A quoted
    /// piece is what to take out (Windows' own pieces and ends too); a name the disk keeps for itself is named back; a
    /// name too long says how long it, or each part between slashes, may be, in the unit the disk counts — bytes on
    /// Linux, where a Japanese character takes three; one past Git for Windows' whole path says how to have it.
    /// `tab` is the repository's (`RepoTab.nameFault` — its store and its path limit), `kind` the box's ref, `remote`
    /// the remote a `tracking` rename's branch is kept under.
    function nameFault(tab, kind, name, remote) {
        const [, rule, what] = /^([^:]*):?(.*)$/.exec(tab.nameFault(kind, name, remote || ""))
        switch (rule) {
        case "": return ""
        case "empty": return Words.nameNeeded
        case "control": return qsTr("Invisible characters are not allowed")
        case "space": return qsTr("Spaces are not allowed")
        //: %1 is what to take out of the name: one of ~ ^ : ? * [ \ or .. @{ // /. .lock/
        case "piece": return qsTr("\"%1\" is not allowed").arg(what)
        //: %1 is a start the name may not have: / . -
        case "starts": return qsTr("Cannot start with \"%1\"").arg(what)
        //: %1 is an end the name may not have: / . .lock
        case "ends": return qsTr("Cannot end with \"%1\"").arg(what)
        case "head": return qsTr("\"HEAD\" is reserved by git")
        //: %1 is the part of the name Windows keeps for a device: con, nul, com1…
        case "reserved": return qsTr("\"%1\" is reserved by Windows").arg(what)
        //: %1 is how long the name may be; the next three say it of each part between slashes, and in bytes
        case "long": return qsTr("Too long — at most %1 characters").arg(what)
        case "long-part": return qsTr("Too long — at most %1 characters between slashes").arg(what)
        case "long-bytes": return qsTr("Too long — at most %1 bytes").arg(what)
        case "long-part-bytes": return qsTr("Too long — at most %1 bytes between slashes").arg(what)
        case "path": return qsTr("Too long for a Windows path — shorten it or turn on core.longpaths")
        default: return qsTr("git will not take this as a name")
        }
    }
    /// What goes in a box that names a branch, as its placeholder — the graph's box, the left menu's, and the questions
    /// over the graph that ask a worktree's branch and a new branch at a commit (デザイン規約 §グラフ行のダブルクリック「箱のプレースホルダ」).
    readonly property string branchName: qsTr("Branch name")
    /// A rename box rubbed out — every rename box's refusal of nothing, the left menu's and the graph's alike.
    readonly property string nameNeeded: qsTr("A name is needed")
    /// A tag rename that changes only the letters' case (`GitFacts.tagRenameCaseOnly`), in the graph's box and the left
    /// menu's alike: on a case-insensitive disk the new name lands on the old one's and both are gone.
    readonly property string caseOnlyRename: qsTr("Only the letter case differs — on this disk that deletes both names")

    /// Why a name cannot stand beside the branches or tags already there (`NavSectionModel.nameClash`, undefined where
    /// nothing is in the way): one of that name, one under it or above it — one sentence each way, naming which of the
    /// two would have to be the folder (user decision — ask before changing: "in the way" alone does not say how) — or
    /// one that differs only in letter case. `tag` picks the noun of a name taken; the folder sentences say the kind by
    /// the name's mark. A folder is said in the word git's own push gives it (`refname conflict`) and the GUIs that
    /// check it before git give it ("conflicts with", Gitea, GitLab, IntelliJ), with the folder's side after it. Said
    /// before the press by every box that makes or renames a branch or a tag (デザイン規約 §左メニューの所作「名前の衝突」), and of a folder
    /// by a remote branch's rename box (`NameVerdict.remoteClash`; its taken name is `remoteHasBranch`).
    function nameClashed(clash, tag) {
        if (clash === undefined)
            return ""
        switch (clash.kind) {
        case "taken": return tag ? qsTr("Tag already exists")
                                 : qsTr("Branch already exists")
        //: %1 is the branch or tag under the typed name: `a` typed beside `a/b`.
        case "holds": return qsTr("Conflicts with %1, which uses this name as a folder").arg(clash.with)
        //: %1 is the branch or tag the typed name would go inside: `a/b` typed beside `a`.
        case "under": return qsTr("Conflicts with %1, which would have to be a folder").arg(clash.with)
        //: %1 is the branch or tag whose name differs from the typed one only in letter case.
        case "case": return qsTr("%1 differs only in letter case — some disks take it for the same name")
                                .arg(clash.with)
        default: return ""
        }
    }

    /// The branch or tag that sentence names, behind its mark (デザイン規約 §ref の種別「名前の印」, `marksOf`) — a remote's
    /// branch (`far`) behind the remote's.
    function clashMarks(clash, tag, far) {
        if (clash === undefined || clash.with === undefined || clash.with === "")
            return []
        return Words.marksOf(name => Words.nameClashed({ kind: clash.kind, with: name }, tag),
                             [[clash.with, far ? "remote" : tag ? "tag" : "branch"]])
    }
    /// A remote branch renamed to a name its remote already carries — both rename boxes' refusal.
    function remoteHasBranch(remote) {
        return qsTr("Branch already exists on %1").arg(remote)
    }
    /// The names a rename or new-name box's refusal `why` says, behind their marks: the clash it was written from
    /// (`nameClashed`, `tag` its noun), or the remote a remote branch's rename asks (`remoteHasBranch`) — whose
    /// branches its clash names. None for a refusal that is neither.
    function refusalMarks(why, clash, tag, remote) {
        if (why === "")
            return []
        if (remote !== "" && why === Words.remoteHasBranch(remote))
            return Words.marksOf(Words.remoteHasBranch, [[remote, "remote"]])
        return why === Words.nameClashed(clash, tag) ? Words.clashMarks(clash, tag, remote !== "") : []
    }

    /// Why a new worktree cannot go to `place` (`NavSectionModel.newWorktreeFor`'s answer, undefined for none), said by
    /// the `worktree add` row's hover and the name box's tip alike: what is in the way, then the worktree's folder
    /// behind a dash, where the tip stands the tree mark (`worktreeNameMark`, デザイン規約 §ref の種別「名前の印」) — or
    /// what Windows keeps out of the folder's name (`worktrees::Disk`), where git makes no worktree.
    function worktreePlaceTaken(place) {
        if (place === undefined)
            return ""
        switch (place.taken) {
        //: %1 is the character Windows does not allow, such as ?.
        case "character": return qsTr("Not a folder name on Windows — %1 is not allowed").arg(place.kept)
        //: %1 is the device name Windows keeps, such as CON.
        case "device": return qsTr("Not a folder name on Windows — %1 is kept for a device").arg(place.kept)
        // A dot only: the boxes ask with the spaces at the ends cut off, so a trailing space never reaches here.
        case "trailing": return qsTr("Not a folder name on Windows — it cannot end in a dot")
        //: %1 is the folder the new worktree would be made in, named as the worktree git still lists there.
        case "listed": return qsTr("Taken by another worktree — %1").arg(place.name)
        //: %1 is the folder the new worktree would be made in.
        case "folder": return qsTr("The folder is not empty — %1").arg(place.name)
        default: return ""
        }
    }
    /// The folder a sentence about `place` names behind the tree mark (`worktreePlaceTaken` / `worktreeRenameRefused`):
    /// one with something in the way there. A name Windows keeps is no worktree's, and the sentence names the part.
    function worktreePlaceMark(place) {
        return place !== undefined && (place.taken === "listed" || place.taken === "folder") ? place.name : ""
    }
    /// The word a worktree-making tip stands the tree mark in front of: the folder, where `why` is the sentence
    /// `worktreePlaceTaken` wrote about `place` — asked of the sentence shown, as the delete table's rows ask.
    function worktreeNameMark(why, place) {
        return why === Words.worktreePlaceTaken(place) ? Words.worktreePlaceMark(place) : ""
    }

    /// Why a worktree's folder cannot take the name typed into its rename box — the graph's box and the left menu's
    /// alike, said before the press. `place` is what `NavSectionModel.renamedWorktreeFor` answered for it (undefined
    /// for a name that is not one folder's). A rename rubbed out is refused, as every rename box's is.
    function worktreeRenameRefused(typed, place) {
        if (typed.trim() === "")
            return Words.nameNeeded
        if (place === undefined)
            return qsTr("Not a folder name")
        switch (place.taken) {
        case "case": return qsTr("Only the letter case differs — on this disk that is the same folder")
        //: %1 is the folder the worktree would be renamed to. Anything there is in the way, an empty folder too.
        case "folder": return qsTr("Something is already there — %1").arg(place.name)
        default: return Words.worktreePlaceTaken(place)
        }
    }
    /// The word that tip stands the tree mark in front of: the folder, where the sentence names one.
    function worktreeRenameMark(why, place) {
        return place !== undefined && why === Words.worktreeRenameRefused(place.name, place)
               ? Words.worktreePlaceMark(place) : ""
    }
    /// Why the spaced second click on a worktree on no branch opens no box (`GitFacts.worktreeRename`'s `locked` /
    /// `gone` / `not-a-worktree`), the line under `ReportWords.cannotRename` (`RepoPage.refuseWorktreeRename`): what
    /// the worktree is — locked, its folder missing (git's word for a worktree whose folder is gone), or, where the
    /// folder stands without its `.git`, no worktree now, as its row's hover says (`OpenWords.worktreeNotOpenedWhy`). A
    /// lock's own reason is not quoted — it is whatever the person who locked it typed, and says nothing of the rename.
    /// Empty where a box opens.
    function worktreeRenameWhy(answer) {
        switch (answer) {
        case "locked": return Words.menuWhy("locked")
        //: The spaced second click on a worktree whose folder is gone from the disk.
        case "gone": return qsTr("This worktree's folder is missing")
        //: …on one whose folder is there, and which git no longer takes for a worktree.
        case "not-a-worktree": return qsTr("It is not a worktree now")
        default: return ""
        }
    }
    /// Why an amend cannot be pressed when what is staged takes back all the last commit changed — git refuses that
    /// amend, so the commit button and the details pane's save say so first (`RepoTab.amendEmpties`).
    readonly property string amendEmpties: qsTr("Amending would leave the last commit empty — what is staged undoes it")

    /// Opening a repository, as the graph's empty state, the ☰ menu and the tab strip's `+`'s accessible name say it.
    readonly property string openRepository: qsTr("Open repository…")
    /// Closing a tab, as the screen of a repository that would not open offers it and every tab's `✕` (the pinned
    /// front tab's too) is named.
    readonly property string closeTab: qsTr("Close tab")

    /// Adding a remote, as the sidebar header, the collapsed rail and the publish flow offer it: every door to the same
    /// dialog says its heading's words (`RemoteDialog`). The REMOTES band's `+` and the folded rail's empty REMOTES
    /// cell are marks alone, so this is their tooltip and their only name.
    readonly property string addRemote: qsTr("Add remote…")

    /// The command log's own name — its heading (`CommandsToggle`) and the word every tip that sends a reader there
    /// points at.
    readonly property string commandsTitle: qsTr("GIT COMMANDS")
    /// The name the command log answers to inside a tooltip's markup (`CardText.linkAsked` →
    /// `RepoPage.tipLinkAsked`). Not translated: the tip's writer and the page that reads it back must spell it the
    /// same in every language. The scheme is this application's own, so nothing else takes it for an address to open.
    readonly property string commandsHref: "pgg:commands"
    /// The same at the log's row of one failure (`CommandsModel.sendTo`): `kind` is `write`, `what` the id the write
    /// was taken under, or `run`, `what` the command as the log spells it — a read's, which no write carries. `what`
    /// empty or 0 names the log alone.
    function commandsAt(kind, what) {
        return what === "" || what === 0 ? Words.commandsHref
                                         : Words.commandsHref + "/" + kind + "/" + encodeURIComponent(what)
    }
    /// The discard log's own name — its seat (`RecoverToggle`) and the word a report that sends a reader there points
    /// at. Plural, as the sections' names are: the things thrown away, one entry each.
    readonly property string discardsTitle: qsTr("DISCARDS")
    /// The name the discard log answers to as a report's link (`RepoPage.tipLinkAsked`), as `commandsHref`.
    readonly property string discardsHref: "pgg:discards"

    /// The way out that writes nothing, at the three dialogs' foot. Dialogs only: the plan has no box to dismiss, so
    /// its way out names what goes (`RebasePlanPane` — `Discard`).
    readonly property string cancel: qsTr("Cancel")

    /// Why a press is out while a git command runs — a menu row (`AppMenuItem.blockedWhy`), the commit button
    /// (`WipCommitBlock`'s tip), the plan's run (`RebasePlanRunBar.refusedWhy`), the toolbar's push and stash, the
    /// diff's `Stage file`, a name box (`NameVerdict`), a switch held back (`RepoPage.pressHeld`'s notice);
    /// デザイン規約 §無効 — said, not left to the ring: the wait lasts as long as git does, a hook's or the network's
    /// time included. Not "git": the row under the pointer wears a git command of its own on its chip, and `running`
    /// is what tells the two apart.
    readonly property string otherCommandRunning: qsTr("Wait for the running command")
    /// Why a write that takes the index whole — the commit button, the details pane's amend of HEAD, the stopped
    /// operation's `--continue`, the toolbar's `stash` — waits while a press that writes the index holds it back (a
    /// stage or an unstage of files or of a part, a discard of a staged row — `RepoTab.stagingUnseen`; user decision
    /// — ask before changing): the file list shows the press's word, not git's, until the status after it is drawn
    /// (デザイン規約 §バケツごとの一覧と、ペインの分け方). Said for that whole stretch, git running included: the press
    /// and the list catching up with it are the reason even where a running command would otherwise be
    /// (`otherCommandRunning`). Not "staging": a discard waits the same way. Not said over a press a failed status
    /// read has let off the wait (`ops::StageAhead::index_unseen`): the write goes, the list its word still.
    readonly property string stagingWait: qsTr("Wait for the file list to update")
    /// Why a press that git refuses over unmerged paths here stands greyed — the commit button's, the details pane's
    /// amend of HEAD (`Committing is not possible because you have unmerged files`), a menu row's
    /// (`menu::Why::ConflictsHere`). Worded as the notice of another worktree's changes brought over conflicts
    /// (`carried-over-conflicts`, user decision), without its full stop: a tip.
    readonly property string conflictsHere: qsTr("This worktree has conflicts — resolve them first")
    /// Why a press that makes a commit stands greyed while git has no name or email to record it with — the commit
    /// button's, the details pane's Save (`DetailsMessageBlock`), the plan's run (`RebasePlanRunBar.refusedWhy`), the
    /// exit card's `--continue` (`OpExitCard.identityLacking`), a menu row's (`menu::Why::NoIdentity`) —, and what the
    /// SET IDENTITY badge's card says. What git needs, so one of the two unset reads as true as both (user decision),
    /// and where they are set: git's `user.name` / `user.email`, not anything of the commit's.
    readonly property string noIdentity: qsTr("Name and email required — set them in git")
    /// Why a press git turns down on a file needing Git LFS where git cannot run it stands greyed — every press that
    /// puts such a file through the filter (`lfs::runs_on`): a row's mark (`WipPane.stageWhy`), a bucket's whole press
    /// (`WipBucketHeader`), the diff's `Stage file` (`DiffPaneHeader`), the menus' rows (`menu::Why::LfsStuck`, the
    /// stash button through `stashWhy`) — and the line under a hard reset such a file turned down as it ran
    /// (`needs-lfs`). Worded as the band's count (`%n uncommitted files need Git LFS`), the reason
    /// git cannot run it being the badge's card's.
    readonly property string lfsStuck: qsTr("Needs Git LFS — git cannot run this here")

    /// Why every holder of a tag wears the warning when the remotes carry it on different commits and the remote this
    /// window acts on is not among them: no reading is the right one (`differsFrom` has nobody to name). Said where
    /// that one is — a tag's holders on the left panel and in a chip's card (`NavFacts.apartNote`).
    readonly property string remotesDisagree: qsTr("Remotes disagree")

    /// The sentence after the `merge` and `pull` chips, naming the branch that takes the commits in — the current one
    /// for a merge, the one that moves for a pull (`AppMenuItem.refSentence`; デザイン規約 §履歴を合流させる).
    //: Follows the `merge` or `pull` chip: "merge into main", "pull into release". %1 is a branch name.
    readonly property string intoBranch: qsTr("into %1")

    /// The operation standing, in the word the badge says it by (`WorktreeModel.opText`: `MERGING`, `REBASING 1/2`) —
    /// what git's own status says too (`You are currently rebasing …`) — for a sentence to carry, from git's spelling
    /// of it (`WorktreeModel.opName`, a refusal's fact). A row's chip names a command (`merge into main`); this names
    /// what is going on, so the two do not read as the same thing. Empty for no word core spells.
    function opDoing(op) {
        switch (op) {
        case "merge": return qsTr("merging")
        case "rebase": return qsTr("rebasing")
        case "cherry-pick": return qsTr("cherry-picking")
        case "revert": return qsTr("reverting")
        case "bisect": return qsTr("bisecting")
        default: return ""
        }
    }

    /// Why a row that would start or rewrite history is greyed while an operation stands here: the message edit
    /// (`RepoPage`), `pull`, merge / rebase, the rows that make a name and the graph row's rewrites
    /// (デザイン規約 §進行中の操作から出る). Says the operation as the badge does (`opDoing`); none named, nothing is said,
    /// as for any reason short of its name (`menuWhy`).
    function finishStoppedFirst(op) {
        const doing = Words.opDoing(op)
        if (doing === "")
            return ""
        //: %1 is what the badge says is going on: merging, rebasing, cherry-picking, reverting or bisecting.
        return qsTr("Finish %1 first").arg(doing)
    }

    /// The heading of the notice that puts a plan away for an operation started outside (`RepoPage`'s `onStandingOp`),
    /// in the badge's word as `opDoing`; one sentence each, its word at its head.
    function opStarted(op) {
        switch (op) {
        case "merge": return qsTr("Merging started")
        case "rebase": return qsTr("Rebasing started")
        case "cherry-pick": return qsTr("Cherry-picking started")
        case "revert": return qsTr("Reverting started")
        case "bisect": return qsTr("Bisecting started")
        default: return ""
        }
    }

    /// Why the `pull` row is greyed while both sides have moved, from both entrances (`RefRowMenu` / `CommitRowMenu`;
    /// `menu::Why::Diverged`). The second half names where to go: a greyed row alone is a dead end.
    readonly property string pullDiverged: qsTr(
        "The branches have diverged, so pick the remote branch and rebase onto it")
    /// …and while a branch the worktree is not on has commits its upstream lacks: a fast-forward is all a pull does
    /// from here. What cannot happen, then why, naming the upstream (user decision — ask before changing), with no
    /// next step — the way other clients put it (lazygit `Cannot fast-forward '<branch>' because it has commits which
    /// were never on its remote branch`, GitLens `Unable to fetch branch '<branch>' from <remote> as it cannot be
    /// fast-forwarded`); `upstream` is what it tracks.
    function pullOwnCommits(upstream) {
        //: %1 is the remote branch this branch tracks, e.g. origin/feature/login.
        return qsTr("Cannot fast-forward — it has commits not on %1").arg(upstream)
    }
    /// Why a row of a menu or its cards is greyed, by core's word for it (`MenuLines.why` — `menu::Why::word`): one
    /// sentence per reason, whichever row it greys — a word left without one would grey its row saying nothing, so
    /// the cases and core's words are held equal (`cargo xtask structure`); what greys the row is the word, not the
    /// sentence (`AppMenuItem.ownBlocked`). Empty for `""`, a live row. `names` holds what the sentence names, where
    /// the row has it: `holder` the worktree that has the branch out, `local` the branch a remote row lands on, `place`
    /// where a new worktree would go (`NavSectionModel.newWorktreeFor`'s answer), `upstream` the remote branch the
    /// branch tracks, `head` the branch the worktree is on, `counterpart` the reading a delete reaches, `reach` /
    /// `carriers` where a tag's deletes reach and who carries it, `target` where a push goes, `lockReason` what the lock
    /// was given, `worktree` the other worktree whose changes the row brings, `op` the operation stopped here (the
    /// row's menu hands it — `AppMenu.opName`), `reading` the remote branch a reason about its remotes names,
    /// `fetchers` the remotes that fetch into it (`sharedFetch`) and `source` the ref over there its one remote fetches
    /// it from.
    function menuWhy(why, names) {
        const named = names === undefined ? {} : names
        switch (why) {
        case "opening": return qsTr("Wait for the repository to open")
        case "no-commits": return qsTr("No commits yet")
        case "standing": return Words.finishStoppedFirst(named.op)
        // The branch's name opens the reason (user decision — ask before changing); the tip seats its mark there
        // (`tipNameSeat`).
        //: Revert, rebase or rewrite while the branch the worktree is on has no commits. %1 is that branch, as the
        //: empty graph names it ("The first commit will start main").
        case "head-unborn": return qsTr("%1 has no commits yet").arg(named.head)
        //: Squash, drop or rebase --interactive on a commit the branch the worktree is on does not have.
        case "off-branch": return qsTr("Not in the history of the branch you are on")
        //: Merge, rebase onto or cherry-pick the commit the worktree already stands on.
        case "same-commit": return qsTr("Nothing to bring in — this is the commit you are on")
        //: Merge a commit behind it that the branch the worktree is on already has, or rebase onto one the branch runs
        //: down to with no merge on the way.
        case "in-history": return qsTr("Nothing to bring in — already in the branch you are on")
        //: Reset the branch to the commit it already stands on.
        case "already-there": return qsTr("Nothing to move — this is the commit you are on")
        case "current": return qsTr("Switch away first — this is the branch you are on")
        case "held": return Words.checkedOutElsewhere(named.holder)
        // The rename box's words for the same hold, the operation said by core's word.
        case "rebasing": return Words.heldByOperation("rebase", true, "")
        case "bisecting": return Words.heldByOperation("bisect", true, "")
        //: %1 is the local branch of the remote branch's name, whose own row makes the worktree.
        case "local": return qsTr("Already a branch here — %1").arg(named.local)
        // What is wrong first, then how to set it right after the dash where the reader can (user decision — ask
        // before changing): each names the remote branch first and says whose it is — what a delete or a rename over
        // there needs —, so the line reads the same under a heading that names the local branch made off it
        // (`remoteWhyMarks`). Only two remotes writing one remote branch is a setting to set right; a remote branch
        // no remote fetches into has none to fix here, and one fetched from no branch is no fault.
        //: push --delete or a rename on a remote branch no remote of the repository fetches into — its remote taken
        //: out of the configuration, or fetched once from a URL —, and the notice after a branch made off it, which
        //: git sets to track nothing. %1 is the remote branch.
        case "unowned": return qsTr("%1 belongs to no remote in this repository").arg(named.reading)
        case "shared": return Words.sharedFetch(named.fetchers, named.reading)
        //: push --delete or a rename on a remote branch its remote fetches from a ref that is not a branch (a pull
        //: request's head): there is no branch over there to delete or rename. %1 is the remote, %2 the remote
        //: branch, %3 the ref over there, e.g. refs/pull/12/head.
        case "branchless": return qsTr("%2 comes from %3 on %1, not from a branch")
                                  .arg(named.fetchers[0]).arg(named.reading).arg(named.source)
        case "worktrees-unread": return qsTr("Wait for the worktrees to be read")
        // The two with nowhere to put a new worktree say what cannot happen, then why (user decision — ask before
        // changing): the reason alone leaves unsaid that the row makes nothing.
        //: Create worktree here… / worktree add: new worktrees go in a folder beside the repository's own worktree,
        //: and a bare repository has none.
        case "bare": return qsTr("Cannot create a worktree — the repository is bare")
        //: Create worktree here… / worktree add: new worktrees go in a folder beside the repository, and one at the
        //: root of a disk (C:/ on Windows, / elsewhere) has nothing beside it. "Disk" is the word every platform's own
        //: screens use for it (Windows' "Local Disk (C:)", macOS's Startup Disk, GNOME's Disks).
        case "root": return qsTr("Cannot create a worktree — the repository is at the root of the disk")
        case "taken": return Words.worktreePlaceTaken(named.place)
        case "diverged": return Words.pullDiverged
        case "own": return Words.pullOwnCommits(named.upstream)
        case "drifted": return Words.differsFrom(named.counterpart)
        case "no-remote": return qsTr("This repository has no remote")
        case "tag-drifted": return Words.differsFrom(named.reach)
        case "tag-unnamed": return Words.severalRemotesHave(named.carriers)
        case "locked": return named.lockReason === undefined || named.lockReason === ""
                              ? qsTr("This worktree is locked") : qsTr("Locked — %1").arg(named.lockReason)
        case "here": return qsTr("This tab is showing this worktree")
        case "clean": return Words.pushClean(named.target)
        case "stays-here": return Words.pushStaysHere
        // git applies nothing over an unmerged index; over there, which of its sides to bring is not decided.
        case "conflicts-here": return Words.conflictsHere
        //: %1 is the other worktree's name — its folder, or the branch the repository's own worktree has out.
        case "conflicts-there": return qsTr("%1 has conflicts — resolve them first").arg(named.worktree)
        //: A squash or fixup in a rebase plan, every commit below it set to drop.
        case "no-fold": return qsTr("Every commit below is dropped — nothing to fold into")
        // squash / drop / rebase --interactive on a commit with a merge between it and HEAD.
        case "past-merge": return Words.cannotRewritePastMerge
        //: Squash on a commit whose first parent is a merge commit: the squash would fold the commit into that merge.
        case "into-merge": return qsTr("Cannot squash into a merge commit")
        //: cherry-pick / revert / squash / drop / rebase --interactive on a merge commit.
        case "merge-commit": return qsTr("Not available for merge commits")
        // drop / rebase --interactive on the commit a shallow clone's history stops at, or squash of the one on it.
        case "unfetched-base": return Words.cannotRewriteOldestFetched
        //: Squash on the first commit of the history: there is no commit under it to fold it into.
        case "first-commit": return qsTr("Cannot squash the first commit")
        //: Drop on the only commit of the branch the worktree is on.
        case "only-commit": return qsTr("Cannot drop the branch's only commit")
        //: cherry-pick, revert, squash, drop, or a merge or rebase that makes a commit, while git has no name or email.
        case "no-identity": return Words.noIdentity
        case "lfs-stuck": return Words.lfsStuck
        //: worktree remove on a worktree with uncommitted or untracked files: git keeps it until they are dealt with.
        case "worktree-changed": return qsTr("Has uncommitted changes — commit or discard them first")
        //: Mark as origin on the remote the repository already pushes to and checks out from by default.
        case "already-origin": return qsTr("Already marked as origin")
        //: A branch's push row while the branch list is read again — the tree has moved on before the list.
        case "unread": return qsTr("Wait for the branches to be read again")
        // A write out of this window may change what the row reads or acts on (`menu::Why::Running`).
        case "running": return Words.otherCommandRunning
        default: return ""
        }
    }

    /// Why a rename box turns its branch down: a rebase or bisect stopped in some worktree holds it — this window's own
    /// too — and git renames none such (`NavSectionModel.heldByOperation`). The state and where, as a greyed row says
    /// it (デザイン規約 §hover のツールチップ); another worktree by the name it goes by, behind a dash where the tip stands
    /// the tree mark.
    function heldByOperation(by, here, leaf) {
        if (by === "bisect") {
            if (here)
                return qsTr("Being bisected in this worktree")
            //: %1 is the name of the other worktree the bisect stopped in.
            return qsTr("Being bisected in another worktree — %1").arg(leaf)
        }
        if (here)
            return qsTr("Being rebased in this worktree")
        //: %1 is the name of the other worktree the rebase stopped in.
        return qsTr("Being rebased in another worktree — %1").arg(leaf)
    }

    /// Why a row acting on a branch another worktree has checked out is greyed — the branch's delete table and the
    /// `pull` row. The state and where, not why (デザイン規約 §hover のツールチップ); the name the worktree goes by — its
    /// folder, or the branch the repository's own has out — not the whole path git prints: nobody reads a tooltip
    /// that wide.
    function checkedOutElsewhere(leaf) {
        //: %1 is the name of the other worktree that has this branch checked out: its folder, or for the repository's
        //: own worktree the branch it has out.
        return qsTr("Checked out in another worktree — %1").arg(leaf)
    }

    /// The window band's badge words (BandStateGroup measures and draws them, BandStateCard titles them);
    /// the WIP pane's conflicts bucket header shares the first.
    readonly property string badgeConflicts: qsTr("CONFLICTS")
    readonly property string badgeSetIdentity: qsTr("SET IDENTITY")
    readonly property string badgeOldGit: qsTr("OLD GIT")
    /// What is drawn is out of date: the walk gave up part-way, or the rebuild that would refresh the rows did not
    /// land. The badge is the only place this state is said (`BandStateGroup.staleBadgeShown`).
    readonly property string badgeStaleGraph: qsTr("STALE GRAPH")
    /// Pending files need Git LFS and git cannot run it here (`BandStateGroup.lfsBadgeShown`).
    readonly property string badgeNoLfs: qsTr("NO LFS")

    /// The one way a commit's moment is written, from the epoch seconds rows carry. The commands panel's `HH:mm:ss`
    /// clock stays its own. Always in the reader's time zone (user decision — ask before changing;
    /// 規約 §author の hover), so the core carries no zone.
    function stamp(epochSeconds) {
        return Qt.formatDateTime(new Date(epochSeconds * 1000), "yyyy-MM-dd HH:mm")
    }
    /// The stamp to its hour, and the day it opens with: what a line short of room cuts it back to, a unit at a time
    /// (`CommitAuthorRow.dateHourRoom` / `dateDayRoom`) — a stamp cut through its figures reads as another time.
    function stampHour(epochSeconds) {
        return Qt.formatDateTime(new Date(epochSeconds * 1000), "yyyy-MM-dd HH")
    }
    function stampDay(epochSeconds) {
        return Qt.formatDateTime(new Date(epochSeconds * 1000), "yyyy-MM-dd")
    }

    /// Why a copy of a name wears the warning, or why a row cannot reach the other copy: it stands on another commit
    /// than `reference` has it on. One sentence wherever two copies of one name disagree — a tag's holders on the left
    /// panel and in a chip's card (`NavFacts.apartNote`), and the delete rows that reach a remote in the branch's
    /// delete table and the tag card, named there by what the copy the menu is about is read against
    /// (デザイン規約 §左メニューの所作 の削除の表). Says the state only: a line pointing at the row that deletes the
    /// reading would outgrow the menu it explains. One sentence for all of them (user decision), naming who the right
    /// reading belongs to — a sentence that does not say "apart from what" leaves the reader to guess the reference.
    /// **A word with no direction**: two readings of a tag have no before and after, so `differs` (TortoiseGit's tag
    /// comparison says `Differ`), never `ahead` / `behind` / `diverged`; and `from`, never `than`.
    function differsFrom(reference) {
        return qsTr("Differs from %1").arg(reference)
    }
    /// Why a tag menu's rows that delete over there stand greyed when several remotes carry the name and none of them
    /// is the one this window acts on: no one of them can be picked unasked, and the menu names who they are — each is
    /// reached from its own line (デザイン規約 §左メニューの所作 の削除の表). `carriers` as a sentence lists them.
    function severalRemotesHave(carriers) {
        return qsTr("Several remotes have it: %1").arg(carriers)
    }

    /// What to call a side git left nothing to name (デザイン規約 §conflict の ours / theirs). The names swap over
    /// during a rebase, so they are handed in from `WorktreeModel`.
    function ourSide(name) {
        return name !== "" ? name : qsTr("this branch")
    }
    function theirSide(name) {
        return name !== "" ? name : qsTr("the incoming side")
    }

    /// Why an avatar was not filed against an address, from the kind core answered with (`avatar::AvatarRefusal`).
    /// `facts` carries the numbers the sentence takes, in order; `said` is the operating system's own line for
    /// `read` / `write`, carried untouched under a frame written here, and empty for the rest
    /// (rules-refs/app-ui.md「Rust に文言を置かない」).
    ///
    /// The pixel refusal names the dimensions: the ceiling a reader was told about is the file size, so a small file
    /// turned down has no explanation without them.
    function avatarFailure(kind, facts, said) {
        switch (kind) {
        case "too-large":
            return qsTr("This file is larger than %1 MB.").arg(facts[0])
        case "unreadable":
            return qsTr("This file is not a PNG or a JPEG that can be read.")
        case "too-many-pixels":
            return qsTr("This file is %1, past the %2 megapixels this can take.")
                     .arg(facts[0]).arg(facts[1])
        case "unstorable":
            return qsTr("The avatar could not be stored.")
        case "no-store":
            return qsTr("There is nowhere to keep avatars on this machine.")
        case "read":
            return qsTr("This file could not be read.") + (said === "" ? "" : "\n" + said)
        case "write":
            return qsTr("The avatar could not be written.") + (said === "" ? "" : "\n" + said)
        default: return ""
        }
    }

    /// A rewrite whose range holds a merge — one stands between the commit and HEAD: the plan's door
    /// (`ReportWords.planRefused`) and the rewrite rows of a commit's menu (`menuWhy`).
    //: squash / drop / rebase --interactive on a commit with a merge commit between it and the current commit: the
    //: rewrite would replay the merge, which drops it.
    readonly property string cannotRewritePastMerge: qsTr("Cannot rewrite past a merge commit")
    /// A rewrite whose range reaches under where a shallow clone's history stops: the plan's door
    /// (`ReportWords.planRefused`) and the rewrite rows of a commit's menu (`menuWhy`).
    //: drop / rebase --interactive on the oldest commit a shallow clone holds — the commits under it were never
    //: fetched —, or squash of the commit on it.
    readonly property string cannotRewriteOldestFetched: qsTr("Cannot rewrite the oldest fetched commit")

    /// What a branch loses, said of the branch: the line under the question that moves it onto another
    /// (`Move <branch> to <remote branch>?`) and under the first push that overwrites it
    /// (デザイン規約 §長さ「失うもの 1 行」). A sentence for each count — `commit(s)` would reach the reader as
    /// written.
    function losesCommits(name, count) {
        return count === 1 ? qsTr("%1 loses %n commit.", "", count).arg(name)
                           : qsTr("%1 loses %n commits.", "", count).arg(name)
    }
    /// The heading of the question a move of a local branch onto the remote branch it lands on asks
    /// (`RepoPage.askMoveBranchOnto`): where it goes named, not pointed at with "here" — the bar stands over that
    /// commit's row, but asked again it may come down long after the press that raised it (user decision — ask before
    /// changing).
    function moveBranchTo(name, to) {
        //: %1 is a branch, %2 the remote branch it is moved to.
        return qsTr("Move %1 to %2?").arg(name).arg(to)
    }
    /// The same asked once the move landed on the commit it agreed to, where the remote branch it went onto stands
    /// elsewhere now — a fetch (`SessionEvent::MoveNeedsAsk.follow`): what moved is said first, as a lease the remote
    /// left is (`has changed since the last fetch`), then whether to do it `again`; the second line stays what the
    /// move takes (`losesCommits`). The words are a user decision — ask before changing.
    function startMovedAsk(to, name) {
        //: %1 is a remote branch, %2 the branch moved to it.
        return qsTr("%1 has changed. Move %2 to it again?").arg(to).arg(name)
    }

    /// What the two sides each did to a conflicted file, from git's two stage letters. A sentence about one side calls
    /// it by its branch (デザイン規約 §conflict の ours / theirs), and ends there: it can only be about a conflict, so
    /// nothing says so again. Said in the diff pane only (`DiffFileNotices`).
    function conflict(change, ours, theirs) {
        const us = Words.ourSide(ours)
        const them = Words.theirSide(theirs)
        switch (change) {
        case "UU": return qsTr("Both changed it")
        case "AA": return qsTr("Both added it")
        case "DD": return qsTr("Both deleted it")
        case "DU": return qsTr("Deleted on %1, changed on %2").arg(us).arg(them)
        case "UD": return qsTr("Changed on %1, deleted on %2").arg(us).arg(them)
        case "AU": return qsTr("Added on %1 only").arg(us)
        case "UA": return qsTr("Added on %1 only").arg(them)
        default: return qsTr("Conflicted")
        }
    }

    /// What a change did to a file's line endings, from the pieces `DiffModel` took the notice apart into; `""` when
    /// there is nothing to say. Each branch is a whole sentence, never stitched from fragments
    /// (デザイン規約 §改行コードの警告).
    function lineEndings(kind, from, to, lines, scope, ext) {
        switch (kind) {
        case "flipped":
            return qsTr("Line endings change · %1 → %2").arg(from).arg(to)
        case "mixed":
            // One line is not "1 added lines", and a translator cannot fix that from the outside.
            return lines === 1
                ? qsTr("Mixed line endings · 1 added line uses %1, this file uses %2").arg(from).arg(to)
                : qsTr("Mixed line endings · %1 added lines use %2, this file uses %3").arg(lines).arg(from).arg(to)
        case "new":
            switch (scope) {
            case "here":
                return qsTr("New file uses %1 · other .%2 files here look like %3").arg(from).arg(ext).arg(to)
            case "ext":
                return qsTr("New file uses %1 · other .%2 files look like %3").arg(from).arg(ext).arg(to)
            default:
                return qsTr("New file uses %1 · other files in this repo look like %2").arg(from).arg(to)
            }
        case "first":
            switch (scope) {
            case "here":
                return qsTr("First line ending in this file · %1 · other .%2 files here look like %3")
                    .arg(from).arg(ext).arg(to)
            case "ext":
                return qsTr("First line ending in this file · %1 · other .%2 files look like %3")
                    .arg(from).arg(ext).arg(to)
            default:
                return qsTr("First line ending in this file · %1 · other files in this repo look like %2")
                    .arg(from).arg(to)
            }
        default:
            return ""
        }
    }

    /// The search's note when nothing answers and the whole history is loaded (`GraphFind.unansweredNote`). The shape
    /// is other products': `No results` for no match (VS Code, Chrome, GitLens, Git Graph), and widening as a fact plus
    /// a short press (Outlook's `Showing recent results... More`, JetBrains' `Nothing found.` + `Set scope to …`).
    readonly property string findNone: qsTr("No results in the whole history")
    /// The same when older commits are not loaded: the press that loads the next `step` (`loadFurther`, the words a
    /// press acts on — the graph's tail says the same, and the count it was cut at). No loaded count here: the press
    /// says there is more, and the graph's tail says how much is loaded.
    function findNoneWithMore(step) {
        return qsTr("No results · %1").arg(Words.loadFurther(step))
    }
    /// The press that walks a list further by `step` rows: the find bar's note and the discard log's band say it.
    function loadFurther(step) {
        return qsTr("Load %L1 more commits").arg(step)
    }

    /// A file's mode change as its one line (`DiffModel.modeFrom` / `modeTo`), each side as `modeSide` says it
    /// (`DiffFileNotices`).
    function modeLine(from, to) {
        return qsTr("File mode changed · %1 → %2").arg(Words.modeSide(from)).arg(Words.modeSide(to))
    }
    /// The same off a row of a reading of several commits, which carries the two modes as git prints them, a colon
    /// apart (`encode::flatten_opened`).
    function modeLineOf(pair) {
        const sides = pair.split(":")
        return sides.length === 2 ? Words.modeLine(sides[0], sides[1]) : pair
    }
    /// One side of a mode change (`DiffModel.modeFrom` / `modeTo`): the octal as git prints it, and what it means for
    /// the one permission git records — whether the file runs (user decision — ask before changing). The numbers are
    /// the spelling git, GitHub (`File mode changed from 100644 to 100755`), GitKraken, Fork and Sourcetree print; the
    /// brackets say what they mean. Not `rwxr-xr-x`: that spells group and other bits git does not keep (a local
    /// `chmod 700` is recorded as `100755`). git keeps only the owner's executable bit since 2005-04-17 (`e44794706`);
    /// a mode from before that (`100664`) is far older than the minimum git and is left a bare number.
    function modeSide(mode) {
        switch (mode) {
        case "100755": return qsTr("%1 (executable)").arg(mode)
        case "100644": return qsTr("%1 (not executable)").arg(mode)
        default: return mode
        }
    }

    /// Why a diff offers its whole file only (`DiffModel.wholeWhy`), as the tip of its greyed hunk and line tools says
    /// it (`DiffPane.partsRefusedWhy`); `""` when it offers parts (デザイン規約 §diff の中のステージ).
    function wholeOnlyTip(why) {
        switch (why) {
        case "gitlink": return qsTr("Whole file only · a submodule's commit")
        case "lfs": return qsTr("Whole file only · stored by Git LFS")
        case "type": return qsTr("Whole file only · type changed")
        default: return ""
        }
    }

    /// The colour a name takes in words drawn in `prose` (デザイン規約 §ref の種別「文の中の名前」), `own` the name's
    /// own where it has one: plain, whatever the words' colour — the name stands apart on its code ground, not by a
    /// colour — but a step down in a line that is itself a step down (`textSecondary`, a heading's second line), in
    /// its own where that says where the reader is (the current branch's `textLink`, the worktree stood in's
    /// `textHereTree`), and in the words' on a line that cannot be pressed or under a fill, which take everything on
    /// them.
    function nameInk(prose, own) {
        if (Qt.colorEqual(prose, Theme.textMuted) || Qt.colorEqual(prose, Theme.textOnAccent))
            return prose
        if (own !== undefined && (Qt.colorEqual(own, Theme.textLink) || Qt.colorEqual(own, Theme.textHereTree)))
            return own
        return Qt.colorEqual(prose, Theme.textSecondary) ? Theme.textSecondary : Theme.textPrimary
    }
    /// `name` as code in markup (デザイン規約 §ref の種別「文の中の名前」): the mono face, in `ink`. Its ground is drawn
    /// under the words by whoever lays them out (`CardText`, `AppMenuItem`), a `CodeGround` handed where the name was
    /// laid out — its mark's seat, its last glyph, the cut mark.
    /// A name cut by an elide gives `cut`, where its `…` stands (`WordFace.cutPoint`; -1 or none for a whole name):
    /// that glyph is drawn clear, keeping the room the elide kept for it, and the holder lays the cut mark over it, as
    /// wide as the glyph (`CutMark`) — a typed `…` takes the form the locale and the letters before it choose.
    function codeMarkup(name, ink, cut) {
        const body = cut === undefined || cut < 0 ? Words.inked(name)
            : Words.inked(name.substring(0, cut)) + "<span style=\"color:transparent\">\u2026</span>"
              + Words.inked(name.substring(cut + 1))
        return "<span style=\"font-family:'" + Theme.monoFamily + "'; color:" + ink + "\">" + body + "</span>"
    }
    /// A sentence as rich-text markup with a link on its one word a press can reach (`CardText.markup`), found inside
    /// the already-spelled sentence that is measured and read back (`FindBar`'s note; a tip's place goes through
    /// `CardText.place` instead). Every piece is escaped. The
    /// tint rides inside the anchor: a `TextEdit` takes its link colour from the markup only (`CardText`).
    function placeInSentence(sentence, place, href, tint) {
        const seat = sentence.indexOf(place)
        if (place === "" || seat < 0)
            return ""
        return Words.inked(sentence.substring(0, seat))
             + "<a href=\"" + href + "\"><font color=\"" + tint + "\">" + Words.inked(place) + "</font></a>"
             + Words.inked(sentence.substring(seat + place.length))
    }
    /// Where a tip's sentence puts `word`, the name a drawn mark goes in front of (`TipAsk.markWordNow`): a
    /// whole word at its end — a tip names it after its conclusion, `<conclusion> — <name>`, and a cut row's line ends
    /// in it —, or opening the sentence that is about it, `<name> has no commits yet` — in that order, so a name that
    /// is also the sentence's first word takes the seat after the conclusion. -1 anywhere else — a translation that
    /// moved it, or the same letters inside another word (`old` in `folder`) — so the sentence is drawn as it came,
    /// with no mark on the wrong word.
    function tipNameSeat(sentence, word) {
        if (word === "")
            return -1
        const seat = sentence.length - word.length
        if (seat >= 0 && sentence.substring(seat) === word) {
            const before = sentence.charAt(seat - 1)
            if (before === "" || before === " ")
                return seat
        }
        return sentence.startsWith(word + " ") ? 0 : -1
    }
    /// Where each name of a `, `-joined list stands in a sentence that ends in it (`severalRemotesHave`,
    /// `differsFrom`, `pullOwnCommits`): `[at, kind, , length]` each, for the marks the names wear and the colour they
    /// take (`CardText.marks`). None where the sentence does not end in the list — a translation that moved it is drawn
    /// as it came.
    function listMarks(sentence, list, kind) {
        if (list === "" || !sentence.endsWith(list))
            return []
        let at = sentence.length - list.length
        const marks = []
        for (const name of list.split(", ")) {
            marks.push([at, kind, undefined, name.length])
            at += name.length + 2
        }
        return marks
    }
    /// A character no name holds, written into a sentence in a name's place to find where the sentence puts it
    /// (`standSeats`).
    readonly property string stand: "\uE000"
    /// Where a sentence written with `stand` in one name's place puts that name — every time it says it — as seats in
    /// the sentence with `word` written there instead: each counts the earlier ones at the word's own length. A
    /// translation that moves the name moves the seat (`ReportWords.reportMarks`).
    function standSeats(sentence, word) {
        const seats = []
        let at = sentence.indexOf(Words.stand)
        while (at >= 0) {
            seats.push(at + seats.length * (word.length - Words.stand.length))
            at = sentence.indexOf(Words.stand, at + 1)
        }
        return seats
    }
    /// Where each name a sentence says stands in it, and the mark it wears (デザイン規約 §ref の種別「名前の印」):
    /// `[at, kind, , length]` each, in the sentence's order (`CardText.marks`). `sentence` is the function that writes
    /// it, called once per name with `stand` in that name's place; `names` is `[[name, kind], …]` in the order it takes
    /// them — `[name, kind, own colour]` where the name says where the reader is. A name that is empty or whose kind is
    /// empty is left out; one of kind `unmarked` is set as code with nothing in front. Seated by the sentence, never
    /// searched for: a search would land on another word — a worktree named `from` on the sentence's own `from`.
    function marksOf(sentence, names) {
        const real = names.map(name => name[0])
        const marks = []
        names.forEach((name, i) => {
            if (name[0] === "" || name[1] === "")
                return
            const args = real.slice()
            args[i] = Words.stand
            const kind = name[1] === Words.unmarked ? "" : name[1]
            Words.standSeats(sentence.apply(null, args), name[0])
                 .forEach(at => marks.push([at, kind, name[2], name[0].length]))
        })
        return marks.sort((a, b) => a[0] - b[0])
    }
    /// The kind `marksOf` takes for a git spelling no kind's mark fits — a ref over there that is not a branch, such
    /// as a pull request's head: still git's spelling, so set as code like every name (デザイン規約 §git 用語のコード表記
    /// 「名前もチップを着る」), with no mark in front (`CardText.marks`' empty kind).
    readonly property string unmarked: "unmarked"
    /// Why a remote branch two remotes or more fetch into is no one remote's — git sets up tracking for none of them
    /// (`menuWhy`'s `shared`): the remotes by name, so the reader knows whose fetch setting to set right. `fetchers` in
    /// the order the remotes are listed — by name (`remote::Owners::fetchers`).
    function sharedFetch(fetchers, reading) {
        if (fetchers.length === 2)
            //: Two remotes whose fetch settings both write the remote branch %3 (a hand-written configuration); %1
            //: and %2 are the remotes.
            return qsTr("%3 belongs to both %1 and %2 — fix the remote settings")
                .arg(fetchers[0]).arg(fetchers[1]).arg(reading)
        //: Three or more remotes whose fetch settings all write the remote branch %2; %1 lists them, comma-separated.
        return qsTr("%2 belongs to all of %1 — fix the remote settings").arg(fetchers.join(", ")).arg(reading)
    }
    /// Whether `why` is a reason about whose a remote branch is (`menu::Why::branch_there`), whose sentence names the
    /// remote branch, the remotes that fetch into it and the ref over there it is fetched from (`remoteWhyMarks`).
    function aboutOwners(why) {
        return why === "unowned" || why === "shared" || why === "branchless"
    }
    /// The names a remote branch's reason seats (`aboutOwners`) (`NoticeBar.detailMarks`, `AppMenuItem.reasonMarks`):
    /// the remotes that fetch into it and the remote branch, each behind its cloud, and the ref over there it is
    /// fetched from, as code with no mark (`unmarked`). `names` as `menuWhy` takes them. None for any other reason.
    function remoteWhyMarks(why, names) {
        if (!Words.aboutOwners(why))
            return []
        const fetchers = why === "unowned" ? [] : names.fetchers
        const source = why === "branchless" ? [[names.source, Words.unmarked]] : []
        const seats = fetchers.map(name => [name, "remote"]).concat([[names.reading, "remote"]], source)
        return Words.marksOf((...seated) => Words.menuWhy(why, Object.assign({}, names, {
                                 "fetchers": seated.slice(0, fetchers.length), "reading": seated[fetchers.length],
                                 "source": seated[fetchers.length + 1]
                             })), seats)
    }
    /// Words as markup reads them. Rich text folds runs of spaces and newlines the way HTML does, so all but the last
    /// space of a run is pinned and a newline becomes `<br>`. Pin only those: `NoticeLine` wraps, and a sentence
    /// pinned at every space breaks through a word (`tst_refwords`). A mark's room (`MarkSeat.room`) goes through as
    /// written, its no-break spaces as such.
    function inked(words) {
        return words.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
                    .replace(/ (?= )/g, "&nbsp;")
                    .replace(/\u00a0/g, "&nbsp;")
                    .replace(/\n/g, "<br>")
    }
    /// A control's Qt `text` (a menu's `title`): the mark of its access key and nothing else — `&` and the key, or
    /// empty. Qt reads that string as markup (a lone `&` marks the next character as a key: `QKeySequence::mnemonic`,
    /// `QQuickMenu::keyPressEvent`), so no words ever go there; the control says its `words` itself. Written only by a
    /// part rooted in Qt's control (`structure::keys`).
    function keyMark(key) {
        return key === "" ? "" : "&" + key
    }
}
