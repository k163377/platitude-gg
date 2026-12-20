//! The sweep of this checkout's build volume.

use std::path::Path;

use super::cache::TrimTheCache;
use super::image::{built, image_tag};
use super::launch::in_container;
use super::line::{command_line, stage_for};

/// The container's half of a tail's sweep (`crate::sweep`), run against
/// this checkout's build volume.
///
/// The volume carries its own stamp, so this starts whatever this
/// machine's key says and the verb compares the volume's keys
/// (`sweep::asks`); `whatever_the_key_says` (stage 3) skips that on both
/// sides alike. In a container of its own: the gate's goes down with its
/// side, and the volume outlives it. It never builds an image: a tag that
/// is not there is one nothing has built in the volume under.
pub(crate) fn sweep_the_volume(
    root: &Path,
    rank: crate::budget::Rank,
    whatever_the_key_says: bool,
) -> Result<(), String> {
    if cfg!(target_os = "linux") {
        // There is no volume: the container drops out here and both
        // sides build in the one directory the caller has just swept.
        return Ok(());
    }
    let told = if whatever_the_key_says {
        &crate::sweep::SWEEP
    } else {
        &crate::sweep::IF_MOVED
    };
    let rest: Vec<String> = told.call.split_whitespace().map(str::to_string).collect();
    let tag = image_tag(root, stage_for(&rest))?;
    if !built(root, &tag)? {
        return Err(format!(
            "{tag} is not built, so nothing here has built in the volume either"
        ));
    }
    let command = command_line(&rest, None);
    let _room = crate::budget::standalone(
        root,
        crate::budget::weight_of(&command, false),
        rank,
        "the container's sweep",
    )?;
    let _busy = crate::still::busy(root, "linux")?;
    // Housekeeping on this road can take a generation's last image away
    // ([`TrimTheCache`]).
    let _cache = TrimTheCache;
    in_container(root, &tag, &command, false, None, None, None)
}
