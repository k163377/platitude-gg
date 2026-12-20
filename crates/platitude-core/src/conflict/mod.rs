//! Conflict resolution support: which files are conflicted, how far a
//! stepped operation has got, what its two sides are called, and taking
//! one of them wholesale. Handing the merge to an external tool is [`tool`]
//! (not `mergetool`, which would shadow the [`mergetool`] fn).

mod files;
mod stopped;
mod take;
mod tool;

pub use files::{ConflictKind, ConflictedFile, conflicted};
pub use stopped::{Progress, Sides, sides};
pub use take::{Side, take_side};
/// The pre-merge tests' mock of [`available_tools`] (mry builds it into
/// debug builds only).
#[cfg(debug_assertions)]
pub use tool::mock_available_tools;
pub use tool::{available_tools, configured_tool, mergetool, set_merge_tool, user_defined_tools};
