use super::{command_line, stage_for};
use crate::linux::testkit::words;

#[test]
fn the_small_image_takes_everything_that_holds_no_qt() {
    assert_eq!(
        stage_for(&words("test -p platitude-core --test it")),
        "core"
    );
    assert_eq!(stage_for(&words("test -p xtask -p platitude-core")), "core");
    assert_eq!(stage_for(&words("fmt --all --check")), "core");
    assert_eq!(stage_for(&[]), "core");
}

#[test]
fn anything_that_can_reach_the_app_takes_the_other_one() {
    assert_eq!(stage_for(&words("test")), "app");
    assert_eq!(stage_for(&words("build --workspace")), "app");
    assert_eq!(stage_for(&words("clippy -p platitude-app")), "app");
    assert_eq!(stage_for(&words("verify-ui commit --preset basic")), "app");
    // qmltestrunner and the QtTest QML module both ship with Qt.
    assert_eq!(stage_for(&words("qmltest")), "app");
}

#[test]
fn building_gits_master_takes_the_stage_with_zlib() {
    assert_eq!(stage_for(&words("relied-messages master")), "git-build");
    assert_eq!(
        command_line(&words("relied-messages master"), None),
        words("cargo xtask relied-messages master")
    );
}

#[test]
fn an_xtask_verb_is_run_through_the_task_runner() {
    assert_eq!(
        command_line(&words("verify-ui commit --preset basic"), None),
        words("cargo xtask verify-ui commit --preset basic")
    );
    assert_eq!(
        command_line(&words("demo-repo --preset basic"), None),
        words("cargo xtask demo-repo --preset basic")
    );
}

/// /work is the host's own checkout, so a cargo in there that resolves
/// can rewrite the host's `Cargo.lock`.
#[test]
fn a_cargo_that_resolves_is_locked_wherever_it_was_typed() {
    assert_eq!(
        command_line(&words("test -p platitude-core"), None),
        words("cargo test --locked -p platitude-core")
    );
    assert_eq!(
        command_line(&words("clippy -p xtask --all-targets"), None),
        words("cargo clippy --locked -p xtask --all-targets")
    );
    assert_eq!(
        command_line(&words("tree"), None),
        words("cargo tree --locked")
    );
    // Cargo's own one-letter aliases are the same verbs.
    assert_eq!(
        command_line(&words("t -p platitude-core"), None),
        words("cargo t --locked -p platitude-core")
    );
    assert_eq!(stage_for(&words("t")), "app");
    // The gate spells its own, and one line does not carry it twice.
    assert_eq!(
        command_line(&words("test --locked -p xtask --lib"), None),
        words("cargo test --locked -p xtask --lib")
    );
}

/// The default is locked, so a verb nobody listed carries it too —
/// `fetch` writes a lock file of its own where there is none.
#[test]
fn a_verb_nobody_listed_is_locked_all_the_same() {
    assert_eq!(
        command_line(&words("fetch"), None),
        words("cargo fetch --locked")
    );
    for verb in ["vendor", "package", "rustc", "fix", "publish", "install"] {
        assert_eq!(
            command_line(&words(verb), None),
            words(&format!("cargo {verb} --locked")),
            "{verb}"
        );
    }
    // A third-party subcommand is locked as well: one that will not take
    // the flag says so, which is the loud half of being wrong.
    assert_eq!(
        command_line(&words("deny check"), None),
        words("cargo deny --locked check")
    );
    // A line that is all options has no subcommand to spell it after,
    // and resolves nothing either.
    assert_eq!(
        command_line(&words("--version"), None),
        words("cargo --version")
    );
    assert_eq!(command_line(&words("--list"), None), words("cargo --list"));
}

/// Cargo takes its own options ahead of the subcommand, so a line that
/// reads the first word as the verb hands the container an unlocked cargo.
#[test]
fn cargos_own_options_come_before_the_subcommand() {
    assert_eq!(
        command_line(&words("--offline fetch"), None),
        words("cargo --offline fetch --locked")
    );
    assert_eq!(
        command_line(&words("-v test -p platitude-core"), None),
        words("cargo -v test --locked -p platitude-core")
    );
    // Value-bearing options in both spellings: the value is a word with
    // no dash on it, and is not the subcommand.
    assert_eq!(
        command_line(&words("--config net.retry=2 test"), None),
        words("cargo --config net.retry=2 test --locked")
    );
    assert_eq!(
        command_line(&words("--config=net.retry=2 test"), None),
        words("cargo --config=net.retry=2 test --locked")
    );
    assert_eq!(
        command_line(&words("--color always -Z unstable-options build"), None),
        words("cargo --color always -Z unstable-options build --locked")
    );
    // The attached spellings are one word each, and the word after them
    // is the subcommand.
    assert_eq!(
        command_line(&words("--color=always -Zscript build"), None),
        words("cargo --color=always -Zscript build --locked")
    );
    // The exceptions are the exceptions wherever the verb stands.
    assert_eq!(
        command_line(&words("--offline fmt --check"), None),
        words("cargo --offline fmt --check")
    );
    // Already locked, in either spelling — --frozen is --locked and
    // --offline in one word.
    assert_eq!(
        command_line(&words("--locked fetch"), None),
        words("cargo --locked fetch")
    );
    assert_eq!(
        command_line(&words("--frozen fetch"), None),
        words("cargo --frozen fetch")
    );
    // The image is chosen off the same word.
    assert_eq!(
        stage_for(&words("--offline test -p platitude-core")),
        "core"
    );
    assert_eq!(stage_for(&words("--offline test")), "app");
    assert_eq!(stage_for(&words("--config net.retry=2 build")), "app");
    // An xtask verb behind cargo's options is still ours.
    assert_eq!(
        command_line(&words("--offline verify-ui commit"), None),
        words("cargo --offline xtask verify-ui commit")
    );
    assert_eq!(stage_for(&words("--offline verify-ui commit")), "app");
}

/// Left alone on purpose: a verb that resolves nothing, and the verbs
/// whose whole purpose is to move the lock — `--locked` would refuse
/// the second kind outright.
#[test]
fn the_verbs_that_do_not_resolve_are_handed_over_as_typed() {
    assert_eq!(
        command_line(&words("fmt --all --check"), None),
        words("cargo fmt --all --check")
    );
    for line in [
        "update -p tracing",
        "generate-lockfile",
        "add thiserror",
        "remove thiserror",
        "clean",
    ] {
        assert_eq!(
            command_line(&words(line), None),
            words(&format!("cargo {line}"))
        );
    }
    // An xtask verb needs none of this: the alias carries it
    // (.cargo/config.toml).
    assert!(
        !command_line(&words("verify-ui commit"), None).contains(&"--locked".to_string()),
        "the alias already spells it"
    );
}

/// Past `--` the words are the program's.
#[test]
fn a_locked_beyond_the_separator_is_not_this_lines_own() {
    assert_eq!(
        command_line(&words("run -p xtask -- structure --locked"), None),
        words("cargo run --locked -p xtask -- structure --locked")
    );
}

/// No `cargo xtask`, no alias, no resolve (`linux::runner`).
#[test]
fn a_prepared_copy_starts_the_verb_and_no_cargo_does() {
    let copy = "/work/target/gate-runner/xtask-1758-40".to_string();
    assert_eq!(
        command_line(
            &words("verify-ui commit --preset basic"),
            Some(copy.clone())
        ),
        vec![
            copy.clone(),
            "verify-ui".into(),
            "commit".into(),
            "--preset".into(),
            "basic".into()
        ]
    );
    let line = command_line(&words("verify-ui wip --no-build"), Some(copy));
    assert!(!line.iter().any(|word| word == "cargo"), "{line:?}");
}
