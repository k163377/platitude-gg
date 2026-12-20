pragma ComponentBehavior: Bound

import QtQuick
// For `Harness` (the argument-conditioned exceptions below): without this import the first verb to reach one of
// them dies on a ReferenceError inside the completion lookup.
import platitude
import platitude.ui

/// Which verbs write, which hand their completion to somebody else, and which are owed the status behind their
/// write — the three questions `AutoActDriver.prepareCompletion` asks before a verb runs.
///
/// Kept apart from the verbs because it is read the other way round: one list every verb has to be found in.
QtObject {
    id: policy

    function isWriteAct(act) {
        return ["publish", "publish-taken", "publish-tip", "publish-add", "publish-go", "publish-enter",
                "publish-new-go", "commit", "commit-refused", "notice-over-diff",
                "stale-part", "amend", "amend-reset-author",
                "stash", "stash-lands", "stash-file", "stage-many-go",
                "discard-many-go", "take-side-ours", "take-side-theirs",
                "open-mergetool", "discard-file-go", "delete-file-go",
                "discard-staged-go", "switch", "switch-remote", "nav-dbl",
                "rename-branch", "rename-tag", "rename-stash", "rename-taken",
                "replace-remote-go", "rename-local-upstream", "rename-local-upstream-go",
                "rename-local-upstream-tip", "rename-tag-remote", "rename-tag-remote-go", "rename-tag-remote-tip",
                "delete-branch",
                "delete-branch-go", "delete-tag-go", "delete-stash-go",
                "delete-remote-go", "remote-refused", "delete-force", "delete-branch-refused",
                "delete-upstream-go", "delete-both-go", "remove-remote",
                "delete-branch-chip", "delete-stood-down",
                "set-upstream-go", "set-upstream-enter", "publish-upstream",
                "delete-stash-row", "stash-apply-row", "stash-pop-row", "carried-apply", "carried-apply-refused",
                "branch-at-tag", "dbl-local", "dbl-remote", "ref-list-pick", "graph-rename", "commit-branch-go",
                "move-branch",
                "name-branch", "squash", "reword", "cherry-pick", "reset-soft",
                "fold-first-commit", "drop-last-commit",
                "reset-mixed", "reset-hard", "drop-commit-go", "merge-branch",
                "pull-go", "pull-ahead", "pull-branch-go",
                "merge-stops", "cherry-pick-stops", "revert-stops", "rebase-stops", "drop-stops",
                "wip-landing-stopped",
                "rebase-plan-run", "rebase-edit-stop", "rebase-edit-stop-out",
                "rebase-onto", "revert-commit", "op-exit-go", "op-exit-lands", "stage-hunk",
                "stage-line", "keep-place", "code-shrink", "discard-hunk-go", "line-back", "diff-follow",
                "line-run", "hunk-run",
                "stage-all", "unstage-all", "resolve-all", "stage-ahead", "stage-held", "stage-held-amend",
                "stage-refused", "diff-walk",
                "push", "push-outdated", "tag-refused", "push-branch-go", "unset-upstream-go",
                "force-push", "push-retry", "fetch", "fetch-ref-list",
                "commands", "commands-select", "commands-copy", "commands-sweep", "commands-word",
                "commands-fail", "commands-clear",
                "fetch-recover", "fetch-recover-held",
                "fetch-fail", "fetch-resume"].indexOf(act) >= 0
            // A double-click on a tag only opens the box for a name (デザイン規約 §左メニューの所作); held at the
            // write barrier, the run waits out the watchdog.
            && !(act === "nav-dbl" && Harness.autoActArg.startsWith("tag:"))
            // Bare, this only opens the menu's hold row; only `go` writes (same wait as above).
            && !(act === "delete-stash-row" && Harness.autoActArg !== "go")
    }

    /// Whether this verb's picture is of the page the status behind its write leaves — the later of the two
    /// pages a write reaches.
    ///
    /// **Which of the two a run reaches is the machine's to decide.** core answers a write before it publishes the
    /// status that write invalidated (`session::write::run_write`), so at the answer the worktree row the write
    /// takes away still stands. Both moments settle (`PageSettled`), so the census walked from one names
    /// `WipTallyRow` and from the other `FileRowDelegate` — a generated file moving under an untouched tree, and a
    /// gate that refuses to stamp for it.
    ///
    /// **Only where the status is owed**: a fetch that brought nothing down stops without one (`AfterWrite::Refs`),
    /// so a verb named here whose write ends that way waits out the watchdog. The wait is
    /// `AutoActDriver.owedStatusLanded`.
    function owesStatus(act) {
        return ["commit", "amend", "op-exit-go"].indexOf(act) >= 0
    }

    /// Whether the page hands this verb's completion to somebody else (its own sampler, or the window).
    ///
    /// **A page verb that completes from a sampler of its own goes in here** (or says so from its `run()`,
    /// `AutoActDriver.deferCompletion`): left out, the page would complete the run as the dispatch ends, and the shot
    /// run ahead of the verb — a picture of nothing —, so the dispatch that finds the sampler going ends the run on a
    /// breach (`AutoActDriver.dispatchFinished`). It cannot find a sampler started later, and a verb of `isWriteAct`'s
    /// is the write barrier's to complete, which asks nothing of the kind. That run fails where the verb has a judged
    /// row (`xtask::verify::verbs`: a row reads the completion's own report or a picture's line, and the sampler's
    /// report comes after as neither), and where, before the app quits, the sampler completes too
    /// (`CompletionRoute.finishFrom`) or goes on past the completion — a stage, a generation, a witness
    /// (`xtask::verify::stages`). With no row and a sampler still waiting by then it is green, so a pass is no proof
    /// the entry is there.
    ///
    /// **So does every verb the window answers** but `perf`, which the page never dispatches — held by
    /// `cargo xtask verbs`. The page dispatches the window's verbs too: it completes one itself where a family of its
    /// own also takes it (`worktree-add`) or `isWriteAct` names it (the write barrier), and leaves the rest alone only
    /// because no family knows them — the line a misspelling gets (`auto_act unknown=`, `AutoActDriver.runAutoAct`),
    /// which stops being the answer once the verb joins a family or the write list.
    function defersCompletion(act) {
        return ["publish", "publish-taken", "publish-tip", "publish-remotes", "publish-add",
                "publish-go", "publish-enter", "publish-new-go", "publish-dismiss",
                "amend-reset-author", "amend-author",
                "eol-commit", "eol-hover", "commit-face", "op-exit", "amend-row", "amend-tip",
                "edit-message-refused", "amend-again",
                "stage-hunk", "stage-line", "discard-hunk", "discard-hunk-go",
                "diff-file", "conflict-sides", "diff-tick", "line-tools", "hunk-tools",
                "diff-select", "diff-copy", "diff-menu", "diff-path-card", "diff-copy-removed", "diff-word",
                "diff-sweep",
                "diff-band-sweep", "diff-bar", "diff-blank", "diff-escape", "gap-up", "gap-down", "gap-hover",
                "diff-split", "split-tools", "split-copy",
                "diff-find", "diff-find-step", "diff-find-lines", "diff-find-options", "diff-find-split",
                "diff-find-drop", "diff-find-keep", "diff-find-close", "diff-find-seed", "diff-find-long",
                "preview", "preview-unstaged", "preview-staged", "preview-close",
                // The write barrier is behind these: the stops land on the worktree's own row once a status after
                // the write is in and a graph pass has put the row there, and `merge-commit` has to read the commit
                // it just made.
                "merge-stops", "cherry-pick-stops", "revert-stops", "rebase-stops", "drop-stops",
                "wip-landing-stopped",
                "merge-commit",
                // Framed with the commit still out (or once it has landed), the menu raised under it.
                "menu-wait",
                // Framed with git's answer in and the reading behind it held by a silent walk.
                "walk-silent",
                // Framed once the commit its hook held has landed, the boxes read there.
                "commit-typing",
                // Framed once the change made outside has been read and the menu up stands on it.
                "menu-follow",
                // The menu goes up once the answer that dresses its drop row is in (`AutoActHistoryVerbs.dropTimer`):
                // the bare one ends on it, the pressing one behind the write barrier it starts after the press.
                "drop-commit", "drop-commit-go",
                // Pressed past the dispatch once the menu is live, the barrier armed by the press
                // (`AutoActPublishVerbs.removeRemoteTimer`).
                "remove-remote",
                "code-send", "code-grow", "code-shrink", "code-swap",
                "line-back", "diff-follow", "line-run", "hunk-run",
                "stage-all", "unstage-all", "resolve-all",
                // Pictured once the status after the press is drawn, with the press held and the tip up, or behind
                // the bar the refusal brings down (`AutoActFileRowVerbs.stageAheadTimer`).
                "stage-ahead", "stage-held", "stage-held-amend", "stage-refused",
                // Pictured where the open diff lands once the last press's status is drawn
                // (`AutoActFileRowVerbs.walkTimer`).
                "diff-walk",
                // The log filled band by band before it is read (`AutoActCommandsVerbs.commandsFillTimer`).
                "commands",
                // The write answers before the listing that lets the stood-in rows go is asked for; the write
                // barrier would call the middle of the operation its end.
                "delete-stood-down",
                "keep-place", "colour-place", "delete-branch-go", "nav-fold",
                "nav-peek", "nav-unfold", "nav-peek-rename", "nav-peek-away",
                "nav-peek-into", "nav-peek-out", "nav-peek-shut", "nav-peek-again", "nav-close", "menu-peek",
                "eol-gone", "eol-walk", "eol-stay", "card-rewrite", "card-latch",
                "peek-hold", "menu-block", "author-swap", "list-reread", "eol-change", "wip-reread", "tip-slide",
                "nav-reread", "recover-reread", "diff-reread", "stash-reread", "box-reread",
                "nav-filter", "nav-tip", "nav-jump", "nav-open", "nav-open-foot", "nav-open-then", "nav-open-held",
                "nav-drag-open", "nav-peek-open", "nav-open-tip", "nav-open-tag", "nav-follow", "nav-follow-lit",
                "nav-reclick", "nav-reclick-away", "nav-reclick-elsewhere", "nav-rename-far",
                // Framed in their own sampler once the fold, the pick's walk, the card, the restore or the Escape they
                // may ask for has landed (`AutoActRecoverVerbs`).
                "recover", "recover-open", "recover-escape",
                // Scrolled in its own sampler a layout pass after the dispatch; the render barrier would photograph
                // the list where it opened.
                "nav-pin-edge",
                // The fold is clicked in its own sampler and the seat comes out a layout pass later; the render
                // barrier would photograph the list with every row still in it.
                "nav-pin-seat",
                // The replay has to be under way before the doors can be tried; the render barrier would photograph
                // the panes before any of it.
                "doors-held",
                "nav-branch-box", "nav-rename-box", "nav-tag-box",
                // All five end in the rail sampler; the render barrier would photograph the pane before the fold.
                "diff-fold", "diff-unfold", "diff-fold-by-hand", "diff-fold-by-rename",
                "diff-keep-folded",
                // The write barrier is behind this one: the row it makes is put in the sidebar by the read that
                // follows the write, and the write answers first.
                "create-tag",
                // Their landing is the branch on the asked-for commit **and** the tree the mode left, published
                // together after the answer (`session::write::run_write`) — at the write barrier `--hard` is
                // photographed on the tree before the reset wrote over it.
                "reset-soft", "reset-mixed", "reset-hard",
                // The tag verbs wait for the readings that decide the menu's rows, and the pressing ones press from
                // there — so the barrier is behind the wait.
                "tag-menu", "push-tag", "delete-remote-tag", "delete-tag-both", "tag-refused",
                "tag-chip-menu", "tag-line-menu",
                // The menu goes up once nothing is out, and the press goes from there; what ends them is the question
                // the row raised, or the branch's row read level after git's answer (`AutoActBranchPushVerbs`).
                "push-branch-menu", "push-branch-ask", "push-branch-go",
                // The same for the row that takes an upstream off: it ends on the card read, or on the branch's row
                // read with no upstream after the write's answer (`AutoActSwitchVerbs`).
                "unset-upstream", "unset-upstream-go",
                // The menu and its WORKTREE card open from a sampler once the row is laid out; the pressing ones click
                // from there and wait for the list the worktree leaves, or for the bar git's refusal comes down in.
                "worktree-menu", "worktree-remove", "worktree-remove-refused", "worktree-graph", "worktree-held",
                // The same for the rows that make a worktree (`AutoActWorktreeVerbs`); the two that land stand the tab
                // in the new worktree, which the window reads (`WindowTabActs`).
                "worktree-add-menu", "worktree-box", "worktree-new-refused", "worktree-add", "worktree-new",
                // The rename's gesture runs in its sampler, and stops at the box or the reason, or waits for the listing that
                // names the new folder.
                "worktree-rename-box", "worktree-rename",
                "nav-add-remote", "push-default", "push-target", "push-hover", "remote-menu", "remote-url",
                "publish-remotes-marked", "nav-eye", "nav-eye-hover", "nav-eye-menu",
                "remote-refused", "chip-menu", "chip-menu-current",
                // The menu read once git has answered the delete: the write barrier would end the run on the answer.
                "delete-branch", "delete-branch-refused", "delete-branch-chip",
                // The card has to be up before the row it came for can be read; the second waits for the line under
                // the pointer as well, and so does the third, a card in where its row is in one.
                "pull-menu", "pull-blocked", "greyed-tip",
                // The file menu up, then its greyed `stash` row's line under the pointer (`AutoActFileRowVerbs`).
                "stash-blocked-tip",
                // These end on the editor's own answer and the status it asks for (`RepoPage.commitAnswered`);
                // `commit`'s press is made once its staging is through (`AutoActWipVerbs.commitAfterStage`).
                "commit", "amend",
                // The bar these wait for comes down after the write's own answer.
                "commit-refused", "notice-over-diff", "push-outdated", "stale-part",
                "fold-first-commit", "drop-last-commit",
                // The same bar with nothing written: the preview turns the plan down before it opens.
                "plan-off-branch",
                // Dress only: nothing is written, and the bar is raised through the page's own door.
                "report-tone", "rename-tag-box", "rename-branch-box",
                // Photographs the box still standing after git's answer, with the bar that answer brings down.
                "rename-taken",
                "delete-blocked-tip", "switch-stopped", "switch-lands",
                // The bar a branch made but tracking nothing brings down comes with the write's answer, and the landing
                // after it.
                "switch-remote",
                // The second press is turned away before any write, so the subject is past the first one's answer.
                "switch-remote-twice",
                // Stops at its question, so the ask bar settling is the completion.
                "replace-remote", "replace-remote-tip", "set-upstream", "set-upstream-list",
                // A write does come, but the subject is the question its answer raises,
                // so the bar settling is the completion.
                "rename-local-upstream", "rename-local-upstream-go", "rename-local-upstream-tip",
                // The tag's own pair, one wait longer: a remote's `refs/tags/` has no local record, so that reading
                // has to be in before the rename that raises the question is made.
                "rename-tag-remote", "rename-tag-remote-go", "rename-tag-remote-tip",
                // The write barrier is behind these two: the question is answered from the timer, after it.
                "set-upstream-go", "set-upstream-enter",
                // And behind this one twice over: the run is about the press made once the status behind the
                // upstream's write has been read back.
                "publish-upstream",
                "move-ask", "ask-sweep", "switch-conflicted", "switch-held", "switch-mark",
                // A report and a question, complete on the sampler's own reading: the question raised behind the
                // report writes nothing and ends once both bars stop moving; `:answered` presses it through, the write
                // barrier armed by the press, and ends past the move's write and its landing.
                "ask-over-notice",
                // Nothing written: the move's question waits behind a box or a question, complete once it stands.
                "question-waits",
                // The write barrier is behind these: the commands that clear the way and the
                // move they carry only start once the question standing in the graph has been answered.
                "switch-stopped-go", "switch-conflicted-go", "delete-branch-early", "delete-branch-early-far",
                // The way cleared under the question by a write pressed from its own sampler, which reads the bar past
                // that write and the landing it brings.
                "switch-cleared",
                // The reading turned under the question from outside, and the pill pressed on it: the move it sends is
                // read past its write, on the sampler's own reading.
                "switch-remote-turned",
                // Ends on its own sampler: the row off the list, the write behind it settled, the rows held away.
                "delete-gone",
                // The list must be up before a row is pressed, and the menu before the report; one sampler owns it all.
                "list-menu",
                "ref-list", "ref-list-card", "ref-list-lit", "ref-list-choose",
                "ref-list-follow", "ref-list-follow-lit", "ref-list-held", "worktree-branch", "worktree-branch-cleared",
                "worktree-branch-branched", "worktree-branch-gone", "worktree-branch-go", "worktree-branch-stopped",
                "worktree-branch-spent",
                "commit-branch", "commit-branch-refused", "row-part", "ref-list-leave", "graph-reclick",
                "graph-head-list",
                "graph-reclick-list",
                "graph-reclick-scrolled", "graph-reclick-across", "graph-reclick-mark",
                "graph-reclick-still", "graph-reclick-lanes", "graph-reclick-elsewhere", "graph-rename-fit",
                "rename-box-out",
                // The presses go in one per tick and the rows draw the choice a tick behind the last, so the
                // sampler that watches the highlight settle owns the whole of it.
                "graph-choose", "graph-choose-range",
                // And the ones that go on into the list the choice puts up.
                "graph-choose-said", "graph-choose-sweep", "graph-choose-diff", "graph-choose-dbl",
                "graph-choose-drop", "graph-choose-show", "graph-choose-show-diff",
                // A fetch through, the choice, and the commit's file read, before the card they open
                // (`AutoActGithubVerbs`).
                "github-card", "github-choice", "diff-github", "github-ref", "github-remote", "github-file",
                "commit-path-card",
                "signature", "signature-tip", "stash-tip", "path-tip", "tip-copy", "tip-sweep",
                "row-card", "card-sweep", "menu-hover", "menu-list",
                // The card opens after a rest, so the return waits until the sampler has seen it come up.
                "row-card-return",
                // One sampler's walk: the card must hold a cut message before the note can be pressed, and what the
                // press asks for arrives after it — a render barrier would photograph the commit open before.
                "card-message", "card-message-esc",
                // The same first beat, then the paint: the colours are read off the note, which has nothing to say
                // until the card has laid it out.
                "card-note-lit",
                "author-card", "author-card-open", "co-authors", "co-authors-open", "date-tip",
                "details-grow", "details-grow-squeeze", "wip-grow", "wip-grow-squeeze",
                "details-fit", "details-align", "details-parents", "details-parents-card", "details-parents-go",
                "details-select", "details-select-away", "details-sweep", "details-hand", "field-menu", "key-menu",
                "amp-key",
                "hash-tip", "hash-tip-counting",
                "corner", "graph-step", "graph-step-edge", "graph-step-far",
                "graph-step-named", "graph-step-dirty", "graph-step-diff", "graph-step-hold",
                "diff-step",
                "diff-step-edge", "changes-step", "changes-step-edge", "wip-step",
                "changes-shut", "wip-shut",
                "wip-embedded",
                "changes-fold", "changes-unfold",
                "graph-bar", "graph-bar-away", "graph-node-reveal",
                "pane-bar", "pane-bar-away", "bar-arrow", "bar-track",
                "text-bar", "text-bar-away", "middle-scroll", "middle-scroll-exit",
                // The surface is put up and filled on the sampler's own ticks; a render barrier would photograph it
                // before the press.
                "middle-hand",
                "graph-tail", "graph-tail-more",
                "graph-head", "graph-head-below", "graph-head-back",
                "graph-head-go", "graph-head-lit", "wip-lanes", "graph-divider", "divider-double",
                // Three arrivals behind the press, each from a different tree: the worktree's row, its file list, and
                // one of its files. `carried-stand` waits out the first two and the rows built from them.
                "carried-read", "carried-stand",
                // The same arrivals, and the menu on the open file's diff behind them.
                "carried-path-card",
                // The first two arrivals, and behind them the landing a worktree taken away outside leaves.
                "carried-gone",
                // The row's menu has to be up before it is read or pressed; the apply waits out the tree read behind
                // its write, the refusal the bar its answer brings down (`barrierNotice`).
                "carried-menu", "carried-apply", "carried-apply-refused",
                // The bar comes down before its place word can be pressed, and the panel it raises is built after.
                "notice-link",
                // The bar is up before it is read, and the next notice down before the count is.
                "notice-stack",
                "divider-refuse", "commands-fail-shut", "commands-escape",
                "commands-select", "commands-copy", "commands-sweep", "commands-word",
                "cherry-pick", "merge-branch", "revert-commit", "reword", "edit-message",
                // Pressed off the card once nothing else runs; the tip it lands on is waited out behind the write
                // barrier. `pull-ahead` is answered without moving anything — it waits for the panel it opens to
                // show the row git wrote. `pull-branch-go` lands on no tip of this worktree's: it waits for the branch
                // to read level with its upstream.
                "pull-go", "pull-ahead", "pull-branch-go",
                "edit-message-leave", "edit-message-focus", "edit-message-away",
                // All four end in their own samplers: the plan arrives through the feed, and the three that run wait
                // out the write's own landing (the gone row / the edit marker) behind the write barrier. The last
                // also waits out where putting the stop down leaves the reader, which the continuation's answer
                // comes too early to say (`AutoActDriver.awaitOpExitLanding`).
                "rebase-plan", "rebase-plan-run", "rebase-edit-stop", "rebase-edit-stop-out",
                // The reorder finishes inside the overview's sampler: one turn once the plan stands, nothing written.
                // The verb menu the same way, raised once the plan stands.
                "plan-fold-carry", "plan-menu",
                // Escape on that same face: what it does to the plan is read once the rows are there.
                "plan-escape", "plan-escape-held",
                // A merge started outside once the plan stands, and the bar that puts the plan away (`barrierNotice`).
                "plan-standing",
                // Each finished by the sampler that latched its edge. `replay-running` photographs the middle of the
                // write — held at the write barrier it would wait for the thing that takes its picture away.
                "plan-loading", "replay-running",
                // One sampler: the plan arrives through the feed and each step is entered off the state the one
                // before asked for — the last waits out a rev-list only the retyping asks for.
                "plan-reword-verb", "plan-reword-out", "plan-reword-ask", "plan-reword-face",
                // The same shape, entered a step earlier: it types before there is a plan, so the plan arrives
                // through the feed mid-walk.
                "plan-amend-kept",
                // The same shape, walking the right pane's remaining doors.
                "plan-details-held",
                "op-exit-lands",
                "push-retry", "fetch-ref-list", "avatar-assign", "avatar-badge",
                "avatar-rest", "avatar-hover", "avatar-tip",
                "find", "find-next", "find-prev", "find-drop", "find-scroll", "find-hint", "find-hint-key",
                "find-further", "band-find",
                // Completed by `WindowAutoActDriver` (`open-fetches` by its own sampler, `AutoActFileRowVerbs`); some
                // begin here (picker, command failure, recovery), but the shot waits for the window-level predicate.
                "open-fetches",
                "open-picker", "commands-clear", "fetch-recover", "fetch-recover-held",
                "clone-dialog", "clone-go", "clone-refused",
                "open-not-a-repo", "open-bare", "open-unreadable", "open-fail-tab-unreadable", "open-not-a-repo-retry",
                "open-not-a-repo-cancel", "open-dialog-sweep", "open-fail-tab",
                // Deferred though both commit: `quit-waits` photographs before the held write's answer, and
                // `quit-locked` waits the landing out in its own sampler.
                "quit-waits", "quit-locked",
                // The same wait over a push, stood up by a road off the window or the tab in front.
                "git-wait",
                // The same close over a commit git has answered, its reading held by a silent walk; and the band's
                // card once that walk is told silent.
                "walk-silent-quit", "walk-silent-card",
                // The same over a save the hub holds: photographed while held; the exit that joins it comes after.
                "quit-save-held",
                "open-fail-tab-bare", "open-fail-tab-log", "open-fail-sweep", "identity",
                "identity-included", "identity-no-tab", "identity-half", "identity-tip", "band", "app-menu",
                "app-menu-reclick", "tab-widths",
                "ops-panel", "ops-stand", "ops-stand-repos", "ops-stand-worktrees", "ops-branch",
                "ops-branch-folder", "ops-branch-pick", "ops-worktree-pick", "ops-repo-pick",
                "tab-mark", "tab-name", "tab-drag", "tab-hold", "tab-edge", "tab-carry",
                "tab-pin", "tab-pin-go", "tab-open-go", "tab-open-moved-on",
                "carried-open", "worktree-stand", "worktree-draft", "worktree-rename-stand", "worktree-tip",
                "worktree-not-opened", "worktree-kept", "push-left", "write-left",
                "window-fill", "solo", "gate-sweep", "window-floor",
                "gate-checking",
                "badges", "badges-hover", "badges-hover-early", "badges-all", "badges-all-hover",
                "graph-stale", "graph-stopped", "no-lfs", "no-lfs-card",
                "wip-landing", "wip-commit-half",
                "band-actions", "band-actions-none",
                "band-actions-fold", "band-actions-alert", "band-actions-stopped", "fetch-tip-link",
                "old-git", "old-git-card",
                "old-git-fold", "state", "middle-close", "open-again",
                "force-push-hold", "fetch-busy", "fetch-fail", "fetch-hover", "fetch-resume", "fetch-tip",
                "stash-state",
                "settings-tools", "settings-tools-loading", "settings-tools-enter", "settings-hand",
                "settings-switch", "settings-sweep", "settings-escape", "settings-leave",
                "settings-repo", "settings-repo-pick", "settings-eol", "settings-git-path",
                "settings-git-leave", "settings-processes", "settings-refresh", "settings-refresh-leave",
                "settings-narrow",
                "avatar-settings", "avatar-combo", "avatar-row-lit", "avatar-remove",
                "avatar-refused", "avatar-enter"].indexOf(act) >= 0
    }
}
