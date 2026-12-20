//! The files the engine's answers are written to as containers, and what
//! runs in them, are ended: beside the gate's logs, each under the name of
//! what was ended, since several are ended at once and a person may ask of
//! any of them. A step's log is written over by the next gate's; nothing
//! writes over these, so taking a name for one takes the older away
//! ([`file`]).

use std::path::{Path, PathBuf};

/// What a removal said, by the container.
pub(super) const REMOVE: &str = "linux-remove-";

/// What the engine lists after a removal it refused, by the container.
pub(super) const ASKED: &str = "linux-asked-";

/// A stop's account, by the step's mark.
pub(super) const STOP: &str = "linux-stop-";

/// How many of each kind stand beside the one being written. A red gate
/// leaves a stop or two for each step it had running in a container, so
/// these are the last several red gates'; a green one leaves a removal
/// and no stop, which is why the kinds are counted apart.
const KEPT: usize = 100;

/// The file for an answer of `kind` about `what`, all but the newest
/// [`KEPT`] of that kind taken away first.
pub(super) fn file(logs: &Path, kind: &str, what: &str) -> PathBuf {
    crate::newest::keep(logs, KEPT, |entry| {
        entry.file_name().to_string_lossy().starts_with(kind)
    });
    logs.join(format!("{kind}{what}.txt"))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::{ASKED, KEPT, REMOVE, STOP, file};
    use crate::yard::Yard;

    /// What every gate leaves never pushes out a stop's account, and the
    /// logs beside them are no answer.
    #[test]
    fn the_newest_of_each_kind_stand() {
        let logs = Yard::new("linux-answers");
        let written = |path: std::path::PathBuf, at: usize| {
            let at = Duration::from_secs(u64::try_from(at).expect("a time"));
            std::fs::File::create(&path)
                .and_then(|file| file.set_modified(SystemTime::UNIX_EPOCH + at))
                .expect("a file of a given age");
            path
        };
        let log = written(logs.join("linux-00.log"), 0);
        let stop = written(file(&logs, STOP, "1758-40-linux-03"), 0);
        let asked = written(file(&logs, ASKED, "quiet_hopper"), 0);
        let removals: Vec<_> = (0..KEPT + 2)
            .map(|gate| written(file(&logs, REMOVE, &format!("gate-{gate}")), gate))
            .collect();

        file(&logs, REMOVE, "gate-next");

        let standing = removals.iter().filter(|file| file.exists()).count();
        assert_eq!(standing, KEPT);
        assert!(!removals[1].exists(), "the oldest went");
        for other in [&log, &stop, &asked] {
            assert!(other.exists(), "{} was taken", other.display());
        }
    }
}
