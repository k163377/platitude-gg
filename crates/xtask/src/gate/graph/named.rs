//! What one file's text names.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::literals::{BIN_EXE, bin_exe_names, literal_paths};
use super::model::Graph;
use super::paths::{inline_modules, paths_in};
use super::resolve::resolve;
use super::text::{is_ident, string_bodies};

/// What one file's text names: the files its paths resolve into, read as
/// code or only as a binding ([`super::resolve::Resolved`]); the files its
/// strings name ([`literal_paths`]); the bins it shoots
/// ([`bin_exe_names`]); and what resolved nowhere.
#[derive(Default)]
pub(super) struct Named {
    /// The paths themselves, as [`paths_in`] reads them.
    pub(super) paths: Vec<Vec<String>>,
    pub(super) read: BTreeSet<String>,
    pub(super) bound: BTreeSet<String>,
    pub(super) data: Vec<String>,
    pub(super) bins: Vec<String>,
    pub(super) unresolved: Vec<String>,
}

impl Named {
    pub(super) fn all(&self) -> impl Iterator<Item = &String> {
        self.read
            .iter()
            .chain(&self.bound)
            .chain(&self.data)
            .chain(&self.bins)
    }
}

/// What `file` names, read off `raw` and its `code`
/// ([`super::text::strip_comments`]).
pub(super) fn named_in(g: &Graph, root: &Path, file: &str, raw: &str, code: &str) -> Named {
    let mut named = Named::default();
    let bare = bare_roots(g, file, code);
    named.paths = paths_in(code, &g.crate_roots, &bare);
    for segments in &named.paths {
        let targets = resolve(g, file, segments, 0);
        if targets.is_empty() {
            named.unresolved.push(segments.join("::"));
        }
        named.read.extend(targets.reads);
        named.bound.extend(targets.bindings);
    }
    // An integration binary's strings lay out its sandbox; they read
    // nothing of this tree.
    let bodies = string_bodies(raw);
    let module = g.modules.get(file);
    if module.is_some_and(|m| m.test_binary.is_none()) {
        named.data = literal_paths(root, file, &bodies);
    }
    // cargo hands a test the built bin by name, within the package only.
    let package = module.map(|m| m.package.clone()).unwrap_or_default();
    for name in bin_exe_names(&bodies) {
        match g.binaries.get(&(package.clone(), name.clone())) {
            Some(bin) => named.bins.push(bin.clone()),
            None => named.unresolved.push(format!("{BIN_EXE}{name}")),
        }
    }
    named
}

/// Whether the file defines tests of its own: a test attribute of any
/// runtime (`#[test]`, `#[tokio::test]`, `#[tokio::test(flavor = …)]`)
/// or an inline `mod tests {`. A `#[cfg(test)]` is not one — the tests
/// it guards may be a declared sibling's.
pub(super) fn defines_tests(code: &str) -> bool {
    code.contains("mod tests {")
        || code.lines().any(|line| {
            let line = line.trim_start();
            line.starts_with("#[") && (line.ends_with("test]") || line.contains("test("))
        })
}

/// The words `code` may start a path with bare, and what each stands
/// for: the file's own child modules (`stash::x` after `mod stash;`
/// reads as `self::stash::x`), and the children and re-exports of every
/// module it glob-imports (`use super::*;` puts the parent's `refs` in
/// scope, so a following `refs::x` reads as `super::refs::x`).
fn bare_roots(g: &Graph, file: &str, code: &str) -> BTreeMap<String, Vec<String>> {
    let mut bare: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for child in g.children.get(file).into_iter().flatten() {
        bare.insert(child.clone(), vec!["self".to_string(), child.clone()]);
    }
    for segments in globs_in(code) {
        for target in resolve(g, file, &segments, 0).all() {
            for child in g.children.get(target).into_iter().flatten() {
                let mut path = segments.clone();
                path.push(child.clone());
                bare.entry(child.clone()).or_insert(path);
            }
            for name in g.reexports.get(target).into_iter().flat_map(BTreeMap::keys) {
                let mut path = segments.clone();
                path.push(name.clone());
                bare.entry(name.clone()).or_insert(path);
            }
        }
    }
    bare
}

/// What the glob imports of `code` stand on: `super` for `use super::*;`,
/// which inside an inline module is the file itself.
pub(super) fn globs_in(code: &str) -> Vec<Vec<String>> {
    let inline = inline_modules(code);
    let mut globs = Vec::new();
    for (at, _) in code.match_indices("::*") {
        let head = &code[..at];
        let start = head
            .rfind(|c: char| !(is_ident(c) || c == ':'))
            .map_or(0, |p| p + 1);
        let mut segments: Vec<String> = head[start..]
            .split("::")
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        let Some(first) = segments.first_mut() else {
            continue;
        };
        if first == "super" && inline.iter().any(|(open, close)| at > *open && at < *close) {
            *first = "self".to_string();
        }
        globs.push(segments);
    }
    globs
}

#[cfg(test)]
mod tests {
    use super::defines_tests;

    #[test]
    fn a_test_of_any_runtime_counts_and_a_cfg_guard_does_not() {
        assert!(defines_tests("#[test]\nfn t() {}\n"));
        assert!(defines_tests("#[tokio::test]\nasync fn t() {}\n"));
        assert!(defines_tests(
            "#[tokio::test(flavor = \"multi_thread\")]\nasync fn t() {}\n"
        ));
        assert!(defines_tests("#[cfg(test)]\nmod tests {\n}\n"));
        assert!(!defines_tests("#[cfg(test)]\nmod tests;\n"));
    }
}
