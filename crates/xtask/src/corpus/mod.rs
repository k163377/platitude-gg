//! `cargo xtask corpus` — builds the repository the performance record is
//! measured against.
//!
//! Generated, not a live clone of `JetBrains/kotlin`: a fetch changes the
//! rows, the ref tables and the timed commit while `HEAD` holds still, and
//! the record stops being comparable without anything visibly happening
//! (ci/baseline/perf-windows-x64.md §この記録の読み方 2). The output is
//! gigabytes, so git holds the generator.
//!
//! The cost is millions of objects through `git fast-import`, which reads
//! its stream on one thread; the bodies go through four processes at once
//! (`BLOB_IMPORTS`), the commits and trees through one. Going further means
//! asking for fewer objects — a fidelity decision (`shape`, `tree`).
//!
//! Built once, beside the primary checkout's `.git`, for every seat; a run
//! that finds it does nothing. A rebuild gives the same object ids, because
//! the dates and strings are fixed (`shape`).

mod build;
mod git;
mod identity;
mod place;
mod probe;
mod readings;
mod remotes;
mod run;
mod shape;
mod stream;
mod tree;
mod worktrees;

use crate::command::{self, Permission, Where};
use git::git;
use identity::token;

pub use run::run;

pub(crate) static CORPUS: command::Command = command::Command {
    id: "corpus.build",
    call: "corpus",
    purpose: "generate the synthetic repository the performance record is measured against",
    run_in: Where::Seat,
    needs: &["room for the generated repository, and the minutes it takes"],
    permission: Permission::Plain,
};

pub(crate) static COMMANDS: &[&command::Command] = &[&CORPUS];
