use std::process::Command;

use super::{READ_TO_RESOLVE, carried, watched_from_inside};
use crate::linux::image::IMAGE;
use crate::linux::mounts::WORK;
use crate::linux::testkit::words;

/// A copy that is not there is a preparation that did not happen: the
/// script stops, and holds no cargo on any road, the red one included.
#[test]
fn a_line_that_names_a_copy_stops_when_the_copy_is_not_there() {
    let copy = "/work/target/gate-runner/xtask-1758-40";
    let line = watched_from_inside(&[copy.to_string(), "verify-ui".into()], Some(copy));
    let script = &line[2];
    assert!(
        !script.contains("cargo --version") && !script.contains("sha256sum"),
        "nothing in there resolves, so nothing looks at what a resolve reads: {script}"
    );
    assert!(script.contains("pgg-probe ran"), "a red line is still said");
    assert!(
        script.starts_with(&format!("if [ ! -x {copy} ]; then")),
        "{script}"
    );
    assert!(script.contains("exit 127"), "{script}");
    // The guard is the copy's alone: a cargo line is the line it was.
    let cargo = watched_from_inside(&words("cargo test --locked -p platitude-core"), None);
    assert!(cargo[2].starts_with("look()"), "{}", cargo[2]);
}

/// The container is `--rm`: what it did not say while it ran is gone.
/// The look is taken before the command and printed only if it fails.
#[test]
fn the_command_runs_bracketed_by_a_look_at_what_a_resolve_reads() {
    let line = watched_from_inside(&words("cargo xtask verify-ui commit"), None);
    assert_eq!(line[..2], words("sh -c")[..]);
    // The command arrives as arguments.
    assert_eq!(line[3], IMAGE);
    assert_eq!(line[4..], words("cargo xtask verify-ui commit")[..]);
    let script = &line[2];
    for file in READ_TO_RESOLVE {
        assert!(script.contains(&format!("{WORK}/{file}")), "{file}");
    }
    // Every member's manifest, as a glob the shell in there expands —
    // a member added to the workspace is not one this forgets.
    assert!(
        script.contains("/work/crates/*/Cargo.toml"),
        "the members are globbed: {script}"
    );
    assert!(script.contains("before=$(look before)"), "{script}");
    assert!(script.contains("exit \"$code\""), "{script}");
}

/// The line that brings a container up takes none away: that would be an
/// engine's `rm` with no ceiling over it. Whoever ends this launcher ends
/// its container, under a ceiling of its own (`linux::own`,
/// `linux::container`).
#[test]
fn the_line_that_starts_a_container_takes_none_away() {
    assert!(
        !args_of(&carried(Some("1758-40-linux-03")))
            .iter()
            .any(|arg| arg == "--name"),
        "one name for the containers a line brings up one after another"
    );
    // Read off the module's directory, so a file added to it is held too.
    let module = crate::tree::workspace_root().join("crates/xtask/src/linux");
    let removing: Vec<String> = std::fs::read_dir(&module)
        .expect("the launcher's module")
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|e| e == "rs"))
        .filter(|entry| {
            let source = std::fs::read_to_string(entry.path()).expect("a file of the module");
            ["[\"rm\"", "arg(\"rm\")", "\"rm\", \"--force\""]
                .iter()
                .any(|removal| source.contains(removal))
        })
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        removing,
        ["container.rs"],
        "a container is removed elsewhere than under `container::removed`'s ceiling"
    );
}

/// Every container is under the launcher's announcement and ticket, and
/// takes neither of its own — why both, at `carried` — and under the mark
/// of the step that asked for it.
#[test]
fn a_container_is_started_carrying_both_marks_and_its_steps() {
    let both = vec![
        "run".to_string(),
        "--rm".to_string(),
        "--env".to_string(),
        format!("{}=1", crate::still::UNDER),
        "--env".to_string(),
        format!("{}=1", crate::budget::HELD),
    ];
    assert_eq!(args_of(&carried(None)), both);
    assert_eq!(
        args_of(&carried(Some("1758-40-linux-03"))),
        [both, words("--label pgg.step=1758-40-linux-03")].concat()
    );
}

/// The arguments as the process would see them.
fn args_of(cmd: &Command) -> Vec<String> {
    cmd.get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}
