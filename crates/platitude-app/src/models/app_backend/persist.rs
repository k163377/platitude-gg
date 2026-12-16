//! Writing the window, its layout and the live defaults back to the
//! settings store.

use super::*;

/// Where the window stands, as it reports itself (`WindowShape.reportState`):
/// `x` / `y` / `width` / `height` — its windowed shape, less the frame's
/// slop — and `maximized`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct WindowPlace {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    maximized: bool,
}

impl crate::encode::Record for WindowPlace {
    fn to_map(&self) -> qtbridge::qtbridge_type_lib::QVariantMap {
        crate::encode::Fields::new()
            .put("x", &self.x)
            .put("y", &self.y)
            .put("width", &self.width)
            .put("height", &self.height)
            .put("maximized", &self.maximized)
            .done()
    }

    fn from_map(map: &qtbridge::qtbridge_type_lib::QVariantMap) -> Option<Self> {
        use crate::encode::field;
        Some(Self {
            x: field(map, "x")?,
            y: field(map, "y")?,
            width: field(map, "width")?,
            height: field(map, "height")?,
            maximized: field(map, "maximized")?,
        })
    }
}

impl AppBackend {
    /// Sets how often every open repository fetches, in minutes; zero (the
    /// blank input) is off. The ceiling is core's
    /// (`session::auto_fetch_minutes`): a hand-written `settings.toml`
    /// sets the same field, so a limit here would be a second answer.
    pub(super) fn apply_auto_fetch_minutes(&mut self, minutes: i32) {
        let asked = platitude_core::session::auto_fetch_minutes(minutes.max(0).unsigned_abs());
        let minutes = asked as i32;
        if self.auto_fetch_minutes == minutes {
            return;
        }
        self.auto_fetch_minutes = minutes;
        Hub::with(|hub| hub.set_auto_fetch_minutes(asked));
        self.settings_changed();
    }

    /// Sets how much history every graph opens with; zero is the whole of
    /// it. The floor is core's (`session::log_limit`), as above.
    pub(super) fn apply_initial_commits(&mut self, commits: i32) {
        let asked = match commits.max(0).unsigned_abs() {
            0 => None,
            count => Some(platitude_core::session::log_limit(count)),
        };
        // Saturating: `settings.toml` can hold a count past `i32`.
        let commits = asked.map_or(0, crate::encode::shown_count);
        if self.initial_commits == commits {
            return;
        }
        self.initial_commits = commits;
        Hub::with(|hub| hub.set_initial_commits(asked));
        self.settings_changed();
    }

    /// Sets how many git processes the application runs at once. The
    /// range is core's (`process::concurrency`), as above. Zero (the blank
    /// input) is the default: no git at all is not something to ask for.
    pub(super) fn apply_git_concurrency(&mut self, concurrency: i32) {
        let asked = match concurrency.max(0).unsigned_abs() {
            0 => platitude_core::process::default_concurrency(),
            count => platitude_core::process::concurrency(count),
        };
        let concurrency = asked as i32;
        if self.git_concurrency == concurrency {
            return;
        }
        self.git_concurrency = concurrency;
        Hub::with(|hub| hub.set_git_concurrency(asked));
        self.settings_changed();
    }

    /// Sets how the other worktrees are read for uncommitted work —
    /// automatically, at a fixed interval, or not at all — and the fixed
    /// interval, which is kept whichever is chosen. A word that names no
    /// reading leaves the reading as it is. Zero seconds (the blank input)
    /// keeps the number held; the range is core's
    /// (`session::worktrees_interval_secs`), as above.
    pub(super) fn apply_worktrees_reading(&mut self, reading: &str, secs: i32) {
        let chosen = platitude_core::settings::WorktreesReading::from_word(reading)
            .or_else(|| {
                platitude_core::settings::WorktreesReading::from_word(&self.worktrees_reading)
            })
            .unwrap_or_default();
        let asked = match secs.max(0).unsigned_abs() {
            0 => self.worktrees_interval_secs.max(0).unsigned_abs(),
            secs => secs,
        };
        let asked = platitude_core::session::worktrees_interval_secs(asked);
        let secs = asked as i32;
        if self.worktrees_reading == chosen.word() && self.worktrees_interval_secs == secs {
            return;
        }
        self.worktrees_reading = chosen.word().to_string();
        self.worktrees_interval_secs = secs;
        Hub::with(|hub| hub.set_worktrees_reading(chosen, asked));
        self.settings_changed();
    }

    /// Sets the shortest and the longest interval a repository on screen is
    /// read again at (`refresh`) and the same pair for each other worktree
    /// read automatically (`worktrees`); `None` leaves a pair as it is, and
    /// zero (an emptied box) is that bound's default. The range — and a
    /// ceiling never under its floor — is core's (`session::PaceSecs`), as
    /// above.
    pub(super) fn apply_pace_bounds(
        &mut self,
        refresh: Option<(i32, i32)>,
        worktrees: Option<(i32, i32)>,
    ) {
        use platitude_core::session::PaceSecs;
        let fallback = platitude_core::settings::Defaults::default();
        let pair = |asked: Option<(i32, i32)>, held: PaceSecs, default: PaceSecs| {
            let pick = |asked: i32, default: u32| match asked.max(0).unsigned_abs() {
                0 => default,
                secs => secs,
            };
            asked.map_or(held, |(floor, ceiling)| {
                PaceSecs::new(
                    pick(floor, default.floor()),
                    pick(ceiling, default.ceiling()),
                )
            })
        };
        let refresh = pair(refresh, self.refresh_pace, fallback.refresh_pace);
        let worktrees = pair(worktrees, self.worktrees_pace, fallback.worktrees_pace);
        if (refresh, worktrees) == (self.refresh_pace, self.worktrees_pace) {
            return;
        }
        (self.refresh_pace, self.worktrees_pace) = (refresh, worktrees);
        Hub::with(|hub| hub.set_pace_bounds(refresh, worktrees));
        self.settings_changed();
    }

    /// The settings screen has just opened: asks the path it shows for its
    /// version. On every open, because the file on disk can change without
    /// the path being retyped.
    pub(super) fn begin_git_path_screen(&mut self) {
        self.settings_open = true;
        let path = self.git_path.clone();
        self.begin_git_path_check(path);
    }

    /// Records which git this computer runs, and asks that one for its
    /// version: one that answers comes into force on the way out of the
    /// screen ([`Self::leave_settings`]).
    ///
    /// A value that did not move is neither asked nor written: the held one
    /// is the file's with the screen's separators, and the way out of the
    /// screen writes every box back.
    ///
    /// Trimmed here as well as when read from the file
    /// (`settings::toml::text`), so the box and the file agree, separators
    /// aside, before the first save.
    pub(super) fn apply_git_path(&mut self, path: &str) {
        let path = path.trim();
        if self.git_path == path {
            return;
        }
        self.git_path = path.to_string();
        Hub::with(|hub| hub.set_git_path(path.to_string()));
        self.begin_git_path_check(path.to_string());
    }

    /// Takes what the box's git said. One that answered and is not in force,
    /// an old one too (gitの扱い.md §対応範囲), waits for the screen's way
    /// out, so a choice thought better of costs nothing (user decision — ask
    /// before changing); with the screen gone it is in force at once. One
    /// that did not answer leaves the git in force alone and says why under
    /// the box.
    ///
    /// `None` where the answer is to an ask since replaced; otherwise
    /// whether another git came into force.
    pub(super) fn take_git_answer(&mut self, answer: GitAnswer) -> Option<bool> {
        if answer.ask != self.git_path_ask {
            return None;
        }
        self.git_path_version = answer.probe.version().to_string();
        self.git_path_error.clear();
        self.git_path_state = match &answer.probe {
            version::Probe::Supported(_) => "ok",
            version::Probe::Old(_) => "old",
            version::Probe::Missing => "missing",
            version::Probe::Failed { message } => {
                self.git_path_error.clone_from(message);
                "failed"
            }
        }
        .into();
        if !answer.probe.answered() {
            return Some(false);
        }
        if !answer.in_force && self.settings_open {
            self.git_waiting = Some(answer);
            return Some(false);
        }
        Some(self.run_on(&answer))
    }

    /// The settings screen closed: the git waiting for it comes into force.
    /// Answers whether one did.
    pub(super) fn leave_settings(&mut self) -> bool {
        self.settings_open = false;
        match self.git_waiting.take() {
            Some(answer) => self.run_on(&answer),
            None => false,
        }
    }

    /// The box's git is the window's: its version is the one the window
    /// names. Answers whether it took another's place, which what was read
    /// with that one has to hear of ([`Self::tell_git_replaced`]).
    fn run_on(&mut self, answer: &GitAnswer) -> bool {
        self.git_version = answer.probe.version().to_string();
        self.git_unsupported = matches!(answer.probe, version::Probe::Old(_));
        if answer.in_force {
            return false;
        }
        Hub::with(|hub| hub.put_git_in_force(&answer.program));
        true
    }

    pub(super) fn write_window(&self, place: &WindowPlace) {
        let WindowPlace {
            x,
            y,
            width,
            height,
            maximized,
        } = *place;
        Hub::with(|hub| {
            let previous = hub.state().window;
            hub.set_window_state(platitude_core::settings::WindowState {
                // A maximized window reports the screen's size; keep the
                // last normal geometry so restoring goes back to it. Filed
                // as the windowed shape, those numbers would become the next
                // launch's restore rectangle and feed themselves.
                x: if maximized { previous.x } else { Some(x) },
                y: if maximized { previous.y } else { Some(y) },
                width: if maximized {
                    previous.width
                } else {
                    Some(width)
                },
                height: if maximized {
                    previous.height
                } else {
                    Some(height)
                },
                maximized,
            });
        });
    }

    pub(super) fn write_layout_sizes(
        &self,
        sidebar_width: i32,
        details_width: i32,
        commands_height: i32,
        graph_labels_width: i32,
        graph_lanes_width: i32,
    ) {
        Hub::with(|hub| {
            let mut layout = hub.state().layout;
            layout.sidebar_width = sidebar_width;
            layout.details_width = details_width;
            layout.commands_height = commands_height;
            layout.graph_labels_width = graph_labels_width;
            layout.graph_lanes_width = graph_lanes_width;
            hub.set_layout_state(layout);
        });
    }

    /// The log's flag stays in memory ([`AppBackend::commands_shown`]).
    pub(super) fn write_layout_flags(
        &mut self,
        sidebar_collapsed: bool,
        commands_shown: bool,
        tags_shown: bool,
        wip_tree: bool,
        details_tree: bool,
        diff_split: bool,
    ) {
        self.commands_shown = commands_shown;
        Hub::with(|hub| {
            let mut layout = hub.state().layout;
            layout.sidebar_collapsed = sidebar_collapsed;
            layout.tags_shown = tags_shown;
            layout.wip_tree = wip_tree;
            layout.details_tree = details_tree;
            layout.diff_split = diff_split;
            hub.set_layout_state(layout);
        });
    }

    pub(super) fn write_sections(
        &self,
        branches: bool,
        remotes: bool,
        worktree: bool,
        stashes: bool,
        tags: bool,
    ) {
        Hub::with(|hub| {
            let mut layout = hub.state().layout;
            layout.sections = platitude_core::settings::Sections {
                branches,
                remotes,
                worktree,
                stashes,
                tags,
            };
            hub.set_layout_state(layout);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::testkit;

    const OTHER: &str = "C:/tools/other/git.exe";

    fn version(raw: &str) -> version::GitVersion {
        version::GitVersion::parse(&format!("git version {raw}")).expect("a version")
    }

    /// The application on an installed hub, its settings screen up with
    /// [`OTHER`] chosen and asked once, and where the git in force was then.
    fn asked_of_another() -> (AppBackend, String) {
        testkit::installed_tab();
        let app = AppBackend {
            git_path: OTHER.into(),
            git_path_ask: 1,
            git_path_state: "checking".into(),
            git_version: "2.99.0".into(),
            settings_open: true,
            ..AppBackend::default()
        };
        (app, in_force())
    }

    fn in_force() -> String {
        Hub::with(|hub| hub.git_program()).expect("a hub")
    }

    fn answer(ask: u64, probe: version::Probe, in_force: bool) -> GitAnswer {
        GitAnswer {
            ask,
            program: OTHER.into(),
            probe,
            in_force,
        }
    }

    fn supported() -> version::Probe {
        version::Probe::Supported(version("2.60.0"))
    }

    /// The chosen git waits for the way out, one under the minimum too: until
    /// then the window runs, and names, the git it had.
    #[test]
    fn a_git_that_answers_comes_into_force_as_the_screen_closes() {
        let old = version::Probe::Old(version("2.1.0"));
        for (probe, state, raw) in [(supported(), "ok", "2.60.0"), (old, "old", "2.1.0")] {
            let (mut app, before) = asked_of_another();
            assert_eq!(app.take_git_answer(answer(1, probe, false)), Some(false));
            assert!(app.git_waiting.is_some());
            assert_eq!(app.git_path_state, state);
            assert_eq!((in_force(), app.git_version.as_str()), (before, "2.99.0"));

            assert!(app.leave_settings());
            assert!(app.git_waiting.is_none());
            assert_eq!((in_force(), app.git_version.as_str()), (OTHER.into(), raw));
            assert_eq!(app.git_unsupported, state == "old");
            assert!(!app.leave_settings(), "once");
        }
    }

    /// The screen left before the answer came: there is no way out to wait
    /// for, so the answer is the moment.
    #[test]
    fn a_git_answering_after_the_screen_closed_is_in_force_at_once() {
        let (mut app, _) = asked_of_another();
        assert!(!app.leave_settings());
        assert_eq!(
            app.take_git_answer(answer(1, supported(), false)),
            Some(true)
        );
        assert_eq!(in_force(), OTHER);
    }

    /// A path with no git at its end changes the words under the box and
    /// nothing else: the window goes on with the git it had, past the way
    /// out too.
    #[test]
    fn a_git_that_does_not_answer_leaves_the_one_in_force() {
        let failed = version::Probe::Failed {
            message: "no".into(),
        };
        for (probe, state) in [(version::Probe::Missing, "missing"), (failed, "failed")] {
            let (mut app, before) = asked_of_another();
            assert_eq!(app.take_git_answer(answer(1, probe, false)), Some(false));
            assert_eq!(app.git_path_state, state);
            assert!(!app.leave_settings());
            assert_eq!(in_force(), before);
            assert_eq!(app.git_version, "2.99.0");
        }
    }

    /// The screen asks on every opening, so the git in force answers again
    /// and again: no tab is opened for it, and a git updated where it stands
    /// is named by what it says now.
    #[test]
    fn the_git_in_force_answering_again_moves_only_its_version() {
        let (mut app, before) = asked_of_another();
        assert_eq!(
            app.take_git_answer(answer(1, supported(), true)),
            Some(false)
        );
        assert_eq!(app.git_version, "2.60.0");
        assert!(!app.leave_settings());
        assert_eq!(in_force(), before);
    }

    /// Two asks of one path out at once — picked, and the screen opened
    /// again before it answered: only the last is taken.
    #[test]
    fn an_answer_to_an_ask_since_replaced_is_dropped() {
        let (mut app, before) = asked_of_another();
        app.git_path_ask = 2;
        assert_eq!(app.take_git_answer(answer(1, supported(), false)), None);
        assert!(!app.leave_settings());
        assert_eq!(in_force(), before);
        assert_eq!(app.git_path_state, "checking");
    }
}
