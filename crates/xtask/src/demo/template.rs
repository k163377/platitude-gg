//! The built repository a run copies. A preset is dozens of git
//! subprocesses and the gate builds one per verb, yet the result is the
//! same repository every time, so the first run to ask builds it and the
//! rest copy it.
//!
//! A built repository names where it was built: `origin`'s URL is a
//! `file://` of an absolute path, a linked worktree's `.git` names one,
//! and `.git/worktrees/*/gitdir` names the way back. A copy that kept them
//! would push into the template and take the next run's worktrees with
//! it, so a copy is rebound as it is made.
//!
//! That path can be spelled two ways on Windows — with a folder's short
//! name (`WRONGW~1`) or its long one, which git writes a worktree's paths
//! with. So the template stands beside the runs and only the leaf they
//! differ in is rewritten — ASCII, which neither git nor Windows respells.
//!
//! A preset that names its own path anywhere but git's metadata is
//! refused — rewriting a tracked file would leave the copy dirty where
//! the template was clean — and is built a run at a time.

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The file a finished template carries, and the one a preset that
/// cannot be copied carries instead. Both sit at the template's top
/// level and are not copied into a run.
const READY: &str = ".pgg-template-ready";
const REFUSED: &str = ".pgg-template-refused";

/// Copies the template for `preset` into `root`, building it first if
/// missing. Falls back to building in `root` when there is no template to
/// be had (refused, copy failed, swept away). Answers the worktree, as
/// [`super::presets::build`] does.
pub(super) fn build_or_copy(root: &Path, preset: &str, name: &str) -> Result<PathBuf, String> {
    let leaf = leaf(preset, name);
    let template = super::presets::base().join(&leaf);
    if standing(&template, preset, name)? {
        match copy_in(&template, &leaf, root) {
            Ok(()) => return Ok(root.join(name)),
            // The sweep can take yesterday's template mid-copy; nothing is
            // wrong with this run, so it builds its own.
            Err(e) => {
                println!("demo template ({preset}): not copied, building instead — {e}");
                clear(root)?;
            }
        }
    }
    super::presets::build(preset, root, name)
}

/// Whether a template for this preset is standing and copyable, building
/// it if this is the first run to ask.
fn standing(template: &Path, preset: &str, name: &str) -> Result<bool, String> {
    if template.join(REFUSED).is_file() {
        return Ok(false);
    }
    if template.join(READY).is_file() {
        return Ok(true);
    }
    make(template, preset, name)
}

/// Builds the template under a staging name of this run's own and renames
/// it into place.
///
/// The rename settles the race: any number of runs can find the template
/// missing at once, each builds its own, and the first rename wins, since
/// renaming onto an existing directory fails on both systems; the losers
/// drop theirs and read the winner's. No lock: it would be held across a
/// build, and the duplicated work is only what each run would do without
/// a template.
fn make(template: &Path, preset: &str, name: &str) -> Result<bool, String> {
    let base = super::presets::base();
    let leaf = template
        .file_name()
        .ok_or("a template needs a name")?
        .to_string_lossy()
        .to_string();
    // Yesterday's templates go here: one is built only once a
    // fingerprint, and inside a container the gate's own sweep never runs
    // (`linux`).
    crate::verify::sweep_yesterdays_runs();
    // A short name of this run's own, not the template's: the deepest
    // preset under the longest strip name is built here, and a staging
    // name carrying the leaf puts `lfs-conflict`'s objects past Windows'
    // path limit (`Filename too long` at the first `git add`). The rebind
    // below has one string to look for either way.
    let staging = crate::verify::claim_dir(&base, "staging")?;
    let staging_leaf = staging
        .file_name()
        .ok_or("a staged template needs a name")?
        .to_string_lossy()
        .to_string();
    super::presets::build(preset, &staging, name)?;

    let refusal = rebind(&staging, &staging_leaf, &leaf).err();
    let marker = staging.join(if refusal.is_some() { REFUSED } else { READY });
    let note = refusal.clone().unwrap_or_else(|| "copyable".to_string());
    std::fs::write(&marker, format!("{note}\n")).map_err(|e| e.to_string())?;

    match std::fs::rename(&staging, template) {
        Ok(()) => {
            match &refusal {
                Some(reason) => println!("demo template ({preset}): built per run — {reason}"),
                None => println!("demo template ({preset}): built once, copied from here on"),
            }
            Ok(refusal.is_none())
        }
        // Another run renamed first; the fingerprint makes theirs equal.
        Err(_) => {
            let _ = std::fs::remove_dir_all(&staging);
            Ok(template.join(READY).is_file())
        }
    }
}

/// The name a preset's template stands under, beside the runs. Shorter
/// than a run's name in the common case; the preset is built under a
/// staging name of the run's own ([`make`]) and moved to this one.
fn leaf(preset: &str, name: &str) -> String {
    let fingerprint = fingerprint();
    if name == "repo" {
        format!("{preset}-{fingerprint}")
    } else {
        format!("{preset}-{name}-{fingerprint}")
    }
}

/// What a template is keyed on: the sources that type its git commands
/// ([`BUILT_BY`]) and what shapes it from outside them
/// ([`keyed_beyond_sources`]).
///
/// Not the executable's bytes: on Windows the linker stamps every link
/// (the PE time, the PDB GUID), and on every OS the bytes carry the
/// seat's own paths, so every relink there and every seat would get its
/// own set of templates, each built mid-gate; the sources are the same on
/// every seat. The bytes, comments included: a comment-only change
/// rebuilds every preset — accepted, since it is rare.
fn fingerprint() -> &'static str {
    static FINGERPRINT: OnceLock<String> = OnceLock::new();
    FINGERPRINT.get_or_init(|| {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for (name, bytes) in BUILT_BY {
            name.hash(&mut hasher);
            bytes.hash(&mut hasher);
        }
        for (name, value) in keyed_beyond_sources() {
            name.hash(&mut hasher);
            value.hash(&mut hasher);
        }
        format!("{:016x}", hasher.finish())
    })
}

/// What shapes a template from outside [`BUILT_BY`], each named by where it
/// is read. A test holds the `verify` items the demo module reaches to the
/// ones named here
/// (`the_verify_items_the_demo_reaches_place_its_runs_or_are_in_the_key`).
///
/// The held hooks some presets install, whole as written: `verify` builds
/// them outside this module, from the run's own file, station and ceiling,
/// so their text is what moves when any of those does. The git version
/// because the repository is that git's output (`--old-git` runs still
/// build with the real one). The half-day because a preset dates its
/// commits from its build (`DemoRepo::init`), so every date in it ages
/// with the template ([`REUSED_FOR`]).
fn keyed_beyond_sources() -> [(&'static str, String); 4] {
    [
        (
            "verify::held_until_let_go",
            crate::verify::held_until_let_go(0),
        ),
        (
            "verify::held_until_let_go_when",
            super::deep::first_step_hook(),
        ),
        ("git --version", git_version()),
        ("the UTC half-day", half_day().to_string()),
    ]
}

/// Every source a preset is built by: this module's own (tests aside) and
/// the PNG writer its pictures come out of; its git runs under its own
/// spawner (`repo::output_of`). A test holds the list to the code
/// (`the_fingerprint_reads_every_source_a_preset_is_built_by`).
const BUILT_BY: &[(&str, &[u8])] = &[
    ("demo/authorship.rs", include_bytes!("authorship.rs")),
    ("demo/basic.rs", include_bytes!("basic.rs")),
    ("demo/conflict.rs", include_bytes!("conflict.rs")),
    ("demo/deep.rs", include_bytes!("deep.rs")),
    ("demo/discards.rs", include_bytes!("discards.rs")),
    ("demo/lfs.rs", include_bytes!("lfs.rs")),
    ("demo/mod.rs", include_bytes!("mod.rs")),
    ("demo/pictures.rs", include_bytes!("pictures.rs")),
    ("demo/presets.rs", include_bytes!("presets.rs")),
    ("demo/refusals.rs", include_bytes!("refusals.rs")),
    ("demo/remote.rs", include_bytes!("remote.rs")),
    ("demo/repo.rs", include_bytes!("repo.rs")),
    ("demo/scale.rs", include_bytes!("scale.rs")),
    ("demo/signing.rs", include_bytes!("signing.rs")),
    ("demo/stack.rs", include_bytes!("stack.rs")),
    ("demo/tags.rs", include_bytes!("tags.rs")),
    ("demo/template.rs", include_bytes!("template.rs")),
    ("demo/worktrees.rs", include_bytes!("worktrees.rs")),
    ("png/checksum.rs", include_bytes!("../png/checksum.rs")),
    ("png/mod.rs", include_bytes!("../png/mod.rs")),
    ("png/write.rs", include_bytes!("../png/write.rs")),
];

/// How long one template is copied from, in seconds, and so how much older
/// than its preset says a repository can be. Within what the app reads off
/// an entry's age: the Recover pane's first fold holds 24 hours, and
/// `recover-reread` takes the third entry of `discards` out of it. Below
/// the day a run's litter is allowed too.
const REUSED_FOR: u64 = 43_200;

/// The half of a UTC day since the epoch; a clock before 1970 reads zero.
fn half_day() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs() / REUSED_FOR)
        .unwrap_or_default()
}

/// The version of the git on PATH, which `DemoRepo` spawns. Unreadable
/// answers empty; the build that follows says why.
fn git_version() -> String {
    let mut command = std::process::Command::new("git");
    command.arg("--version");
    super::repo::output_of(&mut command)
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Rewrites `from` to `to` wherever a file under `dir` names it. Refuses
/// when such a file is content rather than git's own metadata (see the
/// module doc).
fn rebind(dir: &Path, from: &str, to: &str) -> Result<(), String> {
    walk(dir, &mut |path, kind| {
        match kind {
            Entry::Dir => return Ok(()),
            Entry::File => {}
            // Refused: a copy is made with `walk` as well, and what it
            // cannot copy the template cannot promise.
            Entry::Other => {
                return Err(format!(
                    "{} is neither a file nor a directory",
                    path.display()
                ));
            }
        }
        let bytes = std::fs::read(path).map_err(|e| format!("reading {}: {e}", path.display()))?;
        if !holds(&bytes, from.as_bytes()) {
            return Ok(());
        }
        if !under_git_metadata(dir, path) {
            return Err(format!(
                "{} names the directory it was built in, and git tracks it",
                path.display()
            ));
        }
        let text = String::from_utf8(bytes).map_err(|_| {
            format!(
                "{} names the build directory but is not text",
                path.display()
            )
        })?;
        write_keeping_mode(path, text.replace(from, to).as_bytes())
    })
}

/// Copies a template's contents into `root`, rebound to it on the way,
/// leaving the markers behind.
fn copy_in(template: &Path, leaf: &str, root: &Path) -> Result<(), String> {
    let into = root
        .file_name()
        .ok_or("a run's root needs a name")?
        .to_string_lossy()
        .to_string();
    walk(template, &mut |path, kind| {
        let rest = path
            .strip_prefix(template)
            .map_err(|e| format!("{} is not under the template: {e}", path.display()))?;
        if rest.parent() == Some(Path::new("")) && is_marker(rest) {
            return Ok(());
        }
        let target = root.join(rest);
        match kind {
            Entry::Dir => {
                std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
                Ok(())
            }
            Entry::File => {
                let bytes =
                    std::fs::read(path).map_err(|e| format!("reading {}: {e}", path.display()))?;
                if !holds(&bytes, leaf.as_bytes()) {
                    std::fs::copy(path, &target)
                        .map_err(|e| format!("copying {}: {e}", path.display()))?;
                    return Ok(());
                }
                let text = String::from_utf8(bytes).map_err(|_| {
                    format!("{} names the template and is not text", path.display())
                })?;
                std::fs::write(&target, text.replace(leaf, &into))
                    .map_err(|e| format!("writing {}: {e}", target.display()))?;
                copy_mode(path, &target)
            }
            Entry::Other => Err(format!(
                "{} is neither a file nor a directory",
                path.display()
            )),
        }
    })
}

/// Copies a root built in place (`demo-repo --at`) into `root` beside it,
/// rebound as a template's copy is: the two differ in their last segment
/// alone, which is all the rebinding rewrites. Refuses a root whose name a
/// tracked file carries, as a template refuses one.
pub(crate) fn copy_root(from: &Path, root: &Path) -> Result<(), String> {
    if from.parent() != root.parent() {
        return Err(format!(
            "{} is copied beside itself only, and {} is not beside it",
            from.display(),
            root.display()
        ));
    }
    let leaf = from
        .file_name()
        .ok_or("a root to copy needs a name")?
        .to_string_lossy()
        .to_string();
    walk(from, &mut |path, kind| {
        if kind != Entry::File {
            return Ok(());
        }
        let bytes = std::fs::read(path).map_err(|e| format!("reading {}: {e}", path.display()))?;
        if holds(&bytes, leaf.as_bytes()) && !under_git_metadata(from, path) {
            return Err(format!(
                "{} names the directory it was built in, and git tracks it",
                path.display()
            ));
        }
        Ok(())
    })?;
    clear(root)?;
    copy_in(from, &leaf, root)
}

/// What an entry under a template is allowed to be.
#[derive(PartialEq, Eq, Clone, Copy)]
enum Entry {
    Dir,
    File,
    Other,
}

/// Hands every entry under `dir` to `visit`, directories before what is
/// in them. Depth-first and iterative: a repository of linked worktrees
/// is deep enough to keep off the stack.
fn walk(
    dir: &Path,
    visit: &mut impl FnMut(&Path, Entry) -> Result<(), String>,
) -> Result<(), String> {
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        let entries =
            std::fs::read_dir(&next).map_err(|e| format!("reading {}: {e}", next.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("reading {}: {e}", next.display()))?;
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(|e| format!("reading {}: {e}", path.display()))?;
            let kind = if kind.is_dir() {
                Entry::Dir
            } else if kind.is_file() {
                Entry::File
            } else {
                Entry::Other
            };
            visit(&path, kind)?;
            if kind == Entry::Dir {
                pending.push(path);
            }
        }
    }
    Ok(())
}

fn is_marker(rest: &Path) -> bool {
    rest == Path::new(READY) || rest == Path::new(REFUSED)
}

/// Whether `path` is one of git's own files: under a worktree's `.git`,
/// or under a bare repository (a preset's `origin.git`). A bare
/// repository is recognised by its contents, not its name: a `foo.git`
/// directory without them could be committed content.
fn under_git_metadata(root: &Path, path: &Path) -> bool {
    let Ok(rest) = path.strip_prefix(root) else {
        return false;
    };
    let mut at = root.to_path_buf();
    for part in rest.components() {
        if part.as_os_str() == ".git" {
            return true;
        }
        at.push(part);
        if at.join("HEAD").is_file() && at.join("objects").is_dir() {
            return true;
        }
    }
    false
}

/// Whether `haystack` holds `needle`, as bytes: pack files go through
/// here, and xtask is std-only.
fn holds(haystack: &[u8], needle: &[u8]) -> bool {
    let Some((first, rest)) = needle.split_first() else {
        return false;
    };
    if haystack.len() < needle.len() {
        return false;
    }
    haystack[..=haystack.len() - needle.len()]
        .iter()
        .enumerate()
        .filter(|(_, byte)| *byte == first)
        .any(|(at, _)| &haystack[at + 1..at + needle.len()] == rest)
}

/// Replaces a file's contents and leaves its mode as it was: a hook is a
/// hook because it is executable, and rewriting one leaves it runnable.
fn write_keeping_mode(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mode = std::fs::metadata(path).map(|meta| meta.permissions()).ok();
    std::fs::write(path, bytes).map_err(|e| format!("writing {}: {e}", path.display()))?;
    if let Some(mode) = mode {
        let _unchanged_mode = std::fs::set_permissions(path, mode);
    }
    Ok(())
}

fn copy_mode(from: &Path, to: &Path) -> Result<(), String> {
    if let Ok(meta) = std::fs::metadata(from) {
        let _unchanged_mode = std::fs::set_permissions(to, meta.permissions());
    }
    Ok(())
}

/// Empties a run's root after a copy stopped partway, so the build that
/// follows starts on the bare directory it was handed.
fn clear(root: &Path) -> Result<(), String> {
    if root.exists() {
        std::fs::remove_dir_all(root).map_err(|e| format!("clearing {}: {e}", root.display()))?;
    }
    std::fs::create_dir_all(root).map_err(|e| format!("making {}: {e}", root.display()))
}

#[cfg(test)]
mod tests;
