//! The length each file is held to (.claude/rules/structure.md §長さの閾値).
//!
//! **Code lines**: blank and comment-only lines do not count, as clippy
//! counts a function for `too_many_lines` — a count that charged for
//! comments would pay a reader to delete them.
//!
//! The backstop only has to be loud once, so a file has one of three
//! standings:
//!
//! * **on the ledger** — .claude/rules-refs/structure.md 分割しない判断 lists
//!   its path, and the file's own header comment gives the reason not to
//!   split it. No backstop and no baseline entry (a length kept for it
//!   would be rewritten on every growth without anyone re-reading the
//!   reason); the one check left is that the entry names a file still
//!   there.
//! * **in the baseline** — pinned at the length it had. It may shrink, and
//!   the baseline follows it down; it may not grow.
//! * **neither** — the backstop applies as written.

use std::collections::BTreeMap;
use std::path::Path;

use super::{collect, relative};

/// The length past which a file's design is the question, in code lines
/// (.claude/rules/structure.md §長さの閾値).
pub(super) const BACKSTOP: usize = 1000;

/// Where the ratchet keeps what was already over when it went in.
const BASELINE: &str = "crates/xtask/structure-baseline.txt";
/// The exemptions from the backstop, which outrank it: paths only, one a
/// line — the reason not to split lives in that file's header comment.
const LEDGER: &str = ".claude/rules-refs/structure.md";
/// The heading whose section holds them.
const LEDGER_SECTION: &str = "## 分割しない判断";
/// Where a failing count sends its reader.
pub(super) const RULES: &str = ".claude/rules/structure.md";

const BASELINE_HEADER: &str = "\
# Baseline for `cargo xtask structure` — the files that were already past
# .claude/rules/structure.md's length backstop when the count went in.
#
# Each line pins one file at the length it had: `cargo xtask structure` fails
# if it grows past that number, and rewrites the number downwards when the
# file shrinks, so the list only ever loosens by being split. A file that
# drops under the backstop, or is split away entirely, leaves the list on the
# next run. Lowering a number by hand is fine; raising one is the thing this
# file exists to stop. A file that is deliberately not split belongs in
# .claude/rules-refs/structure.md 分割しない判断 instead — the ledger there
# outranks the backstop and needs no entry here.
#
# <code lines> <path from the workspace root>
";

/// One file counted: the code lines it is held to, and the physical lines
/// they sit in.
pub(super) struct Counted {
    pub(super) path: String,
    pub(super) code: usize,
    pub(super) physical: usize,
}

impl Counted {
    fn measured(&self) -> String {
        format!(
            "{} code lines in {} physical ({}% comment and blank)",
            self.code,
            self.physical,
            comment_share(self.physical, self.code)
        )
    }
}

/// The baseline ratchet over the files the ledger does not answer for:
/// how many files it pins, and one failure per file past its line.
pub(super) fn check_baseline(
    root: &Path,
    rest: &[&Counted],
    scanned: usize,
) -> Result<(usize, Vec<String>), String> {
    let baseline_path = root.join(BASELINE);
    let Some(baseline) = read_baseline(&baseline_path)? else {
        let fresh: BTreeMap<String, usize> = rest
            .iter()
            .map(|file| (file.path.clone(), file.code))
            .collect();
        write_baseline(&baseline_path, &fresh)?;
        println!(
            "structure: {scanned} files counted; wrote {BASELINE} pinning the {} already \
             over the backstop — from here they may only shrink",
            fresh.len()
        );
        return Ok((fresh.len(), Vec::new()));
    };

    let mut failures: Vec<String> = Vec::new();
    let mut next: BTreeMap<String, usize> = BTreeMap::new();
    for file in rest {
        match baseline.get(&file.path) {
            None => failures.push(format!(
                "{}: {}, {} past the {BACKSTOP}-line backstop — ask the design the question \
                 ({RULES} §長さの閾値): split the responsibility out, or write why it is \
                 not split in its header comment and list its path in {LEDGER}",
                file.path,
                file.measured(),
                file.code - BACKSTOP,
            )),
            Some(&was) if file.code > was => {
                failures.push(format!(
                    "{}: {}, {} more than the {was} it is pinned at and {} past the \
                     {BACKSTOP}-line backstop — a pinned file may only shrink \
                     ({RULES} §長さの閾値): split first, or write why it is not split in \
                     its header comment and list its path in {LEDGER}",
                    file.path,
                    file.measured(),
                    file.code - was,
                    file.code - BACKSTOP,
                ));
                // A failing run leaves its bar where it stood.
                next.insert(file.path.clone(), was);
            }
            Some(&was) => {
                next.insert(file.path.clone(), file.code.min(was));
            }
        }
    }

    if next != baseline {
        let mut shrunk = 0;
        for (path, lines) in &next {
            if baseline.get(path).is_some_and(|was| lines < was) {
                shrunk += 1;
            }
        }
        let gone = baseline
            .keys()
            .filter(|path| !next.contains_key(*path))
            .count();
        write_baseline(&baseline_path, &next)?;
        println!(
            "structure: {BASELINE} followed the tree down ({shrunk} shorter, {gone} off the \
             list) — commit it with the change that earned it"
        );
    }
    Ok((next.len(), failures))
}

/// Every .rs and .qml under crates/, counted — all of them, since the
/// totals and the ledger check need the files under the backstop too.
/// spike/ is outside the rule, as it is outside the workspace.
pub(super) fn scan(root: &Path) -> Result<Vec<Counted>, String> {
    let mut files = Vec::new();
    collect(&root.join("crates"), &mut files)?;
    files.sort();
    let mut counted = Vec::with_capacity(files.len());
    for file in &files {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let text = String::from_utf8_lossy(&bytes);
        counted.push(Counted {
            path: relative(root, file),
            code: code_lines(&text),
            physical: text.lines().count(),
        });
    }
    Ok(counted)
}

/// The lines of a .rs or .qml file that carry code, counted the way clippy
/// counts a function body for `too_many_lines`: a line counts once it has
/// anything on it outside a `//` or `/* */` comment. A `//` inside a
/// string literal ends the line early, as in clippy; the line still counts.
fn code_lines(text: &str) -> usize {
    let mut count = 0;
    let mut in_comment = false;
    for line in text.lines() {
        let mut rest = line;
        let mut has_code = false;
        loop {
            rest = rest.trim_start();
            if rest.is_empty() {
                break;
            }
            if in_comment {
                let Some(end) = rest.find("*/") else { break };
                rest = &rest[end + 2..];
                in_comment = false;
                continue;
            }
            let block = rest.find("/*").unwrap_or(rest.len());
            let line_comment = rest.find("//").unwrap_or(rest.len());
            has_code |= block > 0 && line_comment > 0;
            if block < line_comment {
                rest = &rest[block + 2..];
                in_comment = true;
                continue;
            }
            break;
        }
        if has_code {
            count += 1;
        }
    }
    count
}

/// What share of a file's lines is comment or blank, as whole percent.
pub(super) fn comment_share(physical: usize, code: usize) -> usize {
    (physical.saturating_sub(code) * 100)
        .checked_div(physical)
        .unwrap_or(0)
}

/// The ledger's entries: each names a file by the tail of its path that
/// tells it apart ([`names`]). Only the 分割しない判断 section counts — the
/// sections above it name files as examples of a trap.
pub(super) fn read_ledger(root: &Path) -> Result<Vec<String>, String> {
    let path = root.join(LEDGER);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let at = text
        .find(LEDGER_SECTION)
        .map(|found| found + LEDGER_SECTION.len())
        .ok_or_else(|| {
            format!(
                "{}: no `{LEDGER_SECTION}` section — the backstop reads its exemptions from \
                 there, so a renamed heading would silently withdraw every one of them",
                path.display()
            )
        })?;
    Ok(ledger_entries(&text[at..]))
}

/// The entries a ledger section holds, up to the next heading.
fn ledger_entries(section: &str) -> Vec<String> {
    section
        .split("\n## ")
        .next()
        .unwrap_or(section)
        .lines()
        .filter_map(ledger_bullet)
        .collect()
}

/// The file one bullet exempts: the path it opens with in bold,
/// ``- **`path` …** — …``. A bullet naming a file in passing (about one
/// long fn in it) exempts nothing; a lost bold turns the count red, the
/// safe direction for a formatting slip.
fn ledger_bullet(line: &str) -> Option<String> {
    let rest = line.trim_start().strip_prefix("- **")?.strip_prefix('`')?;
    let (raw, _) = rest.split_once('`')?;
    if !(raw.ends_with(".rs") || raw.ends_with(".qml")) {
        return None;
    }
    Some(raw.replace('\\', "/"))
}

/// That every entry still names a file: a split-away file's entry would
/// go on excusing a name.
pub(super) fn check_ledger(ledger: &[String], counted: &[Counted]) -> Vec<String> {
    ledger
        .iter()
        .filter(|entry| !counted.iter().any(|file| names(entry, &file.path)))
        .map(|entry| {
            format!(
                "{LEDGER} 分割しない判断: `{}` names no file under crates/ — if it was split \
                 away, the entry goes with it (行が消えたら分割済み)",
                entry
            )
        })
        .collect()
}

/// Whether a ledger entry names this file — as the whole path, or as the
/// tail of it that starts at a path separator (so `nav.rs` never stands for
/// `models/nav.rs`'s neighbour `graph_nav.rs`).
pub(super) fn names(entry: &str, path: &str) -> bool {
    path == entry || path.ends_with(&format!("/{entry}"))
}

fn read_baseline(path: &Path) -> Result<Option<BTreeMap<String, usize>>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let mut entries = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = index + 1;
        let (lines, file) = line.split_once(' ').ok_or_else(|| {
            format!(
                "{}:{at}: expected `<lines> <path>`, got {line:?}",
                path.display()
            )
        })?;
        let lines = lines.parse::<usize>().map_err(|e| {
            format!(
                "{}:{at}: {lines:?} is not a line count: {e}",
                path.display()
            )
        })?;
        entries.insert(file.trim().to_string(), lines);
    }
    Ok(Some(entries))
}

/// Writes the baseline with LF endings, as .gitattributes pins the tree:
/// a CRLF rewrite would show as a diff on every Windows run.
fn write_baseline(path: &Path, entries: &BTreeMap<String, usize>) -> Result<(), String> {
    let mut text = String::from(BASELINE_HEADER);
    for (file, lines) in entries {
        text.push_str(&format!("{lines} {file}\n"));
    }
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests;
