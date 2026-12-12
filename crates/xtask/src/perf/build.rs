//! The build a measurement runs: the rig's of a commit, or this tree's
//! own.

use super::options::Options;
use super::{identity, rig};

/// The rig's build of `--at`'s commit, or this tree's own — edits
/// included, which the evidence's `source.patch` records.
pub(super) fn build(root: &std::path::Path, opts: &Options) -> Result<rig::Built, String> {
    if !opts.at.is_empty() {
        return rig::build_at(root, &opts.at, opts);
    }
    let (qt, qt_source) = if opts.qt.is_empty() {
        (crate::qt::this_tree()?, "this tree's".to_string())
    } else {
        qt_for(opts, "this tree's", "")?
    };
    // A Qt other than the tree's own follows another in its target
    // directory: named, not only put on PATH (`crate::qt`). The toolchain
    // is this process's, which rustup chose for this tree.
    let start = Start::new(root, &qt, !opts.qt.is_empty(), &[], None)?;
    let binary = build_in(&start, opts.build, opts)?;
    let commit = crate::subprocess::git_query(&crate::seats::slashed(root), &["rev-parse", "HEAD"])
        .unwrap_or_default();
    let identity = identity::of(
        &format!("{commit} with this tree's edits"),
        &opts.features(),
        &qt,
        &identity::configs(root, None),
        &[],
        start.rustc().as_deref(),
    );
    Ok(rig::Built {
        binary,
        commit,
        tree: root.to_path_buf(),
        qt,
        qt_source,
        identity,
    })
}

/// What a commit's build is made with beyond the tree: the Qt it pins (or
/// `--qt`'s) and the Rust toolchain it pins.
pub(super) struct Pins {
    pub(super) qt: crate::qt::Qt,
    pub(super) qt_source: String,
    pub(super) toolchain: String,
}

impl Pins {
    /// The rig's build of the commit these are the pins of, in `rig`
    /// without what `unset` names. Both pins are named to it: the rig
    /// follows one commit's Qt with another's in one target directory
    /// (`crate::qt`), and rustup would hand it this process's toolchain
    /// (`crate::toolchain`).
    pub(super) fn start<'a>(
        &'a self,
        rig: &'a std::path::Path,
        unset: &'a [String],
    ) -> Result<Start<'a>, String> {
        Start::new(rig, &self.qt, true, unset, Some(&self.toolchain))
    }
}

/// The pins of `commit`, read in `here` before the rig is switched to it
/// — the shelf is matched first — and named to the build, not left to the
/// rig's checkout to find.
pub(super) fn pins(here: &str, commit: &str, opts: &Options) -> Result<Pins, String> {
    let show =
        |path: &str| crate::subprocess::git_query(here, &["show", &format!("{commit}:{path}")]);
    let pinned = crate::qt::pinned_at(&show).ok_or_else(|| {
        format!(
            "{} pins no Qt (in {}, or on the workflow's QT_VERSION line before that file): name \
             one with --qt",
            rig::short(commit),
            crate::qt::PIN
        )
    })?;
    let (qt, qt_source) = qt_for(
        opts,
        &format!("{} pins {pinned}", rig::short(commit)),
        &pinned,
    )?;
    let toolchain = crate::toolchain::pinned_at(&show).ok_or_else(|| {
        format!(
            "{} pins no Rust toolchain (no channel in its {})",
            rig::short(commit),
            crate::toolchain::PIN
        )
    })?;
    Ok(Pins {
        qt,
        qt_source,
        toolchain,
    })
}

/// The Qt a build is made with: the one `--qt` names, or else `pinned` —
/// `pin` saying whose pin it is, for the record. Either way it is held to
/// what its qmake answers (`crate::qt::of_version`).
fn qt_for(opts: &Options, pin: &str, pinned: &str) -> Result<(crate::qt::Qt, String), String> {
    if opts.qt.is_empty() {
        return Ok((crate::qt::of_version(pinned)?, pin.to_string()));
    }
    Ok((
        crate::qt::of_version(&opts.qt)?,
        format!("--qt {} (over {pin})", opts.qt),
    ))
}

/// On Windows a run loads Qt from the first place the loader finds it,
/// which need not be the Qt the binary was built against; refused when it
/// is not. Elsewhere the loader reads the binary's own search path, and
/// nothing is checked (`qt::runtime_dir`).
pub(super) fn loads_what_it_linked(
    built: &rig::Built,
    path: &std::ffi::OsStr,
) -> Result<(), String> {
    let Some(loaded) = crate::qt::runtime_dir(&built.binary, path) else {
        return if cfg!(windows) {
            Err(format!(
                "a run of {} would find no Qt6Core.dll beside it or on its PATH",
                built.binary.display()
            ))
        } else {
            Ok(())
        };
    };
    let same = match (loaded.canonicalize(), built.qt.runtime.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => loaded == built.qt.runtime,
    };
    if same {
        return Ok(());
    }
    Err(format!(
        "a run of {} would load Qt from {}, and it was built against {}",
        built.binary.display(),
        loaded.display(),
        built.qt.describe()
    ))
}

/// How a build of the app in a tree is started — the PATH its Qt goes
/// first on and what its cargo is told — once for the build and for the
/// record of the compiler it runs alike, so the record names the rustc
/// that made the binary (`identity`).
pub(super) struct Start<'a> {
    tree: &'a std::path::Path,
    path: std::ffi::OsString,
    with: crate::app_build::BuildEnv<'a>,
}

impl<'a> Start<'a> {
    /// `name_qmake` for a build whose target directory may have held
    /// another Qt (`crate::qt`); `toolchain` for one whose tree's pin need
    /// not be the toolchain this process runs on (`crate::toolchain`).
    fn new(
        tree: &'a std::path::Path,
        qt: &'a crate::qt::Qt,
        name_qmake: bool,
        unset: &'a [String],
        toolchain: Option<&'a str>,
    ) -> Result<Self, String> {
        Ok(Self {
            tree,
            path: qt.path()?,
            with: crate::app_build::BuildEnv {
                qmake: name_qmake.then_some(qt.qmake.as_path()),
                toolchain,
                unset,
            },
        })
    }

    /// `rustc -vV` as the build runs it.
    pub(super) fn rustc(&self) -> Option<String> {
        crate::app_build::rustc_version(self.tree, &self.path, self.with)
    }
}

/// The one place the harness / memprobe / shipped choice is spelled for a
/// build, so the shelf and the manifest name what was built
/// (`Options::features`).
pub(super) fn build_in(
    start: &Start<'_>,
    build: bool,
    opts: &Options,
) -> Result<std::path::PathBuf, String> {
    let Start { tree, path, with } = start;
    if !opts.harness {
        return crate::app_build::shipped_binary(tree, path, *with, build);
    }
    let mut extra = vec!["-p", "platitude-app"];
    if opts.breakdown {
        extra.extend(["--features", "memprobe"]);
    }
    crate::app_build::app_binary(tree, path, *with, build, &extra)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::Pins;
    use crate::qt::Qt;

    /// A commit's build is told the toolchain and the qmake it pins, so it
    /// takes neither from this process. The Qt's paths are relative: one
    /// with a drive letter cannot go on a Unix PATH.
    #[test]
    fn a_commit_s_build_is_started_on_its_pins() {
        let pins = Pins {
            qt: Qt {
                bin: PathBuf::from("qt/6.12.0/bin"),
                qmake: PathBuf::from("qt/6.12.0/bin/qmake"),
                version: "6.12.0".into(),
                prefix: "qt/6.12.0".into(),
                runtime: PathBuf::from("qt/6.12.0/bin"),
            },
            qt_source: "57590d4c5c10 pins 6.12.0".into(),
            toolchain: "1.100.0".into(),
        };
        let unset = ["CFLAGS".to_string()];
        let start = pins
            .start(Path::new("rig"), &unset)
            .expect("a PATH with the pinned Qt first");
        assert_eq!(start.tree, Path::new("rig"));
        assert_eq!(start.with.toolchain, Some("1.100.0"));
        assert_eq!(start.with.qmake, Some(pins.qt.qmake.as_path()));
        assert_eq!(start.with.unset, unset);
        assert_eq!(
            std::env::split_paths(&start.path).next(),
            Some(pins.qt.bin.clone())
        );
    }
}
