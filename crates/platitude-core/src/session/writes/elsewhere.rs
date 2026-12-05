//! The writes that take a turn in another worktree's order beside this
//! one's: another worktree's work applied here, and work thrown away
//! brought back to wherever it was thrown out of.

use super::super::carried_apply::apply_work;
use super::*;
use crate::discards;

/// A write that reads work out of another worktree or puts work into one.
pub enum ElsewhereWrite {
    /// Applies the uncommitted work of the worktree at `there` — as the
    /// worktree listing spells it (`Carried::path`) — to this one
    /// (`session::carried_apply`). It waits for any write a session open
    /// there has accepted first ([`Orders::Reading`]), so it never reads that
    /// tree half-written by one; it reads that tree as it stands when its
    /// turn comes.
    ApplyCarried { there: String },
    /// Brings back `parts` of one entry of the discard log, one after
    /// another — the whole entry and a single part alike — each part the
    /// record gave leaving a note that it is back. A part git refuses stops
    /// the rest, as the first step of a composite write does, and its
    /// refusal is the write's.
    ///
    /// Work goes back into the worktree it was thrown out of, which may be
    /// another than this session's: the restore waits its turn there too
    /// ([`Orders::Into`]), so a commit accepted there first does not take in
    /// what comes back. Everything is its footprint: it brings back any kind
    /// of thing.
    RestoreDiscard { parts: Vec<discards::Part> },
}

impl ElsewhereWrite {
    pub(super) fn plan(self, s: &Arc<RepoSession>) -> Planned {
        match self {
            Self::ApplyCarried { there } => {
                let source = there.clone();
                Planned::new(
                    OperationKind::Stash,
                    AfterWrite::Tree,
                    // The tree alone: the work comes through a stash commit
                    // nothing names (`discards::stash_of_work`), never the
                    // list.
                    Footprint::of([Scope::Tree]),
                    task(move |exec, repo, cancel| async move {
                        apply_work(&exec, &repo, &there, &cancel).await
                    }),
                )
                .in_orders(Orders::Reading(source))
            }
            Self::RestoreDiscard { parts } => {
                let into: Vec<PathBuf> = parts
                    .iter()
                    .filter_map(|part| match &part.restore {
                        discards::Restore::Changes { git_dir, .. } if !git_dir.is_empty() => {
                            Some(PathBuf::from(git_dir))
                        }
                        _ => None,
                    })
                    .collect();
                let s = Arc::clone(s);
                Planned::new(
                    OperationKind::Restore,
                    AfterWrite::Graph,
                    Footprint::everything(),
                    task(move |exec, repo, cancel| async move {
                        let mut restored = Vec::new();
                        let mut outcome = Ok(());
                        for part in &parts {
                            match discards::restore(&exec, &repo.workdir, &part.restore, &cancel)
                                .await
                            {
                                Ok(how) => restored.push(how),
                                Err(error) => {
                                    outcome = Err(error);
                                    break;
                                }
                            }
                            if let Some((record, at)) = part.record {
                                let noted = discards::record_restored(
                                    &exec,
                                    &repo.workdir,
                                    &repo.git_dir,
                                    &record,
                                    at,
                                    &cancel,
                                )
                                .await;
                                if let Err(error) = noted {
                                    s.fail("discard record", error);
                                }
                            }
                        }
                        if !restored.is_empty() {
                            s.sink.event(SessionEvent::DiscardsChanged { restored });
                        }
                        outcome
                    }),
                )
                .in_orders(Orders::Into(into))
            }
        }
    }
}
