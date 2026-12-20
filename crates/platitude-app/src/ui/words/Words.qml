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
    /// `gone`), the line under `cannotRename` (`RepoPage.refuseWorktreeRename`): what the worktree is — locked, or its
    /// folder missing (git's word for a worktree whose folder is gone). A lock's own reason is not quoted — it is
    /// whatever the person who locked it typed, and says nothing of the rename. Empty where a box opens.
    function worktreeRenameWhy(answer) {
        switch (answer) {
        case "locked": return Words.menuWhy("locked")
        //: The spaced second click on a worktree whose folder is gone from the disk.
        case "gone": return qsTr("This worktree's folder is missing")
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

    /// The heading for a report a write answered with — one that did not happen, or a stash's landing with something to
    /// tell (`SessionEvent::StashTold`) —, from the kind core answered with (an answer's `report` —
    /// `repo_tab::answer`).
    /// Whoever decided is the subject, and a branch and a tag share one sentence (デザイン規約 §答えの要らない報せ). The
    /// remote is the subject where it said no (`<remote> would not …`); `<name> was not sent` where git decided, from
    /// this end's out-of-date picture — the session is already fetching, so nothing is left to ask. One sentence for
    /// both kinds: the pressed row is still on screen and says which, and the far side's answer names neither.
    /// `files` are the files a report is about, for the kinds that name files (`WriteReport::files`; none left out);
    /// `fact` the one thing core hands over besides the names (`WriteReport::fact`), for the kinds whose heading is
    /// written from it.
    function writeReported(kind, remote, name, files, fact) {
        const listed = files || []
        // The far side's refusals are two words, what was asked and what for (`drain::report_word`): the heading turns
        // on the first.
        if (kind.startsWith("delete-"))
            return qsTr("%1 would not delete %2").arg(remote).arg(name)
        if (kind.startsWith("update-"))
            return qsTr("%1 would not update %2").arg(remote).arg(name)
        switch (kind) {
        // A branch and a tag alike, whatever stopped them; the line underneath says what did.
        //: %1 is a branch or a tag, %2 a remote.
        case "pre-push":
        case "outdated":
        case "moved":
        case "tag-elsewhere": return qsTr("%1 was not sent to %2").arg(name).arg(remote)
        //: %1 is a branch or a tag, %2 a remote.
        case "pre-push-delete":
        case "moved-delete": return qsTr("%1 was not deleted from %2").arg(name).arg(remote)
        case "stale-stage":
        case "stage-locked": return qsTr("Nothing was staged")
        case "stale-unstage":
        case "unstage-locked": return qsTr("Nothing was unstaged")
        case "stale-discard":
        case "discard-locked": return qsTr("Nothing was discarded")
        case "conflicted-part": return qsTr("Nothing was taken from this file")
        case "rename":
        case "rename-locked": return qsTr("%1 was not renamed").arg(name)
        case "half-rename":
        case "rename-unfinished": return qsTr("The rename did not finish")
        // `stash@{n}` is no name the screen shows, and the message the row shows can be long.
        case "stash-rename":
        case "stash-rename-locked": return qsTr("The stash was not renamed")
        // Gone before its rename, apply, pop or drop ran (`stash::place`): whichever was asked, nothing was done,
        // and the line underneath says why (user decision — ask before changing). An apply or a pop turned down over
        // work here did nothing either, said the same way.
        case "stash-gone":
        case "stash-work-in-the-way":
        case "stash-over-conflicts":
        case "stash-index-changed":
        case "stash-over-ignored": return qsTr("Nothing was done to the stash")
        // Its changes went in and some of its new files did not, an apply's or a pop's alike: the entry stays in
        // the list for both (`ReportKind::StashHalfApplied`), as `worktree-half` says a removal that went part way.
        case "stash-half": return qsTr("The stash was not applied completely")
        // Its new files — its untracked ones and the ones its merge writes where the index here has none — that found
        // a file of other content, or anything else, at their path were left out, an apply's or a pop's alike: the
        // rest went in (`ReportKind::StashLeftOut`). The line under it names them.
        case "stash-left-out":
            return listed.length === 1 ? qsTr("The stash was applied, except one file")
                                       : qsTr("The stash was applied, except %n files", "", listed.length)
        // A pop that conflicted (`ReportKind::StashKept`): the conflicts, and in which files, are what the heading
        // says; that the entry was kept is the line under it (user decision — ask before changing). Every conflicted
        // file stands in the CONFLICTS list; the heading names the first few (`fileList`). None where a recorded
        // resolution settled them all.
        case "stash-kept": {
            const list = Words.fileList(listed)
            if (listed.length === 0)
                return qsTr("The stash conflicted")
            if (listed.length === 1)
                return qsTr("%1 has a conflict").arg(list)
            if (Words.filesCounted(listed) === 0)
                //: %1 lists the conflicted files.
                return qsTr("%1 have conflicts").arg(list)
            //: %1 lists the first conflicted files; %n is how many more there are.
            return qsTr("%1 and %n more have conflicts", "", Words.filesCounted(listed)).arg(list)
        }
        // Work here staged for the apply that git would not unstage again (`ReportKind::StashLeftStaged` /
        // `StashStagedUnapplied`): whether the stash went in, and that something nobody asked for stayed. The line
        // under it names the files.
        case "stash-left-staged": return qsTr("The stash was applied, but some changes stayed staged")
        case "stash-staged-unapplied": return qsTr("Nothing was done to the stash, but some changes stayed staged")
        // A push turned down before anything was added (`ReportKind::StashDeletionUntracked`): the line under it says
        // which files and the way on.
        case "stash-deletion-untracked": return qsTr("Nothing was stashed")
        case "worktree-kept":
        case "worktree-locked":
        case "worktree-refused": return qsTr("%1 was not removed").arg(name)
        case "worktree-half": return qsTr("%1 was not removed completely").arg(name)
        case "worktree-not-added":
        case "worktree-folder-taken":
        case "worktree-place-taken":
        case "worktree-branch-left": return qsTr("%1 was not created").arg(name)
        // git kept the worktree and the tab stands in it, as for any made one — opened says made — and the hook is what
        // failed.
        case "worktree-hook": return qsTr("%1 was opened in this tab, but its post-checkout hook failed").arg(name)
        // Another worktree's changes, applied here from its uncommitted row: `name` is the name that worktree goes by —
        // its folder, or the branch the repository's own has out (`RepoPage.showReport`).
        case "carried-in-the-way":
        case "carried-file-in-the-way":
        case "carried-unread":
        case "carried-refused":
        case "carried-locked":
        case "carried-over-conflicts":
        case "carried-index-changed":
        case "carried-over-ignored": return qsTr("Changes from %1 were not applied").arg(name)
        case "worktree-not-renamed":
        case "worktree-rename-taken": return qsTr("%1 was not renamed").arg(name)
        // Every rewrite refusal: which one it was is the line underneath.
        case "across-merge":
        case "off-branch":
        case "fold-first":
        case "unfetched-base":
        case "drop-all":
        case "tip-moved":
        case "op-standing":
        case "pre-rebase":
        case "rewrite-unsigned":
        case "rewrite-commit-hook":
        case "rewrite-locked":
        case "rewrite-untracked": return Words.historyNotRewritten
        // A write held to the HEAD its press saw (`session::HeadSeen`): which write it was, from what core says was
        // asked (`fact`). The report can come down after other presses were made — the write waited its turn —, so
        // the heading has to say which one it answers.
        case "head-left":
        case "head-moved": return Words.heldUndone(fact)
        // A write turned down before git ran it, over files needing Git LFS where git cannot run it
        // (`ReportKind::NeedsLfs`), or over changes git would not copy (`CopyRefused`): which write it was, as a
        // write held to HEAD says it.
        case "needs-lfs":
        case "copy-refused": return Words.heldUndone(fact)
        // A delete held to the commit its row showed the name on (`ReportKind::BranchMoved`), as a rename says its
        // name.
        //: %1 is a branch or a tag.
        case "branch-moved":
        case "tag-moved": return qsTr("%1 was not deleted").arg(name)
        // Not there at all by the delete's turn (`ReportKind::BranchGone`): no name is said to have been kept — the
        // line under it says the name is gone (user decision — ask before changing).
        case "branch-gone":
        case "tag-gone": return qsTr("Nothing was deleted")
        // A way out of a stopped operation held to the stop its card showed (`ReportKind::StopMoved`): whichever way
        // out was pressed, nothing was done, as for a stash that is gone (`stash-gone`). `fact` is the operation the
        // card showed.
        case "stop-moved":
        case "stop-ended": return Words.stopUntouched(fact)
        // Turned down before git ran: the heading any failure of the gesture has, the line says why.
        case "pull-untracked": return Words.writeFailed("pull")
        case "restore-remote-taken":
        case "restore-worktree-gone": return Words.writeFailed("restore")
        default: return qsTr("The commit was not made")
        }
    }
    /// The heading for a write held to where HEAD was as it was pressed, and refused there: what did not happen, by
    /// what was asked (`session::writes::head::Asked`'s word). A squash, a drop and a reword share the row menu's word for
    /// them (`historyNotRewritten`); a commit says what every commit turned down says.
    function heldUndone(asked) {
        switch (asked) {
        case "merge": return qsTr("Nothing was merged")
        case "pull": return qsTr("Nothing was pulled")
        case "rebase": return qsTr("Nothing was rebased")
        case "cherry-pick": return qsTr("Nothing was cherry-picked")
        case "revert": return qsTr("Nothing was reverted")
        case "reset": return qsTr("Nothing was reset")
        case "amend": return qsTr("The commit was not amended")
        case "squash":
        case "drop":
        case "reword": return Words.historyNotRewritten
        default: return qsTr("The commit was not made")
        }
    }
    /// The heading for a way out of a stopped operation that did nothing: the operation the exit card showed, by the
    /// verb git knows it by (`WorktreeModel.opCommand`, which the card hands the write), named as `rowMovedLine`
    /// names one.
    function stopUntouched(op) {
        switch (op) {
        case "merge": return qsTr("Nothing was done to the merge")
        case "cherry-pick": return qsTr("Nothing was done to the cherry-pick")
        case "revert": return qsTr("Nothing was done to the revert")
        default: return qsTr("Nothing was done to the rebase")
        }
    }

    /// The row menu's heading for every rewrite refusal, and `planRefused`'s fallback.
    readonly property string historyNotRewritten: qsTr("The history was not rewritten")
    /// A rewrite whose range holds a merge — one stands between the commit and HEAD: the plan's door (`planRefused`)
    /// and the rewrite rows of a commit's menu (`menuWhy`).
    //: squash / drop / rebase --interactive on a commit with a merge commit between it and the current commit: the
    //: rewrite would replay the merge, which drops it.
    readonly property string cannotRewritePastMerge: qsTr("Cannot rewrite past a merge commit")
    /// A rewrite whose range reaches under where a shallow clone's history stops: the plan's door (`planRefused`) and
    /// the rewrite rows of a commit's menu (`menuWhy`).
    //: drop / rebase --interactive on the oldest commit a shallow clone holds — the commits under it were never
    //: fetched —, or squash of the commit on it.
    readonly property string cannotRewriteOldestFetched: qsTr("Cannot rewrite the oldest fetched commit")

    /// The heading of the report a pressed write gives where it failed in a way no report names
    /// (`RepoPage.tellFailure`): which write failed (user decision 2026-12-07 — ask before changing), from `op`, the
    /// word core answers it under (an answer's `op`). In `opStarted`'s form — what was being done, then what
    /// came of it — and claiming nothing done or undone: a git that stopped part-way may have done some of it. A kind
    /// core answers several writes under (a stash's save, apply, pop, drop and rename alike) names what was worked on,
    /// not which of them. A word none of these knows says only that something failed.
    function writeFailed(op) {
        switch (op) {
        case "stage": return qsTr("Staging failed")
        case "unstage": return qsTr("Unstaging failed")
        case "discard": return qsTr("Discarding failed")
        case "commit": return qsTr("Committing failed")
        case "checkout": return qsTr("Switching failed")
        case "reset": return qsTr("Resetting failed")
        case "fetch": return qsTr("Fetching failed")
        case "push": return qsTr("Pushing failed")
        case "pull": return qsTr("Pulling failed")
        case "merge": return qsTr("Merging failed")
        case "rebase": return qsTr("Rebasing failed")
        case "cherry-pick": return qsTr("Cherry-picking failed")
        case "revert": return qsTr("Reverting failed")
        // A squash, a drop and a reword alike: the row menu's word for them (`historyNotRewritten`).
        case "squash":
        case "drop":
        case "reword": return qsTr("Rewriting the history failed")
        case "resolve": return qsTr("Resolving the conflict failed")
        case "mergetool": return qsTr("The merge tool failed")
        case "config": return qsTr("Saving the setting failed")
        // Brought back from the discard log (`DISCARDS`).
        case "restore": return qsTr("Bringing it back failed")
        case "stash": return qsTr("A stash operation failed")
        case "branch": return qsTr("A branch operation failed")
        case "tag": return qsTr("A tag operation failed")
        case "remote": return qsTr("A remote operation failed")
        case "worktree": return qsTr("A worktree operation failed")
        default: return qsTr("Something went wrong")
        }
    }
    /// The line under `writeFailed`. What kept the remote out of reach where core knows (`unreached`, the word
    /// `remote::Unreached` answers with; user decision — ask before changing): the everyday wants, in this
    /// application's words, where git's own would name a URL and a terminal's prompt. Else the log has git's words, in
    /// `worktree-hook`'s form (`See %1 for …`) — not `git turned it down`: a failure no report names may be no
    /// refusal — a host that does not resolve, a git that ran out of time.
    function writeFailedWhy(unreached) {
        switch (unreached) {
        // Says what to do, and the log has nothing to add to it. A sign-in from a terminal is not it: with no helper
        // git keeps no credential, and asks for it again the next time (gitcredentials(7)).
        case "credentials-missing":
            return qsTr("git has no credentials for the remote — set up a credential helper")
        //: %1 is the command log's own title.
        case "credentials-refused":
            return qsTr("The remote did not accept the credentials — see %1").arg(Words.commandsTitle)
        //: %1 is the command log's own title.
        case "ssh-key":
            return qsTr("The remote did not accept this machine's SSH key — see %1").arg(Words.commandsTitle)
        //: %1 is the command log's own title.
        case "host-key":
            return qsTr("SSH could not verify the remote's host key — see %1").arg(Words.commandsTitle)
        //: %1 is the command log's own title.
        default: return qsTr("See %1 for details.").arg(Words.commandsTitle)
        }
    }
    /// The heading of the notice a failed read gives (`RepoPage.tellReadFailure`), from `op`, the name core fails it
    /// under (`SessionEvent::OpFailed`), in `writeFailed`'s form. The reads the window keeps up on its own — the status,
    /// the refs, the listings, the graph — share one: what broke is the repository, not a thing somebody asked for.
    function readFailed(op) {
        switch (op) {
        case "details": return qsTr("Reading the commit failed")
        case "head-message": return qsTr("Reading the last commit's message failed")
        case "signature": return qsTr("Checking the signature failed")
        case "rebase-plan": return qsTr("Reading the commits to rebase failed")
        //: %1 is the discard log's own title.
        case "discard record": return qsTr("Writing to %1 failed").arg(Words.discardsTitle)
        default: return qsTr("Reading the repository failed")
        }
    }

    /// The heading at the plan's door, where a preview turns the range down before it opens
    /// (`RepoPage.onRefusedPlan`, which says why its colour differs from the row menu's). Unlike the row menu's one
    /// heading, each shape is written out: no pressed row is on screen to name it.
    function planRefused(kind) {
        switch (kind) {
        case "across-merge":
            return Words.cannotRewritePastMerge
        case "off-branch":
            return qsTr("Not on this branch")
        case "unfetched-base":
            return Words.cannotRewriteOldestFetched
        // Unreachable: `rebase_plan::drain::refusal_kind` matches `PlanRefusal` exhaustively, so a fourth shape stops
        // the build there.
        default: return Words.historyNotRewritten
        }
    }

    /// The second line of every report: always this application's own words, never anybody's message — no git's, a
    /// hook's or a remote's sentence rides into it (user decision — ask before changing; デザイン規約 §答えの要らない報せ).
    /// Where git ran and something said no — a hook, a signing key, another git, a rule
    /// over there — the line says who, and sends the reader to the log, where that row has what they said
    /// (`reportPlace`). `remote` and `name` are the heading's; `fact` the one thing core hands over besides
    /// (`WriteReport::fact`). The refusals a read answers say what the remote turned out to be, and no more: the graph
    /// shows the rest once the read that follows has landed. So one plain sentence per cause, the remote its subject,
    /// differing only in what the remote was like; the heading names the ref (user decision — ask before changing). A
    /// compound write (Delete both, a replace) says only the half turned down: the half that went through is the rows
    /// on screen (user decision — ask before changing). `files` as for the heading (`writeReported`).
    function writeReportedWhy(kind, remote, name, fact, files) {
        const listed = files || []
        if (kind.startsWith("delete-") || kind.startsWith("update-"))
            return Words.remoteRefusedWhy(kind, remote, name)
        switch (kind) {
        // Not git's own advice under the refusal: it ends in `git pull`, and the session is fetching already.
        //: %1 is a remote.
        case "outdated":
            return qsTr("%1 has commits that this push would drop.").arg(remote)
        // A lease the remote has left — the ref moved, or went.
        //: %1 is a remote.
        case "moved":
        case "moved-delete":
            return qsTr("%1 has changed since the last fetch.").arg(remote)
        //: %1 is a remote, %2 a tag.
        case "tag-elsewhere":
            return qsTr("%1 already has %2 on another commit.").arg(remote).arg(name)
        // Run before git talked to the remote, which heard nothing.
        //: %1 is the command log's own title.
        case "pre-push":
        case "pre-push-delete":
            return qsTr("The pre-push hook turned it down — see %1").arg(Words.commandsTitle)
        // `pre-commit`, `commit-msg`, `prepare-commit-msg` alike — and a reword's or a replayed commit's, in a
        // rewrite put back where it began. Which hook is not said: what a hook writes is up to its author.
        //: %1 is the command log's own title.
        case "commit-hook":
        case "rewrite-commit-hook":
            return qsTr("A commit hook turned it down — see %1").arg(Words.commandsTitle)
        // A key gone, a signing program that failed: what the program said is the log's.
        //: %1 is the command log's own title.
        case "commit-unsigned":
        case "rewrite-unsigned":
            return qsTr("The commit could not be signed — see %1").arg(Words.commandsTitle)
        //: %1 is the command log's own title.
        case "pre-rebase":
            return qsTr("The pre-rebase hook turned it down — see %1").arg(Words.commandsTitle)
        // git's first checkout would write over files it does not track; its words list them. Said as the other tools
        // say it, by what would be lost — and in git's words for it (unpack-trees.c `untracked working tree files would
        // be overwritten by checkout`, as 2.43.0 to 2.56.0 write them).
        //: %1 is the command log's own title.
        case "rewrite-untracked":
            return qsTr("Untracked files would be overwritten — see %1").arg(Words.commandsTitle)
        case "stale-stage":
        case "stale-unstage":
        case "stale-discard":
            return qsTr("The file changed on disk since these rows were read. It has been read again — make the selection on the rows that are there now.")
        case "conflicted-part":
            return qsTr("This file is still conflicted. It has to be resolved before parts of it can be taken.")
        // Both names stand. What stopped the second half — git turning the old name's removal down or a lock it named
        // — is the step's row in the log; a stash list that moved leaves only a `rev-parse` answering another entry.
        //: %1 is the command log's own title.
        case "half-rename":
            return qsTr("The new name was made, but the old one is still there — see %1").arg(Words.commandsTitle)
        // Dropped or popped elsewhere since it was chosen.
        case "stash-gone":
            return qsTr("It is no longer in the stash list.")
        // Conflicts standing here as the apply was pressed (`ReportKind::StashOverConflicts`), the first few named
        // (`fileList`): nothing is applied over them, whatever settles them after (user decision — ask before
        // changing).
        case "stash-over-conflicts": {
            const list = Words.fileList(listed)
            if (listed.length === 1)
                return qsTr("%1 has a conflict — resolve it first.").arg(list)
            if (Words.filesCounted(listed) === 0)
                //: %1 lists the files.
                return qsTr("%1 have conflicts — resolve them first.").arg(list)
            //: %1 lists the first files; %n is how many more there are.
            return qsTr("%1 and %n more have conflicts — resolve them first.", "", Words.filesCounted(listed))
                .arg(list)
        }
        // Another git changed the index between the apply's read of it and its own stage
        // (`ReportKind::StashIndexChanged`), in the words of the lock's notice (`locked`): trying again reads it
        // afresh (user decision — ask before changing).
        case "stash-index-changed":
        case "carried-index-changed":
            return qsTr("Another git process changed the staged files at the same time — try again.")
        // Files needing Git LFS where git cannot run it turned the write down (`ReportKind::NeedsLfs`): in the words
        // of the presses they grey, the files counted on the band's `NO LFS` and named in the log.
        case "needs-lfs":
            return Words.lfsStuck
        // Changes the copy for DISCARDS could not take turned the write down (`ReportKind::CopyRefused`): why is
        // git's to say — an encoding, a filter that fails —, in the log beside the files.
        //: %1 is the command log's own title.
        case "copy-refused":
            return qsTr("Some changes could not be copied — see %1").arg(Words.commandsTitle)
        // New files git's merge would write itself where an ignore rule covers them (`ReportKind::StashOverIgnored`),
        // the first few named (`fileList`): git writes over an ignored file without a word (user decision — ask
        // before changing).
        case "stash-over-ignored": {
            const list = Words.fileList(listed)
            if (listed.length === 1)
                return qsTr("%1 is ignored, so a file there could be overwritten.").arg(list)
            if (Words.filesCounted(listed) === 0)
                //: %1 lists the files.
                return qsTr("%1 are ignored, so files there could be overwritten.").arg(list)
            //: %1 lists the first files; %n is how many more there are.
            return qsTr("%1 and %n more are ignored, so files there could be overwritten.", "",
                        Words.filesCounted(listed)).arg(list)
        }
        // A write held to the HEAD its press saw (`session::HeadSeen`), which left it since — from outside this
        // window, by a write queued ahead of it, or under a row pressed before its menu stood again. One sentence of
        // cause (デザイン規約 §答えの要らない報せ): what stands otherwise now, named — `name` is the branch the press
        // was made on, none where HEAD was detached. Never the press itself (`after this was pressed`): by the time
        // the report is read "this" points at nothing. That the write does nothing, and these words for it, are a
        // user decision — ask before changing.
        case "head-left":
            //: %1 is a branch.
            return name === "" ? qsTr("HEAD is no longer detached.")
                               : qsTr("%1 is no longer the current branch.").arg(name)
        // On the branch it was on, or still detached, and on another commit (`ReportKind::HeadMoved`), in the words a
        // row's ref that moved is told in (`rowMovedHeading`).
        case "head-moved":
            //: %1 is a branch.
            return name === "" ? qsTr("HEAD is on another commit now.") : qsTr("%1 is on another commit now.").arg(name)
        // A branch's or a tag's delete held to the commit its row showed the name on (`ReportKind::BranchMoved`), in
        // the same words. `name` is the branch or the tag.
        //: %1 is a branch or a tag.
        case "branch-moved":
        case "tag-moved":
            return qsTr("%1 is on another commit now.").arg(name)
        // Not there at all by the delete's turn (`ReportKind::BranchGone`).
        //: %1 is a branch or a tag.
        case "branch-gone":
        case "tag-gone":
            return qsTr("%1 is already gone.").arg(name)
        // A way out of a stopped rebase pressed on a step the rebase has left (`ReportKind::StopMoved`): the card
        // showed the commit it was stopped on, and it stands on another.
        case "stop-moved":
            return qsTr("The rebase is on another commit now.")
        // The operation the card showed is over, and another stands (`ReportKind::StopEnded`), in git's own word
        // for one standing (`no cherry-pick or revert in progress`). `fact` is the one the card showed.
        case "stop-ended":
            switch (fact) {
            case "merge": return qsTr("The merge is no longer in progress.")
            case "cherry-pick": return qsTr("The cherry-pick is no longer in progress.")
            case "revert": return qsTr("The revert is no longer in progress.")
            default: return qsTr("The rebase is no longer in progress.")
            }
        // A pull of a branch that tracks nothing by its turn (`ReportKind::PullUntracked`).
        //: %1 is a branch.
        case "pull-untracked":
            return qsTr("%1 tracks no branch to pull from.").arg(name)
        // A removed remote whose name another took since (`ReportKind::RestoreRemoteTaken`).
        //: %1 is a remote.
        case "restore-remote-taken":
            return qsTr("This repository already has a remote called %1.").arg(remote)
        // The worktree the thrown-out changes go back into (`ReportKind::RestoreWorktreeGone`).
        //: %1 is the worktree's folder.
        case "restore-worktree-gone":
            return qsTr("The worktree %1 is gone.").arg(name)
        // A lock file another git held at that moment, or one a crashed git left behind — git's own words leave both
        // open, and so does this line: trying again is the answer to the first, and the log's line names the file for
        // the second. The words are git's (lockfile.c `unable_to_lock_message`, as 2.43.0 to 2.56.0 write them).
        //: %1 is the command log's own title.
        case "rename-locked":
        case "commit-locked":
        case "stash-rename-locked":
        case "rewrite-locked":
        case "carried-locked":
        case "stage-locked":
        case "unstage-locked":
        case "discard-locked":
            return qsTr("Another git process seems to be running — see %1").arg(Words.commandsTitle)
        // What git said in words of its own that none of the above name. A rename's name was answered before the
        // press, so git turned down something else — a name taken in the moment since, a branch being rebased or
        // bisected.
        //: %1 is the command log's own title.
        case "rename":
        case "commit":
        case "stash-rename":
        case "worktree-refused":
        case "worktree-not-added":
            return qsTr("git turned it down — see %1").arg(Words.commandsTitle)
        // Locked after the menu opened. Not the lock's reason: that is its owner's own words (`worktree lock --reason`),
        // which this line never carries (デザイン規約 §答えの要らない報せ) — the row's tip says them before the press, and
        // git's sentence with them is in the log.
        case "worktree-locked":
            return qsTr("It is locked.")
        // git goes on past what it could not delete — in the worktree's folder (a file held open on Windows, a path
        // too long) or its own record of it — and names the folder, not the file.
        //: %1 is the command log's own title.
        case "worktree-half":
            return qsTr("git could not delete everything — see %1").arg(Words.commandsTitle)
        // A file stood where a new file of the entry goes once the rest had gone in — made there after the check;
        // git wrote the others and names the one it did not.
        //: %1 is the command log's own title.
        case "stash-half":
            return qsTr("git could not write all of its new files, which the stash still has — see %1")
                .arg(Words.commandsTitle)
        // Why those files were left out, the first few named (`fileList`), with no pronoun to read back: a file stands
        // at each of their paths, and it was not overwritten (user decision — ask before changing). No place named:
        // what stands there may be untracked, changed, committed or ignored, and `Uncommitted changes` holds only some
        // of those. A pop's kept entry goes unsaid: the list still shows it (user decision).
        case "stash-left-out": {
            const list = Words.fileList(listed)
            if (listed.length === 1)
                return qsTr("%1 already exists and was not overwritten.").arg(list)
            if (Words.filesCounted(listed) === 0)
                //: %1 lists the files.
                return qsTr("%1 already exist and were not overwritten.").arg(list)
            //: %1 lists the first files; %n is how many more there are.
            return qsTr("%1 and %n more already exist and were not overwritten.", "", Words.filesCounted(listed))
                .arg(list)
        }
        // The files whose work the apply was turned down over (`ReportKind::StashWorkInTheWay`): staged in part or
        // added with intent, which git turns it down over, or holding work it would conflict with, deleted where it
        // would write, or standing where its merge writes a new file, which turn it down before git runs — each gone
        // once committed (user decision on the conflicts: nothing is applied over them — ask before changing). None
        // where git's reason was another.
        case "stash-work-in-the-way": {
            const list = Words.fileList(listed)
            if (listed.length === 0)
                return qsTr("Uncommitted changes would be overwritten — commit those changes first.")
            if (Words.filesCounted(listed) === 0)
                //: %1 lists the files.
                return qsTr("Uncommitted changes in %1 would be overwritten — commit those changes first.").arg(list)
            //: %1 lists the first files; %n is how many more there are.
            return qsTr("Uncommitted changes in %1 and %n more would be overwritten — commit those changes first.", "",
                        Words.filesCounted(listed)).arg(list)
        }
        // What became of the entry, under the heading's conflicts.
        case "stash-kept":
            return qsTr("The stash was kept.")
        // The files whose work was staged to let the entry in, the first few named (`fileList`), and where git said
        // why it would not unstage them (user decision — ask before changing). The names go in last: a `%2` in one
        // stays as it is.
        case "stash-left-staged":
        case "stash-staged-unapplied": {
            const list = Words.fileList(listed)
            if (listed.length === 1)
                //: %1 is the command log's own title, %2 the file.
                return qsTr("%2 was staged to apply the stash and could not be unstaged — see %1")
                    .arg(Words.commandsTitle).arg(list)
            if (Words.filesCounted(listed) === 0)
                //: %1 is the command log's own title, %2 lists the files.
                return qsTr("%2 were staged to apply the stash and could not be unstaged — see %1")
                    .arg(Words.commandsTitle).arg(list)
            //: %1 is the command log's own title, %2 lists the first files; %n is how many more there are.
            return qsTr("%2 and %n more were staged to apply the stash and could not be unstaged — see %1", "",
                        Words.filesCounted(listed)).arg(Words.commandsTitle).arg(list)
        }
        // Files staged for deletion that stand untracked as well (`git rm --cached`): taking them in would take the
        // deletion back, so nothing was stashed. The first few named (`fileList`), and the way on (user decision —
        // ask before changing).
        case "stash-deletion-untracked": {
            const list = Words.fileList(listed)
            if (listed.length === 1)
                return qsTr("%1 is staged for deletion and also untracked — commit or unstage the deletion first.")
                    .arg(list)
            if (Words.filesCounted(listed) === 0)
                //: %1 lists the files.
                return qsTr("%1 are staged for deletion and also untracked — commit or unstage the deletions first.")
                    .arg(list)
            //: %1 lists the first files; %n is how many more there are.
            return qsTr("%1 and %n more are staged for deletion and also untracked — commit or unstage the deletions "
                        + "first.", "", Words.filesCounted(listed)).arg(list)
        }
        // git still lists this place for a worktree whose folder went (`worktree prune` would clear it).
        case "worktree-place-taken":
            return qsTr("It is taken by another worktree.")
        // git made the `-b` branch before it turned the rest down, and does not take it back.
        //: %1 is a branch, %2 the command log's own title.
        case "worktree-branch-left":
            return qsTr("The branch %1 was made anyway — see %2").arg(fact).arg(Words.commandsTitle)
        //: %1 is the command log's own title.
        case "worktree-hook":
            return qsTr("See %1 for what the hook said.").arg(Words.commandsTitle)
        // git moves the ref first: the branch has its new name, and what follows it — its settings, another
        // worktree's HEAD — stayed behind.
        //: %1 is the command log's own title.
        case "rename-unfinished":
            return qsTr("The branch has its new name, but git stopped before the rest moved — see %1")
                .arg(Words.commandsTitle)
        // Only when git said it was the changes: its own words end in advice to force it, which nothing here offers.
        case "worktree-kept":
            return qsTr("It has uncommitted changes.")
        // Turned down here before git ran (`worktrees::add`): nobody to quote. The heading names the folder; this
        // says what was in the way, as the row's tip did before the press (`worktreePlaceTaken`).
        case "worktree-folder-taken":
            return qsTr("The folder is not empty.")
        // git's own words list the files and end in advice to the terminal; the log keeps them. What stood in the way
        // is this worktree's own work: a file changed here that they change too, or one standing where they put a
        // file — said as the other tools say it, by what would have been lost, in git's `would be overwritten`
        // (unpack-trees.c, as 2.43.0 to 2.56.0 write it; GitHub Desktop `The following files would be overwritten`,
        // IntelliJ `Your local changes will be overwritten by …`). User decision — ask before changing: no `you`, and
        // `this worktree` as the menu row says it, not `here`. Only when git turned it down for overwriting.
        case "carried-in-the-way":
            return qsTr("Uncommitted changes in this worktree would be overwritten.")
        // Turned down before git: a file here — committed or not — stands where one of their untracked files goes.
        case "carried-file-in-the-way":
            return qsTr("Files in this worktree would be overwritten.")
        // There: a conflict standing, a file git would not take, or the worktree gone — found before anything was
        // applied.
        case "carried-unread":
            return qsTr("Not all of its changes could be read.")
        // As `stash-over-conflicts` and `stash-over-ignored`, for another worktree's changes, worded as
        // `carried-file-in-the-way` (user decision — ask before changing).
        case "carried-over-conflicts":
            return qsTr("This worktree has conflicts — resolve them first.")
        case "carried-over-ignored":
            return qsTr("Ignored files in this worktree could be overwritten.")
        // Anything else git turned down (a conflict standing here, untracked files it would remove): its words say why,
        // so the line names where they are, as the fetch's tip does (デザイン規約 §リモートから取り込む).
        //: %1 is the command log's own title.
        case "carried-refused":
            return qsTr("git did not apply them — see %1").arg(Words.commandsTitle)
        // The boxes answered what they know before the press (one folder's name the system allows, free, not another
        // worktree's), so git turned down the rest — submodules, a lock taken since, a program holding the folder. Its
        // words are the log's (デザイン規約 §答えの要らない報せ).
        //: %1 is the command log's own title.
        case "worktree-not-renamed":
            return qsTr("git turned it down — see %1").arg(Words.commandsTitle)
        // Turned down here before git ran (`worktrees::move_to`): git moves a worktree into a folder already there.
        case "worktree-rename-taken":
            return qsTr("Something is already there.")
        // The rewrite refusals live in `rewriteRefusedWhy`, which the plan's door reads too. Delegated whole: a
        // second copy of that list gets a new refusal on one side only.
        default: return Words.rewriteRefusedWhy(kind, fact)
        }
    }

    /// The far side's refusals, by what for — the second word of `delete-…` / `update-…` (`drain::report_word`): what
    /// its rules or its own settings are, in this application's words. Its own words are the log's: a forge's are
    /// several sentences, git's own end in advice to whoever runs the server.
    function remoteRefusedWhy(kind, remote, name) {
        switch (kind.substring(kind.indexOf("-") + 1)) {
        // A hook over there — `pre-receive`, `update`, a forge's protected branch.
        //: %1 is a remote, %2 the command log's own title.
        case "rule":
            return qsTr("A rule on %1 turned it down — see %2").arg(remote).arg(Words.commandsTitle)
        // `receive.denyNonFastForwards`: forced or not, nothing it holds is dropped.
        //: %1 is a remote, %2 the command log's own title.
        case "rewrite":
            return qsTr("%1 does not take pushes that rewrite its history — see %2").arg(remote)
                .arg(Words.commandsTitle)
        //: %1 is a remote, %2 the command log's own title.
        case "no-deletes":
            return qsTr("%1 does not let branches be deleted — see %2").arg(remote).arg(Words.commandsTitle)
        // A repository with a working tree of its own: a clone on the same disk, a shared folder.
        //: %1 is a remote, %2 a branch, %3 the command log's own title.
        case "checked-out":
            return qsTr("%1 has %2 checked out in a working tree of its own — see %3").arg(remote).arg(name)
                .arg(Words.commandsTitle)
        // The branch its HEAD names.
        //: %1 is a branch, %2 a remote, %3 the command log's own title.
        case "current":
            return qsTr("%1 is the current branch of %2 — see %3").arg(name).arg(remote).arg(Words.commandsTitle)
        //: %1 is a remote, %2 the command log's own title.
        case "too-large":
            return qsTr("The push is larger than %1 accepts — see %2").arg(remote).arg(Words.commandsTitle)
        //: %1 is a remote, %2 the command log's own title.
        case "shallow":
            return qsTr("%1 does not take pushes from a shallow clone — see %2").arg(remote).arg(Words.commandsTitle)
        // The far side's git said its lock was taken: the words of `rename-locked` and the rest above.
        //: %1 is a remote, %2 the command log's own title.
        case "locked":
            return qsTr("Another git process seems to be running on %1 — see %2").arg(remote)
                .arg(Words.commandsTitle)
        //: %1 is a remote, %2 the command log's own title.
        default:
            return qsTr("%1 turned it down — see %2").arg(remote).arg(Words.commandsTitle)
        }
    }

    /// Why a rewrite was turned down — the one line both doors share: the row menu (`writeReportedWhy`) and the plan
    /// (`RepoPage.onRefusedPlan`), which reaches three of the five (デザイン規約 §答えの要らない報せ).
    ///
    /// Written in the words of what is on screen — never `rebase`, since nothing was run (デザイン規約 §用語(UI 文言)).
    /// `fact` is what core hands over besides (`WriteReport::fact`): the operation found standing, for `op-standing`.
    function rewriteRefusedWhy(kind, fact) {
        switch (kind) {
        case "across-merge":
            return qsTr("A merge sits in the history this would replay, and a replay drops merges. What came back would be flattened.")
        case "off-branch":
            return qsTr("This commit is not in the current branch's history. Switch to a branch that has it first.")
        case "fold-first":
            return qsTr("This is the first commit, so there is nothing before it to fold into.")
        case "unfetched-base":
            return qsTr("The commit below this one is not in this clone. Replaying from here would cut the branch off from the rest of its history.")
        case "drop-all":
            return qsTr("This is the last commit, and a branch cannot be left with no history at all.")
        // About right now: something outside this window moved between the press and git. One sentence of cause — a
        // longer line wraps and pushes history rows off the screen (デザイン規約 §答えの要らない報せ).
        case "tip-moved":
            return qsTr("The branch moved after this was worked out.")
        // Said as the greyed rows say it (`opDoing`), off core's reading at the refusal.
        //: %1 is what the badge says is going on: merging, rebasing, cherry-picking, reverting or bisecting.
        case "op-standing":
            return Words.opDoing(fact) === "" ? ""
                 : qsTr("You are still %1. Finish it or put it down first.").arg(Words.opDoing(fact))
        default: return ""
        }
    }

    /// The word of a report's second line that is a place to go — the command log, for the reports whose line sends
    /// the reader there (デザイン規約 §答えの要らない報せ) — and `""` for the rest. Its href is `commandsHref`. Read off
    /// the line itself, so a line that names the log is never left without the link.
    function reportPlace(kind) {
        return Words.writeReportedWhy(kind, "", "", "").indexOf(Words.commandsTitle) >= 0 ? Words.commandsTitle : ""
    }

    /// Whether a report's heading names a worktree — the name then wears the tree mark (`reportMarks`,
    /// デザイン規約 §ref の種別「名前の印」). One whose line alone names it is the page's to know
    /// (`RepoPage.showReport`): the yellow these share (`reportTone`) is not its.
    function reportNamesWorktree(kind) {
        return kind.startsWith("worktree-") || kind.startsWith("carried-")
    }

    /// Whether a rename git turned down leaves its box open holding the name, to try again: nothing moved, and the
    /// row the box stands on is still there (デザイン規約 §答えの要らない報せ「改名の箱は書き込みが着いてから閉じる」).
    function renameStillOpen(kind) {
        return kind === "rename" || kind === "rename-locked"
               || kind === "stash-rename" || kind === "stash-rename-locked"
    }

    /// The hairline of a report (`RepoPage.showReport`), read off its gesture (デザイン規約 §状態「何に当てるか」):
    /// `warning` for the kinds whose gesture goes on — the rename box still open, a half-done rename left standing, a
    /// stash entry that went in part way or with something to tell and is still listed — and `danger` for the rest. A
    /// worktree git would not remove is `warning` too (user decision — ask before changing): the worktree still stands,
    /// with what kept it there. So is one that was not made, or made with its hook failed: what stood in its way was
    /// there before the press, which the menus warn of. On the axis a worktree not made is `danger`'s, but the worktree
    /// reports keep to one yellow (user decision — ask before changing). So are another worktree's changes not applied:
    /// nothing was written, and they are still there to try again.
    function reportTone(kind) {
        return Words.renameStillOpen(kind) || kind === "half-rename" || kind === "rename-unfinished"
               || kind === "stash-half" || kind === "stash-left-out" || kind === "stash-kept"
               || kind === "stash-left-staged"
               || Words.reportNamesWorktree(kind) ? "warning" : "danger"
    }

    /// Whether a report says that nothing was done and nothing else: the same words again are the same news
    /// (`NoticeStack.folds`). The rest went part of the way, or landed with something to tell, and each time is its
    /// own: a half-done rename, a stash that went in short, a worktree left half there, its branch left, its hook
    /// failed.
    function reportDidNothing(kind) {
        return ["half-rename", "rename-unfinished", "stash-half", "stash-left-out", "stash-kept", "stash-left-staged",
                "stash-staged-unapplied", "worktree-half", "worktree-branch-left",
                "worktree-hook"].indexOf(kind) < 0
    }

    /// A merge or a rebase of a branch's or a remote branch's row that landed with the ref pointing to another commit
    /// than the row's (`SessionEvent::RowRefMoved`, `RepoPage.tellRowMoved`): it moved since the press. The words
    /// are a user decision — ask before changing.
    function rowMovedHeading(name) {
        //: %1 is the branch or remote branch a merge or a rebase was pressed on.
        return qsTr("%1 is on another commit now").arg(name)
    }
    /// The line under it says only what went wrong, no way on (user decision — ask before changing): the write took
    /// the row's commit, `row`, as the rows spell one, but the ref `name` had been updated.
    function rowMovedLine(rebase, row, name) {
        if (rebase)
            //: %1 is the commit the pressed row showed, %2 the branch or remote branch it was pressed on.
            return qsTr("The rebase went onto %1, but %2 had been updated.").arg(row).arg(name)
        //: %1 is the commit the pressed row showed, %2 the branch or remote branch it was pressed on.
        return qsTr("The merge took %1, but %2 had been updated.").arg(row).arg(name)
    }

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
    /// The report a landed move leaves where it wrote over commits written to the branch from outside after the
    /// question showed it — while it stood, or while the move was on its way (`SessionEvent::MoveRanOver`): what the
    /// branch lost beyond what the question showed (`losesCommits`), then where it is kept — the discard log's name its
    /// link. The words, the split into two lines and the link are a user decision — ask before changing.
    function branchRanOver(name, count) {
        //: %1 is a branch.
        return count === 1 ? qsTr("%1 lost %n more commit.", "", count).arg(name)
                           : qsTr("%1 lost %n more commits.", "", count).arg(name)
    }
    function ranOverKept(count) {
        //: %1 is the discard log's own title.
        return count === 1 ? qsTr("It is kept in %1.").arg(Words.discardsTitle)
                           : qsTr("They are kept in %1.").arg(Words.discardsTitle)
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
    /// translation that moves the name moves the seat (`reportMarks`).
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
    /// The names a report's heading says, each behind its mark (`NoticeBar.marks`): the remote's cloud, and `name`
    /// behind `nameMark` (empty for none). Seated by the heading's own sentence, so a translation moves the marks with
    /// the names (`marksOf`).
    /// A heading that names `files` names them as code (`fileMarks`).
    function reportMarks(kind, remote, name, nameMark, files, fact) {
        if (kind === "stash-kept")
            return Words.fileMarks(named => Words.writeReported(kind, remote, name, named), files || [])
        return Words.marksOf((r, n) => Words.writeReported(kind, r, n, files, fact),
                             [[remote, "remote"], [name, nameMark]])
    }
    /// The same for the line under it (`NoticeBar.detailMarks`), which may also name the branch `fact` is, or the
    /// report's `files`.
    function reportWhyMarks(kind, remote, name, fact, nameMark, files) {
        if (kind === "stash-left-out" || kind === "stash-work-in-the-way" || kind === "stash-deletion-untracked"
                || kind === "stash-left-staged" || kind === "stash-staged-unapplied" || kind === "stash-over-conflicts"
                || kind === "stash-over-ignored")
            return Words.fileMarks(named => Words.writeReportedWhy(kind, remote, name, fact, named), files || [])
        const factMark = kind === "worktree-branch-left" ? "branch" : ""
        return Words.marksOf((r, n, f) => Words.writeReportedWhy(kind, r, n, f, files),
                             [[remote, "remote"], [name, nameMark], [fact, factMark]])
    }
    /// How many of a report's files its sentence names (`WriteReport::files`); the rest it counts, the whole set
    /// standing where the files do. A few names read at a glance (デザイン規約 §長さ), and the bar pays by the name:
    /// each name set as code is measured a character at a time (`CardText.codeGrounds`), so a few hundred take the bar
    /// past the budget for an answer to a press (性能.md §予算).
    readonly property int filesNamed: 3
    /// The first of `files` a sentence names (`filesNamed`), as it names them: "a", "a and b", "a, b and c" — and
    /// where it counts more after them, the named ones only listed ("a, b, c").
    function fileList(files) {
        const named = files.slice(0, Words.filesNamed)
        if (files.length > Words.filesNamed || named.length < 2)
            return named.join(", ")
        const fill = [named.slice(0, -1).join(", "), named[named.length - 1]]
        // One pass: a second `.arg` would read a `%2` in a file name as its own.
        //: %1 lists file names but the last, %2 is the last one.
        return qsTr("%1 and %2").replace(/%([12])/g, (mark, at) => fill[Number(at) - 1])
    }
    /// How many of `files` a sentence counts after the ones it names (`fileList`).
    function filesCounted(files) {
        return Math.max(0, files.length - Words.filesNamed)
    }
    /// Where each file a sentence names stands in it, set as code behind the file's mark (`marksOf`; デザイン規約 §ref
    /// の種別「ファイルの名前の印」): `sentence` writes the line from the whole list of files, called with each named one
    /// stood in for in turn.
    function fileMarks(sentence, files) {
        const named = files.slice(0, Words.filesNamed)
        return Words.marksOf((...stood) => sentence(stood.concat(files.slice(named.length))),
                             named.map(file => [file, "file"]))
    }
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
    /// The heading of the bar a switch or move pressed while something under way holds it brings down
    /// (`RepoPage.pressHeld`) — turned down here, before git is run (デザイン規約 §答えの要らない報せ「断ったのがこちら自身
    /// なら」); `otherCommandRunning` says why under it.
    function notSwitched(name) {
        //: A press that moves to a branch or remote branch (a double-click, a switch row, a chip) turned down while
        //: another command runs; %1 is what was pressed.
        return qsTr("Did not switch to %1").arg(name)
    }
    /// The heading of the bar the rename gesture brings down where it opens no box — on a remote branch with no
    /// branch over there (`RepoPage.refuseRemoteRename`), on a worktree git keeps where it is
    /// (`RepoPage.refuseWorktreeRename`): no name was typed, so it says the rename cannot be done, not that one failed
    /// (user decision — ask before changing). Why is said under it (`menuWhy`, `worktreeRenameWhy`).
    function cannotRename(name) {
        //: The rename gesture (a spaced second click) on a remote branch that has no branch over there to rename, or
        //: on a worktree that is locked or whose folder is gone; %1 is the remote branch or the worktree's folder.
        return qsTr("%1 cannot be renamed").arg(name)
    }
    /// The heading of the bar a branch made off a remote branch brings down where git set no upstream for it
    /// (`RepoPage.tellNotTracking`): what did not happen, as a refusal's heading says it (`writeReported`). The
    /// remote branch and why are said under it (`menuWhy`).
    function upstreamNotSet(local) {
        //: A local branch made off a remote branch (by a double-click, switch or worktree add), whose upstream git
        //: could not set to that remote branch; %1 is the local branch.
        return qsTr("The upstream of %1 was not set").arg(local)
    }
    /// Whether a report's lines name a branch or a tag (`writeReported`, `writeReportedWhy`): the far side's
    /// refusals, the pushes, the renames, a delete held to what its row showed, a write held to the branch it was
    /// pressed on, a pull of a branch that tracks nothing.
    function reportNamesRef(kind) {
        return kind.startsWith("delete-") || kind.startsWith("update-")
               || ["pre-push", "outdated", "moved", "tag-elsewhere", "pre-push-delete", "moved-delete", "rename",
                   "rename-locked", "branch-moved", "branch-gone", "tag-moved", "tag-gone", "head-left",
                   "head-moved", "pull-untracked"].indexOf(kind) >= 0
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
