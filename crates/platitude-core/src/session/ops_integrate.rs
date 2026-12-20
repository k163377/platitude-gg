//! What the history writes (`writes::HistoryWrite`) share — the landing, a
//! sequencer plan run and told to the discard log — and the reads beside
//! them: an interactive rebase's plan, the merge tools to offer.

use super::build::{Landed, run_plan};
use super::page_reads::PageRead;
use super::*;

/// Numbers every plan ask this process makes, so an answer can say which
/// click it belongs to.
///
/// Process-global: the feed carrying these answers outlives the session
/// that filled it, and a counter restarting at 1 would put a closed
/// session's answer above the new one's.
static NEXT_PLAN_ASK: AtomicU64 = AtomicU64::new(1);

/// The interactive-rebase plan's two reads (`session::asks`): its rows, a
/// latest read about the commit right-clicked, and what the refs say about
/// its range, a follow read the refs moving asks again.
#[derive(Default)]
pub(super) struct PlanReads {
    pub(super) preview: Latest,
    pub(super) refs: Coalesce,
    /// The base the last ask of `refs` named — what the next run reads.
    pub(super) refs_about: Mutex<String>,
}

/// Numbers every merge-tool ask, for the log only: a screen stuck on
/// `loading=true choices=0` may be an ask never accepted, an opening never
/// finished or a git read never back, and the stages logged in
/// [`RepoSession::ask_merge_tools`] say which, tied to their ask by this
/// number (two tabs are two sessions; a screen can be opened twice).
static MERGE_TOOL_ASKS: AtomicU64 = AtomicU64::new(1);

impl RepoSession {
    /// Says a write came to rest on a stop ([`SessionEvent::WriteStopped`])
    /// — the one thing the write's own answer cannot say: that the press
    /// is answered by the working tree (デザイン規約 §進行中の操作から出る).
    ///
    /// Called from inside the write's own task, so the write it speaks
    /// for is the one the queue is serving ([`Self::running_write`]).
    pub(super) fn note_landing(&self, landing: integrate::Landing) {
        if landing != integrate::Landing::Stopped {
            return;
        }
        match self.running_write() {
            Some(write) => self.sink.event(SessionEvent::WriteStopped {
                id: write.id,
                kind: write.kind,
            }),
            None => tracing::warn!("a stop was noted with no write being served"),
        }
    }

    /// Says the write under way moved a branch this worktree is not on and
    /// left HEAD where it was ([`SessionEvent::WriteAside`]) — a pull whose
    /// branch HEAD had left by its turn. Called from inside the write's own
    /// task, as [`Self::note_landing`] is.
    pub(super) fn note_aside(&self) {
        match self.running_write() {
            Some(write) => self.sink.event(SessionEvent::WriteAside {
                id: write.id,
                kind: write.kind,
            }),
            None => tracing::warn!("a write aside was noted with no write being served"),
        }
    }

    /// Asks what an interactive rebase from `from` (a full commit id)
    /// would be made of; the answer arrives as
    /// [`SessionEvent::RebasePlanLoaded`], or as
    /// [`SessionEvent::RebasePlanRefused`] where the range cannot be
    /// replayed. A read, so it stays off the write queue.
    ///
    /// **One ask at a time** ([`Latest::begin_numbered`]): a second
    /// right-click cancels the earlier read (`from^..HEAD` off a deep
    /// commit walks the whole branch), and the numbering keeps an answer
    /// already past cancelling from overtaking the one the screen awaits.
    pub fn ask_rebase_plan(self: &Arc<Self>, from: String) {
        let (generation, cancel) = self
            .plan
            .preview
            .begin_numbered(&self.root_cancel, &NEXT_PLAN_ASK);
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            let Some(workdir) = s.workdir() else {
                return;
            };
            if cancel.is_cancelled() {
                return;
            }
            let answer = rebase_plan::preview(&s.executor, &workdir, &from, &cancel).await;
            // A superseded read says nothing: its failure is this end's own
            // cancellation.
            if cancel.is_cancelled() {
                return;
            }
            match answer {
                Ok(rebase_plan::PlanAnswer::Plan(preview)) => {
                    s.sink.event(SessionEvent::RebasePlanLoaded {
                        generation,
                        preview: *preview,
                    });
                }
                Ok(rebase_plan::PlanAnswer::Refused(refusal)) => {
                    s.sink.event(SessionEvent::RebasePlanRefused {
                        generation,
                        from,
                        refusal,
                    });
                }
                Err(error) => {
                    // Both: the failure to the error surface, and word to
                    // the asker so its waiting state comes down.
                    s.sink
                        .event(SessionEvent::RebasePlanFailed { generation, from });
                    s.fail("rebase-plan", error);
                }
            }
        });
    }

    /// Runs a squash / drop / reword plan, the branches it moved together
    /// and what it moved HEAD off told to the discard log as a rebase's are,
    /// and the page told what each commit became ([`Self::owe_replayed`]).
    pub(super) async fn run_plan_told(
        &self,
        exec: &GitExecutor,
        repo: &RepoInfo,
        plan: &sequencer::EditPlan,
        cancel: &CancellationToken,
    ) -> Result<(), GitError> {
        let before = self.tips_before(exec, repo, cancel).await?;
        let head = self.moving_off(exec, repo, &head()).await?;
        let Landed { landing, rest } = run_plan(exec, repo, plan, cancel).await?;
        self.note_landing(landing);
        self.record_rebase_group(exec, repo, before, cancel).await;
        self.owe_page(PageRead::LeftBehind(head));
        self.owe_replayed(landing, &plan.upstream, plan.tip, &plan.steps);
        rest
    }

    /// Leaves word to read what a plan onto `upstream`, composed off the tip
    /// `tip`, made of its commits, once it has run to its end. A stop has
    /// laid only part of them, and takes the page to the worktree
    /// ([`Self::note_landing`]).
    pub(super) fn owe_replayed(
        &self,
        landing: integrate::Landing,
        upstream: &str,
        tip: Oid,
        steps: &[sequencer::RebaseStep],
    ) {
        let laid = crate::rewritten::Laid::of(steps);
        if landing == integrate::Landing::Done && !laid.is_empty() {
            self.owe_page(PageRead::Replayed {
                onto: upstream.to_string(),
                tip,
                laid,
            });
        }
    }

    /// Reads what the settings field can offer: tools named in config
    /// (cheap) and tools git found installed (seconds on Windows, kept for
    /// the life of the process).
    ///
    /// Off the write queue: seconds there would hold the poll out and put
    /// every later write behind a dialog nobody is waiting on.
    ///
    /// Answers in up to two waves — config names, then the installed
    /// sweep — with `settled` marking the last, so the fast half never
    /// waits on the slow one. A failed read contributes nothing: the field
    /// is free text, and offering nothing is a working state.
    pub fn ask_merge_tools(self: &Arc<Self>) {
        let ask = MERGE_TOOL_ASKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let Ok(permit) = Arc::clone(&self.merge_tools_slot).try_acquire_owned() else {
            tracing::info!(ask, "merge tools: the previous read has not finished");
            return;
        };
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            let _permit = permit;
            tracing::info!(ask, "merge tools: asked");
            // **Every road out of here ends in the event**: the screen
            // marks its combo loading on accept (`repo_tab::list_merge_tools`)
            // and only this event puts it down. The settings screen can be
            // opened inside the opening (`workdir_when_open` waits that
            // out); an opening that settled without a tree offers nothing.
            let Some(workdir) = s.workdir_when_open().await else {
                tracing::info!(ask, "merge tools: the opening settled with no working tree");
                s.sink.event(SessionEvent::MergeToolsLoaded {
                    names: Vec::new(),
                    settled: true,
                });
                return;
            };
            tracing::info!(ask, "merge tools: the working tree is known");
            let cancel = s.root_cancel.clone();
            let mut names = conflict::user_defined_tools(&s.executor, &workdir, &cancel)
                .await
                .unwrap_or_default();
            tracing::info!(ask, named = names.len(), "merge tools: what config names");
            if !names.is_empty() {
                s.sink.event(SessionEvent::MergeToolsLoaded {
                    names: names.clone(),
                    settled: false,
                });
            }
            let installed = conflict::available_tools(&s.executor, &workdir, &cancel)
                .await
                .unwrap_or_default();
            tracing::info!(
                ask,
                found = installed.len(),
                "merge tools: what the machine has"
            );
            for name in installed {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            s.sink.event(SessionEvent::MergeToolsLoaded {
                names,
                settled: true,
            });
        });
    }

    /// Has the next status read name the merge tool even with nothing
    /// conflicted, so a settings field can show what is configured now.
    pub fn ask_merge_tool(self: &Arc<Self>) {
        self.merge_tool_wanted
            .store(true, std::sync::atomic::Ordering::SeqCst);
        self.refresh_status();
    }
}

/// The rev [`RepoSession::moving_off`] reads for a write that moves HEAD's
/// branch.
pub(super) fn head() -> Vec<String> {
    vec!["HEAD".to_string()]
}
