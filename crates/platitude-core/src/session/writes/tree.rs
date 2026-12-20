//! What a write does to the files and to where HEAD stands: stage /
//! unstage / discard, commit, the moves — checkout and reset — and the
//! worktrees.

use super::super::build::{Landed, leave_operation, move_carrying, move_held};
use super::super::discard_record::{copy_for_reset, copy_of_choices, copy_of_partial};
use super::super::leaving::LeavingRef;
use super::super::ops_tree::moved_by;
use super::super::page_reads::PageRead;
use super::stop::{none_stands, stop_stands};
use super::*;
use crate::discards;
use crate::report::{ReportKind, StopPress};
use crate::worktrees::WorktreeOn;

/// A write to the index, the files, HEAD, or the worktrees.
pub enum TreeWrite {
    /// `git add` for whole files.
    StagePaths { paths: Vec<String> },
    /// `git add --all` for the whole working tree, untracked included.
    ///
    /// It names no file, so it holds to the operation `stop` saw, or to none
    /// ([`integrate::StopSeen`]): the conflicts of one stopped since would go
    /// in as resolved, their markers with them.
    StageAll { stop: integrate::StopSeen },
    /// `git add` over every path git reports as unmerged: the whole
    /// conflicted bucket marked resolved in one write.
    ///
    /// The set is read under the write lock, where the command runs: a list
    /// gathered in the UI predates the writes queued ahead, and a path that
    /// stopped being conflicted in between would be staged for real. The
    /// unstaged bucket beside it is not included. Held to `stop` as
    /// [`Self::StageAll`] is.
    StageConflicted { stop: integrate::StopSeen },
    /// Empties the index back to HEAD.
    ///
    /// `git reset` with no paths puts a stopped merge, pick or revert down
    /// with it, so it holds to the one `stop` saw, or to none
    /// ([`integrate::StopSeen`]).
    UnstageAll { stop: integrate::StopSeen },
    /// Removes whole files from the index.
    UnstagePaths { paths: Vec<String> },
    /// Discards a chosen set of rows as one queued write; a staged rename
    /// takes its source along, read from status inside the write
    /// ([`stage::with_old_names`]). What goes is copied first and put on the
    /// discard record once it went (`discards::copy`).
    DiscardChosen {
        choices: Vec<(String, stage::DiscardSide)>,
    },
    /// Throws away part of one file's unstaged diff (hunk / line level).
    /// The index keeps what is staged (see [`stage::discard_partial`]). The
    /// file is copied first, as [`Self::DiscardChosen`] copies.
    DiscardPartial {
        target: DiffTarget,
        selects: Vec<HunkSelect>,
        seen: u64,
    },
    /// [`Self::DiscardPartial`] for a part pressed while others on the same
    /// diff are in front of it (`stage::PressedOn`).
    DiscardPartialOn {
        target: DiffTarget,
        selects: Vec<HunkSelect>,
        on: stage::PressedOn,
    },
    /// Stages or unstages part of one file's diff (hunk / line level).
    /// `seen` is the fingerprint the selection's diff arrived with
    /// ([`SessionEvent::DiffLoaded`]).
    ApplyPartial {
        target: DiffTarget,
        selects: Vec<HunkSelect>,
        seen: u64,
    },
    /// [`Self::ApplyPartial`] for a part pressed while others on the same
    /// diff are in front of it in the queue (`stage::PressedOn`): what lets a
    /// reader press hunk after hunk without waiting for each one's write and
    /// read, so they join one burst (`session::write`).
    ApplyPartialOn {
        target: DiffTarget,
        selects: Vec<HunkSelect>,
        on: stage::PressedOn,
    },
    /// Commits the index (or amends HEAD — which moves the branch off the
    /// commit it replaces, told to the discard log where that went).
    ///
    /// Either way git takes the index whole, and the status that leaves is
    /// told as git answers, ahead of the reads behind the write
    /// (`RepoSession::note_index_committed`) — where one can be told: the
    /// conditions are `StatusTold::answered`'s.
    ///
    /// Onto the branch `head` saw, whatever landed on it since — detached,
    /// onto the commit it saw —, or not at all ([`HeadSeen`]): a commit
    /// lands on whatever HEAD is on. An amend holds to the commit on a
    /// branch too — it replaces whichever commit HEAD is on, and the box
    /// showed that one's message.
    ///
    /// Under the operation `stop` saw standing — under none where it saw
    /// none — or not at all ([`integrate::StopSeen`]): git finishes whichever
    /// merge, pick or revert stands, and the message was typed for what the
    /// box showed.
    Commit {
        message: String,
        options: CommitOptions,
        head: HeadSeen,
        stop: integrate::StopSeen,
    },
    /// Moves HEAD, taking uncommitted work along (デザイン規約
    /// §未コミット変更がある状態での移動).
    ///
    /// One command where git carries the changes; where it refuses
    /// (touching nothing), the long way — stash, move, put back. Nothing is
    /// asked first: the refusal proved the repository untouched, and every
    /// outcome of the long way is one the stash can undo.
    ///
    /// Three landings, each plain git's screen: put back clean (the entry
    /// goes); the put-back conflicts (marked files, and the entry stays —
    /// git's rule, which the screen already says: STASHES counts one more
    /// and the log carries git's `The stash entry is kept in case you need
    /// it again.`, so nothing more is said); untracked files left behind
    /// (the tracked part carried, the rest still in the stash, git's words
    /// in the log). Through a stash rather than `switch --merge`: the
    /// staged/unstaged split survives (`--index`), and a conflict leaves the
    /// entry as the way back. Whoever wants the work left behind stashes
    /// first (the toolbar's `stash`): a choice on the move would make every
    /// move a question.
    ///
    /// A move off a detached HEAD's own commits, or one that takes a branch
    /// off its commits (`ForceCreate`), is told to the discard log.
    Checkout { target: CheckoutTarget },
    /// Puts the operation standing in the way down (`build::leave_operation`)
    /// and then moves.
    ///
    /// One write, so nothing can start the move mid-way and nobody can
    /// answer the question twice. Each command stands in the log on its own
    /// line (デザイン規約 §進行中の操作から出る).
    ///
    /// `stop` is the operation the question showed as it was answered: where
    /// another one stands by the write's turn, or that one stands elsewhere,
    /// the move is refused with nothing touched ([`integrate::StopSeen`]).
    CheckoutLeavingOperation {
        target: CheckoutTarget,
        stop: integrate::StopSeen,
    },
    /// Moves a local branch onto `start` and lands on it. A branch that fell
    /// behind is a fast-forward and simply moves, and one that stands there
    /// is only landed on; one holding commits `start` does not stops with
    /// [`SessionEvent::MoveNeedsAsk`] and how many they are, nothing touched.
    ///
    /// `leaving` is [`Self::CheckoutLeavingOperation`]'s agreement by its
    /// stop, `None` where nothing was agreed to, and spent **after** the
    /// check: a move that has to ask leaves the operation standing, so a
    /// reader who walks away from `Move <branch> to <remote branch>?` still
    /// has their cherry-pick.
    ///
    /// `agreed` is the answer to that question: the branch's tip and the
    /// commit it moves onto as the question showed them ([`MoveSeen`]),
    /// `None` before it is asked. Agreed, the move lands on the commit the
    /// question showed, whatever the branch and the start hold by then: the
    /// answer was to move there, losing what that loses (user decision — ask
    /// before changing). Commits written to the branch from outside after the
    /// question showed it — while it stood (a commit, an amend, a rebase from
    /// a terminal) or while the move was on its way — go with the move and
    /// are said once it landed (`SessionEvent::MoveRanOver`), and a start
    /// that moved on is asked about then: whether to follow it (user decision
    /// — ask before changing). Every move holds to the tip it read
    /// (`build::move_held`), save the branch HEAD stands on, which git has no
    /// held move for ([`CheckoutTarget::ForceCreate`]): a branch moved under
    /// it is read again, an agreed move then going on, an unasked one weighed
    /// again and asked about if it takes something now. Moved under twice, it
    /// asks whatever it takes.
    CheckoutMovingBranch {
        local: String,
        start: String,
        leaving: Option<integrate::StopSeen>,
        agreed: Option<MoveSeen>,
    },
    /// Moves the current branch to `at`, carrying the index and the working
    /// tree as far as `mode` says. `ResetMode::Hard` destroys uncommitted
    /// work, so the UI asks before sending that one — and what it destroys
    /// is copied first and put on the discard record with the move
    /// (`discard_record::copy_for_reset`) — a tracked change the copy could
    /// not take, or a file needing Git LFS where git cannot run it that the
    /// commit would put back, turns it down before git runs
    /// (`RepoSession::hold_reset`).
    /// `head` is held to the commit as well as the branch: what the press
    /// takes off the branch was weighed from there ([`HeadSeen`]).
    ///
    /// Offered with no operation standing (`menu::Why::StoppedOperation`), so
    /// one that stands by its turn refuses it, whatever the press saw: git
    /// takes a merge, a pick or a revert down with the reset and says
    /// nothing, and moves HEAD under a rebase ([`branch::reset`]).
    Reset {
        at: Oid,
        mode: branch::ResetMode,
        head: HeadSeen,
    },
    /// Makes a new worktree at `path` with `on` out in it (`git worktree
    /// add`). `name` is the worktree as the screen names it, for a refusal's
    /// heading ([`crate::worktrees::add`]).
    ///
    /// The graph is read again behind it — a new branch is a new chip — and
    /// the worktree listing that follows every such write brings the
    /// worktree's row.
    AddWorktree {
        path: String,
        on: WorktreeOn,
        name: String,
    },
    /// Takes another worktree off the disk (`git worktree remove`), the
    /// branch it had out left where it is. `name` is the worktree as the
    /// screen names it, for a refusal's heading
    /// ([`crate::worktrees::remove`]). Where it was and what it had out go on
    /// the discard record (`discards::record`) — also when the removal
    /// failed past git's point of no return: a folder it could not delete
    /// (one a program has open on Windows) fails it after git has taken the
    /// worktree's own HEAD and reflog. A worktree on no commit yet takes
    /// nothing.
    ///
    /// No read of this session is such a program: none stands in the folder
    /// while git deletes it, the rows' (`RepoSession::carried_pass`,
    /// `session::removals`) or the pane's (`session::folders`).
    ///
    /// Moves no ref, so the refs are read first and the tree only where they
    /// moved; the listing behind it frees the branch
    /// (`AfterWrite::Worktrees`).
    ///
    /// Gone at the press, as a deleted name is (デザイン規約
    /// §消す操作は先に画面から消す): from every listing until git has answered
    /// (`session::removals` — a folder can take minutes to delete, and a tab
    /// opened meanwhile lists it), from the joins at once
    /// (`RepoSession::note_worktrees_going`), and the commits only a
    /// branchless one held from the graph (`session::leaving`).
    RemoveWorktree { path: String, name: String },
    /// Renames a worktree's folder (`git worktree move`), `to` beside it in
    /// the same parent. `name` is the worktree as the screen names it, for a
    /// refusal's heading ([`crate::worktrees::move_to`]).
    ///
    /// The worktree this session stands in moves too, once the session has
    /// stood down (`RepoSession::stand_down`): Windows will not rename a
    /// folder a process stands in, and every read here stands in it. git
    /// then runs from the repository's own directory, and nothing is read
    /// behind it — the tab stands in the folder's new place, or back in its
    /// old one, on a session of its own — refused or not, since the session
    /// stands down before anything is asked. The boxes turn down every name
    /// that cannot be taken before the press, so a refusal here is the rare
    /// one.
    ///
    /// Another worktree moves while no read of this session stands in it: the
    /// rows' (`RepoSession::carried_pass`) and the pane's
    /// (`session::folders`).
    ///
    /// Moves no ref; the listing behind it names the folder anew
    /// (`AfterWrite::Worktrees`). Its footprint is everything: the tab
    /// stands again behind it.
    MoveWorktree {
        from: String,
        to: String,
        name: String,
    },
}

/// The two commits a `Move <branch> to <remote branch>?` question showed
/// ([`TreeWrite::CheckoutMovingBranch`]): the branch's tip, and the commit
/// the move puts it on. The answer holds to both — a count alone would
/// take a branch amended or rebased while the question stood off commits
/// it never showed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MoveSeen {
    pub tip: Oid,
    pub onto: Oid,
}

/// The index and the files.
fn tree_only() -> Footprint {
    Footprint::of([Scope::Tree])
}

/// A write that leaves HEAD's branch on another commit, and the tree.
fn moving_head() -> Footprint {
    Footprint::of([Scope::Tree, Scope::Head])
}

/// What a move landing on `local` may change: the tree, where HEAD stands
/// and so which branch's settings are HEAD's, which branch the worktree has
/// out, the stash a carry goes through, and the branch landed on — made (set
/// to track what it was made from), moved or only taken out.
fn moving_to(local: &str) -> Footprint {
    Footprint::of([
        Scope::Tree,
        Scope::Head,
        Scope::BranchOut,
        Scope::Stash,
        Scope::BranchTip(local.to_string()),
        Scope::BranchConfig(local.to_string()),
    ])
}

/// The branch a move to `target` lands on.
fn landing_of(target: &CheckoutTarget) -> &str {
    match target {
        CheckoutTarget::Branch { name } => name,
        CheckoutTarget::Create { local, .. } | CheckoutTarget::ForceCreate { local, .. } => local,
    }
}

impl TreeWrite {
    pub(super) fn plan(self, s: &Arc<RepoSession>) -> Planned {
        let s = Arc::clone(s);
        match self {
            Self::StagePaths { paths } => staging(
                OperationKind::Stage,
                task(move |exec, repo, cancel| async move {
                    stage::stage_paths(&exec, &repo.workdir, &paths, &cancel).await
                }),
            ),
            Self::StageAll { stop } => staging(
                OperationKind::Stage,
                task(move |exec, repo, cancel| async move {
                    stop_stands(&exec, &repo, &stop, StopPress::Stage, &cancel).await?;
                    stage::stage_all(&exec, &repo.workdir, &cancel).await
                }),
            ),
            Self::StageConflicted { stop } => staging(
                OperationKind::Stage,
                task(move |exec, repo, cancel| async move {
                    let held = stop_stands(&exec, &repo, &stop, StopPress::Stage, &cancel);
                    // None left — the bucket emptied while queued — is no
                    // failure.
                    stage::stage_conflicted(&exec, &repo.workdir, held, &cancel)
                        .await
                        .map(drop)
                }),
            ),
            // It takes `MERGE_HEAD` and its kin away (measured). HEAD stays
            // where it is (`Scope::Operation` alone).
            Self::UnstageAll { stop } => Planned::new(
                OperationKind::Unstage,
                AfterWrite::Tree,
                Footprint::of([Scope::Tree, Scope::Operation]),
                task(move |exec, repo, cancel| async move {
                    let held = stop_stands(&exec, &repo, &stop, StopPress::Unstage, &cancel);
                    stage::unstage_all(&exec, &repo.workdir, held, &cancel).await
                }),
            ),
            Self::UnstagePaths { paths } => staging(
                OperationKind::Unstage,
                task(move |exec, repo, cancel| async move {
                    stage::unstage_paths(&exec, &repo.workdir, &paths, &cancel).await
                }),
            ),
            Self::DiscardChosen { choices } => staging(
                OperationKind::Discard,
                task(move |exec, repo, cancel| async move {
                    let rows =
                        stage::with_old_names(&exec, &repo.workdir, &choices, &cancel).await?;
                    let copied = copy_of_choices(&exec, &repo, &rows, &cancel).await?;
                    let done = stage::discard_rows(&exec, &repo.workdir, &rows, &cancel).await;
                    s.record_copied(&exec, &repo, copied, done, &cancel).await
                }),
            ),
            Self::DiscardPartial {
                target,
                selects,
                seen,
            } => discard_part(s, target, selects, Pressed::Seen(seen)),
            Self::DiscardPartialOn {
                target,
                selects,
                on,
            } => discard_part(s, target, selects, Pressed::On(on)),
            Self::ApplyPartial {
                target,
                selects,
                seen,
            } => staging(
                OperationKind::Stage,
                task(move |exec, repo, cancel| async move {
                    stage::apply_partial(&exec, &repo, &target, &selects, seen, &cancel).await
                }),
            ),
            Self::ApplyPartialOn {
                target,
                selects,
                on,
            } => staging(
                OperationKind::Stage,
                task(move |exec, repo, cancel| async move {
                    stage::apply_partial_on(&exec, &repo, &target, &selects, &on, &cancel).await
                }),
            ),
            Self::Commit {
                message,
                options,
                head,
                stop,
            } => commit(s, message, options, head, stop),
            Self::Checkout { target } => checkout(s, target, None),
            Self::CheckoutLeavingOperation { target, stop } => checkout(s, target, Some(stop)),
            Self::CheckoutMovingBranch {
                local,
                start,
                leaving,
                agreed,
            } => checkout_moving_branch(s, local, start, leaving, agreed),
            Self::Reset { at, mode, head } => reset(s, at, mode, head),
            Self::AddWorktree { path, on, name } => add_worktree(s, path, on, name),
            Self::RemoveWorktree { path, name } => remove_worktree(s, path, name),
            Self::MoveWorktree { from, to, name } => move_worktree(s, from, to, name),
        }
    }
}

/// A write of `kind` to the index and the files alone, read behind as one.
fn staging(kind: OperationKind, task: Task) -> Planned {
    Planned::new(kind, AfterWrite::Tree, tree_only(), task)
}

/// What a part's press was made against: the diff's fingerprint, or the
/// parts in front of it on the same diff.
enum Pressed {
    Seen(u64),
    On(stage::PressedOn),
}

/// A part of one file's unstaged diff thrown away, copied first as a whole
/// file's discard is.
fn discard_part(
    s: Arc<RepoSession>,
    target: DiffTarget,
    selects: Vec<HunkSelect>,
    pressed: Pressed,
) -> Planned {
    staging(
        OperationKind::Discard,
        task(move |exec, repo, cancel| async move {
            let copied = copy_of_partial(&exec, &repo, &target, &selects, &cancel).await?;
            let done = match &pressed {
                Pressed::Seen(seen) => {
                    stage::discard_partial(&exec, &repo, &target, &selects, *seen, &cancel).await
                }
                Pressed::On(on) => {
                    stage::discard_partial_on(&exec, &repo, &target, &selects, on, &cancel).await
                }
            };
            s.record_copied(&exec, &repo, copied, done, &cancel).await
        }),
    )
}

fn commit(
    s: Arc<RepoSession>,
    message: String,
    options: CommitOptions,
    seen: HeadSeen,
    stop: integrate::StopSeen,
) -> Planned {
    use super::head::{Asked, Holds, head_stands};
    Planned::new(
        OperationKind::Commit,
        AfterWrite::Graph,
        moving_head(),
        task(move |exec, repo, cancel| async move {
            let (holds, asked) = if options.amend {
                (Holds::Tip, Asked::Amend)
            } else {
                (Holds::Branch, Asked::Commit)
            };
            let before = if options.amend {
                s.moving_off(&exec, &repo, &["HEAD".to_string()]).await?
            } else {
                Vec::new()
            };
            let held = async {
                head_stands(&exec, &repo, &seen, holds, asked, &cancel).await?;
                stop_stands(&exec, &repo, &stop, asked.press(), &cancel).await
            };
            commit::commit(&exec, &repo, &message, options, held, &cancel).await?;
            s.note_index_committed();
            s.owe_page(PageRead::LeftBehind(before));
            Ok(())
        }),
    )
}

/// A move to `target`, putting the stop `leaving` names down first.
fn checkout(
    s: Arc<RepoSession>,
    target: CheckoutTarget,
    leaving: Option<integrate::StopSeen>,
) -> Planned {
    Planned::new(
        OperationKind::Checkout,
        AfterWrite::Graph,
        moving_to(landing_of(&target)),
        task(move |exec, repo, cancel| async move {
            if let Some(stop) = &leaving {
                leave_operation(&exec, &repo, stop, landing_of(&target), &cancel).await?;
            }
            // Read after the operation is put down: what it had made so far
            // is no part of the log (`discards`).
            let before = s.moving_off_by(&exec, &repo, &target, &cancel).await?;
            let Landed { rest, .. } = move_carrying(&exec, &repo, &target, &cancel).await?;
            s.owe_page(PageRead::LeftBehind(before));
            let CheckoutTarget::Create { local, reading, .. } = &target else {
                return s.answer_landed(rest);
            };
            let tracked = s.track_landed(&exec, &repo, local, reading, &cancel).await;
            s.answer_landed(rest.and(tracked))
        }),
    )
}

impl RepoSession {
    /// Sets a branch made and landed on off a reading to track it, after the
    /// move ([`CheckoutTarget::Create`]), whatever failed behind that
    /// (`build::Landed`): the one step the remotes' configuration decides,
    /// taken once nothing is left for it to undo.
    /// Turned down — no one remote fetches the reading —, the branch stays
    /// as it landed, with no upstream, and the page is told whose the
    /// reading is ([`PageRead::NotTracked`]).
    pub(in crate::session) async fn track_landed(
        &self,
        exec: &GitExecutor,
        repo: &RepoInfo,
        local: &str,
        reading: &crate::remote::TrackingRef,
        cancel: &CancellationToken,
    ) -> Result<(), GitError> {
        if branch::track(exec, &repo.workdir, local, reading, cancel).await?
            == branch::Tracking::Set
        {
            return Ok(());
        }
        self.owe_page(PageRead::NotTracked {
            local: local.to_string(),
            reading: reading.clone(),
        });
        Ok(())
    }
}

fn checkout_moving_branch(
    session: Arc<RepoSession>,
    local: String,
    start: String,
    leaving: Option<integrate::StopSeen>,
    agreed: Option<MoveSeen>,
) -> Planned {
    Planned::new(
        OperationKind::Checkout,
        AfterWrite::Graph,
        moving_to(&local),
        task(move |exec, repo, cancel| async move {
            // The branch's own ref: a tag of the same name would answer
            // first for the bare name (gitrevisions looks in `refs/tags/`
            // before `refs/heads/`). This one count decides both whether to
            // ask (zero moves) and the `lost` the question shows (pinned
            // beside a same-named tag by
            // `moved_branch::a_move_that_has_to_ask_counts_what_the_branch_loses`,
            // and by `a_move_that_takes_nothing_off_the_branch_lands_on_it`).
            let own = format!("refs/heads/{local}");
            // Held moves the branch moved under. Read again after one; a
            // second asks whatever it takes, so the move is not taken again
            // for as long as something outside keeps writing the branch.
            let mut under = 0;
            loop {
                let (tip, start_at) =
                    commit::two_commits(&exec, &repo.workdir, &own, &start, &cancel).await?;
                // Onto the commit the answer agreed to, wherever the start
                // stands now; onto where the start stands before an answer.
                let onto = agreed.map_or(start_at, |shown| shown.onto);
                let seen = MoveSeen { tip, onto };
                let lost = commit::count_beyond(
                    &exec,
                    &repo.workdir,
                    &tip.to_hex(),
                    &onto.to_hex(),
                    &cancel,
                )
                .await?;
                if (lost > 0 && agreed.is_none()) || under > 1 {
                    session.sink.event(SessionEvent::MoveNeedsAsk {
                        local,
                        start,
                        lost,
                        seen,
                        follow: false,
                    });
                    return Ok(());
                }
                if let Some(stop) = &leaving {
                    leave_operation(&exec, &repo, stop, &local, &cancel).await?;
                }
                // Onto the commit weighed here: a fetch moving `start`
                // meanwhile does not carry the branch past it. A branch
                // standing there is not moved, so nothing of it is written
                // over.
                let moves = tip != onto;
                let target = if moves {
                    CheckoutTarget::ForceCreate {
                        local: local.clone(),
                        start: onto,
                    }
                } else {
                    CheckoutTarget::Branch {
                        name: local.clone(),
                    }
                };
                let moved = moved_by(&exec, &repo, &target, &cancel).await?;
                let before = session.moving_off(&exec, &repo, &moved.revs).await?;
                let on_head = moved.on.as_deref() == Some(own.as_str());
                let landed = if on_head {
                    // The branch HEAD stands on: one switch moves the files
                    // and the branch, holding to no tip. What moves it from
                    // outside is a write in this same worktree within the
                    // same few processes.
                    Some(move_carrying(&exec, &repo, &target, &cancel).await?)
                } else {
                    move_held(&exec, &repo, &local, tip, onto, &cancel).await?
                };
                let Some(Landed { rest, .. }) = landed else {
                    under += 1;
                    continue;
                };
                session.owe_page(PageRead::LeftBehind(before));
                if moves {
                    // Beyond the tip the answer was shown, or the one read
                    // where none was asked for.
                    let seen = MoveSeen {
                        tip: agreed.map_or(tip, |shown| shown.tip),
                        onto,
                    };
                    session.owe_page(PageRead::WroteOver {
                        local: local.clone(),
                        seen,
                    });
                }
                session.owe_page(PageRead::StartMovedOn {
                    local,
                    start,
                    landed: onto,
                });
                return session.answer_landed(rest);
            }
        }),
    )
}

fn reset(s: Arc<RepoSession>, at: Oid, mode: branch::ResetMode, seen: HeadSeen) -> Planned {
    Planned::new(
        OperationKind::Reset,
        AfterWrite::Graph,
        moving_head(),
        task(move |exec, repo, cancel| async move {
            use super::head::{Asked, Holds, head_stands};
            let rev = at.to_hex();
            let copied = match mode {
                branch::ResetMode::Hard => {
                    let copied = copy_for_reset(&exec, &repo, &rev, &cancel).await?;
                    let asked = Asked::Reset.word();
                    s.hold_reset(&exec, &repo.workdir, &rev, copied.as_ref(), asked, &cancel)
                        .await?;
                    copied
                }
                _ => None,
            };
            let before = s.moving_off(&exec, &repo, &["HEAD".to_string()]).await?;
            // The copy of a reset refused from here on goes on no record:
            // nothing was taken.
            head_stands(&exec, &repo, &seen, Holds::Tip, Asked::Reset, &cancel).await?;
            none_stands(&exec, &repo, StopPress::Reset, &cancel).await?;
            let done = branch::reset(&exec, &repo.workdir, &rev, mode, &cancel).await;
            let done = s.record_copied(&exec, &repo, copied, done, &cancel).await;
            if done.is_ok() {
                s.owe_page(PageRead::LeftBehind(before));
            }
            done
        }),
    )
}

fn add_worktree(s: Arc<RepoSession>, path: String, on: WorktreeOn, name: String) -> Planned {
    // The worktree list, and the branch it takes out — made for it, or an
    // existing one held from here on.
    let branch = match &on {
        WorktreeOn::NewBranch { name, .. }
        | WorktreeOn::Branch(name)
        | WorktreeOn::Tracking { local: name, .. } => name.clone(),
    };
    Planned::new(
        OperationKind::Worktree,
        AfterWrite::Graph,
        Footprint::of([
            Scope::Worktrees,
            Scope::BranchTip(branch.clone()),
            Scope::BranchConfig(branch),
        ]),
        task(move |exec, repo, cancel| async move {
            let made =
                crate::worktrees::add(&exec, &repo.workdir, &path, &on, &name, &cancel).await;
            let WorktreeOn::Tracking { local, reading, .. } = &on else {
                return made;
            };
            // git keeps the worktree over its hook's no, and the branch made
            // for it (`worktrees::add`).
            let kept = |failed: &GitError| {
                failed
                    .report()
                    .is_some_and(|report| report.kind == ReportKind::WorktreeHookFailed)
            };
            if made.as_ref().is_err_and(|failed| !kept(failed)) {
                return made;
            }
            let tracked = s.track_landed(&exec, &repo, local, reading, &cancel).await;
            made.and(tracked)
        }),
    )
}

fn remove_worktree(s: Arc<RepoSession>, path: String, name: String) -> Planned {
    let removal = super::super::removals::Removal::begin(&path, &s);
    // Before the write is sent: answered first, its own listing would be
    // noted over by the older one in hand.
    s.note_worktrees_going();
    let leaving = s.resolve_leaving(&[LeavingRef::Worktree(&path)]);
    let removes = vec![Removed::Worktree(path.clone())];
    Planned::new(
        OperationKind::Worktree,
        AfterWrite::Worktrees,
        Footprint::of([Scope::Worktrees]),
        task(move |exec, repo, cancel| async move {
            // The reads standing in the folder are waited out. The rows' go
            // on at once, since git can be at a large folder for minutes:
            // with the removal under way none of them is this worktree's.
            // The pane's wait until git has answered.
            if let Some(turn) = s.carried_pass.hold().await {
                s.run_carried_owed(turn);
            }
            let folder = s.folders.clear(PathBuf::from(&path)).await;
            let listed = crate::worktrees::load(&exec, &repo.workdir, &cancel).await?;
            let before = listed
                .into_iter()
                .find(|entry| same_path_key(&entry.path) == same_path_key(&path));
            let done = crate::worktrees::remove(&exec, &repo.workdir, &path, &name, &cancel).await;
            // git has answered: what it left is the listings' to say and
            // the pane's to read, a refusal's worktree included.
            drop(removal);
            drop(folder);
            let gone = match &done {
                Ok(()) => true,
                Err(_) => crate::worktrees::load(&exec, &repo.workdir, &cancel)
                    .await
                    .is_ok_and(|listed| {
                        listed
                            .iter()
                            .all(|entry| same_path_key(&entry.path) != same_path_key(&path))
                    }),
            };
            let head = before
                .as_ref()
                .and_then(|entry| entry.head_hex.as_deref())
                .and_then(|hex| Oid::from_hex_str(hex).ok());
            if let (true, Some(head)) = (gone, head) {
                let branch = before.as_ref().and_then(|entry| entry.branch.as_deref());
                let written = discards::record_worktree_remove(
                    &exec,
                    &repo.workdir,
                    &repo.git_dir,
                    &path,
                    branch,
                    &head,
                    &cancel,
                )
                .await;
                s.recorded(written);
            }
            done
        }),
    )
    .taking(removes, leaving)
}

fn move_worktree(s: Arc<RepoSession>, from: String, to: String, name: String) -> Planned {
    let key = |path: &str| format!("{}{}", crate::hiding::WORKTREES, same_path_key(path));
    let standing = s
        .workdir()
        .is_some_and(|here| same_path_key(&here.to_string_lossy()) == same_path_key(&from));
    Planned::new(
        OperationKind::Worktree,
        AfterWrite::Worktrees,
        Footprint::everything(),
        task(move |exec, repo, cancel| async move {
            let rename = async |there: &Path| {
                let moved = async {
                    crate::worktrees::move_to(&exec, there, &from, &to, &name, &cancel)
                        .await
                        .map(|()| key(&to))
                };
                s.rules.renaming(key(&from), moved).await
            };
            if !standing {
                // No read stands in the folder while it is moved: a git in it
                // is what Windows refuses the rename for. The reads under way
                // are waited out. Of the ones asked for meanwhile, a pass over
                // the rows runs after the move, a paced one is planned again
                // by its pace, and the pane's go where the folder went.
                let rows = s.carried_pass.hold().await;
                let folder = s.folders.clear(PathBuf::from(&from)).await;
                let moved = rename(&repo.workdir).await;
                if moved.is_ok() {
                    folder.went(PathBuf::from(&to));
                }
                if let Some(turn) = rows {
                    s.run_carried_owed(turn);
                }
                return moved;
            }
            // Before anything can turn the rename down: every answer from
            // here comes from a session that stood down, so the tab stands
            // again on each (`RepoPage.absorbWorktreeMove`). A run whose end
            // was not told may stand in the folder still: git is asked all
            // the same, and turns the rename down in its own words if one
            // does (`was not renamed`).
            if let Err(untold) = s.stand_down().await {
                tracing::warn!(%untold, "moving a worktree a run of this tab may stand in");
            }
            let Some(common) = repo.common_dir() else {
                return Err(GitError::Rejected {
                    message: "the repository's own directory is not known".to_string(),
                });
            };
            rename(common).await
        }),
    )
}
