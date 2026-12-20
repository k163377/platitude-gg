//! The engine's build cache, held to what the images on this machine
//! still share.

use std::sync::atomic::{AtomicBool, Ordering};

use super::engine;

/// What the build cache may hold of what no image holds. buildkit never
/// counts or prunes a record an image shares (code-costs-windows-x64.md
/// §コンテナのイメージと build cache), so this is not what keeps a checkout
/// that is behind from building cold — the keep set of
/// [`super::housekeeping::forget_older_images`] is.
///
/// Every stage is tagged, so unshared cache is dead generations and
/// context snapshots: hoard none. Not zero, which reads as no ceiling at
/// all. A size, not an age: what is bounded is disk.
const CACHE_CEILING: u64 = 64 * 1024 * 1024;

/// Set when this line moved what the build cache is shared with: it
/// built an image ([`super::image::build_image`]) or took one away
/// ([`super::housekeeping::forget_older_images`]). Removing is the one that
/// usually fires: it leaves a generation's records nobody's, on a line that
/// built nothing.
pub(super) static SHARING_MOVED: AtomicBool = AtomicBool::new(false);

/// The build cache, cut back to [`CACHE_CEILING`] when the line that
/// moved the sharing ([`SHARING_MOVED`]) is done.
///
/// Not between the stages of one line: `bare` builds an image out of the
/// previous one's cache, so a trim in [`super::image::ensure_image`] would
/// take what the next stage asks for. A guard, so it runs on every road
/// out; declared under the ticket, so its engine command is counted. Held
/// by [`super::run`] and by [`super::sweep_the_volume`], whose housekeeping
/// can move the sharing too.
pub(super) struct TrimTheCache;

impl Drop for TrimTheCache {
    fn drop(&mut self) {
        if !SHARING_MOVED.load(Ordering::Relaxed) {
            return;
        }
        // This process's own, as [`super::image::built`]'s is.
        let said = crate::tree::workspace_root()
            .join("target")
            .join(format!("linux-trim-{}.txt", std::process::id()));
        let trimmed = engine::trim_build_cache(CACHE_CEILING, &said);
        let _ = std::fs::remove_file(&said);
        match trimmed {
            Ok(freed) => println!(
                "trimmed the unreferenced build cache to {} MiB — freed {freed}",
                CACHE_CEILING >> 20
            ),
            Err(said) => println!(
                "left the build cache alone — {} would not trim it ({said})",
                engine::NAME
            ),
        }
    }
}
