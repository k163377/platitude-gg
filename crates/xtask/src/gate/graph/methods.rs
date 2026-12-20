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
//! A name leads to the file that writes out its definition, and to both
//! where the block's own file defines a type of the name and takes one from
//! elsewhere as well: which of them the block's module has is not read.
//! Another name for a type (an alias, a `use … as`) leads to none, nor does
//! one a macro's parameter spells where the type is defined, nor one a
//! bridge takes from C++. A block whose head spells no other name of the
//! crate's is told, and has to spell the type by the name its definition is
//! written out under.
//!
//! A macro's body is read as the code around it is, except for a head one
//! of its parameters spells. Such a macro is to be invoked where one of the
//! names that head spells is defined, the type or the trait, or beside a
//! written block of the type.
//!
//! The methods of a file only a test build compiles are as a rule its own
//! suite's: where none can be called from outside the test tree the file
//! stands in, the modules that can call them read it, since the type's file
//! would hand a suite's helper on to every test of what is built from the
//! type.

use std::collections::{BTreeMap, BTreeSet};

use super::model::{Graph, Module};
use super::paths::matching_brace;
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

/// One `impl` block.
struct Block {
    /// The types and traits its head spells, each by the last word of its
    /// path: the self type's, then the trait's.
    names: Vec<String>,
    /// How many modules above its own it can be called from: none where
    /// its methods are private, one for a `pub(super)`, every one for what
    /// is open wider and for a trait's.
    above: usize,
    /// Under a `#[cfg(test)]` of the file's own.
    test_only: bool,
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
        let kept = built.map(blocks_in);
        let mut blocks = blocks_in(code);
        for block in &mut blocks {
            // By the head alone: how open a block is differs between the
            // builds where a method of it is a test's.
            block.test_only = kept
                .as_ref()
                .is_some_and(|kept| kept.iter().all(|built| built.names != block.names));
        }
        Self {
            paths,
            globs,
            types: types_in(code),
            blocks,
        }
    }
}

/// Draws every file of `spelled` that holds a block on a type defined
/// elsewhere as read by the file that defines it, or, a test's own, by the
/// modules that can call the block.
pub(super) fn draw(g: &mut Graph, spelled: &BTreeMap<String, Spelled>) {
    for (file, said) in spelled {
        for block in &said.blocks {
            let Some(mut readers) = other_definers(g, spelled, file, block) else {
                g.unresolved
                    .push((file.clone(), format!("impl {}", block.names.join(", "))));
                continue;
            };
            if !readers.is_empty()
                && let Some(own) = in_its_test_tree(g, file, block)
            {
                readers = own;
            }
            for reader in readers {
                let tests_alone = (block.test_only || g.test_trees.contains_key(file))
                    && !g.test_trees.contains_key(&reader);
                g.methods_edge(&reader, file, tests_alone);
            }
        }
    }
}

/// The modules that can call `block`, where `file` stands in a test tree
/// and all of them do.
fn in_its_test_tree(g: &Graph, file: &str, block: &Block) -> Option<BTreeSet<String>> {
    let tree = g.test_trees.get(file)?;
    let Module { krate, path, .. } = g.modules.get(file)?;
    let top = &path[..path.len().checked_sub(block.above)?];
    let callers = g
        .modules
        .iter()
        .filter(|(_, m)| m.krate == *krate && m.path.starts_with(top))
        .map(|(module, _)| module.clone());
    top.starts_with(tree).then(|| callers.collect())
}

/// The other files of `file`'s own crate that define a name `block`
/// spells, the first that any does: nobody where a name is `file`'s alone,
/// `None` where none is the crate's.
fn other_definers(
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
        let own = found.remove(file);
        if own && found.is_empty() {
            return Some(found);
        }
        if first.is_none() && !found.is_empty() {
            first = Some(found);
        }
    }
    first
}

/// The files that define the type or trait `file` calls `name`: itself, and
/// where its paths to the name lead or, with none, its globs — each
/// followed through the `use` lines, private ones too, that `resolve`
/// stops at.
fn definers(
    g: &Graph,
    spelled: &BTreeMap<String, Spelled>,
    file: &str,
    name: &String,
    seen: &mut BTreeSet<String>,
) -> BTreeSet<String> {
    let Some(said) = spelled.get(file) else {
        return BTreeSet::new();
    };
    if !seen.insert(file.to_string()) {
        return BTreeSet::new();
    }
    let mut along = |paths: Vec<Vec<String>>| {
        let mut found = BTreeSet::new();
        for target in paths
            .iter()
            .flat_map(|path| resolve(g, file, path, 0).reads)
        {
            found.extend(definers(g, spelled, &target, name, seen));
        }
        found
    };
    let spelt = said
        .paths
        .iter()
        .filter(|path| path.len() > 1 && path.last() == Some(name))
        .cloned()
        .collect();
    let mut found = along(spelt);
    if found.is_empty() {
        let through = |glob: &Vec<String>| [glob.as_slice(), std::slice::from_ref(name)].concat();
        found = along(said.globs.iter().map(through).collect());
    }
    if said.types.contains(name) {
        found.insert(file.to_string());
    }
    found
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

/// The `impl` blocks of `code`. An `impl` in a type's place is none, and one
/// whose head a macro's parameter spells is left out.
fn blocks_in(code: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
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
        if head.contains('$') {
            continue;
        }
        let (names, a_traits) = names_in(head);
        let open = at + word.len() + head.len();
        let body = code.get(open..matching_brace(code.as_bytes(), open));
        blocks.push(Block {
            names,
            above: if a_traits {
                usize::MAX
            } else {
                body.map_or(usize::MAX, opened)
            },
            test_only: false,
        });
    }
    blocks
}

/// How far above its module a method of `body` is open at the most
/// ([`Block::above`]).
fn opened(body: &str) -> usize {
    let tokens = tokens(body);
    let opens = tokens.iter().enumerate().filter(|(_, t)| **t == "pub");
    opens
        .map(|(i, _)| match tokens.get(i + 1..i + 4) {
            Some(["(", "self", ")"]) => 0,
            Some(["(", "super", ")"]) => 1,
            _ => usize::MAX,
        })
        .max()
        .unwrap_or(0)
}

/// The names `head` spells ([`Block::names`]), its generic parameters and
/// its `where` aside, and whether the block is a trait's.
fn names_in(head: &str) -> (Vec<String>, bool) {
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
    let names = [on, given].into_iter().flat_map(|side| {
        side.iter().enumerate().filter_map(|(i, token)| {
            let is_name = token.starts_with(is_ident)
                && !parameters.contains(token)
                && !matches!(side.get(i + 1), Some(&("::" | "=")))
                && i.checked_sub(1).map(|at| side[at]) != Some("'");
            is_name.then(|| (*token).to_string())
        })
    });
    (names.collect(), of.is_some())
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
    use super::{blocks_in, types_in};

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
    }

    /// The names of each block of `code`.
    fn words(code: &str) -> Vec<Vec<String>> {
        blocks_in(code).into_iter().map(|b| b.names).collect()
    }

    /// As far as its most open method is, and a trait's wherever the trait
    /// is.
    #[test]
    fn a_block_is_open_as_far_as_its_most_open_method() {
        let cases = [
            ("impl A { fn f(&self) { let published = 1; } }", 0),
            ("impl A { fn f() {} pub(super) fn g() {} }", 1),
            ("impl A { pub(super) fn f() {} pub fn g() {} }", usize::MAX),
            ("impl A { pub(crate) const F: u8 = 1; }", usize::MAX),
            ("impl A { fn f() {} }\npub fn g() {}", 0),
            ("impl B for A { fn f() {} }", usize::MAX),
        ];
        for (code, above) in cases {
            assert_eq!(blocks_in(code)[0].above, above, "{code}");
        }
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
