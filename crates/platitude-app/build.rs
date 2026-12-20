//! Hands the linker the Windows resource with the exe's icon and the name
//! the shell shows for it (without it, `platitude-gg.exe`), and the binary
//! the commit it is built from (`models::build_id`); builds the C++ of the
//! preview's image provider (`preview_images`, its decoder `preview_decode`),
//! of the slot wires' metatypes (`encode::metatype`) and, in the build that
//! carries the harness, of its keys (`harness::keys`).
//!
//! `assets/platitude.res` is checked in compiled: the resource compiler
//! comes only with the Windows SDK. `assets/platitude.rc` says how to
//! rebuild it.
//!
//! The same resource is the running windows' icon: Qt registers its window
//! classes with it, by the name `platitude.rc` gives it.

use std::process::Command;

/// `PLATITUDE_`, not `_PGG_`: build inputs, not harness knobs (those are
/// `harness::knobs`').
const GIVEN_COMMIT: &str = "PLATITUDE_GIVEN_COMMIT";
const GIVEN_TAGS: &str = "PLATITUDE_GIVEN_TAGS";
/// The compiled resource, beside the manifest.
const RESOURCE: &str = "assets/platitude.res";

fn main() {
    println!("cargo:rerun-if-changed={RESOURCE}");
    stamp_commit();
    link_resource();
    build_bridges();
}

/// The header the slot wires' metatype bridge includes. cxx-qt-build
/// reruns on every header it copies; named here as well, by its path from
/// the crate, so the gate's graph reaches this script from it — the
/// bridge's `include!` spells it from the include root, which resolves to
/// no file of the tree.
const METATYPE_H: &str = "src/encode/metatype.h";
/// The header of the input clock's event filter, named for the same graph.
const INPUT_CLOCK_H: &str = "src/input_clock.h";
/// The header of the held Escape's event filter, named for the same graph.
const HELD_ESCAPE_H: &str = "src/held_escape.h";
/// The headers of the harness's keys and mouse, named for the same graph.
const KEYS_H: &str = "src/harness/keys.h";
const MOUSE_H: &str = "src/harness/mouse.h";
/// The headers of the presses tests' hand, clock and builds, and of the
/// turns the last two step through, named for the same graph.
const PRESS_HAND_H: &str = "src/presses/hand.h";
const PRESS_CLOCK_H: &str = "src/presses/clock.h";
const PRESS_BUILDS_H: &str = "src/presses/builds.h";
const PRESS_TURNS_H: &str = "src/presses/turns.h";

/// The preview's image provider (`src/preview_images.rs`) and the device it
/// streams a picture through (`src/preview_decode.rs`): the C++ classes
/// their bridges generate, against Qt Quick. The slot wires' metatypes
/// (`src/encode/metatype.rs`, its header [`METATYPE_H`]). The input clock's
/// event filter (`src/input_clock.rs`, its header [`INPUT_CLOCK_H`]) and
/// the held Escape's (`src/held_escape.rs`, its header [`HELD_ESCAPE_H`]).
/// The harness's keys and mouse (`src/harness/keys.rs` / `mouse.rs`, their
/// headers [`KEYS_H`] / [`MOUSE_H`]), with the `automation` feature alone:
/// the modules are the harness's, out of the shipped build.
/// The presses tests' hand, clock and builds (`src/presses/hand.rs` /
/// `clock.rs` / `builds.rs`, their headers [`PRESS_HAND_H`] /
/// [`PRESS_CLOCK_H`] / [`PRESS_BUILDS_H`]), in the dev profile
/// alone: the module is a test's (`cfg(test)` and `cfg(debug_assertions)`),
/// and the release profile the shipped build comes from has neither.
fn build_bridges() {
    println!("cargo:rerun-if-changed={METATYPE_H}");
    println!("cargo:rerun-if-changed={INPUT_CLOCK_H}");
    println!("cargo:rerun-if-changed={HELD_ESCAPE_H}");
    println!("cargo:rerun-if-changed={KEYS_H}");
    println!("cargo:rerun-if-changed={MOUSE_H}");
    println!("cargo:rerun-if-changed={PRESS_HAND_H}");
    println!("cargo:rerun-if-changed={PRESS_CLOCK_H}");
    println!("cargo:rerun-if-changed={PRESS_BUILDS_H}");
    println!("cargo:rerun-if-changed={PRESS_TURNS_H}");
    let mut bridges = cxx_qt_build::CxxQtBuilder::new()
        .qt_module("Quick")
        .file("src/preview_images.rs")
        .file("src/preview_decode.rs")
        .file("src/encode/metatype.rs")
        .file("src/input_clock.rs")
        .file("src/held_escape.rs");
    if std::env::var_os("CARGO_FEATURE_AUTOMATION").is_some() {
        bridges = bridges
            .file("src/harness/keys.rs")
            .file("src/harness/mouse.rs");
    }
    if std::env::var("PROFILE").is_ok_and(|profile| profile == "debug") {
        bridges = bridges
            .file("src/presses/hand.rs")
            .file("src/presses/clock.rs")
            .file("src/presses/builds.rs");
    }
    bridges.build();
}

/// The commit `HEAD` names and the one the version's tag names, each empty
/// where nobody can say — a source archive. Re-run when this tree's `HEAD`
/// or branch moves, a tag comes or goes, or refs are packed: each re-run
/// rebuilds the crate, so nothing else is watched.
fn stamp_commit() {
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    // A Linux container sees this tree but not the repository its `.git`
    // file points into; xtask reads the two out there and hands them in
    // (`linux::launch::given_commit`).
    println!("cargo:rerun-if-env-changed={GIVEN_COMMIT}");
    println!("cargo:rerun-if-env-changed={GIVEN_TAGS}");
    if let Ok(head) = std::env::var(GIVEN_COMMIT) {
        let tagged = std::env::var(GIVEN_TAGS)
            .unwrap_or_default()
            .split(' ')
            .any(|tag| tag == format!("v{version}"));
        println!("cargo:rustc-env=PLATITUDE_BUILD_COMMIT={head}");
        println!(
            "cargo:rustc-env=PLATITUDE_RELEASE_COMMIT={}",
            if tagged { head.as_str() } else { "" }
        );
        return;
    }
    let tag = format!("refs/tags/v{version}^{{commit}}");
    let head = git(&["rev-parse", "--verify", "-q", "HEAD"]).unwrap_or_default();
    let tagged = git(&["rev-parse", "--verify", "-q", &tag]).unwrap_or_default();
    println!("cargo:rustc-env=PLATITUDE_BUILD_COMMIT={head}");
    println!("cargo:rustc-env=PLATITUDE_RELEASE_COMMIT={tagged}");

    let mut watched = vec![
        "HEAD".to_string(),
        "logs/HEAD".to_string(),
        "packed-refs".to_string(),
        "refs/tags".to_string(),
    ];
    // The branch's log, for a move made from another tree (`update-ref`),
    // which this tree's `HEAD` log does not hear. The log, not the ref's
    // own file: that one is gone while the ref is packed.
    if let Some(branch) = git(&["symbolic-ref", "-q", "HEAD"]) {
        watched.push(format!("logs/{branch}"));
    }
    let mut args = vec!["rev-parse"];
    for path in &watched {
        args.extend(["--git-path", path.as_str()]);
    }
    // Only paths that are there: cargo reads a missing one as changed, and
    // would re-run (and rebuild) on every build.
    for path in git(&args).iter().flat_map(|out| out.lines()) {
        if std::path::Path::new(path).exists() {
            println!("cargo:rerun-if-changed={path}");
        }
    }
}

/// git's answer, trimmed; `None` when it could not be run or said no.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn link_resource() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let Ok(root) = std::env::var("CARGO_MANIFEST_DIR") else {
        return;
    };
    // Part by part, so the linker is handed the system's own separators.
    let res = RESOURCE
        .split('/')
        .fold(std::path::PathBuf::from(&root), |path, part| {
            path.join(part)
        });
    if res.is_file() {
        // Bins only: the test harnesses link without a resource.
        println!("cargo:rustc-link-arg-bins={}", res.display());
    } else {
        println!(
            "cargo:warning={RESOURCE} is missing, so the exe keeps the shell's generic icon and is named after its own file"
        );
    }
}
