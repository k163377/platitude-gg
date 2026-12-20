//! How wide a QML line may be (.claude/rules/structure.md §QML 整理):
//! [`MOST`] characters — counted as characters, not as bytes — in a
//! comment as in code. The scripts the QML imports are held to it with the
//! QML. Rust is no part of it: rustfmt sets the width of its code.
//!
//! One shape is let past ([`one_sentence`]): the line whose whole work is
//! one `qsTr`'s sentence. The sentence stands whole in one literal, where a
//! search for its words finds it, so nothing would bring the line under but
//! a break inside them. Any other long literal stands beside something to
//! break at, or can be put in a name of its own.

use std::path::Path;

use crate::lex::{self, Lang};

/// Where the lines stand: the product's, the harness's, the tests' and the
/// scenes the presses run on.
const READ: &str = "crates";
const MOST: usize = 120;
/// Where a failing line sends its reader.
pub(super) const RULE: &str = ".claude/rules/structure.md §QML 整理";

/// One failure per line too wide, and how many files were read.
pub(super) fn check(root: &Path) -> Result<(Vec<String>, usize), String> {
    let mut files = Vec::new();
    let held =
        |name: &str| name.ends_with(".qml") || name.ends_with(".js") || name.ends_with(".mjs");
    super::source::collect_named(&root.join(READ), held, &mut files)?;
    files.sort();
    let mut failures = Vec::new();
    for path in &files {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        for (line, width) in too_wide(&text) {
            failures.push(format!(
                "{}:{line}: {width} characters, where a line holds {MOST} — refill the comment's \
                 paragraph, or break the code at an argument, an operator or a property ({RULE})",
                super::relative(root, path)
            ));
        }
    }
    Ok((failures, files.len()))
}

/// The lines of one file past [`MOST`], each with the characters it has.
fn too_wide(text: &str) -> Vec<(usize, usize)> {
    let (bare, _) = lex::blanked(text, Lang::Qml, true);
    text.lines()
        .zip(bare.lines())
        .enumerate()
        .filter_map(|(at, (line, bare))| {
            let width = line.chars().count();
            let held = width <= MOST || (bare.trim_end() == line.trim_end() && one_sentence(line));
            (!held).then_some((at + 1, width))
        })
        .collect()
}

/// Whether the line is one `qsTr` of one literal: before it at most what
/// hands the sentence on — `text:`, `return`, a `?` or a `:` — and after
/// it at most what closes the call.
fn one_sentence(line: &str) -> bool {
    let tokens = lex::tokens(line, Lang::Qml);
    let words: Vec<&str> = tokens.iter().map(|token| token.text.as_str()).collect();
    let Some(at) = words.iter().position(|word| *word == "qsTr") else {
        return false;
    };
    let handed_on = match &words[..at] {
        [] | ["?" | ":" | "return"] => true,
        [name @ .., ":"] => name.iter().all(|word| *word == "." || lex::is_name(word)),
        _ => false,
    };
    let one_literal = match &words[at + 1..] {
        ["(", literal, closers @ ..] => {
            literal.starts_with(['"', '\''])
                && closers.iter().all(|word| matches!(*word, ")" | "," | ";"))
        }
        _ => false,
    };
    handed_on && one_literal
}

#[cfg(test)]
mod tests {
    use super::{MOST, too_wide};

    /// `text` with the one `~` in it drawn out until the line has `width`
    /// characters.
    fn drawn_out(text: &str, width: usize) -> String {
        let rest = text.chars().count() - 1;
        text.replace('~', &"x".repeat(width - rest))
    }

    fn named(text: &str, width: usize) -> Vec<usize> {
        too_wide(&drawn_out(text, width))
            .into_iter()
            .map(|(_, width)| width)
            .collect()
    }

    #[test]
    fn a_line_past_the_width_is_named_where_it_stands() {
        for text in [
            "    /// ~ what the row says",
            "    readonly property string said: one.~ + two",
            "    compare(box.text, \"~\")",
            "    compare(box.text, \"~\", \"the box keeps its words\")",
        ] {
            assert_eq!(named(text, MOST), [], "{text}");
            assert_eq!(named(text, MOST + 1), [MOST + 1], "{text}");
        }
        let wide = drawn_out("// ~", MOST + 1);
        assert_eq!(too_wide(&format!("Item {{\n{wide}\n}}\n")), [(2, MOST + 1)]);
    }

    #[test]
    fn a_character_of_several_bytes_counts_once() {
        let dashes = format!("// {}", "—".repeat(MOST - 3));
        assert_eq!(too_wide(&dashes), []);
        assert_eq!(too_wide(&format!("{dashes}—")), [(1, MOST + 1)]);
    }

    #[test]
    fn a_line_of_one_sentence_alone_may_be_as_long_as_its_sentence() {
        for text in [
            "text: qsTr(\"~\")",
            "Accessible.description: qsTr(\"~\")",
            "    return qsTr(\"~\")",
            "    ? qsTr(\"~\",",
            "    : qsTr('~')",
            "    qsTr(\"~\"));",
        ] {
            assert_eq!(named(text, 2 * MOST), [], "{text}");
        }
    }

    #[test]
    fn a_sentence_beside_something_to_break_at_is_held() {
        for text in [
            "text: there ? qsTr(\"~\") : \"\"",
            "    return there ? qsTr(\"~\")",
            "text: qsTr(\"~\").arg(name)",
            "text: qsTr(\"~\") // what the row says",
            "text: qsTr(\"of\") + qsTr(\"~\")",
            "text: \"~\"",
            "// text: qsTr(\"~\")",
        ] {
            assert_eq!(named(text, MOST + 1), [MOST + 1], "{text}");
        }
    }
}
