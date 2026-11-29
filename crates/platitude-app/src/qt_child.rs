//! How a test starts this test binary again as a Qt program: one test of
//! its own, run alone with `--ignored` (it is marked so, to run only there),
//! on the offscreen platform, and keeping no compiled QML (`qml_cache`).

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
    .env("QT_QPA_PLATFORM", "offscreen")
    .env(crate::qml_cache::SWITCH, crate::qml_cache::NONE_KEPT);
    cmd
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    /// Without the switch, every child would leave compiled QML in a
    /// person's cache directory, the place Qt names after this binary
    /// (`qml_cache` says why no start keeps it).
    #[test]
    fn a_qt_child_is_handed_the_switch_that_keeps_none() {
        let cmd = super::command("any::test");
        let switch = cmd
            .get_envs()
            .find(|(name, _)| *name == OsStr::new(crate::qml_cache::SWITCH))
            .and_then(|(_, value)| value);
        assert_eq!(switch, Some(OsStr::new(crate::qml_cache::NONE_KEPT)));
    }
}
