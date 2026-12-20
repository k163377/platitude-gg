//! A source read as text: its comments and its string literals told from
//! its code.

pub(super) fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `text` without its comments (`//` to end of line, nested `/* */`) and
/// without the insides of its literals (`"…"`, `r"…"`, `r#"…"#`, `'…'`),
/// so that none reads as a path or as a bracket of the code's. The quotes
/// and newlines stay, so lines still line up. Paths in strings are read
/// off the raw text ([`super::literals::literal_paths`]).
pub(super) fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut depth = 0;
    while i < bytes.len() {
        if depth > 0 {
            if bytes[i..].starts_with(b"/*") {
                depth += 1;
                i += 2;
            } else if bytes[i..].starts_with(b"*/") {
                depth -= 1;
                i += 2;
            } else {
                if bytes[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            depth = 1;
            i += 2;
        } else if bytes[i..].starts_with(b"//") {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if bytes[i] == b'\'' {
            // A char literal ('x', '\n', '"') is passed whole so its quote
            // cannot open a string; a lifetime tick stands as it is.
            let end = char_literal_end(bytes, i);
            out.push_str(if end > i + 1 { "''" } else { "'" });
            i = end;
        } else if let Some((body_start, end, hashes)) = string_literal(bytes, i) {
            out.push_str(&text[i..body_start]);
            for b in &bytes[body_start..end] {
                if *b == b'\n' {
                    out.push('\n');
                }
            }
            out.push('"');
            out.push_str(&"#".repeat(hashes));
            i = end + 1 + hashes;
        } else {
            let c = text[i..].chars().next().unwrap_or('\0');
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// Where the char literal at `at` ends (one past its closing tick), or
/// `at + 1` when the tick is a lifetime's.
fn char_literal_end(bytes: &[u8], at: usize) -> usize {
    let rest = &bytes[at + 1..];
    let body = if rest.first() == Some(&b'\\') {
        // '\n', '\'', '\\', '\u{…}': everything up to the closing tick,
        // which the escaped character is not.
        rest.iter().skip(2).position(|b| *b == b'\'').map(|p| p + 3)
    } else {
        let c = std::str::from_utf8(rest)
            .ok()
            .and_then(|s| s.chars().next())
            .map_or(1, char::len_utf8);
        (rest.get(c) == Some(&b'\'')).then_some(c + 1)
    };
    match body {
        Some(len) => at + 1 + len,
        None => at + 1,
    }
}

/// Whether the literal opening at `at` carries a byte string's `b` — the
/// `b` of `b"…"` sits at `at - 1` and the `b` of `br"…"` at `at - 1` with
/// the `r` at `at`. A `b` that is the tail of an identifier is not one.
fn byte_prefix(bytes: &[u8], at: usize) -> bool {
    at > 0
        && bytes[at - 1] == b'b'
        && at
            .checked_sub(2)
            .is_none_or(|i| !is_ident(bytes[i] as char))
}

/// The string literal opening at `at`, if one does: (start of its body,
/// index of its closing quote, hashes of a raw string).
fn string_literal(bytes: &[u8], at: usize) -> Option<(usize, usize, usize)> {
    let (body_start, hashes) = if bytes[at] == b'"' {
        (at + 1, 0)
    } else if bytes[at] == b'r'
        && (at == 0 || !is_ident(bytes[at - 1] as char) || byte_prefix(bytes, at))
        && bytes[at + 1..]
            .first()
            .is_some_and(|b| *b == b'"' || *b == b'#')
    {
        let hashes = bytes[at + 1..].iter().take_while(|b| **b == b'#').count();
        if bytes.get(at + 1 + hashes) != Some(&b'"') {
            return None;
        }
        (at + 2 + hashes, hashes)
    } else {
        return None;
    };
    let mut i = body_start;
    while i < bytes.len() {
        if hashes == 0 && bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == b'"' {
            let closes = bytes[i + 1..].iter().take(hashes).all(|b| *b == b'#')
                && bytes[i + 1..].len() >= hashes;
            if closes {
                return Some((body_start, i, hashes));
            }
        }
        i += 1;
    }
    Some((body_start, bytes.len(), hashes))
}

/// The bodies of the string literals in `text`, read with the same
/// tokenizer [`strip_comments`] uses: a `"` in a comment or a `'"'` char
/// literal opens nothing, and a `\"` closes nothing — pairing quotes by
/// `find` would read the rest of the file inside out after either.
pub(super) fn string_bodies(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut depth = 0;
    while i < bytes.len() {
        if depth > 0 {
            if bytes[i..].starts_with(b"/*") {
                depth += 1;
                i += 2;
            } else if bytes[i..].starts_with(b"*/") {
                depth -= 1;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            depth = 1;
            i += 2;
        } else if bytes[i..].starts_with(b"//") {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if bytes[i] == b'\'' {
            i = char_literal_end(bytes, i);
        } else if let Some((body_start, end, hashes)) = string_literal(bytes, i) {
            // A byte string is content, not a path: nothing opens the
            // `b"../"` a generator writes (`corpus::shape::content_into`),
            // and as a path it would make its file a reader of every
            // source beside it.
            if !byte_prefix(bytes, i) {
                out.push(text[body_start..end].to_string());
            }
            i = end + 1 + hashes;
        } else {
            i += text[i..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{string_bodies, strip_comments};

    #[test]
    fn strings_are_read_by_the_tokenizer_not_by_pairing_quotes() {
        let bodies = string_bodies(
            "let a = '\"';\nlet b = \"crates/x.rs\"; // \"not/this.rs\"\nlet c = \"two\\\"quotes\";\n\
             let d = r#\"raw \"inner\" path/y.rs\"#;\n",
        );
        assert_eq!(
            bodies,
            vec!["crates/x.rs", "two\\\"quotes", "raw \"inner\" path/y.rs"]
        );
    }

    /// The `b` has to be its own word: `lib"x"` is not a byte string, and
    /// the tokenizer still walks past it whole.
    #[test]
    fn a_byte_string_is_bytes_and_not_a_path() {
        assert_eq!(
            string_bodies("let a = b\"../\";\nlet b = \"kept/y.rs\";\n"),
            vec!["kept/y.rs"]
        );
        assert_eq!(
            string_bodies("let a = br#\"../\"#;\nlet b = \"kept/y.rs\";\n"),
            vec!["kept/y.rs"]
        );
        assert_eq!(
            string_bodies("let a = lib\"../\";\n"),
            vec!["../"],
            "a b that is the tail of a word opens no byte string"
        );
    }

    #[test]
    fn a_comment_is_not_a_path() {
        let code =
            strip_comments("use crate::a; // see crate::b\n/* crate::c\n */ crate::d::e();\n");
        assert!(code.contains("crate::a") && code.contains("crate::d::e"));
        assert!(!code.contains("crate::b") && !code.contains("crate::c"));
        assert_eq!(
            code.lines().count(),
            3,
            "line structure survives for anything counting lines"
        );
    }

    #[test]
    fn a_string_is_not_a_path_and_a_char_quote_opens_none() {
        let code = strip_comments(
            "let a = \"crate::x\";\nlet b = '\"';\nlet c = r#\"crate::y \"quoted\"\"#;\n\
             let d = 'a';\ncrate::z();\nlet e = \"two\\\"quotes\";\ncrate::w();\n",
        );
        assert!(
            code.contains("crate::z") && code.contains("crate::w"),
            "{code}"
        );
        assert!(
            !code.contains("crate::x") && !code.contains("crate::y"),
            "{code}"
        );
        assert_eq!(code.lines().count(), 7, "{code}");
    }

    /// What a literal holds is no bracket of the code around it, whatever
    /// it escapes.
    #[test]
    fn a_char_literals_own_mark_is_not_the_codes() {
        let code = strip_comments(
            "fn f<'a>(c: char) -> &'a [char] { &['{', '\\'', '\\\\', '\\u{7d}','\"', '}'] }\n",
        );
        assert_eq!(
            code,
            "fn f<'a>(c: char) -> &'a [char] { &['', '', '', '','', ''] }\n"
        );
    }
}
