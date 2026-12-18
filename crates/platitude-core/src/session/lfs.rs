//! What the band's `NO LFS` stands on: how many pending files need Git
//! LFS where git cannot run it (the app's `BandStateGroup.qml`) — which of
//! them a discard could not copy (`discards::copy`), the files whose
//! discard the screen warns of as one that cannot be brought back — and
//! every pending path git fails a press on for it (`lfs::runs_on`), which
//! the screen greys those presses by. A hard reset is judged afresh as it
//! runs ([`RepoSession::hold_reset`]): what the copy and the commit meet
//! then, not what the last status held.

use std::collections::HashSet;

use super::*;
use crate::lfs;
use crate::status::StatusItem;

/// What a status read carries about Git LFS.
#[derive(Clone, Default)]
pub(super) struct LfsNeeds {
    /// Pending files the tree still has to stage (`lfs::stages_content`)
    /// that need Git LFS where git cannot run it.
    pub(super) needed: usize,
    /// Of those, the ones `git add` refuses — `filter.lfs.required` is set
    /// — so a discard leaves them out of its copy. Empty where the filter
    /// is not required: git takes such a file whole.
    pub(super) not_copied: Arc<Vec<String>>,
    /// Every pending path — a staged rename's old name among them — that
    /// needs Git LFS where git cannot run it, its filter required:
    /// `not_copied`, and the files past the clean filter that a restore
    /// puts content back onto. Empty where the filter is not required.
    pub(super) stuck: Arc<Vec<String>>,
}

impl RepoSession {
    /// The reading this status carries. Read again where the tree moved
    /// (`moved`: status or a write, the line-ending marks' beat) or the
    /// last reading could not be had; otherwise the held one, asking again
    /// only whether Git LFS has arrived.
    ///
    /// An attribute or config edit that moves no status — a
    /// `.gitattributes` that is pending already, `info/attributes`,
    /// `filter.lfs.required` — is read on the next beat that moves one.
    pub(super) async fn lfs_needs(
        &self,
        workdir: &Path,
        status: &WorktreeStatus,
        moved: bool,
        cancel: &CancellationToken,
    ) -> LfsNeeds {
        let retry = self.lfs_unsettled.swap(false, Ordering::SeqCst);
        if moved || retry {
            self.settle_lfs_needs(workdir, status, cancel).await
        } else {
            self.recheck_lfs_needs(workdir, cancel).await
        }
    }

    /// Reads afresh. A reading that could not be had leaves the held one
    /// standing and is tried again on the next tick: the badge is what
    /// stops the whole file going in, and a reading of nothing would wait
    /// for the tree to move before it said so.
    async fn settle_lfs_needs(
        &self,
        workdir: &Path,
        status: &WorktreeStatus,
        cancel: &CancellationToken,
    ) -> LfsNeeds {
        match self.read_lfs_needs(workdir, status, cancel).await {
            Some(needs) => {
                *relock(&self.lfs_held) = needs.clone();
                needs
            }
            None => {
                self.lfs_unsettled.store(true, Ordering::SeqCst);
                relock(&self.lfs_held).clone()
            }
        }
    }

    /// The held reading, asking whether Git LFS has arrived only while it
    /// counts or names something — so an install is seen on the next tick
    /// with nothing else moving, at one process a tick in that state alone.
    async fn recheck_lfs_needs(&self, workdir: &Path, cancel: &CancellationToken) -> LfsNeeds {
        let held = relock(&self.lfs_held).clone();
        let holds = held.needed > 0 || !held.stuck.is_empty();
        if holds && self.lfs_answers(workdir, cancel).await == Some(true) {
            let none = LfsNeeds::default();
            *relock(&self.lfs_held) = none.clone();
            return none;
        }
        held
    }

    /// LFS first: where git runs it (Git for Windows carries it) nothing is
    /// ever counted, and that is asked once a session — the attributes of
    /// every pending path, a staged rename's old name among them, are read
    /// only where it is missing, in one `check-attr` a command line, and the
    /// config only where some path needs it. Nothing pending asks nothing,
    /// and the paths are gathered only once LFS is found missing. `None`
    /// where any of them could not be asked.
    async fn read_lfs_needs(
        &self,
        workdir: &Path,
        status: &WorktreeStatus,
        cancel: &CancellationToken,
    ) -> Option<LfsNeeds> {
        if status.items.is_empty() || self.lfs_answers(workdir, cancel).await? {
            return Some(LfsNeeds::default());
        }
        let paths: Vec<String> = status
            .items
            .iter()
            .flat_map(|item| {
                let old = match item {
                    StatusItem::Tracked {
                        orig_path: Some(old),
                        ..
                    } => Some(old.clone()),
                    _ => None,
                };
                std::iter::once(item.path().to_string()).chain(old)
            })
            .collect();
        let found = match lfs::filtered(&self.executor, workdir, &paths, cancel).await {
            Ok(found) => found,
            Err(e) => {
                if !e.is_cancelled() {
                    tracing::debug!(error = %e, "lfs attribute read failed");
                }
                return None;
            }
        };
        if found.is_empty() {
            return Some(LfsNeeds::default());
        }
        let required = match lfs::required(&self.executor, workdir, cancel).await {
            Ok(required) => required,
            Err(e) => {
                if !e.is_cancelled() {
                    tracing::debug!(error = %e, "lfs required read failed");
                }
                return None;
            }
        };
        let to_stage: HashSet<&str> = status
            .items
            .iter()
            .filter(|item| lfs::stages_content(item))
            .map(StatusItem::path)
            .collect();
        let staged: Vec<String> = found
            .iter()
            .filter(|path| to_stage.contains(path.as_str()))
            .cloned()
            .collect();
        Some(LfsNeeds {
            needed: staged.len(),
            not_copied: Arc::new(if required { staged } else { Vec::new() }),
            stuck: Arc::new(if required { found } else { Vec::new() }),
        })
    }

    /// Turns a `reset --hard` onto `rev` down before git runs it, where it
    /// would lose work no record keeps (`lfs::Press::HardReset`); `asked`
    /// names the write in the refusal.
    ///
    /// - A tracked file whose working-tree content the copy made for it
    ///   (`copied`) could not take — read off the copy itself, whatever the
    ///   commit and whatever the last status held: the reset would throw
    ///   the change away unrecorded. Turned down over Git LFS
    ///   (`ReportKind::NeedsLfs`) only where each such file needs it and
    ///   git fails it here ([`Self::lfs_lost`]); else over a copy git
    ///   refused, its words in the log (`ReportKind::CopyRefused`).
    /// - Else, where git fails a file needing Git LFS, a file the reset
    ///   would write through the filter (`lfs::smudged_by_reset`): git
    ///   deletes it and stops, the files before it written, HEAD and the
    ///   index where they were.
    ///
    /// An untracked file the copy could not take is the copy's alone, and
    /// goes through (`WorktreeModel::hard_reset_not_copied` in the app) —
    /// unless the reset writes that path through the filter.
    ///
    /// Where `git lfs version` answers and the filter fails all the same,
    /// only the copy finds it out: a tracked change is turned down as above,
    /// and a file the reset alone writes is left to git, which fails
    /// part-way.
    pub(super) async fn hold_reset(
        &self,
        exec: &GitExecutor,
        workdir: &Path,
        rev: &str,
        copied: Option<&crate::discards::Copied>,
        asked: &str,
        cancel: &CancellationToken,
    ) -> Result<(), GitError> {
        let left: Vec<String> = copied.map_or_else(Vec::new, |copied| {
            copied.tracked_left_out().map(str::to_string).collect()
        });
        let lost = self.lfs_lost(exec, workdir, cancel).await?;
        if !left.is_empty() {
            let over_lfs =
                lost && lfs::filtered(exec, workdir, &left, cancel).await?.len() == left.len();
            return Err(if over_lfs {
                crate::report::needs_lfs(asked, &left)
            } else {
                crate::report::copy_refused(asked, &left)
            });
        }
        if !lost {
            return Ok(());
        }
        let smudged = lfs::smudged_by_reset(exec, workdir, rev, cancel).await?;
        if smudged.is_empty() {
            return Ok(());
        }
        Err(crate::report::needs_lfs(asked, &smudged))
    }

    /// Whether git fails a file needing Git LFS here: its filter required
    /// and git unable to run it. Nothing is asked once git was seen to run
    /// it (Git for Windows carries it); else one config read, and `git lfs
    /// version` where the filter is required.
    async fn lfs_lost(
        &self,
        exec: &GitExecutor,
        workdir: &Path,
        cancel: &CancellationToken,
    ) -> Result<bool, GitError> {
        if self.lfs_runs.peek(|runs| *runs) == Some(true)
            || !lfs::required(exec, workdir, cancel).await?
        {
            return Ok(false);
        }
        Ok(!self.lfs_runs_here(workdir, cancel).await?)
    }

    /// [`Self::lfs_runs_here`]; `None` where the asking failed.
    async fn lfs_answers(&self, workdir: &Path, cancel: &CancellationToken) -> Option<bool> {
        match self.lfs_runs_here(workdir, cancel).await {
            Ok(answers) => Some(answers),
            Err(e) => {
                if !e.is_cancelled() {
                    tracing::debug!(error = %e, "lfs version read failed");
                }
                None
            }
        }
    }

    /// Whether git runs Git LFS here. One asking at a time (`Derived`); a
    /// yes is kept for the session's life — nothing in this app takes LFS
    /// away again — and a no is asked again.
    async fn lfs_runs_here(
        &self,
        workdir: &Path,
        cancel: &CancellationToken,
    ) -> Result<bool, GitError> {
        let answers = self
            .lfs_runs
            .get_or_try_init(|| lfs::runs(&self.executor, workdir, cancel))
            .await?;
        if !answers {
            self.lfs_runs.forget();
        }
        Ok(answers)
    }
}
