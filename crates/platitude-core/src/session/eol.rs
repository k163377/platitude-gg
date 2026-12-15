//! Line-ending context: rulings, sampled baselines, and the marks the
//! status read carries for pending files.

use super::*;
use crate::eol;

impl RepoSession {
    /// What is known about a path's line endings before the patch is read.
    ///
    /// A history diff gets no baseline: it would have to sample the
    /// neighbours as they stood at that commit, not the files on disk.
    ///
    /// `cancel` is the read's own (stopped by the read that passes it) and
    /// stops only this path's ruling. The answers kept for every read —
    /// whether git normalises, a (directory, extension)'s baseline — are
    /// read on the session's token: stopped half-way, the baseline would be
    /// kept as "unknown" until a write or a ref move drops it.
    pub(super) async fn ending_context(
        &self,
        workdir: &Path,
        target: &DiffTarget,
        cancel: &CancellationToken,
    ) -> EndingContext {
        let (path, historical) = match target {
            DiffTarget::Commit { path, .. }
            | DiffTarget::Range { path, .. }
            | DiffTarget::Choice { path, .. } => (path, true),
            DiffTarget::Staged { path, .. }
            | DiffTarget::Unstaged { path }
            | DiffTarget::Untracked { path } => (path, false),
        };
        let one = [path.clone()];
        let ruling = match self.normalising(workdir, &self.root_cancel).await {
            Ok(converting) => eol::rulings_given(&self.executor, workdir, &one, converting, cancel)
                .await
                .map(|mut r| r.pop().unwrap_or(eol::Ruling::Open)),
            Err(e) => Err(e),
        };
        match ruling {
            Ok(eol::Ruling::NotText) => EndingContext::Excluded,
            Ok(eol::Ruling::Normalised) => EndingContext::Open(None),
            Ok(eol::Ruling::Open) if historical => EndingContext::Open(None),
            Ok(eol::Ruling::Open) => {
                EndingContext::Open(self.eol_baseline(workdir, path, &self.root_cancel).await)
            }
            // Not knowing is silence: the diff beside it is the thing
            // that was asked for.
            Err(e) => {
                if !e.is_cancelled() {
                    tracing::debug!(error = %e, "line-ending ruling failed");
                }
                EndingContext::Excluded
            }
        }
    }

    /// Whether git normalises line endings here, read once rather than a
    /// process per diff opened. Dropped with the sampled baselines: a
    /// write or a moved ref can bring a different `.gitattributes`.
    async fn normalising(
        &self,
        workdir: &Path,
        cancel: &CancellationToken,
    ) -> Result<bool, GitError> {
        self.eol_normalises
            .get_or_try_init(|| eol::normalises(&self.executor, workdir, cancel))
            .await
    }

    /// The remotes this repository has and where a push goes, read once
    /// rather than a `git config` per poll tick. A config file written
    /// since is looked for first, so a remote added in a terminal is seen
    /// (below).
    pub(super) async fn remotes(
        &self,
        workdir: &Path,
        cancel: &CancellationToken,
    ) -> Result<remote::Remotes, GitError> {
        self.forget_what_the_config_decides();
        self.remotes
            .get_or_try_init(|| remote::read(&self.executor, workdir, cancel))
            .await
    }

    /// Drops the answers read out of the repository's own config — the
    /// remote list and `core.autocrlf` — when that file has been written
    /// since. `git remote add` in a terminal and the settings screen's
    /// line-ending write (`models::line_endings` spawns against a path)
    /// move no ref and land no write, so nothing else would notice — and a
    /// repository just told to convert would go on warning about the files
    /// it converts (pinned in `session_integration::query` by
    /// `the_line_ending_setting_written_beside_the_session_reaches_the_notices`).
    ///
    /// A stat per poll tick, not the process the cache saves. It watches
    /// the repository's own config (`--git-path config`, the common one
    /// for a linked worktree); a global write is seen on the next write that
    /// drops what is derived (one reaching the tree or the history —
    /// `session::write::run_write`) or ref move, except the push mark
    /// ([`RepoSession::note_push_default`]).
    pub(super) fn forget_what_the_config_decides(&self) {
        let Some(path) = self.config_path() else {
            return;
        };
        let stamp = ConfigStamp::of(&path);
        let mut seen = relock(&self.config_stamp);
        if seen.as_ref() == Some(&stamp) {
            return;
        }
        // Not on the first look: nothing is kept yet.
        if seen.is_some() {
            self.remotes.forget();
            // The eol marks too: a repository just told to convert must
            // stop warning about the files it now converts.
            self.forget_eol_derived();
        }
        *seen = Some(stamp);
    }

    /// Takes the config file as it stands now for read, after a write of
    /// this session's that rewrote it and changed nothing kept from it:
    /// `git branch --delete` rewrites the file to drop `branch.<name>.*`,
    /// section or no section. Without this, every delete reads the remotes
    /// again behind itself.
    ///
    /// An edit that landed beside the write is still seen, one listing
    /// late: the ref the delete moved drops the remotes for the next
    /// listing (`publish_refs`).
    pub(super) fn own_config_rewrite(&self) {
        let Some(path) = self.config_path() else {
            return;
        };
        let stamp = ConfigStamp::of(&path);
        let mut seen = relock(&self.config_stamp);
        // Nothing kept yet is nothing to keep.
        if seen.is_some() {
            *seen = Some(stamp);
        }
    }

    /// Drops the remote answer when the push mark moved under it, and
    /// re-reads refs to say the new one. `seen` is the status tick's read
    /// of the effective config ([`crate::remote::push_marks`]): the stat
    /// above misses a `--global remote.pushDefault`, and without this the
    /// sidebar's badge and the other branches' rows — and where their
    /// presses send (`RefsSnapshot::branch_push_spec`) — stay on the old
    /// destination while git's own would go to the new.
    /// The toolbar weighs the tick's own read
    /// (`remote::StatusPush::push_default`), whichever lands first.
    ///
    /// Only a held answer is compared (none means the next listing reads
    /// the current state anyway); the re-read caches the new mark, so the
    /// next tick finds them equal. The refs pass hashes the mark into
    /// `join_key`, so the snapshot goes out fresh though no ref moved.
    ///
    /// A detached HEAD's tick reads no marks (its push is `Closed`), so a
    /// mark moved meanwhile shows only on the next write that drops the
    /// remotes (a fetch or a name's delete does not) or ref move. Pinned in
    /// `session_integration::query` by
    /// `a_global_mark_moved_in_a_terminal_reaches_the_snapshot`.
    pub(super) fn note_push_default(self: &Arc<Self>, seen: &Option<remote::PushDefault>) {
        let held = self
            .remotes
            .peek(|remotes| remotes.marks.origin.push_default.clone());
        if held.is_some_and(|held| held != *seen) {
            self.remotes.forget();
            self.refresh_refs();
        }
    }

    /// The cached baseline for a path's (directory, extension), sampling it
    /// the first time anything in that pair is looked at.
    async fn eol_baseline(
        &self,
        workdir: &Path,
        path: &str,
        cancel: &CancellationToken,
    ) -> Option<eol::Baseline> {
        let key = eol::cache_key(path);
        if let Some(hit) = relock(&self.eol_baselines).get(&key).cloned() {
            return hit;
        }
        let fresh = eol::baseline(&self.executor, workdir, path, cancel)
            .await
            .unwrap_or_default();
        {
            let mut baselines = relock(&self.eol_baselines);
            if self.keeps_what_it_reads() {
                baselines.insert(key, fresh.clone());
            }
        }
        fresh
    }

    /// Drops everything read once and kept, at a write's answer: a write
    /// can bring a new `.gitattributes`, change the neighbours or add a
    /// remote.
    pub(super) fn forget_derived(&self) {
        self.forget_eol_derived();
        self.remotes.forget();
    }

    /// Drops only the line-ending context, as after HEAD moves: remotes are
    /// dropped apart — by a write before its command, by an external move
    /// for the next read.
    pub(super) fn forget_eol_derived(&self) {
        relock(&self.eol_baselines).clear();
        self.eol_normalises.forget();
        self.eol_marks_stale.store(true, Ordering::SeqCst);
    }

    pub(super) fn eol_marks(&self) -> Arc<Vec<EolMark>> {
        Arc::clone(&relock(&self.eol_marks))
    }

    /// Which pending files have something to say about their line endings.
    ///
    /// Three reads for the whole tree: the two pending diffs (sized by the
    /// change) and one `ls-files --eol` for untracked files, whose column
    /// answers without a patch — except for a mixed new file.
    ///
    /// A follow read (`session::asks`): a reading one of whose reads
    /// failed is kept stale, so the next status read reads it again
    /// instead of waiting for the tree to move.
    pub(super) async fn settle_eol_marks(
        &self,
        workdir: &Path,
        status: &WorktreeStatus,
        cancel: &CancellationToken,
    ) -> Arc<Vec<EolMark>> {
        let (marks, missed) = if status.is_dirty() {
            self.read_eol_marks(workdir, status, cancel).await
        } else {
            (Vec::new(), false)
        };
        if missed {
            self.eol_marks_stale.store(true, Ordering::SeqCst);
        }
        let marks = Arc::new(marks);
        *relock(&self.eol_marks) = Arc::clone(&marks);
        marks
    }

    /// The marks, and whether a read behind them failed.
    async fn read_eol_marks(
        &self,
        workdir: &Path,
        status: &WorktreeStatus,
        cancel: &CancellationToken,
    ) -> (Vec<EolMark>, bool) {
        let (readings, mut missed) = self.pending_readings(workdir, status, cancel).await;
        if readings.is_empty() {
            return (Vec::new(), missed);
        }

        // Which are text at all, in one spawn — once per path, whichever
        // sides read it.
        let paths: Vec<String> = readings
            .keys()
            .map(|(path, _)| path.clone())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let converting = self.normalising(workdir, cancel).await;
        missed |= missed_by(&converting);
        let rulings = eol::rulings_given(
            &self.executor,
            workdir,
            &paths,
            converting.unwrap_or(false),
            cancel,
        )
        .await;
        missed |= missed_by(&rulings);
        let rulings = rulings.unwrap_or_else(|e| {
            if !e.is_cancelled() {
                tracing::debug!(error = %e, "line-ending rulings failed");
            }
            Vec::new()
        });
        let ruled: std::collections::HashMap<&str, eol::Ruling> =
            paths.iter().map(String::as_str).zip(rulings).collect();

        let mut marks = Vec::new();
        for ((path, staged), reading) in readings {
            let Some(ruling) = ruled.get(path.as_str()).copied() else {
                continue;
            };
            if ruling == eol::Ruling::NotText {
                continue;
            }
            let baseline = match ruling {
                eol::Ruling::NotText | eol::Ruling::Normalised => None,
                // Only the two estimated cases pay for a sample.
                eol::Ruling::Open if reading.is_exact() => None,
                eol::Ruling::Open => self.eol_baseline(workdir, &path, cancel).await,
            };
            if let Some(notice) = eol::settle(reading, baseline.as_ref()) {
                marks.push(EolMark {
                    path,
                    notice,
                    staged,
                });
            }
        }
        (marks, missed)
    }

    /// What each pending file's bytes say, by path and side, the quiet ones
    /// left out — and whether a read behind them failed.
    async fn pending_readings(
        &self,
        workdir: &Path,
        status: &WorktreeStatus,
        cancel: &CancellationToken,
    ) -> (Readings, bool) {
        let run = |args: &[&'static str]| {
            let cmd = GitCommand::new().cwd(workdir).args(args.to_vec());
            self.executor.run(cmd, cancel)
        };
        // git's text conversion stays out (`eol::untracked_patch`).
        let (unstaged, staged, untracked) = tokio::join!(
            run(&["diff", "--no-ext-diff", "--no-textconv"]),
            run(&["diff", "--cached", "--no-ext-diff", "--no-textconv"]),
            eol::untracked_shapes(&self.executor, workdir, cancel),
        );
        let mut missed = missed_by(&unstaged) || missed_by(&staged) || missed_by(&untracked);

        // One reading per row: a path changed on both sides has a row in
        // each bucket, each with a change of its own to say — the index
        // side's, which a commit now would record, and the working tree's,
        // which the next `git add` would. Only the index goes into a commit.
        let mut readings = Readings::new();
        if let Ok(out) = unstaged {
            for seen in eol::read(&out.stdout) {
                readings.insert((seen.path, false), seen.reading);
            }
        }
        if let Ok(out) = staged {
            for seen in eol::read(&out.stdout) {
                readings.insert((seen.path, true), seen.reading);
            }
        }
        // Only paths status reports: one the patch header C-quotes has no
        // row, and goes unmarked.
        let pending: std::collections::HashSet<&str> =
            status.items.iter().map(|i| i.path()).collect();
        readings.retain(|(path, _), _| pending.contains(path.as_str()));

        for (path, shape) in untracked.unwrap_or_default() {
            if !pending.contains(path.as_str()) {
                continue;
            }
            // Untracked: nothing in the index yet, so it speaks of the next
            // `git add`.
            match shape {
                eol::Shape::Uniform(eol) => {
                    readings.insert((path, false), eol::Reading::NewFile { eol });
                }
                // The one shape the column cannot finish: the sentence
                // counts lines, and only the patch has them.
                eol::Shape::Mixed => {
                    let raw = eol::untracked_patch(&self.executor, workdir, &path, cancel).await;
                    missed |= missed_by(&raw);
                    if let Ok(raw) = raw {
                        readings.insert((path, false), eol::read_one(&raw));
                    }
                }
                eol::Shape::Nothing => {}
            }
        }
        readings.retain(|_, reading| *reading != eol::Reading::Quiet);
        (readings, missed)
    }
}

/// A pending file's reading by its path and its side (`true` the index's).
type Readings = BTreeMap<(String, bool), eol::Reading>;

/// A read that failed for a reason of git's: a cancelled one says nothing
/// about the tree.
fn missed_by<T>(read: &Result<T, GitError>) -> bool {
    read.as_ref().is_err_and(|e| !e.is_cancelled())
}
