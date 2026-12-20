//! Where the task runner's throwaway trees go — demo repositories,
//! verify-ui runs, a container run's host folder, the claims on them,
//! test trees: the primary checkout's `target/tmp`, one folder every seat
//! shares. It is inside the project the virus scanner is told to leave
//! alone, and `target/` is ignored, so the primary's status stays clean.
//! A `cargo clean` in the primary takes all of it — the runs standing, the
//! claims, the templates and the trees a person kept (`verify::keep`).
//! The Write / Edit hooks do not count a write in here as one into the
//! primary checkout (`hook::seat::in_throwaway_trees`).
//!
//! In the container it is the container's own `/tmp`: `/work` is the
//! host's checkout across a mount, where a rename is not atomic and what a
//! run leaves would land on the host.
//!
//! The folder sits inside the primary checkout, so git that looks for a
//! repository from a folder there that holds none finds the primary —
//! `main`. What starts such a git carries [`stop_git_above`].

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// The folder the trees go in, made once per process.
pub(crate) fn root() -> &'static Path {
    static MADE: OnceLock<()> = OnceLock::new();
    let root = place();
    MADE.get_or_init(|| {
        // A folder that cannot be made fails the first write into it, which
        // names the path.
        let _ = std::fs::create_dir_all(root);
    });
    root
}

/// Where [`root`] is, without making it — for the readers that only ask
/// whether a path is in there (`hook::seat`).
pub(crate) fn place() -> &'static Path {
    static PLACE: OnceLock<PathBuf> = OnceLock::new();
    PLACE.get_or_init(|| {
        if std::env::var_os(crate::linux::environment::IN_CONTAINER).is_some() {
            std::env::temp_dir()
        } else {
            in_the_primary()
        }
    })
}

/// The primary checkout's `target/tmp`, found from the tree this runner
/// was built in — not the working directory, which a gate test points at
/// a sandbox repository. A tree in no repository is its own primary.
fn in_the_primary() -> PathBuf {
    let workspace = crate::tree::workspace_root();
    let primary = crate::tree::primary_root(&workspace.to_string_lossy()).unwrap_or(workspace);
    let root = primary.join("target").join("tmp");
    // One spelling, with the platform's separators: the `.git` file a seat
    // reads its primary from writes forward slashes, and the path is handed
    // to git as a ceiling.
    std::path::absolute(&root).unwrap_or(root)
}

/// Keeps git from looking above [`root`], and above `run` where that
/// stands elsewhere, for a repository, so a folder in either that holds
/// none is not one. Children inherit it, so it is set on what starts the
/// git: the app a verify-ui run drives, whose working directory (`run`, a
/// seat's own `target` under `--shot-dir`) and the folders the
/// open-refused verbs hand it hold no repository (`verify::child`; every
/// git the app starts inherits it),
/// and the gate's integration tests (`tests/gate/support.rs`,
/// `Sandbox::env`, which spells the place again by hand). `clone` /
/// `init` look for no repository, so a preset's git needs no ceiling; a
/// `shipped` / `package` stand's app runs only `git --version`. A new
/// door that starts a git which looks for a repository takes this too.
pub(crate) fn stop_git_above<'a>(command: &'a mut Command, run: &Path) -> &'a mut Command {
    command.env("GIT_CEILING_DIRECTORIES", ceilings(run))
}

/// The folders git is to look neither in nor above. It always looks in
/// the one it starts in, so the folder over `run` is named.
fn ceilings(run: &Path) -> OsString {
    let over = std::path::absolute(run)
        .ok()
        .and_then(|run| run.parent().map(Path::to_path_buf));
    std::env::join_paths([Some(root().to_path_buf()), over].into_iter().flatten())
        // A path with the list's own separator in it cannot be listed.
        .unwrap_or_else(|_| root().into())
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    /// A run's folder may stand in a checkout outside the throwaway one
    /// (`verify-ui --shot-dir target/…`, every run of a film), and a folder
    /// it makes there is no repository all the same.
    #[test]
    fn git_finds_no_repository_around_a_run_wherever_the_run_stands() {
        let checkout = crate::yard::Yard::new("ceiling");
        let mut init = Command::new("git");
        init.args(["init", "--quiet"]).arg(&*checkout);
        assert!(init.status().expect("git init").success());
        let run = checkout.join("target/shots/1");
        let notes = run.join("picked").join("notes");
        std::fs::create_dir_all(&notes).expect("a folder in the run's");
        let top = |from: &std::path::Path| {
            let mut asked = Command::new("git");
            asked
                .args(["rev-parse", "--show-toplevel"])
                .current_dir(from);
            super::stop_git_above(&mut asked, &run);
            asked.output().expect("git answers")
        };
        for from in [&run, &notes] {
            let said = top(from);
            assert!(
                !said.status.success(),
                "git found {} from {}",
                String::from_utf8_lossy(&said.stdout).trim(),
                from.display()
            );
        }
        // What stands above the run is out of reach, not git itself.
        assert!(top(&checkout).status.success());
    }

    /// From a seat or from the primary itself, the one folder is the
    /// primary's: a seat's own `target` would split the claims and the
    /// templates by seat.
    #[test]
    fn the_folder_is_the_primary_checkouts_target_tmp() {
        if std::env::var_os(crate::linux::environment::IN_CONTAINER).is_some() {
            return;
        }
        let place = super::place();
        assert!(place.ends_with("target/tmp"), "{}", place.display());
        let primary = place
            .parent()
            .and_then(std::path::Path::parent)
            .expect("two folders above");
        assert!(
            primary.join(".git").is_dir(),
            "{} is no primary checkout",
            primary.display()
        );
    }
}
