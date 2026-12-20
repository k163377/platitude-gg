//! `cargo xtask docs` — the caps of the always-loaded documents
//! ([`caps`]), the quotations held in `tokens` and `commands`, and the
//! ways an edit tears a block off the list it belonged to ([`torn::Kind`],
//! each told in `Kind::say`) in the documents read as rules ([`roots`]).
//! A tear keeps every word in order, so review does not see it.
//!
//! The count reads structure only: line width is `crate::wrap`'s, and
//! sentence shape the writer's.

mod caps;
mod commands;
mod roots;
mod run;
mod tokens;
mod torn;

pub(crate) use caps::oversize;
pub(crate) use roots::covers;
pub use run::run;
pub(crate) use torn::findings;

use crate::command::{self, Permission, Where};
use roots::under;

pub(crate) static CHECK: command::Command = command::Command {
    id: "docs.check",
    call: "docs",
    purpose: "the rule documents' torn blocks, quoted values and command spans",
    run_in: Where::Either,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static SYNC: command::Command = command::Command {
    id: "docs.sync",
    call: "docs --sync",
    purpose: "write the generated cells and spans from the sources they quote",
    run_in: Where::Seat,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static COMMANDS: &[&command::Command] = &[&CHECK, &SYNC];
