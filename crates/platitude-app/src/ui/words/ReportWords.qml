pragma Singleton

import QtQuick

// What the notice bar says where nothing is asked (デザイン規約 §答えの要らない報せ): the heading and the line under it —
// for a write core reports on, by the kind it answers with (`drain::report_word`), for one that failed, for a press
// turned down here —, their hairline, and the marks the names in them wear. What a question says is `Words`'.
QtObject {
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
        // So are those of a press that met another stop than the one it was made on, or one where there was none
        // (`pressOnStop`). A move says where it did not go, as any switch pressed for nothing says it — `name` is the
        // branch —, and the rest what a write held to HEAD says; a way out, whichever was pressed, that nothing was
        // done, as for a stash that is gone (`stash-gone`), to the operation its card showed (`fact`).
        const held = ReportWords.pressOnStop(kind)
        if (held !== null)
            return held.pressed === "" ? ReportWords.stopUntouched(fact)
                 : held.pressed === "move" ? ReportWords.notSwitched(name) : ReportWords.heldUndone(held.pressed)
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
            const list = ReportWords.fileList(listed)
            if (listed.length === 0)
                return qsTr("The stash conflicted")
            if (listed.length === 1)
                return qsTr("%1 has a conflict").arg(list)
            if (ReportWords.filesCounted(listed) === 0)
                //: %1 lists the conflicted files.
                return qsTr("%1 have conflicts").arg(list)
            //: %1 lists the first conflicted files; %n is how many more there are.
            return qsTr("%1 and %n more have conflicts", "", ReportWords.filesCounted(listed)).arg(list)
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
        case "rewrite-untracked": return ReportWords.historyNotRewritten
        // A write held to the HEAD its press saw (`session::HeadSeen`): which write it was, from what core says was
        // asked (`fact`). The report can come down after other presses were made — the write waited its turn —, so
        // the heading has to say which one it answers.
        case "head-left":
        case "head-moved": return ReportWords.heldUndone(fact)
        // A write turned down before git ran it, over files needing Git LFS where git cannot run it
        // (`ReportKind::NeedsLfs`), or over changes git would not copy (`CopyRefused`): which write it was, as a
        // write held to HEAD says it.
        case "needs-lfs":
        case "copy-refused": return ReportWords.heldUndone(fact)
        // A delete held to the commit its row showed the name on (`ReportKind::BranchMoved`), as a rename says its
        // name.
        //: %1 is a branch or a tag.
        case "branch-moved":
        case "tag-moved": return qsTr("%1 was not deleted").arg(name)
        // Not there at all by the delete's turn (`ReportKind::BranchGone`): no name is said to have been kept — the
        // line under it says the name is gone (user decision — ask before changing).
        case "branch-gone":
        case "tag-gone": return qsTr("Nothing was deleted")
        // Turned down before git ran: the heading any failure of the gesture has, the line says why.
        case "pull-untracked": return ReportWords.writeFailed("pull")
        case "restore-remote-taken":
        case "restore-worktree-gone": return ReportWords.writeFailed("restore")
        default: return qsTr("The commit was not made")
        }
    }
    /// The heading for a write held to where HEAD was, or to what operation stood, as it was pressed, and refused
    /// there: what did not happen, by what was asked (`session::writes::head::Asked`'s word, or `pressOnStop`'s). A
    /// squash, a drop and a reword share the row menu's word for them (`historyNotRewritten`); a commit says what every
    /// commit turned down says.
    function heldUndone(asked) {
        switch (asked) {
        case "merge": return qsTr("Nothing was merged")
        case "pull": return qsTr("Nothing was pulled")
        case "rebase": return qsTr("Nothing was rebased")
        case "cherry-pick": return qsTr("Nothing was cherry-picked")
        case "revert": return qsTr("Nothing was reverted")
        case "reset": return qsTr("Nothing was reset")
        case "stage": return qsTr("Nothing was staged")
        case "unstage": return qsTr("Nothing was unstaged")
        case "stash": return qsTr("Nothing was stashed")
        case "amend": return qsTr("The commit was not amended")
        case "squash":
        case "drop":
        case "reword": return ReportWords.historyNotRewritten
        default: return qsTr("The commit was not made")
        }
    }
    /// The kind of a press git would have act on a stopped operation, taken apart (`drain::report_word`): what was
    /// pressed (`StopPress`, empty for a way out) and what became of the stop it was made on, or that one stood where
    /// there was none (`ReportKind::StopMoved` / `StopEnded` / `WhileStanding`); null for any other kind.
    function pressOnStop(kind) {
        const presses = "move|commit|amend|reword|stage|unstage|stash|reset|merge|cherry-pick|revert|rebase|squash"
                        + "|drop|pull"
        const parts = new RegExp("^(?:(" + presses + ")-)?(stop-moved|stop-ended|standing)$").exec(kind)
        return parts === null ? null : { "pressed": parts[1] || "", "became": parts[2] }
    }
    /// The line under such a press's heading, by what became of the stop: the rebase on another commit than the one the
    /// press was made on; the operation over, in git's own word for one standing (`no cherry-pick or revert in
    /// progress`); or the one found standing, in the words a rewrite that found one says it in. `op` is that operation
    /// (`WriteReport::fact`).
    function stopNow(became, op) {
        if (became === "standing")
            return ReportWords.rewriteRefusedWhy("op-standing", op)
        if (became === "stop-moved")
            return qsTr("The rebase is on another commit now.")
        switch (op) {
        case "merge": return qsTr("The merge is no longer in progress.")
        case "cherry-pick": return qsTr("The cherry-pick is no longer in progress.")
        case "revert": return qsTr("The revert is no longer in progress.")
        default: return qsTr("The rebase is no longer in progress.")
        }
    }
    /// The heading for a way out of a stopped operation that did nothing: the operation the press was made on, by the
    /// verb git knows it by (`WriteReport::fact`), named as `rowMovedLine` names one.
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

    /// The heading of the report a pressed write gives where it failed in a way no report names
    /// (`RepoPage.tellFailure`): which write failed (user decision 2026-12-07 — ask before changing), from `op`, the
    /// word core answers it under (an answer's `op`). In `Words.opStarted`'s form — what was being done, then what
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
    /// under (`SessionEvent::OpFailed`), in `writeFailed`'s form. The reads the window keeps up on its own — the
    /// status, the refs, the listings, the graph — share one: what broke is the repository, not a thing somebody asked
    /// for.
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
        default: return ReportWords.historyNotRewritten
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
            return ReportWords.remoteRefusedWhy(kind, remote, name)
        const held = ReportWords.pressOnStop(kind)
        if (held !== null)
            return ReportWords.stopNow(held.became, fact)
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
        // rewrite put back. Which hook is not said: what a hook writes is up to its author.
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
            const list = ReportWords.fileList(listed)
            if (listed.length === 1)
                return qsTr("%1 has a conflict — resolve it first.").arg(list)
            if (ReportWords.filesCounted(listed) === 0)
                //: %1 lists the files.
                return qsTr("%1 have conflicts — resolve them first.").arg(list)
            //: %1 lists the first files; %n is how many more there are.
            return qsTr("%1 and %n more have conflicts — resolve them first.", "", ReportWords.filesCounted(listed))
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
            const list = ReportWords.fileList(listed)
            if (listed.length === 1)
                return qsTr("%1 is ignored, so a file there could be overwritten.").arg(list)
            if (ReportWords.filesCounted(listed) === 0)
                //: %1 lists the files.
                return qsTr("%1 are ignored, so files there could be overwritten.").arg(list)
            //: %1 lists the first files; %n is how many more there are.
            return qsTr("%1 and %n more are ignored, so files there could be overwritten.", "",
                        ReportWords.filesCounted(listed)).arg(list)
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
        // Locked after the menu opened. Not the lock's reason: that is its owner's own words
        // (`worktree lock --reason`), which this line never carries (デザイン規約 §答えの要らない報せ) — the row's tip
        // says them before the press, and git's sentence with them is in the log.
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
            const list = ReportWords.fileList(listed)
            if (listed.length === 1)
                return qsTr("%1 already exists and was not overwritten.").arg(list)
            if (ReportWords.filesCounted(listed) === 0)
                //: %1 lists the files.
                return qsTr("%1 already exist and were not overwritten.").arg(list)
            //: %1 lists the first files; %n is how many more there are.
            return qsTr("%1 and %n more already exist and were not overwritten.", "", ReportWords.filesCounted(listed))
                .arg(list)
        }
        // The files whose work the apply was turned down over (`ReportKind::StashWorkInTheWay`): staged in part or
        // added with intent, which git turns it down over, or holding work it would conflict with, deleted where it
        // would write, or standing where its merge writes a new file, which turn it down before git runs — each gone
        // once committed (user decision on the conflicts: nothing is applied over them — ask before changing). None
        // where git's reason was another.
        case "stash-work-in-the-way": {
            const list = ReportWords.fileList(listed)
            if (listed.length === 0)
                return qsTr("Uncommitted changes would be overwritten — commit those changes first.")
            if (ReportWords.filesCounted(listed) === 0)
                //: %1 lists the files.
                return qsTr("Uncommitted changes in %1 would be overwritten — commit those changes first.").arg(list)
            //: %1 lists the first files; %n is how many more there are.
            return qsTr("Uncommitted changes in %1 and %n more would be overwritten — commit those changes first.", "",
                        ReportWords.filesCounted(listed)).arg(list)
        }
        // What became of the entry, under the heading's conflicts.
        case "stash-kept":
            return qsTr("The stash was kept.")
        // The files whose work was staged to let the entry in, the first few named (`fileList`), and where git said
        // why it would not unstage them (user decision — ask before changing). The names go in last: a `%2` in one
        // stays as it is.
        case "stash-left-staged":
        case "stash-staged-unapplied": {
            const list = ReportWords.fileList(listed)
            if (listed.length === 1)
                //: %1 is the command log's own title, %2 the file.
                return qsTr("%2 was staged to apply the stash and could not be unstaged — see %1")
                    .arg(Words.commandsTitle).arg(list)
            if (ReportWords.filesCounted(listed) === 0)
                //: %1 is the command log's own title, %2 lists the files.
                return qsTr("%2 were staged to apply the stash and could not be unstaged — see %1")
                    .arg(Words.commandsTitle).arg(list)
            //: %1 is the command log's own title, %2 lists the first files; %n is how many more there are.
            return qsTr("%2 and %n more were staged to apply the stash and could not be unstaged — see %1", "",
                        ReportWords.filesCounted(listed)).arg(Words.commandsTitle).arg(list)
        }
        // Files staged for deletion that stand untracked as well (`git rm --cached`): taking them in would take the
        // deletion back, so nothing was stashed. The first few named (`fileList`), and the way on (user decision —
        // ask before changing).
        case "stash-deletion-untracked": {
            const list = ReportWords.fileList(listed)
            if (listed.length === 1)
                return qsTr("%1 is staged for deletion and also untracked — commit or unstage the deletion first.")
                    .arg(list)
            if (ReportWords.filesCounted(listed) === 0)
                //: %1 lists the files.
                return qsTr("%1 are staged for deletion and also untracked — commit or unstage the deletions first.")
                    .arg(list)
            //: %1 lists the first files; %n is how many more there are.
            return qsTr("%1 and %n more are staged for deletion and also untracked — commit or unstage the deletions first.",
                        "", ReportWords.filesCounted(listed)).arg(list)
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
        // says what was in the way, as the row's tip did before the press (`Words.worktreePlaceTaken`).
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
        default: return ReportWords.rewriteRefusedWhy(kind, fact)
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
        // Said as the greyed rows say it (`Words.opDoing`), off core's reading at the refusal.
        //: %1 is what the badge says is going on: merging, rebasing, cherry-picking, reverting or bisecting.
        case "op-standing":
            return Words.opDoing(fact) === "" ? ""
                 : qsTr("You are still %1. Finish it or put it down first.").arg(Words.opDoing(fact))
        default: return ""
        }
    }

    /// The word of a report's second line that is a place to go — the command log, for the reports whose line sends
    /// the reader there (デザイン規約 §答えの要らない報せ) — and `""` for the rest. Its href is `Words.commandsHref`. Read off
    /// the line itself, so a line that names the log is never left without the link.
    function reportPlace(kind) {
        return ReportWords.writeReportedWhy(kind, "", "", "").indexOf(Words.commandsTitle) >= 0
               ? Words.commandsTitle : ""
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
        return ReportWords.renameStillOpen(kind) || kind === "half-rename" || kind === "rename-unfinished"
               || kind === "stash-half" || kind === "stash-left-out" || kind === "stash-kept"
               || kind === "stash-left-staged"
               || ReportWords.reportNamesWorktree(kind) ? "warning" : "danger"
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
    /// The report a landed move leaves where it wrote over commits written to the branch from outside after the
    /// question showed it — while it stood, or while the move was on its way (`SessionEvent::MoveRanOver`): what the
    /// branch lost beyond what the question showed (`Words.losesCommits`), then where it is kept — the discard log's
    /// name its link. The words, the split into two lines and the link are a user decision — ask before changing.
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
    /// The names a report's heading says, each behind its mark (`NoticeBar.marks`): the remote's cloud, and `name`
    /// behind `nameMark` (empty for none). Seated by the heading's own sentence, so a translation moves the marks with
    /// the names (`Words.marksOf`).
    /// A heading that names `files` names them as code (`fileMarks`).
    function reportMarks(kind, remote, name, nameMark, files, fact) {
        if (kind === "stash-kept")
            return ReportWords.fileMarks(named => ReportWords.writeReported(kind, remote, name, named), files || [])
        return Words.marksOf((r, n) => ReportWords.writeReported(kind, r, n, files, fact),
                             [[remote, "remote"], [name, nameMark]])
    }
    /// The same for the line under it (`NoticeBar.detailMarks`), which may also name the branch `fact` is, or the
    /// report's `files`.
    function reportWhyMarks(kind, remote, name, fact, nameMark, files) {
        if (kind === "stash-left-out" || kind === "stash-work-in-the-way" || kind === "stash-deletion-untracked"
                || kind === "stash-left-staged" || kind === "stash-staged-unapplied" || kind === "stash-over-conflicts"
                || kind === "stash-over-ignored")
            return ReportWords.fileMarks(named => ReportWords.writeReportedWhy(kind, remote, name, fact, named),
                                         files || [])
        const factMark = kind === "worktree-branch-left" ? "branch" : ""
        return Words.marksOf((r, n, f) => ReportWords.writeReportedWhy(kind, r, n, f, files),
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
        const named = files.slice(0, ReportWords.filesNamed)
        if (files.length > ReportWords.filesNamed || named.length < 2)
            return named.join(", ")
        const fill = [named.slice(0, -1).join(", "), named[named.length - 1]]
        // One pass: a second `.arg` would read a `%2` in a file name as its own.
        //: %1 lists file names but the last, %2 is the last one.
        return qsTr("%1 and %2").replace(/%([12])/g, (mark, at) => fill[Number(at) - 1])
    }
    /// How many of `files` a sentence counts after the ones it names (`fileList`).
    function filesCounted(files) {
        return Math.max(0, files.length - ReportWords.filesNamed)
    }
    /// Where each file a sentence names stands in it, set as code behind the file's mark (`Words.marksOf`; デザイン規約 §ref
    /// の種別「ファイルの名前の印」): `sentence` writes the line from the whole list of files, called with each named one
    /// stood in for in turn.
    function fileMarks(sentence, files) {
        const named = files.slice(0, ReportWords.filesNamed)
        return Words.marksOf((...stood) => sentence(stood.concat(files.slice(named.length))),
                             named.map(file => [file, "file"]))
    }
    /// The heading of the bar a switch or move turned down here, before git is run, brings down (デザイン規約
    /// §答えの要らない報せ「断ったのがこちら自身なら」): pressed while something under way holds it
    /// (`RepoPage.pressHeld`, `Words.otherCommandRunning` under it), or its turn come on another stop than its question
    /// showed (`writeReported`).
    function notSwitched(name) {
        //: A press that moves to a branch or remote branch (a double-click, a switch row, a chip) turned down while
        //: another command runs, or over a stopped operation that is not the one it was asked about; %1 is what was
        //: pressed, or the branch it was to land on.
        return qsTr("Did not switch to %1").arg(name)
    }
    /// The heading of the bar the rename gesture brings down where it opens no box — on a remote branch with no
    /// branch over there (`RepoPage.refuseRemoteRename`), on a worktree git keeps where it is
    /// (`RepoPage.refuseWorktreeRename`): no name was typed, so it says the rename cannot be done, not that one failed
    /// (user decision — ask before changing). Why is said under it (`Words.menuWhy`, `Words.worktreeRenameWhy`).
    function cannotRename(name) {
        //: The rename gesture (a spaced second click) on a remote branch that has no branch over there to rename, or
        //: on a worktree that is locked, whose folder is gone, or that git no longer takes for a worktree; %1 is the
        //: remote branch or the worktree's folder.
        return qsTr("%1 cannot be renamed").arg(name)
    }
    /// The heading of the bar a branch made off a remote branch brings down where git set no upstream for it
    /// (`RepoPage.tellNotTracking`): what did not happen, as a refusal's heading says it (`writeReported`). The
    /// remote branch and why are said under it (`Words.menuWhy`).
    function upstreamNotSet(local) {
        //: A local branch made off a remote branch (by a double-click, switch or worktree add), whose upstream git
        //: could not set to that remote branch; %1 is the local branch.
        return qsTr("The upstream of %1 was not set").arg(local)
    }
    /// Whether a report's lines name a branch or a tag (`writeReported`, `writeReportedWhy`): the far side's
    /// refusals, the pushes, the renames, a delete held to what its row showed, a write held to the branch it was
    /// pressed on, a pull of a branch that tracks nothing, a move held to the stop it leaves.
    function reportNamesRef(kind) {
        return kind.startsWith("delete-") || kind.startsWith("update-")
               || ["pre-push", "outdated", "moved", "tag-elsewhere", "pre-push-delete", "moved-delete", "rename",
                   "rename-locked", "branch-moved", "branch-gone", "tag-moved", "tag-gone", "head-left",
                   "head-moved", "pull-untracked", "move-stop-moved", "move-stop-ended",
                   "move-standing"].indexOf(kind) >= 0
    }
}
