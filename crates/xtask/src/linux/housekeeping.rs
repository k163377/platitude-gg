//! What no checkout on this machine names any more, taken away ahead of a
//! container: the volumes of checkouts that are gone, and the images no
//! tree's runner answers to.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::Ordering;

use super::cache::SHARING_MOVED;
use super::image::{IMAGE, STAGES, image_tags, stale_images, tags_named_by_all};
use super::mounts::{VOLUME_KINDS, checkout_name};
use super::{engine, environment};

/// Removes the images that no checkout names: every change to what builds
/// an image leaves the last one behind, and nothing would name it again.
///
/// `keep` is every living checkout's tags, not this one's: a seat is
/// normally behind main (CLAUDE.md §Git 運用), so two generations can be
/// alive at once, each the only one some tree can use. Whether this line
/// built anything decides nothing — a tag dies with the last checkout
/// naming it.
///
/// The engine refuses to remove an image a running container uses, so a
/// run next door is safe. Every removal is printed. `said` is where the
/// engine's words go ([`engine::presence`]).
///
/// An error is an engine that gave no answer: the caller takes nothing
/// more away ([`housekeeping`]).
fn forget_older_images(
    listed: &str,
    stage: &str,
    keep: &BTreeSet<String>,
    said: &Path,
) -> Result<(), String> {
    for tag in stale_images(listed, stage, keep) {
        match engine::remove_image(tag, said) {
            engine::Removal::Done => {
                SHARING_MOVED.store(true, Ordering::Relaxed);
                println!("removed the older image {tag}");
            }
            engine::Removal::Refused(refused) => {
                after_a_failed_removal(engine::Kind::Image, tag, &refused, said)?;
            }
            engine::Removal::Unanswered(why) => return Err(why),
        }
    }
    Ok(())
}

/// What a removal the engine refused left: nothing said when the object
/// is gone (the seat next door swept it since the listing — the state
/// wanted), a line when it is still there. Where the engine could not be
/// asked, that is the error — an object that could not be asked after is
/// never reported gone, and the engine is asked for nothing more.
fn after_a_failed_removal(
    kind: engine::Kind,
    name: &str,
    refused: &str,
    said: &Path,
) -> Result<(), String> {
    match engine::presence(kind, name, said, engine::Asked::Behind) {
        engine::Presence::Gone => Ok(()),
        engine::Presence::There => {
            println!(
                "left {name} alone — {} would not remove it ({})",
                engine::NAME,
                refused.trim()
            );
            Ok(())
        }
        engine::Presence::Unknown(why) => Err(format!(
            "did not confirm {name} removed — {} would not remove it ({}), and asking whether \
             it is still there failed ({why})",
            engine::NAME,
            refused.trim()
        )),
    }
}

/// What the checkouts on this machine still name: the volumes their
/// mounts are spelled with ([`super::mounts::volume`]) and the image tags
/// their builds answer to ([`super::image::image_tag`]).
///
/// Every tree `git worktree list` shows, read when used: the set changes
/// while the machine runs, so no roster of seats is written down.
///
/// A tree the listing does not show is dead to this. While a seat's tree
/// is missing and only its letter's branch is left, that seat's volumes
/// are taken as orphans: once `seat takeover` has grown the tree back, the
/// next `linux` makes them again, its target starting from empty.
struct Alive {
    /// [`checkout_name`] of every tree.
    names: BTreeSet<String>,
    /// Every stage's tag for every tree, or `None` when one tree would
    /// not say — and then every image is kept: the hole may be the tag a
    /// tree still needs. Volumes are unaffected: a tree that will not open
    /// still has a name.
    tags: Option<BTreeSet<String>>,
}

/// The names of the trees a `git worktree list --porcelain` listing
/// holds. Pure, so a test can hold the naming.
fn checkout_names(trees: &[crate::seats::WorktreeBlock]) -> BTreeSet<String> {
    trees
        .iter()
        .map(|tree| checkout_name(Path::new(&tree.path)))
        .collect()
}

fn alive(root: &Path) -> Result<Alive, String> {
    let listing = crate::subprocess::git_query(
        &crate::seats::slashed(root),
        &["worktree", "list", "--porcelain"],
    )
    .ok_or("git worktree list failed — is git on PATH and this a repository?")?;
    let trees = crate::seats::worktree_blocks(&listing);
    if trees.is_empty() {
        return Err("git worktree list named no tree at all".into());
    }
    let roots: Vec<&Path> = trees.iter().map(|tree| Path::new(&tree.path)).collect();
    let (known, silent) = tags_named_by_all(&roots);
    for (tree, trouble) in &silent {
        println!(
            "left every {IMAGE} image alone — {} would not say which it needs ({trouble})",
            tree.display()
        );
    }
    Ok(Alive {
        names: checkout_names(&trees),
        tags: silent.is_empty().then_some(known),
    })
}

/// The volumes on this machine that no checkout names any more (pure, as
/// [`stale_images`] is). A name is the directory's last segment only
/// ([`checkout_name`]): a same-named clone elsewhere would see these
/// volumes as orphans.
fn orphan_volumes<'a>(listed: &'a str, names: &BTreeSet<String>) -> Vec<&'a str> {
    listed
        .lines()
        .map(str::trim)
        .filter(|volume| {
            VOLUME_KINDS.iter().any(|kind| {
                volume
                    .strip_prefix(&format!("{IMAGE}-{kind}-"))
                    .is_some_and(|whose| !names.contains(whose))
            })
        })
        .collect()
}

/// Takes away what no checkout on this machine names any more (gone
/// checkouts' volumes, and the images of the generations they were last
/// to need), once per process, ahead of a container mounting this
/// checkout's own.
///
/// Here rather than in [`super::image::ensure_image`]:
/// [`super::sweep_the_volume`] reaches a container without ensuring an
/// image. Not on a Linux host nor inside the container, where the names are
/// the outside machine's.
///
/// A volume already gone was swept by another seat; one still mounted
/// the engine refuses, and that is printed.
///
/// On a Windows host none of it gives disk space back: `wslc` keeps every
/// image and volume in its session's `storage.vhdx`
/// (`%LOCALAPPDATA%\wslc\sessions`), which is not a sparse file and keeps
/// each block it ever took. The next writes use the freed blocks again, so
/// the file grows to the most that stood at one time. What makes it
/// smaller is `compact vdisk` in an administrator's `diskpart`, after
/// `wslc system session terminate`.
///
/// **An engine that leaves any of it unanswered stops the line**: what
/// that command left is not known, the next removal would be put to an
/// engine in the same state, and so would the container this stands
/// ahead of — which nothing ends when the engine stands silent on it.
/// The build cache is left untrimmed on that road
/// ([`super::cache::TrimTheCache`]).
pub(super) fn housekeeping(root: &Path) -> Result<(), String> {
    static KEPT: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    if cfg!(target_os = "linux") || std::env::var_os(environment::IN_CONTAINER).is_some() {
        return Ok(());
    }
    KEPT.get_or_init(|| {
        let alive = match alive(root) {
            Ok(alive) => alive,
            Err(trouble) => {
                println!("{trouble} — this run takes no image and no volume away");
                return Ok(());
            }
        };
        // This process's own: two lines of one tree can be at it at once.
        let said = root
            .join("target")
            .join(format!("linux-housekeeping-{}.txt", std::process::id()));
        let forgotten = forget(&alive, &said);
        let _ = std::fs::remove_file(&said);
        forgotten.map_err(|why| {
            SHARING_MOVED.store(false, Ordering::Relaxed);
            format!("started no container: the engine left the housekeeping ahead of it unanswered — {why}")
        })
    })
    .clone()
}

/// [`housekeeping`]'s removals: the orphan volumes, then the images no
/// checkout names — nothing off a half-read list (`Alive::tags`), and
/// `alive` has said which checkout would not answer. It ends at the
/// first thing the engine gives no answer to.
///
/// The listings are asked as a line's first question
/// ([`engine::Asked::First`]): the wait for the machine's ticket stands
/// between the image's question and these, long enough for the engine to
/// have taken its VM down.
fn forget(alive: &Alive, said: &Path) -> Result<(), String> {
    forget_orphan_volumes(&alive.names, said)?;
    let Some(keep) = &alive.tags else {
        return Ok(());
    };
    let mut list = engine::command();
    list.args([
        "images",
        "--filter",
        &format!("reference={IMAGE}"),
        "--format",
        "json",
    ]);
    let listed = image_tags(&engine::listed(list, engine::Asked::First, said)?);
    for stage in STAGES {
        forget_older_images(&listed, stage, keep, said)?;
    }
    Ok(())
}

fn forget_orphan_volumes(names: &BTreeSet<String>, said: &Path) -> Result<(), String> {
    let mut list = engine::command();
    list.args(["volume", "ls", "--quiet"]);
    let listed = engine::listed(list, engine::Asked::First, said)?;
    for orphan in orphan_volumes(&listed, names) {
        match engine::remove_volume(orphan, said) {
            engine::Removal::Done => {
                println!("removed the orphan volume {orphan} — no checkout here names it");
            }
            engine::Removal::Refused(refused) => {
                after_a_failed_removal(engine::Kind::Volume, orphan, &refused, said)?;
            }
            engine::Removal::Unanswered(why) => return Err(why),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
