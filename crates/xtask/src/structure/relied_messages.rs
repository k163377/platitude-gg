//! Which of the core's functions match git's words against a literal of
//! their own, counted by machine (.claude/rules-refs/core.md「書き込みの
//! 失敗の分類を足す・変える前に」): a message the product reads is written
//! in the table and named, so `cargo xtask relied-messages` holds every one of
//! them to git's releases. One written beside its classifier is held to
//! nothing.
//!
//! A function reads git's words where it names `said`, `stderr`,
//! `stderr_utf8` or `failure_message`; in one, a string literal — a
//! `format!` of one, or a const of the file's that holds one, alike — is a
//! message out of the table where it is handed to a matching method, stands
//! beside a `==` or a `!=` (itself, or the `Some(…)` around it), is part
//! of a pattern, or is in a list walked for the match. The code is read as
//! tokens (`crate::lex`), so a match the formatter wrapped reads as one
//! written on a line. The machine formats asked for are parsed where git's
//! words are not named, and the tests — each `#[cfg(test)]` item — are
//! passed over.
//!
//! A name is followed to a const of the file's and no further: a literal a
//! `let` names before the match, or one handed to a function that matches
//! with it, is not seen here. Keeping such a message in the table is left
//! to whoever writes it.
//!
//! A literal that is no word of git's in a function that also reads them
//! — a machine format's answer, a mark of the product's own — says so on a
//! line of its match, or in a comment right above the matches it covers:
//! `// not git's words: <what it is>`.

use std::collections::BTreeSet;
use std::ops::Range;
use std::path::Path;

use crate::lex::{Lang, Token, blanked, is_name, matching_close, tokens};

/// The crate whose Rust this covers.
const CORE: &str = "crates/platitude-core/src";
/// The table, as a path under [`CORE`].
const TABLE: &str = "relied_messages.rs";

/// What names git's words in a function.
const READS_GITS_WORDS: [&str; 4] = ["said", "stderr", "stderr_utf8", "failure_message"];

/// The methods a message is matched with, the words handed first: `str`'s
/// that look for them or compare, and the git command's that names a
/// refusal by them.
const MATCHING: [&str; 23] = [
    "contains",
    "starts_with",
    "ends_with",
    "strip_prefix",
    "strip_suffix",
    "find",
    "rfind",
    "split",
    "split_inclusive",
    "split_terminator",
    "split_once",
    "rsplit",
    "rsplit_terminator",
    "rsplit_once",
    "matches",
    "rmatches",
    "match_indices",
    "rmatch_indices",
    "trim_matches",
    "trim_start_matches",
    "trim_end_matches",
    "eq_ignore_ascii_case",
    "except_when_it_says",
];

/// The methods that walk a list, each of its members matched in turn.
const WALKING: [&str; 3] = ["iter", "into_iter", "contains"];

/// What may stand between words and what they are matched by: the
/// parentheses of the call, a reference, the `Some` or the list around
/// them, the `format!` they are written in, a byte string's `b`, a
/// const's `Self::`.
const AROUND: [&str; 10] = ["(", "&", "*", "Some", "[", "format", "!", "b", "Self", "::"];

/// One failure per literal matched against git's words outside the table,
/// and how many functions read git's words.
pub(super) fn check(root: &Path) -> Result<(Vec<String>, usize), String> {
    let core = root.join(CORE);
    let mut files = Vec::new();
    super::collect(&core, &mut files)?;
    files.sort();
    files.retain(|path| path.extension().is_some_and(|e| e == "rs"));
    let mut failures = Vec::new();
    let mut readers = 0;
    for path in &files {
        let shown = super::relative(&core, path);
        if shown == TABLE || is_test_file(&shown) {
            continue;
        }
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (lines, read) = strays(&text);
        readers += read;
        failures.extend(lines.into_iter().map(|number| {
            format!(
                "{CORE}/{shown}:{number}: matches git's words against a literal of its own — \
                 write them as a form in {CORE}/{TABLE} (a `Words` with its `- git:` source \
                 and `- witness:`, in a `Relied` beside the others that say the same) and name \
                 it, so `{}` holds it to git's releases \
                 (internal-docs/gitの扱い.md §git の文言に依存する判定), or mark a literal that is \
                 no word of git's `{}<what it is>`",
                crate::relied_messages::AUDIT.line(),
                NOT_GITS
            )
        }));
    }
    Ok((failures, readers))
}

/// One file's lines that match git's words against a literal, and how many
/// of its functions read git's words.
fn strays(text: &str) -> (Vec<usize>, usize) {
    let product: BTreeSet<usize> = outside_tests(text).iter().map(|(line, _)| *line).collect();
    let mut code = tokens(text, Lang::Rust);
    code.retain(|token| product.contains(&token.line));
    let held = held_consts(&code);
    let mut found = Vec::new();
    let mut readers = 0;
    for function in functions(&code) {
        let mut names = function.iter().map(|token| token.text.as_str());
        if names.any(|name| READS_GITS_WORDS.contains(&name)) {
            readers += 1;
            found.extend(matches_in(function, &held));
        }
    }
    let lines_of_code = code.iter().map(|token| token.line).collect();
    (unmarked(&found, text, &lines_of_code), readers)
}

/// Whether a file is test code from top to bottom: a module's `tests` —
/// `tests.rs`, or any file under a `tests/` directory
/// (rules-refs/structure.md「`mod tests` を専用ファイルへ出す時の置き場」) —
/// or the helpers several of them share (`testkit.rs`).
pub(super) fn is_test_file(shown: &str) -> bool {
    let mut parts = shown.split('/');
    let name = parts.next_back().unwrap_or(shown);
    name == "tests.rs" || name == "testkit.rs" || parts.any(|dir| dir == "tests")
}

/// The mark a literal that is no word of git's carries.
const NOT_GITS: &str = "// not git's words: ";

fn says_not_gits(raw: &str) -> bool {
    raw.split_once(NOT_GITS)
        .is_some_and(|(_, why)| !why.trim().is_empty())
}

/// One match against words of the file's own: the line its method or its
/// comparison stands on, and the line of the words.
struct Match {
    from: usize,
    words: usize,
}

/// The lines of the matches' words, without the matches a mark covers: one
/// on a line of the match covers that match, one in a comment right above
/// covers it and those that follow it with no other line of code between.
fn unmarked(found: &[Match], text: &str, lines_of_code: &BTreeSet<usize>) -> Vec<usize> {
    let raw: Vec<&str> = text.lines().collect();
    let marked = |line: usize| raw.get(line - 1).is_some_and(|raw| says_not_gits(raw));
    let mut under_a_mark: BTreeSet<usize> = BTreeSet::new();
    let mut lines = BTreeSet::new();
    for Match { from, words } in found {
        let above = from - 1;
        if under_a_mark.contains(from)
            || under_a_mark.contains(&above)
            || (above > 0 && !lines_of_code.contains(&above) && marked(above))
        {
            under_a_mark.extend(*from..=*words);
        } else if !(*from..=*words).any(marked) {
            lines.insert(*words);
        }
    }
    lines.into_iter().collect()
}

/// The functions of `code` that have a body, each from its `fn` to its
/// last brace, an inner one inside the one around it.
fn functions(code: &[Token]) -> Vec<&[Token]> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < code.len() {
        if let Some(end) = end_of_function(code, at) {
            found.push(&code[at..=end]);
            at = end;
        }
        at += 1;
    }
    found
}

/// The last brace of the function declared at `at`. A trait's declaration
/// ends at its `;`, with no body to read.
fn end_of_function(code: &[Token], at: usize) -> Option<usize> {
    let name = code.get(at + 1)?;
    if !is(code, at, &["fn"]) || !is_name(&name.text) {
        return None;
    }
    let open = next_of(code, at, &["{", ";"])?;
    if is(code, open, &[";"]) {
        return None;
    }
    matching_close(code, open, "{", "}")
}

/// Every match in one function against a literal or one of `held`.
fn matches_in(code: &[Token], held: &BTreeSet<&str>) -> Vec<Match> {
    let mut places = patterns(code);
    places.extend(walked_lists(code));
    (0..code.len())
        .filter(|at| is_text(&code[*at]) || held.contains(code[*at].text.as_str()))
        .filter_map(|at| {
            let from = matched_by(code, at)
                .or_else(|| places.iter().any(|place| place.contains(&at)).then_some(at))?;
            Some(Match {
                from: code[from].line,
                words: code[at].line,
            })
        })
        .collect()
}

/// What matches the words at `at` against a value: the method they are
/// handed to or the comparison they stand after — or the words themselves,
/// before a comparison or as a list walked where it stands.
fn matched_by(code: &[Token], at: usize) -> Option<usize> {
    let by = (0..at).rev().find(|k| !is(code, *k, &AROUND))?;
    let called = by > 0 && is(code, by - 1, &["."]) && is(code, by + 1, &["("]);
    if is(code, by, &["==", "!="]) || (called && is(code, by, &MATCHING)) {
        return Some(by);
    }
    // After a call, a macro or an index stands what is done with its
    // answer, not with the words it is given.
    let given = is_name(&code[by].text).then(|| by + 1 + usize::from(is(code, by + 1, &["!"])));
    (by + 1..at)
        .filter(|open| Some(*open) != given)
        .filter_map(|open| close_of(code, open))
        .chain([at])
        .any(|end| is(code, end + 1, &["==", "!="]) || walked_from(code, end + 1))
        .then_some(at)
}

/// Whether what ends right before `at` is walked by a method there.
fn walked_from(code: &[Token], at: usize) -> bool {
    is(code, at, &["."]) && is(code, at + 1, &WALKING)
}

/// The lists `code` writes out or names for a match: one walked where it
/// stands, and what a `for` goes over whose body matches with a member.
fn walked_lists(code: &[Token]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for at in 0..code.len() {
        if is(code, at, &["["]) {
            if let Some(close) = matching_close(code, at, "[", "]")
                && walked_from(code, close + 1)
            {
                found.push(at..close);
            }
        } else if is(code, at, &["for"])
            && let Some(of) = next_of(code, at + 1, &["in", "{", ";"])
            && is(code, of, &["in"])
            && let Some(open) = next_of(code, of, &["{"])
            && let Some(close) = matching_close(code, open, "{", "}")
        {
            let members = &code[at + 1..of];
            let matches = |k: usize| {
                is_name(&code[k].text)
                    && members.iter().any(|member| member.text == code[k].text)
                    && matched_by(code, k).is_some()
            };
            if (open..close).any(matches) {
                found.push(of..open);
            }
        }
    }
    found
}

/// The stretches of `code` that are patterns: an arm's up to its guard, a
/// `let`'s up to its `=`, and what a `matches!` holds after the value.
fn patterns(code: &[Token]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for at in 0..code.len() {
        match code[at].text.as_str() {
            "let" => found.extend(next_of(code, at + 1, &["=", ";"]).map(|end| at + 1..end)),
            "matches" if is(code, at + 1, &["!"]) => {
                if let Some(comma) = next_of(code, at + 3, &[","])
                    && let Some(end) = next_of(code, comma + 1, &["if", ")"])
                {
                    found.push(comma + 1..end);
                }
            }
            "match" => found.extend(arms(code, at)),
            _ => {}
        }
    }
    found
}

/// The pattern of each arm of the `match` at `at`.
fn arms(code: &[Token], at: usize) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut arm = next_of(code, at + 1, &["{"]).map(|open| open + 1);
    while let Some(from) = arm {
        let (Some(end), Some(arrow)) = (
            next_of(code, from, &["if", "=>"]),
            next_of(code, from, &["=>"]),
        ) else {
            break;
        };
        found.push(from..end);
        arm = if is(code, arrow + 1, &["{"]) {
            matching_close(code, arrow + 1, "{", "}")
        } else {
            next_of(code, arrow + 1, &[","])
        }
        .map(|end| end + 1);
    }
    found
}

/// Whether the token at `at` is one of `these`.
fn is(code: &[Token], at: usize, these: &[&str]) -> bool {
    code.get(at)
        .is_some_and(|token| these.contains(&token.text.as_str()))
}

/// The first of `stops` from `at` on at that depth: a group opened on the
/// way is stepped over, and the end of the one around ends the search.
fn next_of(code: &[Token], at: usize, stops: &[&str]) -> Option<usize> {
    let mut at = at;
    while let Some(token) = code.get(at) {
        let text = token.text.as_str();
        if stops.contains(&text) {
            return Some(at);
        }
        at = match text {
            "(" | "[" | "{" => close_of(code, at)?,
            ")" | "]" | "}" => return None,
            _ => at,
        } + 1;
    }
    None
}

/// What closes the group the token at `open` opens, if it opens one.
fn close_of(code: &[Token], open: usize) -> Option<usize> {
    let opened = code.get(open)?.text.as_str();
    let close = match opened {
        "(" => ")",
        "[" => "]",
        "{" => "}",
        _ => return None,
    };
    matching_close(code, open, opened, close)
}

/// Whether a token is a string literal.
fn is_text(token: &Token) -> bool {
    token.text.contains('"') && !token.text.starts_with('\'')
}

/// The file's consts of text — one `&str`, or a list of them — written
/// with a literal: a message kept beside its classifier rather than in the
/// table, once a function that reads git's words matches with one.
fn held_consts(code: &[Token]) -> BTreeSet<&str> {
    let mut held = BTreeSet::new();
    for at in 0..code.len() {
        if is(code, at, &["const", "static"])
            && is(code, at + 2, &[":"])
            && let Some(equals) = next_of(code, at + 3, &["="])
            && let Some(end) = next_of(code, equals, &[";"])
            && code[at + 3..equals].iter().any(|token| token.text == "str")
            && code[equals..end].iter().any(is_text)
        {
            held.insert(code[at + 1].text.as_str());
        }
    }
    held
}

/// The file's lines, numbered, without its `#[cfg(test)]` items: the item
/// the attribute is on — a `mod tests;` or a block to its closing brace —
/// and nothing after it, so the code below a test module declared at the
/// top is still read.
pub(super) fn outside_tests(text: &str) -> Vec<(usize, &str)> {
    let (code, _) = blanked(text, Lang::Rust, false);
    let mut kept = Vec::new();
    // The depth of the test item being passed over, and whether it opened.
    let mut passing: Option<(i64, bool)> = None;
    for (index, (line, code)) in text.lines().zip(code.lines()).enumerate() {
        let mut rest = code;
        if passing.is_none() {
            let Some(after) = code.trim_start().strip_prefix("#[cfg(test)]") else {
                kept.push((index + 1, line));
                continue;
            };
            rest = after;
        }
        let (depth, opened) = passing.get_or_insert((0, false));
        let item = without_attributes(rest);
        let opening = item.matches('{').count() as i64;
        *depth += opening - item.matches('}').count() as i64;
        *opened |= opening > 0;
        if (!*opened && item.trim_end().ends_with(';')) || (*opened && *depth <= 0) {
            passing = None;
        }
    }
    kept
}

/// `code` with the attributes it starts with cut off.
fn without_attributes(code: &str) -> &str {
    let mut rest = code.trim_start();
    while let Some(attribute) = rest.strip_prefix("#[") {
        let Some((_, after)) = attribute.split_once(']') else {
            return "";
        };
        rest = after.trim_start();
    }
    rest
}

#[cfg(test)]
mod tests {
    use super::{is_test_file, strays};

    #[test]
    fn a_test_file_is_known_by_its_name_or_a_tests_directory() {
        assert!(is_test_file("refs/tests.rs"));
        assert!(is_test_file("session/tests/state.rs"));
        assert!(is_test_file("graph/testkit.rs"));
        assert!(!is_test_file("session/state.rs"));
    }

    #[test]
    fn a_literal_matched_against_gits_words_is_found_and_a_named_message_is_not() {
        let text = "\
fn reads(said: &str) -> bool {
    said.contains(\"would be overwritten\") // a message out of the table
        || said.contains(crate::relied_messages::OVERWRITES_WORK)
}

fn parses(stdout: &str) -> Option<&str> {
    stdout.strip_prefix(\"worktree \")
}

fn sorts(why: &str, said: &str) -> u8 {
    match why {
        \"non-fast-forward\" => 1,
        crate::relied_messages::DELETION_PROHIBITED => 2,
        _ => 0,
    }
}

fn opens(said: &str, format: &str) -> u8 {
    let kind = match format {
        // not git's words: rev-parse's --show-object-format answer
        \"sha1\" => 1,
        \"sha256\" => 2,
        _ => 0,
    };
    if said.contains(\"x\") { // not git's words: the product's own mark
        return kind;
    }
    u8::from(said.contains(\"y\"))
}

trait Reads {
    fn told(&self, said: &str);
}

const GONE: [&str; 1] = [\"gitfile does not point\"];

fn kept_beside(stderr: &str) -> bool {
    GONE.iter().any(|words| stderr.contains(words))
}

#[cfg(test)]
#[path = \"tests.rs\"]
mod tests;

fn reads_its_answer(out: &GitOutput) -> bool {
    out.stderr_utf8().contains(\"not a git repository\")
}

fn names_the_ref(said: &str, name: &str) -> bool {
    said.contains(&format!(\"'{name}' not found\"))
}

#[cfg(test)]
fn for_the_tests(said: &str) -> bool {
    said.contains(\"passed over\")
}
";
        // `parses` names none of git's words, a trait's declaration has no
        // body, and a test item is passed over — the code after it is not.
        assert_eq!(strays(text), (vec![2, 12, 28, 38, 46, 50], 6));
    }

    #[test]
    fn a_literal_is_found_however_the_match_is_written() {
        let found = |body: &str| {
            strays(&format!(
                "const GONE: &str = \"gone\";\nfn reads(said: &str) -> bool {{\n{body}\n}}\n"
            ))
            .0
        };
        for (body, lines) in [
            ("said.contains(\n\"one\",\n)", vec![4]),
            ("said\n.starts_with(&format!(\n\"{name}: one\"\n))", vec![5]),
            ("said.eq_ignore_ascii_case(\"one\")", vec![3]),
            ("said == \"one\"", vec![3]),
            ("\"one\" != said", vec![3]),
            ("said.as_bytes() == b\"one\"", vec![3]),
            ("said.lines().next() == Some(\"one\")", vec![3]),
            ("Some(\"one\") == said.lines().next()", vec![3]),
            ("Some(GONE) != said.lines().next()", vec![3]),
            ("format!(\"'{}' one\", name) == said", vec![3]),
            ("said == GONE", vec![3]),
            ("said.contains(\nGONE,\n)", vec![4]),
            (
                "match said {\n\"one\"\n| \"two\" => true,\n_ => false,\n}",
                vec![4, 5],
            ),
            (
                "match said.lines().next() {\nSome(\"one\") => true,\n_ => false,\n}",
                vec![4],
            ),
            ("matches!(said, \"one\" | \"two\")", vec![3]),
            (
                "if let Some(\"one\") = said.lines().next() { true } else { false }",
                vec![3],
            ),
            (
                "[\"one\", \"two\"].iter().any(|words| said.contains(words))",
                vec![3],
            ),
            (
                "for words in [\n\"one\",\n\"two\",\n] {\nif said.contains(words) {}\n}",
                vec![4, 5],
            ),
        ] {
            assert_eq!(found(body), lines, "{body}");
        }
        for body in [
            "shown(said, \"one\")",
            "shown(\"one\") == said",
            "shown!(\"one\") == said",
            "kept[\"one\"] == said",
            "let kind = match kind {\nKind::One => \"one\",\n_ => \"two\",\n};\nsaid.is_empty()",
            "cmd.args([\"one\", \"two\"]);\nsaid.is_empty()",
            "for arg in [\"one\", \"two\"] {\ncmd.arg(arg);\n}\nsaid.is_empty()",
            // A `let`'s name is not followed to what it binds.
            "let name = \"one\";\nsaid == name",
            "tracing::debug!(said, \"one == two\");\nsaid.is_empty()",
            "said.contains(':')",
        ] {
            assert_eq!(found(body), Vec::<usize>::new(), "{body}");
        }
    }

    /// A mark stands over the whole of a match its formatter wrapped.
    #[test]
    fn a_mark_covers_a_match_to_its_last_line() {
        let text = "\
fn reads(said: &str) -> bool {
    // not git's words: the product's own mark
    said.contains(
        \"one\",
    ) || said.is_empty()
        || said.contains(
            \"two\", // not git's words: the product's own mark
        )
        || said.contains(
            \"three\",
        )
}
";
        assert_eq!(strays(text).0, vec![10]);
    }

    #[test]
    fn a_brace_in_a_test_s_text_hides_nothing_after_the_test() {
        let text = "\
#[cfg(test)]
mod tests {
    const OPENS: &str = \"\\
        { never closed
\";
}

fn reads(said: &str) -> bool {
    said.contains(\"one\")
}
";
        assert_eq!(strays(text), (vec![9], 1));
    }

    /// A name inside a literal or a comment, or inside a longer name, makes
    /// no reader of a function.
    #[test]
    fn a_function_reads_gits_words_only_where_its_code_names_them() {
        for (body, readers) in [
            ("let said = out.stderr_utf8();", 1),
            ("let a = \"said\"; // stderr", 0),
            ("let unsaid = 1;", 0),
        ] {
            let text = format!("fn reads<'b>(c: &'b str) {{\n{body}\nlet open = '{{';\n}}\n");
            assert_eq!(strays(&text), (Vec::new(), readers), "{body}");
        }
    }

    #[test]
    fn the_core_reads_no_message_of_its_own() {
        let (failures, readers) =
            super::check(&crate::tree::workspace_root()).expect("the core reads");
        assert!(readers > 0, "functions reading git's words are counted");
        assert_eq!(failures, Vec::<String>::new());
    }
}
