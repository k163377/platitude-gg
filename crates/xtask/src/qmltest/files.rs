//! The `tst_*.qml` files, and the cases each declares.

use std::path::Path;

pub(super) const TESTS: &str = "crates/platitude-app/tests/qml";

/// The `TestCase` names one file declares, read off its source: the first
/// `name:` line after each `TestCase {`, at any indent, perhaps after an
/// `id:` (the attribute order of rules/structure.md §QML 整理). A second
/// `TestCase {` ends the search for the first one's.
pub(super) fn case_names(file: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(file) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("TestCase {") {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("name:") {
            inside = false;
            if let Some(name) = rest
                .trim()
                .strip_prefix('"')
                .and_then(|n| n.strip_suffix('"'))
            {
                names.push(name.to_string());
            }
        }
    }
    names
}

/// The files `args` name out of `every` — by stem (`tst_ink`), file name or
/// path — or all of them for no args. A name that matches none is a
/// mistake, not an empty run.
pub(super) fn chosen(every: &[String], args: &[String]) -> Result<Vec<String>, String> {
    if args.is_empty() {
        return Ok(every.to_vec());
    }
    let mut picked = Vec::new();
    for arg in args {
        let want = arg.replace('\\', "/");
        let stem = want.trim_suffix(".qml");
        let found = every
            .iter()
            .find(|test| test == &&want || test.ends_with(&format!("/{stem}.qml")))
            .ok_or_else(|| format!("no test called {arg:?} under {TESTS}"))?;
        if !picked.contains(found) {
            picked.push(found.clone());
        }
    }
    Ok(picked)
}

/// The `tst_*.qml` files, in a fixed order so two runs read alike.
pub(super) fn tests_in(root: &Path) -> Result<Vec<String>, String> {
    let dir = root.join(TESTS);
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let name = entry.map_err(|e| e.to_string())?.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("tst_") && name.ends_with(".qml") {
            found.push(format!("{TESTS}/{name}"));
        }
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests;
