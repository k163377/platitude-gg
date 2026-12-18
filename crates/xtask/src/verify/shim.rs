//! What a run is staged with before the app starts: a git that answers
//! `--version` old or a second git off PATH, and the identity the screen
//! begins from.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The git the shim hands everything else to, found the way the app finds
/// it — the first one on the PATH the run was going to use.
pub(super) fn real_git(path: &std::ffi::OsStr) -> Result<PathBuf, String> {
    let name = if cfg!(windows) { "git.exe" } else { "git" };
    std::env::split_paths(path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| format!("the git shim needs a real git on PATH; no {name} found on it"))
}

/// Stands a second git (the copy `--old-git` uses) beside the pictures,
/// off PATH, and returns where it is: the settings' git chapter is about
/// another git coming into force, and no path names a second install on
/// both a desk and a container.
pub(super) fn stage_other_git(shot_dir: &std::path::Path) -> Result<PathBuf, String> {
    let dir = shot_dir.join("gitother");
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not make {}: {e}", dir.display()))?;
    let me = std::env::current_exe().map_err(|e| format!("could not find this binary: {e}"))?;
    let other = dir.join(if cfg!(windows) { "git.exe" } else { "git" });
    std::fs::copy(&me, &other).map_err(|e| format!("could not write {}: {e}", other.display()))?;
    Ok(other)
}

/// Puts a copy of this binary on the front of `path` under git's name, and
/// returns the PATH the app should run with.
pub(super) fn stage_shim(
    shot_dir: &std::path::Path,
    path: &std::ffi::OsStr,
) -> Result<OsString, String> {
    let dir = shot_dir.join("gitshim");
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not make {}: {e}", dir.display()))?;
    let me = std::env::current_exe().map_err(|e| format!("could not find this binary: {e}"))?;
    let shim = dir.join(if cfg!(windows) { "git.exe" } else { "git" });
    // Keeps the permission bits, so Unix needs no chmod.
    std::fs::copy(&me, &shim).map_err(|e| format!("could not write {}: {e}", shim.display()))?;
    let mut parts = vec![dir];
    parts.extend(std::env::split_paths(path));
    std::env::join_paths(parts).map_err(|e| format!("rebuilding PATH failed: {e}"))
}

/// What the identity verbs type in when nothing else is asked for. Both
/// halves differ from anything the seed below holds, so a mark means
/// the write landed.
const IDENTITY_ASKED: &str = "Ada Lovelace|ada@example.com";

/// The identity handed to every run not about the identity screen: with
/// no `user.*` (every container) the window opens a modal whose two
/// popups are counted by unrelated verbs (`verbs::graph`, `commit-menu`).
/// Unlike what the demo repositories commit as (`demo::repo`), so the
/// settings screen's global and repository values differ.
const MACHINE_IDENTITY: &str =
    "[user]\n\tname = Verify Fixture\n\temail = verify@example.invalid\n";

/// A global configuration with no identity in it: `user.useConfigOnly`,
/// so git works no name or address out of the machine — which it takes or
/// not by the machine's name (a Mac's `*.local` gives a dotted address), so
/// without it a run would find an identity on one desk and none on the next.
const NO_IDENTITY: &str = "[user]\n\tuseConfigOnly = true\n";

/// The whole global git configuration a run starts from: the seed the
/// identity verbs are about, none where the run asks for none
/// (`--no-identity`, a film's `noidentity`), or the fixture identity for
/// everyone else.
pub(super) fn global_seed(verb: &str, no_identity: bool) -> &'static str {
    match identity_seed(verb) {
        Some(seed) => seed,
        None if no_identity => NO_IDENTITY,
        None => MACHINE_IDENTITY,
    }
}

/// The verb about an identity git finds only inside the repository; it
/// implies `--included-identity`.
pub(super) const INCLUDED_IDENTITY_VERB: &str = "identity-included";

/// What `--included-identity` includes: an identity apart from the
/// fixture's and the demo repositories', so the face a picture shows says
/// where it came from.
const INCLUDED_IDENTITY: &str =
    "[user]\n\tname = Included Identity\n\temail = included@example.invalid\n";

/// The file it is in, beside the run's gitconfig: an include's relative
/// path is read from the file naming it.
const INCLUDED_FILE: &str = "included-identity";

/// The global configuration's half of `--included-identity`: an
/// `includeIf "gitdir:"` for each of the run's repositories, as a person
/// keeps a work identity for one folder of repositories, and the file it
/// includes, written into `home` beside the gitconfig. Each condition names
/// the git directory as git spells it, so it holds on any desk's path.
/// Outside a repository git includes nothing: there, the configuration
/// names nobody.
pub(super) fn included_identity(home: &Path, repos: &[PathBuf]) -> Result<String, String> {
    std::fs::write(home.join(INCLUDED_FILE), INCLUDED_IDENTITY).map_err(|e| {
        format!(
            "could not write {}: {e}",
            home.join(INCLUDED_FILE).display()
        )
    })?;
    let mut text = String::new();
    for repo in repos {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(["rev-parse", "--absolute-git-dir"])
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .map_err(|e| format!("starting git: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "finding the git directory of {}: {}",
                repo.display(),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let git_dir = String::from_utf8_lossy(&out.stdout).trim().to_string();
        text.push_str(&format!(
            "[includeIf \"gitdir:{git_dir}\"]\n\tpath = {INCLUDED_FILE}\n"
        ));
    }
    Ok(text)
}

/// The git configuration an identity run starts from, or `None` for every
/// other verb. Neither seed names a name, and neither lets git work one
/// out of the machine ([`NO_IDENTITY`]), so the screen asks on its own —
/// git answers there is none, in the tab's repository, whose own the run
/// takes out (`repos::for_run`), which is what opens it.
///
/// `identity-half`: a `user.email` with two values refuses a plain set
/// (exit 5, `cannot overwrite multiple values`) after `user.name` went in
/// — the half-landed write a lost config lock leaves, on demand.
pub(super) fn identity_seed(verb: &str) -> Option<&'static str> {
    match verb {
        // `badges` wants the mark, which an empty seed raises without a
        // failed save. `quit-save-held` needs the screen up: its submit is
        // the save the close lands on. `identity-no-tab` is the start that
        // has no repository to ask in.
        "identity"
        | "identity-no-tab"
        | "badges"
        | "badges-hover"
        | "badges-hover-early"
        | "badges-all"
        | "badges-all-hover"
        | super::child::HELD_SAVE_VERB => Some(NO_IDENTITY),
        // `identity-tip` closes the dialog on the half-landed save: its
        // badge stands only while the identity is half there.
        "identity-half" | "identity-tip" => Some(
            "[user]\n\tuseConfigOnly = true\n\temail = personal@example.com\n\temail = \
                 second@example.com\n",
        ),
        _ => None,
    }
}

/// What the dialog on that seed is told to do: the identity verbs type an
/// identity in; `badges` waves it away, its argument being the window's
/// shape.
pub(super) fn identity_answer<'a>(verb: &str, arg: &'a str) -> &'a str {
    match verb {
        "badges" | "badges-hover" | "badges-hover-early" | "badges-all" | "badges-all-hover" => {
            "skip"
        }
        _ if arg.is_empty() => IDENTITY_ASKED,
        _ => arg,
    }
}

/// Whether the identity the held save wrote is in `config`, read once
/// the app has ended; `None` for every other verb
/// (`super::child::HELD_SAVE_VERB`). Both name and address are looked
/// for, so a half-landed save is false. The one witness outside the app:
/// a process that ended before its save wrote could still have printed
/// every line the run is judged on.
pub(super) fn held_save_landed(verb: &str, config: &Path) -> Option<bool> {
    if verb != super::child::HELD_SAVE_VERB {
        return None;
    }
    let (name, email) = IDENTITY_ASKED.split_once('|')?;
    let text = std::fs::read_to_string(config).unwrap_or_default();
    Some(text.contains(&format!("name = {name}")) && text.contains(&format!("email = {email}")))
}

#[cfg(test)]
mod tests {
    use super::{global_seed, identity_seed};

    /// Every run starts from a seed: one left on the machine's own
    /// configuration would pass or fail by who is sitting at it.
    #[test]
    fn only_the_identity_verbs_start_without_an_identity() {
        for verb in ["commit-menu", "reset-menu", "perf", "wip", "old-git", ""] {
            assert!(identity_seed(verb).is_none(), "{verb} is not one of them");
            let seed = global_seed(verb, false);
            assert!(seed.contains("name = "), "{verb} starts with no name");
            assert!(seed.contains("email = "), "{verb} starts with no address");
            assert!(
                !global_seed(verb, true).contains("name = "),
                "{verb} asked for none"
            );
        }
        // The screen those two photograph only stands over a configuration
        // that names nobody, or half of somebody — and lets git work no one
        // out of the machine, which would answer for nobody on some desks.
        for verb in ["identity", "identity-half"] {
            let seed = global_seed(verb, false);
            assert!(!seed.contains("name = "), "{verb}");
            assert!(seed.contains("useConfigOnly = true"), "{verb}");
        }
    }
}
