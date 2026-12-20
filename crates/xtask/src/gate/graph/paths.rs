//! The paths a Rust source spells, and the `pub use` lines it exports
//! names by.

use std::collections::BTreeMap;

use super::text::is_ident;

/// Every path in `code` that starts from a root this graph knows: the
/// keyword roots, the crates another crate can name, and the words
/// `bare` says stand for a path (`super::named::bare_roots`) — such a word
/// alone, where a `use` names it whole. Braced groups are split into one
/// path each; a `self` or `*` item is the group's base.
pub(super) fn paths_in(
    code: &str,
    crate_roots: &BTreeMap<String, String>,
    bare: &BTreeMap<String, Vec<String>>,
) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let bytes = code.as_bytes();
    let inline = inline_modules(code);
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if !is_ident(c) || (i > 0 && is_ident(bytes[i - 1] as char)) {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && is_ident(bytes[i] as char) {
            i += 1;
        }
        let word = &code[start..i];
        let keyword = matches!(word, "crate" | "super" | "self");
        let stands_for = bare.get(word);
        let whole = stands_for.is_some()
            && code[..start].ends_with("use ")
            && (code[i..].starts_with(';') || code[i..].starts_with(" as "));
        if !(keyword || stands_for.is_some() || crate_roots.contains_key(word))
            || !(whole || code[i..].starts_with("::"))
        {
            continue;
        }
        // Inside an inline `mod tests { … }`, `super` is this very file.
        // One level deep is the shape the tree has; a deeper nest keeps its
        // first `super` for the file.
        let nested = inline
            .iter()
            .any(|(open, close)| start > *open && start < *close);
        let mut segments = if let Some(prefix) = stands_for {
            prefix.clone()
        } else if nested && word == "super" {
            vec!["self".to_string()]
        } else {
            vec![word.to_string()]
        };
        while code[i..].starts_with("::") {
            i += 2;
            if code[i..].starts_with('{') {
                let close = matching_brace(bytes, i);
                for item in group_items(&code[i + 1..close]) {
                    let mut path = segments.clone();
                    path.extend(item);
                    out.push(path);
                }
                i = close + 1;
                segments.clear();
                break;
            }
            let seg_start = i;
            while i < bytes.len() && is_ident(bytes[i] as char) {
                i += 1;
            }
            if i == seg_start {
                break;
            }
            segments.push(code[seg_start..i].to_string());
        }
        if !segments.is_empty() {
            out.push(segments);
        }
    }
    out
}

/// The byte spans of the inline `mod name { … }` blocks in `code`.
pub(super) fn inline_modules(code: &str) -> Vec<(usize, usize)> {
    let bytes = code.as_bytes();
    let mut spans = Vec::new();
    let mut from = 0;
    while let Some(at) = code[from..].find("mod ") {
        let at = from + at;
        from = at + 4;
        let line_start = code[..at].rfind('\n').map_or(0, |n| n + 1);
        let head = code[line_start..at].trim();
        if !(head.is_empty() || head.starts_with("pub") || head.starts_with("#[")) {
            continue;
        }
        let rest = &code[at + 4..];
        let name_len = rest.chars().take_while(|c| is_ident(*c)).count();
        if name_len == 0 {
            continue;
        }
        let after = rest[name_len..].trim_start();
        if !after.starts_with('{') {
            continue;
        }
        let open = at + 4 + name_len + (rest[name_len..].len() - after.len());
        let close = matching_brace(bytes, open);
        spans.push((open, close));
        from = open + 1;
    }
    spans
}

/// The items of a `{…}` group, each as its own segments; nested groups
/// contribute their prefix and each inner item.
fn group_items(group: &str) -> Vec<Vec<String>> {
    let mut items = Vec::new();
    let mut depth = 0;
    let mut current = String::new();
    for c in group.chars() {
        match c {
            '{' => {
                depth += 1;
                current.push(c);
            }
            '}' => {
                depth -= 1;
                current.push(c);
            }
            ',' if depth == 0 => {
                items.push(std::mem::take(&mut current));
            }
            _ => current.push(c),
        }
    }
    items.push(current);
    let mut out = Vec::new();
    for item in items {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        if let Some(open) = item.find('{') {
            let close = item.rfind('}').unwrap_or(item.len());
            let prefix: Vec<String> = item[..open]
                .split("::")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            for inner in group_items(&item[open + 1..close]) {
                let mut path = prefix.clone();
                path.extend(inner);
                out.push(path);
            }
            continue;
        }
        let item = item.split(" as ").next().unwrap_or("").trim();
        let path: Vec<String> = item
            .split("::")
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "self" && *s != "*")
            .map(str::to_string)
            .collect();
        out.push(path);
    }
    out
}

/// Where the `{` at `open` closes, or the last byte where nothing does.
pub(super) fn matching_brace(bytes: &[u8], open: usize) -> usize {
    let mut depth = 0;
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
        i += 1;
    }
    bytes.len().saturating_sub(1)
}

/// The `pub use` lines of a file: exported name -> path, and the glob
/// paths. The path is as written (relative to the file's module), for
/// [`super::resolve::resolve`] to follow from there.
pub(super) fn reexports_in(code: &str) -> (BTreeMap<String, Vec<String>>, Vec<Vec<String>>) {
    let mut named = BTreeMap::new();
    let mut globs = Vec::new();
    let mut rest = code;
    // The earliest `pub use` or `pub(…) use`. Every `pub(` is looked at:
    // a `pub(crate) mod` or `fn` standing before the first re-export is
    // no reason to stop reading.
    let next = |text: &str| -> Option<usize> {
        let plain = text.find("pub use ");
        let scoped = text.match_indices("pub(").map(|(p, _)| p).find(|&p| {
            text[p..]
                .find(')')
                .is_some_and(|close| text[p + close..].starts_with(") use "))
        });
        match (plain, scoped) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    };
    while let Some(at) = next(rest) {
        let stmt_start = rest[at..].find("use ").map(|u| at + u + 4).unwrap_or(at);
        let Some(end) = rest[stmt_start..].find(';') else {
            break;
        };
        let stmt = &rest[stmt_start..stmt_start + end];
        rest = &rest[stmt_start + end + 1..];
        let stmt: String = stmt.split_whitespace().collect::<Vec<_>>().join(" ");
        /// One exported item: its path as written, and its `as` name.
        type Export = (Vec<String>, Option<String>);
        let (prefix, items): (Vec<String>, Vec<Export>) = match stmt.find('{') {
            Some(open) => {
                let close = stmt.rfind('}').unwrap_or(stmt.len());
                let prefix: Vec<String> = stmt[..open]
                    .split("::")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                let mut items = Vec::new();
                for raw in split_top_level(&stmt[open + 1..close]) {
                    let raw = raw.trim();
                    let (path, alias) = match raw.split_once(" as ") {
                        Some((p, a)) => (p.trim(), Some(a.trim().to_string())),
                        None => (raw, None),
                    };
                    let path: Vec<String> = path
                        .split("::")
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                        .collect();
                    items.push((path, alias));
                }
                (prefix, items)
            }
            None => {
                let (path, alias) = match stmt.split_once(" as ") {
                    Some((p, a)) => (p.trim(), Some(a.trim().to_string())),
                    None => (stmt.as_str(), None),
                };
                let path: Vec<String> = path
                    .split("::")
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                (Vec::new(), vec![(path, alias)])
            }
        };
        for (item, alias) in items {
            let mut full = prefix.clone();
            full.extend(item);
            match full.last().map(String::as_str) {
                Some("*") => {
                    full.pop();
                    globs.push(full);
                }
                Some("self") => {
                    full.pop();
                    let name = alias.or_else(|| full.last().cloned());
                    if let Some(name) = name {
                        named.insert(name, full);
                    }
                }
                Some(last) => {
                    let name = alias.unwrap_or_else(|| last.to_string());
                    named.insert(name, full);
                }
                None => {}
            }
        }
    }
    (named, globs)
}

/// The comma-separated items of a group, braces flattened away — a
/// braced sub-group inside a `pub use` lands on the group's prefix file,
/// which is the over-approximating side.
fn split_top_level(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0;
    let mut current = String::new();
    for c in text.chars() {
        match c {
            '{' => {
                depth += 1;
                current.push(c);
            }
            '}' => {
                depth -= 1;
                current.push(c);
            }
            ',' if depth == 0 => out.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    out.into_iter()
        .map(|item| item.replace(['{', '}'], ""))
        .collect()
}

#[cfg(test)]
mod tests;
