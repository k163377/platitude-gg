//! The sources the checks read: which files, by what path, and their text
//! with the comments and the contents of strings blanked out.

use std::path::{Path, PathBuf};

use crate::qml;

/// Every .rs and .qml under `dir`.
pub(super) fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let sources = |name: &str| name.ends_with(".rs") || name.ends_with(".qml");
    collect_named(dir, sources, out)
}

/// Every file under `dir` whose name is one `held` holds.
pub(super) fn collect_named(
    dir: &Path,
    held: fn(&str) -> bool,
    out: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if path.is_dir() {
            // Neither holds anything a person wrote (a crate-local target/
            // appears when cargo runs inside a crate).
            if name != "target" && !name.starts_with('.') {
                collect_named(&path, held, out)?;
            }
        } else if held(&name) {
            out.push(path);
        }
    }
    Ok(())
}

pub(super) fn relative(root: &Path, file: &Path) -> String {
    file.trim_prefix(root).to_string_lossy().replace('\\', "/")
}

/// Every QML file under `dirs` of the tree at `root`, read by its objects,
/// in the order of the folders and of the paths in each.
pub(super) fn qml_docs(root: &Path, dirs: &[&str]) -> Result<Vec<qml::Doc>, String> {
    let mut docs = Vec::new();
    for dir in dirs {
        let mut paths = Vec::new();
        collect(&root.join(dir), &mut paths)?;
        paths.sort();
        paths.retain(|path| path.extension().is_some_and(|e| e == "qml"));
        for path in paths {
            let text =
                std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            docs.push(qml::parse(&relative(root, &path), &text));
        }
    }
    Ok(docs)
}

/// The text with every comment and every string literal's contents turned
/// to spaces, line breaks kept so the lines still count.
pub(super) fn without_comments_and_strings(text: &str) -> String {
    #[derive(PartialEq)]
    enum In {
        Code,
        Line,
        Block,
        Text(char),
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut state = In::Code;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match state {
            In::Code => match c {
                '/' if next == Some('/') => {
                    state = In::Line;
                    out.push_str("  ");
                    i += 2;
                    continue;
                }
                '/' if next == Some('*') => {
                    state = In::Block;
                    out.push_str("  ");
                    i += 2;
                    continue;
                }
                '"' | '\'' | '`' => {
                    state = In::Text(c);
                    out.push(c);
                }
                _ => out.push(c),
            },
            In::Line => {
                if c == '\n' {
                    state = In::Code;
                    out.push('\n');
                } else {
                    out.push(' ');
                }
            }
            In::Block => {
                if c == '*' && next == Some('/') {
                    state = In::Code;
                    out.push_str("  ");
                    i += 2;
                    continue;
                }
                out.push(if c == '\n' { '\n' } else { ' ' });
            }
            In::Text(quote) => {
                if c == '\\' {
                    out.push_str("  ");
                    i += 2;
                    continue;
                }
                if c == quote {
                    state = In::Code;
                    out.push(c);
                } else {
                    out.push(if c == '\n' { '\n' } else { ' ' });
                }
            }
        }
        i += 1;
    }
    out
}
