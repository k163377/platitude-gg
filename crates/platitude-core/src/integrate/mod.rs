//! Merge, rebase, cherry-pick and revert, plus the continue / abort / skip
//! routing they share.
//!
//! `--no-edit` is passed wherever git accepts it, though `GIT_EDITOR=true`
//! already prevents a hang: it keeps the intent visible in the logged
//! command line.

mod merge;
mod pick;
mod rebase;
mod resolve;

use crate::opstate;

pub use merge::{MergeOptions, merge, refused_over_work, stopped_message};
pub use pick::{cherry_pick, revert};
pub use rebase::{
    RebaseOptions, RebaseOutcome, RebaseStop, rebase, rebase_progress, rebase_standing,
};
pub use resolve::{Continuation, InProgress, StopSeen, resolve, resolve_current, standing_commits};

pub(crate) use merge::{MergeName, message_naming};
pub(crate) use rebase::{landed, lock_named, rebase_command, turned_down, work_is_in_the_way};

/// The row a merge or a rebase was pressed on, held from the press to the
/// write: its commit, and the ref the row drew where it drew one, in full
/// (`refs/heads/main`). A name is git's to read again when the write runs,
/// and reads as another ref where one shares it — a branch and a tag both
/// `release`, or a tag only a remote carries beside a branch of its name —
/// or where the name moved since. **The write takes the row's commit**: a
/// merge hands git the ref's name only while the ref is read standing on
/// that commit, by the name git reads as it alone — so the merge is titled
/// and its conflicts labelled by the name, where a commit's id would be
/// written into both —, and the commit's id otherwise, titled by the ref; a
/// rebase hands the commit. Where the ref stands elsewhere once it landed,
/// it is told then (`session::writes::history`,
/// `SessionEvent::RowRefMoved`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pressed {
    pub oid: crate::oid::Oid,
    pub name: Option<String>,
}

/// Where an operation that can stop part-way came to rest. A conflict stop
/// is where an ordinary merge or pick ends up, so it must not read as a
/// failure; no exit code tells the two apart, so each command asks the
/// repository whether its operation is left standing.
///
/// `rebase` answers [`RebaseOutcome`] first (it also has the refusal a
/// stash gets past) and becomes one of these after the carry
/// (`session::build::rewrite_carrying`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landing {
    /// git took the operation to the end: a commit, a fast-forward, a
    /// branch that was already in, or a sequence walked to its last step.
    Done,
    /// git stopped and left the operation standing. Nothing failed; the way
    /// on is the exit card (デザイン規約 §進行中の操作から出る).
    Stopped,
    /// A pull whose branch HEAD had left: the branch came up by its name
    /// ([`crate::remote::fast_forward`]), and HEAD, the index and the files
    /// are as they were.
    Aside,
}
