//! Where a path lands: the files that define what it names, and the files
//! that bind the name on the way.

use super::model::Graph;

/// What a path resolves to: the files that define what it names, and the
/// files whose `pub use` bound the name on the way — read as code only.
/// Repointing a binding changes what the reader gets without touching what
/// it named before, so the reader is owed by the binding's file as well;
/// but a `pub use` line passes no data, so a product file that file reads
/// elsewhere is not handed on through it (`Graph::walk`, and read
/// back in `Graph::inputs`). A crate root is a binding like any other:
/// nothing reads it for code ([`super::complaints()`]).
#[derive(Default)]
pub(super) struct Resolved {
    pub(super) reads: Vec<String>,
    pub(super) bindings: Vec<String>,
}

impl Resolved {
    pub(super) fn is_empty(&self) -> bool {
        self.reads.is_empty() && self.bindings.is_empty()
    }

    pub(super) fn all(&self) -> impl Iterator<Item = &String> {
        self.reads.iter().chain(self.bindings.iter())
    }
}

/// The files the path lands in: the deepest module along it that exists,
/// followed through `pub use` re-exports ([`Resolved`]); a glob re-export
/// lands on every file it could mean, and on the re-exporting file itself.
pub(super) fn resolve(g: &Graph, from: &str, segments: &[String], depth: usize) -> Resolved {
    if depth > 8 {
        return Resolved::default();
    }
    let Some(module) = g.modules.get(from) else {
        return Resolved::default();
    };
    let mut at = 1;
    let (krate, mut path) = match segments.first().map(String::as_str) {
        Some("crate") => (module.krate.clone(), Vec::new()),
        Some("self") => (module.krate.clone(), module.path.clone()),
        Some("super") => {
            let mut path = module.path.clone();
            if path.pop().is_none() {
                return Resolved::default();
            }
            (module.krate.clone(), path)
        }
        Some(other) if g.crate_roots.contains_key(other) => (other.to_string(), Vec::new()),
        _ => return Resolved::default(),
    };
    while segments.get(at).is_some_and(|s| s == "super") {
        if path.pop().is_none() {
            return Resolved::default();
        }
        at += 1;
    }
    let Some(mut file) = g.index.get(&(krate.clone(), path.clone())).cloned() else {
        return Resolved::default();
    };
    while let Some(seg) = segments.get(at) {
        let mut next = path.clone();
        next.push(seg.clone());
        match g.index.get(&(krate.clone(), next.clone())) {
            Some(found) => {
                file = found.clone();
                path = next;
                at += 1;
            }
            None => break,
        }
    }
    let Some(seg) = segments.get(at) else {
        return Resolved {
            reads: vec![file],
            bindings: Vec::new(),
        };
    };
    if let Some(target) = g.reexports.get(&file).and_then(|m| m.get(seg)) {
        let mut through = resolve(g, &file, &self_relative(g, target), depth + 1);
        // Bound here on the way to what it names; named nowhere the graph
        // can see, the file itself is what the reader depends on.
        if through.is_empty() {
            through.reads.push(file);
        } else {
            through.bindings.push(file);
        }
        return through;
    }
    // A glob keeps the file as a read, as it stood before bindings were
    // told apart: the name may be the file's own.
    let mut targets = Resolved {
        reads: vec![file.clone()],
        bindings: Vec::new(),
    };
    for glob in g.globs.get(&file).into_iter().flatten() {
        let mut through = glob.clone();
        through.push(seg.clone());
        let found = resolve(g, &file, &self_relative(g, &through), depth + 1);
        targets.reads.extend(found.reads);
        targets.bindings.extend(found.bindings);
    }
    targets
}

/// A `pub use` path as written is relative to its own module unless it
/// starts from a root: `pub use error::GitError` means `self::error`.
fn self_relative(g: &Graph, path: &[String]) -> Vec<String> {
    match path.first().map(String::as_str) {
        Some("crate" | "self" | "super") => path.to_vec(),
        Some(first) if g.crate_roots.contains_key(first) => path.to_vec(),
        _ => {
            let mut out = vec!["self".to_string()];
            out.extend(path.iter().cloned());
            out
        }
    }
}
