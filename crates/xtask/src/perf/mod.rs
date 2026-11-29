//! `cargo xtask perf` — the memory / startup / fps measurement, repeated
//! the same way every time. What each flag does is on the usage page
//! (`usage/measurement.rs`).
//!
//! The record in `ci/baseline/perf-windows-x64.md` is only worth anything
//! if the run behind it can be repeated exactly, so the conditions live
//! here: release build, a real window (offscreen reports neither memory
//! nor fps honestly) on one named screen, warm cache, the `_PGG_AUTO_*`
//! hooks, WorkingSet sampled every 100ms for its maximum, causal
//! `perf_done`, and an outer kill guard.
//!
//! The machine is a condition too: a covered window, a locked session, a
//! sleeping screen and a parallel build all read exactly like a slower
//! application, so the run measures them and refuses
//! (`perf::sampler::Conditions`). So is the benchmark repository: a fetch
//! changes the rows, the ref tables and the commit the interaction opens
//! while `HEAD` holds still, so `perf::corpus` fingerprints it either side
//! of the runs.
//!
//! Every invocation starts with a calibration run that weighs the font
//! database's population, which the record reads the budget line net of
//! ([`fonts`]; `--no-font-walk` leaves it out).

mod artifacts;
mod attribution;
mod build;
mod cases;
mod corpus;
mod display;
mod experiment;
mod fonts;
mod identity;
mod interactions;
mod measure;
mod options;
mod reading;
mod report;
mod rig;
mod run;
mod sampler;
mod warmth;

use crate::command::{self, Permission, Where};
use build::{build, build_in, qt_for};
use options::Options;
use reading::Reading;
use report::mb;
use run::{guard_the_window, run_options};

pub use run::run;

/// The escape is read by `guard_the_window`.
pub(crate) static PERF: command::Command = command::Command {
    id: "perf.measure",
    call: "perf --repo <path>",
    purpose: "the four budget numbers, measured against a repository",
    run_in: Where::Seat,
    needs: &[
        "a repository to measure against",
        "the machine still — the run refuses load that was not the application",
    ],
    permission: Permission::Escape(crate::hook::approval::GUI_APPROVAL_FLAG),
};

pub(crate) static COMMANDS: &[&command::Command] = &[&PERF];

/// How often the samplers look, and how often the wait in
/// [`measure`] comes round.
const SAMPLE_MS: u64 = 100;
