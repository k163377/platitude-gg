//! The bucket a worktree file row is routed by — the word the lists hand
//! QML (`models::nav`'s `Role::Bucket`) and QML hands back to the diff and
//! the stage presses, read here once.

use platitude_core::details::DiffTarget;
use platitude_core::stage::DiscardSide;

/// Which side of the worktree a file row is about, as its diff and its
/// stage presses address it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Routing {
    /// Unmerged: its diff is the working tree's, and nothing restores it
    /// until it is resolved.
    Conflicts,
    Unstaged,
    Untracked,
    Staged,
}

impl Routing {
    /// The word as the lists spell it; `None` for any other (a committed
    /// diff's `commit`, a caller's slip).
    pub fn of_word(word: &str) -> Option<Self> {
        Some(match word {
            "conflicts" => Self::Conflicts,
            "unstaged" => Self::Unstaged,
            "untracked" => Self::Untracked,
            "staged" => Self::Staged,
            _ => return None,
        })
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Conflicts => "conflicts",
            Self::Unstaged => "unstaged",
            Self::Untracked => "untracked",
            Self::Staged => "staged",
        }
    }

    /// The diff the row shows. A conflicted file shows its working-tree
    /// state; `orig_path` (empty for none) is a staged rename's source.
    pub fn diff_target(self, path: &str, orig_path: &str) -> DiffTarget {
        let path = path.to_string();
        match self {
            Self::Staged => DiffTarget::Staged {
                path,
                orig_path: super::wire::optional_text(orig_path).map(str::to_string),
            },
            Self::Untracked => DiffTarget::Untracked { path },
            Self::Conflicts | Self::Unstaged => DiffTarget::Unstaged { path },
        }
    }

    /// What a discard of the row throws away; none for a conflicted one,
    /// which git refuses to restore until told how it was resolved.
    pub fn discard_side(self) -> Option<DiscardSide> {
        match self {
            Self::Conflicts => None,
            Self::Unstaged => Some(DiscardSide::Unstaged),
            Self::Untracked => Some(DiscardSide::Untracked),
            Self::Staged => Some(DiscardSide::Staged),
        }
    }
}

/// The rows one file list of the pane shows (`NavSectionModel`'s run): a
/// heading's — where an untracked file counts as unstaged, while its
/// [`Routing`] keeps the real answer — or every row of another worktree's,
/// which no index of this window splits (`Whole`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    Conflicts,
    Unstaged,
    Staged,
    Whole,
}

impl Run {
    /// The run a list of this window's tree attaches by
    /// (`NavSectionModel.attachWorktree`); `None` for any other word —
    /// another worktree's list is the whole of it by its own door.
    pub fn of_word(word: &str) -> Option<Self> {
        Some(match word {
            "conflicts" => Self::Conflicts,
            "unstaged" => Self::Unstaged,
            "staged" => Self::Staged,
            _ => return None,
        })
    }

    /// The word, for a fold key and a memory report's name.
    pub fn word(self) -> &'static str {
        match self {
            Self::Conflicts => "conflicts",
            Self::Unstaged => "unstaged",
            Self::Staged => "staged",
            Self::Whole => "whole",
        }
    }
}

/// `<bucket>:<path>` — the one spelling of the key a file row is chosen,
/// walked and opened by in the pane. A commit's file sits in no bucket: it
/// is walked under an empty one (`FileRowWalk.readBucket`) and opened under
/// `commit` (`RepoPage.standDiff`).
pub fn file_key(bucket: &str, path: &str) -> String {
    format!("{bucket}:{path}")
}

/// A file row's key taken apart, as QML reads it (`GitFacts.fileOfKey`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeyedFile {
    pub bucket: String,
    pub path: String,
}

impl super::wire::Record for KeyedFile {
    fn to_map(&self) -> qtbridge::qtbridge_type_lib::QVariantMap {
        super::wire::Fields::new()
            .put("bucket", &self.bucket)
            .put("path", &self.path)
            .done()
    }

    fn from_map(map: &qtbridge::qtbridge_type_lib::QVariantMap) -> Option<Self> {
        Some(Self {
            bucket: super::wire::field(map, "bucket")?,
            path: super::wire::field(map, "path")?,
        })
    }
}

/// The bucket and the path back out of [`file_key`]: the first colon
/// divides — buckets hold none, paths may. `None` for a key no colon
/// divides.
pub fn file_of_key(key: &str) -> Option<(&str, &str)> {
    key.split_once(':')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bucket_reads_back_from_its_word_and_no_other_does() {
        for routing in [
            Routing::Conflicts,
            Routing::Unstaged,
            Routing::Untracked,
            Routing::Staged,
        ] {
            assert_eq!(Routing::of_word(routing.word()), Some(routing));
        }
        assert_eq!(Routing::of_word("commit"), None);
        assert_eq!(Routing::of_word("whole"), None);
        assert_eq!(Routing::of_word(""), None);
    }

    #[test]
    fn a_list_attaches_by_its_heading_alone() {
        for run in [Run::Conflicts, Run::Unstaged, Run::Staged] {
            assert_eq!(Run::of_word(run.word()), Some(run));
        }
        assert_eq!(Run::of_word("whole"), None, "another worktree's door");
        assert_eq!(Run::of_word("untracked"), None, "a bucket, not a heading");
        assert_eq!(Run::of_word(""), None);
    }

    #[test]
    fn a_file_key_comes_apart_at_its_first_colon() {
        let key = file_key("staged", "dir/a:b.txt");
        assert_eq!(key, "staged:dir/a:b.txt");
        assert_eq!(file_of_key(&key), Some(("staged", "dir/a:b.txt")));
        assert_eq!(file_of_key("no-colon"), None);
    }

    #[test]
    fn a_conflicted_row_shows_the_working_tree_and_restores_nothing() {
        assert_eq!(
            Routing::Conflicts.diff_target("f.txt", ""),
            DiffTarget::Unstaged {
                path: "f.txt".into()
            }
        );
        assert_eq!(Routing::Conflicts.discard_side(), None);
        assert_eq!(
            Routing::Staged.diff_target("new.txt", "old.txt"),
            DiffTarget::Staged {
                path: "new.txt".into(),
                orig_path: Some("old.txt".into())
            }
        );
    }
}
