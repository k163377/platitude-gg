//! The string literals that name a file: a path of the workspace, or a
//! binary cargo built.

use std::path::Path;

use crate::gate::{lines, tiers};

/// The string literals among `bodies` that name a file or directory of
/// the workspace, resolved against the file's own directory, its crate,
/// and the workspace root. A literal has to look like a path (a slash or
/// a dot) — `"crates"` alone would otherwise pull in the world.
pub(super) fn literal_paths(root: &Path, file: &str, bodies: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(real_root) = root.canonicalize() else {
        return out;
    };
    for literal in bodies.iter().filter(|literal| path_shaped(literal)) {
        for base in literal_bases(file) {
            let candidate = root.join(base).join(literal);
            if !candidate.exists() {
                continue;
            }
            let Ok(real) = candidate.canonicalize() else {
                continue;
            };
            let Ok(inside) = real.strip_prefix(&real_root) else {
                continue;
            };
            let mut name = inside.display().to_string().replace('\\', "/");
            if name.starts_with("target") || name.is_empty() {
                continue;
            }
            // The registered lines and the tier table are plan inputs no
            // test opens (sandboxes lay out their own). As edges they would
            // enter the keys of every test their readers reach, so a row
            // moved would rerun them all to the same answer.
            if name == lines::FILE || name == tiers::FILE {
                continue;
            }
            if real.is_dir() {
                name.push('/');
                // A file does not read the directory it lives in: that
                // edge is the whole-tree answer, not a dependency, and it
                // is what `../` or a prefix test like
                // `starts_with("crates/")` resolves to.
                if file.starts_with(&name) {
                    continue;
                }
            }
            out.push(name);
            break;
        }
    }
    out
}

/// Whether a string literal may name a path: [`literal_paths`]' test.
pub(super) fn path_shaped(literal: &str) -> bool {
    !(literal.len() < 3
        || literal.len() > 200
        || !(literal.contains('/') || literal.contains('.'))
        || literal.contains(' ')
        || literal.starts_with("http")
        || literal.contains("::"))
}

/// What a path `file` names is resolved against, in turn: its own
/// directory, its crate, and the workspace root.
pub(super) fn literal_bases(file: &str) -> [std::path::PathBuf; 3] {
    let path = Path::new(file);
    [
        path.parent().unwrap_or(Path::new("")).to_path_buf(),
        path.iter().take(2).collect(),
        std::path::PathBuf::new(),
    ]
}

/// The prefix of the variable cargo sets per bin of a package, holding the
/// path of the built executable.
pub(super) const BIN_EXE: &str = "CARGO_BIN_EXE_";

/// The bins these string literals shoot: the `<name>` of every
/// `CARGO_BIN_EXE_<name>` among them, however the file reads the
/// variable (`env!`, `option_env!`, `std::env::var`). The prefix bare,
/// as this file spells it, names no bin and is dropped.
pub(super) fn bin_exe_names(bodies: &[String]) -> Vec<String> {
    bodies
        .iter()
        .filter_map(|body| body.strip_prefix(BIN_EXE))
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{bin_exe_names, literal_paths};
    use crate::gate::graph::text::string_bodies;

    #[test]
    fn a_literal_naming_an_ancestor_directory_or_the_lines_is_no_edge() {
        let root = crate::tree::workspace_root();
        let named = |file: &str, literal: &str| literal_paths(&root, file, &[literal.to_string()]);
        let plan = "crates/xtask/src/gate/plan/make.rs";
        assert!(named(plan, "crates/").is_empty());
        assert!(named(plan, "../").is_empty());
        assert!(named("crates/xtask/src/hook/seat.rs", "crates/xtask").is_empty());
        assert!(named(plan, crate::gate::lines::FILE).is_empty());
        assert!(named(plan, crate::gate::tiers::FILE).is_empty());
        // What the rule keeps: a directory the file is not in, and a file
        // of its own. Spelled in pieces, or this very file would read them.
        let ui = format!("crates/{}/src/ui", "platitude-app");
        assert_eq!(named(plan, &ui), vec![format!("{ui}/")]);
        let baseline = format!("crates/xtask/{}", "structure-baseline.txt");
        assert_eq!(named(plan, &baseline), vec![baseline.clone()]);
    }

    #[test]
    fn a_bin_is_named_by_the_variable_cargo_sets_for_it() {
        // Spelled in pieces so this file names no binary of its own.
        let var = concat!("CARGO_BIN_EXE", "_pgg-todo-editor");
        let code = format!(
            "const EDITOR: &str = env!(\"{var}\");\nlet late = option_env!(\"{var}\");\n\
             // env!(\"{var}\") in a comment shoots nothing\n\
             let plain = \"not/a/bin\";\nlet bare = \"CARGO_BIN_EXE_\";\n"
        );
        assert_eq!(
            bin_exe_names(&string_bodies(&code)),
            vec!["pgg-todo-editor", "pgg-todo-editor"],
            "the comment is not one of them"
        );
    }
}
