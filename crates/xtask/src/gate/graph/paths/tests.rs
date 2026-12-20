use std::collections::BTreeMap;

use super::{paths_in, reexports_in};

#[test]
fn splits_paths_and_groups_from_every_root_it_knows() {
    let roots: BTreeMap<String, String> = [("platitude_core".to_string(), "x".to_string())].into();
    // Bare words: the file's own child `stash`, and `refs` brought in
    // by a glob import of the parent.
    let bare: BTreeMap<String, Vec<String>> = [
        (
            "stash".to_string(),
            vec!["self".to_string(), "stash".to_string()],
        ),
        (
            "refs".to_string(),
            vec!["super".to_string(), "refs".to_string()],
        ),
    ]
    .into();
    let found = paths_in(
        "use crate::stash::{Stash, self};\nlet x = super::refs::RemoteBranches::new();\n\
         use platitude_core::session as s;\nuse std::io;\nfoo::bar();\nstash::Stash::new();\n\
         refs::RemoteBranches::new()",
        &roots,
        &bare,
    );
    let joined: Vec<String> = found.iter().map(|p| p.join("::")).collect();
    assert_eq!(
        joined,
        vec![
            "crate::stash::Stash",
            "crate::stash",
            "super::refs::RemoteBranches::new",
            "platitude_core::session",
            "self::stash::Stash::new",
            "super::refs::RemoteBranches::new",
        ]
    );
}

#[test]
fn super_inside_an_inline_module_is_the_file_itself() {
    let roots: BTreeMap<String, String> = BTreeMap::new();
    let bare: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let found = paths_in(
        "use super::sibling::X;\n#[cfg(test)]\nmod tests {\n    use super::*;\n    use super::super::other::Y;\n}\n",
        &roots,
        &bare,
    );
    let joined: Vec<String> = found.iter().map(|p| p.join("::")).collect();
    assert_eq!(
        joined,
        vec!["super::sibling::X", "self", "self::super::other::Y"]
    );
}

#[test]
fn reads_re_exports_by_the_name_they_export() {
    let (named, globs) = reexports_in(
        "pub use error::GitError;\npub use model::{CommitMeta, StrPool as Pool};\n\
         pub(crate) use process::{\n    Executor,\n    outcome::Outcome,\n};\npub use walk::*;\n",
    );
    assert_eq!(named["GitError"], vec!["error", "GitError"]);
    assert_eq!(named["Pool"], vec!["model", "StrPool"]);
    assert_eq!(named["Executor"], vec!["process", "Executor"]);
    assert_eq!(named["Outcome"], vec!["process", "outcome", "Outcome"]);
    assert_eq!(globs, vec![vec!["walk".to_string()]]);
}

/// A root's re-exports usually stand below its `pub(crate) mod` and
/// `pub(crate) fn` items; the first `pub(` that is not a `use` must
/// not end the reading, or every reader of those names is put down
/// as reading the root itself.
#[test]
fn a_re_export_below_a_scoped_item_is_still_read() {
    let (named, globs) = reexports_in(
        "pub(crate) mod permit;\npub(crate) fn seat() {}\n\
         pub(crate) use approval::{FLAGS, gui as GUI};\npub(crate) use hooks::*;\n",
    );
    assert_eq!(named["FLAGS"], vec!["approval", "FLAGS"]);
    assert_eq!(named["GUI"], vec!["approval", "gui"]);
    assert_eq!(globs, vec![vec!["hooks".to_string()]]);
}

/// `use console as stop;` reads the child by its bare name, with no `::`
/// to tell it by; the same word anywhere else is a name of the code's own.
#[test]
fn a_child_a_use_names_whole_is_a_path_and_the_bare_word_is_none() {
    let bare: BTreeMap<String, Vec<String>> = [(
        "console".to_string(),
        vec!["self".to_string(), "console".to_string()],
    )]
    .into();
    let found = paths_in(
        "#[cfg(windows)]\nuse console as stop;\npub(crate) use console;\n\
         fn f(console: u8) -> u8 { console as u8 }\n",
        &BTreeMap::new(),
        &bare,
    );
    let joined: Vec<String> = found.iter().map(|p| p.join("::")).collect();
    assert_eq!(joined, vec!["self::console", "self::console"]);
}
