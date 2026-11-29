//! How a test starts this test binary again as a Qt program: one test of
//! its own, run alone with `--ignored` (it is marked so, to run only there),
//! on the offscreen platform.

use std::process::Command;

/// The command that runs `test`, a test's full path, in a Qt child. The
/// caller adds what that test reads and how its output comes back.
pub(crate) fn command(test: &str) -> Command {
    let mut cmd = Command::new(std::env::current_exe().expect("this test binary"));
    cmd.args([
        test,
        "--exact",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ])
    .env("QT_QPA_PLATFORM", "offscreen");
    cmd
}
