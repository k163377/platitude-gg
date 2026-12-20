//! The documents read as rules: where they stand, and the walk that finds
//! them.

use std::path::{Path, PathBuf};

pub(super) const ROOTS: [&str; 3] = ["internal-docs", ".claude/rules", ".claude/rules-refs"];
pub(super) const LOOSE: [&str; 1] = ["CLAUDE.md"];

/// Whether a path is one of the documents this reads, spelled the way a
/// hook payload spells it — absolute, with forward slashes.
pub(crate) fn covers(path: &str) -> bool {
    path.ends_with(".md")
        && (ROOTS.iter().any(|root| path.contains(&format!("/{root}/")))
            || LOOSE.iter().any(|name| path.ends_with(&format!("/{name}"))))
}

/// Every file under `dir` with that extension, however deep.
pub(super) fn under(dir: &Path, extension: &str, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if path.is_dir() {
            under(&path, extension, out)?;
        } else if path.extension().is_some_and(|ext| ext == extension) {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::covers;

    #[test]
    fn the_documents_read_are_the_ones_named() {
        assert!(covers("C:/p/internal-docs/デザイン規約.md"));
        assert!(covers("/p/.claude/rules/core.md"));
        assert!(covers("/p/.claude/rules-refs/app-ui.md"));
        assert!(covers("/p/CLAUDE.md"));
        assert!(!covers("/p/ci/baseline/perf-windows-x64.md"));
        assert!(!covers("/p/internal-docs/notes.txt"));
    }
}
