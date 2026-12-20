//! The files that hold methods of a type another file defines.
//!
//! A caller of a method names the type, or what hands it a value of the
//! type, and never the file the `impl` stands in: the type's file is drawn
//! as reading that file, so what reaches the one reaches the other.
//!
//! A block's head spells several names — the self type, a trait, what
//! either is given — and whoever calls through the block has reached every
//! one of them. So no edge is needed where the block's own file defines
//! one, and elsewhere one name's file is enough: the first that is this
//! crate's. A type of another crate's is passed over, since its file does
//! not compile with the block. The language has every head spell a name of
//! the block's own crate, so a head that leads to none is an edge not
//! drawn, told as a path that resolves nowhere is.
//!
//! A name leads to the file that writes out its definition. Another name for
//! a type (an alias, a `use … as`) leads to none, nor does one a macro's
//! parameter spells where the type is defined, nor one a bridge takes from
//! C++. A block whose head spells no other name of the crate's is told, and
//! has to spell the type by the name its definition is written out under.
//!
//! A macro's body is read as the code around it is, except for a head one
//! of its parameters spells. Such a macro is to be invoked where one of the
//! names that head spells is defined, the type or the trait, or beside a
//! written block of the type.

use std::collections::{BTreeMap, BTreeSet};

use super::model::Graph;
use super::qml::qobject_names;
use super::resolve::resolve;
use super::text::is_ident;

/// What one file's text says of the types it defines and extends.
pub(super) struct Spelled {
    /// Every path the file names, as [`super::paths::paths_in`] reads it.
    paths: Vec<Vec<String>>,
    /// What its glob imports stand on ([`super::named::globs_in`]).
    globs: Vec<Vec<String>>,
    types: BTreeSet<String>,
    blocks: Vec<Block>,
}

/// One `impl` block, by its head.
struct Block {
    /// The types and traits the head spells: the self type's, then the
    /// trait's.
    names: Vec<Name>,
    /// Under a `#[cfg(test)]` of the file's own.
    test_only: bool,
}

/// A type or a trait as a head spells it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Name {
    /// The last word of its path.
    word: String,
    /// Whether more of a path stands before it: what a file writes to mean
    /// another's type of a name it has one of.
    by_path: bool,
}

impl Spelled {
    /// Off the file's `code` ([`super::text::strip_comments`]) and, where
    /// they differ, the code a build that is not a test's reads.
    pub(super) fn of(
        code: &str,
        built: Option<&str>,
        paths: Vec<Vec<String>>,
        globs: Vec<Vec<String>>,
    ) -> Self {
        let kept = built.map(heads_in);
        let blocks = heads_in(code)
            .into_iter()
            .map(|names| Block {
                test_only: kept.as_ref().is_some_and(|kept| !kept.contains(&names)),
                names,
            })
            .collect();
        Self {
            paths,
            globs,
            types: types_in(code),
            blocks,
        }
    }
}

/// Draws every file of `spelled` that holds a block on a type defined
/// elsewhere as read by the file that defines it. A file only a test build
/// compiles is read by the rest of the test tree it stands in: the type's
/// own file would hand a test's helper on to everything built from the
/// type.
pub(super) fn draw(g: &mut Graph, spelled: &BTreeMap<String, Spelled>) {
    for (file, said) in spelled {
        for block in &said.blocks {
            let Some(mut readers) = first_definers(g, spelled, file, block) else {
                let names: Vec<&str> = block.names.iter().map(|n| n.word.as_str()).collect();
                g.unresolved
                    .push((file.clone(), format!("impl {}", names.join(", "))));
                continue;
            };
            if !readers.contains(file)
                && let Some(tree) = g.test_trees.get(file)
            {
                let krate = &g.modules[file].krate;
                readers = g
                    .modules
                    .iter()
                    .filter(|(_, m)| m.krate == *krate && m.path.starts_with(tree))
                    .map(|(module, _)| module.clone())
                    .collect();
            }
            for reader in readers {
                g.methods_edge(&reader, file, block.test_only);
            }
        }
    }
}

/// The files of `file`'s own crate that define one of the names `block`
/// spells: `file` alone where it defines any, or the first name's that
/// leads to one; `None` where none does.
fn first_definers(
    g: &Graph,
    spelled: &BTreeMap<String, Spelled>,
    file: &str,
    block: &Block,
) -> Option<BTreeSet<String>> {
    let krate = &g.modules.get(file)?.krate;
    let mut first = None;
    for name in &block.names {
        let mut found = definers(g, spelled, file, name, &mut BTreeSet::new());
        found.retain(|at| g.modules.get(at).is_some_and(|m| m.krate == *krate));
        if found.contains(file) {
            return Some(BTreeSet::from([file.to_string()]));
        }
        if first.is_none() && !found.is_empty() {
            first = Some(found);
        }
    }
    first
}

/// The files that define the type or trait `file` calls `name`: itself, or
/// where its paths to the name lead and, with none, its globs — each
/// followed through the `use` lines, private ones too, that `resolve`
/// stops at. A name spelled by a path is the file's own only where the
/// path leads nowhere else: into a module the file holds inline.
fn definers(
    g: &Graph,
    spelled: &BTreeMap<String, Spelled>,
    file: &str,
    name: &Name,
    seen: &mut BTreeSet<String>,
) -> BTreeSet<String> {
    let Some(said) = spelled.get(file) else {
        return BTreeSet::new();
    };
    if !seen.insert(file.to_string()) {
        return BTreeSet::new();
    }
    let own = said.types.contains(&name.word);
    let itself = BTreeSet::from([file.to_string()]);
    if own && !name.by_path {
        return itself;
    }
    let word = Name {
        word: name.word.clone(),
        by_path: false,
    };
    let mut along = |paths: Vec<Vec<String>>| {
        let mut found = BTreeSet::new();
        for target in paths
            .iter()
            .flat_map(|path| resolve(g, file, path, 0).reads)
        {
            found.extend(definers(g, spelled, &target, &word, seen));
        }
        found
    };
    let spelt = said
        .paths
        .iter()
        .filter(|path| path.len() > 1 && path.last() == Some(&name.word))
        .cloned()
        .collect();
    let found = along(spelt);
    if !found.is_empty() {
        return found;
    }
    if own {
        return itself;
    }
    let through = |glob: &Vec<String>| [glob.as_slice(), std::slice::from_ref(&name.word)].concat();
    along(said.globs.iter().map(through).collect())
}

/// The names of the types and traits `code` defines. A `type` is another
/// name for one, or an `impl`'s or a trait's own, except under a bridge's
/// `#[qobject]`, which makes a type of it.
fn types_in(code: &str) -> BTreeSet<String> {
    let words: Vec<&str> = code
        .split(|c| !is_ident(c))
        .filter(|word| !word.is_empty())
        .collect();
    let written = words
        .windows(2)
        .filter(|pair| matches!(pair[0], "struct" | "enum" | "union" | "trait"))
        .filter(|pair| pair[1].starts_with(|c: char| c.is_ascii_uppercase()))
        .map(|pair| pair[1].to_string());
    written.chain(qobject_names(code, "type")).collect()
}

/// The names each `impl` block's head spells ([`Block::names`]). An `impl`
/// in a type's place is no block, and a head a macro's parameter spells is
/// left out.
fn heads_in(code: &str) -> Vec<Vec<Name>> {
    let mut heads = Vec::new();
    for (at, word) in code.match_indices("impl") {
        let rest = &code[at + word.len()..];
        let before = code[..at].trim_end();
        let before = before.strip_suffix("unsafe").unwrap_or(before).trim_end();
        // An attribute's bracket, or where the item before it ended.
        let an_item = before.is_empty() || before.ends_with(['{', '}', ';', ']']);
        if !an_item || rest.starts_with(is_ident) || code[..at].ends_with(is_ident) {
            continue;
        }
        let head = rest.split('{').next().unwrap_or_default();
        if !head.contains('$') {
            heads.push(names_in(head));
        }
    }
    heads
}

/// The names `head` spells, its generic parameters and its `where` aside.
fn names_in(head: &str) -> Vec<Name> {
    let mut tokens = tokens(head);
    if let Some(bounds) = tokens.iter().position(|t| *t == "where") {
        tokens.truncate(bounds);
    }
    let mut depth = 0usize;
    let mut parameters: BTreeSet<&str> = BTreeSet::new();
    let mut rest = 0;
    if tokens.first() == Some(&"<") {
        for (i, token) in tokens.iter().enumerate() {
            match *token {
                "<" => depth += 1,
                ">" => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                rest = i + 1;
                break;
            }
            if depth == 1 && matches!(*token, "<" | "," | "const") {
                parameters.extend(tokens.get(i + 1).copied());
            }
        }
    }
    let tokens = &tokens[rest..];
    let mut depth = 0usize;
    let of = tokens.iter().enumerate().position(|(i, token)| {
        match *token {
            "<" => depth += 1,
            ">" => depth = depth.saturating_sub(1),
            _ => {}
        }
        // A `for<'a>` binds a lifetime.
        *token == "for" && depth == 0 && tokens.get(i + 1) != Some(&"<")
    });
    let (given, on) = match of {
        Some(at) => (&tokens[..at], &tokens[at + 1..]),
        None => (&tokens[..0], tokens),
    };
    [on, given]
        .into_iter()
        .flat_map(|side| {
            side.iter().enumerate().filter_map(|(i, token)| {
                let before = i.checked_sub(1).map(|at| side[at]);
                let is_name = token.starts_with(is_ident)
                    && !parameters.contains(token)
                    && !matches!(side.get(i + 1), Some(&("::" | "=")))
                    && before != Some("'");
                is_name.then(|| Name {
                    word: (*token).to_string(),
                    by_path: before == Some("::"),
                })
            })
        })
        .collect()
}

/// `text` as its words and its marks, `::` and `->` whole.
fn tokens(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text.trim_start();
    while let Some(c) = rest.chars().next() {
        let len = if is_ident(c) {
            rest.find(|c| !is_ident(c)).unwrap_or(rest.len())
        } else if rest.starts_with("::") || rest.starts_with("->") {
            2
        } else {
            c.len_utf8()
        };
        out.push(&rest[..len]);
        rest = rest[len..].trim_start();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{heads_in, types_in};

    /// The self type's names, then the trait's; a generic parameter, a
    /// bound, a lifetime and a path's way to its last word are none.
    #[test]
    fn a_heads_names_are_the_self_types_and_then_the_traits() {
        let cases = [
            ("impl Store {", vec!["Store"]),
            ("unsafe impl Send for Door<'_> {", vec!["Door", "Send"]),
            (
                "impl std::fmt::Display for super::Refused {",
                vec!["Refused", "Display"],
            ),
            (
                "impl From<Refused> for String {",
                vec!["String", "From", "Refused"],
            ),
            (
                "impl<'a, T: Clone, const N: usize> Facts<'a, T, N>\nwhere\n    T: Into<Kept>,\n{",
                vec!["Facts"],
            ),
            ("impl<F: Fn(u8) -> u8> Runs for F {", vec!["Runs"]),
            (
                "impl<T> Read for Held<T, ElsewhereWrite> {",
                vec!["Held", "ElsewhereWrite", "Read"],
            ),
            (
                "impl Takes<dyn for<'a> Fn(&'a u8)> for Row {",
                vec!["Row", "Takes", "dyn", "for", "Fn", "u8"],
            ),
        ];
        for (head, names) in cases {
            assert_eq!(words(&format!("{head} }}\n")), vec![names], "{head}");
        }
        let by_path = &heads_in("impl Talk for crate::kind::Kind {}\n")[0];
        assert_eq!(
            by_path.iter().map(|n| n.by_path).collect::<Vec<_>>(),
            [true, false]
        );
    }

    /// The names of each block of `code`.
    fn words(code: &str) -> Vec<Vec<String>> {
        heads_in(code)
            .into_iter()
            .map(|names| names.into_iter().map(|name| name.word).collect())
            .collect()
    }

    /// A block is an item: after another, under an attribute, in a module.
    /// A type's `impl`, a word holding the letters and a block a macro is
    /// to write are none.
    #[test]
    fn a_block_is_told_from_the_other_places_the_word_stands() {
        let code = "use x::y;\nimpl A {}\n#[qobject(Base = Q)]\nimpl B {}\nmod m {\n    impl C {}\n}\n\
                    fn f(rows: impl Iterator) -> impl Into<D> { impl_edit!(E); }\n\
                    macro_rules! w {\n    ($ty:ty) => {\n        impl $ty {}\n    };\n}\n";
        assert_eq!(words(code), vec![vec!["A"], vec!["B"], vec!["C"]]);
    }

    /// Another name for a type is none of them, at the margin, in a module
    /// or in a bridge, nor is what an `impl` gives a trait.
    #[test]
    fn a_files_types_are_what_it_defines() {
        let code = "pub struct A(u8);\nenum B {}\npub(crate) trait C {\n    type Given;\n}\n\
                    pub type Named = A;\nimpl Deref for A {\n    type Target = u8;\n}\n\
                    fn f() {\n    struct D;\n}\n\
                    mod held {\n    type Held = super::A;\n}\n\
                    mod bridge {\n    extern \"\" {\n        type Far = far::Far;\n        #[qobject]\n        \
                    #[base = Far]\n        type E = super::ERust;\n    }\n}\n";
        assert_eq!(
            types_in(code).into_iter().collect::<Vec<_>>(),
            ["A", "B", "C", "D", "E"]
        );
    }
}
