//! What bounds a directory that every run adds to: the newest stand, and
//! whoever adds one takes the older away.

use std::fs::DirEntry;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Takes away all but the newest `kept` of what `counted` answers for in
/// `dir`, files and whole directories alike, by when each was last
/// written. Silent: one that will not go — somebody is reading it — is
/// the next call's.
pub(crate) fn keep(dir: &Path, kept: usize, counted: impl Fn(&DirEntry) -> bool) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut standing: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter(counted)
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    standing.sort();
    let over = standing.len().saturating_sub(kept);
    for (_, old) in standing.into_iter().take(over) {
        let _ = if old.is_dir() {
            std::fs::remove_dir_all(old)
        } else {
            std::fs::remove_file(old)
        };
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::keep;
    use crate::yard::Yard;

    /// The names sort the other way round from the ages, and what is not
    /// counted is the oldest of all.
    #[test]
    fn the_newest_of_what_is_counted_stand() {
        let yard = Yard::new("newest");
        let written = |name: &str, at: u64| {
            std::fs::File::create(yard.join(name))
                .and_then(|file| {
                    file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(at))
                })
                .expect("a file of a given age");
        };
        written("other", 1);
        written("run-d", 2);
        written("run-c", 3);
        written("run-b", 4);
        written("run-a", 5);
        let counted =
            |entry: &std::fs::DirEntry| entry.file_name().to_string_lossy().starts_with("run-");

        keep(&yard, 4, counted);
        assert!(yard.join("run-d").exists(), "four of four stand");
        keep(&yard, 2, counted);

        let mut left: Vec<String> = std::fs::read_dir(&*yard)
            .expect("the yard")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, ["other", "run-a", "run-b"]);
        keep(&yard.join("nowhere"), 0, counted);
    }
}
