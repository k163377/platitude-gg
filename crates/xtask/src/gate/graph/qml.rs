//! What a QML file reads: the types it names.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::files::{collect, stem_of};
use super::model::Graph;
use super::text::{is_ident, strip_comments};

/// The type each `#[qobject]` is for, of those whose item opens with
/// `keyword`: the `impl` of a model, or the `type` a bridge declares.
pub(super) fn qobject_names(code: &str, keyword: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut armed = false;
    for line in code.lines() {
        let line = line.trim();
        if line.starts_with("#[qobject") {
            armed = true;
            continue;
        }
        if !armed || line.starts_with("#[") || line.is_empty() {
            continue;
        }
        armed = false;
        if let Some(rest) = line.strip_prefix(keyword) {
            let name: String = rest
                .trim_start()
                .chars()
                .take_while(|c| is_ident(*c))
                .collect();
            if !name.is_empty() {
                out.push(name);
            }
        }
    }
    out
}

/// QML: a capitalised word that is another QML file's name is a type
/// reference, and one that is a `#[qobject]` type is a model reference.
pub(super) fn qml(root: &Path, g: &mut Graph) -> Result<(), String> {
    let files = qml_files(root)?;
    let by_name: BTreeMap<String, String> = files.iter().map(|f| (stem_of(f), f.clone())).collect();
    for file in &files {
        let raw = std::fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"))?;
        let code = strip_comments(&raw);
        let mut targets = BTreeSet::new();
        let bytes = code.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let c = bytes[i] as char;
            if !c.is_ascii_uppercase() || (i > 0 && is_ident(bytes[i - 1] as char)) {
                i += 1;
                continue;
            }
            let start = i;
            while i < bytes.len() && is_ident(bytes[i] as char) {
                i += 1;
            }
            let word = &code[start..i];
            if let Some(target) = by_name.get(word) {
                targets.insert(target.clone());
            } else if let Some(target) = g.app_types.get(word) {
                targets.insert(target.clone());
            }
        }
        for target in targets {
            g.edge(file, &target);
        }
    }
    Ok(())
}

/// Every QML file of the app, product and harness alike, as workspace
/// paths — the set a registered line can name, edges or none.
pub(crate) fn qml_files(root: &Path) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    collect(
        root,
        &root.join("crates/platitude-app/src"),
        "qml",
        &mut files,
    )?;
    Ok(files)
}
