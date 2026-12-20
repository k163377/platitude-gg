//! Spellings that belong to one file, counted by machine. A relation the
//! types hold — a value only one module builds — is still spelled in text
//! somewhere (a format string, a call), and the same text written in
//! another file builds the relation a second time, past the type. A warning
//! a run is red for is such a text too: said in other words, no run hears
//! it. Each row names the spelling, the one file that may hold it, and what
//! to write instead.
//!
//! The product's own code only: tests (`#[cfg(test)]` items and test
//! files, as [`super::relied_messages`] tells them) build their fixtures in
//! git's own spelling, and a comment may name the form.

use std::path::Path;

/// One spelling held to one file.
struct Confined {
    /// The crates' sources the row covers, from the workspace root.
    under: &'static [&'static str],
    /// The text, as the source would write it.
    spelling: &'static str,
    /// The one file that may hold it, from the workspace root.
    owner: &'static str,
    /// What to write instead.
    instead: &'static str,
}

const CORE: &str = "crates/platitude-core/src";
const APP: &str = "crates/platitude-app/src";
/// The app's slots: what QML hands them is said to have named nothing by
/// the bridge, in the words a run hears (`crate::verify::misreads`).
const MODELS: &str = "crates/platitude-app/src/models";
const BRIDGE: &str = "crates/platitude-app/src/encode/wire.rs";
const UNREAD: &str = "a word or an object name QML hands over that names nothing here is said by \
                      `encode::unread_word`, in the words a run is red for — said in others, the \
                      press it did nothing for passes unseen";

const CONFINED: &[Confined] = &[
    Confined {
        under: &[CORE, APP],
        spelling: "refs/remotes/{",
        owner: "crates/platitude-core/src/remote/tracking_ref.rs",
        instead: "a remote branch's listed name becomes its remote-tracking ref in \
                  `remote::TrackingRef` alone (`TrackingRef::listed`, \
                  `RemoteBranch::tracking_ref`, `TrackedBranch::tracking_ref`), which is what a \
                  footprint and a reliance name it by",
    },
    Confined {
        under: &[APP],
        spelling: ".submit(",
        owner: "crates/platitude-app/src/hub/ask.rs",
        instead: "a write leaves the application by `hub::ask` alone, which puts it on the tab's \
                  writes out in the call that has it accepted — a menu opened in the same turn, \
                  by whichever model, holds back for it",
    },
    Confined {
        under: &[APP],
        spelling: "Reliance::nothing()",
        owner: "crates/platitude-core/src/doors.rs",
        instead: "what a press relies on is core's: a door's (`doors::Door::relies`, HEAD where the \
                  tab's worktree drew it) and a menu row's (`menu`) — the app builds no reliance, so \
                  none names HEAD or a branch by what the page passed",
    },
    Confined {
        under: &[MODELS],
        spelling: "\"unknown ",
        owner: BRIDGE,
        instead: UNREAD,
    },
    Confined {
        under: &[MODELS],
        spelling: "\"invalid ",
        owner: BRIDGE,
        instead: UNREAD,
    },
];

/// One failure per line spelling a row's text outside its file, and how
/// many files were read for them — each once, however many rows read it.
pub(super) fn check(root: &Path) -> Result<(Vec<String>, usize), String> {
    let mut failures = Vec::new();
    let mut read = std::collections::BTreeSet::new();
    for row in CONFINED {
        for under in row.under {
            let dir = root.join(under);
            let mut files = Vec::new();
            super::collect(&dir, &mut files)?;
            files.sort();
            files.retain(|path| path.extension().is_some_and(|e| e == "rs"));
            for path in &files {
                let inside = super::relative(&dir, path);
                let shown = format!("{under}/{inside}");
                if shown == row.owner || super::relied_messages::is_test_file(&inside) {
                    continue;
                }
                read.insert(path.clone());
                let text = std::fs::read_to_string(path)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                failures.extend(strays(&text, row.spelling).into_iter().map(|number| {
                    format!(
                        "{shown}:{number}: spells `{}`, which only {} may — {}",
                        row.spelling, row.owner, row.instead
                    )
                }));
            }
        }
    }
    Ok((failures, read.len()))
}

/// The lines of one file's product code that spell `spelling`.
fn strays(text: &str, spelling: &str) -> Vec<usize> {
    super::relied_messages::outside_tests(text)
        .into_iter()
        .filter(|(_, line)| !line.trim_start().starts_with("//") && line.contains(spelling))
        .map(|(number, _)| number)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spelling_counts_in_code_and_not_in_a_comment_or_a_test() {
        let text = "\
            fn a() -> String {\n\
                format!(\"refs/remotes/{short}\")\n\
            }\n\
            // refs/remotes/{short} is the form\n\
            #[cfg(test)]\n\
            mod tests {\n\
                fn b() -> String { format!(\"refs/remotes/{short}\") }\n\
            }\n";
        assert_eq!(strays(text, "refs/remotes/{"), [2]);
    }
}
