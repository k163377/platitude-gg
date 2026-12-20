//! The tests the tier table's reasons name, held against the tree: a
//! `held:` row's line waits for the whole gate because a cheaper test holds
//! its claim ([`tiers`](super::tiers)), and with that test renamed or gone
//! the claim has no witness before a merge while the row reads as it did.
//!
//! A name is taken for a test's where its shape parts it from the rest a
//! reason names — a key of a run's line, a property, a module: `tst_x`, the
//! file of QML tests, with `.qml` or without; `test_x`; and a name of four
//! words or more joined by `_`, as the Rust tests are named. Every reason is
//! read, whatever its kind.
//!
//! `cargo xtask verbs` asks it of the tree; the tests here stand their own.

use std::collections::BTreeSet;
use std::path::Path;

use super::graph::{collect, stem_of};
use super::tiers::{FILE, Tiers};
use crate::lex::{Lang, tokens};

/// One line per name a reason gives that the tree at `root` does not hold.
pub(crate) fn complaints(root: &Path, tiers: &Tiers) -> Result<Vec<String>, String> {
    let mut tests = Tests::default();
    for (extension, lang) in [("rs", Lang::Rust), ("qml", Lang::Qml), ("js", Lang::Qml)] {
        let mut files = Vec::new();
        collect(root, &root.join("crates"), extension, &mut files)?;
        for file in files {
            let text =
                std::fs::read_to_string(root.join(&file)).map_err(|e| format!("{file}: {e}"))?;
            tests.add(&file, &text, lang);
        }
    }
    Ok(gone(tiers, &tests))
}

/// What a reason can name: the QML files and the functions of the tree.
#[derive(Default)]
struct Tests {
    files: BTreeSet<String>,
    functions: BTreeSet<String>,
}

impl Tests {
    fn add(&mut self, file: &str, text: &str, lang: Lang) {
        self.files.insert(stem_of(file));
        let code = tokens(text, lang);
        for pair in code.windows(2) {
            if matches!(pair[0].text.as_str(), "fn" | "function") {
                self.functions.insert(pair[1].text.clone());
            }
        }
    }

    fn holds(&self, name: &str) -> bool {
        if name.starts_with("tst_") {
            self.files.contains(name)
        } else {
            self.functions.contains(name)
        }
    }
}

fn gone(tiers: &Tiers, tests: &Tests) -> Vec<String> {
    let mut out = Vec::new();
    for (line, why) in tiers.reasons() {
        let named: BTreeSet<&str> = why
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .filter(|word| is_a_tests(word))
            .collect();
        for name in named.into_iter().filter(|name| !tests.holds(name)) {
            out.push(format!(
                "{FILE}: the reason of {line:?} names `{name}`, which crates/ does not hold — a \
                 renamed or dropped test: name the one that holds the claim, or give the line back \
                 to the gate before a merge"
            ));
        }
    }
    out
}

/// Whether a word of a reason is a test's name, by its shape.
fn is_a_tests(word: &str) -> bool {
    word.starts_with("tst_")
        || word.starts_with("test_")
        || word.split('_').filter(|part| !part.is_empty()).count() >= 4
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names a row of this reason gives that a tree of one QML test
    /// file and one Rust one does not hold.
    fn missing(why: &str) -> Vec<String> {
        let mut tests = Tests::default();
        tests.add(
            "crates/platitude-app/tests/qml/tst_foldrow.qml",
            "TestCase {\n    function test_folds() {\n    }\n    // function test_taken_out() {}\n}\n",
            Lang::Qml,
        );
        tests.add(
            "crates/platitude-core/src/fold.rs",
            "#[test]\nfn a_fold_keeps_its_row() {\n    said(\"fn a_word_in_a_string() {\");\n}\n",
            Lang::Rust,
        );
        let table = format!("whole\tnav-fold 2 --preset nested\t-\theld: {why}\n");
        let said = gone(&Tiers::parse(&table), &tests);
        assert!(
            said.iter()
                .all(|said| said.contains("nav-fold 2 --preset nested")),
            "{said:?}"
        );
        said
    }

    #[test]
    fn a_name_the_tree_holds_is_no_complaint() {
        for why in [
            "tst_foldrow test_folds",
            "the fold is tst_foldrow.qml's (test_folds), the row a_fold_keeps_its_row's",
            "core's a_fold_keeps_its_row.",
        ] {
            assert_eq!(missing(why), Vec::<String>::new(), "{why}");
        }
    }

    #[test]
    fn a_name_the_tree_does_not_hold_is_named_with_its_row() {
        for (why, name) in [
            ("test_that_went_away holds it", "test_that_went_away"),
            ("test_taken_out", "test_taken_out"),
            ("tst_foldrows.qml", "tst_foldrows"),
            ("the fold (a_fold_kept_its_row)", "a_fold_kept_its_row"),
            ("a_word_in_a_string", "a_word_in_a_string"),
        ] {
            let said = missing(why);
            assert!(said.len() == 1 && said[0].contains(name), "{why}: {said:?}");
        }
    }

    #[test]
    fn what_is_no_test_s_name_is_left_alone() {
        for why in [
            "sat= and held_at= of line_endings",
            "session_integration::shown_hidden asserts it",
            "push_default_integration",
        ] {
            assert_eq!(missing(why), Vec::<String>::new(), "{why}");
        }
    }
}
