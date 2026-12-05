//! The words the page asks a door by, one list on each side of the bridge:
//! the tab spells every door it answers for by word in one `match`
//! (`repo_tab::holds::door_of`), and the QML asks by those words
//! (`doorWaits("<door>", …)`). A word the tab has no door for waits on
//! every write out (`RepoTab::door_waits_on`) — a door held for good while
//! anything runs, with nothing said —, and a word no QML asks by is a door
//! nothing reads. So the lists are held equal, and the QML asks by a
//! literal, whole — a word made at run time, a literal built on among them,
//! is read by nobody here. The one exception is a function that hands its
//! own parameter on, inside its own body (`RepoPage`'s
//! `doorWaits(door, name)`).
//!
//! Comments are taken out of the QML before it is read; the tab's words
//! are read off the arms of the one `match`.

use std::path::Path;

/// Where the tab spells its doors, and the function that does.
const DOORS: &str = "crates/platitude-app/src/models/repo_tab/holds.rs";
const SPELLER: &str = "fn door_of";
/// The QML that asks: the product's and the harness's.
const ASKERS: [&str; 2] = [
    "crates/platitude-app/src/ui",
    "crates/platitude-app/src/auto",
];
/// The question.
const ASK: &str = "doorWaits(";

/// One failure per word out of step, and how many QML files were read.
pub(super) fn check(root: &Path) -> Result<(Vec<String>, usize), String> {
    let path = root.join(DOORS);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{DOORS}: {e}"))?;
    let words = spelled(&text)?;
    let mut asked = Vec::new();
    let mut read = 0;
    for dir in ASKERS {
        let mut paths = Vec::new();
        super::collect(&root.join(dir), &mut paths)?;
        paths.sort();
        for path in paths
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e == "qml"))
        {
            let text =
                std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            read += 1;
            let file = super::relative(root, path);
            asked.extend(
                asks(&text)
                    .into_iter()
                    .map(|(line, word)| (file.clone(), line, word)),
            );
        }
    }
    Ok((out_of_step(&words, &asked), read))
}

/// The words the arms of `door_of`'s `match` spell, each `"<word>" =>`.
fn spelled(text: &str) -> Result<Vec<String>, String> {
    let start = text
        .find(SPELLER)
        .ok_or_else(|| format!("{DOORS}: no `{SPELLER}`"))?;
    let body = &text[start..];
    let end = body.find("\n}\n").unwrap_or(body.len());
    let words: Vec<String> = body[..end]
        .lines()
        .map(str::trim_start)
        .filter_map(|line| {
            let rest = line.strip_prefix('"')?;
            let (word, after) = rest.split_once('"')?;
            after
                .trim_start()
                .starts_with("=>")
                .then(|| word.to_string())
        })
        .collect();
    if words.is_empty() {
        return Err(format!("{DOORS}: `{SPELLER}` spells no word"));
    }
    Ok(words)
}

/// Every ask in one QML file, by line: `Some(word)` for a literal that is
/// the whole argument, `None` for anything else but the parameter a
/// forwarding `function doorWaits` hands on in its own body.
fn asks(text: &str) -> Vec<(usize, Option<String>)> {
    let bare: Vec<char> = super::without_comments_and_strings(text).chars().collect();
    let raw: Vec<char> = text.chars().collect();
    let needle: Vec<char> = ASK.chars().collect();
    let forwarded = forwarded_parameter(&bare);
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(hit) =
        (at..bare.len().saturating_sub(needle.len() - 1)).find(|&i| bare[i..].starts_with(&needle))
    {
        at = hit + needle.len();
        let line = 1 + bare[..hit].iter().filter(|&&c| c == '\n').count();
        let before: String = bare[..hit].iter().collect();
        if before.trim_end().ends_with("function") {
            continue;
        }
        let Some(first) = (at..bare.len()).find(|&i| !bare[i].is_whitespace()) else {
            break;
        };
        let word = if bare[first] == '"' {
            (first + 1..bare.len())
                .find(|&end| bare[end] == '"')
                .filter(|&end| {
                    // Whole: what follows the literal ends the argument.
                    (end + 1..bare.len())
                        .find(|&i| !bare[i].is_whitespace())
                        .is_some_and(|i| bare[i] == ',' || bare[i] == ')')
                })
                .map(|end| raw[first + 1..end].iter().collect::<String>())
        } else {
            let name: String = bare[first..]
                .iter()
                .take_while(|c| c.is_alphanumeric() || **c == '_')
                .collect();
            if forwarded
                .as_ref()
                .is_some_and(|(handed, body)| *handed == name && body.contains(&hit))
            {
                continue;
            }
            None
        };
        found.push((line, word));
    }
    found
}

/// The first parameter of a `function doorWaits(<name>, …)` the file
/// declares, which it hands on to the tab's, and where the function's body
/// runs in `bare` (by `char`).
fn forwarded_parameter(bare: &[char]) -> Option<(String, std::ops::Range<usize>)> {
    let declared: Vec<char> = "function doorWaits(".chars().collect();
    let at = (0..bare.len()).find(|&i| bare[i..].starts_with(&declared))? + declared.len();
    let name: String = bare[at..]
        .iter()
        .skip_while(|c| c.is_whitespace())
        .take_while(|c| c.is_alphanumeric() || **c == '_')
        .collect();
    let open = (at..bare.len()).find(|&i| bare[i] == '{')?;
    let mut depth = 0usize;
    let close = (open..bare.len()).find(|&i| {
        match bare[i] {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        depth == 0
    })?;
    Some((name, open..close))
}

/// The asks out of step with the words, and the words nobody asks by.
fn out_of_step(words: &[String], asked: &[(String, usize, Option<String>)]) -> Vec<String> {
    let mut failures = Vec::new();
    for (file, line, word) in asked {
        match word {
            Some(word) if words.contains(word) => {}
            Some(word) => failures.push(format!(
                "{file}:{line}: `doorWaits(\"{word}\")` names no door `{SPELLER}` spells ({DOORS}) \
                 — it waits on every write out"
            )),
            None => failures.push(format!(
                "{file}:{line}: `doorWaits` asked by a word made at run time — ask by a literal \
                 `{SPELLER}` spells ({DOORS})"
            )),
        }
    }
    for word in words {
        if !asked
            .iter()
            .any(|(_, _, asked)| asked.as_deref() == Some(word.as_str()))
        {
            failures.push(format!(
                "{DOORS}: the door word `{word}` no QML asks by — take it out of `{SPELLER}`"
            ));
        }
    }
    failures
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_the_arms_of_the_match() {
        let text = "fn other() {}\npub(super) fn door_of<'a>(word: &str) -> Option<Door<'a>> {\n    \
                    Some(match word {\n        \"push\" => Door::Push,\n        // \"gone\" => x,\n        \
                    \"tree\" => Door::Tree,\n        _ => return None,\n    })\n}\n\"after\" => 1,\n";
        assert_eq!(spelled(text).expect("spelled"), ["push", "tree"]);
    }

    #[test]
    fn an_ask_is_read_by_its_literal_and_a_forwarder_hands_its_own_on() {
        let qml = "function doorWaits(door, name) {\n    return tab.doorWaits(door, name)\n}\n\
                   // tab.doorWaits(\"commented\", \"\")\nenabled: !page.doorWaits(\"stash\", \"\")\n\
                   busy: page.doorWaits(kind, \"\")\n";
        assert_eq!(
            asks(qml),
            [(5, Some("stash".to_string())), (6, None)],
            "the forwarder's own and the comment are not asks"
        );
    }

    /// A literal built on is a word made at run time, and the forwarder's
    /// parameter name is its own only inside its body.
    #[test]
    fn a_literal_built_on_and_the_parameter_outside_its_function_are_not_words() {
        let qml = "function doorWaits(door, name) {\n    return tab.doorWaits(door, name)\n}\n\
                   a: page.doorWaits(\"stash\" + more, \"\")\n\
                   b: page.doorWaits(door, \"\")\n\
                   c: page.doorWaits( \"tree\" )\n";
        assert_eq!(
            asks(qml),
            [(4, None), (5, None), (6, Some("tree".to_string()))]
        );
    }

    #[test]
    fn a_word_out_of_step_either_way_is_named() {
        let words = ["stash".to_string(), "tree".to_string()];
        let asked = [
            ("A.qml".to_string(), 3, Some("stash".to_string())),
            ("B.qml".to_string(), 7, Some("stsh".to_string())),
        ];
        let failures = out_of_step(&words, &asked);
        assert_eq!(failures.len(), 2, "{failures:?}");
        assert!(failures[0].starts_with("B.qml:7:"), "{failures:?}");
        assert!(failures[1].contains("`tree`"), "{failures:?}");
    }
}
