//! On-demand reads answered as events: what the refs say about a plan,
//! signatures and file diffs.

use tokio::task::JoinError;

use super::folders::Stand;
use super::*;
use crate::eol;
use crate::highlight::{DiffColors, LexCache};

/// What one read of the diff on screen established.
///
/// A completion boundary, because the ordinary answer is silence: an
/// untouched file and a read the pane has passed both send nothing, and
/// waiting cannot tell "none yet" from "none coming"
/// (core.md §非同期・並行テスト).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffReadOutcome {
    /// The repository is not open, so nothing was read.
    Unavailable,
    /// Reading the diff failed; the failure went out as one.
    Failed,
    /// The file is byte for byte the one the pane already holds — the
    /// re-read's own answer ([`RepoSession::refresh_diff`]), which a first
    /// read never gives.
    Unchanged,
    /// The pane asked for a later read while this one ran, so nothing of
    /// it went out (see [`RepoSession::diff_epoch`]).
    Overtaken,
    /// The diff went out.
    Sent,
    /// The session closed before the read could answer.
    Cancelled,
}

/// The text a diff's colours are read against, and whether it was read for
/// them: who else wants it ([`RepoSession::offer_source`]) reads the file
/// only where they did not, and takes "no text came of it" for the answer.
#[derive(Clone)]
enum ColourSource {
    /// Nothing can be said about the file's language.
    NotRead,
    Read(Option<Arc<str>>),
}

impl ColourSource {
    fn into_text(self) -> Option<Arc<str>> {
        match self {
            Self::NotRead => None,
            Self::Read(text) => text,
        }
    }
}

impl RepoSession {
    /// Asks again what the refs say about the plan onto `upstream`
    /// (`rebase_plan::PlanPreview::upstream`, empty on `root`) — how much of
    /// its range a remote has, and the branch on its base — after they
    /// moved under the open plan. The answer names the base, so a plan
    /// since put away drops it.
    ///
    /// A plan's range starts from HEAD, which has commits, so there is no
    /// unborn case to keep off git here.
    ///
    /// A follow read (`session::asks`): asked while one is out, it is
    /// owed to that one and read again after it on the base asked last,
    /// so an older answer never lands after a newer one.
    pub fn check_plan_refs(self: &Arc<Self>, upstream: String) {
        *relock(&self.plan.refs_about) = upstream;
        let Some(turn) = self.plan.refs.ask() else {
            return;
        };
        let s = Arc::clone(self);
        self.runtime
            .spawn(async move { s.plan_refs_on_turn(turn).await });
    }

    async fn plan_refs_on_turn(self: Arc<Self>, mut turn: Turn) {
        loop {
            self.plan.refs.take_owed();
            let upstream = relock(&self.plan.refs_about).clone();
            if let Some(workdir) = self.workdir() {
                let cancel = self.root_cancel.clone();
                let (published, onto_ref) =
                    rebase_plan::refs_around(&self.executor, &workdir, &upstream, &cancel).await;
                match published {
                    Ok(published) => {
                        self.read_well("publish");
                        self.sink.event(SessionEvent::PlanRefsChecked {
                            upstream,
                            published,
                            onto_ref,
                        });
                    }
                    Err(e) => self.fail_unasked("publish", e),
                }
            }
            match self.plan.refs.end(turn) {
                Some(next) => turn = next,
                None => return,
            }
        }
    }

    /// Asks whether `oid` carries a signature and what git makes of it.
    ///
    /// A read of its own: verifying runs gpg or ssh-keygen, and the
    /// details pane has a 100ms budget, so the answer arrives after the
    /// commit is on screen. One at a time (`session::latest`): a selection
    /// that moves on cancels the last verification's process.
    pub fn check_signature(self: &Arc<Self>, oid: Oid) {
        self.spawn_read_latest(
            "signature",
            &self.latest.signature,
            move |s, workdir, cancel| async move {
                let signature =
                    identity::verify_commit(&s.executor, &workdir, &oid.to_hex(), &cancel).await?;
                Ok(SessionEvent::SignatureChecked {
                    oid: oid.to_hex(),
                    signature,
                })
            },
        );
    }

    /// What reads the pictures of the diff the pane shows, when they are
    /// drawn: this session's git in its worktree. A latest ask
    /// (`session::asks`): it reads under the newest diff read's token
    /// (`DiffEpoch::watch`), so the pane's next read stops it, as does the
    /// session's close. `None` while the repository is not open.
    pub fn picture_reader(&self) -> Option<preview::PictureReader> {
        let (_, read) = self.diff_epoch.watch(&self.root_cancel);
        Some(preview::PictureReader::new(
            self.executor.clone(),
            self.workdir()?,
            self.runtime.clone(),
            read,
        ))
    }

    /// Loads a unified diff for one file, and its colours behind it.
    /// The answer carries the reader's number (`SessionEvent::DiffLoaded::asked`)
    /// because replies to reads of the same file can arrive out of order.
    pub fn load_diff_asked(self: &Arc<Self>, target: DiffTarget, asked: u64) {
        self.runtime.spawn(self.read_diff_asked(target, asked));
    }

    /// The same read aimed at another worktree: one of the files the
    /// read-only pane is listing (`RepoSession::read_carried_status`).
    ///
    /// Everything a diff is made of is asked of a worktree by path,
    /// so only the aim differs. It shares the pane's epoch with the
    /// ordinary reads, so a click either way passes the read in flight.
    ///
    /// Nothing here can be staged from: the pane has every write control
    /// down while showing another worktree, and the fingerprint a partial
    /// stage is verified against is recorded under the worktree it was read
    /// from (`last_diff`), so a carried selection matches nothing here.
    pub fn load_carried_diff(self: &Arc<Self>, at: String, target: DiffTarget) {
        let folder = self.folders.ask(PathBuf::from(at));
        let s = Arc::clone(self);
        let (epoch, read) = self.diff_epoch.claim(&self.root_cancel);
        self.runtime.spawn(async move {
            let folder = folder.stand().await;
            s.publish_diff(folder, target, None, (epoch, 0), read).await;
        });
    }

    /// The same read as a future the caller drives — its completion
    /// boundary and the only way to hold one open: it is the pane's newest
    /// from the moment it is asked for, so a test can stop it on its git
    /// and let the next one pass it (core.md §非同期・並行テスト).
    pub fn read_diff_asked(
        self: &Arc<Self>,
        target: DiffTarget,
        asked: u64,
    ) -> impl Future<Output = DiffReadOutcome> + Send + 'static + use<> {
        // Claimed at the ask, so asking is what passes the read before —
        // and only with a working tree, so an unopened repository passes
        // nothing (`diff_epoch`).
        let started = self.workdir().map(|workdir| {
            let folder = self.folders.ask(workdir);
            (folder, self.diff_epoch.claim(&self.root_cancel))
        });
        let s = Arc::clone(self);
        async move {
            match started {
                None => DiffReadOutcome::Unavailable,
                Some((folder, (epoch, read))) => {
                    let folder = folder.stand().await;
                    s.publish_diff(folder, target, None, (epoch, asked), read)
                        .await
                }
            }
        }
    }

    /// Sends one diff and starts the colours behind it, answering how it
    /// ended. `known` is the raw diff a caller already read, so a re-read
    /// spends no second process on the same bytes. The read stands in
    /// `folder` until its last git is over (`session::folders`).
    ///
    /// **A read the pane has passed publishes nothing**: two reads of one
    /// file overlap wherever a write answers and its status lands, and
    /// need not finish in order. The older landing last would leave the
    /// pane a fingerprint of bytes no longer there, and the next partial
    /// stage is refused against it (`stage::refusal::verify_fingerprint`).
    /// Its git stops there too: `read` is the token the read that passes
    /// it cancels ([`super::diff_reads::DiffEpoch`]). `asked` is the
    /// reader's number for it, which the answer carries back.
    pub(super) async fn publish_diff(
        self: &Arc<Self>,
        folder: Stand,
        target: DiffTarget,
        known: Option<Vec<u8>>,
        (epoch, asked): (u64, u64),
        read: CancellationToken,
    ) -> DiffReadOutcome {
        let cancel = read;
        let workdir = folder.at();
        // Line-ending context is read **beside** the diff: a notice that
        // turns up later is one the reader has already scrolled past. So
        // is the source the colours are read against (`highlight`), but
        // only for a language something can be said about.
        let wants_source = crate::highlight::knows(preview::target_path(&target));
        let (diff, endings, source, embedded, lfs) = tokio::join!(
            async {
                match known {
                    Some(raw) => Ok(raw),
                    None => details::file_diff_raw(&self.executor, workdir, &target, &cancel).await,
                }
            },
            self.ending_context(workdir, &target, &cancel),
            async {
                match wants_source {
                    true => ColourSource::Read(
                        preview::source_text(&self.executor, workdir, &target, &cancel)
                            .await
                            .map(Arc::from),
                    ),
                    false => ColourSource::NotRead,
                }
            },
            // A directory git would not open shows, in its patch's place,
            // the commit a stage of it would point at (`details::embedded`).
            async {
                match &target {
                    DiffTarget::Untracked { path } if path.ends_with('/') => {
                        details::embedded(&self.executor, workdir, path, &cancel).await
                    }
                    _ => None,
                }
            },
            // Whether the file goes through Git LFS, for a diff the pane
            // stages or discards in parts (`FilePatch::lfs`). A read that
            // fails answers no: the pieces stay offered.
            async {
                match &target {
                    DiffTarget::Staged { path, .. } | DiffTarget::Unstaged { path } => {
                        crate::lfs::filtered(
                            &self.executor,
                            workdir,
                            std::slice::from_ref(path),
                            &cancel,
                        )
                        .await
                        .is_ok_and(|found| !found.is_empty())
                    }
                    _ => false,
                }
            },
        );
        match diff {
            Ok(raw) => {
                // Passed while reading: everything below (a preview's sides
                // read, a colouring walk) would be spent for nobody.
                if !self.diff_is_current(epoch) {
                    return DiffReadOutcome::Overtaken;
                }
                let mut patches = crate::parse::diff::parse_patch(&raw);
                for patch in &mut patches {
                    patch.lfs = lfs;
                }
                let fingerprint = details::fingerprint(&raw);
                let endings = match endings {
                    EndingContext::Excluded => None,
                    EndingContext::Open(baseline) => {
                        eol::settle(eol::read_one(&raw), baseline.as_ref())
                    }
                };
                let patches = Arc::new(patches);
                let marks = Arc::new(crate::intraline::marks(&patches));
                let is_binary = patches.iter().any(|p| p.is_binary);
                let preview =
                    preview::file_preview(&self.executor, workdir, &target, is_binary, &cancel)
                        .await;
                // Asked again: the pane can move on while the sides are read.
                if !self.diff_is_current(epoch) {
                    return DiffReadOutcome::Overtaken;
                }
                // Noted before the event: what the next re-read compares
                // against is what the pane was handed. Only here, where the
                // event goes out: noting a diff the pane never got would
                // leave that file unrefreshed for as long as it stays put.
                self.note_diff(workdir, &target, fingerprint);
                self.sink.event(SessionEvent::DiffLoaded {
                    target: target.clone(),
                    asked,
                    patches: Arc::clone(&patches),
                    preview,
                    fingerprint,
                    endings,
                    marks,
                    embedded,
                });
                self.offer_source(
                    folder,
                    target.clone(),
                    Arc::clone(&patches),
                    source.clone(),
                    (epoch, cancel),
                );
                self.paint_diff(target, patches, source.into_text(), epoch);
                DiffReadOutcome::Sent
            }
            Err(e) if e.is_cancelled() => self.passed_or_closing(epoch),
            Err(e) => self.diff_unread(target, e, epoch),
        }
    }

    /// git could not read the diff of `target`. A latest read answers its
    /// failure too (`session::asks`): the pane the reader is still on stops
    /// waiting.
    fn diff_unread(&self, target: DiffTarget, error: GitError, epoch: u64) -> DiffReadOutcome {
        let command = error.command().map(str::to_string);
        self.fail("diff", error);
        if self.diff_is_current(epoch) {
            // The pane holds no rows of it now, whatever it showed before:
            // the re-read that goes through hands them over as new.
            *relock(&self.last_diff) = None;
            self.sink
                .event(SessionEvent::DiffUnread { target, command });
        }
        DiffReadOutcome::Failed
    }

    /// The fingerprint the pane was last handed for `target` in `workdir`,
    /// or `None` when what it holds is a diff of something else — another
    /// file, or the same path in another worktree.
    pub(super) fn diff_seen(&self, workdir: &Path, target: &DiffTarget) -> Option<u64> {
        let slot = relock(&self.last_diff);
        slot.as_ref()
            .filter(|(from, held, _)| from == workdir && held == target)
            .map(|(_, _, fingerprint)| *fingerprint)
    }

    fn note_diff(&self, workdir: &Path, target: &DiffTarget, fingerprint: u64) {
        let mut slot = relock(&self.last_diff);
        *slot = Some((workdir.to_path_buf(), target.clone(), fingerprint));
    }

    /// Works out the colours for a diff already on its way to the pane and
    /// sends them after it ([`SessionEvent::DiffColoured`]).
    ///
    /// The one part of reading a diff that computes, so it runs on a
    /// blocking thread and is skipped once the reader has moved on (else a
    /// walk down a file list would leave a colouring per row running). A panic
    /// here costs colours and nothing else — the rows are already out, and
    /// [`settled_colours`] says what they end on; the fallback's fancy-regex
    /// has panicked before (bat #3156).
    fn paint_diff(
        self: &Arc<Self>,
        target: DiffTarget,
        patches: Arc<Vec<FilePatch>>,
        source: Option<Arc<str>>,
        epoch: u64,
    ) {
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            if !s.diff_is_current(epoch) {
                return;
            }
            // Where the full reading is slow, a quick one (no file walked)
            // goes out first, marked unsettled: a settled answer always
            // follows, so whoever waits for "the colours" waits on
            // `settled`.
            let mut quick = None;
            if source.is_some() && crate::highlight::deep(&patches) {
                let p = Arc::clone(&patches);
                match tokio::task::spawn_blocking(move || crate::highlight::colors_quick(&p)).await
                {
                    Ok(colors) => {
                        if !s.diff_is_current(epoch) {
                            return;
                        }
                        s.sink.event(SessionEvent::DiffColoured {
                            target: target.clone(),
                            colors: colors.clone(),
                            settled: false,
                        });
                        quick = Some(colors);
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "quick colours failed; waiting for the full read");
                    }
                }
            }
            // The lexer states the last reading of this file left behind
            // (`RepoSession::lex_cache`) ride along and come back grown.
            let cache = relock(&s.lex_cache).take();
            let read = tokio::task::spawn_blocking(move || {
                crate::highlight::colors_cached(&patches, source.as_deref(), cache)
            })
            .await;
            let (colors, cache) = settled_colours(read, quick);
            // Kept even when the answer is no longer wanted (the cache
            // tells a stale source apart itself), but not past the close
            // (`RepoSession::keeps_what_it_reads`).
            {
                let mut slot = relock(&s.lex_cache);
                if s.keeps_what_it_reads() {
                    *slot = cache;
                }
            }
            // Asked again: a long colouring can be overtaken.
            if !s.diff_is_current(epoch) {
                return;
            }
            s.sink.event(SessionEvent::DiffColoured {
                target,
                colors,
                settled: true,
            });
        });
    }

    /// Sends the side a diff's gaps open onto ([`SessionEvent::DiffSource`])
    /// behind its rows, where a gap can be opened at all
    /// (`reveal::opens`): what the read for the colours came to where there
    /// was one, otherwise read now — off the rows' path, so a diff whose
    /// language says nothing does not wait for its file.
    fn offer_source(
        self: &Arc<Self>,
        folder: Stand,
        target: DiffTarget,
        patches: Arc<Vec<FilePatch>>,
        read: ColourSource,
        (epoch, cancel): (u64, CancellationToken),
    ) {
        if !crate::reveal::opens(&patches) {
            return;
        }
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            let text = match read {
                ColourSource::Read(text) => text,
                ColourSource::NotRead => {
                    preview::source_text(&s.executor, folder.at(), &target, &cancel)
                        .await
                        .map(Arc::from)
                }
            };
            let source = text
                .map(crate::reveal::Source::new)
                .filter(|source| source.agrees(&patches))
                .map(Arc::new);
            // A read passed meanwhile sends its own.
            if !s.diff_is_current(epoch) {
                return;
            }
            s.sink.event(SessionEvent::DiffSource { target, source });
        });
    }

    /// Works out the colours of `lines` of `source` opened in a gap of
    /// `target`'s diff and sends them ([`SessionEvent::OpenedColoured`]). On
    /// a blocking thread, as the diff's own colours are ([`Self::paint_diff`]).
    pub fn colour_opened(
        self: &Arc<Self>,
        target: DiffTarget,
        source: Arc<crate::reveal::Source>,
        lines: Vec<u32>,
    ) {
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            let path = preview::target_path(&target).to_string();
            let read = Arc::clone(&source);
            let colours =
                tokio::task::spawn_blocking(move || crate::reveal::colours(&path, &read, &lines))
                    .await;
            let lines = colours.unwrap_or_else(|e| {
                tracing::warn!(error = %e, "opened lines' colours failed; they stay plain");
                Vec::new()
            });
            s.sink.event(SessionEvent::OpenedColoured {
                target,
                source,
                lines,
            });
        });
    }

    /// Whether the diff read that claimed `epoch` is still the latest one.
    fn diff_is_current(&self, epoch: u64) -> bool {
        self.diff_epoch.is_current(epoch)
    }
}

/// The colours a diff ends on, and the lexer states the read left: the full
/// read's, or where that panicked the `quick` ones its rows wear already —
/// plain where none went. Settled either way: no other answer is coming for
/// this read.
fn settled_colours(
    read: Result<(DiffColors, Option<LexCache>), JoinError>,
    quick: Option<DiffColors>,
) -> (DiffColors, Option<LexCache>) {
    read.unwrap_or_else(|e| {
        tracing::warn!(error = %e, "syntax colours failed; the diff keeps what it wears");
        (quick.unwrap_or_default(), None)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A full read that panicked takes no colours away: the quick ones
    /// already on the rows are what the diff ends on.
    #[tokio::test]
    async fn colours_already_out_outlive_a_full_read_that_panicked() {
        let patches = crate::parse::diff::parse_patch(
            b"diff --git a/f.rs b/f.rs\n--- a/f.rs\n+++ b/f.rs\n@@ -1 +1 @@\n-fn one() {}\n+fn two() {}\n",
        );
        let quick = crate::highlight::colors_quick(&patches);
        assert!(!quick.is_empty(), "the quick read colours something");
        let panicked = || async {
            tokio::task::spawn_blocking(|| -> (DiffColors, Option<LexCache>) {
                panic!("the fallback's fancy-regex")
            })
            .await
        };

        let (colors, _) = settled_colours(panicked().await, Some(quick.clone()));
        assert_eq!(colors, quick);
        let (colors, _) = settled_colours(panicked().await, None);
        assert!(colors.is_empty(), "with none out the rows stay plain");

        let full = crate::highlight::colors_cached(&patches, None, None);
        let (colors, _) = settled_colours(Ok(full), Some(DiffColors::default()));
        assert!(!colors.is_empty(), "a full read that came is the answer");
    }
}
