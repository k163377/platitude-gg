//! Who reads a file for the methods it holds: no caller names it, so it
//! stands by the type it extends (`super::super::methods`).

use super::super::modules::mod_declaration;
use super::super::text::strip_comments;
use super::super::{Carried, Graph, build, complaints};
use crate::yard::Yard;

const SRC: &str = "crates/tool/src";

/// The graph of a tree of the files given, by their names under the
/// crate's `src`, beside a library crate that defines one type.
fn drawn(name: &str, files: &[(&str, &str)]) -> Graph {
    let tree = Yard::new(name);
    let library = [
        ("crates/library/src/lib.rs".to_string(), "pub mod far;\n"),
        ("crates/library/src/far.rs".to_string(), "pub struct Far;\n"),
    ];
    let files = files.iter().map(|(file, text)| (at(file), *text));
    for (file, text) in files.chain(library) {
        let path = tree.join(file);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("the directory");
        std::fs::write(path, text).expect("the file");
    }
    build(&tree).expect("the graph of the probe tree")
}

fn at(file: &str) -> String {
    format!("{SRC}/{file}")
}

/// What a change to `file` hands `reader`.
fn handed(g: &Graph, file: &str, reader: &str) -> Option<Carried> {
    g.reach(&[at(file)]).get(&at(reader)).copied()
}

const CALLER: &str = "pub fn call(kind: &crate::kind::Kind) { kind.more(); }\n";

/// The type is spelled by a path, or comes in by the parent's own private
/// `use` behind a glob; either way its file reads the methods', as code,
/// and so does what calls them.
#[test]
fn a_file_of_methods_is_read_by_the_file_that_defines_the_type() {
    let g = drawn(
        "graph-methods",
        &[
            (
                "main.rs",
                "mod caller;\nmod kind;\nmod named;\nmod part;\nfn main() {}\n",
            ),
            ("kind.rs", "pub struct Kind;\n"),
            ("caller.rs", CALLER),
            (
                "named.rs",
                "use crate::kind::{self, Kind};\nimpl Kind { pub fn by_name(&self) {} }\n",
            ),
            (
                "part/mod.rs",
                "use crate::kind::Kind;\nmod more;\npub fn part(_: Kind) {}\n",
            ),
            (
                "part/more.rs",
                "use super::*;\nimpl Kind {\n    pub fn more(&self) {}\n}\n",
            ),
        ],
    );
    assert_eq!(g.unresolved, []);
    for file in ["named.rs", "part/more.rs"] {
        for reader in ["kind.rs", "caller.rs"] {
            assert_eq!(
                handed(&g, file, reader),
                Some(Carried::Whole),
                "{file} to {reader}"
            );
        }
        assert!(g.inputs(&[at("caller.rs")]).contains(&at(file)), "{file}");
    }
}

/// The self type's file reads the block, or the trait's where the type is
/// another crate's, which compiles without the block, though a bridge in
/// the block's own file names that type too; nobody's where the block's own
/// file defines what a caller has to name — which a type of the same name
/// is not, where the head spells the other by its path.
#[test]
fn a_block_stands_by_the_first_of_its_names_the_crate_defines() {
    let g = drawn(
        "graph-methods-traits",
        &[
            (
                "main.rs",
                "mod bridged;\nmod kind;\nmod own;\nmod talk;\nmod talks;\nmod texts;\nmod twin;\n\
                 fn main() {}\n",
            ),
            ("kind.rs", "pub struct Kind;\n"),
            ("talk.rs", "pub trait Talk {}\n"),
            (
                "talks.rs",
                "use crate::kind::Kind;\nuse crate::talk::Talk;\nimpl Talk for Kind {}\n",
            ),
            (
                "texts.rs",
                "use crate::talk::Talk;\nuse library::far::Far;\nimpl Talk for Far {}\n",
            ),
            (
                "bridged.rs",
                "use crate::talk::Talk;\nuse library::far::Far;\n\
                 mod bridge {\n    extern \"C++\" {\n        type Far = library::far::Far;\n    }\n}\n\
                 impl Talk for Far {}\n",
            ),
            (
                "own.rs",
                "use crate::talk::Talk;\npub struct Own;\nimpl Talk for Own {}\n\
                 impl From<Own> for String {}\n",
            ),
            (
                "twin.rs",
                "pub struct Kind;\nimpl crate::kind::Kind { pub fn twin(&self) -> Kind { Kind } }\n",
            ),
        ],
    );
    assert_eq!(g.unresolved, []);
    let readers = |file: &str| -> Vec<String> {
        g.rdeps
            .get(&at(file))
            .into_iter()
            .flatten()
            .cloned()
            .collect()
    };
    assert_eq!(readers("talks.rs"), [at("kind.rs")]);
    assert_eq!(readers("texts.rs"), [at("talk.rs")]);
    assert_eq!(readers("bridged.rs"), [at("talk.rs")]);
    assert_eq!(readers("twin.rs"), [at("kind.rs")]);
    assert_eq!(readers("own.rs"), [] as [String; 0]);
}

/// Methods a test build alone compiles change nothing of what the type
/// stands in: a helper in a test tree is read by that tree, and a block
/// under the file's own `#[cfg(test)]` as a test's read.
#[test]
fn a_tests_methods_are_no_change_to_what_is_built_from_the_type() {
    let g = drawn(
        "graph-methods-tests",
        &[
            (
                "main.rs",
                "mod caller;\nmod kind;\nmod marked;\nfn main() {}\n",
            ),
            ("kind.rs", "pub struct Kind;\n#[cfg(test)]\nmod tests;\n"),
            ("kind/tests.rs", "mod cases;\nmod helper;\n"),
            (
                "kind/tests/helper.rs",
                "use crate::kind::Kind;\nimpl Kind { pub(super) fn set(&self) {} }\n",
            ),
            (
                "kind/tests/cases.rs",
                "#[test]\nfn t() { crate::kind::Kind.set(); }\n",
            ),
            ("caller.rs", CALLER),
            (
                "marked.rs",
                "use crate::kind::Kind;\npub fn marked(_: Kind) {}\n\
                 #[cfg(test)]\nimpl Kind { pub fn more(&self) {} }\n",
            ),
        ],
    );
    assert_eq!(g.unresolved, []);
    assert_eq!(
        handed(&g, "kind/tests/helper.rs", "kind/tests/cases.rs"),
        Some(Carried::Whole)
    );
    assert_eq!(handed(&g, "kind/tests/helper.rs", "kind.rs"), None);
    assert_eq!(handed(&g, "marked.rs", "caller.rs"), Some(Carried::AsData));
    assert!(
        !g.built_inputs(&[at("caller.rs")])
            .contains(&at("marked.rs"))
    );
}

/// Such a head is an edge not drawn, which the gate refuses the tree for:
/// the type is nobody's, or spelled by another name than the one it is
/// defined by, the file's own alias included.
#[test]
fn a_block_whose_head_leads_to_no_definition_is_told() {
    let g = drawn(
        "graph-methods-lost",
        &[
            (
                "main.rs",
                "mod alias;\nmod inline;\nmod kind;\nmod nobodys;\nmod renamed;\nfn main() {}\n",
            ),
            ("kind.rs", "pub struct Kind;\n"),
            ("nobodys.rs", "impl Lost {}\n"),
            (
                "alias.rs",
                "type Lost = crate::kind::Kind;\nimpl Lost { pub fn more(&self) {} }\n",
            ),
            (
                "inline.rs",
                "mod held {\n    type Lost = crate::kind::Kind;\n    impl Lost {}\n}\n",
            ),
            (
                "renamed.rs",
                "use crate::kind::Kind as Lost;\nimpl Lost {}\n",
            ),
        ],
    );
    let told = complaints(&g);
    for file in ["nobodys.rs", "alias.rs", "inline.rs", "renamed.rs"] {
        assert!(
            told.iter()
                .any(|line| line.contains(&at(file)) && line.contains("impl Lost")),
            "{file}: {told:?}"
        );
    }
}

/// A module of the crates' own sources that no code reads is an edge not
/// drawn: a change to it selects nothing that calls it. A crate's root has
/// no reader, a test module is selected as itself, and one that holds
/// declarations alone has nothing to call.
#[test]
fn no_module_with_code_stands_unread() {
    let root = crate::tree::workspace_root();
    let g = build(&root).expect("the graph of this tree");
    let holds_code = |file: &String| {
        let text = std::fs::read_to_string(root.join(file)).expect("a module of the tree");
        strip_comments(&text)
            .lines()
            .map(str::trim)
            .any(|line| !line.is_empty() && mod_declaration(line).is_none())
    };
    let unread: Vec<&String> = g
        .modules
        .iter()
        .filter(|(_, module)| !module.path.is_empty() && module.test_binary.is_none())
        .map(|(file, _)| file)
        .filter(|file| !g.test_trees.contains_key(*file))
        .filter(|file| {
            let readers = g.rdeps.get(*file).into_iter().flatten();
            !readers.into_iter().any(|r| g.reads_as_code(r, file))
        })
        .filter(|file| holds_code(file))
        .collect();
    assert!(unread.is_empty(), "{unread:?}");
}
