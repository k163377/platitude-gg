//! The Rust toolchain a tree pins.

/// `channel = "…"` of `rust-toolchain.toml`.
pub(crate) fn channel(pin: &str) -> Option<String> {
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
