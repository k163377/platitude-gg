//! The film's builds: each side's release with the film verb in, built in
//! this tree and kept apart (`crate::side::keep`) — base's once per base,
//! the seat's once per state of its tree — so a film whose sources have
//! not moved plays without building, and `verify-ui --side base` runs
//! base's without moving the tree.
//!
//! **The tree is borrowed for a build and given back right after it**: the
//! film verb goes in before the build and comes out after it, passed or
//! failed; for base's, the tree stands at base for the build alone, with
//! the place to come back to written down first ([`side::moved_mark`]).
//! **One film at a time in a tree** ([`hold`]): a second film waits for the
//! first, and finds the tree given back. The system lets go of a cut-off
//! film's hold, and the next film finds what it left and puts it back
//! first ([`restore`]).
//!
//! **A tree holding changes not committed is not moved to base**: they
//! would ride along into base's build. The session commits first; its
//! branch keeps the work while the tree stands at base.
//!
//! **Each build links its own Qt and runs on its own toolchain**: base's
//! read off base's commit, as a build of another commit does
//! (`perf::build::pins`), and named to the build — a process asks the
//! tree's Qt once (`qt::chosen`), and the tree is not base's for long.

use std::path::Path;
use std::process::Command;

use crate::side::{self, Key, Side};

/// This tree, held for one film; waited for while another film holds it.
pub(super) fn hold(root: &Path) -> Result<crate::locks::Locked, String> {
    let dir = root.join("target").join("film");
    std::fs::create_dir_all(&dir).map_err(|e| format!("making {}: {e}", dir.display()))?;
    let path = dir.join("tree.lock");
    let file = crate::locks::open(&path)?;
    match file.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => {
            println!("film: another film holds this tree — waiting for it to give the tree back");
            file.lock()
                .map_err(|e| format!("could not lock {}: {e}", path.display()))?;
        }
        Err(std::fs::TryLockError::Error(e)) => {
            return Err(format!("could not lock {}: {e}", path.display()));
        }
    }
    Ok(crate::locks::Locked::new(file))
}

/// Whether a film has the tree: its verb is in, or the tree stands at base
/// for its build.
pub(crate) fn borrowed(root: &Path) -> bool {
    super::inject::injected(root) || side::moved_mark(root).exists()
}

/// A tree a cut-off film left, given back: off base, the film verb out.
/// Under [`hold`]: a film that holds the tree is not cut off.
pub(super) fn restore(root: &Path) -> Result<(), String> {
    if side::moved_mark(root).is_file() {
        println!("film: a build was cut off with this tree at base — putting it back first");
        put_back(root)?;
    }
    if super::inject::injected(root) {
        super::inject::take_out(root)?;
        println!("film: the film verb a cut-off build left in this tree is out");
    }
    Ok(())
}

/// base's build, made first when none is kept for this base, film verb and
/// Qt.
pub(super) fn base(root: &Path) -> Result<(), String> {
    let base = side::base_commit(root)?;
    let short: String = base.chars().take(9).collect();
    let show = |path: &str| {
        crate::subprocess::git_query(
            &root.to_string_lossy(),
            &["show", &format!("{base}:{path}")],
        )
    };
    // The Qt a build links is the version it is asked for (`qt::of_version`).
    let qt_pin = crate::qt::pinned_at(&show)
        .ok_or_else(|| format!("base {short} pins no Qt ({})", crate::qt::PIN))?;
    let key = Key {
        source: base.clone(),
        film: super::inject::version(),
        qt: qt_pin.clone(),
    };
    if side::kept(root, Side::Base).is_some_and(|(kept, _)| kept == key) {
        println!("film: base {short} — the build kept for it plays");
        return Ok(());
    }
    let changed = git(root, &["status", "--porcelain"])?;
    if !changed.is_empty() {
        return Err(format!(
            "base {short} is built in this tree, set at base for the build and put back after it, \
             and the tree holds changes not committed, which would ride along into base's build: \
             commit them first (the branch keeps them while the tree stands at base)\n{changed}"
        ));
    }
    let toolchain = crate::toolchain::pinned_at(&show).ok_or_else(|| {
        format!(
            "base {short} pins no Rust toolchain ({})",
            crate::toolchain::PIN
        )
    })?;
    let qt = crate::qt::of_version(&qt_pin)?;
    let back = match git(root, &["symbolic-ref", "-q", "--short", "HEAD"]) {
        Ok(branch) => format!("branch {branch}"),
        Err(_) => format!("detached {}", git(root, &["rev-parse", "HEAD"])?),
    };
    let mark = side::moved_mark(root);
    if let Some(dir) = mark.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("making {}: {e}", dir.display()))?;
    }
    std::fs::write(&mark, &back).map_err(|e| format!("writing {}: {e}", mark.display()))?;
    println!("film: base {short} — built in this tree, set at base for the build (once per base)");
    let built = git(root, &["switch", "-q", "--detach", &base])
        .and_then(|_| build_kept(root, Side::Base, &key, &qt, Some(&toolchain)));
    let put = put_back(root);
    match (built, put) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(e), Ok(())) | (Ok(()), Err(e)) => Err(e),
        (Err(built), Err(put)) => Err(format!(
            "{built}\nand the tree was not put back: {put} — `{}` tries again",
            super::RESTORE.line()
        )),
    }
}

/// The build of `side` — the seat, or a candidate — from this tree as it
/// stands, made first when none is kept for that tree, film verb and Qt.
pub(super) fn here(root: &Path, side: Side) -> Result<(), String> {
    let qt = crate::qt::this_tree()?;
    let key = Key {
        source: tree_as_it_stands(root)?,
        film: super::inject::version(),
        qt: qt.version.clone(),
    };
    if side::kept(root, side).is_some_and(|(kept, _)| kept == key) {
        println!(
            "film: {} — the build kept for this tree plays",
            side.shown()
        );
        return Ok(());
    }
    build_kept(root, side, &key, &qt, None)
}

/// The tree with the film verb in, built against `qt` (on `toolchain`, or
/// this process's), and the build kept for `side`; the film verb comes out
/// whatever the build answers.
fn build_kept(
    root: &Path,
    side: Side,
    key: &Key,
    qt: &crate::qt::Qt,
    toolchain: Option<&str>,
) -> Result<(), String> {
    super::inject::put_in(root)?;
    let built = qt.path().and_then(|path| {
        crate::app_build::app_binary(
            root,
            &path,
            crate::app_build::BuildEnv {
                qmake: Some(qt.qmake.as_path()),
                toolchain,
                unset: &[],
            },
            true,
            &[],
        )
    });
    let out = super::inject::take_out(root);
    let kept = side::keep(root, side, &built?, key);
    out?;
    kept.map(|_| ())
}

/// The tree's identity as it stands, changes not committed and files not
/// yet added included (what .gitignore leaves out is no source): the tree
/// id git would write for it, from a copy of the index so the real one is
/// left as it was.
fn tree_as_it_stands(root: &Path) -> Result<String, String> {
    let index = git(
        root,
        &["rev-parse", "--path-format=absolute", "--git-path", "index"],
    )?;
    let copy = root.join("target").join("film").join("tree-index");
    if let Some(dir) = copy.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("making {}: {e}", dir.display()))?;
    }
    // Dated as the index is: git looks into a file whose stat is the
    // entry's only where the index is no newer than the file, so a copy
    // dated when it was made hides an edit of the same size made in the
    // moment the index was written. The date is read before the bytes, so
    // an index rewritten under this only makes git look into more files,
    // and set by hand: `std::fs::copy` keeps it on Windows and not on Linux.
    std::fs::metadata(&index)
        .and_then(|index| index.modified())
        .and_then(|written| {
            std::fs::copy(&index, &copy)?;
            std::fs::File::options()
                .write(true)
                .open(&copy)?
                .set_modified(written)
        })
        .map_err(|e| format!("copying the index {index} to {}: {e}", copy.display()))?;
    let with_copy = |args: &[&str]| {
        run(Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .env("GIT_INDEX_FILE", &copy))
    };
    with_copy(&["add", "-A"])?;
    with_copy(&["write-tree"])
}

/// The film verb out and the tree back on what the mark names.
fn put_back(root: &Path) -> Result<(), String> {
    let mark = side::moved_mark(root);
    let Ok(back) = std::fs::read_to_string(&mark) else {
        return Ok(());
    };
    if super::inject::injected(root) {
        super::inject::take_out(root)?;
    }
    match back.trim().split_once(' ') {
        Some(("branch", branch)) => git(root, &["switch", "-q", branch])?,
        Some(("detached", commit)) => git(root, &["switch", "-q", "--detach", commit])?,
        _ => return Err(format!("{} names no place: {back}", mark.display())),
    };
    std::fs::remove_file(&mark).map_err(|e| format!("removing {}: {e}", mark.display()))
}

/// git's answer in `root`, trimmed, or why it said no.
fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    run(Command::new("git").arg("-C").arg(root).args(args))
}

fn run(command: &mut Command) -> Result<String, String> {
    let out = command
        .output()
        .map_err(|e| format!("starting {command:?}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{command:?} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::{base, restore, tree_as_it_stands};
    use crate::side;

    fn git(dir: &std::path::Path, args: &[&str]) -> String {
        super::git(dir, args).expect("git answers")
    }

    /// A throwaway repository with main and a branch one commit past it,
    /// checked out on the branch.
    fn branched(name: &str) -> crate::yard::Yard {
        let yard = crate::yard::Yard::new(name);
        git(&yard, &["init", "-q", "-b", "main"]);
        git(&yard, &["config", "user.email", "x@y"]);
        git(&yard, &["config", "user.name", "x"]);
        git(&yard, &["config", "commit.gpgsign", "false"]);
        git(&yard, &["config", "core.autocrlf", "false"]);
        std::fs::write(yard.join("a.txt"), "main\n").expect("a file");
        std::fs::write(yard.join(crate::qt::PIN), "6.12.0\n").expect("a Qt pin");
        git(&yard, &["add", "a.txt", crate::qt::PIN]);
        git(&yard, &["commit", "-q", "-m", "main"]);
        git(&yard, &["switch", "-q", "-c", "worktree-x"]);
        std::fs::write(yard.join("a.txt"), "seat\n").expect("a file");
        git(&yard, &["commit", "-q", "-am", "seat"]);
        assert_eq!(
            git(&yard, &["rev-parse", "--show-toplevel"])
                .replace('\\', "/")
                .to_lowercase(),
            yard.to_string_lossy().replace('\\', "/").to_lowercase(),
            "the throwaway repository is its own"
        );
        yard
    }

    /// A tree with changes not committed is not moved to base, and is left
    /// as it was.
    #[test]
    fn a_tree_with_changes_not_committed_is_not_moved() {
        let yard = branched("film-base-dirty");
        std::fs::write(yard.join("a.txt"), "work\n").expect("a change");
        let refused = base(&yard).expect_err("refused");
        assert!(refused.contains("a.txt"), "{refused}");
        assert_eq!(
            git(&yard, &["symbolic-ref", "--short", "HEAD"]),
            "worktree-x"
        );
        assert_eq!(
            std::fs::read_to_string(yard.join("a.txt")).expect("read"),
            "work\n"
        );
        assert!(!side::moved_mark(&yard).exists());
    }

    /// A tree a cut-off build left at base goes back to its branch, and the
    /// mark goes with it.
    #[test]
    fn a_tree_left_at_base_goes_back_to_its_branch() {
        let yard = branched("film-base-left");
        let base = side::base_commit(&yard).expect("a base");
        git(&yard, &["switch", "-q", "--detach", &base]);
        let mark = side::moved_mark(&yard);
        std::fs::create_dir_all(mark.parent().expect("a parent")).expect("the mark's dir");
        std::fs::write(&mark, "branch worktree-x").expect("the mark");
        assert!(super::borrowed(&yard));
        restore(&yard).expect("puts back");
        assert_eq!(
            git(&yard, &["symbolic-ref", "--short", "HEAD"]),
            "worktree-x"
        );
        assert_eq!(
            std::fs::read_to_string(yard.join("a.txt")).expect("read"),
            "seat\n"
        );
        assert!(!mark.exists());
        assert!(!super::borrowed(&yard));
    }

    /// An edit of the same size, made in the moment the index was written,
    /// moves the tree's identity too: the copy of the index says when the
    /// index was written, and not when it was copied.
    #[test]
    fn an_edit_the_stat_does_not_show_still_names_another_tree() {
        let yard = branched("film-tree-racy");
        // On Linux the rewrite below moves the file's change time, which
        // git reads beside the rest.
        git(&yard, &["config", "core.trustctime", "false"]);
        let then = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        let dated = |file: &str| {
            std::fs::File::options()
                .write(true)
                .open(yard.join(file))
                .and_then(|file| file.set_modified(then))
                .expect("a date");
        };
        dated("a.txt");
        git(&yard, &["add", "a.txt"]);
        dated(".git/index");
        let seat = tree_as_it_stands(&yard).expect("an id");
        std::fs::write(yard.join("a.txt"), "work\n").expect("a change of the same size");
        dated("a.txt");
        assert_ne!(tree_as_it_stands(&yard).expect("an id"), seat);
    }

    /// The tree's identity moves with a change not committed and with a
    /// file not yet added, not with an ignored one, and leaves the real
    /// index as it was.
    #[test]
    fn the_tree_as_it_stands_is_named_by_what_it_holds() {
        let yard = branched("film-tree-id");
        std::fs::write(yard.join(".gitignore"), "target/\nignored.txt\n").expect("an ignore");
        git(&yard, &["add", ".gitignore"]);
        git(&yard, &["commit", "-q", "-m", "ignore"]);
        let clean = tree_as_it_stands(&yard).expect("an id");
        assert_eq!(clean, git(&yard, &["rev-parse", "HEAD^{tree}"]));
        std::fs::write(yard.join("ignored.txt"), "x").expect("an ignored file");
        assert_eq!(tree_as_it_stands(&yard).expect("an id"), clean);
        std::fs::write(yard.join("new.txt"), "x").expect("a new file");
        let added = tree_as_it_stands(&yard).expect("an id");
        assert_ne!(added, clean);
        std::fs::write(yard.join("a.txt"), "work\n").expect("a change");
        assert_ne!(tree_as_it_stands(&yard).expect("an id"), added);
        assert_eq!(
            git(&yard, &["status", "--porcelain", "--", "new.txt"]),
            "?? new.txt",
            "the real index is left as it was"
        );
    }
}
