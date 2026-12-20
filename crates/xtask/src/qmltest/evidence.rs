//! A run that is not green keeps its staging directory — the import tree
//! as staged, every runner's log, and a manifest of what the runners were
//! handed ([`MANIFEST`]) — under [`FAILED`], where only this module's sweep
//! takes it away ([`sweep`]).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::files::TESTS;
use super::log::{Came, outcomes};
use super::runner::{Ran, Setup, given};
use super::staging::WORK;
use crate::subprocess::log_text;

/// The Linux side's failed runs, bind-mounted to the host at the same
/// relative path (`linux::mounts::qmltest_mount`) so their evidence is read where
/// the failure names it. The staging itself stays in the container's own
/// `target`: a copy of `ui/` written across the mount would stretch every
/// run.
pub(crate) const LINUX_EVIDENCE: &str = "target/qmltest/linux";

/// Where a run that was not green leaves its staging directory, one per
/// run, named `<second it started>-<pid>` so that the names sort by age.
const FAILED: &str = "failed";
/// The groups a red run is kept under in [`FAILED`], each holding its own
/// newest [`KEPT`]: the whole suite in processes of their own, a selection
/// of files, and the one-process run (`--together`).
const GROUPS: [&str; 3] = ["suite", "selected", "together"];
/// How many red runs of a group stand: the newest.
const KEPT: usize = 5;
/// A staging directory with no run behind it — what a run killed before
/// its end leaves — is taken once it is this old: no run stands this long.
const LITTER_AGE: Duration = Duration::from_secs(24 * 60 * 60);
/// What a kept directory says about its run ([`manifest`]).
const MANIFEST: &str = "manifest.txt";

/// The variables a Qt run reads that a manifest lists when inherited:
/// name prefixes, compared in upper case. Every variable set on the
/// runner's command is listed whatever its name.
const READ_BY_QT: [&str; 9] = [
    "QT_",
    "QML",
    "QV4_",
    "QSG_",
    "QTEST",
    "QQUICK",
    "FONTCONFIG",
    "LD_LIBRARY_PATH",
    "DYLD_",
];

/// Where a red run's staging is kept, under [`FAILED`]: the side's evidence
/// directory, which on the Linux side is the host's ([`LINUX_EVIDENCE`]).
fn failed_root() -> &'static str {
    if std::env::var_os(crate::linux::environment::IN_CONTAINER).is_some() {
        LINUX_EVIDENCE
    } else {
        WORK
    }
}

/// The name a kept run stands under in [`FAILED`]: the second it started,
/// then the process.
pub(super) fn run_name(started: SystemTime) -> String {
    let secs = started
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    format!("{secs}-{}", std::process::id())
}

/// Keeps a red run's staging directory under [`FAILED`] with its
/// manifest, and answers `why` with where it went.
pub(super) fn with_evidence(
    setup: &Setup,
    tests: &[String],
    group: &str,
    runs: &[Ran],
    name: &str,
    why: String,
) -> String {
    match keep(setup, tests, group, runs, name) {
        Ok(dir) => {
            let shown = dir
                .trim_prefix(setup.root)
                .display()
                .to_string()
                .replace('\\', "/");
            println!("qmltest: evidence kept at {shown}");
            format!(
                "{why}\nevidence: {shown} ({MANIFEST}, every runner's log, the import tree as \
                 staged)"
            )
        }
        Err(e) => format!("{why}\n(the evidence could not be kept: {e})"),
    }
}

/// Writes the manifest into the staging directory and moves the directory
/// under [`FAILED`]'s `group` ([`GROUPS`]), answering where it stands. A
/// directory that will not move (a file in it still held open) stands
/// where it ran, with the manifest in it, until [`LITTER_AGE`] takes it.
fn keep(
    setup: &Setup,
    tests: &[String],
    group: &str,
    runs: &[Ran],
    name: &str,
) -> Result<PathBuf, String> {
    let work = setup.root.join(setup.work);
    let said = manifest(&gather(setup, tests, runs, name));
    std::fs::write(work.join(MANIFEST), said)
        .map_err(|e| format!("{}: {e}", work.join(MANIFEST).display()))?;
    let failed = setup.root.join(failed_root()).join(FAILED).join(group);
    std::fs::create_dir_all(&failed).map_err(|e| format!("{}: {e}", failed.display()))?;
    let dir = failed.join(name);
    if std::fs::rename(&work, &dir).is_ok() {
        return Ok(dir);
    }
    // Across a mount (the container's evidence directory is the host's): copied, then taken down.
    Ok(
        match copy_tree(&work, &dir).and_then(|()| std::fs::remove_dir_all(&work)) {
            Ok(()) => dir,
            Err(e) => {
                println!("qmltest: the evidence stays where it ran, not under {FAILED}: {e}");
                work
            }
        },
    )
}

/// `from`'s files and directories under `to`, which may stand on another mount than `from`.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// What a red run's manifest says, gathered ([`gather`]) apart from how
/// it is written ([`manifest`]).
struct Manifest {
    run: String,
    /// The runner's path, or why there is none.
    runner: String,
    /// The Qt this tree chose ([`crate::qt::chosen`]), or why there is none.
    qt: String,
    /// A log's `Config:` line: the Qt the runner itself reports.
    config: Option<String>,
    import: String,
    /// The import and plugin paths a log reports ([`reported_paths`]).
    reported: Option<(Vec<String>, Vec<String>)>,
    /// One line per variable ([`environment`]).
    env: Vec<String>,
    files: Vec<(String, Came)>,
    /// One line per runner, in the files' order.
    runs: Vec<String>,
}

fn gather(setup: &Setup, tests: &[String], runs: &[Ran], run: &str) -> Manifest {
    let work = setup.root.join(setup.work);
    let logs: Vec<String> = runs
        .iter()
        .map(|ran| log_text(&work.join(&ran.log)))
        .collect();
    let files = match runs.iter().position(|ran| ran.input == TESTS) {
        // One process over the directory: its one log speaks for every file.
        Some(at) => outcomes(setup.root, tests, &logs[at]),
        None => tests
            .iter()
            .flat_map(
                |test| match runs.iter().position(|ran| ran.input == *test) {
                    Some(at) => outcomes(setup.root, std::slice::from_ref(test), &logs[at]),
                    None => vec![(test.clone(), Came::NotRun)],
                },
            )
            .collect(),
    };
    let mut probe = Command::new(setup.runner);
    given(&mut probe, setup);
    let set = probe
        .get_envs()
        .map(|(name, value)| {
            (
                name.to_string_lossy().into_owned(),
                value.map(|v| v.to_string_lossy().into_owned()),
            )
        })
        .collect();
    let inherited = std::env::vars_os()
        .map(|(name, value)| {
            (
                name.to_string_lossy().into_owned(),
                value.to_string_lossy().into_owned(),
            )
        })
        .collect();
    Manifest {
        run: run.to_string(),
        runner: if setup.runner.is_absolute() {
            setup.runner.display().to_string()
        } else {
            format!(
                "{} (not on the PATH below; started by name)",
                setup.runner.display()
            )
        },
        qt: match crate::qt::chosen() {
            Ok(Some(qt)) => qt.describe(),
            Ok(None) => "no Qt found".to_string(),
            Err(why) => why,
        },
        config: logs.iter().find_map(|text| {
            text.lines()
                .find(|line| line.starts_with("Config:"))
                .map(str::to_string)
        }),
        import: setup.import.display().to_string(),
        reported: logs.iter().find_map(|text| reported_paths(text)),
        env: environment(inherited, set),
        files,
        runs: in_the_files_order(tests, runs)
            .into_iter()
            .map(|ran| format!("{} -> {}: {}", ran.input, ran.log, ran.ended))
            .collect(),
    }
}

/// `runs` as `tests` lists their inputs: side by side they end in any
/// order, and two runs' manifests are read against each other. A run of no
/// listed file — the one runner over the whole directory — comes first.
fn in_the_files_order<'a>(tests: &[String], runs: &'a [Ran]) -> Vec<&'a Ran> {
    let mut ordered: Vec<&Ran> = runs.iter().collect();
    ordered.sort_by_key(|ran| tests.iter().position(|test| *test == ran.input));
    ordered
}

/// The manifest's text.
fn manifest(m: &Manifest) -> String {
    let mut out = format!("qmltest run {} — not green\n\n", m.run);
    out.push_str(&format!("runner     {}\n", m.runner));
    out.push_str(&format!("qt         {}\n", m.qt));
    out.push_str(&format!(
        "qt (log)   {}\n",
        m.config.as_deref().unwrap_or("no log has a Config: line")
    ));
    out.push_str(&format!(
        "-import    {} (the tree as staged is import/ beside this file)\n",
        m.import
    ));
    match &m.reported {
        Some((imports, plugins)) => {
            out.push_str("\npaths the runner reported (it lists them beside a compile error):\n");
            for path in imports {
                out.push_str(&format!("  import  {path}\n"));
            }
            for path in plugins {
                out.push_str(&format!("  plugin  {path}\n"));
            }
        }
        None => out.push_str(
            "\npaths the runner reported: none (it lists them only beside a compile error)\n",
        ),
    }
    out.push_str(
        "\nenvironment the runner was given (every variable set on its command, and those a Qt \
         reads that it inherited):\n",
    );
    for line in &m.env {
        out.push_str(&format!("  {line}\n"));
    }
    out.push_str("\nfiles, in the order the log first names them:\n");
    for (file, came) in &m.files {
        out.push_str(&format!("  {file}  {}\n", came.said()));
    }
    out.push_str("\nrunners, in the files' order (input -> log beside this file: exit):\n");
    for run in &m.runs {
        out.push_str(&format!("  {run}\n"));
    }
    out
}

/// The variables a runner sees that bear on what it loads, as lines: every
/// one `set` on its command (a `None` is one taken away), and those
/// `inherited` whose names a Qt reads ([`READ_BY_QT`]) and the command does
/// not set. Names compare as the platform compares them.
fn environment(
    inherited: Vec<(String, String)>,
    set: Vec<(String, Option<String>)>,
) -> Vec<String> {
    let same = |a: &str, b: &str| {
        if cfg!(windows) {
            a.eq_ignore_ascii_case(b)
        } else {
            a == b
        }
    };
    let mut lines: Vec<String> = inherited
        .into_iter()
        .filter(|(name, _)| {
            let upper = name.to_ascii_uppercase();
            READ_BY_QT.iter().any(|prefix| upper.starts_with(prefix))
        })
        .filter(|(name, _)| !set.iter().any(|(s, _)| same(s, name)))
        .map(|(name, value)| format!("{name}={value}  (inherited)"))
        .collect();
    lines.extend(set.into_iter().map(|(name, value)| match value {
        Some(value) => format!("{name}={value}  (set here)"),
        None => format!("{name}  (taken away here)"),
    }));
    lines.sort();
    lines
}

/// The import and plugin paths a runner log reports. Qt's runner lists them
/// only beside a compile error (`handleCompileErrors`, quicktest.cpp): an
/// `Import paths:` line, one quoted path per line, a `Plugin paths:` line,
/// and its paths. The first such list in the log.
fn reported_paths(text: &str) -> Option<(Vec<String>, Vec<String>)> {
    let quoted = |line: &str| {
        line.trim()
            .strip_prefix('\'')
            .and_then(|path| path.strip_suffix('\''))
            .map(str::to_string)
    };
    let mut lines = text.lines();
    lines.find(|line| line.trim_end().ends_with("Import paths:"))?;
    let mut imports = Vec::new();
    let mut next = lines.next();
    while let Some(path) = next.and_then(quoted) {
        imports.push(path);
        next = lines.next();
    }
    let mut plugins = Vec::new();
    if next.map(str::trim) == Some("Plugin paths:") {
        plugins.extend(lines.map_while(quoted));
    }
    Some((imports, plugins))
}

/// Keeps the newest [`KEPT`] runs under [`FAILED`], and takes a staging
/// directory no run finished with once it is [`LITTER_AGE`] old. Silent: a
/// directory that will not go is the next sweep's. Each group keeps its
/// own newest: `together` (what a run of every file in one runner left)
/// is never counted with `suite`.
pub(super) fn sweep(root: &Path) {
    for group in GROUPS {
        let failed = root.join(failed_root()).join(FAILED).join(group);
        if let Ok(entries) = std::fs::read_dir(&failed) {
            let names = entries
                .flatten()
                .filter(|entry| entry.path().is_dir())
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect();
            for old in beyond_the_newest(names, KEPT) {
                let _ = std::fs::remove_dir_all(failed.join(old));
            }
        }
    }
    let work = root.join(WORK);
    let now = SystemTime::now();
    if let Ok(entries) = std::fs::read_dir(&work) {
        let aged: Vec<(String, Option<Duration>)> = entries
            .flatten()
            .map(|entry| {
                let since = entry
                    .metadata()
                    .and_then(|meta| meta.modified())
                    .ok()
                    .and_then(|written| now.duration_since(written).ok());
                (entry.file_name().to_string_lossy().into_owned(), since)
            })
            .collect();
        for old in litter(&aged, LITTER_AGE) {
            let _ = std::fs::remove_dir_all(work.join(old));
        }
    }
}

/// The runs past the newest `keep`, oldest first. A run's name starts with
/// the second it started, so names sort by age (`gate::evidence` keeps its
/// red logs by the same rule).
fn beyond_the_newest(mut names: Vec<String>, keep: usize) -> Vec<String> {
    names.sort();
    names.truncate(names.len().saturating_sub(keep));
    names
}

/// The staging directories — a process id for a name — last written `age`
/// or longer ago. One whose age cannot be read stays.
fn litter(entries: &[(String, Option<Duration>)], age: Duration) -> Vec<String> {
    entries
        .iter()
        .filter(|(name, since)| {
            !name.is_empty()
                && name.bytes().all(|b| b.is_ascii_digit())
                && since.is_some_and(|since| since >= age)
        })
        .map(|(name, _)| name.clone())
        .collect()
}

#[cfg(test)]
mod tests;
