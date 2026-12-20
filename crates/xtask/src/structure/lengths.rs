//! The length each file is held to (.claude/rules/structure.md §長さの閾値).
//!
//! **Code lines**: blank and comment-only lines do not count — a count that
//! charged for comments would pay a reader to delete them. The fn half of
//! the rule is clippy's `too_many_lines`, which means the same lines but
//! takes a `/*` inside a string for a comment: a function holding one is
//! counted short there.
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

use super::ratchet::Ratchet;
use super::{collect, relative};
use crate::lex::{Lang, Unread, blanked};

/// The length past which a file's design is the question, in code lines
/// (.claude/rules/structure.md §長さの閾値).
pub(super) const BACKSTOP: usize = 1000;

/// The exemptions from the backstop, which outrank it: paths only, one a
/// line — the reason not to split lives in that file's header comment.
const LEDGER: &str = ".claude/rules-refs/structure.md";
/// The heading whose section holds them.
const LEDGER_SECTION: &str = "## 分割しない判断";
/// Where a failing count sends its reader.
pub(super) const RULES: &str = ".claude/rules/structure.md";

/// Where a file already over when the count went in is pinned.
const BASELINE: Ratchet = Ratchet {
    file: "crates/xtask/structure-baseline.txt",
    header: "\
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
",
};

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

/// The baseline over the files the ledger does not answer for: how many
/// files it pins, and one failure per file past its line.
pub(super) fn check_baseline(
    root: &Path,
    rest: &[&Counted],
) -> Result<(usize, Vec<String>), String> {
    let over: BTreeMap<String, usize> = rest
        .iter()
        .map(|file| (file.path.clone(), file.code))
        .collect();
    let held = BASELINE.hold(root, &over)?;
    let failures = rest
        .iter()
        .filter_map(|file| {
            let (_, pin) = held.refused.iter().find(|(path, _)| *path == file.path)?;
            Some(refusal(file, *pin))
        })
        .collect();
    Ok((held.pinned, failures))
}

/// What is said of a file past the length it is held to: its `pin`, or the
/// backstop where it has none.
fn refusal(file: &Counted, pin: Option<usize>) -> String {
    let past = file.code - BACKSTOP;
    let measured = file.measured();
    match pin {
        None => format!(
            "{}: {measured}, {past} past the {BACKSTOP}-line backstop — ask the design the \
             question ({RULES} §長さの閾値): split the responsibility out, or write why it is \
             not split in its header comment and list its path in {LEDGER}",
            file.path,
        ),
        Some(was) => format!(
            "{}: {measured}, {} more than the {was} it is pinned at and {past} past the \
             {BACKSTOP}-line backstop — a pinned file may only shrink ({RULES} §長さの閾値): \
             split first, or write why it is not split in its header comment and list its path \
             in {LEDGER}",
            file.path,
            file.code - was,
        ),
    }
}

/// Every .rs and .qml under crates/, counted — all of them, since the
/// totals and the ledger check need the files under the backstop too.
/// spike/ is outside the rule, as it is outside the workspace. A file the
/// lexer cannot read to its end stops the run: it has no count, and the
/// checks that read tokens would pass over what stands past that place.
pub(super) fn scan(root: &Path) -> Result<Vec<Counted>, String> {
    let mut files = Vec::new();
    collect(&root.join("crates"), &mut files)?;
    files.sort();
    let mut counted = Vec::with_capacity(files.len());
    for file in &files {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let text = String::from_utf8_lossy(&bytes);
        let path = relative(root, file);
        let lang = if path.ends_with(".rs") {
            Lang::Rust
        } else {
            Lang::Qml
        };
        let code = code_lines(&text, lang).map_err(|unread| {
            format!(
                "{path}:{}: {} — what stands past it cannot be counted",
                unread.line(&text),
                unread.what
            )
        })?;
        counted.push(Counted {
            path,
            code,
            physical: text.lines().count(),
        });
    }
    Ok(counted)
}

/// The lines of a file that carry code: those with anything on them
/// outside a comment, a literal's text included — its comments found the
/// way the language finds them ([`crate::lex`]), so none opens inside a
/// literal. A file that cannot be read to its end has no count.
fn code_lines(text: &str, lang: Lang) -> Result<usize, Unread> {
    let (code, unread) = blanked(text, lang, true);
    match unread {
        Some(unread) => Err(unread),
        None => Ok(code.lines().filter(|line| !line.trim().is_empty()).count()),
    }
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

#[cfg(test)]
mod tests;
