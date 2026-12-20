//! Core domain logic for platitude-gg: git subprocess execution, output
//! parsing, commit-graph computation and the domain model.
//!
//! Free of Qt and any bridge, so it survives a bridge swap unchanged.

pub mod avatar;
pub mod branch;
pub mod commit;
pub(crate) mod config;
pub mod conflict;
pub mod details;
pub mod discards;
pub mod doors;
pub mod eol;
pub mod error;
pub mod find;
pub mod footprint;
pub mod graph;
pub mod hiding;
pub mod highlight;
pub mod identity;
pub mod integrate;
pub mod intraline;
pub mod lfs;
pub mod mem;
pub mod menu;
pub mod model;
pub mod offers;
pub mod oid;
pub mod operation;
pub mod opstate;
pub mod parse;
pub mod parts;
pub mod patch;
pub mod picture;
pub mod preview;
pub mod process;
pub mod publish;
pub mod reachable;
pub mod rebase_plan;
pub mod ref_files;
pub mod ref_name;
pub mod refs;
#[cfg(test)]
mod refusing;
pub(crate) mod relied_messages;
pub mod remote;
pub mod repo;
pub mod report;
pub mod reveal;
pub(crate) mod rewritten;
pub(crate) mod scratch;
pub mod sequencer;
pub mod session;
pub mod settings;
pub mod stage;
pub mod stash;
pub mod status;
pub mod tag;
#[cfg(test)]
mod temp;
pub mod textfind;
pub mod trailers;
pub mod version;
#[cfg(test)]
mod wait;
pub mod web_link;
pub mod word;
pub mod worktrees;

// Declarations and re-exports only (.claude/rules/structure.md §分割「クレート root」).
pub use error::GitError;
pub use model::{AheadBehind, CommitMeta, Name, StrPool};
pub use oid::Oid;
pub use operation::{Lane, OperationId, OperationKind};
pub use process::{
    CommandEnd, CommandObserver, DEFAULT_TIMEOUT, GitCommand, GitExecutor, GitOutput, Kept,
};
pub use repo::{ObjectFormat, RepoInfo};
pub use report::{RemoteWhy, ReportKind, StopPress, WriteReport};
pub use version::{GitVersion, MINIMUM_GIT};
