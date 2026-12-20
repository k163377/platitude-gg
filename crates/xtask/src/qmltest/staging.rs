//! The import tree is staged: `import platitude.ui` resolves by directory
//! name and the product's directory is called `ui`, so no directory under
//! crates/ can serve as an import path. src/ui is copied whole under
//! `platitude/ui` with the shipped qmldir, so the runs read the app's
//! singleton declarations and whatever the tests' closure grows into.

use std::path::{Path, PathBuf};

const UI: &str = "crates/platitude-app/src/ui";
pub(super) const WORK: &str = "target/qmltest";

const MODULE: &str = "platitude/ui";
/// The app's Rust-backed module, which several `ui` components import
/// whether or not they reach into it (`AppCombo`). Only the running app
/// registers it, and a file whose import does not resolve is a type that
/// does not resolve — so it is staged all but empty, and a test reaching
/// into it fails on the name it wanted. The exception is [`STUBS`].
const APP_MODULE: &str = "platitude";
/// The stub's one type, named so a test reaching for it reads as the
/// mistake it is.
const APP_STUB_TYPE: &str = "NotTheApplication.qml";
/// Stand-ins for the module's types, one file each, staged into the module:
/// the singletons a part or the harness's machinery reads in a test, and the
/// types a part that stands in one names for what it is handed (a tab, a
/// model), which the test stands and fills. Each holds only what is read
/// there, and what it answers heads its file.
const STUBS: &str = "crates/platitude-app/tests/qml/stubs";

/// This run's own staging directory, named after the process and
/// workspace-relative (that is how the log reaches `-o`). On a Linux host
/// `gate` runs the host and container sides here at once, and a
/// shared directory has each rebuilding the tree the other resolves
/// through — a component "unavailable" for the length of one copy.
pub(super) fn work_rel() -> String {
    format!("{WORK}/{}", std::process::id())
}

/// Builds the import tree and answers with the directory to hand `-import`.
pub(super) fn stage(root: &Path, work: &Path) -> Result<PathBuf, String> {
    let import = work.join("import");
    let module = import.join(MODULE);
    // Rebuilt from scratch: a killed run's leftovers hold components since
    // renamed, which would resolve here and nowhere else.
    if module.exists() {
        std::fs::remove_dir_all(&module).map_err(|e| format!("{}: {e}", module.display()))?;
    }
    copy_module(&root.join(UI), &module)?;
    if !module.join("qmldir").is_file() {
        return Err(format!("{UI}/qmldir is gone — nothing declares the module"));
    }
    let app = import.join(APP_MODULE);
    std::fs::create_dir_all(&app).map_err(|e| format!("{}: {e}", app.display()))?;
    // One type: a module with none has no version for the unversioned
    // `import platitude` to resolve to, and reads as not installed.
    std::fs::write(app.join(APP_STUB_TYPE), "import QtQuick\n\nQtObject {}\n")
        .map_err(|e| format!("{APP_MODULE}/{APP_STUB_TYPE}: {e}"))?;
    let mut qmldir = format!("module {APP_MODULE}\nNotTheApplication 1.0 {APP_STUB_TYPE}\n");
    for stub in stubs_in(root)? {
        let name = stub
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let text = std::fs::read_to_string(&stub).map_err(|e| format!("{name}: {e}"))?;
        qmldir.push_str(&declared(&name, &text));
        std::fs::write(app.join(&name), text).map_err(|e| format!("{name}: {e}"))?;
    }
    std::fs::write(app.join("qmldir"), qmldir).map_err(|e| format!("{APP_MODULE}/qmldir: {e}"))?;
    Ok(import)
}

/// The module's line for the stand-in `name` (`<type>.qml`), whose file says
/// itself whether it is a singleton — QML holds the two to each other.
fn declared(name: &str, text: &str) -> String {
    let singleton = text.lines().any(|line| line.trim() == "pragma Singleton");
    let kind = if singleton { "singleton " } else { "" };
    format!("{kind}{} 1.0 {name}\n", name.trim_suffix(".qml"))
}

/// The QML and the qmldir of `from` into `to`, and each directory under it
/// as itself: the product's modules of singletons stand in `ui/<name>/`,
/// where the import path finds `platitude.ui.<name>`.
fn copy_module(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if path.is_dir() {
            copy_module(&path, &to.join(&name))?;
        } else if name == "qmldir" || name.ends_with(".qml") {
            std::fs::copy(&path, to.join(&name)).map_err(|e| format!("{name}: {e}"))?;
        }
    }
    Ok(())
}

/// The stand-ins under [`STUBS`], in a fixed order.
fn stubs_in(root: &Path) -> Result<Vec<PathBuf>, String> {
    let dir = root.join(STUBS);
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|e| e == "qml") {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests;
