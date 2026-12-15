//! What a runner's log says of each file.

use std::collections::HashMap;
use std::path::Path;

use super::files::case_names;
use super::thrown;
use super::whose::file_name;

/// The log a runner left at `path`, empty where it left none. It is in no
/// one encoding: a failure's words are UTF-8, the two values of a `compare`
/// Latin-1 (`QuickTestResult`, v6.12.1), and what Qt logged is in the
/// machine's 8-bit code page (`qPrintable`). So the bytes that are no UTF-8
/// are replaced: one such letter would have a strict read answer as if
/// nothing were written.
pub(super) fn read_log(path: &Path) -> String {
    String::from_utf8_lossy(&std::fs::read(path).unwrap_or_default()).into_owned()
}

/// The cases the log does not answer for, as the words a red run comes
/// back with.
pub(super) fn short_of(root: &Path, tests: &[String], text: &str) -> Result<(), String> {
    let missing: Vec<String> = tests
        .iter()
        .flat_map(|test| unfinished_in(text, test, root))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} case(s) the run never finished: {}",
        missing.len(),
        missing.join(" / ")
    ))
}

/// What a log says of one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Came {
    /// Every case it declares finished, and none failed.
    Green,
    /// The first line that says why not.
    Red(String),
    /// The log never names it.
    Unmentioned,
    /// No process was started for this file.
    NotRun,
}

impl Came {
    pub(super) fn said(&self) -> String {
        match self {
            Came::Green => "green".to_string(),
            Came::Red(why) => format!("red    {why}"),
            Came::Unmentioned => "never named in the log".to_string(),
            Came::NotRun => "not run".to_string(),
        }
    }
}

/// What `text` — one runner's log — says of each of `tests`, in the order
/// the log first names them; the files it never names follow, in their
/// own order. A file is named by its cases (`case_names`) and, for a file
/// that did not compile, by its stem (`tst_x::compile()`). The cases are
/// told apart by name, which no two files share
/// (`no_two_files_declare_one_case`).
pub(super) fn outcomes(root: &Path, tests: &[String], text: &str) -> Vec<(String, Came)> {
    let mut whose: HashMap<String, usize> = HashMap::new();
    let mut cases: Vec<Vec<String>> = Vec::new();
    for (at, test) in tests.iter().enumerate() {
        let declared = case_names(&root.join(test));
        for case in &declared {
            whose.insert(case.clone(), at);
        }
        if let Some(stem) = Path::new(test).file_stem() {
            whose.insert(stem.to_string_lossy().into_owned(), at);
        }
        cases.push(declared);
    }
    let mut first: Vec<Option<usize>> = vec![None; tests.len()];
    let mut failed: Vec<Option<&str>> = vec![None; tests.len()];
    let mut finished: Vec<&str> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let Some((case, function)) = spoken_for(line) else {
            continue;
        };
        let Some(&at) = whose.get(case) else {
            continue;
        };
        first[at].get_or_insert(n);
        // A loop QML said under a case is that case's red ([`super::runner`]), and so are a menu row with no part
        // and a throw.
        if line.starts_with("FAIL!")
            || crate::verify::loops::refused(line).is_some()
            || crate::verify::gaps::in_line(line).is_some()
            || thrown::refused(line, Some(&file_name(&tests[at]))).is_some()
        {
            failed[at].get_or_insert(line);
        }
        if function.starts_with("cleanupTestCase(") {
            finished.push(case);
        }
    }
    let mut said: Vec<(usize, String, Came)> = tests
        .iter()
        .enumerate()
        .map(|(at, test)| {
            let came = match (first[at], failed[at]) {
                (None, _) => Came::Unmentioned,
                (Some(_), Some(line)) => Came::Red(line.to_string()),
                (Some(_), None) => match cases[at].iter().find(|c| !finished.contains(&c.as_str()))
                {
                    Some(case) => Came::Red(format!("{case} never finished")),
                    None => Came::Green,
                },
            };
            (first[at].unwrap_or(usize::MAX), test.clone(), came)
        })
        .collect();
    said.sort_by_key(|(at, _, _)| *at);
    said.into_iter()
        .map(|(_, test, came)| (test, came))
        .collect()
}

/// The case and the function a QtTest log line speaks for:
/// `<TAG> : qmltestrunner::<case>::<function>`.
pub(super) fn spoken_for(line: &str) -> Option<(&str, &str)> {
    let (tag, rest) = line.split_once(" : qmltestrunner::")?;
    if tag.is_empty()
        || !tag
            .trim_end()
            .chars()
            .all(|c| c.is_ascii_uppercase() || c == '!')
    {
        return None;
    }
    rest.split_once("::")
}

/// The cases of `test` the log does not hold finished, named. Every
/// `TestCase` a file declares is owed (a file may declare several), and
/// finished means its `cleanupTestCase` is logged: QtTest logs one pass or
/// fail, so an `initTestCase` alone is a process that went down inside the
/// case. A `skip()` is logged and closed like any other, so an absent case
/// is always a run that fell short.
fn unfinished_in(text: &str, test: &str, root: &Path) -> Vec<String> {
    let cases = case_names(&root.join(test));
    if cases.is_empty() {
        return vec![format!("{test} (no TestCase this could name)")];
    }
    cases
        .into_iter()
        .filter(|case| !text.contains(&format!("qmltestrunner::{case}::cleanupTestCase(")))
        .map(|case| format!("{test} :: {case}"))
        .collect()
}

#[cfg(test)]
mod tests;
