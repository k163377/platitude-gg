pragma Singleton
import QtQuick
import platitude

/// A verb's file argument, `<path>` or `<bucket>:<path>`, taken apart as a row's key is (`GitFacts.fileOfKey`), the
/// bucket left out where the head names none: only a bucket's word counts as one (`staged` / `unstaged` / `untracked`
/// / `conflicts`), so a path with a colon still opens, in `unstaged`.
QtObject {
    /// The file the argument names, as `{ bucket, path }`.
    function read(arg) {
        const keyed = GitFacts.fileOfKey("" + arg)
        const named = keyed !== undefined
            && ["staged", "unstaged", "untracked", "conflicts"].indexOf(keyed.bucket) >= 0
        return named ? { "bucket": keyed.bucket, "path": keyed.path } : { "bucket": "unstaged", "path": "" + arg }
    }
}
