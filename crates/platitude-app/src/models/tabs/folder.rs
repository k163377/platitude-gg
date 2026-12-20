//! A folder as the strip knows it, and whether two are one.

use std::path::Path;

/// A folder the strip was given: one asked for, one git answered with, one the
/// last session's tab stood in. [`Self::at`] is the way in, and a tab's row
/// keeps the two halves (`TabItem`).
///
/// Whether two are one is [`Self::same`]'s to say, not their paths': each road
/// in spells one folder differently.
#[derive(Debug, Clone)]
pub(super) struct Folder {
    /// As the screen spells it (`urlpath::shown_path`).
    pub(super) path: String,
    /// Which folder the path led to as it came in (`repo::open_key`), kept
    /// rather than asked for again: the strip is the Qt thread's, and a tab's
    /// folder on a share that does not answer would hold the window each time
    /// another folder is looked for among the tabs. A folder renamed, or a
    /// link led elsewhere, outside the app is not followed; a worktree the app
    /// renames comes in anew (`TabsModel::follow_tab_worktree`).
    pub(super) key: String,
}

impl Folder {
    /// The folder at `path`, waiting on the disk it is on.
    pub(super) fn at(path: &str) -> Self {
        Self {
            path: crate::urlpath::shown_path(path),
            key: platitude_core::repo::open_key(path)
                .to_string_lossy()
                .into_owned(),
        }
    }

    /// Whether the two are one folder. One path is one folder whatever the
    /// keys: where nothing stood as it came in, the key is the path as spelled.
    pub(super) fn same(&self, other: &Self) -> bool {
        self.key == other.key || self.path == other.path
    }

    /// Whether this one lies under `outer`.
    pub(super) fn under(&self, outer: &Self) -> bool {
        !self.same(outer) && Path::new(&self.key).starts_with(&outer.key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The key is the disk's while the folder stands and the path's own while
    /// it does not (`repo::open_key`), and the folder is one all along.
    #[test]
    fn a_folder_is_itself_before_it_is_made_and_after_it_goes() {
        let dir = crate::temp::root().join(format!("pgg-strip-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.to_string_lossy().into_owned();
        let before = Folder::at(&path);
        std::fs::create_dir_all(&dir).expect("a folder");
        let there = Folder::at(&path);
        std::fs::remove_dir_all(&dir).expect("the folder goes");
        let after = Folder::at(&path);

        assert!(before.same(&there));
        assert!(there.same(&after));
    }
}
