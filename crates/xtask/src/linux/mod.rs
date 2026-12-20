//! `cargo xtask linux <command…>` — the workspace on Linux, from a
//! workstation that has none. The rest of the line goes to cargo in a
//! container built from ci/linux/Dockerfile — by WSL's own engine on
//! Windows, docker elsewhere ([`engine`]); an xtask verb gets `cargo
//! xtask` in front. On Linux the container drops out and the command runs
//! where it stands.
//!
//! Five images (the Dockerfile's stages): `core` and `app` are chosen by
//! what the command needs ([`line::stage_for`]) — the small one when it
//! will do, so a run need not download Qt first; `git-build` is
//! `relied-messages`'s, which builds git's master; `bare` and `runtime`
//! belong to the `bare` verb.
//!
//! The build directory (/work/target) and the cargo registry are the
//! engine's volumes, never the host's: one target/ shared between two
//! operating systems is two cargos on one build lock and two sets of
//! fingerprints.
//! Only source reading crosses the host filesystem — slow, but once per
//! build, and a copy inside a volume would be a second answer to "which
//! tree is the real one".
//!
//! A worktree's `.git` names an absolute Windows path that git inside
//! cannot follow, so any git run with /work as its working directory sees
//! a broken repository. Nothing a run depends on stands there
//! (`verify::run` starts the app in a run folder of its own, off `/work`).

mod answers;
mod bare;
mod cache;
pub(crate) mod container;
pub(crate) mod engine;
pub(crate) mod environment;
mod housekeeping;
mod image;
mod launch;
mod line;
mod mounts;
mod options;
pub(crate) mod own;
mod run;
pub(crate) mod runner;
mod sweep;
mod tested;
#[cfg(test)]
mod testkit;
mod witness;

pub(crate) use run::brings_a_container_up;
pub use run::run;
pub(crate) use runner::a_runner_verb;
pub(crate) use sweep::sweep_the_volume;
pub(crate) use tested::tested_on_linux;

use crate::command::{self, Permission, Where};

pub(crate) static RUN: command::Command = command::Command {
    id: "linux.run",
    call: "linux <command>",
    purpose: "run a command against this checkout on Ubuntu, in the container",
    run_in: Where::Seat,
    needs: &[
        "the container engine: WSL 3's wslc on Windows, docker elsewhere (on Linux the command \
         runs where it stands)",
    ],
    permission: Permission::Plain,
};

pub(crate) static VERIFY: command::Command = command::Command {
    id: "linux.verify",
    call: "linux verify-ui <verb>",
    purpose: "the same headless run on the other OS",
    run_in: Where::Seat,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static RUNNER: command::Command = command::Command {
    id: "linux.runner",
    call: "linux runner <name> --gate <pid>",
    purpose: "the gate's own step: build the task runner in there and install this run's copy",
    run_in: Where::Seat,
    needs: &["a gate running in this tree — it names the pid, and this refuses any other"],
    permission: Permission::Plain,
};

pub(crate) static STOP: command::Command = command::Command {
    id: "linux.stop",
    call: "linux [--container <name>] --step <mark> stop",
    purpose: "end what a gate's step left running: in the gate's container what carries its \
              mark, with none named the container the step brought up for itself",
    run_in: Where::Seat,
    needs: &["the step's mark and the container's name, off the gate's failure line"],
    permission: Permission::Plain,
};

pub(crate) static BARE: command::Command = command::Command {
    id: "linux.bare",
    call: "linux bare --discover",
    purpose: "whether the app runs on an Ubuntu carrying only the declared dependencies",
    run_in: Where::Seat,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static WITNESS: command::Command = command::Command {
    id: "linux.witness",
    call: "linux witness",
    purpose: "keep what stands on this host around a container engine that gives no answer, \
              before anything ends it",
    run_in: Where::Either,
    needs: &["Windows: what it takes is of wslc's session process"],
    permission: Permission::Plain,
};

pub(crate) static COMMANDS: &[&command::Command] =
    &[&RUN, &VERIFY, &RUNNER, &STOP, &BARE, &WITNESS];
