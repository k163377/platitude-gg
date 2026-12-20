//! `cargo xtask verify-ui` — one command from source to a judged
//! headless run: release build (QML is embedded in the binary), offscreen
//! QPA with an explicit font dir, the `_PGG_AUTO_*` hooks, a bounded wait
//! with a kill guard, and a verdict off the run's own lines (`outcome`).

mod child;
mod contract;
mod coverage;
mod faults;
pub(crate) mod gaps;
pub(crate) mod git_shim;
mod held;
mod look;
mod loops;
mod misreads;
pub(crate) mod nets;
mod observed;
mod options;
mod outcome;
mod overrides;
mod ownership;
mod perf;
mod records_check;
mod repos;
mod run;
mod seed;
mod shim;
mod shot_check;
mod stages;
#[cfg(test)]
mod tests;
mod thrown;
mod unassigned;
mod unheard;
mod verbs;
mod wedge;

pub(crate) use child::{LET_GO_FILE, WRITES_JOINING};
pub use coverage::run as verbs;
pub(crate) use faults::run as wedge_check;
pub(crate) use held::{held_until_let_go, held_until_let_go_when};
pub(crate) use look::look_into;
pub(crate) use options::{WATCHDOG_MS, canonical_line, suite_words};
pub(crate) use ownership::{
    RUN_BASES, ResourceClaim, claim_dir, claim_resource, keep, sweep_yesterdays_runs,
};
pub(crate) use records_check::{lines as records_lines, run as records_check};
pub use run::run;
pub(crate) use shot_check::{lines as shot_lines, run as shot_check};
pub(crate) use verbs::judgment_of;
pub(crate) use wedge::TRAIL_FILE;

use crate::command::{self, Permission, Where};

pub(crate) static UI: command::Command = command::Command {
    id: "verify.ui",
    call: "verify-ui <verb>",
    purpose: "one headless run from source to a judged screenshot",
    run_in: Where::Seat,
    needs: &["a verb the harness answers to (.claude/skills/verify-ui/verbs.md)"],
    permission: Permission::Plain,
};

pub(crate) static VERBS: command::Command = command::Command {
    id: "verify.verbs",
    call: "verbs",
    purpose: "the registered lines against the harness, the judgment rows and the sources",
    run_in: Where::Either,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static WEDGE: command::Command = command::Command {
    id: "verify.wedge",
    call: "wedge-check",
    purpose: "whether the harness still catches a run that only looks finished",
    run_in: Where::Seat,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static SHOT: command::Command = command::Command {
    id: "verify.shot",
    call: "shot-check",
    purpose: "whether a picture a read landed in is taken again from its source",
    run_in: Where::Seat,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static RECORDS: command::Command = command::Command {
    id: "verify.records",
    call: "records-check",
    purpose: "whether a completion waits for its write's records in the command log",
    run_in: Where::Seat,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static COMMANDS: &[&command::Command] = &[&UI, &VERBS, &WEDGE, &SHOT, &RECORDS];
