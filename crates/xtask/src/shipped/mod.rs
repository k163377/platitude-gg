//! `cargo xtask shipped` — the one run of the build nobody else here makes.
//!
//! Every other command builds with the verification harness
//! (`crate::app_build::HARNESS_FEATURE`). A QML file in `platitude.ui` that
//! names a type from `platitude.auto` resolves in a harness build and
//! fails to load `Main.qml` in this one — no window at all.
//! `cargo xtask structure` catches that statically ([`crate::structure`]
//! §modules); this catches the rest by starting the real thing offscreen
//! and reading what the QML engine says.
//!
//! The run waits for the app's word that its window loaded
//! ([`window::LOADED`]): a load takes as long as the machine makes it, and
//! a stretch of clock that ends first says nothing about the QML. Then the
//! window stands ([`window::STAND`]) — the one wait whose end is the answer
//! (`wait::stood`): a window still there at the end stood that long. This
//! runner then ends it: a shipped build has no watchdog (that is a harness
//! knob). The end is the stop an IDE sends, which the window must answer as
//! its own close — Ctrl+C through a console on Windows ([`console`]),
//! SIGINT elsewhere ([`signal`]); a failed run ends with a kill.

#[cfg(windows)]
mod console;
mod run;
#[cfg(unix)]
mod signal;
mod stop;
mod verdict;
mod window;

pub use run::run;

use crate::command::{self, Permission, Where};

pub(crate) static SHIPPED: command::Command = command::Command {
    id: "shipped.build",
    call: "shipped",
    purpose: "the build without the verification harness — the one nobody else makes",
    run_in: Where::Seat,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static COMMANDS: &[&command::Command] = &[&SHIPPED];
