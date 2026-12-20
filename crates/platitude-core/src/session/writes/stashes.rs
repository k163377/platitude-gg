//! The writes that move work onto and off the stash, and the rename git has
//! no command for. The round trip a switch makes *through* the stash is
//! `session::stash_round`.
//!
//! All answer under [`OperationKind::Stash`], so only the id says which
//! press an answer belongs to — an apply pressed just before a pop answers
//! first ([`crate::operation`]).
//!
//! **An entry is named by its commit, and acted on by it as the write
//! runs** (the `stash` module doc): the writes queued ahead of it, and
//! another worktree's or program's on the same list, renumber the entries
//! behind the one they take, so the number the screen showed can name
//! another entry by then.

use super::super::leaving::LeavingRef;
use super::super::stash_landing::{Landed, apply_entry};
use super::stop::stop_stands;
use super::*;
use crate::discards;
use crate::hiding::STASHES;
use crate::report::StopPress;

/// A write to the stash list.
pub enum StashWrite {
    /// Renames a stash entry — stored again under the new label, old entry
    /// dropped (git has no rename for one — see [`crate::stash::rename`]).
    /// `oid` is the entry the screen chose.
    Rename { oid: Oid, message: String },
    /// `git stash push`, over the whole working tree or only `paths`.
    ///
    /// Over the whole tree it puts a stopped merge, pick or revert down with
    /// the work, and of chosen files it takes what settles them, so it holds to
    /// the operation `stop` saw, or to none ([`integrate::StopSeen`]).
    Push {
        message: String,
        options: stash::PushOptions,
        paths: Vec<String>,
        stop: integrate::StopSeen,
    },
    /// `git stash pop` of the entry `oid` (drops the stash on success).
    ///
    /// A restore that conflicts is a landing: git keeps the entry, the
    /// conflicted file rows stand as an apply's would, and the entry kept is
    /// told ([`SessionEvent::StashTold`]). The exit code cannot tell that
    /// from a refusal that did nothing, so the index decides
    /// (`session::stash_landing`). One that would conflict in files holding
    /// work here is turned down with nothing written
    /// ([`report::stash_over_work`]).
    ///
    /// Its untracked files go in apart, once the rest has landed, and the
    /// entry is dropped only after (`stash_landing::apply_entry`): one left
    /// out keeps the entry too, and is told; so does work here staged for
    /// the apply that git would not unstage again.
    ///
    /// An entry the pop took from the list goes on the discard record
    /// (`discards::record`); one a conflict left there did not go.
    Pop { oid: Oid },
    /// `git stash apply` of the entry `oid` (keeps the stash). A restore
    /// that conflicts, and the untracked files, land as [`Self::Pop`]'s;
    /// its conflicts need no telling, the entry never leaving.
    Apply { oid: Oid },
    /// `git stash drop` of the entry `oid`; it goes on the discard record
    /// (`discards::record`). Its row leaves the graph at the press, with the
    /// commits only it held (`session::leaving`).
    Drop { oid: Oid },
}

/// The work moved back into the tree off the entry `oid`, taken off the
/// list. An apply leaves the list be: the tree alone.
fn popping(oid: Oid) -> Footprint {
    Footprint::of([Scope::Tree, Scope::StashEntry(oid)])
}

impl StashWrite {
    pub(super) fn plan(self, s: &Arc<RepoSession>) -> Planned {
        match self {
            Self::Rename { oid, message } => {
                let s = Arc::clone(s);
                Planned::new(
                    OperationKind::Stash,
                    AfterWrite::Graph,
                    Footprint::of([Scope::StashEntry(oid)]),
                    task(move |exec, repo, cancel| async move {
                        let key = |oid: Oid| format!("{STASHES}{}", oid.to_hex());
                        let renamed = async {
                            stash::rename(&exec, &repo.workdir, oid, &message, &cancel)
                                .await
                                .map(key)
                        };
                        s.rules.renaming(key(oid), renamed).await
                    }),
                )
            }
            Self::Push {
                message,
                options,
                paths,
                stop,
            } => Planned::new(
                OperationKind::Stash,
                AfterWrite::Graph,
                // The stopped merge's `MERGE_HEAD` goes with the work
                // (measured). HEAD stays where it is (`Scope::Operation`
                // alone).
                Footprint::of([Scope::Tree, Scope::Stash, Scope::Operation]),
                task(move |exec, repo, cancel| async move {
                    let stands = || stop_stands(&exec, &repo, &stop, StopPress::Stash, &cancel);
                    // Ahead of the untracked files' add too, so one that stands
                    // already is refused with the index not written.
                    stands().await?;
                    let dir = &repo.workdir;
                    stash::push(&exec, dir, &message, options, &paths, stands(), &cancel).await
                }),
            ),
            Self::Pop { oid } => pop(s, oid),
            Self::Apply { oid } => apply(s, oid),
            Self::Drop { oid } => drop_entry(s, oid),
        }
    }
}

fn apply(s: &Arc<RepoSession>, oid: Oid) -> Planned {
    let s = Arc::clone(s);
    Planned::new(
        OperationKind::Stash,
        AfterWrite::Graph,
        Footprint::of([Scope::Tree]),
        task(move |exec, repo, cancel| async move {
            // Still listed, or nothing is done (`report::stash_gone`): git
            // would apply a dropped entry's commit as well.
            stash::place(&exec, &repo.workdir, oid, &cancel).await?;
            let applied = apply_entry(&exec, &repo, oid, &cancel).await?;
            let told = if !applied.staged.is_empty() {
                Some(report::stash_left_staged(&applied.staged))
            } else if !applied.left.is_empty() {
                Some(report::stash_left_out(&applied.left))
            } else {
                None
            };
            if let Some(report) = told {
                s.sink.event(SessionEvent::StashTold {
                    operation: exec.operation(),
                    report,
                });
            }
            Ok(())
        }),
    )
}

fn pop(s: &Arc<RepoSession>, oid: Oid) -> Planned {
    let s = Arc::clone(s);
    Planned::new(
        OperationKind::Stash,
        AfterWrite::Graph,
        popping(oid),
        task(move |exec, repo, cancel| async move {
            let placed = stash::place(&exec, &repo.workdir, oid, &cancel).await?;
            let before = discards::stash_before(&exec, &repo.workdir, &placed, &cancel).await?;
            // A conflict keeps the entry, as git's own pop does, and so do
            // untracked files left out — the entry still holds them — and
            // work left staged. One landing tells one thing: work left
            // staged first, which nobody asked for.
            let applied = apply_entry(&exec, &repo, oid, &cancel).await?;
            let told = if !applied.staged.is_empty() {
                Some(report::stash_left_staged(&applied.staged))
            } else if !applied.left.is_empty() {
                Some(report::stash_left_out(&applied.left))
            } else if applied.landed == Landed::Conflicted {
                Some(report::stash_kept(&applied.conflicted))
            } else {
                None
            };
            let kept = told.is_some() || applied.landed == Landed::Conflicted;
            if let Some(report) = told {
                s.sink.event(SessionEvent::StashTold {
                    operation: exec.operation(),
                    report,
                });
            }
            if kept {
                return Ok(());
            }
            stash::drop_if_listed(&exec, &repo.workdir, oid, &cancel).await?;
            let written =
                discards::record_stash(&exec, &repo.workdir, &repo.git_dir, &before, true, &cancel)
                    .await;
            s.recorded(written);
            Ok(())
        }),
    )
}

fn drop_entry(s: &Arc<RepoSession>, oid: Oid) -> Planned {
    let leaving = s.resolve_leaving(&[LeavingRef::Stash(oid)]);
    let removes = vec![Removed::Stash(oid)];
    let s = Arc::clone(s);
    Planned::new(
        OperationKind::Stash,
        AfterWrite::Graph,
        Footprint::of([Scope::StashEntry(oid)]),
        task(move |exec, repo, cancel| async move {
            let placed = stash::place(&exec, &repo.workdir, oid, &cancel).await?;
            let before = discards::stash_before(&exec, &repo.workdir, &placed, &cancel).await?;
            stash::drop(&exec, &repo.workdir, &placed, &cancel).await?;
            let written = discards::record_stash(
                &exec,
                &repo.workdir,
                &repo.git_dir,
                &before,
                false,
                &cancel,
            )
            .await;
            s.recorded(written);
            Ok(())
        }),
    )
    .taking(removes, leaving)
}
