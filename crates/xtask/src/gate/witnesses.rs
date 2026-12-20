//! The tests the tier table's reasons name, held against the tree: a
//! `held:` row's line waits for the whole gate because a cheaper test holds
//! its claim ([`tiers`](super::tiers)), and with that test renamed, moved or
//! gone the claim has no witness before a merge while the row reads as it
//! did.
//!
//! A name is taken for a test's where its shape parts it from the rest a
//! reason names — a key of a run's line, a property, a module: `tst_x`, the
//! file of QML tests, with `.qml` or without; `test_x`; and a name of four
//! words or more joined by `_`, as the Rust tests are named. Every reason is
//! read, whatever its kind.
//!
//! A test is held where the reason puts it: under the modules spelled in
//! front of it (`a::b::tests::the_test`), and a `test_x` in one of the
//! `tst_` files the reason names. Behind a `tests` module a name of any
//! shape is read (`a::tests::b`), and held as a test standing there or as
//! the module the path ends on.
//!
//! `cargo xtask verbs` asks it of the tree; the tests here stand their own.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::graph::{collect, stem_of};
use super::tiers::{FILE, Tiers};
use crate::lex::{Lang, tokens};

/// One line per test a reason names that the tree at `root` does not hold
/// there.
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
    /// Each function's name, against where the tree has one by it: its
    /// file's path and the inline modules it stands in, joined by `::`.
    functions: BTreeMap<String, BTreeSet<String>>,
}

impl Tests {
    fn add(&mut self, file: &str, text: &str, lang: Lang) {
        self.files.insert(stem_of(file));
        let mut at = module_path(file);
        // The inline modules open here, each by the braces open around it.
        let mut inline: Vec<usize> = Vec::new();
        let mut open = 0;
        let code = tokens(text, lang);
        for (i, token) in code.iter().enumerate() {
            let name = code.get(i + 1).map_or("", |next| next.text.as_str());
            match token.text.as_str() {
                "fn" | "function" => {
                    let stands = self.functions.entry(name.to_string()).or_default();
                    stands.insert(at.join("::"));
                }
                "mod" if code.get(i + 2).is_some_and(|after| after.text == "{") => {
                    at.push(name.to_string());
                    inline.push(open);
                }
                "{" => open += 1,
                "}" => {
                    open = open.saturating_sub(1);
                    if inline.last() == Some(&open) {
                        inline.pop();
                        at.pop();
                    }
                }
                _ => {}
            }
        }
    }

    /// Where the tree has a function by `name`.
    fn stands(&self, name: &str) -> impl Iterator<Item = &str> {
        self.functions
            .get(name)
            .into_iter()
            .flatten()
            .map(String::as_str)
    }

    /// Whether a function of the tree stands in the module `path` names, or
    /// in one under it.
    fn holds_module(&self, path: &str) -> bool {
        let path = format!("::{path}::");
        self.functions
            .values()
            .flatten()
            .any(|module| format!("::{module}::").contains(&path))
    }
}

/// The modules a file's path stands for, from the top of the tree: a
/// `mod.rs` is its directory's.
fn module_path(file: &str) -> Vec<String> {
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let stem = stem.strip_suffix("/mod").unwrap_or(stem);
    stem.split('/').map(str::to_string).collect()
}

/// What joins a path's segments once [`spelled`] has read a reason: no
/// reason holds one, so a `:` of the reason's own parts two words.
const JOINT: char = '\0';

/// The names a reason spells, each behind the modules `::` puts in front
/// of it.
fn spelled(why: &str) -> BTreeSet<Vec<String>> {
    why.replace("::", &JOINT.to_string())
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != JOINT)
        .map(|word| word.trim_matches(JOINT).split(JOINT))
        .map(|path| path.map(str::to_string).collect())
        .collect()
}

fn gone(tiers: &Tiers, tests: &Tests) -> Vec<String> {
    let mut out = Vec::new();
    for (line, why) in tiers.reasons() {
        let spelled = spelled(why);
        let files: Vec<&str> = spelled
            .iter()
            .filter_map(|path| path.last())
            .map(String::as_str)
            .filter(|name| name.starts_with("tst_"))
            .collect();
        for path in &spelled {
            let Some(what) = amiss(path, &files, tests) else {
                continue;
            };
            out.push(format!("{FILE}: the reason of {line:?} names {what}"));
        }
    }
    out
}

/// What is wrong with one name of a reason that names the QML `files`, when
/// something is.
fn amiss(path: &[String], files: &[&str], tests: &Tests) -> Option<String> {
    let (name, modules) = path.split_last()?;
    let spelled = path.join("::");
    if name.starts_with("tst_") {
        return (!tests.files.contains(name)).then(|| absent(name));
    }
    if !is_a_tests(name) {
        let through_tests = !modules.is_empty() && path.iter().any(|segment| segment == "tests");
        if !through_tests || tests.holds_module(&spelled) {
            return None;
        }
    }
    let stands: Vec<&str> = tests.stands(name).collect();
    if stands.is_empty() {
        return Some(absent(&spelled));
    }
    let there = |module: &&str| match modules {
        [] if name.starts_with("test_") && !files.is_empty() => {
            files.iter().any(|file| ends_on(module, file))
        }
        [] => true,
        modules => ends_on(module, &modules.join("::")),
    };
    if stands.iter().any(there) {
        return None;
    }
    Some(format!(
        "`{spelled}` where no such test stands — it stands in {}: name it there",
        stands.join(", ")
    ))
}

fn absent(name: &str) -> String {
    format!(
        "`{name}`, which crates/ does not hold — a renamed or dropped test: name the one that \
         holds the claim, or give the line back to the gate before a merge"
    )
}

/// Whether `module`'s path ends on `path`.
fn ends_on(module: &str, path: &str) -> bool {
    format!("::{module}").ends_with(&format!("::{path}"))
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

    /// The names a row of this reason gives that a tree of two QML test
    /// files and one Rust one does not hold where the reason says.
    fn missing(why: &str) -> Vec<String> {
        let mut tests = Tests::default();
        for (name, function) in [
            ("tst_foldrow", "test_folds"),
            ("tst_foldhead", "test_heads"),
        ] {
            tests.add(
                &format!("crates/platitude-app/tests/qml/{name}.qml"),
                &format!(
                    "TestCase {{\n    function {function}() {{\n    }}\n    \
                     // function test_taken_out() {{}}\n}}\n"
                ),
                Lang::Qml,
            );
        }
        tests.add(
            "crates/platitude-core/src/rows/fold.rs",
            "fn laid() {}\n#[cfg(test)]\nmod tests {\n    #[test]\n    \
             fn a_fold_keeps_its_row() {\n        said(\"fn a_word_in_a_string() {\");\n    }\n    \
             #[test]\n    fn keeps_rows() {}\n    \
             mod deep {\n        #[test]\n        fn a_fold_in_a_fold_is_laid_in() {}\n    }\n}\n\
             #[test]\nfn a_fold_after_the_module_is_the_files() {}\n",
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
    fn a_test_named_where_it_stands_is_no_complaint() {
        for why in [
            "core's rows::fold::tests::a_fold_keeps_its_row: the fold",
            "tests::a_fold_keeps_its_row",
            "(fold::tests::deep::a_fold_in_a_fold_is_laid_in)",
            "rows::fold::a_fold_after_the_module_is_the_files",
            "rows::fold::tests' (a_fold_keeps_its_row)",
            "fold::tests::deep holds it",
            "core's rows::fold::tests::keeps_rows",
            "tests::keeps_rows",
            "tst_foldhead test_heads over tst_foldrow.qml test_folds",
        ] {
            assert_eq!(missing(why), Vec::<String>::new(), "{why}");
        }
    }

    /// A test that moved keeps its name, so the path in front of it is what
    /// says the row was left behind.
    #[test]
    fn a_test_named_where_it_does_not_stand_is_a_complaint() {
        for (why, path) in [
            (
                "core's lines::fold::tests::a_fold_keeps_its_row",
                "lines::fold::tests::a_fold_keeps_its_row",
            ),
            (
                "fold::a_fold_keeps_its_row, in the file itself",
                "fold::a_fold_keeps_its_row",
            ),
            (
                "fold::tests::a_fold_after_the_module_is_the_files",
                "fold::tests::a_fold_after_the_module_is_the_files",
            ),
            ("fold::tests::lines' (laid)", "fold::tests::lines"),
            (
                "core's lines::fold::tests::keeps_rows",
                "lines::fold::tests::keeps_rows",
            ),
            (
                "fold::tests::deep::keeps_rows",
                "fold::tests::deep::keeps_rows",
            ),
            ("tst_foldhead.qml test_folds", "test_folds"),
        ] {
            let said = missing(why);
            assert!(said.len() == 1 && said[0].contains(path), "{why}: {said:?}");
        }
    }

    #[test]
    fn what_is_no_test_s_name_is_left_alone() {
        for why in [
            "sat= and held_at= of line_endings",
            "session_integration::shown_hidden asserts it",
            "push_default_integration",
            "fold::skip_is_free, read at 3::7: and sort:a:b",
        ] {
            assert_eq!(missing(why), Vec::<String>::new(), "{why}");
        }
    }
}
