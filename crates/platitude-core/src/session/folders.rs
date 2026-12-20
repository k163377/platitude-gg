//! Keeps the pane's reads of a worktree apart from a write that takes its
//! folder, a move or a removal: Windows renames and deletes no folder a git
//! stands in (`process::family`). The write waits out the reads standing in
//! the folder ([`Folders::clear`]), and a read asked before the write is
//! over waits for it ([`Folders::ask`]), to read the folder where it went —
//! or find it gone, as any read of a removed worktree does.
//!
//! No gate of an ask (`session::asks`): which of the pane's reads runs is
//! `latest.carried`'s, `DiffEpoch`'s and `Rereads`' to say, and one stopped
//! there ends its git before it leaves the folder. The reads the other
//! worktrees' rows are made of are kept out of the write by their own gate
//! (`RepoSession::carried_pass`, `Coalesce::hold`).

use std::sync::Weak;

use tokio::sync::{OwnedRwLockReadGuard, OwnedRwLockWriteGuard, RwLock};

use super::*;

/// One folder's lock: shared by the reads standing in it, held alone by a
/// write that takes it. It holds where the folder went, for the reads asked
/// of it before; `None` while no move has taken it. A waiting write goes
/// before the reads that come to the lock after it, so a stream of them does
/// not keep it out.
type Lock = RwLock<Option<Folder>>;

/// The folders asked of or being taken, by [`same_path_key`].
#[derive(Default)]
pub(super) struct Folders(Mutex<HashMap<String, Weak<Lock>>>);

/// A folder as a read asked for it ([`Folders::ask`]): the same one wherever
/// moves take it from there.
#[derive(Clone)]
pub(super) struct Folder {
    path: PathBuf,
    lock: Arc<Lock>,
}

impl Folder {
    /// Whether both asks are of one folder: for one path, with no move of it
    /// between them.
    pub(super) fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.lock, &other.lock)
    }

    /// Stands the read in the folder where it is, once no write has it.
    pub(super) async fn stand(mut self) -> Stand {
        loop {
            let held = self.lock.read_owned().await;
            let Some(went) = held.clone() else {
                return Stand {
                    at: self.path,
                    _held: held,
                };
            };
            self = went;
        }
    }
}

/// One read's stand in a folder: no write takes the folder until it is let
/// go.
pub(super) struct Stand {
    at: PathBuf,
    _held: OwnedRwLockReadGuard<Option<Folder>>,
}

impl Stand {
    /// The folder, as its path is now.
    pub(super) fn at(&self) -> &Path {
        &self.at
    }
}

/// A folder no read stands in, for the write that takes it; dropped unmoved,
/// the reads that waited look for it where it was.
pub(super) struct Cleared<'a> {
    folders: &'a Folders,
    from: PathBuf,
    held: OwnedRwLockWriteGuard<Option<Folder>>,
}

impl Cleared<'_> {
    /// The folder went to `to`: the reads asked of it go there. One asked
    /// for its old path from here on is not of this folder. The lock it has
    /// there is taken up here, so a further move of it misses none of them.
    pub(super) fn went(mut self, to: PathBuf) {
        relock(&self.folders.0).remove(&key(&self.from));
        *self.held = Some(self.folders.ask(to));
    }
}

impl Folders {
    /// The folder at `path`, for a read to stand in ([`Folder::stand`]).
    /// Called where the read is asked for, never in its task: the task first
    /// runs when it may, and a move over by then has left nothing at `path`.
    pub(super) fn ask(&self, path: PathBuf) -> Folder {
        let lock = self.lock_of(&path);
        Folder { path, lock }
    }

    /// Waits until no read stands in `folder` and keeps the next ones out
    /// until what it answers is let go.
    pub(super) async fn clear(&self, folder: PathBuf) -> Cleared<'_> {
        let held = self.lock_of(&folder).write_owned().await;
        Cleared {
            folders: self,
            from: folder,
            held,
        }
    }

    fn lock_of(&self, folder: &Path) -> Arc<Lock> {
        let mut folders = relock(&self.0);
        folders.retain(|_, lock| lock.strong_count() > 0);
        let key = key(folder);
        if let Some(lock) = folders.get(&key).and_then(Weak::upgrade) {
            return lock;
        }
        let lock = Arc::new(Lock::default());
        folders.insert(key, Arc::downgrade(&lock));
        lock
    }
}

fn key(folder: &Path) -> String {
    same_path_key(&folder.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use std::task::Poll;

    use super::*;
    use crate::wait::{bounded, poll_once};

    /// What `future` answers without waiting.
    fn at_once<T>(future: impl Future<Output = T>) -> T {
        match poll_once(&mut Box::pin(future)) {
            Poll::Ready(answer) => answer,
            Poll::Pending => panic!("nothing is in its way"),
        }
    }

    #[tokio::test]
    async fn a_move_waits_for_the_reads_of_its_own_folder() {
        let folders = Folders::default();
        let here = at_once(folders.ask("/work/a".into()).stand());
        let _elsewhere = at_once(folders.ask("/work/b".into()).stand());
        let mut clear = Box::pin(folders.clear("/work/a".into()));
        assert!(poll_once(&mut clear).is_pending(), "a read stands there");
        drop(here);
        drop(bounded("the folder cleared", clear).await);
    }

    /// A read asked while the move waits goes behind it: to where the folder
    /// went, or, the move refused, to where it still is.
    #[tokio::test]
    async fn a_read_asked_behind_a_move_stands_where_the_folder_is() {
        let folders = Folders::default();
        for (moved, stands) in [(true, "/work/b"), (false, "/work/a")] {
            let before = at_once(folders.ask("/work/a".into()).stand());
            let mut clear = Box::pin(folders.clear("/work/a".into()));
            assert!(poll_once(&mut clear).is_pending());
            let mut behind = Box::pin(folders.ask("/work/a".into()).stand());
            assert!(poll_once(&mut behind).is_pending(), "the move goes first");
            drop(before);
            let cleared = bounded("the folder cleared", clear).await;
            assert!(poll_once(&mut behind).is_pending(), "the move is at it");
            if moved {
                cleared.went("/work/b".into());
            } else {
                drop(cleared);
            }
            let stand = bounded("the read behind the move", behind).await;
            assert_eq!(stand.at(), Path::new(stands));
        }
    }

    /// However late a read comes to its folder, and however often, it stands
    /// where the moves since its ask have taken it; the path it was asked by
    /// is no longer that folder's.
    #[tokio::test]
    async fn a_read_stands_where_the_moves_since_its_ask_took_the_folder() {
        let folders = Folders::default();
        let asked = folders.ask("/work/a".into());
        assert!(asked.same(&folders.ask("/work/a".into())));
        at_once(folders.clear("/work/a".into())).went("/work/b".into());
        at_once(folders.clear("/work/b".into())).went("/work/c".into());
        assert_eq!(at_once(asked.clone().stand()).at(), Path::new("/work/c"));
        at_once(folders.clear("/work/c".into())).went("/work/d".into());
        assert_eq!(at_once(asked.clone().stand()).at(), Path::new("/work/d"));
        assert!(!asked.same(&folders.ask("/work/a".into())));
    }

    /// Renamed and renamed back while a read waits: it follows each move
    /// once, and a read of the first path made anew is its own.
    #[tokio::test]
    async fn a_read_follows_a_folder_renamed_back() {
        let folders = Folders::default();
        let away = at_once(folders.clear("/work/a".into()));
        let mut behind = Box::pin(folders.ask("/work/a".into()).stand());
        assert!(poll_once(&mut behind).is_pending());
        away.went("/work/b".into());
        let back = at_once(folders.clear("/work/b".into()));
        assert!(poll_once(&mut behind).is_pending(), "the second move");
        back.went("/work/a".into());
        let stand = bounded("the read behind both", behind).await;
        assert_eq!(stand.at(), Path::new("/work/a"));
        let mut again = Box::pin(folders.clear("/work/a".into()));
        assert!(
            poll_once(&mut again).is_pending(),
            "and stands in the folder as any read"
        );
    }
}
