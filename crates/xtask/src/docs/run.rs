//! `cargo xtask docs` itself: every reading said, and with `--sync` the
//! cells and spans the sources own written back.

use std::path::{Path, PathBuf};

use super::caps::oversize;
use super::roots::{LOOSE, ROOTS, under};
use super::torn::breaks;
use super::{SYNC, commands, tokens};

pub fn run(args: &[String]) -> Result<(), String> {
    let mut sync = false;
    for arg in args {
        match arg.as_str() {
            "--sync" => sync = true,
            other => {
                return Err(format!(
                    "unknown option {other:?} (docs takes --sync, or nothing to read only)"
                ));
            }
        }
    }
    let root = crate::tree::workspace_root();
    let quoted = quote(&root, sync)?;
    let held = commands::hold(&root).and_then(|held| written(&root, held, sync))?;
    let mut files = Vec::new();
    for dir in ROOTS {
        under(&root.join(dir), "md", &mut files)?;
    }
    files.extend(LOOSE.iter().map(|name| root.join(name)));
    files.sort();

    let (torn, over) = read_each(&root, &files)?;

    for finding in torn.iter().chain(&over) {
        println!("docs: {finding}");
    }
    for finding in quoted.writable.iter().chain(&quoted.findings) {
        println!("docs: {}: {finding}", tokens::DOCUMENT);
    }
    for finding in held.writable.iter().chain(&held.findings) {
        println!("docs: {finding}");
    }

    let mut wrong: Vec<String> = Vec::new();
    if !torn.is_empty() {
        wrong.push(format!(
            "{} torn block(s): every word is still there and in the order it was written, which \
             is why these read as fine — so read each one where it stands and put it back into \
             the block it belongs to",
            torn.len()
        ));
    }
    if !over.is_empty() {
        wrong.push(format!(
            "{} always-loaded document(s) over cap: every byte of one is read again by every \
             call after it, so what concerns one part goes into a comment at that part, what \
             binds several parts and a name can find goes to .claude/rules-refs, and only what \
             applies whatever file is touched stays",
            over.len()
        ));
    }
    if !quoted.writable.is_empty() {
        wrong.push(format!(
            "{} value cell(s) that do not quote the source: the values live in Theme.qml and \
             Metrics.qml, and the document prints what they say — change the value there and run \
             `{}`",
            quoted.writable.len(),
            SYNC.line()
        ));
    }
    if !quoted.findings.is_empty() {
        wrong.push(format!(
            "{} token(s) the design document's tables name and neither Theme.qml nor Metrics.qml \
             declares — no sync writes these: fix the row, or the token",
            quoted.findings.len()
        ));
    }
    if !held.writable.is_empty() {
        wrong.push(format!(
            "{} generated command reference(s) that do not quote the catalogue: a command is \
             declared beside the code that runs it, and `{}` writes what quotes it — change \
             the declaration",
            held.writable.len(),
            SYNC.line()
        ));
    }
    if !held.findings.is_empty() {
        wrong.push(format!(
            "{} command reference(s) no sync can answer: a reference to an id nobody \
             declares, a line written out where a reference belongs, or a verb one list \
             carries and another does not",
            held.findings.len()
        ));
    }
    if wrong.is_empty() {
        println!(
            "docs: {} markdown files scanned, every block still in the list it belongs to, {} \
             value cell(s) quoting Theme.qml and Metrics.qml, {} command span(s) and {} \
             mention(s) quoting the catalogue — PASS",
            files.len(),
            quoted.cells,
            held.spans,
            held.mentions
        );
        Ok(())
    } else {
        Err(wrong.join("; and "))
    }
}

fn read_each(root: &Path, files: &[PathBuf]) -> Result<(Vec<String>, Vec<String>), String> {
    let mut torn: Vec<String> = Vec::new();
    let mut over: Vec<String> = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let relative = file.trim_prefix(root).to_string_lossy().replace('\\', "/");
        for found in breaks(&text) {
            torn.push(format!("{relative}:{}: {}", found.line, found.kind.say()));
        }
        if let Some(finding) = oversize(&relative, text.len()) {
            over.push(format!("{relative}: {finding}"));
        }
    }
    Ok((torn, over))
}

/// With `--sync`, write what the catalogue owns. What the write answers
/// is cleared; `findings`, which a person has to answer, are still said.
fn written(root: &Path, held: commands::Held, sync: bool) -> Result<commands::Held, String> {
    if !sync || held.rewritten.is_empty() {
        return Ok(held);
    }
    for (path, text) in &held.rewritten {
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        println!(
            "docs: {} rewritten — its command references now quote the catalogue",
            path.trim_prefix(root).to_string_lossy().replace('\\', "/")
        );
    }
    Ok(commands::Held {
        writable: Vec::new(),
        rewritten: Vec::new(),
        ..held
    })
}

/// With `--sync`, write the value cells. What the write answers is
/// cleared; a token the source does not declare is still said.
pub(super) fn quote(root: &Path, sync: bool) -> Result<tokens::Quoted, String> {
    let quoted = tokens::quote(root)?;
    if !sync {
        return Ok(quoted);
    }
    let Some(rewritten) = &quoted.rewritten else {
        return Ok(quoted);
    };
    let path = root.join(tokens::DOCUMENT);
    std::fs::write(&path, rewritten).map_err(|e| format!("{}: {e}", tokens::DOCUMENT))?;
    println!(
        "docs: {} rewritten — {} value cell(s) now quote the source",
        tokens::DOCUMENT,
        quoted.writable.len()
    );
    Ok(tokens::Quoted {
        writable: Vec::new(),
        rewritten: None,
        ..quoted
    })
}
