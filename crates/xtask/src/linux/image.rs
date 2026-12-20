//! The images a line runs in: what each is named after, whether the engine
//! holds it, and its build.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::Ordering;

use super::cache::SHARING_MOVED;
use super::engine;

/// The image. Its tag names the stage and fingerprints what built it.
pub(super) const IMAGE: &str = "pgg-linux";

/// Every stage ci/linux/Dockerfile builds (a test holds the two together).
/// A stage missing here is one whose images
/// [`super::housekeeping::forget_older_images`] takes away from the
/// checkout using them.
pub(super) const STAGES: [&str; 5] = ["core", "git-build", "app", "bare", "runtime"];

pub(super) fn ensure_image(root: &Path, stage: &str, rebuild: bool) -> Result<String, String> {
    let tag = image_tag(root, stage)?;
    if rebuild || !built(root, &tag)? {
        build_image(root, stage, &tag)?;
    }
    Ok(tag)
}

/// Whether the engine holds `tag` — an error, never `false`, where it
/// could not say: an engine that will not answer what it holds is in no
/// state to build, and a build started on its silence would bury the
/// trouble under a failure of its own.
///
/// The line's first word to the engine, so [`engine::Asked::First`].
pub(super) fn built(root: &Path, tag: &str) -> Result<bool, String> {
    // This process's own: two lines of one tree can be asking at once.
    let said = root
        .join("target")
        .join(format!("linux-image-{}.txt", std::process::id()));
    if let Some(dir) = said.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let presence = engine::presence(engine::Kind::Image, tag, &said, engine::Asked::First);
    let _ = std::fs::remove_file(&said);
    built_off(tag, presence)
}

/// [`built`]'s reading of the engine's answer. Pure, so a test holds
/// that only an answered listing may send a line on to build.
fn built_off(tag: &str, presence: engine::Presence) -> Result<bool, String> {
    match presence {
        engine::Presence::There => Ok(true),
        engine::Presence::Gone => Ok(false),
        engine::Presence::Unknown(why) => Err(format!(
            "could not learn whether {tag} is built, and built nothing in its place — {why}"
        )),
    }
}

/// What every stage is built from; the stages past core add Qt's pin.
const IMAGE_INPUTS: [&str; 2] = ["ci/linux/Dockerfile", "rust-toolchain.toml"];

/// The image is named after what builds it, so a stale image can never be
/// the one that answers.
///
/// A dot after the stage. The tags hashed off CI's workflow had a dash
/// there ([`former_image_tag`]), and a runner from before the pin had a
/// file of its own removes every dashed tag its own formula does not
/// arrive at ([`stale_images`]): spelled its way, this tree's images would
/// go each time a seat that is behind ran a container.
pub(super) fn image_tag(root: &Path, stage: &str) -> Result<String, String> {
    let mut inputs = IMAGE_INPUTS.to_vec();
    if stage != "core" {
        // Every stage past core but git-build is built with the Qt version
        // the tree pins (runtime inherits it through bare), so the tag has
        // to move when that does; git-build's moves with them.
        inputs.push(crate::qt::PIN);
    }
    Ok(format!(
        "{IMAGE}:{stage}.{:016x}",
        fingerprint(root, &inputs)?
    ))
}

/// The tag a tree's own runner answers to where the tree holds no pin file:
/// a seat that is behind, or the perf rig at an older commit. Its runner
/// hashes CI's workflow for the Qt version and spells the tag with a dash.
/// Never this tree's own — the workflow here pins nothing.
fn former_image_tag(root: &Path, stage: &str) -> Result<String, String> {
    let workflow = crate::qt::former_pin();
    let mut inputs = IMAGE_INPUTS.to_vec();
    if stage != "core" {
        inputs.push(&workflow);
    }
    Ok(format!(
        "{IMAGE}:{stage}-{:016x}",
        fingerprint(root, &inputs)?
    ))
}

/// The tag `tree`'s own runner answers to, by the formula that runner has:
/// the pin file is what says which.
fn tag_named_by(tree: &Path, stage: &str) -> Result<String, String> {
    if tree.join(crate::qt::PIN).is_file() {
        image_tag(tree, stage)
    } else {
        former_image_tag(tree, stage)
    }
}

/// One name for the files' bytes ([`crate::fnv`]): the same on all three
/// systems, the tree being LF everywhere (.gitattributes).
fn fingerprint(root: &Path, inputs: &[&str]) -> Result<u64, String> {
    let mut files = crate::fnv::Fnv::new();
    for relative in inputs {
        let path = root.join(relative);
        files.eat(
            &std::fs::read(&path).map_err(|e| format!("failed to read {}: {e}", path.display()))?,
        );
    }
    Ok(files.hash())
}

/// The Qt version, read from the tree's pin: the one place it is pinned.
fn qt_version(root: &Path) -> Result<String, String> {
    let path = root.join(crate::qt::PIN);
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    crate::qt::pinned_in(&text).ok_or_else(|| format!("no Qt version in {}", path.display()))
}

fn build_image(root: &Path, stage: &str, tag: &str) -> Result<(), String> {
    println!("building {tag} — the first one takes a while");
    // Ahead of the build: one that stops halfway has written cache
    // entries with no image to belong to.
    SHARING_MOVED.store(true, Ordering::Relaxed);
    let mut cmd = engine::command();
    cmd.arg("build")
        .arg("--file")
        .arg(root.join("ci").join("linux").join("Dockerfile"))
        .arg("--target")
        .arg(stage)
        .arg("--tag")
        .arg(tag);
    if stage != "core" {
        cmd.arg("--build-arg")
            .arg(format!("QT_VERSION={}", qt_version(root)?));
    }
    let status = crate::budget::watched(cmd.arg(root))
        .map_err(|e| format!("failed to run {} build: {e}", engine::NAME))?;
    if !status.success() {
        return Err(format!("{} build failed", engine::NAME));
    }
    Ok(())
}

/// The tags of `stage` that no checkout on this machine names, in either
/// shape a runner spells one ([`image_tag`], [`former_image_tag`]). Pure,
/// so a test holds the rule.
pub(super) fn stale_images<'a>(
    listed: &'a str,
    stage: &str,
    keep: &BTreeSet<String>,
) -> Vec<&'a str> {
    let shapes = [format!("{IMAGE}:{stage}."), format!("{IMAGE}:{stage}-")];
    listed
        .lines()
        .map(str::trim)
        .filter(|tag| shapes.iter().any(|shape| tag.starts_with(shape)) && !keep.contains(*tag))
        .collect()
}

/// The `repository:tag` of every image of [`IMAGE`]'s, one a line, off a
/// `--format json` listing ([`engine::field`]).
pub(super) fn image_tags(listing: &str) -> String {
    listing
        .lines()
        .filter_map(|line| {
            let repository = engine::field(line, "Repository")?;
            let tag = engine::field(line, "Tag")?;
            (repository == IMAGE).then(|| format!("{repository}:{tag}\n"))
        })
        .collect()
}

/// Every stage's tag for each of `trees`, each tree asked by the formula
/// its own runner has ([`tag_named_by`]), beside the trees that would not
/// say and why. Apart from [`super::housekeeping::alive`], so a test
/// holds that a tree from before the pin file is asked the former way.
pub(super) fn tags_named_by_all<'a>(
    trees: &[&'a Path],
) -> (BTreeSet<String>, Vec<(&'a Path, String)>) {
    let mut known = BTreeSet::new();
    let mut silent = Vec::new();
    for tree in trees {
        for stage in STAGES {
            match tag_named_by(tree, stage) {
                Ok(tag) => {
                    known.insert(tag);
                }
                Err(trouble) => {
                    silent.push((*tree, trouble));
                    break;
                }
            }
        }
    }
    (known, silent)
}

#[cfg(test)]
mod tests;
