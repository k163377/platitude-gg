//! What of the tree under test is no longer as the gated commit holds it.
//!
//! A step reads the working tree, and what its green is filed under is
//! worked out of the commit: passed over a file edited while the gate ran,
//! it would answer, in every seat, for text it never saw. So the tree is
//! asked before anything runs (`execute`), behind the always-steps
//! (`sides::tree_moved`), as a step's green is stamped (`step`) and as the
//! commit is (`execute`). An edit taken back before it is asked is past it.

use std::collections::BTreeSet;
use std::path::Path;

use crate::subprocess::git_query;

/// The paths of `dir` that differ from `head`, untracked ones included
/// whatever the user's `status.showUntrackedFiles` says. One git where
/// HEAD still is `head` — it is asked after every step that ran — and one
/// more where a commit was made meanwhile.
pub(super) fn paths(dir: &Path, head: &str) -> Result<Vec<String>, String> {
    let here = dir.display().to_string();
    let status = git_query(
        &here,
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            "--no-renames",
            "--untracked-files=all",
            "-z",
        ],
    )
    .ok_or("git status failed")?;
    let (at, mut moved) = read(&status);
    if at != Some(head) {
        let since = git_query(&here, &["diff", "--no-renames", "--name-only", "-z", head])
            .ok_or("git diff failed")?;
        moved.extend(
            since
                .split('\0')
                .filter(|path| !path.is_empty())
                .map(str::to_string),
        );
    }
    Ok(moved.into_iter().collect())
}

/// The commit HEAD is at and the paths apart from it, off the records of
/// `status --porcelain=v2 --branch -z`: the path is the last field of a
/// changed (`1`), an unmerged (`u`) and an untracked (`?`) one, after the
/// fields each is documented to have. A rename's two-path record is asked
/// away.
fn read(status: &str) -> (Option<&str>, BTreeSet<String>) {
    let mut at = None;
    let mut moved = BTreeSet::new();
    for record in status.split('\0') {
        if let Some(commit) = record.strip_prefix("# branch.oid ") {
            at = Some(commit);
            continue;
        }
        let fields = match record.split(' ').next() {
            Some("1") => 9,
            Some("u") => 11,
            Some("?") => 2,
            _ => continue,
        };
        moved.extend(record.splitn(fields, ' ').nth(fields - 1).map(String::from));
    }
    (at, moved)
}

/// How many paths a refusal names.
const NAMED: usize = 10;

/// `moved` as a refusal says it.
pub(super) fn named(moved: &[String]) -> String {
    let mut line = moved
        .iter()
        .take(NAMED)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    if moved.len() > NAMED {
        line.push_str(&format!(" and {} more", moved.len() - NAMED));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::{NAMED, named, paths};

    fn git(dir: &std::path::Path, args: &[&str]) -> String {
        let dir = dir.display().to_string();
        let mut words = vec!["-c", "user.name=t", "-c", "user.email=t@example.com"];
        words.extend(args);
        crate::subprocess::git_query(&dir, &words).unwrap_or_else(|| panic!("git {args:?}"))
    }

    /// Against the commit the gate took and not against HEAD: a commit
    /// made while it runs leaves a clean tree that is another one.
    #[test]
    fn what_moved_is_told_from_the_gated_commit() {
        let tree = crate::yard::Yard::new("gate-drift");
        let write = |path: &str, text: &str| {
            let path = tree.join(path);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
            std::fs::write(path, text).expect("a file");
        };
        let moved = |head: &str| paths(&tree, head).expect("git answers");
        git(&tree, &["init", "-q", "-b", "main"]);
        git(&tree, &["config", "commit.gpgsign", "false"]);
        git(&tree, &["config", "status.showUntrackedFiles", "no"]);
        for path in ["kept.rs", "a name with spaces.rs", "gone.rs", "staged.rs"] {
            write(path, "fn a() {}\n");
        }
        git(&tree, &["add", "-A"]);
        git(&tree, &["commit", "-q", "-m", "the gated one"]);
        let head = git(&tree, &["rev-parse", "HEAD"]);
        assert!(moved(&head).is_empty(), "{:?}", moved(&head));

        write("a name with spaces.rs", "fn b() {}\n");
        write("staged.rs", "fn b() {}\n");
        git(&tree, &["add", "staged.rs"]);
        std::fs::remove_file(tree.join("gone.rs")).expect("a file taken out");
        write("new/日本.qml", "Item {}\n");
        let all = [
            "a name with spaces.rs",
            "gone.rs",
            "new/日本.qml",
            "staged.rs",
        ];
        assert_eq!(moved(&head), all);

        git(&tree, &["add", "-A"]);
        git(&tree, &["commit", "-q", "-m", "made meanwhile"]);
        assert_eq!(moved(&head), all);
        assert!(moved(&git(&tree, &["rev-parse", "HEAD"])).is_empty());

        git(&tree, &["revert", "--no-edit", "HEAD"]);
        assert!(
            moved(&head).is_empty(),
            "another commit of the same files is the same tree: {:?}",
            moved(&head)
        );
    }

    #[test]
    fn a_file_left_unmerged_has_moved() {
        let record = "u UU N... 100644 100644 100644 100644 a b c src/in conflict.rs";
        let status = format!("# branch.oid abc\0# branch.head main\0{record}\0");
        let (at, moved) = super::read(&status);
        assert_eq!(at, Some("abc"));
        assert_eq!(
            moved.into_iter().collect::<Vec<_>>(),
            ["src/in conflict.rs"]
        );
    }

    #[test]
    fn a_long_list_is_cut_and_counted() {
        let moved: Vec<String> = (0..NAMED + 3).map(|n| format!("f{n}")).collect();
        let said = named(&moved);
        assert!(said.ends_with("3 more") && !said.contains("f10"), "{said}");
        assert_eq!(named(&moved[..2]), "f0, f1");
    }
}
