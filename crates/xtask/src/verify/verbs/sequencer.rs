//! Where a write that walks the history comes to rest, and what is left
//! standing when git stops in the middle of one.

use super::{Arg, Verb};

pub(super) const TABLE: &[Verb] = &[
    // In a history that fits, a viewport that followed frames like one
    // that never moved. `op=` names the write: `follows=` / `onscreen=`
    // both hold of a selection already at the tip.
    //
    // `merge-branch` / `cherry-pick` take `origin/main` on
    // `--preset diverged`, where the landing is a real commit, not a
    // fast-forward; `basic`'s dirty tree fails `git cherry-pick` (`your
    // local changes would be overwritten`). A merge with nothing to bring
    // lands at the tip all the same (`merge-branch v0.1 --preset basic`,
    // `Already up to date`, `follows=true`).
    Verb {
        name: "revert-commit",
        when: &[],
        plain: "tip_landed follows=true onscreen=true op=revert",
    },
    Verb {
        name: "cherry-pick",
        when: &[],
        plain: "tip_landed follows=true onscreen=true op=cherry-pick",
    },
    // A row pressed as drawn on a commit its ref has left: the run waits out
    // the same landing, and what it says is the bar that tells of it. The
    // commit the row showed, which the rest of the line names, is the
    // fixture's.
    Verb {
        name: "merge-branch",
        when: &[(
            Arg::Is("origin/release@release"),
            "write_notice open=true clears=true why=true tone=warning log=false wrong=false \
             said=origin/release is on another commit now place= says=The merge took",
        )],
        plain: "tip_landed follows=true onscreen=true op=merge",
    },
    // The pull off the menu row. `op=pull` says git was given the pull
    // itself — a fetch and a merge would answer twice, under two names.
    Verb {
        name: "pull-go",
        when: &[],
        plain: "tip_landed follows=true onscreen=true op=pull",
    },
    // The same press on a branch that is ahead: the pull does nothing and
    // the screen is the one from before it, so the command log is opened:
    // `logged=` is the pull's own rows in it. `moved=false`: a graph
    // redrawn identically frames like one untouched.
    Verb {
        name: "pull-ahead",
        when: &[],
        plain: "pull_ahead refused=false logged=true moved=false",
    },
    // The same row on a branch the worktree is not on: the press
    // fast-forwards it (`level=` / `behind=0`) and lands on no tip here —
    // `head=false` is the worktree's own branch left where it stood.
    Verb {
        name: "pull-branch-go",
        when: &[],
        plain: "pull_branch refused=false level=true behind=0 head=false",
    },
    // A divergence is refused before the press (`pull-blocked`).
    // A merge stopped on a conflict: `notice=false log=false` are no
    // notice and no command log over an ordinary conflict.
    Verb {
        name: "merge-stops",
        when: &[],
        plain: "merge_stopped wip=true conflicts=true notice=false log=false msg=true cont=false",
    },
    // The same stop for the three that step. `cont=` flips from
    // `merge-stops`: their `--continue` steps onward where a merge's
    // writes the commit, so the row stays on their card.
    Verb {
        name: "cherry-pick-stops",
        when: &[],
        plain: "write_stopped wip=true conflicts=true notice=false log=false cont=true",
    },
    Verb {
        name: "revert-stops",
        when: &[],
        plain: "write_stopped wip=true conflicts=true notice=false log=false cont=true",
    },
    // A replay stops on no branch: `home=` is the main worktree's WORKTREES
    // row named by its folder, which only the listing read after the
    // write says (the one before names the branch).
    Verb {
        name: "rebase-stops",
        when: &[],
        plain: "write_stopped wip=true conflicts=true notice=false log=false cont=true home=repo",
    },
    // The `rebase` row's warning about the range. The picture cannot date
    // it: a warning a frame late moves the card's edge from under the hand
    // (規約 §行が読む答えはどこから来るか). One run per answer —
    // `feature/topic-a` forks below `origin/main`, so its range reaches
    // back over it, and nothing in `origin/feature/remote-only`'s is
    // pushed. A ref already in HEAD's history (`v0.2`) brings nothing in:
    // merge and rebase grey and say so. Under a stopped merge (`--preset
    // others-merging`) the four rows that would start something of their
    // own keep their seats greyed, and the rebase row warns of nothing —
    // though its range reaches main's pushed commit, which the warning
    // would name were the row live.
    Verb {
        name: "integrate-menu",
        when: &[
            (
                Arg::WithPreset("others-merging"),
                "integrate_menu ref=release offered=true pushed=false greyed=4 \
                 says=Finish merging first",
            ),
            (
                Arg::Is("v0.2:tag"),
                "integrate_menu ref=v0.2 offered=true pushed=false greyed=2 \
                 says=Nothing to bring in — already in the branch you are on",
            ),
            (
                Arg::Is("origin/feature/remote-only:remote"),
                "integrate_menu ref=origin/feature/remote-only offered=true pushed=false greyed=0 says=",
            ),
        ],
        plain: "integrate_menu ref=feature/topic-a offered=true pushed=true greyed=0 says=",
    },
    // The same stop reached through a carry: the stash the rewrite took
    // out of its way still stands, and `stashes=1` is the claim — a screen
    // that lost the work frames nearly like one holding it in the stash
    // (規約 §未コミット変更がある状態で履歴を書き換える). `home=` as for
    // `rebase-stops`.
    Verb {
        name: "drop-stops",
        when: &[],
        plain: "write_stopped wip=true conflicts=true notice=false log=false cont=true home=repo stashes=1",
    },
    // Rewrites core turns down before git is asked, asked for past the
    // menu's rows, which grey on them (`menu::Why::FirstCommit` /
    // `OnlyCommit`): the guard behind the grey. A window judges only the
    // connection — the ask reaching core, core withholding the write, a
    // bar coming down with the report (デザイン規約 §答えの要らない報せ).
    // Which refusal it was is not a window's to say: the conditions are
    // read by `integrate_integration`, the kind by
    // `repo_tab::tests::drain_report`, the sentence by
    // `tst_reportdress.qml` — so the cheapest history stands for them, a
    // branch of one commit. `said=` is the row menu's shared heading; the
    // reason is the second line, left to the picture. The other three
    // reasons (across a merge, off the branch, an unfetched base) have no
    // run: one more reason is a line in each of those three places.
    Verb {
        name: "fold-first-commit",
        when: &[],
        plain: "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
                said=The history was not rewritten",
    },
    Verb {
        name: "drop-last-commit",
        when: &[],
        plain: "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
                said=The history was not rewritten",
    },
    // A drop git started and something here turned down: the `pre-rebase`
    // hook before anything moved, or a commit the replay remade that could
    // not be signed — put back where it began. The line names it and sends
    // the reader to the log, where the rebase's row failed with the words
    // (デザイン規約 §答えの要らない報せ). Bare, the write's own boundary.
    Verb {
        name: "drop-commit-go",
        when: &[
            (
                Arg::WithPreset("prerebase"),
                "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
                 said=The history was not rewritten place=GIT COMMANDS \
                 says=The pre-rebase hook turned it down — see GIT COMMANDS",
            ),
            (
                Arg::WithPreset("plan-unsigned"),
                "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
                 said=The history was not rewritten place=GIT COMMANDS \
                 says=The commit could not be signed — see GIT COMMANDS",
            ),
            // Another git's lock on what the remade commit needs: put back
            // as the two above are.
            (
                Arg::WithPreset("plan-lock"),
                "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
                 said=The history was not rewritten place=GIT COMMANDS \
                 says=Another git process seems to be running — see GIT COMMANDS",
            ),
            // An untracked file where the commit under the drop has one:
            // git turns the replay down at its first checkout.
            (
                Arg::WithPreset("plan-untracked"),
                "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
                 said=The history was not rewritten place=GIT COMMANDS \
                 says=Untracked files would be overwritten — see GIT COMMANDS",
            ),
        ],
        plain: "write_barrier mine=true",
    },
    // The fold whose squashed commit `prepare-commit-msg` turns down
    // (`--preset squash-hooked`): git adds no words to the hook's, and the
    // replay is put back as for any commit hook. Bare, the write's own
    // boundary.
    Verb {
        name: "squash",
        when: &[(
            Arg::WithPreset("squash-hooked"),
            "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
             said=The history was not rewritten place=GIT COMMANDS \
             says=A commit hook turned it down — see GIT COMMANDS",
        )],
        plain: "write_barrier mine=true",
    },
    // The other door: the plan's preview turns the history down before
    // the plan opens. One run for the three shapes it refuses — they
    // differ only in the heading, which `tst_reportdress.qml` reads.
    // `row=off-branch`: the row that opens the plan greys on this commit
    // first (`menu::Why::OffBranch`), the refusal the guard behind it.
    // `plan=false`: a plan opened and put away frames like one never
    // opened. `tone=warning`, not the row menu's `danger` — the plan is a
    // gesture still going; no picture reads a 2px line.
    Verb {
        name: "plan-off-branch",
        when: &[],
        plain: "plan_off_branch row=off-branch write_notice open=true clears=true why=true \
                tone=warning log=false wrong=false plan=false said=Not on this branch",
    },
    // A merge started outside while the plan stands: the plan is put
    // away (`plan=false`) and the bar names the operation, as the rows it
    // greys do, in the plan's `warning`.
    Verb {
        name: "plan-standing",
        when: &[],
        plain: "write_notice open=true clears=true why=true tone=warning log=false wrong=false \
                plan=false said=Merging started place= \
                says=The plan was put away; nothing has run. Finish merging first.",
    },
    // The button under the card finishes the merge, and an empty box
    // commits the message git wrote when it stopped — a merge commit and
    // an ordinary one draw the same row.
    Verb {
        name: "merge-commit",
        when: &[],
        plain: "merge_committed merging=false kept=true typed=false",
    },
    // The boxes emptied under a stopped merge and left so: the picture shows
    // the standing message as the placeholder, and the line says the merge
    // still stands and the boxes are empty.
    Verb {
        name: "merge-standing",
        when: &[],
        plain: "merge_standing merging=true empty=true",
    },
    // The plan standing open with a verb of each cost. `dirty=` opens the
    // run button, `pushed=` is the amber the range earned, `selected=` the
    // row the model opened on — the highlight in the picture is the
    // page's, so nothing else notices a plan opened with no selection.
    Verb {
        name: "rebase-plan",
        when: &[],
        plain: "rebase_plan rows=4 dirty=true drops=1 onto=true pushed=3 selected=0",
    },
    // A fold carried down over the oldest place and set back where it
    // started. `carried=` is the pass through, one turn long — afterwards
    // a chip redrawn as `pick` draws like one never a fold. The rest is
    // the trip's arithmetic: the row came home, the plan is its opening
    // length, and the fold is still what the run would ask for.
    Verb {
        name: "plan-fold-carry",
        when: &[],
        plain: "plan_fold_carry carried=squash landed=squash row=1 rows=3 dirty=true",
    },
    // The verb menu on a step, raised through the pane's door: the type's
    // rows for it (`RebasePlanModel.stepMenu`). Over steps all set to `drop`
    // (`0:dropped`) the fold rows stand greyed under core's word; the
    // oldest step (`last`) has no fold rows. `greyed=` and `why=` say what
    // the picture tells only by shade.
    Verb {
        name: "plan-menu",
        when: &[
            (
                Arg::Is("0:dropped"),
                "plan_menu row=0 rows=6 greyed=2 fold=true why=no-fold",
            ),
            (
                Arg::Is("last"),
                "plan_menu row=3 rows=4 greyed=0 fold=false",
            ),
        ],
        plain: "plan_menu row=0 rows=6 greyed=0 fold=true",
    },
    // Escape over the plan, on both sides of what prices its exit. With
    // nothing composed `Discard` is a press, so Escape takes it; with a
    // verb set on a row it is a hold, and a key down once is not one —
    // `took=false held=true` is the plan standing its ground.
    Verb {
        name: "plan-escape",
        when: &[],
        plain: "plan_escape discards=false took=true held=false",
    },
    Verb {
        name: "plan-escape-held",
        when: &[],
        plain: "plan_escape discards=true took=false held=true dirty=true",
    },
    // The face the plan opens with, before its rows exist: an empty pane
    // photographs the same whether a read is out, refused, or never
    // asked. `standing=false` says the picture is of the wait itself.
    Verb {
        name: "plan-loading",
        when: &[],
        plain: "plan_loading held=true shown=true standing=false rows=0 onto=false",
    },
    // The screen while git is still replaying. `counted=true` is git's own
    // step count read off `rebase-merge/msgnum`, so the badge and ring were
    // caught from a real edge; the numbers after it are wherever the
    // replay had reached.
    Verb {
        name: "replay-running",
        when: &[],
        plain: "replay_running op=REBASING counted=true ring=true held=true",
    },
    // The run's landing; `gone=` is the dropped row, read off the graph's
    // own model, and `wip=` the worktree row the operation stood up and
    // the status behind the write took away (the `plan` tree is clean).
    // `read=` / `rewritten=`: the reader goes on with the commit that was
    // read, as what the run made of it — plain, one whose old row still
    // stands; under `drawn`, one whose old row the poll's pass took away
    // before git's answer said what it became, another commit at its number,
    // and `box=`, a name box half typed on another row the landing leaves.
    // `away` / `chosen`: a row pressed between the answer and the new line
    // drawn, which the landing owed by then gives way to.
    Verb {
        name: "rebase-plan-run",
        when: &[
            (
                Arg::Is("drawn"),
                "rebase_plan_ran op=rebase moved=true gone=true stopped=false plan=false \
                 error=false wip=false read=feat: the newest step rewritten=true chosen=1 box=v",
            ),
            (
                Arg::Is("away"),
                "rebase_plan_ran op=rebase moved=true gone=true stopped=false plan=false \
                 error=false wip=false read=feat: the first step",
            ),
            (Arg::Is("chosen"), "rewritten=false chosen=2"),
        ],
        plain: "rebase_plan_ran op=rebase moved=true gone=true stopped=false plan=false error=false \
                wip=false read=feat: the fourth step rewritten=true",
    },
    // The stop that was asked for: git's edit marker up, the skip's cost
    // back, the exit card's rows standing — over a clean tree it frames
    // like the emptied-commit stop (デザイン規約 §フル interactive rebase).
    // `box=` / `button=`: the one stepping stop that keeps the message
    // boxes and the commit button, since amending is what it stops for.
    // `home=`: the main worktree's WORKTREES row, on no branch now, is named
    // by its folder; the branch it left is the listing from before the write.
    Verb {
        name: "rebase-edit-stop",
        when: &[],
        plain: "edit_stop editing=true skipfree=false oid=true cont=true skip=true box=true button=true home=repo",
    },
    // The row's verb walked out of `reword` and back. The dropped draft and
    // the commit's own message draw the same two boxes, and a dropped one
    // resting there reads as unchanged — so the next save is refused with
    // nothing on screen to say why.
    Verb {
        name: "plan-reword-verb",
        when: &[],
        plain: "plan_reword_verb verb=reword restored=true dirty=false editable=true draft=true",
    },
    // The plan walked away from with a reword half-written: the boxes are
    // the plain amend's again, and the claim is that they hold this
    // commit's own message.
    Verb {
        name: "plan-reword-out",
        when: &[],
        plain: "plan_reword_out plan=false restored=true dirty=false editable=true",
    },
    // Whose face the save of a `reword` row stacks over the committer's: the
    // author of the commit that row rewrites, not HEAD's, who wrote neither
    // of the two commits asked of.
    Verb {
        name: "plan-reword-face",
        when: &[(
            Arg::Is("row:1"),
            "plan_reword_face kept=author author=deps-bot[bot] head=Yuki Tanaka",
        )],
        plain: "plan_reword_face kept=none author=Demo User head=Yuki Tanaka",
    },
    // The closing plan finding an amend the reader half wrote before the
    // plan existed, on a row the plan never moved off. `restored=`: the
    // boxes rest on the commit's own message, so the text is unsaved;
    // `kept=`: it is still the reader's sentence. `guard=false`: Cancel
    // stays a plain press — a hold would say it costs something
    // (`plan-fold-carry` photographs the side that does).
    Verb {
        name: "plan-amend-kept",
        when: &[],
        plain: "plan_amend_kept kept=true restored=true dirty=true editable=true guard=false",
    },
    // The right pane's other two doors under a standing plan. The row
    // highlight is the page's own selection, so a model left behind draws
    // the same; a diff read under the plan is drawn nowhere; `centre=` is
    // where the middle landed once the plan was put away.
    Verb {
        name: "plan-details-held",
        when: &[],
        plain: "plan_details_held row=1 oid=true outside=true diff=false centre=graph",
    },
    // The warning the standing plan kept off the boxes: whether a remote
    // has the commit rides beside HEAD, so the plan cannot have spent it.
    // Typing after it closes has to find the boxes dirty on HEAD's row.
    Verb {
        name: "plan-reword-ask",
        when: &[],
        plain: "plan_reword_ask dirty=true onhead=true",
    },
    // Where putting the operation down leaves the reader, from this stop
    // and every other exit-card row. Over a clean tree the face it stood
    // on is empty once the operation is gone, so a reader left on it
    // frames like one taken to the commit — `wip=` and `op=` are the claim.
    // `home=`: the main worktree's WORKTREES row names its branch again, which
    // only the listing read after the write can say.
    Verb {
        name: "rebase-edit-stop-out",
        when: &[],
        plain: "op_exit_landed wip=false op= follows=true onscreen=true home=main",
    },
    // What stands beside the exit card. A stopped rebase, pick or revert
    // hides the message boxes and the commit button — the card's rows are
    // the way on — and a stopped merge keeps both, its `--continue` being
    // that button. A picture of a hidden box and of an empty one differ by
    // a frame, so the drawn items say it.
    Verb {
        name: "op-exit",
        when: &[(
            Arg::WithPreset("conflict"),
            "op_exit card=true box=true button=true",
        )],
        plain: "op_exit card=true box=false button=false",
    },
    // Which exit-card row the run actually ran. The row is named by a
    // positional word, so a misspelt or missing one matches nothing — and
    // the card sizes itself to what it holds, so it crops the same.
    Verb {
        name: "op-exit-go",
        when: &[],
        plain: "op_exit_held true",
    },
    // The same landing the ordinary way: a conflict resolved, staged and
    // continued. It lands only if the rows emptying and the operation
    // going are read out of one status (`RepoPage.leaveWipWhenDone`).
    // `home=` as above, where the preset names the branch: `rebase-staged`
    // stops replaying `feature/clash`. `quit` leaves HEAD on no branch.
    Verb {
        name: "op-exit-lands",
        // `quit` keeps HEAD, the index and the tree as git left them (the
        // one answer that stops stepping and keeps the tree, デザイン規約
        // §進行中の操作から出る), so what it lands on is the fixture's: over
        // `rebase-staged` the staged change stays, the worktree row with
        // it and the reader on it. HEAD is on no branch (`home=` is the
        // folder). No clean-tree form: `rebase --quit` from a stop on an
        // empty commit (`rebase-empty`) leaves `CHERRY_PICK_HEAD` behind
        // (git 2.55), so git itself still reports a cherry-pick standing
        // and nothing lands.
        when: &[
            (
                Arg::IsOn("quit", "rebase-staged"),
                "op_exit_landed wip=true op= follows=false onscreen=true home=repo",
            ),
            (
                Arg::WithPreset("rebase-staged"),
                "op_exit_landed wip=false op= follows=true onscreen=true home=feature/clash",
            ),
        ],
        plain: "op_exit_landed wip=false op= follows=true onscreen=true",
    },
    // Taking the branch back. The line is written once the branch reaches
    // the commit asked for, and the tree it finds there tells the modes
    // apart. The write answers before the refs it invalidated are
    // published, so the graph a barrier photographs is the pre-reset one —
    // which a no-op build draws too.
    Verb {
        name: "reset-soft",
        when: &[],
        plain: "reset_landed staged=3 files=3",
    },
    Verb {
        name: "reset-mixed",
        when: &[],
        plain: "reset_landed staged=0 files=3",
    },
    // `--hard` matches the commit the branch landed on whatever the tree
    // held, so this holds on every fixture.
    Verb {
        name: "reset-hard",
        when: &[],
        plain: "reset_landed staged=0 files=0",
    },
    // The row before the hold: the tag saying what else `--hard` takes is
    // read against the count it is drawn from, so this holds on a clean
    // fixture (no tag) as well as a dirty one. `card=`: the reset card is
    // out, which the picture's parts cannot say apart from the commit's
    // menu.
    Verb {
        name: "reset-hard-confirm",
        when: &[],
        plain: "reset_row tagged=true card=true",
    },
];
