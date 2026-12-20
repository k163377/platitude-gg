//! Pure rules for what the standing repository state lets the UI offer:
//! where a press on a ref lands and what leaving a stopped operation costs
//! ([`moves`]), and what the details pane's message boxes do. Every
//! refusal encoded here is git's own (the doc on each item). A menu is the
//! type's ([`crate::menu`]), which reads the words here: the row's kind and
//! lead, the tree ([`TreeStanding`]) and what is over there ([`FarSide`]).
//!
//! Nothing here runs git. A git command still running is no input: the
//! menus stand on the tree as it was asked (`RepoPage.treeAtAsk`).
//!
//! **These are the rules, and the app holds no copy.** It asks by value
//! through `GitFacts` (`switchMove` for `RepoPage.switchToRef`,
//! `messageEdit` for the boxes), and what follows from the standing state
//! arrives as `WorktreeModel` properties derived at drain (`movesBlocked` /
//! `leaveUndoes` / `leaveCode` / `opSkipFree`). QML keeps only the lookups
//! that feed them and the `qsTr` wording.

mod far;
mod message;
mod moves;
mod pull;
mod row;
mod tree;
mod upstream;
mod worktree;

pub use far::{BranchFar, FarSide, TagDeleteHeld, TagFar, TagSides, Tracks};
pub use message::{MessageEdit, message_edit};
pub use moves::{
    SwitchAction, SwitchTarget, leave_code, leaving_undoes, move_landed, moves_blocked,
    skip_is_free, switch_action,
};
pub use pull::PullRuns;
pub use row::{Leads, RefKind};
pub use tree::{MovedBranch, TreeStanding, is_current_branch, op_stands};
pub use upstream::{UpstreamPlace, upstream_place};
pub use worktree::{WorktreeCheckout, WorktreeRename, worktree_rename};
