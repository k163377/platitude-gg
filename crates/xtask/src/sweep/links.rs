//! Two names of one file, as cargo leaves them: it hard-links what it
//! lifts out of a unit. Asked by the sweep and by a task runner stepping
//! out of its build slot (`land::slot`), so it reads nothing of the sweep
//! (反映前テストの機械化.md §依存木).

use std::path::Path;

/// Whether two names are one file: the same length, written at the same
/// moment, which the two names of a hard link read alike.
pub(crate) fn same_file(one: &Path, other: &Path) -> bool {
    let (Ok(one), Ok(other)) = (std::fs::metadata(one), std::fs::metadata(other)) else {
        return false;
    };
    match (one.modified(), other.modified()) {
        (Ok(at), Ok(also)) => one.len() == other.len() && at == also,
        _ => false,
    }
}
