//! The application singleton: the git and identity gates, app-wide
//! settings, avatars, and the window's saved shape.

use std::sync::Arc;

use platitude_core::version;
use qtbridge::qobject;

use crate::hub::{Feed, Hub};

use super::qml_register;

mod avatars;
mod build_id;
#[cfg(windows)]
mod console;
mod identity;
mod lifecycle;
mod persist;
mod qobject;
#[cfg(unix)]
mod signals;
mod start;

/// A stop from outside the window: a launcher's console on Windows, a
/// signal elsewhere.
#[cfg(windows)]
use console as stop;
#[cfg(unix)]
use signals as stop;

pub use build_id::{build_id, build_tree};

use start::{Assignments, assignments, layout_default, section_open, with_flag, with_layout};
// Also used by the settings screen's `GLOBAL` identity chapter.
pub(crate) use start::app_workdir;

enum AppMsg {
    Stop,
    GitOk {
        version: String,
        supported: bool,
    },
    GitMissing {
        message: String,
    },
    GitError {
        message: String,
    },
    /// An identity read where no repository is (`AppBackend::identity_ask`
    /// numbers it): what git would put on a new commit there, or git's
    /// words where it could not be read at all.
    Identity {
        ask: u64,
        read: Result<IdentityRead, String>,
    },
    /// The settings box's git answered.
    GitPathProbed(GitAnswer),
    /// The readback and verdict travel together: a drain between two
    /// messages would expose `ready` before `unsaved` and dismiss the gate.
    IdentitySaved(Result<platitude_core::identity::IdentityWrite, String>),
}

/// What an identity read answered: `user.*` as configured — what the
/// boxes show — and whether git can record a commit of one's own
/// (`identity::Recorded::recordable`, both people), which is what
/// "missing" means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IdentityRead {
    name: String,
    email: String,
    recordable: bool,
}

/// What the git the settings box names said of itself.
struct GitAnswer {
    /// Which ask this answers (`AppBackend::git_path_ask`).
    ask: u64,
    /// The binary asked: the box's path, or `PATH`'s git for an empty one.
    program: std::path::PathBuf,
    probe: version::Probe,
    /// Whether that is the binary in force, whatever the spelling
    /// (`process::same_program`): an empty box is the git `PATH` resolves,
    /// and separators and Windows case say nothing about which program a
    /// path is.
    in_force: bool,
}

pub struct AppBackend {
    git_state: String,
    git_version: String,
    /// The git that answered is older than [`platitude_core::version::MINIMUM_GIT`].
    /// A badge, not a gate: what an older git cannot do fails with its own
    /// words where it is asked for.
    git_unsupported: bool,
    /// The supported minimum the missing-git screen and the badge print;
    /// core's, so it matches what the check compares against.
    minimum_git: String,
    git_error: String,
    /// "unknown" until the check runs, then "checking" / "missing" /
    /// "ready" / "error". Only "missing" opens the setup screen.
    identity_state: String,
    /// The last identity read asked for (`AppMsg::Identity`): an answer
    /// to an older one — or to one asked before a save, which counts as an
    /// ask — is dropped, so a read that looked before a change cannot land
    /// after the one that looked since.
    identity_ask: u64,
    identity_name: String,
    identity_email: String,
    identity_error: String,
    identity_busy: bool,
    /// Which half of the last save git reports as written; both false
    /// until a save has finished.
    identity_name_saved: bool,
    identity_email_saved: bool,
    /// A save finished without both halves landing. Also means "a save has
    /// been tried", which keeps the marks and the toolbar badge out of a
    /// fresh window.
    identity_unsaved: bool,
    /// The window keeps the platform's own title bar above an ordinary
    /// tab row (`Main.captionMerged`). Read once as the window is created:
    /// a window that came up without a way to close it cannot be taken back.
    system_title_bar: bool,
    /// This build carries the verification harness, so the seats that load
    /// it by URL have something to load (`HarnessSeat.wanted`).
    harness_present: bool,
    /// Auto-fetch interval in minutes; 0 is off. Application-wide: the
    /// answer is about this computer, not a repository.
    auto_fetch_minutes: i32,
    /// Ceiling the settings input enforces.
    auto_fetch_max: i32,
    /// How many git processes run at once (`platitude_core::process::Slots`);
    /// application-wide, being about this machine. The ceiling and the
    /// empty box's fallback are core's.
    git_concurrency: i32,
    git_concurrency_max: i32,
    git_concurrency_default: i32,
    /// How the other worktrees are read for uncommitted work, as the
    /// settings file spells it (`settings::WorktreesReading::word`).
    worktrees_reading: String,
    /// The fixed interval, in seconds — kept while another reading is
    /// chosen. Floor and ceiling are core's
    /// (`session::worktrees_interval_secs`).
    worktrees_interval_secs: i32,
    worktrees_interval_min: i32,
    worktrees_interval_max: i32,
    /// The shortest and the longest interval a repository on screen is read
    /// again at, and the same pair for each other worktree read automatically
    /// (`session::pace`). The range is core's (`session::PaceSecs`);
    /// an emptied box is the default, which is core's too.
    refresh_pace: platitude_core::session::PaceSecs,
    worktrees_pace: platitude_core::session::PaceSecs,
    pace_min_secs: i32,
    pace_max_secs: i32,
    /// Commits a graph opens with; 0 is the whole history (the screen's own
    /// box). Application-wide: it is about how much this person reads.
    initial_commits: i32,
    /// Floor the settings input enforces; the only ceiling is the type's
    /// (`session::log_limit`).
    initial_commits_min: i32,
    /// What an empty input falls back to and shows as its placeholder
    /// (`session::DEFAULT_LOG_LIMIT`).
    initial_commits_default: i32,
    /// The git this computer runs, as the settings file holds it but with
    /// the screen's separators (`urlpath::shown_path`): a path, or empty
    /// for whichever one `PATH` resolves. Application-wide: it is about
    /// the machine.
    git_path: String,
    /// Numbers the asks of [`Self::git_path`]'s git, so that only the last
    /// one's answer is taken. A git put in force moves what
    /// [`GitAnswer::in_force`] was read against, and an answer to an ask
    /// from before it would open the tab in front again for nothing.
    git_path_ask: u64,
    /// The chosen git, having answered and not in force yet: the settings
    /// screen's way out puts it there (`AppBackend::leave_settings`).
    git_waiting: Option<GitAnswer>,
    /// The settings screen is up. A git that answers with it gone has no way
    /// out to wait for.
    settings_open: bool,
    /// What the git at [`Self::git_path`] last answered: "checking" while
    /// asked, then "ok" / "old" / "missing" / "failed" ([`version::Probe`]).
    /// The sentences are the screen's.
    git_path_state: String,
    /// The version string that git printed, empty where it printed none.
    git_path_version: String,
    /// git's or the OS's own words for a probe that failed, passed through.
    git_path_error: String,
    /// Where the git an empty box means is (`Hub::path_git`) — what the box
    /// shows behind an empty value, with the screen's separators.
    git_on_path: String,
    /// Assigned pictures (`Assignment`). Only the settings list reads it,
    /// and it is a handful of rows.
    avatars: Assignments,
    /// How the last assignment was refused: the refusal's kind, the numbers
    /// its sentence takes, and the OS's own words where it made the
    /// failure (`avatar::AvatarRefusal`). All empty means it worked. The
    /// sentence is `Words.avatarFailure`'s
    /// (rules-refs/app-ui.md「Rust に文言を置かない」).
    avatar_error_kind: String,
    avatar_error_facts: Vec<String>,
    avatar_error_said: String,
    /// The picker's patterns, built from the kinds the store accepts so the
    /// two cannot drift. Patterns only: the label is the dialog's.
    avatar_patterns: String,
    /// The corner's name for this binary (`build_id::BuildId`).
    build_tag: String,
    build_release: bool,
    build_commit: String,
    build_tree: String,
    /// Another process is already using the files this one would have
    /// used, so this window is only here to say so and be dismissed.
    already_running: bool,
    /// The directory that other process is holding — the only thing on
    /// screen that tells two builds apart.
    held_elsewhere: String,
    /// Whether the command log is up. Held for the run only: tabs hand it
    /// over like the pane widths (`PageLayout`), but a new launch comes up
    /// with the log down.
    commands_shown: bool,
    /// The left list asked open by the reader in a window with no room for
    /// it (`RepoPage.listHeldOpen`), handed over between tabs as the log's
    /// flag is: the window is the same, so the next tab's list stays open
    /// too until the window has room again.
    list_held_open: bool,
    /// The width the right pane was dragged to under the list's fold for
    /// the room (`PageLayout.rightDraggedWidth`), 0 for none, handed over
    /// between tabs as the list's hold is: the next tab stands on the same
    /// fold.
    right_dragged_width: f64,
    check_feed: Arc<Feed<AppMsg>>,
    stop_listener: Option<stop::Listener>,
}
