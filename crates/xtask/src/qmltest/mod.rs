//! `cargo xtask qmltest` — the `tst_*.qml` tests (what only the item tree
//! can answer), run by Qt's own `qmltestrunner`.

use crate::command::{self, Permission, Where};

mod evidence;
mod files;
mod log;
mod run;
mod runner;
mod staging;
mod thrown;
mod whose;

pub(crate) use evidence::LINUX_EVIDENCE;
pub use run::run;

pub(crate) static QMLTEST: command::Command = command::Command {
    id: "qmltest.run",
    call: "qmltest",
    purpose: "the QtTest files, run by Qt's own runner, one process each and several side by side",
    run_in: Where::Seat,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static TOGETHER: command::Command = command::Command {
    id: "qmltest.together",
    call: "qmltest --together",
    purpose: "every QtTest file in one qmltestrunner: the whole gate's run, where files not independent show",
    run_in: Where::Seat,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static COMMANDS: &[&command::Command] = &[&QMLTEST, &TOGETHER];
