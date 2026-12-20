//! Stash listing and stash operations.
//!
//! **An entry is acted on by its commit, never by its number**: the
//! numbering (`stash@{0}`) shifts under every push and drop — the writes
//! queued ahead, another worktree's (`refs/stash` is shared by every
//! worktree), another program's —, so a number read off a listing can name
//! another entry by the time git acts. git takes a commit for an apply;
//! a drop takes a place in the list, which [`place`] names so git finds
//! the entry itself as it removes it, and a pop is the two in turn
//! ([`pop`]).

mod apply;
mod label;
mod list;
mod placed;
mod push;
mod rename;
mod standing;
#[cfg(test)]
mod testkit;

pub use apply::{apply, drop_if_listed, pop, pop_with_index};
pub use label::{is_valid_message, label_in};
pub use list::{STASH_FORMAT_ARG, StashEntry, StashParseError, load, parse_stashes};
pub use placed::{Placed, drop, place};
pub use push::{PushOptions, Untracked, marked, push, push_marked};
pub use rename::rename;
pub use standing::{StashStanding, standing};
