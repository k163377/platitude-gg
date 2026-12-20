//! How a write becomes what the queue runs ([`Planned`]): each area's arm
//! ([`Write::plan`]) and the pieces every arm builds it from.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use super::super::leaving::Pending;
use super::*;

impl Write {
    /// Everything the queue is told about this write, and the git it runs.
    pub(super) fn plan(self, s: &Arc<RepoSession>) -> Planned {
        match self {
            Self::Tree(write) => write.plan(s),
            Self::History(write) => write.plan(s),
            Self::Name(write) => write.plan(s),
            Self::Remote(write) => write.plan(s),
            Self::FarTag(write) => write.plan(s),
            Self::Stash(write) => write.plan(s),
            Self::Elsewhere(write) => write.plan(s),
        }
    }
}

macro_rules! into_write {
    ($($area:ident => $variant:ident),* $(,)?) => {
        $(impl From<$area> for Write {
            fn from(write: $area) -> Self {
                Self::$variant(write)
            }
        })*
    };
}

into_write! {
    TreeWrite => Tree,
    HistoryWrite => History,
    NameWrite => Name,
    RemoteWrite => Remote,
    FarTagWrite => FarTag,
    StashWrite => Stash,
    ElsewhereWrite => Elsewhere,
}

/// What a write runs once its turn comes.
pub(in crate::session) type Task = Box<
    dyn FnOnce(
            GitExecutor,
            RepoInfo,
            CancellationToken,
        ) -> Pin<Box<dyn Future<Output = Result<(), GitError>> + Send>>
        + Send,
>;

/// `run` as a [`Task`].
pub(super) fn task<F, Fut>(run: F) -> Task
where
    F: FnOnce(GitExecutor, RepoInfo, CancellationToken) -> Fut + Send + 'static,
    Fut: Future<Output = Result<(), GitError>> + Send + 'static,
{
    Box::new(move |exec, repo, cancel| Box::pin(run(exec, repo, cancel)))
}

/// The other worktrees whose orders a write takes a turn in beside its own
/// (`session::write_order`).
pub(super) enum Orders {
    /// This worktree's alone.
    Own,
    /// Those of the worktrees whose git directories these are: it puts work
    /// into them (a restore of work thrown away there), so what was accepted
    /// there before it runs first, and nothing accepted there after it runs
    /// under it.
    Into(Vec<PathBuf>),
    /// That of the worktree at this path, as git spells it: it reads work
    /// out of it, so what a session of this process accepted there first is
    /// done before it reads. A tree nobody here writes to has no order.
    Reading(String),
}

/// Everything the queue is told about one write, out of one arm.
pub(super) struct Planned {
    pub(super) kind: OperationKind,
    pub(super) after: AfterWrite,
    pub(super) footprint: Footprint,
    pub(super) removes: Vec<Removed>,
    /// The commits only the names it deletes hold, which leave the graph
    /// at the press (`session::leaving`); resolved against the screen as
    /// the press is planned.
    pub(super) leaving: Option<Pending>,
    pub(super) orders: Orders,
    /// Whether it changes what this worktree holds, so this worktree's
    /// order serves it in turn: its kind's word
    /// ([`OperationKind::writes_here`]), or a push that writes here too
    /// ([`Self::writing_here`]).
    pub(super) writes_here: bool,
    pub(super) task: Task,
}

impl Planned {
    /// A write of `kind` that may change `footprint`, read behind as `after`
    /// says, taking nothing off the screen, in this worktree's order alone.
    pub(super) fn new(
        kind: OperationKind,
        after: AfterWrite,
        footprint: Footprint,
        task: Task,
    ) -> Self {
        Self {
            kind,
            after,
            footprint,
            removes: Vec::new(),
            leaving: None,
            orders: Orders::Own,
            writes_here: kind.writes_here(),
            task,
        }
    }

    /// The same, taking `removes` off the screen at the press and the
    /// commits only `leaving` held off the graph.
    pub(super) fn taking(self, removes: Vec<Removed>, leaving: Option<Pending>) -> Self {
        Self {
            removes,
            leaving,
            ..self
        }
    }

    /// The same, taking a turn in `orders` too.
    pub(super) fn in_orders(self, orders: Orders) -> Self {
        Self { orders, ..self }
    }

    /// The same, for a push that writes this repository's configuration as
    /// well — an upstream recorded, branches untracked from a remote branch
    /// it deletes or moved to the one it replaces it with: in this
    /// worktree's order, as a write of a session that went is in a new
    /// one's, so a rename accepted after it cannot run under it and leave
    /// its `branch.<name>.*` behind (`session::write_order`).
    pub(super) fn writing_here(self) -> Self {
        Self {
            writes_here: true,
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integrate::StopSeen;

    /// What a write names is settled as it is planned, ahead of any git. A pull
    /// only fast-forwards and a commit only moves HEAD, so the operation read
    /// while either runs is none of its own; a stash of everything and an
    /// unstage of everything take one away, and a pick has its own standing.
    #[tokio::test]
    async fn a_write_names_the_operation_only_where_one_comes_or_goes_with_it() {
        let head = HeadSeen::on("main", None);
        let stop = StopSeen::default();
        let each: [(Write, bool); 5] = [
            (RemoteWrite::Pull { head: head.clone() }.into(), false),
            (
                TreeWrite::Commit {
                    message: "more".into(),
                    options: CommitOptions::default(),
                    head: head.clone(),
                    stop: stop.clone(),
                }
                .into(),
                false,
            ),
            (TreeWrite::UnstageAll { stop: stop.clone() }.into(), true),
            (
                StashWrite::Push {
                    message: String::new(),
                    options: stash::PushOptions::default(),
                    paths: Vec::new(),
                    stop,
                }
                .into(),
                true,
            ),
            (
                HistoryWrite::CherryPick {
                    oid: Oid::from_hex(&[b'1'; 40]).expect("an object id"),
                    head,
                }
                .into(),
                true,
            ),
        ];
        let session = crate::session::tests::refusing::session(Default::default());
        for (write, names) in each {
            let Planned {
                kind, footprint, ..
            } = write.plan(&session);
            assert_eq!(
                footprint.names_operation(),
                names,
                "{kind:?}: {footprint:?}"
            );
        }
        crate::wait::bounded("the session's close", session.close_and_wait())
            .await
            .expect("nothing was running");
    }
}
