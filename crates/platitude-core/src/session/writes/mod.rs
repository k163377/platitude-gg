//! A write as a value ([`Write`]): what the press asks for, and everything
//! the queue and the screen are told about it — its kind, what it may
//! change, the names it takes off the screen, what is read behind it, the
//! git it runs — out of one arm over that value ([`Planned`]), so none of
//! them is written for arguments the others do not see. A press's one door
//! in is [`RepoSession::submit`], which answers with what the tab registers
//! the write under ([`Accepted`]); a fetch nobody asked for goes in by
//! `submit_unasked_fetch`, and the queue's acceptance under both is
//! `submit.rs`'s.
//!
//! Each area's writes are an enum of their own, with the code that runs
//! them: [`TreeWrite`] — the index and the files, a commit, the moves, the
//! worktrees; [`HistoryWrite`] — merges, rebases, the sequencer's edits, the
//! conflicts; [`NameWrite`] — branches, tags and upstreams here;
//! [`RemoteWrite`] — fetch, pull, the pushes, the remotes' configuration, a
//! remote's branches; [`FarTagWrite`] — a remote's tags; [`StashWrite`]; and
//! [`ElsewhereWrite`] — what puts work into another worktree or reads it
//! out of one.
//!
//! **Each arm of a `plan` takes its variant whole**, with no `..`: a field
//! added to a write is a compile error in the one arm that decides
//! everything off it. A footprint is written in its arm, never taken from
//! the kind, so a new write cannot inherit a narrower one by its kind.

use super::leaving::Pending;
use super::*;

mod elsewhere;
mod far_tags;
mod head;
mod held;
mod history;
mod names;
mod plan;
mod remotes;
mod stashes;
mod stop;
mod submit;
mod tree;

pub use elsewhere::ElsewhereWrite;
pub use far_tags::FarTagWrite;
pub(in crate::session) use head::AsPressed;
pub use head::HeadSeen;
pub(in crate::session) use held::ref_now;
pub use history::HistoryWrite;
pub(in crate::session) use history::merge_target;
pub use names::NameWrite;
pub(super) use plan::Task;
use plan::{Orders, Planned, task};
pub use remotes::RemoteWrite;
use remotes::fetch_footprint;
pub(in crate::session) use remotes::pull_pressed;
pub use stashes::StashWrite;
pub use tree::{MoveSeen, TreeWrite};

/// One write, as the press asks for it.
pub enum Write {
    Tree(TreeWrite),
    History(HistoryWrite),
    Name(NameWrite),
    Remote(RemoteWrite),
    FarTag(FarTagWrite),
    Stash(StashWrite),
    Elsewhere(ElsewhereWrite),
}

/// What the queue took a write under: the id every event about it carries,
/// what it may change until it settles, and the names it takes off the
/// screen at the press — read off the same value the git it runs is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accepted {
    pub id: OperationId,
    pub footprint: Footprint,
    pub removes: Vec<Removed>,
}

/// A name a write takes away, as the screen keys its row: what leaves the
/// screen at the press and comes back on a refusal (デザイン規約
/// §消す操作は先に画面から消す). Which rows a name stands for beyond its
/// own — a remote tag's row where only the remote had it, a worktree's chip
/// and its branch's mark — is the screen's to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Removed {
    /// A branch here.
    Branch(String),
    /// A remote branch, by the name its row is listed under (`origin/x`).
    RemoteBranch(String),
    /// A tag here.
    Tag(String),
    /// A tag on a remote, by its name.
    FarTag(String),
    /// A stash entry, by its commit: the selector its row was listed under
    /// moves as a write ahead of it drops or pops another entry.
    Stash(Oid),
    /// A worktree, by its path as git lists it.
    Worktree(String),
}
