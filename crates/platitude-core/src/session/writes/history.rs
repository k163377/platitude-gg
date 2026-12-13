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
    Integrate, Replay, Rewrite, integrate_carrying, rewrite_carrying, standing_name,
};
use super::super::discard_record::{rebase_began_on, stopped_rebase_tips};
use super::super::ops_integrate::head;
use super::head::{Holds, head_stands};
use super::*;

/// A write that moves history, or settles what moving it stopped on.
pub enum HistoryWrite {
    /// `git merge` of the row pressed, carrying uncommitted work across where
    /// git would write over it (`build::integrate_carrying`). Into the
    /// branch `head` saw, or not at all ([`HeadSeen`]) — as the row's
    /// replays and picks below; a plan's run holds to the tip it was
    /// composed on instead (`ReportKind::RewriteTipMoved`). Of the row's
    /// commit, whatever its ref did since, told once it landed where the
    /// two part (`merge_target`, `tell_if_row_moved`).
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
    /// is refused with nothing touched, or the todo would silently drop
    /// whatever landed. It travels with the plan because the carry spawns
    /// the replay twice and both check it (`Replay::tip_still_stands`).
    ///
    /// **A standing operation is refused too**, before anything is spawned.
    /// A merge / cherry-pick / revert stopped from a terminal leaves HEAD
    /// where it was, so the tip check passes, and the replay would destroy
    /// it: git refuses the rebase in the words the carry reads as a dirty
    /// tree, and the stash that follows takes `MERGE_HEAD` with it
    /// (`session_integration::standing_op`). The set is the badge's
    /// (`opText != ""`), bisect included — wider than the carry's own guard.
    RebaseInteractive {
        upstream: String,
        steps: Vec<sequencer::RebaseStep>,
        options: integrate::RebaseOptions,
        expect_head: Oid,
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
    /// conditions are `StatusTold::answered`'s.
    Reword {
        oid: Oid,
        message: String,
        head: HeadSeen,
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
    Resolve {
        continuation: integrate::Continuation,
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
            } => rebase_interactive(session, upstream, steps, options, expect_head),
            Self::Squash { oid, head } => replaying(
                OperationKind::Squash,
                task(move |exec, repo, cancel| async move {
                    head_stands(&exec, &repo, &head, Holds::Branch, &cancel).await?;
                    let edit = sequencer::Edit::SquashIntoParent;
                    let plan =
                        sequencer::plan_edit(&exec, &repo.workdir, oid, edit, &cancel).await?;
                    session.run_plan_told(&exec, &repo, &plan, &cancel).await
                }),
            ),
            Self::Drop { oid, head } => replaying(
                OperationKind::Drop,
                task(move |exec, repo, cancel| async move {
                    head_stands(&exec, &repo, &head, Holds::Branch, &cancel).await?;
                    let edit = sequencer::Edit::Drop;
                    let plan =
                        sequencer::plan_edit(&exec, &repo.workdir, oid, edit, &cancel).await?;
                    session.run_plan_told(&exec, &repo, &plan, &cancel).await
                }),
            ),
            Self::Reword { oid, message, head } => reword(session, oid, message, head),
            Self::CherryPick { oid, head } => replaying(
                OperationKind::CherryPick,
                task(move |exec, repo, cancel| async move {
                    head_stands(&exec, &repo, &head, Holds::Branch, &cancel).await?;
                    let revs = [oid.to_hex()];
                    let landing =
                        integrate::cherry_pick(&exec, &repo.workdir, &revs, &cancel).await?;
                    session.note_landing(landing);
                    Ok(())
                }),
            ),
            Self::Revert { oid, head } => replaying(
                OperationKind::Revert,
                task(move |exec, repo, cancel| async move {
                    head_stands(&exec, &repo, &head, Holds::Branch, &cancel).await?;
                    let revs = [oid.to_hex()];
                    let landing = integrate::revert(&exec, &repo.workdir, &revs, &cancel).await?;
                    session.note_landing(landing);
                    Ok(())
                }),
            ),
            Self::Resolve { continuation } => resolve(session, continuation),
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

/// The row's ref as it stands now ([`row_ref_now`]).
struct RowRef {
    space: refs::RefNamespace,
    /// As the row spelled it.
    shown: String,
    /// The shortest name git reads as this ref alone (`%(refname:short)`:
    /// `heads/release` while a tag shares `release`).
    short: String,
    /// The commit it stands on, peeled as the row's listing peels it
    /// (`refs::RefEntry::commit_oid`); `None` where it is not here.
    at: Option<Oid>,
    /// The object it names itself: an annotated tag's own object, else
    /// [`Self::at`].
    object: Option<Oid>,
}

/// The ref the row `pressed` drew, read now; `None` for a row that drew
/// none, or one outside the namespaces a row draws.
async fn row_ref_now(
    exec: &GitExecutor,
    repo: &RepoInfo,
    pressed: &integrate::Pressed,
    cancel: &CancellationToken,
) -> Result<Option<RowRef>, GitError> {
    let Some((full, (space, shown))) = pressed
        .name
        .as_deref()
        .and_then(|full| Some((full, refs::RefNamespace::of(full)?)))
    else {
        return Ok(None);
    };
    // A full name starts `refs/`, so no `--end-of-options`; the pattern
    // also matches refs under it as a folder, which the name is not.
    let cmd = GitCommand::new()
        .cwd(&repo.workdir)
        .args([
            "for-each-ref",
            "--format=%(refname)%00%(refname:short)%00%(objectname)%00%(*objectname)",
        ])
        .arg(full);
    let out = exec.run(cmd, cancel).await?;
    let listed = out.stdout_utf8();
    let standing = listed.lines().find_map(|line| {
        let mut fields = line.split('\0');
        let (name, short, target, peeled) = (
            fields.next()?,
            fields.next()?,
            fields.next()?,
            fields.next()?,
        );
        let at = if peeled.is_empty() { target } else { peeled };
        (name == full).then(|| {
            let read = |hex: &str| Oid::from_hex_str(hex).ok();
            (short.to_string(), read(at), read(target))
        })
    });
    let (short, at, object) = standing.unwrap_or_default();
    Ok(Some(RowRef {
        space,
        shown: shown.to_string(),
        short,
        at,
        object,
    }))
}

/// What a merge hands git for the row `pressed`, and the ref it is merged
/// as: always an object, never a name — git reads a name again as it runs,
/// a carried merge's retry too (`session::build::integrate_carrying`), and
/// by then a ref of another kind can share it. The ref's own object while
/// it stands on the row's commit — an annotated tag's, which git merges as
/// it merges the tag by name —, else the row's commit; titled either way as
/// git titles a merge of the ref by name (`integrate::merge`), by the name
/// git reads as it alone where it is here (`heads/release` beside a tag
/// `release`). Where the ref stands once it landed is read then
/// ([`tell_if_row_moved`]).
async fn merge_target(
    exec: &GitExecutor,
    repo: &RepoInfo,
    pressed: &integrate::Pressed,
    cancel: &CancellationToken,
) -> Result<(String, Option<integrate::MergeName>), GitError> {
    let Some(now) = row_ref_now(exec, repo, pressed, cancel).await? else {
        return Ok((pressed.oid.to_hex(), None));
    };
    let rev = match now.object {
        Some(object) if now.at == Some(pressed.oid) => object,
        _ => pressed.oid,
    };
    let name = if now.short.is_empty() {
        now.shown
    } else {
        now.short
    };
    Ok((
        rev.to_hex(),
        Some(integrate::MergeName {
            space: now.space,
            name,
        }),
    ))
}

/// Tells a landed merge or rebase (`rebase`) of the row `pressed`, which
/// took the row's commit, where the row's branch or remote branch points to
/// another commit by then — moved since the press:
/// [`SessionEvent::RowRefMoved`]. A ref not in this clone (a tag only a
/// remote carries, one deleted since) is not told: the row's commit went in,
/// titled by the ref (`merge_target`), and nothing points elsewhere. Nor is
/// a tag standing elsewhere (user decision — ask before changing): a tag
/// once cut is next to never moved, and the graph draws a remote's reading
/// of one beside a tag here on another commit, so a tag here elsewhere is
/// no sign it moved. `now` is the ref read after the landing
/// ([`ref_after`]), as nothing holds it still before it.
fn tell_if_row_moved(
    session: &RepoSession,
    rebase: bool,
    pressed: &integrate::Pressed,
    now: RowRef,
) {
    let elsewhere = now.at.is_some_and(|at| at != pressed.oid);
    if now.space == refs::RefNamespace::Tag || !elsewhere {
        return;
    }
    session.sink.event(SessionEvent::RowRefMoved {
        rebase,
        space: now.space,
        name: now.shown,
        row: pressed.oid,
    });
}

/// The row `pressed`'s ref read once its write landed ([`row_ref_now`]);
/// `None` for a row that drew none, or a read that failed — which tells
/// nothing: the write landed.
async fn ref_after(
    exec: &GitExecutor,
    repo: &RepoInfo,
    pressed: &integrate::Pressed,
    cancel: &CancellationToken,
) -> Option<RowRef> {
    row_ref_now(exec, repo, pressed, cancel)
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "where the pressed row's ref stands after its write");
            None
        })
}

/// A merge of the row's commit ([`merge_target`]), told once it landed
/// where the row's ref stands elsewhere ([`tell_if_row_moved`]).
fn merge(
    session: Arc<RepoSession>,
    on: integrate::Pressed,
    options: integrate::MergeOptions,
    seen: HeadSeen,
) -> Planned {
    replaying(
        OperationKind::Merge,
        task(move |exec, repo, cancel| async move {
            head_stands(&exec, &repo, &seen, Holds::Branch, &cancel).await?;
            let (rev, named) = merge_target(&exec, &repo, &on, &cancel).await?;
            let what = Integrate::Merge {
                rev: &rev,
                named: named.as_ref(),
                options: &options,
            };
            let landing = integrate_carrying(&exec, &repo, &what, &cancel).await?;
            session.note_landing(landing);
            if let Some(now) = ref_after(&exec, &repo, &on, &cancel).await {
                tell_if_row_moved(&session, false, &on, now);
            }
            Ok(())
        }),
    )
}

/// A rebase onto the row's commit, handed to git as the commit — no name
/// for git to read again — and told once it landed where the row's ref
/// stands elsewhere ([`tell_if_row_moved`]).
fn rebase(
    session: Arc<RepoSession>,
    onto: integrate::Pressed,
    options: integrate::RebaseOptions,
    seen: HeadSeen,
) -> Planned {
    replaying(
        OperationKind::Rebase,
        task(move |exec, repo, cancel| async move {
            head_stands(&exec, &repo, &seen, Holds::Branch, &cancel).await?;
            let upstream = onto.oid.to_hex();
            let before = session.tips_before(&exec, &repo, &cancel).await?;
            let head = session.moving_off(&exec, &repo, &head(), &cancel).await?;
            let rewrite = Rewrite::Onto {
                upstream: &upstream,
                options: &options,
            };
            let landing = rewrite_carrying(&exec, &repo, &rewrite, &cancel).await?;
            session.note_landing(landing);
            session
                .record_rebase_group(&exec, &repo, before, &cancel)
                .await;
            session.tell_if_left(&exec, &repo, &head, &cancel).await;
            if let Some(now) = ref_after(&exec, &repo, &onto, &cancel).await {
                tell_if_row_moved(&session, true, &onto, now);
            }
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
) -> Planned {
    replaying(
        OperationKind::Rebase,
        task(move |exec, repo, cancel| async move {
            let state = opstate::detect(&exec, &repo.workdir, &cancel).await?;
            if state.any() {
                return Err(report::rewrite_while_standing(standing_name(&state)));
            }
            let before = session.tips_before(&exec, &repo, &cancel).await?;
            let head = session.moving_off(&exec, &repo, &head(), &cancel).await?;
            let replay = Replay::of(&upstream, &steps, options, expect_head)?;
            let landing =
                rewrite_carrying(&exec, &repo, &Rewrite::Replay(&replay), &cancel).await?;
            session.note_landing(landing);
            session
                .record_rebase_group(&exec, &repo, before, &cancel)
                .await;
            session.tell_if_left(&exec, &repo, &head, &cancel).await;
            Ok(())
        }),
    )
}

/// Holds to the branch alone: a commit landed on it since the press makes
/// the reword of what was its tip a replay under the newcomer — the
/// newcomer kept, as a reword of any commit below the tip keeps what is on
/// top.
fn reword(session: Arc<RepoSession>, oid: Oid, message: String, seen: HeadSeen) -> Planned {
    replaying(
        OperationKind::Reword,
        task(move |exec, repo, cancel| async move {
            head_stands(&exec, &repo, &seen, Holds::Branch, &cancel).await?;
            let head = commit::head_oid(&exec, &repo.workdir, &cancel).await?;
            if head == oid {
                let options = CommitOptions {
                    amend: true,
                    ..Default::default()
                };
                commit::commit(&exec, &repo, &message, options, &cancel).await?;
                session.note_index_committed();
                session.tell_if_left(&exec, &repo, &[head], &cancel).await;
                return Ok(());
            }
            let edit = sequencer::Edit::Reword(message);
            let plan = sequencer::plan_edit(&exec, &repo.workdir, oid, edit, &cancel).await?;
            session.run_plan_told(&exec, &repo, &plan, &cancel).await
        }),
    )
}

fn resolve(session: Arc<RepoSession>, continuation: integrate::Continuation) -> Planned {
    replaying(
        OperationKind::Resolve,
        task(move |exec, repo, cancel| async move {
            let (before, began) = match continuation {
                integrate::Continuation::Continue | integrate::Continuation::Skip => (
                    stopped_rebase_tips(&repo.git_dir),
                    rebase_began_on(&repo.git_dir),
                ),
                integrate::Continuation::Abort | integrate::Continuation::Quit => (None, None),
            };
            integrate::resolve_current(&exec, &repo.workdir, continuation, &cancel).await?;
            session
                .record_rebase_group(&exec, &repo, before, &cancel)
                .await;
            let began: Vec<Oid> = began.into_iter().collect();
            session.tell_if_left(&exec, &repo, &began, &cancel).await;
            Ok(())
        }),
    )
}
