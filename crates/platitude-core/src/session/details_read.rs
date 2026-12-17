//! The commit details read: one at a time, and numbered
//! ([`Latest::begin_numbered`]).
use super::*;

// Process-wide: feeds can outlive a closed/reopened session, and a new
// session's request must outrank what an old sink carries.
static NEXT_REQUEST: AtomicU64 = AtomicU64::new(1);

/// The task has finished, including delivery to its sink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailsOutcome {
    Sent,
    Failed,
    Cancelled,
}

/// Its generation is assigned synchronously, before the worker can run.
pub struct DetailsTask {
    generation: u64,
    done: tokio::sync::oneshot::Receiver<DetailsOutcome>,
}

impl DetailsTask {
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub async fn outcome(self) -> DetailsOutcome {
        self.done.await.unwrap_or(DetailsOutcome::Cancelled)
    }
}

fn completed(sender: tokio::sync::oneshot::Sender<DetailsOutcome>, outcome: DetailsOutcome) {
    if sender.send(outcome).is_err() {
        tracing::trace!("details completion was not observed");
    }
}

/// What a choice of several commits asks the right pane to show
/// (デザイン規約 §複数のコミットを選ぶ).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionRead {
    /// Exactly two commits: what differs between them.
    Compare,
    /// Three or more: what all of them changed, merged into one list.
    Union,
}

impl RepoSession {
    /// Cancels the previous right-pane read and asks what this choice of
    /// commits changed. `oids` come newest first, as the graph stands.
    ///
    /// Shares the one-commit read's slot: with two, the slower could land
    /// last and describe what nobody is pointing at.
    pub fn load_selection(
        self: &Arc<Self>,
        oids: Vec<Oid>,
        mode: SelectionRead,
    ) -> Option<DetailsTask> {
        let workdir = self.workdir()?;
        let (generation, cancel) = self
            .latest
            .details
            .begin_numbered(&self.root_cancel, &NEXT_REQUEST);
        let (send, done) = tokio::sync::oneshot::channel();
        let task = DetailsTask { generation, done };
        let session = Arc::clone(self);
        self.runtime.spawn(async move {
            let outcome = session
                .read_selection(&workdir, &oids, mode, generation, &cancel)
                .await;
            completed(send, outcome);
        });
        Some(task)
    }

    async fn read_selection(
        &self,
        workdir: &Path,
        oids: &[Oid],
        mode: SelectionRead,
        generation: u64,
        cancel: &CancellationToken,
    ) -> DetailsOutcome {
        if cancel.is_cancelled() {
            return DetailsOutcome::Cancelled;
        }
        let result = match mode {
            // The choice is newest first; a comparison reads from the older.
            SelectionRead::Compare => match (oids.last(), oids.first()) {
                (Some(from), Some(to)) => {
                    details::compare_files(&self.executor, workdir, from, to, cancel).await
                }
                _ => Ok(Vec::new()),
            },
            SelectionRead::Union => {
                details::union_files(&self.executor, workdir, oids, cancel).await
            }
        };
        if cancel.is_cancelled() {
            return DetailsOutcome::Cancelled;
        }
        match result {
            Ok(files) => {
                self.sink
                    .event(SessionEvent::SelectionLoaded { generation, files });
                DetailsOutcome::Sent
            }
            Err(error) => {
                // Named by the newest of the choice, as the app names the
                // request. An empty choice runs no git, so it cannot fail.
                if let Some(&oid) = oids.first() {
                    self.details_failed(generation, oid, error);
                }
                DetailsOutcome::Failed
            }
        }
    }

    /// Cancels the previous details read and requests this commit.
    /// Consumers must retain the generation through queuing: cancellation
    /// can race with a result that has already entered the sink.
    pub fn load_details(self: &Arc<Self>, oid: Oid) -> Option<DetailsTask> {
        let workdir = self.workdir()?;
        let (generation, cancel) = self
            .latest
            .details
            .begin_numbered(&self.root_cancel, &NEXT_REQUEST);
        let (send, done) = tokio::sync::oneshot::channel();
        let task = DetailsTask { generation, done };
        let session = Arc::clone(self);
        self.runtime.spawn(async move {
            let outcome = session
                .read_details(&workdir, oid, generation, &cancel)
                .await;
            completed(send, outcome);
        });
        Some(task)
    }

    async fn read_details(
        &self,
        workdir: &Path,
        oid: Oid,
        generation: u64,
        cancel: &CancellationToken,
    ) -> DetailsOutcome {
        if cancel.is_cancelled() {
            return DetailsOutcome::Cancelled;
        }
        let result = details::commit_details(&self.executor, workdir, &oid, cancel).await;
        if cancel.is_cancelled() {
            return DetailsOutcome::Cancelled;
        }
        match result {
            Ok(details) => {
                self.sink.event(SessionEvent::DetailsLoaded {
                    generation,
                    details,
                });
                DetailsOutcome::Sent
            }
            Err(error) => {
                self.details_failed(generation, oid, error);
                DetailsOutcome::Failed
            }
        }
    }

    /// With the generation: a global `OpFailed` could surface an old failure
    /// after a newer selection. Its row kept all the same, which the screen
    /// sends the reader to.
    fn details_failed(&self, generation: u64, oid: Oid, error: GitError) {
        self.commands.keep_row(&error);
        self.sink.event(SessionEvent::DetailsFailed {
            generation,
            oid,
            error,
        });
    }
}
