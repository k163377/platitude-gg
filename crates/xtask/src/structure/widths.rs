//! How wide a QML line may be (.claude/rules/structure.md §QML 整理):
//! [`MOST`] characters — counted as characters, not as bytes — in a
//! comment as in code. The scripts the QML imports are held to it with the
//! QML. Rust is no part of it: rustfmt sets the width of its code.
//!
//! A line that was already past it when the count went in stands until its
//! paragraph or its statement is touched: [`PINS`] holds its file to the
//! number of such lines it had. The pin counts the lines and does not know
//! them, so one refilled makes room for another written past the width.
//!
//! One shape is let past and not counted ([`one_sentence`]): the line whose
//! whole work is one `qsTr`'s sentence. The sentence stands whole in one
//! literal, where a search for its words finds it, so nothing would bring
//! the line under but a break inside them. Any other long literal stands
//! beside something to break at, or can be put in a name of its own.

use std::collections::BTreeMap;
use std::path::Path;

use super::ratchet::Ratchet;
use crate::lex::{self, Lang};

/// Where the lines stand: the product's, the harness's, the tests' and the
/// scenes the presses run on.
const READ: &str = "crates";
const MOST: usize = 120;
/// Where a file that already had lines past [`MOST`] is pinned.
const PINS: Ratchet = Ratchet {
    file: "crates/xtask/width-baseline.txt",
    header: "\
# Baseline for `cargo xtask structure` — the QML files, and the scripts the
# QML imports, that already had lines past the width of
# .claude/rules/structure.md §QML 整理 when the count went in.
#
# Each line pins one file at the number of such lines it had: `cargo xtask
# structure` fails if it has more, and rewrites the number downwards when
# some are refilled. A line is refilled when its paragraph or its statement
# is touched, and not in a sweep. A file with none left leaves the list on
# the next run. Raising a number is the thing this file exists to stop, and
# a file that is not on the list has no line past the width.
#
# <lines past the width> <path from the workspace root>
",
};
/// Where a failing line sends its reader.
pub(super) const RULE: &str = ".claude/rules/structure.md §QML 整理";

/// One failure per file with more lines past [`MOST`] than it is pinned at,
/// and how many files were read.
pub(super) fn check(root: &Path) -> Result<(Vec<String>, usize), String> {
    let mut files = Vec::new();
    let held =
        |name: &str| name.ends_with(".qml") || name.ends_with(".js") || name.ends_with(".mjs");
    super::source::collect_named(&root.join(READ), held, &mut files)?;
    let mut found = BTreeMap::new();
    for path in &files {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let lines = too_wide(&text);
        if !lines.is_empty() {
            found.insert(super::relative(root, path), lines);
        }
    }
    let counts = found
        .iter()
        .map(|(file, lines)| (file.clone(), lines.len()))
        .collect();
    let failures = PINS
        .hold(root, &counts)?
        .refused
        .into_iter()
        .map(|(file, pin)| refusal(&file, &found[&file], pin))
        .collect();
    Ok((failures, files.len()))
}

/// What is said of a file with `lines` past [`MOST`], more than its `pin`:
/// each of them, as the count cannot tell the new from the old.
fn refusal(file: &str, lines: &[(usize, usize)], pin: Option<usize>) -> String {
    let pinned = match pin {
        Some(was) => format!("where it is pinned at {was}"),
        None => String::from("where it may have none"),
    };
    let each: Vec<String> = lines
        .iter()
        .map(|(line, width)| format!("{line} ({width})"))
        .collect();
    format!(
        "{file}: {} past the {MOST} characters a line holds, {pinned} — line {}: refill the \
         comment's paragraph, or break the code at an argument, an operator or a property \
         ({RULE})",
        lines.len(),
        each.join(", "),
    )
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
    use super::{MOST, PINS, check, too_wide};
    use crate::yard::Yard;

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

    /// What the check says of a tree with one file of `wide` lines past the
    /// width, and the pins it leaves it with — `pinned` at first.
    fn asked(wide: usize, pinned: Option<usize>) -> (Vec<String>, String) {
        let yard = Yard::new("widths");
        let ui = yard.join("crates/a/ui");
        std::fs::create_dir_all(&ui).unwrap();
        let line = drawn_out("// ~\n", MOST + 2);
        std::fs::write(ui.join("Pane.qml"), line.repeat(wide) + "Item {}\n").unwrap();
        let pins = yard.join(PINS.file);
        std::fs::create_dir_all(pins.parent().unwrap()).unwrap();
        let pin = pinned.map(|count| format!("{count} crates/a/ui/Pane.qml\n"));
        std::fs::write(&pins, pin.unwrap_or_default()).unwrap();
        let (failures, read) = check(&yard).unwrap();
        assert_eq!(read, 1);
        let left = std::fs::read_to_string(&pins).unwrap();
        let left = left.lines().filter(|line| !line.starts_with('#'));
        (failures, left.collect())
    }

    #[test]
    fn a_file_keeps_the_wide_lines_it_is_pinned_at_and_gets_no_more() {
        assert_eq!(asked(2, Some(2)).0, [""; 0]);
        let (failures, left) = asked(3, Some(2));
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(failures[0].contains("Pane.qml"), "{failures:?}");
        assert_eq!(left, "2 crates/a/ui/Pane.qml");
    }

    #[test]
    fn a_wide_line_refilled_takes_the_pin_down() {
        assert_eq!(asked(1, Some(2)).1, "1 crates/a/ui/Pane.qml");
        assert_eq!(asked(0, Some(2)).1, "");
    }

    #[test]
    fn a_file_with_no_pin_holds_no_wide_line() {
        let (failures, left) = asked(1, None);
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert_eq!(left, "");
    }
}
