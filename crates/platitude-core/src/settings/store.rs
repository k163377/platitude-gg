//! The pair of files, and everything that reads or writes them.

use std::path::{Path, PathBuf};

use super::toml::{read_table, write_atomically};
use super::{
    Build, CONFIG_DIR_ENV, Env, Platform, SETTINGS_FILE, STATE_FILE, Settings, State, StoreError,
};

/// Where the two files are, or that there are none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    pub(super) settings_path: Option<PathBuf>,
    pub(super) state_path: Option<PathBuf>,
}

impl Store {
    /// The store this process should use, with a development build's own
    /// copy filled in the first time it runs.
    pub fn discover(build: Build) -> Self {
        Self::open(Platform::HOST, &Env::system(), build)
    }

    /// [`Store::discover`] with the platform and the environment handed
    /// over, for tests.
    fn open(platform: Platform, env: &Env, build: Build) -> Self {
        let store = Self::locate(platform, env, build);
        if build.is_dev() {
            let shipped = Self::locate(platform, env, Build::SHIPPED);
            // Only where the two differ: `locate` hands a named directory
            // to every build, and a store cannot seed itself.
            if shipped != store {
                store.seed_from(&shipped);
            }
        }
        store
    }

    /// `PGG_CONFIG_DIR` wins: a path puts both files in it whichever build
    /// asks (two runs sharing one `--config-dir` are how the saved layout
    /// is tested), and an empty value asks for no files at all. With it
    /// unset, a driven build ([`Build::driven`]) gets no files either.
    pub fn locate(platform: Platform, env: &Env, build: Build) -> Self {
        if let Some(dir) = env.get(CONFIG_DIR_ENV) {
            if dir.is_empty() {
                return Self::ephemeral();
            }
            return Self::at(Path::new(dir));
        }
        if build.driven {
            return Self::ephemeral();
        }
        Self::platform_paths(platform, env, build)
    }

    pub fn at(dir: &Path) -> Self {
        Self {
            settings_path: Some(dir.join(SETTINGS_FILE)),
            state_path: Some(dir.join(STATE_FILE)),
        }
    }

    /// Reads nothing and writes nothing.
    pub fn ephemeral() -> Self {
        Self {
            settings_path: None,
            state_path: None,
        }
    }

    pub fn settings_path(&self) -> Option<&Path> {
        self.settings_path.as_deref()
    }

    pub fn state_path(&self) -> Option<&Path> {
        self.state_path.as_deref()
    }

    /// Where assigned pictures are kept: beside `settings.toml`, the file
    /// that indexes them.
    pub fn avatars_dir(&self) -> Option<PathBuf> {
        self.settings_path
            .as_deref()
            .and_then(Path::parent)
            .map(|dir| dir.join(crate::avatar::DIR_NAME))
    }

    #[cfg(test)]
    pub fn is_ephemeral(&self) -> bool {
        self.settings_path.is_none() && self.state_path.is_none()
    }

    /// Starts a development build off as a copy of the real files, so its
    /// first run opens on the tabs and layout the person was in. Once
    /// only, into a store holding neither file. A failed copy is only
    /// logged: a store of its own, however empty, still works.
    pub fn seed_from(&self, source: &Store) {
        let (Some(settings), Some(state)) = (self.settings_path(), self.state_path()) else {
            return;
        };
        if settings.exists() || state.exists() {
            return;
        }
        if let Err(error) = self.copy_from(source) {
            tracing::warn!(%error, "this build starts with an empty store of its own");
        }
    }

    fn copy_from(&self, source: &Store) -> std::io::Result<()> {
        for (from, to) in [
            (source.settings_path(), self.settings_path()),
            (source.state_path(), self.state_path()),
        ] {
            let (Some(from), Some(to)) = (from, to) else {
                continue;
            };
            if !from.is_file() {
                continue;
            }
            if let Some(dir) = to.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::copy(from, to)?;
        }
        // An index whose pictures did not come along draws rows that never
        // fill. One level: the directory holds only files.
        let (Some(from), Some(to)) = (source.avatars_dir(), self.avatars_dir()) else {
            return Ok(());
        };
        if !from.is_dir() {
            return Ok(());
        }
        std::fs::create_dir_all(&to)?;
        for entry in std::fs::read_dir(&from)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                std::fs::copy(entry.path(), to.join(entry.file_name()))?;
            }
        }
        Ok(())
    }

    pub fn load_settings(&self) -> Settings {
        Settings::from_table(&read_table(self.settings_path.as_deref()))
    }

    pub fn load_state(&self) -> State {
        State::from_table(&read_table(self.state_path.as_deref()))
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), StoreError> {
        let Some(path) = self.settings_path.as_deref() else {
            return Ok(());
        };
        write_atomically(path, &settings.to_table().to_string())
    }

    pub fn save_state(&self, state: &State) -> Result<(), StoreError> {
        let Some(path) = self.state_path.as_deref() else {
            return Ok(());
        };
        write_atomically(path, &state.to_table().to_string())
    }
}

#[cfg(test)]
mod tests;
