//! What script does against the rule.

use super::super::labels::Finding;
use super::read::{File, RULE, Tree, assignment, closing, declaration, ident, occurrences, parts};

/// How far past a name the check looks for what it is assigned.
const ASSIGNED_WITHIN: usize = 64;

/// The names a control's words and key go by in script.
const NAMES: [&str; 3] = ["text", "title", "accessKey"];

/// The file's code with each of those names spelled in a string subscript
/// written out, character for character (`go["text"]`, `` go[`text`] `` read
/// as `go.text`).
fn spelled(file: &File) -> String {
    let mut code = file.code.clone();
    for at in 0..code.len() {
        let Some(quote) = code
            .get(at + 1)
            .copied()
            .filter(|c| code[at] == '[' && matches!(c, '"' | '\'' | '`'))
        else {
            continue;
        };
        let Some(close) = (at + 2..code.len()).find(|i| code[*i] == quote) else {
            continue;
        };
        let name: String = file.raw[at + 2..close].iter().collect();
        if code.get(close + 1) != Some(&']') || !NAMES.contains(&name.as_str()) {
            continue;
        }
        let written = std::iter::once('.')
            .chain(name.chars())
            .chain(std::iter::repeat(' '));
        for (slot, c) in code[at..=close + 1].iter_mut().zip(written) {
            *slot = c;
        }
    }
    code.into_iter().collect()
}

/// The runs of a line that declare an alias, whose targets are judged with
/// their declarations: each from its first byte to its end.
fn aliasing(line: &str) -> Vec<(usize, usize)> {
    if !line.contains("alias") {
        return Vec::new();
    }
    parts(line, 0, line.len())
        .into_iter()
        .filter(|(_, part)| declaration(part).is_some_and(|(_, _, declared)| declared.alias))
        .map(|(start, part)| (start, start + part.len()))
        .collect()
}

/// Script reaching a control's Qt words through an id of the file, and a
/// key set from script.
pub(super) fn judge_script(file: &File, tree: &Tree, found: &mut Vec<Finding>) {
    let reads_barred = file.product_or_harness();
    let code = spelled(file);
    for (index, line) in code.lines().enumerate() {
        let aliases = aliasing(line);
        for name in NAMES {
            let dotted = format!(".{name}");
            let mut from = 0;
            while let Some(found_at) = line[from..].find(&dotted) {
                let at = from + found_at;
                from = at + dotted.len();
                let after = &line[from..];
                if after.starts_with(|c: char| c.is_alphanumeric() || c == '_')
                    || aliases.iter().any(|(start, end)| *start <= at && at < *end)
                {
                    continue;
                }
                // The name before the dot, an optional one's `?` passed over (`go?.text`).
                let receiver_end = at - usize::from(line[..at].ends_with('?'));
                let receiver_start = line[..receiver_end]
                    .char_indices()
                    .rev()
                    .find(|(_, c)| !(c.is_alphanumeric() || *c == '_'))
                    .map_or(0, |(i, c)| i + c.len_utf8());
                let receiver = &line[receiver_start..receiver_end];
                let through = line[..receiver_start].ends_with('.');
                let rest = after.trim_start();
                let writes = assignment(rest);
                if name == "accessKey" {
                    if writes {
                        found.push(Finding {
                            line: index + 1,
                            what: format!(
                                "sets `accessKey` from script — a key is written as it is where the part stands \
                                 ({RULE})"
                            ),
                        });
                    }
                    continue;
                }
                // A binding through the id (`PropertyChanges { go.text: … }`), judged with its object's own.
                let statement = line[..receiver_start].trim_end();
                let binds = rest.starts_with(':')
                    && (statement.is_empty() || statement.ends_with(['{', ';']));
                if receiver.is_empty() || through || binds {
                    continue;
                }
                let kind = file
                    .kind_of_id(receiver)
                    .and_then(|kind| tree.kind(file.resolve(kind)));
                if !kind.is_some_and(|kind| kind.markup() == name) || !(writes || reads_barred) {
                    continue;
                }
                found.push(Finding {
                    line: index + 1,
                    what: if writes {
                        format!(
                            "sets the `{name}` of `{receiver}` from script — Qt reads that string as an access \
                             key's markup: give the part its `words` ({RULE})"
                        )
                    } else {
                        format!(
                            "reads the `{name}` of `{receiver}`, which holds its key, not its words: read its \
                             `words` ({RULE})"
                        )
                    },
                });
            }
        }
    }
}

/// Script setting `text`, `title` or `accessKey` unqualified, or reading
/// `text` or `title` so in the product or the harness, where no script
/// declares the name and no id of the file is it (QML looks ids up first):
/// QML takes it for the object the script is written in — a control's is
/// its key —, and where that holds none, looks further out.
pub(super) fn judge_bare(file: &File, tree: &Tree, found: &mut Vec<Finding>) {
    let reads_barred = file.product_or_harness();
    for name in NAMES {
        if file.kind_of_id(name).is_some() {
            continue;
        }
        for at in occurrences(&file.code, name) {
            let end = at + name.len();
            let rest: String = file.code[end..].iter().take(ASSIGNED_WITHIN).collect();
            let writes = assignment(&rest);
            if (at > 0 && file.code[at - 1] == '.')
                || file.code.get(end).is_some_and(|c| ident(*c))
                || (!writes
                    && (name == "accessKey" || !reads_barred || named_here(&file.code, at, &rest)))
                || declared_here(&file.code, at)
                || parameter(&file.code, at, name)
            {
                continue;
            }
            let Some(scope) = file.innermost(at) else {
                continue;
            };
            let object = &file.objects[scope];
            if script_local(&file.code, at, name, object.body.0) {
                continue;
            }
            let kind = file.resolve(&object.kind);
            let does = if writes { "sets" } else { "reads" };
            let what = if name == "accessKey" {
                format!(
                    "sets `accessKey` from script — a key is written as it is where the part stands ({RULE})"
                )
            } else if tree.kind(kind).is_some_and(|kind| kind.markup() == name) {
                if writes {
                    format!(
                        "sets the `{name}` of the `{}` it is written in from script — Qt reads that string as an \
                         access key's markup: give the part its `words` ({RULE})",
                        object.kind
                    )
                } else {
                    format!(
                        "reads the `{name}` of the `{}` it is written in, which holds its key, not its words: \
                         read its `words` ({RULE})",
                        object.kind
                    )
                }
            } else if object
                .bindings
                .iter()
                .any(|b| b.declared.is_some() && b.name == name)
                || tree.holds(kind, name)
            {
                continue;
            } else {
                format!(
                    "{does} `{name}` unqualified in a `{}`, which holds none — QML looks the name up further out: \
                     name the object meant by its id ({RULE})",
                    object.kind
                )
            };
            found.push(Finding {
                line: file.line_at(at),
                what,
            });
        }
    }
}

/// A template literal in the product or the harness, whose `${…}` this
/// check reads as a string, so a control's words read in it go unseen.
pub(super) fn judge_templates(file: &File, found: &mut Vec<Finding>) {
    if !file.product_or_harness() {
        return;
    }
    let mut from = 0;
    while let Some(open) = (from..file.code.len()).find(|at| file.code[*at] == '`') {
        let Some(close) = (open + 1..file.code.len()).find(|at| file.code[*at] == '`') else {
            break;
        };
        if file.raw[open + 1..close]
            .windows(2)
            .any(|pair| pair == ['$', '{'])
        {
            found.push(Finding {
                line: file.line_at(open),
                what: format!(
                    "builds words in a template literal, whose `${{…}}` this check reads as a string: join them \
                     with `+` or `.arg()` ({RULE})"
                ),
            });
        }
        from = close + 1;
    }
}

/// Whether the name at `at` is named there rather than read: a binding's or
/// a map's key (`text:` first on its line or after `{`, `}`, `,` or `;`), a
/// property declared (`property string text`, `required text`), what a value
/// source is on (`Behavior on text`), a function's name, or a signal's
/// parameter. `rest` is the code after the name.
fn named_here(code: &[char], at: usize, rest: &str) -> bool {
    let start = code[..at]
        .iter()
        .rposition(|c| *c == '\n')
        .map_or(0, |i| i + 1);
    let head: String = code[start..at].iter().collect();
    let head = head.trim_end();
    let after = rest.trim_start();
    if after.starts_with(':')
        && !after.starts_with("::")
        && (head.trim_start().is_empty() || head.ends_with(['{', '}', ',', ';']))
    {
        return true;
    }
    let last = head.rsplit(|c: char| !ident(c)).next().unwrap_or_default();
    let declares = head
        .rfind("property ")
        .is_some_and(|i| !head[i..].contains(':') && (i == 0 || !head[..i].ends_with(ident)));
    matches!(last, "on" | "required" | "function")
        || head.trim_start().starts_with("signal ")
        || declares
}

/// Whether the name at `at` is declared there (`let text =`).
fn declared_here(code: &[char], at: usize) -> bool {
    let mut end = at;
    while end > 0 && matches!(code[end - 1], ' ' | '\t') {
        end -= 1;
    }
    let start = (0..end)
        .rev()
        .take_while(|i| ident(code[*i]))
        .last()
        .unwrap_or(end);
    let word: String = code[start..end].iter().collect();
    matches!(word.as_str(), "let" | "const" | "var")
}

/// Whether the name at `at` is a parameter a function takes
/// (`function go(text)`, `(text) => …`, `text => …`, `catch (text)`), a
/// default after it included.
fn parameter(code: &[char], at: usize, name: &str) -> bool {
    let next = |from: usize| (from..code.len()).find(|i| !code[*i].is_whitespace());
    let arrow =
        |from: usize| next(from).is_some_and(|i| code[i] == '=' && code.get(i + 1) == Some(&'>'));
    if arrow(at + name.len()) {
        return true;
    }
    // The parenthesis the name stands in.
    let mut level = 0usize;
    let mut i = at;
    let open = loop {
        if i == 0 {
            return false;
        }
        i -= 1;
        match code[i] {
            ')' => level += 1,
            '(' if level == 0 => break i,
            '(' => level -= 1,
            '{' | '}' | ';' => return false,
            _ => {}
        }
    };
    let Some(close) = closing(code, open) else {
        return false;
    };
    arrow(close + 1)
        || next(close + 1).is_some_and(|brace| code[brace] == '{' && takes(code, brace, name))
}

/// Whether `name` at the character `at` is script's own there: declared
/// (`let` / `const` / `var`) directly in a block around it, or a parameter of
/// the function one is the body of, or of an arrow whose expression it stands
/// in (`text => clipboard.copy(text)`) — out to the object's body at `body`.
fn script_local(code: &[char], at: usize, name: &str, body: usize) -> bool {
    if arrow_takes(code, at, name, body) {
        return true;
    }
    let mut level = 0usize;
    let mut i = at;
    while i > body + 1 {
        i -= 1;
        match code[i] {
            '}' => level += 1,
            '{' if level > 0 => level -= 1,
            '{' if declares(code, i, name) || takes(code, i, name) => return true,
            _ => {}
        }
    }
    false
}

/// Whether the character `at` stands in the expression an arrow takes
/// `name` for (`text => clipboard.copy(text)`): the arrow before it at its
/// own level or one around it, with no `,`, `;` or line's end between them
/// at that level, and no block around it on the way.
fn arrow_takes(code: &[char], at: usize, name: &str, body: usize) -> bool {
    let mut level = 0usize;
    let mut cut = false;
    let mut i = at;
    while i > body + 1 {
        i -= 1;
        match code[i] {
            ')' | ']' | '}' => level += 1,
            '(' | '[' | '{' if level > 0 => level -= 1,
            '(' | '[' => cut = false,
            '{' => return false,
            ',' | ';' | '\n' if level == 0 => cut = true,
            '>' if level == 0 && !cut && i > 0 && code[i - 1] == '=' => {
                return arrow_parameters(code, i - 1).contains(&name.to_string());
            }
            _ => {}
        }
    }
    false
}

/// The parameters of the arrow whose `=>` stands at `arrow`: `text`, or
/// those in `(title, text)`.
fn arrow_parameters(code: &[char], arrow: usize) -> Vec<String> {
    let Some(end) = (0..arrow).rev().find(|i| !code[*i].is_whitespace()) else {
        return Vec::new();
    };
    let start = if code[end] == ')' {
        let mut level = 0usize;
        let open = (0..=end).rev().find(|i| {
            match code[*i] {
                ')' => level += 1,
                '(' => level -= 1,
                _ => {}
            }
            level == 0
        });
        match open {
            Some(open) => open,
            None => return Vec::new(),
        }
    } else {
        (0..=end)
            .rev()
            .take_while(|i| ident(code[*i]))
            .last()
            .unwrap_or(end)
    };
    code[start..=end]
        .iter()
        .collect::<String>()
        .split(|c: char| !ident(c))
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

/// Whether the block opening at `open` declares `name` directly in it.
fn declares(code: &[char], open: usize, name: &str) -> bool {
    let mut level = 0usize;
    let mut own = String::new();
    for &c in &code[open + 1..] {
        match c {
            '{' => level += 1,
            '}' if level == 0 => break,
            '}' => level -= 1,
            _ if level == 0 => own.push(c),
            _ => {}
        }
        if matches!(c, '{' | '}') {
            own.push(' ');
        }
    }
    let words: Vec<&str> = own
        .split(|c: char| !ident(c))
        .filter(|w| !w.is_empty())
        .collect();
    words
        .windows(2)
        .any(|pair| matches!(pair[0], "let" | "const" | "var") && pair[1] == name)
}

/// Whether the block opening at `open` is the body of a function taking
/// `name` (`function go(text) {`, `(text) => {`, `text => {`,
/// `catch (text) {`), or of a loop declaring it (`for (const text of rows) {`).
fn takes(code: &[char], open: usize, name: &str) -> bool {
    let head: String = code[open.saturating_sub(400)..open].iter().collect();
    let head = head.trim_end();
    let (head, arrow) = match head.strip_suffix("=>") {
        Some(head) => (head.trim_end(), true),
        None => (head, false),
    };
    let Some(inner) = head.strip_suffix(')') else {
        return arrow && head.rsplit(|c: char| !ident(c)).next() == Some(name);
    };
    // The parameters' own opening parenthesis.
    let mut level = 0usize;
    let mut start = None;
    for (at, c) in inner.char_indices().rev() {
        match c {
            ')' => level += 1,
            '(' if level == 0 => {
                start = Some(at);
                break;
            }
            '(' => level -= 1,
            _ => {}
        }
    }
    let Some(start) = start else {
        return false;
    };
    let before: Vec<&str> = inner[..start]
        .split(|c: char| !ident(c))
        .filter(|w| !w.is_empty())
        .collect();
    let within: Vec<&str> = inner[start + 1..]
        .split(|c: char| !ident(c))
        .filter(|w| !w.is_empty())
        .collect();
    if before.last() == Some(&"for") {
        return within
            .windows(2)
            .any(|pair| matches!(pair[0], "let" | "const" | "var") && pair[1] == name);
    }
    let function = arrow
        || matches!(before.last(), Some(&("function" | "catch")))
        || (before.len() >= 2 && before[before.len() - 2] == "function");
    function && within.contains(&name)
}
