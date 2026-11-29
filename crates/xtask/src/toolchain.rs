//! The Rust toolchain a tree pins, and how a process is started on a pin
//! other than the one this process runs on.
//!
//! rustup hands every process under a toolchain it started that
//! toolchain's name, which it reads again before any tree's pin: a `cargo`
//! this process starts in another tree builds with this process's
//! toolchain, whatever that tree pins. On Windows rustup also puts that
//! toolchain's own bin on PATH — behind the proxies in `CARGO_HOME/bin`, so
//! the `cargo` and `rustc` a child finds are still the proxies, and the
//! name decides.

use std::process::Command;

/// The file a tree pins its toolchain in.
pub(crate) const PIN: &str = "rust-toolchain.toml";

/// The toolchain rustup runs a process on, over any tree's pin.
const NAME: &str = "RUSTUP_TOOLCHAIN";

/// How rustup chose the toolchain it named: this process's choice, not
/// the name [`start_on`] gives.
const SOURCE: &str = "RUSTUP_TOOLCHAIN_SOURCE";

/// `channel = "…"` of `rust-toolchain.toml`.
fn channel(pin: &str) -> Option<String> {
    pin.lines()
        .filter_map(|line| line.trim().strip_prefix("channel"))
        .filter_map(|rest| rest.trim_start().strip_prefix('='))
        .map(|value| {
            value
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_string()
        })
        .find(|value| !value.is_empty())
}

/// The channel a tree pins, `show` reading a file of it by its path from
/// the tree's root.
pub(crate) fn pinned_at(show: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    show(PIN).and_then(|pin| channel(&pin))
}

/// `command` runs on `toolchain`, and so does every rustup proxy it starts.
pub(crate) fn start_on(command: &mut Command, toolchain: &str) {
    command.env(NAME, toolchain).env_remove(SOURCE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pin_is_its_channel() {
        let show = |path: &str| {
            (path == PIN)
                .then(|| "[toolchain]\nchannel = \"1.100.1\"\ncomponents = [\"clippy\"]\n".into())
        };
        assert_eq!(pinned_at(&show).as_deref(), Some("1.100.1"));
        assert_eq!(pinned_at(&|_| None), None);
        assert_eq!(pinned_at(&|_| Some("[toolchain]\n".into())), None);
    }
}
