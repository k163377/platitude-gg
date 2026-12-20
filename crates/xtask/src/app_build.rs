//! The app as this runner builds it: the feature every build asks for, the
//! app's own word that a build lacks it or that its QML would not load, the
//! release and shipped builds, and where each binary lands. Out of `tree`
//! so that the root lookup every module reads carries no build
//! (反映前テストの機械化.md §依存木).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The feature that builds the app's verification harness in
/// (platitude-app's Cargo.toml `[features]`). Every build this runner
/// drives asks for it; [`shipped_binary`] builds the one without.
pub(crate) const HARNESS_FEATURE: &str = "automation";

/// The app's first line (`platitude-app`'s `main`) from a build without the
/// harness ([`HARNESS_FEATURE`]): it answers no `_PGG_*` knob and has no
/// watchdog, so its window stands until somebody ends it. A run that drives
/// the harness ends on this line.
pub(crate) fn built_without_the_harness(line: &str) -> bool {
    line.contains("build tree ") && line.contains(" harness=false")
}

/// Why a run that drives the harness gave nothing over such a build
/// ([`built_without_the_harness`]), and what puts it right.
pub(crate) const PLAIN_BUILD_ACCOUNT: &str = "the app is a build without the verification harness, so nothing this run asked of it could \
     happen — a `cargo build --release` that did not name the feature left it where this \
     runner's own build lands; run again without --no-build, which builds the app with it";

/// Qt's warning when its engine could not load, or (parsed) could not
/// create, the root file (`qqmlapplicationengine.cpp`, v6.12.0); no window
/// is coming, and the app ends itself with exit 1 right after
/// (`platitude-app` `qml_engine`). Qt's lines behind it say why.
///
/// Matched on ASCII only: a Windows Qt writes its log in the local code
/// page (verify-ui skill).
pub(crate) fn qml_refused(line: &str) -> bool {
    line.contains("QQmlApplicationEngine failed to load component")
        || line.contains("QQmlApplicationEngine failed to create component")
}

/// Builds the app in release unless `build` is false, and answers where
/// its binary sits either way.
///
/// Always with [`HARNESS_FEATURE`], `launch`'s window included: it is
/// inert without a `_PGG_*` variable, and asking every time keeps one
/// release binary between `launch` and verify-ui.
///
/// `extra` follows `build --release` (package, further features). `path`
/// is the PATH the *build* runs with — not the run's, which may carry
/// verify-ui's git shim.
pub(crate) fn app_binary(
    root: &Path,
    path: &std::ffi::OsStr,
    with: BuildEnv<'_>,
    build: bool,
    extra: &[&str],
) -> Result<PathBuf, String> {
    if build {
        let mut features = vec![HARNESS_FEATURE];
        features.extend(
            extra
                .windows(2)
                .filter(|pair| pair[0] == "--features")
                .map(|pair| pair[1]),
        );
        println!("building (release, {})…", features.join(" + "));
        // A build and a measurement wait for each other (`still`).
        let _busy = crate::still::busy(root, "cargo build --release")?;
        // Through the budget's runner, so a ledger reading this process's
        // ticket after it is killed knows which cargo still compiles
        // (`crate::budget::watched`).
        let mut cargo = started("cargo", root, path, with);
        cargo
            .args([
                "build",
                "--locked",
                "--release",
                "--features",
                HARNESS_FEATURE,
            ])
            .args(extra);
        let status =
            crate::budget::watched(&mut cargo).map_err(|e| format!("failed to run cargo: {e}"))?;
        if !status.success() {
            return Err(format!("cargo build --release failed{}", held_by(root)));
        }
    }
    where_it_lands(root, "release")
}

/// What a build's processes start with beyond their tree and PATH — its
/// cargo, and the rustc asked for its record ([`rustc_version`]). The
/// default is this process's environment as it stands.
#[derive(Clone, Copy, Default)]
pub(crate) struct BuildEnv<'a> {
    /// Named in `QMAKE` too, for a build that may follow another Qt in
    /// the same target directory (`crate::qt`).
    pub(crate) qmake: Option<&'a Path>,
    /// The toolchain the build runs on, for a tree whose pin need not be
    /// the one this process runs on (`crate::toolchain`). `None` takes this
    /// process's.
    pub(crate) toolchain: Option<&'a str>,
    /// Not handed down: what this tree's cargo configuration put into this
    /// process, which a build of another tree would take for its own
    /// (`perf::identity::injected`).
    pub(crate) unset: &'a [String],
}

impl BuildEnv<'_> {
    fn apply(self, command: &mut Command) {
        if let Some(qmake) = self.qmake {
            command.env("QMAKE", qmake);
        }
        if let Some(toolchain) = self.toolchain {
            crate::toolchain::start_on(command, toolchain);
        }
        for key in self.unset {
            command.env_remove(key);
        }
    }
}

/// `program` as a build in `root` starts it: there, on `path`, with
/// `with`.
fn started(program: &str, root: &Path, path: &OsStr, with: BuildEnv<'_>) -> Command {
    let mut command = Command::new(program);
    command.current_dir(root).env("PATH", path);
    with.apply(&mut command);
    command
}

/// What `rustc -vV` answers to a build in `root` on `path` with `with`:
/// the compiler that build's cargo runs. `None` where it does not answer.
///
/// A `root` not made yet is asked from where this process stands, as no
/// process starts in it: a build that names its toolchain is answered the
/// same anywhere, since rustup takes the name over any tree's pin.
///
/// Its stderr is this process's: a toolchain the host lacks is where
/// rustup installs it or says how to, and neither is to happen unseen.
pub(crate) fn rustc_version(root: &Path, path: &OsStr, with: BuildEnv<'_>) -> Option<String> {
    let here = if root.is_dir() { root } else { Path::new(".") };
    let output = started("rustc", here, path, with)
        .arg("-vV")
        .stderr(std::process::Stdio::inherit())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The profile the shipped build lands in: the release settings, in a
/// directory only this build writes (Cargo.toml).
const SHIPPED_PROFILE: &str = "shipped";

/// The release binary with no features: the build a person installs,
/// for `shipped` (the QML loads without the harness) and `perf --shipped`
/// (what the harness weighs). A profile of its own, so it never replaces
/// the binary the gate's verbs read from `target/release/` while
/// `shipped` runs beside them. A `--no-build` run measures whatever the
/// directory holds; the evidence names the feature set asked for
/// (`perf::Options::features`).
///
/// What this builds is what the app supports: a binary for the machine
/// it runs on, which the Qt binding (`qtbridge`, by its README's list)
/// supports only on Windows x64, Linux x86_64 and macOS arm64 — not an
/// Intel Mac.
pub(crate) fn shipped_binary(
    root: &Path,
    path: &std::ffi::OsStr,
    with: BuildEnv<'_>,
    build: bool,
) -> Result<PathBuf, String> {
    if build {
        println!("building (release, no features — the shipped set)…");
        let _busy = crate::still::busy(root, "cargo build --profile shipped")?;
        let mut cargo = started("cargo", root, path, with);
        // The whole workspace, no `-p`: `package` carries `pgg-todo-editor`,
        // a bin of platitude-core, from the same directory.
        cargo.args(["build", "--locked", "--profile", SHIPPED_PROFILE]);
        let status =
            crate::budget::watched(&mut cargo).map_err(|e| format!("failed to run cargo: {e}"))?;
        if !status.success() {
            return Err("cargo build --profile shipped failed".into());
        }
    }
    where_it_lands(root, SHIPPED_PROFILE)
}

/// What to add to a failed release build when a run of this tree is
/// standing on the binary it links, and nothing when none is.
///
/// Windows locks a running image, so a leftover run turns the next
/// `--release` red with a linker error naming a path and no reason. Only a
/// hint: the exit status cannot tell that from a compile error. A `launch`
/// window is never the one — it runs from a copy
/// (`crate::gui::standing_copy`).
fn held_by(root: &Path) -> String {
    match crate::gui::standing_under(root) {
        Ok(standing) if !standing.is_empty() => {
            let who: Vec<String> = standing
                .iter()
                .map(|(pid, binary)| format!("{pid} ({binary})"))
                .collect();
            format!(
                " — and a run of this tree is standing on the binary it links: {}. \
                 If that is what the linker refused, `cargo xtask kill` reaps this \
                 tree's runs and nothing else.",
                who.join(", ")
            )
        }
        _ => String::new(),
    }
}

pub(crate) fn binary_name() -> &'static str {
    if cfg!(windows) {
        "platitude-gg.exe"
    } else {
        "platitude-gg"
    }
}

/// The app's binary as cargo leaves it under `profile`'s directory.
fn where_it_lands(root: &Path, profile: &str) -> Result<PathBuf, String> {
    let binary = root.join("target").join(profile).join(binary_name());
    if !binary.is_file() {
        return Err(format!(
            "{} not found — build first (or drop --no-build)",
            binary.display()
        ));
    }
    Ok(binary)
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::Path;

    use super::{BuildEnv, started};

    /// A build of another commit's tree is started in it, on its PATH,
    /// with its qmake and toolchain named and this tree's injected
    /// variables left behind.
    #[test]
    fn a_build_is_started_in_its_tree_on_what_it_names() {
        let unset = ["CFLAGS".to_string()];
        let cargo = started(
            "cargo",
            Path::new("rig"),
            OsStr::new("qt-bin"),
            BuildEnv {
                qmake: Some(Path::new("qt-bin/qmake")),
                toolchain: Some("1.100.1"),
                unset: &unset,
            },
        );
        assert_eq!(cargo.get_current_dir(), Some(Path::new("rig")));
        let mut envs: Vec<_> = cargo.get_envs().collect();
        envs.sort();
        let set = |value: &'static str| Some(OsStr::new(value));
        assert_eq!(
            envs,
            [
                (OsStr::new("CFLAGS"), None),
                (OsStr::new("PATH"), set("qt-bin")),
                (OsStr::new("QMAKE"), set("qt-bin/qmake")),
                (OsStr::new("RUSTUP_TOOLCHAIN"), set("1.100.1")),
                (OsStr::new("RUSTUP_TOOLCHAIN_SOURCE"), None),
            ]
        );
    }

    /// Nothing named, nothing but the tree and the PATH: the build takes
    /// this process's toolchain and Qt.
    #[test]
    fn a_build_that_names_nothing_takes_this_process_s() {
        let cargo = started(
            "cargo",
            Path::new("seat"),
            OsStr::new("qt-bin"),
            BuildEnv::default(),
        );
        let envs: Vec<_> = cargo.get_envs().collect();
        assert_eq!(envs, [(OsStr::new("PATH"), Some(OsStr::new("qt-bin")))]);
    }
}
