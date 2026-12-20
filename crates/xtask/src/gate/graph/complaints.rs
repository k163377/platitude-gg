//! What the graph says is wrong with the tree it was read from.

use super::model::Graph;

/// What the graph says is wrong with the tree it was read from: a path, or
/// the type an `impl` is on ([`super::methods`]), that resolves nowhere (an
/// edge not drawn, so every selection through it is short), and a crate
/// root somebody reads (the hub every change reaches everything through —
/// .claude/rules/structure.md §分割「クレート root」).
///
/// Neither is the change's fault nor a step's to answer, so the gate reads
/// this on every run; a test would sit in only some selections.
pub(crate) fn complaints(g: &Graph) -> Vec<String> {
    let mut out = Vec::new();
    for (file, path) in g.unresolved.iter().take(10) {
        out.push(format!("{file} names {path}, which resolves nowhere"));
    }
    // Spelled in pieces: a whole path in a string here would be read as
    // this very file reading the root.
    let roots = [
        ("platitude-core", "src", "lib.rs"),
        ("platitude-app", "src", "main.rs"),
        ("xtask", "src", "main.rs"),
        ("platitude-core", "tests/it", "main.rs"),
    ];
    for (package, dir, name) in roots {
        let file = format!("crates/{package}/{dir}/{name}");
        if !g.modules.contains_key(&file) {
            out.push(format!("{file} is not in the graph"));
            continue;
        }
        let readers: Vec<&String> = g
            .rdeps
            .get(&file)
            .into_iter()
            .flatten()
            // A directory node reads everything under it, and an
            // integration binary names files in its fixtures — neither is
            // a helper on the root.
            .filter(|r| !r.ends_with('/'))
            .filter(|r| g.modules.get(*r).is_none_or(|m| m.test_binary.is_none()))
            // A reader that takes a name the root re-exports reads the
            // root's `pub use` alone (`resolve::Resolved`), not a helper on it.
            .filter(|r| !g.bound_only(r, &file))
            .collect();
        if !readers.is_empty() {
            out.push(format!(
                "{file} is read by {readers:?}: a crate root holds declarations and re-exports \
                 only, or every change reaches everything through it"
            ));
        }
    }
    out
}
