//! `cargo xtask land [<branch>]` — the one way a branch reaches main
//! (steps: internal-docs/反映前テストの機械化.md §land).
//!
//! A merge typed in the primary checkout inherits whatever HEAD is there:
//! a detached HEAD or a stray branch fast-forwards the wrong thing or
//! strands the commits. This verb reads where main actually is and picks
//! the safe move. Its fast-forward is what spends the permit
//! (hook/permit.rs).

mod approval;
mod commands;
pub(crate) mod hold;
mod leftovers;
pub(crate) mod line;
mod record;
mod run;
mod slot;
mod tags;
mod versions;

pub(crate) use commands::{COMMANDS, LAND, LEAVE, LINE};
pub(crate) use run::run;
