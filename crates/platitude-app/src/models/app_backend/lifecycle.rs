//! Starting the application up, and draining what answers.

use super::*;

impl AppBackend {
    pub(super) fn start_up(&mut self) {
        self.check_feed
            .attach(crate::hub::Wake::drain(self, Self::drain));
        if self.stop_listener.is_none() {
            match stop::listen(Arc::clone(&self.check_feed)) {
                Ok(listener) => self.stop_listener = listener,
                // `cargo xtask shipped` reads this line, word for word.
                Err(error) => tracing::warn!(%error, "could not listen for a stop from outside"),
            }
        }
        if self.already_running {
            return;
        }
        let feed = Arc::clone(&self.check_feed);
        let spawned = Hub::with(|hub| {
            let Some(handle) = hub.runtime_handle() else {
                return false;
            };
            let executor = hub.executor();
            handle.spawn(async move {
                let cancel = tokio_util::sync::CancellationToken::new();
                let msg = match version::detect(&executor, &cancel).await {
                    Ok(v) => AppMsg::GitOk {
                        supported: v.supported(),
                        version: v.raw,
                    },
                    Err(e @ platitude_core::GitError::GitNotFound { .. }) => AppMsg::GitMissing {
                        message: e.to_string(),
                    },
                    Err(e) => AppMsg::GitError {
                        message: e.to_string(),
                    },
                };
                feed.push(msg);
            });
            true
        })
        .unwrap_or(false);
        if !spawned {
            self.git_state = "error".into();
            self.git_error = "internal: runtime unavailable".into();
            self.git_state_changed();
        }
    }

    /// Asks one candidate git for its version, without touching the git in
    /// force (`version::probe` builds its own executor); the answer is
    /// [`Self::take_git_answer`]'s.
    pub(super) fn begin_git_path_check(&mut self, path: String) {
        self.git_path_state = "checking".into();
        self.git_path_version.clear();
        self.git_path_error.clear();
        // Another is asked, so the one waiting is no longer the choice.
        self.git_waiting = None;
        self.git_path_ask += 1;
        let ask = self.git_path_ask;
        self.git_path_changed();
        let feed = Arc::clone(&self.check_feed);
        let spawned = Hub::with(|hub| {
            let Some(handle) = hub.runtime_handle() else {
                return false;
            };
            // An empty box means the git `PATH` resolves, as the run found it.
            let program = if path.is_empty() {
                hub.path_git().to_path_buf()
            } else {
                std::path::PathBuf::from(path)
            };
            let in_use = std::path::PathBuf::from(hub.executor().program());
            handle.spawn(async move {
                let cancel = tokio_util::sync::CancellationToken::new();
                let probe = version::probe(&program, &cancel).await;
                // Blocking: the compare reads the filesystem, and a path on
                // a server that is not answering blocks as long as it does.
                let asked = program.clone();
                let in_force = tokio::task::spawn_blocking(move || {
                    platitude_core::process::same_program(&asked, &in_use)
                })
                .await
                .unwrap_or(false);
                feed.push(AppMsg::GitPathProbed(GitAnswer {
                    ask,
                    program,
                    probe,
                    in_force,
                }));
            });
            true
        })
        .unwrap_or(false);
        if !spawned {
            self.git_path_state = "failed".into();
            self.git_path_error = "internal: runtime unavailable".into();
            self.git_path_changed();
        }
    }

    pub(super) fn begin_identity_check(&mut self) {
        self.identity_state = "checking".into();
        self.ask_identity();
    }

    /// Reads the identity again over an answer already given — the window
    /// coming back, a save landed: every open tab's (`Hub::refresh_authors`)
    /// and the window's own ([`Self::recheck_own_identity`]).
    pub(super) fn recheck_identity(&mut self) {
        Hub::with(|hub| hub.refresh_authors());
        self.recheck_own_identity();
    }

    /// The window's own identity read again over an answer already given,
    /// alone where a tab's is asked by its own road: a refresh asked by
    /// hand reads the tab in front's with the rest of it
    /// (`RepoSession::refresh_quick`), and that tab holds the one session
    /// open (`Hub::refresh_authors` would ask it a second time). The state
    /// stays as it is meanwhile: `checking` would close a gate standing — a
    /// close it reads as the person waving it away (`IdentityGate`) — and
    /// drop the band's badge until the answer. Not before the start's own
    /// check has answered, nor over a save out (its read-back answers
    /// first, and this is asked after it).
    pub(super) fn recheck_own_identity(&mut self) {
        if matches!(self.identity_state.as_str(), "ready" | "missing" | "error")
            && !self.identity_busy
        {
            self.ask_identity();
        }
    }

    /// Asks git, where no repository is (`app_workdir`), what identity it
    /// would record a commit with — numbered, so only the last ask lands
    /// (`take_identity`).
    fn ask_identity(&mut self) {
        self.identity_ask += 1;
        let ask = self.identity_ask;
        let feed = Arc::clone(&self.check_feed);
        Hub::with(|hub| {
            let Some(handle) = hub.runtime_handle() else {
                return;
            };
            let executor = hub.executor();
            handle.spawn(async move {
                let cancel = tokio_util::sync::CancellationToken::new();
                let read = platitude_core::identity::load(&executor, &app_workdir(), &cancel)
                    .await
                    .map(super::IdentityRead::of)
                    .map_err(|e| e.to_string());
                feed.push(AppMsg::Identity { ask, read });
            });
        });
    }

    pub(super) fn write_identity(&mut self, name: String, email: String) {
        if self.identity_busy {
            return;
        }
        self.identity_busy = true;
        // A read out now looked before the save: its answer is dropped.
        self.identity_ask += 1;
        self.identity_error = String::new();
        // The marks describe the save that is starting.
        self.identity_name_saved = false;
        self.identity_email_saved = false;
        self.identity_unsaved = false;
        self.identity_changed();
        let values = platitude_core::identity::IdentityValues::new(&name, &email);
        let feed = Arc::clone(&self.check_feed);
        // Held by the hub, so the window cannot close between the pair's
        // two `git config` writes (`hub::saves`).
        let spawned = Hub::with(|hub| {
            // Not the read executor: its timeout would kill a slow
            // `git config` and leave one half written (`Hub::save_executor`).
            let executor = hub.save_executor();
            hub.spawn_save(async move {
                use platitude_core::identity::{self, ConfigScope};
                let cancel = tokio_util::sync::CancellationToken::new();
                let workdir = app_workdir();
                let written = identity::set_identity(
                    &executor,
                    &workdir,
                    &values,
                    ConfigScope::Global,
                    &cancel,
                )
                .await;
                feed.push(AppMsg::IdentitySaved(written.map_err(|e| e.to_string())));
            })
        })
        .unwrap_or(false);
        if !spawned {
            self.identity_busy = false;
            self.identity_error = "internal: runtime unavailable".into();
            self.identity_changed();
        }
    }

    fn drain(&mut self) {
        let mut check_identity = false;
        let mut wrote = false;
        let mut probed = false;
        let mut replaced = false;
        for msg in self.check_feed.drain() {
            match msg {
                AppMsg::Stop => {
                    // What `cargo xtask shipped` waits for, word for word.
                    tracing::info!("a stop from outside requested window close");
                    self.exit_requested();
                }
                AppMsg::GitOk { version, supported } => {
                    self.git_state = "ok".into();
                    self.git_version = version;
                    self.git_unsupported = !supported;
                    check_identity = true;
                }
                AppMsg::GitMissing { message } => {
                    self.git_state = "missing".into();
                    self.git_error = message;
                }
                AppMsg::GitError { message } => {
                    self.git_state = "error".into();
                    self.git_error = message;
                }
                // A failure is not "missing": git could not answer, so the
                // setup screen stays away.
                AppMsg::Identity { ask, read } => self.take_identity(ask, read),
                AppMsg::GitPathProbed(answer) => {
                    let Some(another) = self.take_git_answer(answer) else {
                        continue;
                    };
                    probed = true;
                    replaced |= another;
                }
                AppMsg::IdentitySaved(written) => {
                    self.finish_identity(written);
                    // Even a half-landed write changed the configuration.
                    wrote = true;
                }
            }
        }
        if check_identity {
            self.start_identity_check();
        }
        if wrote {
            // Open repositories hold their own copy of the configuration,
            // and whether git can record one is git's to say.
            self.recheck_identity();
        }
        if probed {
            self.git_path_changed();
        }
        self.git_state_changed();
        self.identity_changed();
        if replaced {
            self.tell_git_replaced();
        }
    }

    /// The settings screen closed: the open repositories read
    /// `rebase.updateRefs` again (`Hub::reread_update_refs`), and the git
    /// chosen there comes into force.
    pub(super) fn close_settings(&mut self) {
        Hub::with(|hub| hub.reread_update_refs());
        if self.leave_settings() {
            self.git_path_changed();
            self.git_state_changed();
            self.tell_git_replaced();
        }
    }

    /// What was read with the git before is asked again: the identity here,
    /// as behind the start's own answer — what git's system-wide files say is
    /// each install's —, and the tab in front by whoever hears `gitReplaced`.
    fn tell_git_replaced(&mut self) {
        self.start_identity_check();
        self.identity_changed();
        self.git_replaced();
    }
}
