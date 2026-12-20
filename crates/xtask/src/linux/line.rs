//! The command a line asks for: how it is spelled in the container, and
//! which image it needs.

/// Task-runner verbs worth running in there. Naming one means `cargo xtask
/// <verb>`, so the command reads the same as on the host.
pub(super) const XTASK_VERBS: [&str; 6] = [
    "verify-ui",
    "demo-repo",
    "qmltest",
    "sweep",
    "relied-messages",
    // Drives verify-ui on its own: the container's records hold.
    "records-check",
];

/// Cargo verbs that build something (one-letter aliases included), and
/// so care which stage they run in. A verb missing here only picks the
/// smaller image and fails to build, loudly — unlike a missing lock flag
/// ([`UNLOCKED_VERBS`]).
const BUILD_VERBS: [&str; 11] = [
    "build", "check", "test", "clippy", "bench", "run", "doc", "b", "c", "t", "r",
];

/// The cargo verbs handed to the container without `--locked`; everything
/// else gets it.
///
/// Locked by default because /work is the host's checkout: a verb this
/// forgot would silently rewrite the host's lock file (CLAUDE.md 絶対制約:
/// a dependency change is a human's decision), while a verb wrongly given
/// the flag stops loudly. So only `fmt` (`cargo-fmt` rejects the flag) and
/// the verbs whose purpose is to move the lock or the manifest. A
/// third-party subcommand that rejects the flag: run it through
/// `--shell`, or add it here.
const UNLOCKED_VERBS: [&str; 9] = [
    "fmt",
    "update",
    "generate-lockfile",
    "add",
    "remove",
    "clean",
    "new",
    "init",
    "help",
];

/// The packages that hold no Qt. Anything else reaches platitude-app,
/// including a bare `cargo test` (the default members have the app).
const QT_FREE: [&str; 2] = ["platitude-core", "xtask"];

/// Cargo's own options that take their value in the next word: in
/// `cargo --config net.retry=2 test` the subcommand is not the first word
/// without a dash. (`--flag=value` is one word.)
const GLOBAL_OPTIONS_WITH_A_VALUE: [&str; 5] = ["--explain", "--color", "--config", "-C", "-Z"];

/// Where the subcommand stands in the line, past cargo's own options, or
/// `None` for a line that has none (`--version`, `--list`).
///
/// An unknown option is read as a flag, so its value would be taken for
/// the subcommand: the loud kind of wrong (cargo says "no such
/// subcommand"), never a line quietly unlocked ([`UNLOCKED_VERBS`]).
fn subcommand_at(rest: &[String]) -> Option<usize> {
    let mut at = 0;
    while let Some(word) = rest.get(at) {
        if word == "--" {
            return None;
        }
        if !word.starts_with('-') {
            return Some(at);
        }
        if GLOBAL_OPTIONS_WITH_A_VALUE.contains(&word.as_str()) {
            at += 1;
        }
        at += 1;
    }
    None
}

/// What to run inside: a cargo command, with `xtask` folded in for the
/// task runner's own verbs (the alias carries `--locked` already,
/// .cargo/config.toml), and `--locked` spelled on unless the subcommand
/// is one of [`UNLOCKED_VERBS`].
///
/// With `copy` (a prepared task runner, [`super::runner`]) the line starts
/// from it: no cargo, no resolve across the mount.
pub(super) fn command_line(rest: &[String], copy: Option<String>) -> Vec<String> {
    if let Some(copy) = copy {
        let mut line = vec![copy];
        line.extend(rest.iter().cloned());
        return line;
    }
    let mut line = vec!["cargo".to_string()];
    line.extend(rest.iter().cloned());
    // A line with no subcommand resolves nothing, so there is nothing to
    // lock and nowhere to put it.
    let Some(at) = subcommand_at(rest) else {
        return line;
    };
    let verb = rest[at].as_str();
    if XTASK_VERBS.contains(&verb) {
        // At the subcommand, not always the front: `--offline verify-ui`.
        line.insert(at + 1, "xtask".to_string());
        return line;
    }
    // Only the caller's options: a `--locked` past `--` belongs to the
    // program being run. `--frozen` includes `--locked`.
    let options = rest.split(|word| word == "--").next().unwrap_or(rest);
    let spelled = options
        .iter()
        .any(|word| word == "--locked" || word == "--frozen");
    if !UNLOCKED_VERBS.contains(&verb) && !spelled {
        // Right after the subcommand, where the gate spells it
        // (`gate::plan`) — `line` carries "cargo" in front of `rest`.
        line.insert(at + 2, "--locked".to_string());
    }
    line
}

/// Which image the command needs. Nothing here is a guess about Qt itself:
/// either the command names only Qt-free packages, or it can reach the app.
pub(super) fn stage_for(rest: &[String]) -> &'static str {
    let Some(verb) = subcommand_at(rest).map(|at| rest[at].as_str()) else {
        // A bare `--shell`, or a line that is all options. The small
        // image opens; --stage app asks for the other one.
        return "core";
    };
    if verb == "relied-messages" {
        // `master` builds git's master; the rest read no Qt either.
        return "git-build";
    }
    if XTASK_VERBS.contains(&verb) {
        // verify-ui and qmltest need Qt; the rest are not worth a second
        // answer.
        return "app";
    }
    if !BUILD_VERBS.contains(&verb) {
        return "core";
    }
    let packages: Vec<&str> = rest
        .windows(2)
        .filter(|pair| matches!(pair[0].as_str(), "-p" | "--package"))
        .map(|pair| pair[1].as_str())
        .collect();
    if !packages.is_empty() && packages.iter().all(|p| QT_FREE.contains(p)) {
        "core"
    } else {
        "app"
    }
}

#[cfg(test)]
mod tests;
