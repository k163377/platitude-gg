//! What the measured process weighed, and what the machine around it was
//! doing meanwhile — which says whether the weight is a reading at all: a
//! locked session, a dark screen and a parallel build all look like a slow
//! application.
//!
//! One resident sampler for the whole run: a PowerShell per 100ms sample
//! would perturb what is measured. Linux reads `/proc` directly.

mod conditions;
mod host;
#[cfg(target_os = "linux")]
mod linux;
mod sample;
mod series;
#[cfg(test)]
mod tests;
mod watch;
#[cfg(windows)]
mod windows;

pub(super) use conditions::{Conditions, Limits};
pub(super) use host::{keep_awake, wait_for_quiet};
pub(super) use watch::arm;
#[cfg(windows)]
pub(super) use windows::{CREATE_SUSPENDED, Lines, await_line, end};
