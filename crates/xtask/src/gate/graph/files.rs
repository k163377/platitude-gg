//! The files of a tree, as the graph names its nodes.

use std::path::Path;

pub(super) fn rel(root: &Path, path: &Path) -> String {
    path.trim_prefix(root)
        .display()
        .to_string()
        .replace('\\', "/")
}

/// Markdown is checked by the always-run harness checks alone.
pub(crate) fn is_markdown(file: &str) -> bool {
    !file.ends_with('/')
        && Path::new(file)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
}

/// A file's name without directory or extension — what a QML type is
/// called, and what a registered line names.
pub(crate) fn stem_of(file: &str) -> String {
    Path::new(file)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Every file under `dir` with `extension` (any, when empty), as
/// workspace-relative paths.
pub(crate) fn collect(
    root: &Path,
    dir: &Path,
    extension: &str,
    out: &mut Vec<String>,
) -> Result<(), String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "target" || name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            collect(root, &path, extension, out)?;
        } else if extension.is_empty() || path.extension().is_some_and(|e| e == extension) {
            out.push(rel(root, &path));
        }
    }
    Ok(())
}
