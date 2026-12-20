//! The writes that move history: merge, rebase (plain and interactive),
//! the sequencer's edits, cherry-pick / revert, and the conflicts they
//! stop on. What they share — the landing, the plans, the discard log — is
//! `session::ops_integrate`'s and `session::build`'s.
//!
//! Their footprint is everything but where a write touches only the tree:
//! a replay rewrites HEAD's branch commit by commit and may move other
//! branches with it (`--update-refs`), and the screen holds its doors whole
//! while one runs (`replays_history`).

use super::super::build::{
    Integrate, Landed, Replay, Rewrite, integrate_carrying, rewrite_carrying, run_plan,
    standing_name,
};
use super::super::discard_record::{rebase_began_on, stopped_rebase_tips};
use super::super::ops_integrate::head;
use super::super::page_reads::PageRead;
use super::head::{AsPressed, Asked, Holds, head_stands};
use super::stop::stop_stands;
use super::*;
use crate::report::StopPress;

/// A write that moves history, or settles what moving it stopped on.
pub enum HistoryWrite {
    /// `git merge` of the row pressed, carrying uncommitted work across where
    /// git would write over it (`build::integrate_carrying`). Into the
    /// branch `head` saw, or not at all ([`HeadSeen`]) — as the rewrites and
    /// picks below. Of the row's commit, whatever its ref did since — by the
    /// ref's name while it stands there, by the commit's id once it has
    /// left —, told once it landed where the two part (`merge_target`,
    /// `PageRead::MergedRow`).
    ///
    /// Offered with no operation standing, as a rewrite, a pick and a revert
    /// are, so one that stands by its turn refuses each of them
    /// (`stop::none_stands`).
    Merge {
        on: integrate::Pressed,
        options: integrate::MergeOptions,
        head: HeadSeen,
    },
    /// `git rebase` onto the row pressed, carrying uncommitted work across
    /// like every other rewrite here (デザイン規約
    /// §未コミット変更がある状態で履歴を書き換える), held to `head` and to the
    /// row as a merge is.
    Rebase {
        onto: integrate::Pressed,
        options: integrate::RebaseOptions,
        head: HeadSeen,
    },
    /// `git rebase --interactive` with a plan assembled in the UI. The todo
    /// editor is the helper binary shipped beside the application.
    ///
    /// `expect_head` is the tip the plan was composed against (pinned when
    /// the plan opens). A tip moved since — a terminal, another session —
    /// is refused with nothing touched (`ReportKind::RewriteTipMoved`), or the
    /// todo would silently drop whatever landed. `head` is where the press of
    /// the run saw HEAD, held to as a merge holds to its own: another branch
    /// on that same commit is not the one pressed on. Both travel with the
    /// plan because the carry spawns the replay twice and both are asked each
    /// time (`Replay::run`).
    ///
    /// **A standing operation is refused ahead of both**
    /// (`ReportKind::RewriteWhileStanding`): a rebase stopped here has taken
    /// HEAD off the branch, and the rebase is what has to be said. The set is
    /// the badge's (`opText != ""`), bisect included — wider than what each
    /// replay asks again right before git, as a merge does
    /// (`stop::none_stands`, told as `ReportKind::WhileStanding`).
    RebaseInteractive {
        upstream: String,
        steps: Vec<sequencer::RebaseStep>,
        options: integrate::RebaseOptions,
        expect_head: Oid,
        head: HeadSeen,
    },
    /// Folds one commit into its parent.
    Squash { oid: Oid, head: HeadSeen },
    /// Leaves one commit out of the history.
    Drop { oid: Oid, head: HeadSeen },
    /// Replaces one commit's message; the newest is amended, not replayed.
    ///
    /// The amend is `git commit --amend` over the index, as the commit
    /// box's is: what is staged goes into HEAD with the words, and the
    /// status that leaves is told as git answers
    /// (`RepoSession::note_index_committed`) where one can be — the
    /// conditions are `StatusTold::answered`'s. So it is held to the operation
    /// `stop` saw standing, or to none, as that one is
    /// (`TreeWrite::Commit`): git ends a settled revert with it, what the
    /// revert staged folded into HEAD.
    Reword {
        oid: Oid,
        message: String,
        head: HeadSeen,
        stop: integrate::StopSeen,
    },
    /// `git cherry-pick <oid>`.
    CherryPick { oid: Oid, head: HeadSeen },
    /// `git revert <oid>`.
    Revert { oid: Oid, head: HeadSeen },
    /// Continues / aborts / skips whatever operation is in progress. A
    /// rebase moving branches together moves them as it finishes, so the
    /// continue or skip that finishes it puts them on the discard record as
    /// one (`RepoSession::record_rebase_group`); an abort or a quit moves
    /// none.
    ///
    /// `seen` is the stop the exit card showed as it was pressed
    /// ([`integrate::StopSeen`]): git's ways out name no stop — `--skip`
    /// drops whichever commit the rebase stands on, `--abort` undoes
    /// whichever operation stands —, so a rebase on another step (a
    /// `--continue` typed in a terminal) or another operation standing — of
    /// another kind, or begun anew from other commits — is refused with
    /// nothing touched (`ReportKind::StopMoved` / `StopEnded`). What stands
    /// is read off the git directory with no process, so the read is the last
    /// thing before git. With nothing standing by then there is nothing to
    /// leave, and nothing is said.
    Resolve {
        continuation: integrate::Continuation,
        seen: integrate::StopSeen,
    },
    /// Resolves conflicted paths by taking one side wholesale: a `Resolve`
    /// that replays nothing — the chosen files and the index.
    TakeSide {
        paths: Vec<String>,
        side: conflict::Side,
    },
    /// Hands conflicted paths to `git mergetool` (empty does nothing —
    /// `conflict::mergetool`). Holds the write lock for as long as the user
    /// keeps the tool open.
    Mergetool { paths: Vec<String> },
    /// Records which merge tool to launch; empty clears the choice. Its kind
    /// is not `Mergetool`: the pane reads that as a tool being open.
    SetMergeTool { tool: String },
}

impl HistoryWrite {
    pub(super) fn plan(self, s: &Arc<RepoSession>) -> Planned {
        let session = Arc::clone(s);
        match self {
            Self::Merge { on, options, head } => merge(session, on, options, head),
            Self::Rebase {
                onto,
                options,
                head,
            } => rebase(session, onto, options, head),
            Self::RebaseInteractive {
                upstream,
                steps,
                options,
                expect_head,
                head,
            } => rebase_interactive(session, upstream, steps, options, expect_head, head),
            Self::Squash { oid, head } => replaying(
                OperationKind::Squash,
                task(move |exec, repo, cancel| async move {
                    let edit = sequencer::Edit::SquashIntoParent;
                    replay_edit(&session, &exec, &repo, oid, edit, &head, &cancel).await
                }),
            ),
            Self::Drop { oid, head } => replaying(
                OperationKind::Drop,
                task(move |exec, repo, cancel| async move {
                    let edit = sequencer::Edit::Drop;
                    replay_edit(&session, &exec, &repo, oid, edit, &head, &cancel).await
                }),
            ),
            Self::Reword {
                oid,
                message,
                head,
                stop,
            } => reword(session, oid, message, head, stop),
            Self::CherryPick { oid, head } => cherry_pick(session, oid, head),
            Self::Revert { oid, head } => revert(session, oid, head),
            Self::Resolve { continuation, seen } => resolve(session, continuation, seen),
            Self::TakeSide { paths, side } => Planned::new(
                OperationKind::Resolve,
                AfterWrite::Snapshots,
                Footprint::of([Scope::Tree]),
                task(move |exec, repo, cancel| async move {
                    conflict::take_side(&exec, &repo.workdir, &paths, side, &cancel).await
                }),
            ),
            Self::Mergetool { paths } => Planned::new(
                OperationKind::Mergetool,
                AfterWrite::Snapshots,
                Footprint::of([Scope::Tree]),
                task(move |exec, repo, cancel| async move {
                    conflict::mergetool(&exec, &repo.workdir, &paths, &cancel).await
                }),
            ),
            Self::SetMergeTool { tool } => {
                // The refresh behind this write has to re-read the name, or
                // the menu row would repeat the one from before the write.
                session
                    .merge_tool_wanted
                    .store(true, std::sync::atomic::Ordering::SeqCst);
                Planned::new(
                    OperationKind::Config,
                    AfterWrite::Snapshots,
                    Footprint::of([Scope::ToolConfig]),
                    task(move |exec, repo, cancel| async move {
                        conflict::set_merge_tool(&exec, &repo.workdir, &tool, &cancel).await
                    }),
                )
            }
        }
    }
}

/// A write of `kind` that may rewrite any of history, read behind as a
/// history move.
fn replaying(kind: OperationKind, task: Task) -> Planned {
    Planned::new(kind, AfterWrite::Graph, Footprint::everything(), task)
}

/// What a merge hands git for the row `pressed`, read as each attempt runs
/// (`build::Integrate::Merge` — a carried merge runs twice): the ref's name
/// while the ref stands on the row's commit, so git titles the merge and
/// labels its conflicts by the name, as a merge typed by name is — a commit
/// handed by its id leaves `>>>>>>> <id>` in every conflicted file (measured
/// on 2.55, `pressed_row`). The name is the one git reads as that ref alone
/// (`heads/release` beside a tag `release`). git reads it again as it runs:
/// the stretch `held`'s module doc names. Where the ref has left the row's
/// commit, or is not in this clone (a tag only a remote carries), the row's
/// commit goes in by its id — no name holds it —, titled as git titles a
/// merge of the ref by name: the second of the answer is that message,
/// composed here (`integrate::message_naming`). Where the ref stands once it
/// landed is read then ([`PageRead::MergedRow`]).
pub(in crate::session) async fn merge_target(
    exec: &GitExecutor,
    repo: &RepoInfo,
    pressed: &integrate::Pressed,
    cancel: &CancellationToken,
) -> Result<(String, Option<String>), GitError> {
    let now = match pressed.name.as_deref() {
        Some(full) => held::ref_now(exec, repo, full, cancel).await?,
        None => None,
    };
    let Some(now) = now else {
        return Ok((pressed.oid.to_hex(), None));
    };
    if now.at == Some(pressed.oid) && !now.short.is_empty() {
        return Ok((now.short, None));
    }
    let name = if now.short.is_empty() {
        now.shown
    } else {
        now.short
    };
    let rev = pressed.oid.to_hex();
    let named = integrate::MergeName {
        space: now.space,
        name,
    };
    let titled = integrate::message_naming(exec, &repo.workdir, &rev, &named, cancel).await?;
    Ok((rev, Some(titled)))
}

/// A merge of the row pressed ([`merge_target`]), told once it landed where
/// it took the row's commit and the row's ref stands elsewhere
/// ([`PageRead::MergedRow`]).
fn merge(
    session: Arc<RepoSession>,
    on: integrate::Pressed,
    options: integrate::MergeOptions,
    seen: HeadSeen,
) -> Planned {
    replaying(
        OperationKind::Merge,
        task(move |exec, repo, cancel| async move {
            let what = Integrate::Merge {
                on: &on,
                options: &options,
                pressed: AsPressed {
                    seen: &seen,
                    asked: Asked::Merge,
                },
            };
            let Landed { landing, rest } = integrate_carrying(&exec, &repo, &what, &cancel).await?;
            session.note_landing(landing);
            session.owe_page(PageRead::MergedRow { on, landing });
            session.answer_landed(rest)
        }),
    )
}

/// A rebase onto the row's commit, handed to git as the commit — no name
/// for git to read again — and told once it landed where the row's ref
/// stands elsewhere ([`PageRead::RebasedRow`]).
fn rebase(
    session: Arc<RepoSession>,
    onto: integrate::Pressed,
    options: integrate::RebaseOptions,
    seen: HeadSeen,
) -> Planned {
    replaying(
        OperationKind::Rebase,
        task(move |exec, repo, cancel| async move {
            let upstream = onto.oid.to_hex();
            let before = session.tips_before(&exec, &repo, &cancel).await?;
            let head = session.moving_off(&exec, &repo, &head()).await?;
            let rewrite = Rewrite::Onto {
                upstream: &upstream,
                options: &options,
                pressed: AsPressed {
                    seen: &seen,
                    asked: Asked::Rebase,
                },
            };
            let Landed { landing, rest } =
                rewrite_carrying(&exec, &repo, &rewrite, &cancel).await?;
            session.note_landing(landing);
            session
                .record_rebase_group(&exec, &repo, before, &cancel)
                .await;
            let tip = head.first().copied();
            session.owe_page(PageRead::LeftBehind(head));
            // A stop has laid only part of them, as `owe_replayed` says.
            if landing == integrate::Landing::Done
                && let Some(tip) = tip
            {
                let onto = onto.oid;
                session.owe_page(PageRead::Rebased { onto, tip });
            }
            session.owe_page(PageRead::RebasedRow { onto });
            session.answer_landed(rest)
        }),
    )
}

fn cherry_pick(session: Arc<RepoSession>, oid: Oid, seen: HeadSeen) -> Planned {
    replaying(
        OperationKind::CherryPick,
        task(move |exec, repo, cancel| async move {
            let pressed = AsPressed {
                seen: &seen,
                asked: Asked::CherryPick,
            };
            pressed.stands(&exec, &repo, &cancel).await?;
            let revs = [oid.to_hex()];
            let landing = integrate::cherry_pick(&exec, &repo.workdir, &revs, &cancel).await?;
            session.note_landing(landing);
            Ok(())
        }),
    )
}

fn revert(session: Arc<RepoSession>, oid: Oid, seen: HeadSeen) -> Planned {
    replaying(
        OperationKind::Revert,
        task(move |exec, repo, cancel| async move {
            let pressed = AsPressed {
                seen: &seen,
                asked: Asked::Revert,
            };
            pressed.stands(&exec, &repo, &cancel).await?;
            let revs = [oid.to_hex()];
            let landing = integrate::revert(&exec, &repo.workdir, &revs, &cancel).await?;
            session.note_landing(landing);
            Ok(())
        }),
    )
}

fn rebase_interactive(
    session: Arc<RepoSession>,
    upstream: String,
    steps: Vec<sequencer::RebaseStep>,
    options: integrate::RebaseOptions,
    expect_head: Oid,
    seen: HeadSeen,
) -> Planned {
    replaying(
        OperationKind::Rebase,
        task(move |exec, repo, cancel| async move {
            let before = session.tips_before(&exec, &repo, &cancel).await?;
            let head = session.moving_off(&exec, &repo, &head()).await?;
            // Not the replay's own look, which comes behind where HEAD is
            // (`HistoryWrite::RebaseInteractive`).
            let state = opstate::detect_in(&exec, &repo, &cancel).await?;
            if state.any() {
                return Err(report::rewrite_while_standing(standing_name(&state)));
            }
            let pressed = AsPressed {
                seen: &seen,
                asked: Asked::Rebase,
            };
            let replay = Replay::of(&upstream, &steps, options, expect_head, pressed)?;
            let Landed { landing, rest } =
                rewrite_carrying(&exec, &repo, &Rewrite::Replay(&replay), &cancel).await?;
            session.note_landing(landing);
            session
                .record_rebase_group(&exec, &repo, before, &cancel)
                .await;
            session.owe_page(PageRead::LeftBehind(head));
            session.owe_replayed(landing, &upstream, expect_head, &steps);
            session.answer_landed(rest)
        }),
    )
}

/// Holds to the branch alone: a commit landed on it since the press makes
/// the reword of what was its tip a replay under the newcomer — the
/// newcomer kept, as a reword of any commit below the tip keeps what is on
/// top.
fn reword(
    session: Arc<RepoSession>,
    oid: Oid,
    message: String,
    seen: HeadSeen,
    stop: integrate::StopSeen,
) -> Planned {
    replaying(
        OperationKind::Reword,
        task(move |exec, repo, cancel| async move {
            // The line the amend is made on: where what it replaced is read
            // back, and what it made is looked for (`PageRead::Reworded`).
            let on = seen.branch().map_or_else(
                || "HEAD".to_string(),
                |branch| format!("refs/heads/{branch}"),
            );
            let head = || head_stands(&exec, &repo, &seen, Holds::Branch, Asked::Reword, &cancel);
            let stop = stop_stands(&exec, &repo, &stop, StopPress::Reword, &cancel);
            // This look only picks the amend over the replay: what git acts
            // on is weighed behind the amend's own read, and by the replay
            // (`replay_edit`).
            if head().await?.oid == Some(oid) {
                let held = async {
                    head().await?;
                    stop.await
                };
                // One landed on the branch between that look and git's own
                // read is put back and reworded under, as one landed before
                // it is.
                let amended =
                    commit::amend_checked(&exec, &repo, &oid, &on, &message, held, &cancel).await?;
                if amended == commit::Amended::Meant {
                    session.note_index_committed();
                    session.owe_page(PageRead::LeftBehind(vec![oid]));
                    session.owe_page(PageRead::Reworded { from: oid, on });
                    return Ok(());
                }
            } else {
                stop.await?;
            }
            let edit = sequencer::Edit::Reword(message);
            replay_edit(&session, &exec, &repo, oid, edit, &seen, &cancel).await
        }),
    )
}

/// Runs `edit` of the commit `oid` as a replay of what is above it, on the
/// branch `seen` saw; the branches it moved together and what it moved HEAD
/// off told to the discard log as a rebase's are, and the page told what each
/// commit became ([`RepoSession::owe_replayed`]).
async fn replay_edit(
    session: &RepoSession,
    exec: &GitExecutor,
    repo: &RepoInfo,
    oid: Oid,
    edit: sequencer::Edit,
    seen: &HeadSeen,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let asked = match &edit {
        sequencer::Edit::SquashIntoParent => Asked::Squash,
        sequencer::Edit::Drop => Asked::Drop,
        sequencer::Edit::Reword(_) => Asked::Reword,
    };
    let pressed = AsPressed { seen, asked };
    let plan = match sequencer::plan_edit(exec, &repo.workdir, oid, edit, cancel).await {
        Ok(plan) => plan,
        Err(refusal) => {
            // Read off another branch, it speaks of that one's commits.
            pressed.stands(exec, repo, cancel).await?;
            return Err(refusal);
        }
    };
    let before = session.tips_before(exec, repo, cancel).await?;
    let left = session.moving_off(exec, repo, &head()).await?;
    let Landed { landing, rest } = run_plan(exec, repo, &plan, pressed, cancel).await?;
    session.note_landing(landing);
    session
        .record_rebase_group(exec, repo, before, cancel)
        .await;
    session.owe_page(PageRead::LeftBehind(left));
    session.owe_replayed(landing, &plan.upstream, plan.tip, &plan.steps);
    session.answer_landed(rest)
}

fn resolve(
    session: Arc<RepoSession>,
    continuation: integrate::Continuation,
    seen: integrate::StopSeen,
) -> Planned {
    replaying(
        OperationKind::Resolve,
        task(move |exec, repo, cancel| async move {
            let state = opstate::detect_in(&exec, &repo, &cancel).await?;
            seen.holds(StopPress::WayOut, "", &state, &repo.git_dir)?;
            let Some(op) = integrate::InProgress::from_state(&state) else {
                return Ok(());
            };
            let (before, began) = match continuation {
                integrate::Continuation::Continue | integrate::Continuation::Skip => (
                    stopped_rebase_tips(&repo.git_dir),
                    rebase_began_on(&repo.git_dir),
                ),
                integrate::Continuation::Abort | integrate::Continuation::Quit => (None, None),
            };
            integrate::resolve(&exec, &repo.workdir, op, continuation, &cancel).await?;
            session
                .record_rebase_group(&exec, &repo, before, &cancel)
                .await;
            session.owe_page(PageRead::LeftBehind(began.into_iter().collect()));
            Ok(())
        }),
    )
}
