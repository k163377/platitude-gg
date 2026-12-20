//! What a container sees of the host, and where: the checkout, and the
//! volumes named after it.

use std::path::Path;
use std::process::Command;

use super::image::IMAGE;

/// The kinds of volume a checkout mounts ([`volume`]), and so leaves
/// behind when gone. `{IMAGE}-registry` is the machine's, not a
/// checkout's.
pub(super) const VOLUME_KINDS: [&str; 2] = ["target", "demo"];

/// Where the checkout, the build directory, the download cache and anything
/// a run means to leave behind land inside the container.
pub(super) const WORK: &str = "/work";
pub(super) const TARGET_MOUNT: &str = "/work/target";
pub(super) const REGISTRY_MOUNT: &str = "/usr/local/cargo/registry";
pub(super) const OUT_MOUNT: &str = "/out";
/// Where the demo repositories a run builds go, and the template each is
/// copied from (`demo::template`). A volume so the template outlives the
/// one-verb container; one per checkout, since a template is keyed by
/// that checkout's preset sources.
pub(super) const DEMO_MOUNT: &str = "/tmp/pgg-demo";

/// The Linux side's failed QML test runs, read on the host at the path the failure names (`qmltest::LINUX_EVIDENCE`).
pub(super) fn qmltest_mount(cmd: &mut Command, root: &Path) -> Result<(), String> {
    let rel = crate::qmltest::LINUX_EVIDENCE;
    let dir = root.join(rel);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    cmd.arg("--volume")
        .arg(format!("{}:{WORK}/{rel}", mount_path(&dir)));
    Ok(())
}

/// A host path as the engine wants it in --volume: forward slashes, drive
/// letter and all (backslashes do not mount).
pub(super) fn mount_path(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// One volume per checkout, named after it: two worktrees sharing a build
/// directory would share one build lock.
pub(super) fn volume(root: &Path, kind: &str) -> String {
    format!("{IMAGE}-{kind}-{}", checkout_name(root))
}

/// The checkout's own name, as the engine may spell it: the volumes and the
/// gate's container are named after it (`container::container_of`).
///
/// The text of the last segment and nothing else, so two traps stand: a
/// same-named clone elsewhere on the machine sees this checkout's volumes
/// as orphans (`housekeeping::orphan_volumes`), and one tree reached by
/// another spelling (on Windows an 8.3 short name, anywhere a symlink, other
/// letter case where the filesystem ignores it — why
/// `seats::worktrees::same_tree` exists) makes a second name. Neither is met
/// today: the side that makes the volumes (`tree::workspace_root`, the
/// build's `CARGO_MANIFEST_DIR`) and `git worktree list` both give the long
/// spelling, and a seat's letter is one character, which nothing shortens.
pub(super) fn checkout_name(root: &Path) -> String {
    // The last segment after either separator: the path is a Windows one
    // when the host is, and off Windows (where the tests also run) a
    // backslash is an ordinary character, so `file_name` would answer
    // with the whole path.
    let text = root.display().to_string();
    let name = text
        .rsplit(['/', '\\'])
        .find(|segment| !segment.is_empty())
        .unwrap_or("root");
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{REGISTRY_MOUNT, mount_path, volume};

    #[test]
    fn volume_names_survive_a_windows_path() {
        assert_eq!(
            volume(
                Path::new("C:\\Users\\x\\IdeaProjects\\platitude-gg"),
                "target"
            ),
            "pgg-linux-target-platitude-gg"
        );
    }

    /// The registry volume is shared by every container on the machine, so
    /// cargo's locks on it (taken in CARGO_HOME) must be too: the image links
    /// both into the registry the volume is mounted over. Otherwise two
    /// containers unpack the same new crate at once, the second failing on
    /// its `.cargo-ok`.
    #[test]
    fn the_package_cache_locks_live_in_the_shared_registry() {
        let path = crate::tree::workspace_root()
            .join("ci")
            .join("linux")
            .join("Dockerfile");
        let text = std::fs::read_to_string(&path).expect("ci/linux/Dockerfile");
        let home = text
            .split("CARGO_HOME=")
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
            .expect("the image sets CARGO_HOME");
        assert_eq!(REGISTRY_MOUNT, format!("{home}/registry"));
        for lock in [".package-cache", ".package-cache-mutate"] {
            assert!(
                text.contains(&format!("ln -s registry/{lock} {home}/{lock}")),
                "the image links {lock} into the registry"
            );
        }
    }

    #[test]
    fn mount_paths_are_forward_slashed() {
        assert_eq!(
            mount_path(Path::new("C:\\Users\\x\\platitude-gg")),
            "C:/Users/x/platitude-gg"
        );
    }
}
