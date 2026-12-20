//! The worktrees that would not open when a tab was sent to them, and why:
//! what the WORKTREES rows of the tab's repository wear the `!` by
//! (`NavSectionModel::wont_open`; user decision — ask before changing: the
//! row of every worktree that did not open wears it). git's listing tells
//! only of a folder without its `.git`; a `.git` git will not take, another
//! repository in the folder and a git that never answered are found out by
//! asking.
//!
//! Held by the tab: the page a worktree was asked for on goes as the tab
//! leaves the front. A refusal stands until that worktree opens, or a
//! listing answers in its place ([`Refusals::listed`]).

use std::collections::HashSet;

use super::*;
use platitude_core::session::same_path_key;
use platitude_core::worktrees::WorktreeEntry;

/// The worktrees refused, and what the newest listing says of any, each by
/// its path (`session::same_path_key`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refusals {
    /// Why each would not open.
    why: HashMap<String, &'static str>,
    /// Those the newest listing has without their `.git`
    /// (`WorktreeEntry::prunable`), refused or not.
    without_dot_git: HashSet<String>,
}

impl Refusals {
    /// Why the worktree at `path` would not open, the word
    /// `OpenWords.worktreeNotOpenedWhy` says it by; `None` for one nothing
    /// refused.
    pub fn why(&self, path: &str) -> Option<&'static str> {
        // Nothing refused, as in most repositories: no key is spelled per row.
        if self.why.is_empty() {
            return None;
        }
        self.why.get(&same_path_key(path)).copied()
    }

    /// Brings the refusals to a listing, whose word is the newer one wherever
    /// it tells of the folder itself. git looks there for the `.git` alone,
    /// and at no locked worktree nor the repository's own. So a refusal goes
    /// with a worktree no longer listed; with one listed without its
    /// `.git`, and with one the listing before had so, its `.git` put back
    /// since; and, said of a folder gone, wherever git looks. What git made
    /// of a `.git` that is there stays the refusal's to say.
    fn listed(&mut self, entries: &[WorktreeEntry]) {
        let now = entries
            .iter()
            .filter(|entry| entry.prunable)
            .map(|entry| same_path_key(&entry.path))
            .collect();
        let before = std::mem::replace(&mut self.without_dot_git, now);
        self.why.retain(|path, why| {
            entries
                .iter()
                .find(|entry| same_path_key(&entry.path) == *path)
                .is_some_and(|entry| {
                    !entry.prunable
                        && !before.contains(path)
                        && (*why != FOLDER_GONE || entry.locked || entry.main)
                })
        });
    }
}

impl Tab {
    /// Moves the refusals along, and has the worktrees' list read them again
    /// where that changed any.
    fn refusals_moved(&mut self, along: impl FnOnce(&mut Refusals)) {
        let before = self.refusals.clone();
        along(&mut self.refusals);
        if self.refusals != before {
            self.feeds.refusals.push_replace(());
        }
    }
}

/// Tab `tab_id` was sent to the worktree at `path`, which would not open:
/// `why` as in `OpenMsg::Refused::worktree_why`.
pub fn worktree_refused(tab_id: i32, path: &str, why: &'static str) {
    Hub::with(|hub| {
        if let Some(tab) = hub.tabs.get_mut(&tab_id) {
            tab.refusals_moved(|refusals| {
                refusals.why.insert(same_path_key(path), why);
            });
        }
    });
}

/// The worktree at `path` opened in tab `tab_id`.
pub fn worktree_opened(tab_id: i32, path: &str) {
    Hub::with(|hub| {
        if let Some(tab) = hub.tabs.get_mut(&tab_id) {
            tab.refusals_moved(|refusals| {
                refusals.why.remove(&same_path_key(path));
            });
        }
    });
}

/// The refusals of tab `tab_id` brought to the listing its worktrees' list has
/// just taken ([`Refusals::listed`]); none for a tab not open.
pub fn refusals_listed(tab_id: i32, entries: &[WorktreeEntry]) -> Refusals {
    Hub::with(|hub| {
        let tab = hub.tabs.get_mut(&tab_id)?;
        tab.refusals.listed(entries);
        Some(tab.refusals.clone())
    })
    .flatten()
    .unwrap_or_default()
}

/// The refusals of tab `tab_id` now; none for a tab not open.
pub fn refusals_of(tab_id: i32) -> Refusals {
    Hub::with(|hub| Some(hub.tabs.get(&tab_id)?.refusals.clone()))
        .flatten()
        .unwrap_or_default()
}
