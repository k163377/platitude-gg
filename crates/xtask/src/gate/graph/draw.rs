//! The graph drawn off a tree's sources: every module's own names first,
//! then the edges they resolve into, the files that hold methods of a type,
//! the snapshots, the QML and the directories somebody reads.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::built::{self, Built};
use super::files::collect;
use super::methods::{self, Spelled};
use super::model::Graph;
use super::modules::roots_of;
use super::named::{defines_tests, globs_in, named_in};
use super::paths::reexports_in;
use super::qml::{qml, qobject_names};
use super::text::strip_comments;

pub(crate) fn build(root: &Path) -> Result<Graph, String> {
    let mut g = Graph::default();
    let crates = root.join("crates");
    let mut packages: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(&crates).map_err(|e| format!("{}: {e}", crates.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.path().is_dir() {
            packages.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    packages.sort();
    for package in &packages {
        roots_of(root, &crates.join(package), package, &mut g)?;
    }
    let files: Vec<String> = g.modules.keys().cloned().collect();
    let mut texts: BTreeMap<String, (String, String)> = BTreeMap::new();
    for file in &files {
        let raw = std::fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"))?;
        let code = strip_comments(&raw);
        // Spelled in pieces: a whole path here would be read as this
        // file reading everything under the app.
        if file.starts_with(&format!("crates/{}/", "platitude-app")) {
            for name in qobject_names(&code, "impl") {
                g.app_types.entry(name).or_insert_with(|| file.clone());
            }
        }
        let (named, globs) = reexports_in(&code);
        g.reexports.insert(file.clone(), named);
        g.globs.insert(file.clone(), globs);
        if let Some(module) = g.modules.get_mut(file) {
            module.has_tests = defines_tests(&code);
        }
        texts.insert(file.clone(), (raw, code));
    }
    let mut spelled: BTreeMap<String, Spelled> = BTreeMap::new();
    for file in &files {
        let (raw, code) = &texts[file];
        let named = named_in(&g, root, file, raw, code);
        let built = Built::of(raw);
        for path in &named.unresolved {
            g.unresolved.push((file.clone(), path.clone()));
        }
        for target in named.read.iter().chain(&named.bound) {
            g.edge(file, target);
        }
        // Bound through and also read for something of its own: a read.
        let bound_only: BTreeSet<String> = named.bound.difference(&named.read).cloned().collect();
        if !bound_only.is_empty() {
            g.bindings.insert(file.clone(), bound_only);
        }
        for target in named.data.iter().chain(&named.bins) {
            g.data_edge(file, target);
        }
        if let Some(only) = built
            .as_ref()
            .and_then(|built| built::test_only(&g, root, file, built, &named))
        {
            g.test_only.insert(file.clone(), only);
        }
        let built = built.as_ref().map(|built| built.code.as_str());
        spelled.insert(
            file.clone(),
            Spelled::of(code, built, named.paths, globs_in(code)),
        );
    }
    methods::draw(&mut g, &spelled);
    // Every module is compiled as its package's manifest and build script
    // say — features, lints, what the script hands rustc and the linker —
    // so a change to either is a change to each.
    let modules: Vec<(String, String)> = g
        .modules
        .iter()
        .map(|(file, module)| (file.clone(), module.package.clone()))
        .collect();
    for (file, package) in modules {
        for built_by in ["Cargo.toml", "build.rs"] {
            let read = format!("crates/{package}/{built_by}");
            if root.join(&read).is_file() {
                g.edge(&file, &read);
            }
        }
    }
    snapshots(root, &mut g)?;
    qml(root, &mut g)?;
    directories(root, &mut g)?;
    let deps = g.deps.clone();
    for (from, to) in deps {
        for target in to {
            g.rdeps.entry(target).or_default().insert(from.clone());
        }
    }
    Ok(g)
}

/// An insta snapshot belongs to the module its name spells:
/// `<crate>__<module>__…__<test>.snap`.
fn snapshots(root: &Path, g: &mut Graph) -> Result<(), String> {
    let mut snaps = Vec::new();
    collect(root, &root.join("crates"), "snap", &mut snaps)?;
    for snap in snaps {
        let stem = Path::new(&snap)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let parts: Vec<&str> = stem.split("__").collect();
        if parts.len() < 3 {
            continue;
        }
        let krate = parts[0].to_string();
        let mut path: Vec<String> = parts[1..parts.len() - 1]
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        let owner = loop {
            if let Some(file) = g.index.get(&(krate.clone(), path.clone())) {
                break Some(file.clone());
            }
            if path.pop().is_none() {
                break None;
            }
        };
        if let Some(owner) = owner {
            g.data_edge(&owner, &snap);
            g.test_only.entry(owner).or_default().insert(snap);
        }
    }
    Ok(())
}

/// A directory node reads every file under it, so a reader of the
/// directory is a reader of each.
fn directories(root: &Path, g: &mut Graph) -> Result<(), String> {
    // Each named directory once, however many files name it: the walk is
    // of the whole subtree, and `crates/` alone is every source.
    let dirs: BTreeSet<String> = g
        .deps
        .values()
        .flatten()
        .filter(|t| t.ends_with('/'))
        .cloned()
        .collect();
    for dir in dirs {
        let mut files = Vec::new();
        collect(root, &root.join(&dir), "", &mut files)?;
        for file in files {
            g.data_edge(&dir, &file);
        }
    }
    Ok(())
}
