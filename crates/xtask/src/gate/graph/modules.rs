//! The crates of the workspace walked into the module index, by their
//! roots and the `mod x;` lines under them.

use std::path::Path;

use super::built::TEST_ONLY;
use super::files::{rel, stem_of};
use super::model::{Graph, Module};
use super::text::is_ident;

/// Every `.rs` directly under `dir`, sorted.
fn rust_files_in(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|e| e == "rs"))
        .collect();
    files.sort();
    files
}

/// The crate roots of one package, each walked into the module index:
/// the lib, the bins (`src/main.rs` and each `src/bin/*.rs`, a crate
/// apiece), the build script, and the integration binaries — every file
/// directly under tests/ and every `tests/<name>/main.rs` (core's `it`,
/// the gate's own).
pub(super) fn roots_of(
    root: &Path,
    dir: &Path,
    package: &str,
    g: &mut Graph,
) -> Result<(), String> {
    let ident = package.replace('-', "_");
    // The root files, spelled in pieces: a whole path in a string here
    // would be read as this file reading every crate root.
    let src = dir.join("src");
    let lib = src.join("lib.rs");
    if lib.is_file() {
        g.crate_roots.insert(ident.clone(), rel(root, &lib));
    }
    let main = src.join("main.rs");
    if main.is_file() {
        g.binaries
            .insert((package.to_string(), package.to_string()), rel(root, &main));
    }
    let mut roots = vec![(lib, ident.clone(), None), (main, ident.clone(), None)];
    for file in rust_files_in(&src.join("bin")) {
        let name = stem_of(&file.display().to_string());
        g.binaries
            .insert((package.to_string(), name.clone()), rel(root, &file));
        // Under the package, as the test binaries are: a bin named after
        // its own package would otherwise take the lib's ident and its
        // place in the index, and every `platitude_core::…` in the tree
        // would resolve into the bin.
        roots.push((file, format!("{ident}::{}", name.replace('-', "_")), None));
    }
    // A crate of its own, as a bin is: what it names in its strings (the
    // files it hands the linker) is read like any module's.
    roots.push((dir.join("build.rs"), format!("{ident}::build_script"), None));
    for file in rust_files_in(&dir.join("tests")) {
        let stem = stem_of(&file.display().to_string());
        roots.push((file, format!("{ident}::{stem}"), Some(stem)));
    }
    if let Ok(entries) = std::fs::read_dir(dir.join("tests")) {
        for entry in entries.flatten() {
            let main = entry.path().join("main.rs");
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_dir() && main.is_file() {
                roots.push((main, format!("{ident}::{name}"), Some(name)));
            }
        }
    }
    for (file, krate, binary) in roots {
        if !file.is_file() {
            continue;
        }
        let module = Module {
            krate,
            path: Vec::new(),
            package: package.to_string(),
            test_binary: binary,
            has_tests: false,
        };
        walk_modules(root, &rel(root, &file), module, g)?;
    }
    Ok(())
}

/// Registers `file` as `module` and follows its `mod x;` declarations
/// into the module index only.
fn walk_modules(root: &Path, file: &str, module: Module, g: &mut Graph) -> Result<(), String> {
    g.index.insert(
        (module.krate.clone(), module.path.clone()),
        file.to_string(),
    );
    g.modules.insert(file.to_string(), module.clone());
    let text = std::fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"))?;
    let path = Path::new(file);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    let parent = path.parent().unwrap_or(Path::new(""));
    // A crate root — the lib, a bin, the build script, a test binary —
    // declares its children beside it, as a `mod.rs` does.
    let owns_dir = module.path.is_empty() || name == "mod.rs";
    let children_dir = if owns_dir {
        parent.to_path_buf()
    } else {
        parent.join(
            path.file_stem()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default()
                .as_ref(),
        )
    };
    let mut explicit: Option<String> = None;
    let mut gated: Vec<String> = Vec::new();
    let mut tested = false;
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("#[path = \"") {
            explicit = rest.split('"').next().map(str::to_string);
            continue;
        }
        if let Some(predicate) = line
            .strip_prefix("#[cfg(")
            .and_then(|rest| rest.strip_suffix(")]"))
            .filter(|predicate| cfg_holds(predicate, "").is_some())
        {
            gated.push(predicate.to_string());
            continue;
        }
        if line.starts_with("#[") {
            tested |= line == TEST_ONLY;
            continue;
        }
        let Some(child) = mod_declaration(line) else {
            explicit = None;
            gated.clear();
            tested = false;
            continue;
        };
        let mut only_on = g.only_on.get(file).cloned().unwrap_or_default();
        only_on.append(&mut gated);
        let tested = std::mem::take(&mut tested);
        let candidates: Vec<std::path::PathBuf> = match explicit.take() {
            Some(named) => vec![lexical(&parent.join(named))],
            None => vec![
                children_dir.join(format!("{child}.rs")),
                children_dir.join(child).join("mod.rs"),
            ],
        };
        let Some(found) = candidates.into_iter().find(|c| root.join(c).is_file()) else {
            continue;
        };
        let found = found.display().to_string().replace('\\', "/");
        let mut path = module.path.clone();
        path.push(child.to_string());
        let tree = g.test_trees.get(file).cloned();
        let tree = tree.or_else(|| tested.then(|| path.clone()));
        let sub = Module {
            path,
            ..module.clone()
        };
        g.children
            .entry(file.to_string())
            .or_default()
            .insert(child.to_string());
        // A file two trees declare is compiled wherever either does: under
        // another condition, the graph reads it as compiled everywhere, and
        // under a test's declaration and another, as no test's alone.
        let first = !g.modules.contains_key(&found);
        if first && !only_on.is_empty() {
            g.only_on.insert(found.clone(), only_on);
        } else if g.only_on.get(&found).is_none_or(|first| *first != only_on) {
            g.only_on.remove(&found);
        }
        match tree {
            None => _ = g.test_trees.remove(&found),
            Some(tree) if first => _ = g.test_trees.insert(found.clone(), tree),
            Some(_) => {}
        }
        walk_modules(root, &found, sub, g)?;
    }
    Ok(())
}

/// Whether a `#[cfg(…)]` predicate holds on `os` (as
/// `std::env::consts::OS` names it); `None` for one that is not about
/// the target system alone, which the graph reads as compiled everywhere.
pub(super) fn cfg_holds(predicate: &str, os: &str) -> Option<bool> {
    let predicate = predicate.trim();
    if let Some(inner) = predicate
        .strip_prefix("not(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return cfg_holds(inner, os).map(|holds| !holds);
    }
    match predicate {
        "windows" => Some(os == "windows"),
        "unix" => Some(os != "windows"),
        _ => {
            let named = predicate
                .strip_prefix("target_os")?
                .trim_start()
                .strip_prefix('=')?
                .trim()
                .strip_prefix('"')?
                .strip_suffix('"')?;
            Some(os == named)
        }
    }
}

/// `path` with its `.` and `..` components folded away, so a file two
/// trees declare — the runner's `mod wait;` and the gate suite's
/// `#[path = "../../src/wait.rs"]` — is one node under one name, and a
/// change to it reaches both.
pub(super) fn lexical(path: &Path) -> std::path::PathBuf {
    let mut folded = std::path::PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::ParentDir => {
                folded.pop();
            }
            std::path::Component::CurDir => {}
            other => folded.push(other),
        }
    }
    folded
}

/// The name in `mod x;` / `pub mod x;` / `pub(crate) mod x;`, if the line
/// is one.
pub(super) fn mod_declaration(line: &str) -> Option<&str> {
    let line = line.strip_suffix(';')?;
    let words: Vec<&str> = line.split_whitespace().collect();
    if !(words.first() == Some(&"mod") || words.first().is_some_and(|w| w.starts_with("pub"))) {
        return None;
    }
    let at = words.iter().rposition(|w| *w == "mod")?;
    let name = words.get(at + 1)?;
    (words.len() == at + 2 && name.chars().all(is_ident)).then_some(*name)
}

#[cfg(test)]
mod tests {
    use super::{cfg_holds, lexical, mod_declaration};

    #[test]
    fn reads_module_declarations_and_nothing_that_merely_mentions_mod() {
        assert_eq!(mod_declaration("mod stash;"), Some("stash"));
        assert_eq!(mod_declaration("pub(crate) mod refs;"), Some("refs"));
        assert_eq!(mod_declaration("mod tests {"), None);
        assert_eq!(mod_declaration("// mod x;"), None);
    }

    /// The predicates on the target system, as `std::env::consts::OS`
    /// names it; any other says nothing of the system.
    #[test]
    fn a_cfg_on_the_system_is_read_and_any_other_is_not() {
        assert_eq!(cfg_holds("windows", "windows"), Some(true));
        assert_eq!(cfg_holds("windows", "linux"), Some(false));
        assert_eq!(cfg_holds("unix", "macos"), Some(true));
        assert_eq!(cfg_holds("not(windows)", "linux"), Some(true));
        assert_eq!(cfg_holds("target_os = \"linux\"", "linux"), Some(true));
        assert_eq!(cfg_holds("target_os = \"macos\"", "linux"), Some(false));
        assert_eq!(
            cfg_holds("not(target_os = \"windows\")", "windows"),
            Some(false)
        );
        assert_eq!(cfg_holds("test", "linux"), None);
        assert_eq!(cfg_holds("feature = \"automation\"", "windows"), None);
        assert_eq!(cfg_holds("all(windows, test)", "linux"), None);
    }

    #[test]
    fn a_path_declared_up_the_tree_folds_to_the_files_own_name() {
        use std::path::{Path, PathBuf};
        assert_eq!(
            lexical(Path::new("crates/x/tests/gate/../../src/wait.rs")),
            PathBuf::from("crates/x/src/wait.rs")
        );
        assert_eq!(
            lexical(Path::new("crates/x/src/./y.rs")),
            PathBuf::from("crates/x/src/y.rs")
        );
    }
}
