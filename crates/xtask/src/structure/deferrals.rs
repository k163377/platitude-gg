//! No QML function is put off a turn by `Qt.callLater` itself
//! (.claude/rules-refs/app-ui.md「一手遅らせる呼び出し」): a tab's page is
//! taken down with its calls still queued, and a function queued bare runs
//! on the cleared page, where the next QML function it calls is "not a
//! function" (`TurnLater.qml`'s head). The product and the harness ask a
//! `TurnLater`, whose answer is a signal and goes with the page.
//!
//! Read is what each `Qt.callLater(…)` is handed: the name its first
//! argument ends on, or, for a closure, every name it calls. Such a name is
//! a QML function where its file declares a `function` of it, and where its
//! file declares neither that nor a `signal` while another QML file
//! declares the `function` — a part's, reached through its id. Any other
//! name is a signal or a C++ method, which may be handed over as it is.
//!
//! Read as tokens, comments and string literals taken out first. A function
//! put in a variable first is not seen through.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::lex::{self, Lang, Token};

/// The QML read: the product's and the harness's.
const READ: [&str; 2] = [
    "crates/platitude-app/src/ui",
    "crates/platitude-app/src/auto",
];
/// The files that may put a QML function off bare, with the function: a
/// singleton, which no page takes down, reaching a part that takes itself
/// off the singleton at its destruction. One that does so no more is a
/// failure: an excuse outliving its call would excuse the next.
const EXCUSED: [(&str, &str); 1] = [("crates/platitude-app/src/ui/input/MiddleHand.qml", "stop")];
/// Where a failing line sends its reader.
pub(super) const RULE: &str = ".claude/rules-refs/app-ui.md「一手遅らせる呼び出し」";

/// One QML file: its path from the workspace root, and its code.
struct Source {
    path: String,
    tokens: Vec<Token>,
}

/// One QML function handed to `Qt.callLater`.
#[derive(Debug, PartialEq, Eq)]
struct Bare {
    path: String,
    line: usize,
    name: String,
    /// The file that declares it.
    declared: String,
}

/// One failure per QML function put off bare and per excuse nothing uses,
/// and how many QML files were read.
pub(super) fn check(root: &Path) -> Result<(Vec<String>, usize), String> {
    let mut sources = Vec::new();
    for dir in READ {
        let mut paths = Vec::new();
        super::collect(&root.join(dir), &mut paths)?;
        paths.sort();
        paths.retain(|path| path.extension().is_some_and(|e| e == "qml"));
        for path in paths {
            let text =
                std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            sources.push(Source {
                path: super::relative(root, &path),
                tokens: lex::tokens(&text, Lang::Qml),
            });
        }
    }
    let mut used = BTreeSet::new();
    let mut failures = Vec::new();
    for found in put_off_bare(&sources) {
        let excuse = (found.path.as_str(), found.name.as_str());
        if let Some(row) = EXCUSED.iter().position(|row| *row == excuse) {
            used.insert(row);
            continue;
        }
        failures.push(format!(
            "{}:{}: hands `Qt.callLater` the QML function `{}`, which {} declares — a page taken \
             down with the call queued runs it all the same, on cleared contexts: ask a \
             `TurnLater`, or, where the call carries arguments of its own, hand over a closure \
             that only emits a signal of its owner ({RULE})",
            found.path, found.line, found.name, found.declared
        ));
    }
    for (row, (path, name)) in EXCUSED.iter().enumerate() {
        if !used.contains(&row) {
            failures.push(format!(
                "{path}: excused for putting `{name}` off by `Qt.callLater`, and does so no more \
                 — take its row off `structure::deferrals::EXCUSED`"
            ));
        }
    }
    Ok((failures, sources.len()))
}

/// Every QML function of `sources` handed to `Qt.callLater` in them, in
/// order.
fn put_off_bare(sources: &[Source]) -> Vec<Bare> {
    let mut functions: BTreeMap<&str, &str> = BTreeMap::new();
    for source in sources {
        for name in declared(&source.tokens, "function") {
            functions.entry(name).or_insert(&source.path);
        }
    }
    let mut found = Vec::new();
    for source in sources {
        let own = declared(&source.tokens, "function");
        let signals = declared(&source.tokens, "signal");
        for at in 0..source.tokens.len() {
            if !opens_a_call_later(&source.tokens, at) {
                continue;
            }
            for (line, name) in reached(&source.tokens, at) {
                let declared = if own.contains(name) {
                    source.path.as_str()
                } else if signals.contains(name) {
                    continue;
                } else if let Some(path) = functions.get(name) {
                    path
                } else {
                    continue;
                };
                found.push(Bare {
                    path: source.path.clone(),
                    line,
                    name: name.to_string(),
                    declared: declared.to_string(),
                });
            }
        }
    }
    found
}

/// The names the file declares by `keyword` (`function <name>`,
/// `signal <name>`).
fn declared<'a>(tokens: &'a [Token], keyword: &str) -> BTreeSet<&'a str> {
    tokens
        .windows(2)
        .filter(|pair| pair[0].text == keyword && lex::is_name(&pair[1].text))
        .map(|pair| pair[1].text.as_str())
        .collect()
}

/// Whether the token at `at` is the parenthesis of a `Qt.callLater(`.
fn opens_a_call_later(tokens: &[Token], at: usize) -> bool {
    at >= 3
        && ["Qt", ".", "callLater", "("]
            .iter()
            .zip(&tokens[at - 3..=at])
            .all(|(word, token)| *word == token.text)
}

/// The names a call opened at `open` reaches through its first argument,
/// by line: the one it ends on, or every one a closure calls.
fn reached(tokens: &[Token], open: usize) -> Vec<(usize, &str)> {
    let argument = first_argument(tokens, open);
    let closure = argument
        .iter()
        .any(|token| token.text == "=>" || token.text == "function");
    if closure {
        return argument
            .windows(2)
            .filter(|pair| lex::is_name(&pair[0].text) && pair[1].text == "(")
            .map(|pair| (pair[0].line, pair[0].text.as_str()))
            .collect();
    }
    argument
        .last()
        .filter(|token| lex::is_name(&token.text))
        .map(|token| (token.line, token.text.as_str()))
        .into_iter()
        .collect()
}

/// What stands between the parenthesis at `open` and the comma or the
/// parenthesis that ends the call's first argument.
fn first_argument(tokens: &[Token], open: usize) -> &[Token] {
    let mut depth = 0usize;
    let mut end = open + 1;
    while let Some(token) = tokens.get(end) {
        match token.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" if depth == 0 => break,
            ")" | "]" | "}" => depth -= 1,
            "," if depth == 0 => break,
            _ => {}
        }
        end += 1;
    }
    &tokens[open + 1..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The functions put off bare in `files` (a name and its text each), as
    /// `(file, line, function, file that declares it)`.
    fn bare(files: &[(&str, &str)]) -> Vec<(String, usize, String, String)> {
        let sources: Vec<Source> = files
            .iter()
            .map(|(path, text)| Source {
                path: (*path).to_string(),
                tokens: lex::tokens(text, Lang::Qml),
            })
            .collect();
        put_off_bare(&sources)
            .into_iter()
            .map(|found| (found.path, found.line, found.name, found.declared))
            .collect()
    }

    fn one(line: usize, name: &str) -> Vec<(String, usize, String, String)> {
        vec![(
            "Pane.qml".to_string(),
            line,
            name.to_string(),
            "Pane.qml".to_string(),
        )]
    }

    #[test]
    fn a_function_of_the_file_is_found_however_it_is_handed() {
        for (handed, line) in [
            ("Qt.callLater(pane.settle)", 4),
            ("Qt.callLater(settle)", 4),
            ("Qt.callLater(\n            pane.settle\n        )", 5),
            ("Qt.callLater(pane.settle, [1, 2], \"settled\")", 4),
            ("Qt.callLater(() => pane.settle(1, 2))", 4),
            (
                "Qt.callLater(() => {\n            if (pane.up)\n                pane.settle()\n        })",
                6,
            ),
            ("Qt.callLater(function() { pane.settle() })", 4),
        ] {
            let text = format!(
                "Item {{\n    id: pane\n    function ask() {{\n        {handed}\n    }}\n    function settle() {{\n    }}\n}}\n"
            );
            assert_eq!(bare(&[("Pane.qml", &text)]), one(line, "settle"), "{text}");
        }
    }

    #[test]
    fn a_function_of_another_part_is_found_by_the_file_that_declares_it() {
        let pane = "Item {\n    Box { id: box }\n    onUpChanged: Qt.callLater(box.settle)\n}\n";
        let of_the_box = "Item {\n    function settle() {\n    }\n}\n";
        assert_eq!(
            bare(&[("Pane.qml", pane), ("Box.qml", of_the_box)]),
            [(
                "Pane.qml".to_string(),
                3,
                "settle".to_string(),
                "Box.qml".to_string()
            )]
        );
    }

    #[test]
    fn a_signal_a_cpp_method_and_a_closure_that_only_emits_pass() {
        let pane = "Item {\n    id: pane\n    signal settled(int at)\n    function ask(at) {\n\
                    \x20       Qt.callLater(pane.settled)\n\
                    \x20       Qt.callLater(() => pane.settled(at))\n\
                    \x20       Qt.callLater(field.forceActiveFocus)\n\
                    \x20       Qt.callLater(() => pane.tabs.follow(at))\n\
                    \x20       Qt.callLater(() => pane.waiting = false)\n\
                    \x20       // Qt.callLater(pane.ask)\n    }\n}\n";
        // Another part's function of the signal's name is not what this file hands over.
        let other = "Item {\n    function settled() {\n    }\n}\n";
        assert_eq!(bare(&[("Pane.qml", pane), ("Other.qml", other)]), []);
    }
}
