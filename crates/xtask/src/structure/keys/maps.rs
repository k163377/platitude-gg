//! What a map handed to an object as it is made does against the rule.

use super::super::labels::Finding;
use super::read::{File, RULE, Tree, closing, ident, key_literal, occurrences};

/// Qt's words or a key handed to an object as it is made
/// (`maker.createObject(parent, { "text": … })`), judged by what the
/// component it is made off makes where an id of the file names one; in the
/// product and the harness, a map handed to the maker of a control in a shape
/// whose entries go unread; the same put on an object by its id
/// (`Object.assign(go, { … })`); and an object made from QML in a string.
pub(super) fn judge_maps(file: &File, tree: &Tree, found: &mut Vec<Finding>) {
    judge_assigned(file, tree, found);
    for at in occurrences(&file.code, "createQmlObject(") {
        found.push(Finding {
            line: file.line_at(at),
            what: format!(
                "makes an object from QML in a string, whose writes this check cannot read: write it in a file, \
                 or in a `Component` named by an id ({RULE})"
            ),
        });
    }
    for call in ["createObject(", "incubateObject(", "setSource("] {
        for at in occurrences(&file.code, call) {
            let open = at + call.len() - 1;
            let Some(close) = closing(&file.code, open) else {
                continue;
            };
            let made = if call == "setSource(" {
                None
            } else {
                receiver(&file.code, at).and_then(|id| file.made(&id))
            };
            if let Some(kind) = made.filter(|kind| tree.kind(file.resolve(kind)).is_some())
                && file.product_or_harness()
                && argument(&file.code, open, close, 1).is_some_and(|(from, to)| {
                    !read_whole(&file.code[from..to].iter().collect::<String>())
                })
            {
                found.push(Finding {
                    line: file.line_at(at),
                    what: format!(
                        "hands the maker of a `{kind}` a map this check does not read — write it in the call as a \
                         literal, `null`, or a choice between those ({RULE})"
                    ),
                });
            }
            for (key, value, line) in maps(file, open + 1, close) {
                let what = match key.as_str() {
                    "accessKey" if !key_literal(&value) => format!(
                        "hands `accessKey` something other than a capital letter or a digit written as it is — \
                         a key is never made from words ({RULE})"
                    ),
                    "text" | "title" => match made {
                        Some(kind)
                            if tree
                                .kind(file.resolve(kind))
                                .is_some_and(|k| k.markup() == key) =>
                        {
                            format!(
                                "hands `{key}` to a `{kind}` as it is made — Qt reads that string as an access key's \
                             markup: hand the part its `words` ({RULE})"
                            )
                        }
                        Some(_) => continue,
                        None => format!(
                            "hands `{key}` to an object made off a component no id of the file names — the check \
                             cannot see it is no control: make it off a `Component` named by its id ({RULE})"
                        ),
                    },
                    _ => continue,
                };
                found.push(Finding { line, what });
            }
        }
    }
}

/// Words or a key put on an object by its id (`Object.assign(go, { … })`):
/// a key as anywhere, a control's Qt words as handed to its maker. What no id
/// of the file names takes only the key's judging.
fn judge_assigned(file: &File, tree: &Tree, found: &mut Vec<Finding>) {
    let call = "Object.assign(";
    for at in occurrences(&file.code, call) {
        let open = at + call.len() - 1;
        let Some(close) = closing(&file.code, open) else {
            continue;
        };
        let Some((from, to)) = argument(&file.code, open, close, 0) else {
            continue;
        };
        let target: String = file.code[from..to].iter().collect();
        let target = target.trim();
        let control = file
            .kind_of_id(target)
            .and_then(|kind| tree.kind(file.resolve(kind)));
        let entries = argument(&file.code, open, close, 1).map_or(close, |(from, _)| from);
        for (key, value, line) in maps(file, entries, close) {
            let what = match key.as_str() {
                "accessKey" if !key_literal(&value) => format!(
                    "puts something other than a capital letter or a digit written as it is in `accessKey` \
                     (`Object.assign`) — a key is never made from words ({RULE})"
                ),
                "text" | "title" if control.is_some_and(|kind| kind.markup() == key) => format!(
                    "puts `{key}` on `{target}`, a control (`Object.assign`) — Qt reads that string as an access \
                     key's markup: give the part its `words` ({RULE})"
                ),
                _ => continue,
            };
            found.push(Finding { line, what });
        }
    }
}

/// Whether an argument is a map whose entries the check reads: a literal,
/// `null` or `undefined`, or a choice between those (`c ? { … } : null`).
fn read_whole(argument: &str) -> bool {
    let text = argument.trim();
    if text.is_empty()
        || matches!(text, "null" | "undefined")
        || (text.starts_with('{') && text.ends_with('}'))
    {
        return true;
    }
    let chars: Vec<char> = text.chars().collect();
    let mut level = 0usize;
    let mut question = None;
    for (at, c) in chars.iter().enumerate() {
        match c {
            '(' | '[' | '{' => level += 1,
            ')' | ']' | '}' => level = level.saturating_sub(1),
            '?' if level == 0
                && !matches!(chars.get(at + 1), Some('.' | '?'))
                && (at == 0 || chars[at - 1] != '?') =>
            {
                question = Some(at);
                break;
            }
            _ => {}
        }
    }
    let Some(question) = question else {
        return false;
    };
    // The `:` matching it, past any choice nested in its first branch.
    let mut level = 0usize;
    let mut nested = 0usize;
    for at in question + 1..chars.len() {
        match chars[at] {
            '(' | '[' | '{' => level += 1,
            ')' | ']' | '}' => level = level.saturating_sub(1),
            '?' if level == 0 => nested += 1,
            ':' if level == 0 && nested > 0 => nested -= 1,
            ':' if level == 0 => {
                let first: String = chars[question + 1..at].iter().collect();
                let second: String = chars[at + 1..].iter().collect();
                return read_whole(&first) && read_whole(&second);
            }
            _ => {}
        }
    }
    false
}

/// The argument `n` (from 0) of the call whose parentheses stand at `open`
/// and `close`, as characters of the code, where it has one.
fn argument(code: &[char], open: usize, close: usize, n: usize) -> Option<(usize, usize)> {
    let mut level = 0usize;
    let mut start = open + 1;
    let mut index = 0;
    for (at, c) in code.iter().enumerate().take(close).skip(open + 1) {
        match c {
            '(' | '[' | '{' => level += 1,
            ')' | ']' | '}' => level = level.saturating_sub(1),
            ',' if level == 0 => {
                if index == n {
                    return Some((start, at));
                }
                index += 1;
                start = at + 1;
            }
            _ => {}
        }
    }
    (index == n && code[start..close].iter().any(|c| !c.is_whitespace())).then_some((start, close))
}

/// The id a call at `at` is made on (`folderCard.createObject(`), where it is
/// one name of its own.
fn receiver(code: &[char], at: usize) -> Option<String> {
    let dot = at.checked_sub(1).filter(|dot| code[*dot] == '.')?;
    let start = (0..dot).rev().take_while(|i| ident(code[*i])).last()?;
    let before = start.checked_sub(1).map(|i| code[i]);
    if before.is_some_and(|c| matches!(c, '.' | ')' | ']')) {
        return None;
    }
    Some(code[start..dot].iter().collect())
}

/// Each entry of the map literals among a call's arguments, between two
/// characters of the text: its key, its value as written, and the key's line.
fn maps(file: &File, from: usize, to: usize) -> Vec<(String, String, usize)> {
    let mut out = Vec::new();
    let mut level = 0usize;
    let mut at = from;
    while at < to {
        match file.code[at] {
            '(' | '[' => level += 1,
            ')' | ']' => level = level.saturating_sub(1),
            '{' if level == 0 => {
                let end = closing(&file.code, at).unwrap_or(to).min(to);
                let mut start = at + 1;
                let mut inner = 0usize;
                for piece_end in at + 1..=end {
                    match file.code.get(piece_end).copied().unwrap_or('}') {
                        '(' | '[' | '{' => inner += 1,
                        ')' | ']' | '}' if inner > 0 => inner -= 1,
                        ',' | '}' => {
                            out.extend(entry(file, start, piece_end));
                            start = piece_end + 1;
                        }
                        _ => {}
                    }
                }
                at = end;
            }
            _ => {}
        }
        at += 1;
    }
    out
}

/// One entry of a map literal, between two characters of the text: a quoted
/// key read as written, a computed one spelled as a string (`["text"]`) too,
/// `{ text }` as `text: text`.
fn entry(file: &File, from: usize, to: usize) -> Option<(String, String, usize)> {
    let code = &file.code;
    let key_at = (from..to).find(|at| !code[*at].is_whitespace())?;
    let (key, after) = match code[key_at] {
        quote @ ('"' | '\'') => {
            let close = (key_at + 1..to).find(|at| code[*at] == quote)?;
            (
                file.raw[key_at + 1..close].iter().collect::<String>(),
                close + 1,
            )
        }
        '[' => {
            let quote = code
                .get(key_at + 1)
                .copied()
                .filter(|c| matches!(c, '"' | '\'' | '`'))?;
            let close = (key_at + 2..to).find(|at| code[*at] == quote)?;
            if code.get(close + 1) != Some(&']') {
                return None;
            }
            (
                file.raw[key_at + 2..close].iter().collect::<String>(),
                close + 2,
            )
        }
        _ => {
            let end = (key_at..to).find(|at| !ident(code[*at])).unwrap_or(to);
            (code[key_at..end].iter().collect::<String>(), end)
        }
    };
    if key.is_empty() {
        return None;
    }
    let value = match (after..to).find(|at| !code[*at].is_whitespace()) {
        Some(colon) if code[colon] == ':' => file.raw[colon + 1..to]
            .iter()
            .collect::<String>()
            .trim()
            .to_string(),
        None => key.clone(),
        Some(_) => return None,
    };
    Some((key, value, file.line_at(key_at)))
}
