//! Remotes: cloning, listing, fetch and push.
//!
//! The only place the application causes network traffic, always by
//! running git. Authentication is git's (`GIT_TERMINAL_PROMPT=0` makes a
//! missing credential helper fail at once).
//!
//! Network commands take a timeout: the backstop for a connection that
//! neither finishes nor fails. Cancellation is the normal early stop.

use std::time::Duration;

mod branch;
mod clone;
mod fetch;
mod list;
mod marks;
mod owner;
mod pull;
mod push;
mod refspec;
mod refusal;
mod route;
mod standing;
mod tags;
mod tracked;
mod tracking_ref;
mod unreached;

pub use self::branch::{
    RemoteBranch, RemoteBranchState, branch_tip, delete_remote_branch, replace_remote_branch,
    untrack_deleted,
};
pub use self::clone::{clone, folder_name_for};
pub use self::fetch::fetch;
pub use self::list::{Remote, Remotes, add, list, read, remove, set_url};
/// The session tests' mock of [`push_marks`] (mry builds it into debug
/// builds only).
#[cfg(debug_assertions)]
pub use self::marks::mock_push_marks;
pub use self::marks::{
    BranchPushRemote, KeptMarks, OriginMarks, PushDefault, PushMarks, clear_origin, kept_marks,
    mark_origin, push_marks,
};
pub use self::owner::{Owner, Owners, Owning};
pub use self::pull::{fast_forward, pull};
/// The session tests' mock of [`push_tracks`] (mry builds it into debug
/// builds only).
#[cfg(debug_assertions)]
pub use self::push::mock_push_tracks;
pub use self::push::{
    PushForce, PushSpec, SendKeys, UpstreamKeys, publish_spec, push, push_spec, push_track,
    push_tracks,
};
pub(crate) use self::route::THIS_REPOSITORY;
pub use self::route::{Marked, PushRoute, Upstream};
pub use self::standing::{HeadBranch, HeadPush, PushFacts, PushStanding, PushTrack, StatusPush};
pub use self::tags::{
    AdvertisedTag, HeldTag, RemoteTag, RemoteTagRef, delete_remote_tag, list_tags,
    parse_ls_remote_tags, push_tag, replace_remote_tag,
};
pub use self::tracked::TrackedBranch;
pub use self::tracking_ref::TrackingRef;
pub use self::unreached::{Unreached, retry_is_idle, unreached};

/// Default time budget for commands that talk to a remote.
///
/// Covers an ordinary fetch of a large repository over a slow link without
/// leaving a hung connection running. Raised by the `network_timeout_secs`
/// settings key (its dialog field is still missing — 実装計画 §7).
pub const DEFAULT_NETWORK_TIMEOUT: Duration = Duration::from_secs(180);
