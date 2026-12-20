//! Where the corpus stands, and which directories `--path` and `--force`
//! take for one.

use std::path::{Path, PathBuf};

/// Ignored, beside the primary checkout's `.git` like the shot board: one
/// for all seats, outside every seat's own tree (inside, it would be one
/// per seat and one `cargo clean` from gone). A `git clean -xfd` in the
/// primary checkout takes it; rebuilding is the recovery.
const DIR_NAME: &str = ".pgg-perf-corpus";

/// Whether `--force` may delete this directory: only one named
/// `DIR_NAME`, or `--path .` from a seat would delete the checkout.
pub(super) fn clearable(at: &Path) -> Result<(), String> {
    if at.file_name().is_some_and(|name| name == DIR_NAME) {
        return Ok(());
    }
    Err(format!(
        "{} is not a corpus — --force deletes what --path names, and only a directory called \
         {DIR_NAME} is that. Remove it by hand if you meant to.",
        at.display()
    ))
}

/// The `--path` a caller gave, made absolute: it is written into the
/// mirrors' `objects/info/alternates` (resolved against the mirror's own
/// `objects/`) and the remote URLs (resolved against git's working
/// directory), so a relative one points somewhere else.
pub(super) fn given_path(path: PathBuf) -> Result<PathBuf, String> {
    std::path::absolute(&path).map_err(|e| format!("could not resolve {}: {e}", path.display()))
}

/// In the primary checkout, whichever seat asks: `--git-common-dir` is the
/// shared git directory, as for the shot board (`shots::board::board_dir`).
pub(super) fn default_path() -> Result<PathBuf, String> {
    let cwd = std::env::current_dir().map_err(|e| format!("no working directory: {e}"))?;
    let cwd = cwd.to_string_lossy().replace('\\', "/");
    let common = crate::subprocess::git_query(
        &cwd,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
    .ok_or("not in a git repository: the corpus lives in the primary checkout")?;
    beside(&common).ok_or_else(|| format!("{common} has no checkout to hold the corpus"))
}

/// The corpus beside the shared git directory, in its checkout's root.
fn beside(common: &str) -> Option<PathBuf> {
    Path::new(common).parent().map(|root| root.join(DIR_NAME))
}

#[cfg(test)]
mod tests {
    use super::{beside, clearable, given_path};

    #[test]
    fn a_given_path_is_absolute_before_it_is_written_anywhere() {
        let given = given_path(std::path::PathBuf::from("target/corpus-x"))
            .expect("the working directory resolves");
        assert!(given.is_absolute(), "{}", given.display());
        assert!(given.ends_with("target/corpus-x"), "{}", given.display());
        let absolute = std::env::current_dir().expect("a working directory");
        assert_eq!(
            given_path(absolute.clone()).expect("an absolute path resolves"),
            absolute
        );
    }

    fn shown(common: &str) -> String {
        beside(common)
            .expect("a git directory sits in a checkout")
            .to_string_lossy()
            .replace('\\', "/")
    }

    /// The answer comes from the shared git directory alone, so every
    /// seat is pointed at the primary checkout's corpus.
    #[test]
    fn every_seat_is_pointed_at_the_same_corpus() {
        let from_seat = shown("C:/Users/x/IdeaProjects/platitude-gg/.git");
        assert_eq!(
            from_seat,
            "C:/Users/x/IdeaProjects/platitude-gg/.pgg-perf-corpus"
        );
        assert!(!from_seat.contains("/.claude/worktrees/"), "{from_seat}");
        assert_eq!(
            shown("/home/x/platitude-gg/.git"),
            from_seat.replace("C:/Users/x/IdeaProjects", "/home/x")
        );
    }

    #[test]
    fn force_will_not_delete_something_that_is_not_a_corpus() {
        assert!(clearable(std::path::Path::new("/tmp/.pgg-perf-corpus")).is_ok());
        assert!(
            clearable(std::path::Path::new("/home/x/platitude-gg")).is_err(),
            "a checkout is not a corpus"
        );
    }
}
