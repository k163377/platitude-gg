//! `cargo xtask gate` — the pre-merge tests, chosen by machine
//! (internal-docs/反映前テストの機械化.md).
//!
//! The branch's diff, everything that reads it ([`graph`]) and the tests
//! in that reach select the steps ([`plan`]; the verbs are the registered
//! lines, [`lines`], owed whenever the app's QML is reached). Each
//! step is cached by the object ids of what it reads ([`stamp`]); a commit
//! whose every owed step is green is stamped, and the
//! `reference-transaction` hook lets `refs/heads/main` move onto stamped
//! commits only ([`hooks`]).
//!
//! `--host-only` is the daily tier (gate skill「確認は 3 段」), whose stamps
//! the both-sides run reuses. The first red stops the run ([`halt`]) unless
//! `--keep-going`, which `--whole` implies.

mod deps;
mod drift;
mod environment;
mod evidence;
mod execute;
mod graph;
mod halt;
pub(crate) mod hooks;
mod inputs;
mod lines;
mod plan;
mod record;
mod reuse;
mod run;
mod runner;
mod shown;
mod sides;
mod stamp;
mod standing;
mod step;
mod tiers;
pub(crate) mod witnesses;

use std::path::Path;

use halt::Halt;
use record::Waited;
pub(crate) use reuse::preserve_reader;
pub use run::run;
pub(crate) use run::{LandingGate, for_landing, hold_for_landing, running_in};
use stamp::Store;
pub(crate) use standing::standing;

use crate::command::{self, Permission, Where};

/// 段 2, which `land` runs for itself.
pub(crate) static PREMERGE: command::Command = command::Command {
    id: "gate.premerge",
    call: "gate",
    purpose: "the pre-merge tests the branch's diff owes, both OSes",
    run_in: Where::Seat,
    needs: &["a committed branch — the reach is read off the diff against main"],
    permission: Permission::Plain,
};

/// 段 1.
pub(crate) static DAILY: command::Command = command::Command {
    id: "gate.daily",
    call: "gate --related",
    purpose: "the daily tier, run before a change is reported: the host half, its verbs only the \
              lines that show what the change touched; no commit stamp",
    run_in: Where::Seat,
    needs: &[],
    permission: Permission::Plain,
};

/// 段 3.
pub(crate) static WHOLE: command::Command = command::Command {
    id: "gate.whole",
    call: "gate --whole",
    purpose: "stage 3: no diff read, every registered line and periodic test on both sides, \
              stamps ignored",
    run_in: Where::Seat,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static VERDICT: command::Command = command::Command {
    id: "gate.verdict",
    call: "gate verdict <old> <new>",
    purpose: "the reference-transaction hook's question: may main move here",
    run_in: Where::Either,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static INSTALL: command::Command = command::Command {
    id: "gate.install",
    call: "gate install",
    purpose: "point core.hooksPath at the gate's reference-transaction hook",
    run_in: Where::Either,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static DEPS: command::Command = command::Command {
    id: "gate.deps",
    call: "gate deps",
    purpose: "the reach graph itself: what a change reaches, and how",
    run_in: Where::Either,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static COMMANDS: &[&command::Command] =
    &[&PREMERGE, &DAILY, &WHOLE, &VERDICT, &INSTALL, &DEPS];
pub(crate) use graph::{qml_files, stem_of};
pub(crate) use lines::{FILE as LINES_FILE, Lines};
pub(crate) use shown::{Composition, Module};
pub(crate) use tiers::Tiers;

/// What one side's steps stand on. `runner` is the copy its xtask steps
/// start from (`None` under the tests' faked steps).
#[derive(Clone, Copy)]
struct Ground<'a> {
    name: &'a str,
    dir: &'a Path,
    /// The commit the steps' keys are of ([`drift`]).
    head: &'a str,
    store: &'a Store,
    logs: &'a Path,
    runner: Option<&'a Path>,
    /// The Linux side's own copy of the task runner, by the name
    /// `runner::linux_runner` prepared it under — `None` on the host
    /// side, and on a Linux side whose every step a stamp answers for.
    copy: Option<&'a str>,
    /// The gate's own container the copy's verbs go into, by name —
    /// `None` wherever `copy` is, and on a Linux host, where the verbs
    /// run where they stand (`linux::container::exec_in`).
    container: Option<&'a str>,
    /// The run's name for the kept copies of its red steps' logs
    /// (`evidence::keep`).
    run: &'a str,
    /// Where this side's units tally their waits for the machine's room,
    /// for the run's line and record.
    waited: &'a Waited,
    /// When the sides started: every unit's ledger row is an offset from
    /// it, so rows of both sides compare.
    since: std::time::Instant,
    /// The machine's budget, which both sides and every seat draw on.
    pool: &'a crate::budget::Pool,
    /// The tree, which is what the fairness between equals is over.
    seat: &'a str,
    rank: crate::budget::Rank,
    /// `--fresh`: every step runs whether or not a stamp answers, so the
    /// one another tree wrote while this unit queued is not taken either.
    fresh: bool,
    /// The run's stop, which both sides watch ([`halt`]).
    halt: &'a Halt,
}
