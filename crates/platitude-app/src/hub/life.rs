//! The hub's own life: install, access, shutdown — plus the runtime and
//! git handles everything else asks for.

use super::*;

impl Hub {
    /// Installs the hub into the main thread. Call once before the event loop starts.
    pub fn install(runtime: tokio::runtime::Runtime, store: Store, held_elsewhere: String) {
        let settings = store.load_settings();
        let state = store.load_state();
        tracing::info!(
            settings = ?store.settings_path(),
            state = ?store.state_path(),
            "settings store"
        );
        let path_git = PathBuf::from(platitude_core::process::path_git());
        let chosen = resolve_git(&runtime, &settings.defaults.git_path, &path_git);
        // Installed before anything clones the executor: every spawn goes
        // through a clone, so the cap is application-wide
        // (`platitude_core::process::Slots`).
        let slots = Arc::new(platitude_core::process::Slots::new(
            platitude_core::process::Limits::of(settings.defaults.git_concurrency),
        ));
        let executor = chosen.scheduled(slots);
        HUB.with(|h| {
            *h.borrow_mut() = Some(Hub {
                runtime: Some(runtime),
                executor,
                path_git,
                tabs: HashMap::new(),
                next_tab_id: 0,
                parked_writes: Vec::new(),
                rule_books: HashMap::new(),
                saves: saves::Saves::default(),
                store,
                settings,
                saved_state: state.clone(),
                state,
                held_elsewhere,
            });
        });
        Hub::with(Hub::forget_missing_avatars);
    }

    /// Runs `f` with the hub; `None` (logged) before `install`.
    pub fn with<R>(f: impl FnOnce(&mut Hub) -> R) -> Option<R> {
        HUB.with(|h| {
            let mut guard = h.borrow_mut();
            match guard.as_mut() {
                Some(hub) => Some(f(hub)),
                None => {
                    tracing::error!("hub used before install");
                    None
                }
            }
        })
    }

    /// Shuts down all sessions and the runtime. Call after the event loop returns.
    pub fn shutdown() {
        let hub = HUB.with(|h| h.borrow_mut().take());
        if let Some(mut hub) = hub {
            // Past the event loop the run's watchdog cannot see: the
            // stations name the step a hung shutdown was on
            // (`harness::deadline`).
            crate::harness::station(crate::harness::Station::SettingsFlush);
            hub.flush_state();
            crate::harness::station(crate::harness::Station::TabsClosing);
            let mut writes: Vec<_> = std::mem::take(&mut hub.parked_writes)
                .into_iter()
                .map(|parked| parked.write)
                .collect();
            // Joined with the sessions' writes (`hub::saves`).
            let saves = hub.saves.take_all();
            let saves_joined = saves.len();
            writes.extend(saves);
            for (_, tab) in hub.tabs.drain() {
                if let Some(session) = tab.session {
                    session.close();
                    if let Some(write) = session.take_write_join() {
                        writes.push(write);
                    }
                }
            }
            if let Some(rt) = hub.runtime.take() {
                // Waited out: `kill_on_drop` would end git mid-write.
                // Normally git has answered and only the reads behind the
                // last write are left, which the close above stops — the
                // window does not close while git writes (`Hub::writes_settled`).
                crate::harness::station(crate::harness::Station::WritesJoining);
                rt.block_on(async {
                    for write in writes {
                        if let Err(error) = write.await {
                            tracing::warn!(%error, "a write loop did not end cleanly");
                        }
                    }
                });
                // What a rename among them moved; the first does not wait on git.
                hub.flush_state();
                // For a person reading a `quit-save-held` run's log: the run itself is
                // judged by its gitconfig (`xtask::verify::shim::held_save_landed`).
                crate::harness::said(&format!("writes_joined saves={saves_joined}"));
                crate::harness::station(crate::harness::Station::RuntimeStopping);
                rt.shutdown_timeout(std::time::Duration::from_secs(2));
            }
        }
    }

    pub fn runtime_handle(&self) -> Option<tokio::runtime::Handle> {
        self.runtime.as_ref().map(|r| r.handle().clone())
    }

    /// Runs `save` — a configuration write outside any session — and holds
    /// it until it ends (`hub::saves`). `false` with no runtime.
    pub fn spawn_save(
        &mut self,
        save: impl std::future::Future<Output = ()> + Send + 'static,
    ) -> bool {
        let Some(handle) = self.runtime_handle() else {
            return false;
        };
        // Holds only where a run asked for it (`harness::held_save`).
        self.saves.hold(handle.spawn(async move {
            crate::harness::held_save().await;
            save.await;
        }));
        true
    }

    pub fn executor(&self) -> GitExecutor {
        self.executor.clone()
    }

    /// The handle a configuration save runs on: the application's git with
    /// no stock time budget, as the local write lane (`hub::saves`).
    pub fn save_executor(&self) -> GitExecutor {
        saves::executor_for(&self.executor)
    }

    /// Where the git in force is. Read off the executor, so it cannot name a
    /// binary other than the one spawned.
    pub fn git_program(&self) -> String {
        self.executor.program().to_string_lossy().into_owned()
    }

    /// The git an empty box in the settings means, and what that box shows:
    /// the one a bare `git` names, as this run found it at install.
    pub fn path_git(&self) -> &std::path::Path {
        &self.path_git
    }

    /// Puts `program` in force: every session opened and every command asked
    /// from here on spawns it, in the same slots. What already holds a handle
    /// keeps the git it holds — a write runs to its end on the git it began
    /// on — and the one session standing, the front tab's, is opened again
    /// for it (`TabsModel::reopen`).
    pub fn put_git_in_force(&mut self, program: &std::path::Path) {
        let slots = Arc::clone(self.executor.slots());
        self.executor = GitExecutor::new(program).scheduled(slots);
        tracing::info!(program = %program.display(), "git chosen in the settings");
    }
}

/// Which git the run starts on — the settings' `git_path`, or `path_git`
/// where it is empty. A git chosen later takes its place
/// ([`Hub::put_git_in_force`]).
///
/// A named git that does not answer falls back to `PATH`'s (gitの扱い.md
/// §対応範囲): obeying it would put the window behind the missing-git
/// gate, which has no way to the settings box that could fix the path. The
/// box says why in red each time the screen opens (`SettingsAppPane.load`),
/// and the first opening it answers at puts it in force on the way out.
fn resolve_git(
    runtime: &tokio::runtime::Runtime,
    git_path: &str,
    path_git: &std::path::Path,
) -> GitExecutor {
    if git_path.is_empty() {
        let executor = GitExecutor::new(path_git);
        // `cargo xtask perf` reports which git a run started off this line and the one below.
        tracing::info!(program = %executor.program().display(), "git from PATH");
        return executor;
    }
    // Startup time (internal-docs/性能.md §予算): one `git --version`, only when
    // the settings name a git.
    let cancel = tokio_util::sync::CancellationToken::new();
    let probe = runtime.block_on(platitude_core::version::probe(git_path, &cancel));
    if probe.answered() {
        let executor = GitExecutor::new(git_path);
        tracing::info!(
            program = git_path,
            version = probe.version(),
            "git from settings"
        );
        return executor;
    }
    let executor = GitExecutor::new(path_git);
    tracing::warn!(
        path = git_path,
        outcome = ?probe,
        program = %executor.program().display(),
        "the git named in the settings did not answer; running the one on PATH"
    );
    executor
}
