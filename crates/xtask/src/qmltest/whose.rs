//! Which test a line of a qmltest run speaks for (`Whose`): what an allowed
//! throw stands in (`verify::thrown::ALLOWED`).

use std::collections::HashMap;
use std::path::Path;

use super::files::case_names;
use super::log::spoken_for;

/// Which test a line of a run speaks for, by file name (`tst_navfacts.qml`):
/// what an allowed throw stands in (`verify::thrown::ALLOWED`). Every line
/// of a file's own process is that file's. In one process for every file
/// (`--together`), a line is the file's whose case it speaks for
/// ([`spoken_for`]); one said between two files' cases speaks for no case
/// (`UnknownTestFunc()`), and is the file whose case the log names next —
/// said while that file's items were built, where the allowed throws are
/// said. The file before says its own there too, as its items go, and the
/// log does not tell the two apart (Qt 6.12, Windows): a throw the last
/// file says as it closes is judged as the next one's, which a throw allowed
/// for the next one hides — each file in a process of its own, the daily
/// gate's run, judges it as its own. A line of stderr, which keeps no order
/// with the log (empty in such a run), and one after the last case — the
/// last file closing — are no file's.
pub(super) enum Whose {
    One(String),
    Cases(HashMap<String, String>),
}

impl Whose {
    /// Every case `tests` declare, each to its file's name.
    pub(super) fn cases(root: &Path, tests: &[String]) -> Whose {
        let mut cases = HashMap::new();
        for test in tests {
            for case in case_names(&root.join(test)) {
                cases.insert(case, file_name(test));
            }
        }
        Whose::Cases(cases)
    }

    /// The log's lines and then stderr's, each with its test.
    pub(super) fn of<'a>(
        &self,
        text: &'a str,
        err: &'a [String],
    ) -> Vec<(&'a str, Option<String>)> {
        let mut said: Vec<(&str, Option<String>)> = Vec::new();
        match self {
            Whose::One(test) => {
                said.extend(text.lines().map(|line| (line, Some(test.clone()))));
                said.extend(err.iter().map(|line| (line.as_str(), Some(test.clone()))));
            }
            Whose::Cases(cases) => {
                let mut waiting = 0;
                for line in text.lines() {
                    let test = spoken_for(line).and_then(|(case, _)| cases.get(case).cloned());
                    if test.is_some() {
                        for (_, before) in &mut said[waiting..] {
                            before.clone_from(&test);
                        }
                        waiting = said.len() + 1;
                    }
                    said.push((line, test));
                }
                said.extend(err.iter().map(|line| (line.as_str(), None)));
            }
        }
        said
    }
}

/// A test's file name: `crates/…/tst_navfacts.qml` is `tst_navfacts.qml`.
pub(super) fn file_name(test: &str) -> String {
    Path::new(test).file_name().map_or_else(
        || test.to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}
