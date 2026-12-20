//! The build slot a task runner is started from — the name cargo writes it
//! under in a tree's build directory — and the step out of it, for the runs
//! that outlive the next build there: a landing, and a session's hold
//! ([`super::hold`]). It reads neither the gate nor the landing
//! (反映前テストの機械化.md §依存木).

use crate::seats::same_tree;

/// What a landing leaves in a build slot it stepped out of and could not
/// delete: its own running image.
const INFLIGHT: &str = "xtask-inflight-";

/// Where cargo writes the binary the slot is linked to: this package's
/// units, `build/xtask/<hash>/`, each with its `out/`.
const UNITS: [&str; 2] = ["build", "xtask"];

/// Frees the cargo build slot this process occupies, when the slot is one
/// of `trees`'.
///
/// The gate rebuilds the seat's task runner, and this process is
/// `<tree>/target/debug/xtask`: on Windows a running image cannot be
/// replaced (`os error 5`) but can be renamed, so this process moves out
/// of the name. Out of every name ([`names_of_this_image`]): cargo
/// hard-links the slot to the `xtask` in its unit's `out/`, and freeing
/// one name alone stops the gate's link step at the other (`LNK1104`),
/// after the rebase.
///
/// What cannot be moved waits for the next landing's sweep. Silent when
/// this binary is in nobody's way; a move that fails says so. The hold
/// (`hold`) steps out the same way, once no gate of its tree runs.
pub(super) fn step_out_of_the_build_slot(trees: &[&str]) -> Option<String> {
    let me = std::env::current_exe().ok()?;
    let mine = build_slot_tree(&me)?;
    if !trees.iter().any(|tree| same_tree(tree, &mine)) {
        return None;
    }
    let dir = me.parent()?;
    let outs = unit_outs(dir);
    sweep(dir);
    for out in &outs {
        sweep(out);
    }
    let mut stood = Vec::new();
    let mut freed = Vec::new();
    for (at, name) in names_of_this_image(&me, &outs).iter().enumerate() {
        match step_aside(name, at) {
            Ok(()) => freed.push(name.display().to_string()),
            Err(why) => stood.push(format!("{} ({why})", name.display())),
        }
    }
    if !stood.is_empty() {
        return Some(format!(
            "note: this task runner is still standing in {} — a step that has to rebuild it there \
             will stop at the running image on Windows.",
            stood.join(", ")
        ));
    }
    Some(format!(
        "stepped out of {} — the gate and the landing rebuild the task runner there, and a \
         running image cannot be replaced on Windows.",
        freed.join(", ")
    ))
}

/// The `out/` of every unit of this package in the profile directory
/// `dir`.
fn unit_outs(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let Ok(units) = std::fs::read_dir(dir.join(UNITS[0]).join(UNITS[1])) else {
        return Vec::new();
    };
    units
        .flatten()
        .map(|unit| unit.path().join("out"))
        .filter(|out| out.is_dir())
        .collect()
}

/// Every name in this tree's build directory that is this binary's image:
/// the slot the run was started from, and the name in a unit's `outs` the
/// slot is a hard link to.
///
/// Chosen by what the file is, not by what cargo calls it (user
/// decision): a name in a unit's `out/` is this image when it is the same
/// file as the slot ([`crate::sweep::same_file`]). So the images that are
/// not this one stay where cargo put them — another unit's build of this
/// binary, and the `--bin xtask` unit-test harness in a unit of its own.
fn names_of_this_image(
    binary: &std::path::Path,
    outs: &[std::path::PathBuf],
) -> Vec<std::path::PathBuf> {
    let mut names = vec![binary.to_path_buf()];
    for out in outs {
        let Ok(entries) = std::fs::read_dir(out) else {
            continue;
        };
        for entry in entries.flatten() {
            if crate::sweep::same_file(&entry.path(), binary) {
                names.push(entry.path());
            }
        }
    }
    names
}

/// Moves one name off the image. `at` keeps the asides of one image apart.
fn step_aside(name: &std::path::Path, at: usize) -> Result<(), std::io::Error> {
    let dir = name.parent().unwrap_or(name);
    let mut aside = dir.join(format!("{INFLIGHT}{}-{at}", std::process::id()));
    if let Some(extension) = name.extension() {
        aside.set_extension(extension);
    }
    std::fs::rename(name, &aside)?;
    let _ = std::fs::remove_file(&aside);
    Ok(())
}

/// Takes away what earlier landings left in a slot's directory —
/// whichever of them the system will part with now.
fn sweep(dir: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(INFLIGHT) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// The checkout whose build slot `binary` is, when it is one:
/// `<tree>/target/<profile>/xtask[.exe]` is what cargo writes and runs.
fn build_slot_tree(binary: &std::path::Path) -> Option<String> {
    if binary.file_stem()? != "xtask" {
        return None;
    }
    let target = binary.parent()?.parent()?;
    if target.file_name()? != "target" {
        return None;
    }
    Some(target.parent()?.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::build_slot_tree;

    /// A tree root spelled the way the running system spells one.
    fn tree() -> &'static str {
        if cfg!(windows) {
            "C:/x/seat"
        } else {
            "/x/seat"
        }
    }

    fn binary(stem: &str) -> String {
        format!("{stem}{}", std::env::consts::EXE_SUFFIX)
    }

    #[test]
    fn the_build_slot_is_the_task_runner_under_a_tree_s_target() {
        let root = std::path::Path::new(tree());
        let slot = root.join("target").join("debug").join(binary("xtask"));
        assert_eq!(build_slot_tree(&slot).as_deref(), Some(tree()));
        let release = root.join("target").join("release").join(binary("xtask"));
        assert_eq!(build_slot_tree(&release).as_deref(), Some(tree()));
        assert_eq!(
            build_slot_tree(
                &root
                    .join("target")
                    .join("debug")
                    .join(binary("platitude-gg"))
            ),
            None,
            "the app shares the directory and is nobody's task runner"
        );
        assert_eq!(
            build_slot_tree(&root.join("tools").join(binary("xtask"))),
            None,
            "a copy outside target/ is not what cargo writes"
        );
    }
}
