//! Settings, window state and avatars — the half of the hub that
//! reads and writes the store.

use super::*;

/// Addresses that have a picture, and its URL. Taken once per row-building
/// pass, so the hub is borrowed once rather than per row.
#[derive(Debug, Clone, Default)]
pub struct AvatarUrls {
    by_email: HashMap<String, String>,
}

impl AvatarUrls {
    /// The current assignments. Empty where there is nowhere to keep
    /// pictures.
    pub fn current() -> Self {
        Hub::with(|hub| hub.avatar_urls()).unwrap_or_default()
    }

    /// The URL for an address as written, or empty — looked up by the key a
    /// face is filed under (`avatar::key`). An address already in that form,
    /// the usual one, is looked up as it stands: a row-building pass asks
    /// once per row.
    pub fn url_of(&self, email: &str) -> String {
        if self.by_email.is_empty() {
            return String::new();
        }
        let keyed =
            email.trim().len() == email.len() && email.chars().all(|c| c.to_lowercase().eq([c]));
        let hit = if keyed {
            self.by_email.get(email)
        } else {
            self.by_email.get(&platitude_core::avatar::key(email))
        };
        hit.cloned().unwrap_or_default()
    }
}

impl Hub {
    // -- settings and state -------------------------------------------------

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// The directory another process is holding, empty when this one got
    /// what it asked for.
    pub fn held_elsewhere(&self) -> &str {
        &self.held_elsewhere
    }

    /// Records the auto-fetch interval, puts it in force on every open tab
    /// and saves. `minutes` has been through `session::auto_fetch_minutes`
    /// (the ceiling).
    pub fn set_auto_fetch_minutes(&mut self, minutes: u32) {
        self.settings.defaults.auto_fetch_minutes = minutes;
        self.reapply_settings();
        if let Err(error) = self.store.save_settings(&self.settings) {
            tracing::warn!(%error, "settings not saved");
        }
    }

    /// Records how much history a graph opens with and puts it in force on
    /// every open tab, restarting their walks (`RepoSession::set_log_limit`).
    /// `None` is the whole history. `commits` has been through
    /// `session::log_limit` (the floor).
    pub fn set_initial_commits(&mut self, commits: Option<u32>) {
        self.settings.defaults.initial_commits = commits;
        self.reapply_settings();
        if let Err(error) = self.store.save_settings(&self.settings) {
            tracing::warn!(%error, "settings not saved");
        }
    }

    /// Records how many git processes run at once, puts it in force on the
    /// slots every session shares (`platitude_core::process::Slots`) and
    /// saves. `concurrency` has been through `process::concurrency` (the
    /// range).
    pub fn set_git_concurrency(&mut self, concurrency: u32) {
        self.settings.defaults.git_concurrency = concurrency;
        self.executor
            .slots()
            .set_limits(platitude_core::process::Limits::of(concurrency));
        self.save_settings_now();
    }

    /// Records how other worktrees are read for uncommitted work,
    /// puts it in force on every open tab and saves. `secs` is the fixed
    /// interval, through `session::worktrees_interval_secs` (the range).
    pub fn set_worktrees_reading(
        &mut self,
        reading: platitude_core::settings::WorktreesReading,
        secs: u32,
    ) {
        self.settings.defaults.worktrees_reading = reading;
        self.settings.defaults.worktrees_interval_secs = secs;
        self.reapply_settings();
        self.save_settings_now();
    }

    /// Records the shortest and the longest interval a repository on screen
    /// is read again at, and the same pair for its other worktrees; puts them
    /// in force on every open tab and saves.
    pub fn set_pace_bounds(
        &mut self,
        refresh: platitude_core::session::PaceSecs,
        worktrees: platitude_core::session::PaceSecs,
    ) {
        self.settings.defaults.refresh_pace = refresh;
        self.settings.defaults.worktrees_pace = worktrees;
        self.reapply_settings();
        self.save_settings_now();
    }

    /// Records which git to run; empty is `PATH`'s. Saved, not put in
    /// force: only a git that answers is, as the settings screen closes
    /// (`AppBackend::leave_settings`), and the file keeps one that does not.
    pub fn set_git_path(&mut self, path: String) {
        if self.settings.defaults.git_path == path {
            return;
        }
        self.settings.defaults.git_path = path;
        self.save_settings_now();
    }

    // -- avatars ------------------------------------------------------------

    /// A `file:` URL for the picture assigned to an address, or empty —
    /// no picture (the identicon draws then), or nowhere to keep pictures
    /// (a screenshot run).
    pub fn avatar_url(&self, email: &str) -> String {
        let (Some(dir), Some(file)) = (
            self.store.avatars_dir(),
            self.settings.avatars.file_of(email),
        ) else {
            return String::new();
        };
        crate::urlpath::file_url(&dir.join(file))
    }

    pub fn avatars(&self) -> &platitude_core::avatar::Avatars {
        &self.settings.avatars
    }

    /// Every assignment resolved to a URL (see [`AvatarUrls`]).
    pub fn avatar_urls(&self) -> AvatarUrls {
        let Some(dir) = self.store.avatars_dir() else {
            return AvatarUrls::default();
        };
        AvatarUrls {
            by_email: self
                .settings
                .avatars
                .list()
                .iter()
                .map(|entry| {
                    (
                        entry.email.clone(),
                        crate::urlpath::file_url(&dir.join(&entry.file)),
                    )
                })
                .collect(),
        }
    }

    /// Files a picture against an address and writes the settings out.
    ///
    /// Answers with the refusal the screen is written from, or `None`
    /// where it worked (`avatar::AvatarRefusal` —
    /// rules-refs/app-ui.md「Rust に文言を置かない」).
    pub fn assign_avatar(
        &mut self,
        email: &str,
        name: &str,
        source: &std::path::Path,
    ) -> Option<platitude_core::avatar::AvatarRefusal> {
        let Some(dir) = self.store.avatars_dir() else {
            return Some(platitude_core::avatar::AvatarError::NoStore.refusal());
        };
        if let Err(error) = self.settings.avatars.assign(&dir, email, name, source) {
            // The error's words go to the log; the screen is written from
            // the kind.
            tracing::warn!(%error, "avatar not assigned");
            return Some(error.refusal());
        }
        self.save_settings_now();
        None
    }

    /// Takes the picture off an address. The person's own file is untouched.
    pub fn remove_avatar(&mut self, email: &str) {
        let Some(dir) = self.store.avatars_dir() else {
            return;
        };
        if self.settings.avatars.remove(&dir, email) {
            self.save_settings_now();
        }
    }

    /// Drops assignments whose image is no longer there. Runs once at
    /// startup.
    pub fn forget_missing_avatars(&mut self) {
        let Some(dir) = self.store.avatars_dir() else {
            return;
        };
        let gone = self.settings.avatars.forget_missing(&dir);
        if gone > 0 {
            tracing::info!(gone, "avatars whose image is missing");
            self.save_settings_now();
        }
    }

    fn save_settings_now(&mut self) {
        if let Err(error) = self.store.save_settings(&self.settings) {
            tracing::warn!(%error, "settings not saved");
        }
    }

    pub fn set_window_state(&mut self, window: platitude_core::settings::WindowState) {
        self.state.window = window;
    }

    pub fn set_layout_state(&mut self, layout: platitude_core::settings::LayoutState) {
        self.state.layout = layout;
    }

    pub fn set_tabs_state(&mut self, tabs: platitude_core::settings::TabsState) {
        self.state.tabs = tabs;
    }

    /// Writes the state out if it has moved since the last write, what is
    /// hidden in each repository taken up with it (`hub::hiding`). Compared
    /// with the last write, not a dirty flag: the window reports on a timer,
    /// and every report would raise the flag.
    pub fn flush_state(&mut self) {
        self.take_up_hiding();
        if self.state == self.saved_state {
            return;
        }
        match self.store.save_state(&self.state) {
            Ok(()) => self.saved_state = self.state.clone(),
            // Left unsaved: the next tick retries, and the file on disk
            // stays the last good one.
            Err(error) => tracing::warn!(%error, "state not saved"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AvatarUrls;

    /// A row's address comes as written; its face is filed under the key
    /// (`avatar::key`), so every spelling of the one address finds it.
    #[test]
    fn a_face_is_found_by_any_spelling_of_its_address() {
        let urls = AvatarUrls {
            by_email: [("äda@example.com".to_string(), "file:///a.png".to_string())].into(),
        };
        for spelling in ["äda@example.com", "ÄDA@Example.COM", " äda@example.com "] {
            assert_eq!(urls.url_of(spelling), "file:///a.png", "{spelling:?}");
        }
        assert_eq!(urls.url_of("grace@example.com"), "");
    }
}
