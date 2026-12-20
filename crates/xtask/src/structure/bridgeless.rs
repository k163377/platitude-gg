//! What the application holds of a write stands off the bridge: no file of
//! the app's `ops` names `qtbridge`, so the transitions run under a bare
//! `cargo test`. The tests there are read with the rest — theirs is the run
//! that does without it — and a comment may name it.
//!
//! What lets it in is a record put beside the value it is of. A value's
//! record stands outside `ops`: in `encode` (`encode/answers.rs`) or with
//! the model that hands it over (`models/repo_tab/records.rs`).

use std::path::Path;

use crate::lex::{Lang, tokens};

const OFF_IT: &str = "crates/platitude-app/src/ops";
const BRIDGE: &str = "qtbridge";
/// Where a failing line sends its reader.
pub(super) const RULE: &str = "the head of crates/platitude-app/src/ops/mod.rs";

/// One failure per line of `ops` naming the bridge, and how many files
/// were read.
pub(super) fn check(root: &Path) -> Result<(Vec<String>, usize), String> {
    let mut files = Vec::new();
    super::collect(&root.join(OFF_IT), &mut files)?;
    files.retain(|path| path.extension().is_some_and(|e| e == "rs"));
    files.sort();
    let mut failures = Vec::new();
    for path in &files {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        for line in bridged(&text) {
            failures.push(format!(
                "{}:{line}: names `{BRIDGE}` — what holds a write here runs without it. Put the \
                 record a value crosses the bridge as outside `ops`: in `encode`, as \
                 `encode/answers.rs` does, or with the model that hands it over, as \
                 `models/repo_tab/records.rs` does ({RULE})",
                super::relative(root, path)
            ));
        }
    }
    Ok((failures, files.len()))
}

/// The lines of one file whose code names the bridge.
fn bridged(text: &str) -> Vec<usize> {
    let mut lines: Vec<usize> = tokens(text, Lang::Rust)
        .iter()
        .filter(|token| token.text == BRIDGE)
        .map(|token| token.line)
        .collect();
    lines.dedup();
    lines
}

#[cfg(test)]
mod tests {
    use super::bridged;

    #[test]
    fn the_bridge_counts_in_code_and_in_a_test_and_not_in_a_comment() {
        let text = "\
            //! Plain Rust — no `qtbridge`.\n\
            use std::path::Path; // not qtbridge\n\
            use qtbridge::qtbridge_type_lib::QVariantMap;\n\
            fn to_map() -> qtbridge::qtbridge_type_lib::QVariantMap {}\n\
            /* use qtbridge::QObject; */\n\
            const SAID: &str = \"qtbridge\";\n\
            #[cfg(test)]\n\
            mod tests {\n\
                use qtbridge::qtbridge_type_lib::QString;\n\
            }\n";
        assert_eq!(bridged(text), [3, 4, 9]);
    }
}
