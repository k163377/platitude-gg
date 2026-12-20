//! The whole of what QML sees of `AppBackend`, and as short as this file
//! gets without a redesign.
//!
//! The `#[qobject]` block cannot be divided (structure.md §分割), so what
//! is left is the face — `qproperty!`, slot and signal signatures, and
//! their doc. Every body that could be delegated has been: window state
//! and layout to `start.rs` / `persist.rs`, assignments to `avatars.rs`,
//! startup and identity reads to `lifecycle.rs`, platform calls to
//! `crate::winframe`, measurement to `crate::harness`.
//!
//! The one step left is a redesign: `AppBackend` answers for two subjects
//! — what git and the identity are doing, and what shape the window
//! opened at — and the second could be a QObject of its own. That renames
//! every slot of the window's shape in every QML file that calls them (the
//! `start*` and `default*` reads and the `save*` writes that go with
//! them), so ask before starting it.

use super::*;

#[qobject(ConvertToCamelCase, NoQmlElement)]
impl AppBackend {
    qproperty!("gitState", Member = git_state, Notify = git_state_changed);
    qproperty!(
        "gitVersion",
        Member = git_version,
        Notify = git_state_changed
    );
    qproperty!(
        "gitUnsupported",
        Member = git_unsupported,
        Notify = git_state_changed
    );
    qproperty!(
        "minimumGit",
        Member = minimum_git,
        Notify = git_state_changed
    );
    qproperty!("gitError", Member = git_error, Notify = git_state_changed);
    qproperty!(
        "identityState",
        Member = identity_state,
        Notify = identity_changed
    );
    qproperty!(
        "identityName",
        Member = identity_name,
        Notify = identity_changed
    );
    qproperty!(
        "identityEmail",
        Member = identity_email,
        Notify = identity_changed
    );
    qproperty!(
        "identityError",
        Member = identity_error,
        Notify = identity_changed
    );
    qproperty!(
        "identityBusy",
        Member = identity_busy,
        Notify = identity_changed
    );
    qproperty!(
        "identityNameSaved",
        Member = identity_name_saved,
        Notify = identity_changed
    );
    qproperty!(
        "identityEmailSaved",
        Member = identity_email_saved,
        Notify = identity_changed
    );
    qproperty!(
        "identityUnsaved",
        Member = identity_unsaved,
        Notify = identity_changed
    );
    qproperty!("systemTitleBar", Member = system_title_bar, Constant);
    qproperty!("harnessPresent", Member = harness_present, Constant);
    qproperty!(
        "autoFetchMinutes",
        Member = auto_fetch_minutes,
        Notify = settings_changed
    );
    // The settings box's validator bound — the one reader of
    // `AUTO_FETCH_MAX_MINUTES` outside `session::auto_fetch_minutes`, which is
    // where the ceiling is applied.
    qproperty!("autoFetchMaxMinutes", Member = auto_fetch_max, Constant);
    qproperty!(
        "gitConcurrency",
        Member = git_concurrency,
        Notify = settings_changed
    );
    qproperty!("gitConcurrencyMax", Member = git_concurrency_max, Constant);
    qproperty!(
        "gitConcurrencyDefault",
        Member = git_concurrency_default,
        Constant
    );
    // "auto" | "fixed" | "off" (`settings::WorktreesReading::word`).
    qproperty!(
        "worktreesReading",
        Member = worktrees_reading,
        Notify = settings_changed
    );
    qproperty!(
        "worktreesIntervalSecs",
        Member = worktrees_interval_secs,
        Notify = settings_changed
    );
    qproperty!(
        "worktreesIntervalMin",
        Member = worktrees_interval_min,
        Constant
    );
    qproperty!(
        "worktreesIntervalMax",
        Member = worktrees_interval_max,
        Constant
    );
    // The floors and ceilings of the reads while a repository is on screen
    // (`session::pace`), and the range a box can ask for.
    // Read off the two pairs core keeps in range (`session::PaceSecs`) — in
    // range, so within Qt's `int`.
    qproperty!(
        "refreshFloorSecs",
        Read = refresh_floor_secs,
        Notify = settings_changed
    );
    fn refresh_floor_secs(&self) -> i32 {
        self.refresh_pace.floor() as i32
    }
    qproperty!(
        "refreshCeilingSecs",
        Read = refresh_ceiling_secs,
        Notify = settings_changed
    );
    fn refresh_ceiling_secs(&self) -> i32 {
        self.refresh_pace.ceiling() as i32
    }
    qproperty!(
        "worktreesFloorSecs",
        Read = worktrees_floor_secs,
        Notify = settings_changed
    );
    fn worktrees_floor_secs(&self) -> i32 {
        self.worktrees_pace.floor() as i32
    }
    qproperty!(
        "worktreesCeilingSecs",
        Read = worktrees_ceiling_secs,
        Notify = settings_changed
    );
    fn worktrees_ceiling_secs(&self) -> i32 {
        self.worktrees_pace.ceiling() as i32
    }
    qproperty!("paceMinSecs", Member = pace_min_secs, Constant);
    qproperty!("paceMaxSecs", Member = pace_max_secs, Constant);
    qproperty!(
        "initialCommits",
        Member = initial_commits,
        Notify = settings_changed
    );
    qproperty!("initialCommitsMin", Member = initial_commits_min, Constant);
    qproperty!(
        "initialCommitsDefault",
        Member = initial_commits_default,
        Constant
    );
    qproperty!("gitPath", Member = git_path, Notify = git_path_changed);
    qproperty!(
        "gitPathState",
        Member = git_path_state,
        Notify = git_path_changed
    );
    qproperty!(
        "gitPathVersion",
        Member = git_path_version,
        Notify = git_path_changed
    );
    qproperty!(
        "gitPathError",
        Member = git_path_error,
        Notify = git_path_changed
    );
    qproperty!("gitOnPath", Member = git_on_path, Constant);
    // A git that answered waits for the settings screen's way out to come into
    // force (`AppBackend::leave_settings`).
    qproperty!(
        "gitPathWaits",
        Read = git_path_waits,
        Notify = git_path_changed
    );
    fn git_path_waits(&self) -> bool {
        self.git_waiting.is_some()
    }
    // Through a getter: a value QML wrote would not reach Rust (encode::tests::wire_qml).
    qproperty!("avatars", Read = avatars, Notify = avatars_changed);
    fn avatars(&self) -> &Assignments {
        &self.avatars
    }
    qproperty!(
        "avatarErrorKind",
        Member = avatar_error_kind,
        Notify = avatars_changed
    );
    qproperty!(
        "avatarErrorFacts",
        Member = avatar_error_facts,
        Notify = avatars_changed
    );
    qproperty!(
        "avatarErrorSaid",
        Member = avatar_error_said,
        Notify = avatars_changed
    );
    qproperty!("avatarPatterns", Member = avatar_patterns, Constant);
    qproperty!("buildTag", Member = build_tag, Constant);
    qproperty!("buildRelease", Member = build_release, Constant);
    qproperty!("buildCommit", Member = build_commit, Constant);
    qproperty!("buildTree", Member = build_tree, Constant);
    qproperty!("alreadyRunning", Member = already_running, Constant);
    qproperty!("heldElsewhere", Member = held_elsewhere, Constant);

    /// Whether the window may go now: no git write is queued or running
    /// (`Hub::writes_settled`). A slot over hub state — the recorded
    /// exception, see `WindowQuitGate.qml`.
    /// Fails open: a missing hub means shutdown already owns the writes
    /// and joins them.
    #[qslot]
    fn ready_to_quit(&self) -> bool {
        Hub::with(Hub::writes_settled).unwrap_or(true)
    }

    /// How many asked writes git has answered with a failure on the open
    /// tabs (`Hub::writes_failed`), compared by the quit gate across its
    /// wait: a rise keeps the window open, and the page says why.
    #[qslot]
    fn writes_failed(&self) -> i32 {
        Hub::with(|hub| hub.writes_failed())
            .map_or(0, |failed| i32::try_from(failed).unwrap_or(i32::MAX))
    }

    /// Discards every open tab's asked writes (`Hub::abandon_writes`): the
    /// quit gate's way out, where the person chose to go without waiting.
    #[qslot]
    fn abandon_writes(&self) {
        Hub::with(|hub| hub.abandon_writes());
    }

    /// The settings screen closed (`AppBackend::close_settings`).
    #[qslot]
    fn settings_closed(&mut self) {
        self.close_settings();
    }

    #[qsignal]
    pub(super) fn exit_requested(&mut self);

    #[qsignal]
    pub(super) fn git_state_changed(&mut self);

    #[qsignal]
    pub(super) fn identity_changed(&mut self);

    #[qsignal]
    pub(super) fn settings_changed(&mut self);

    /// The path and everything its git last said — one signal, because the
    /// line under the box reads them together.
    #[qsignal]
    pub(super) fn git_path_changed(&mut self);

    /// Another git is in force (`Hub::put_git_in_force`), so the tab in front
    /// is to be opened again (`TabsModel::reopen`). Its page calls back in
    /// here, so the listener waits a turn (`Main.qml`).
    #[qsignal]
    pub(super) fn git_replaced(&mut self);

    /// An assignment was made or taken away. The graph rows, the details
    /// card and the settings list re-read on this: the repository did not
    /// change, so nothing else would tell them.
    #[qsignal]
    pub(super) fn avatars_changed(&mut self);

    #[qslot]
    fn assign_avatar(&mut self, email: String, name: String, file_url: String) {
        self.file_avatar(&email, &name, &file_url);
    }

    #[qslot]
    fn remove_avatar(&mut self, email: String) {
        self.unfile_avatar(&email);
    }

    #[qslot]
    fn set_auto_fetch_minutes(&mut self, minutes: i32) {
        self.apply_auto_fetch_minutes(minutes);
    }

    #[qslot]
    fn set_initial_commits(&mut self, commits: i32) {
        self.apply_initial_commits(commits);
    }

    #[qslot]
    fn set_git_concurrency(&mut self, concurrency: i32) {
        self.apply_git_concurrency(concurrency);
    }

    /// How the other worktrees are read — `reading` as the file spells it —
    /// and the fixed interval in seconds, kept whatever is chosen.
    #[qslot]
    fn set_worktrees_reading(&mut self, reading: String, secs: i32) {
        self.apply_worktrees_reading(&reading, secs);
    }

    /// The shortest and the longest interval a repository on screen is
    /// read again at; zero (an emptied box) is that bound's default.
    #[qslot]
    fn set_refresh_bounds(&mut self, floor: i32, ceiling: i32) {
        self.apply_pace_bounds(Some((floor, ceiling)), None);
    }

    /// The same pair for each other worktree read automatically.
    #[qslot]
    fn set_worktrees_bounds(&mut self, floor: i32, ceiling: i32) {
        self.apply_pace_bounds(None, Some((floor, ceiling)));
    }

    /// Records which git this computer runs (a path, or empty for the one
    /// `PATH` resolves) and asks it for its version; the answer arrives on
    /// `gitPathState` and its neighbours. A path that answers nothing is
    /// still kept as written.
    #[qslot]
    fn set_git_path(&mut self, path: String) {
        self.apply_git_path(&path);
    }

    /// The settings screen has opened: asks the path it shows for its
    /// version.
    #[qslot]
    fn open_git_path_screen(&mut self) {
        self.begin_git_path_screen();
    }

    /// Asks Windows not to round the window's corners; a no-op elsewhere.
    #[qslot]
    fn square_window_corners(&self) {
        crate::winframe::square_corners();
    }

    /// On Windows, puts back Win+Arrow, the taskbar's menu and minimising
    /// from the taskbar button, which a window asking for none of the drawn
    /// buttons loses (`winframe::keep_system_gestures`); a no-op elsewhere.
    #[qslot]
    fn keep_window_gestures(&self) {
        crate::winframe::keep_system_gestures();
        // And answer WM_NCHITTEST ourselves: Qt's own answer for this flag
        // set loses the first click and leaves hover stuck
        // (`take_frame_hit_test`).
        crate::winframe::take_frame_hit_test();
    }

    /// The band's empty runs in logical scene pixels, which the hit test
    /// calls caption (drag, snap, window menu): the run past the last tab
    /// and the seam before the window's buttons, with the window's ratio
    /// they are drawn at. Both in one call, so neither is left at a stale
    /// width.
    #[qslot]
    fn set_caption_strips(
        &self,
        tabs_x0: f64,
        tabs_x1: f64,
        gap_x0: f64,
        gap_x1: f64,
        bottom: f64,
        ratio: f64,
    ) {
        crate::winframe::set_caption_strips([(tabs_x0, tabs_x1), (gap_x0, gap_x1)], bottom, ratio);
    }

    /// Hands the whole frame to the scene, edges and strips alike, while
    /// a menu that a press outside closes stands (`winframe::set_frame_yielded`).
    #[qslot]
    fn set_frame_yielded(&self, yielded: bool) {
        crate::winframe::set_frame_yielded(yielded);
    }

    /// Maximises or restores through the platform: Qt maximises a
    /// frameless window by resizing it, leaving nothing to restore
    /// (`winframe::set_maximized`).
    #[qslot]
    fn set_window_maximized(&self, maximized: bool) {
        crate::winframe::set_maximized(maximized);
    }

    /// Minimises through the platform: assigning `Minimized` in Qt clears
    /// the restore-to-maximised flag, so a maximised window would come back
    /// an ordinary one (`winframe::minimize`).
    #[qslot]
    fn minimize_window(&self) {
        crate::winframe::minimize();
    }

    /// Pulls a restored window inside the work area of the screen its saved
    /// place was on, and answers whether it had to. Not QML's to do: the
    /// frame is wider than the window, and QML reports no work area
    /// (`winframe::fit_to_work_area`).
    ///
    /// `screen` is `Screen.name` (the display device), empty where the
    /// saved place names no screen this desktop still has.
    #[qslot]
    fn fit_window_to_screen(&self, screen: String) -> bool {
        crate::winframe::fit_to_work_area(&screen)
    }

    // -- window state -------------------------------------------------------
    //
    // Read once as a page or the window is built; after that the UI owns
    // the value, so these are slots. Read off the hub, so a tab opened
    // later gets the layout in force now (`Hub::state`).

    #[qslot]
    fn start_window_x(&self) -> i32 {
        Hub::with(|hub| hub.state().window.x.unwrap_or(i32::MIN)).unwrap_or(i32::MIN)
    }

    #[qslot]
    fn start_window_y(&self) -> i32 {
        Hub::with(|hub| hub.state().window.y.unwrap_or(i32::MIN)).unwrap_or(i32::MIN)
    }

    /// `i32::MIN` (`WindowShape.unplaced`) for a size never saved, as for
    /// the corner: the window then takes its share of the screen.
    #[qslot]
    fn start_window_width(&self) -> i32 {
        Hub::with(|hub| hub.state().window.width.unwrap_or(i32::MIN)).unwrap_or(i32::MIN)
    }

    #[qslot]
    fn start_window_height(&self) -> i32 {
        Hub::with(|hub| hub.state().window.height.unwrap_or(i32::MIN)).unwrap_or(i32::MIN)
    }

    #[qslot]
    fn start_window_maximized(&self) -> bool {
        Hub::with(|hub| hub.state().window.maximized).unwrap_or(false)
    }

    #[qslot]
    fn start_sidebar_width(&self) -> i32 {
        with_layout(|l| l.sidebar_width)
    }

    #[qslot]
    fn start_sidebar_collapsed(&self) -> bool {
        with_flag(|l| l.sidebar_collapsed)
    }

    #[qslot]
    fn start_details_width(&self) -> i32 {
        with_layout(|l| l.details_width)
    }

    #[qslot]
    fn start_graph_labels_width(&self) -> i32 {
        with_layout(|l| l.graph_labels_width)
    }

    #[qslot]
    fn start_graph_lanes_width(&self) -> i32 {
        with_layout(|l| l.graph_lanes_width)
    }

    #[qslot]
    fn start_commands_height(&self) -> i32 {
        with_layout(|l| l.commands_height)
    }

    /// Where a first launch puts the left list, the right pane and the
    /// log (デザイン規約 §レイアウト初期値): a double-click on the bar that
    /// moves one lays it out from these (`PageLayout.resetSplitBar`).
    #[qslot]
    fn default_sidebar_width(&self) -> i32 {
        layout_default(|l| l.sidebar_width)
    }

    #[qslot]
    fn default_details_width(&self) -> i32 {
        layout_default(|l| l.details_width)
    }

    #[qslot]
    fn default_commands_height(&self) -> i32 {
        layout_default(|l| l.commands_height)
    }

    #[qslot]
    fn start_commands_shown(&self) -> bool {
        self.commands_shown
    }

    #[qslot]
    fn start_list_held_open(&self) -> bool {
        self.list_held_open
    }

    /// Reported beside the layout's flags, which take as many arguments as
    /// a slot does.
    #[qslot]
    fn save_list_held_open(&mut self, held: bool) {
        self.list_held_open = held;
    }

    #[qslot]
    fn start_right_dragged_width(&self) -> f64 {
        self.right_dragged_width
    }

    /// Reported beside the layout's flags, as the list's hold is.
    #[qslot]
    fn save_right_dragged_width(&mut self, width: f64) {
        self.right_dragged_width = width;
    }

    #[qslot]
    fn start_wip_tree(&self) -> bool {
        with_flag(|l| l.wip_tree)
    }

    #[qslot]
    fn start_details_tree(&self) -> bool {
        with_flag(|l| l.details_tree)
    }

    #[qslot]
    fn start_diff_split(&self) -> bool {
        with_flag(|l| l.diff_split)
    }

    #[qslot]
    fn start_section(&self, name: String) -> bool {
        section_open(&name)
    }

    /// Where the window is now, reported on the layout's timer
    /// (`persist::WindowPlace`); one that does not read (the wire says so)
    /// is not written.
    #[qslot]
    fn save_window(&self, place: crate::encode::Optional<super::persist::WindowPlace>) {
        if let Some(place) = &*place {
            self.write_window(place);
        }
    }

    /// The layout, reported on a timer — per change would write on every
    /// frame of a splitter drag; the hub writes only what differs. Three
    /// slots, because the layout has more parts than a Qt slot takes
    /// arguments; each merges into what the hub holds.
    #[qslot]
    fn save_layout_sizes(
        &self,
        sidebar_width: i32,
        details_width: i32,
        commands_height: i32,
        graph_labels_width: i32,
        graph_lanes_width: i32,
    ) {
        self.write_layout_sizes(
            sidebar_width,
            details_width,
            commands_height,
            graph_labels_width,
            graph_lanes_width,
        )
    }

    #[qslot]
    fn save_layout_flags(
        &mut self,
        sidebar_collapsed: bool,
        commands_shown: bool,
        wip_tree: bool,
        details_tree: bool,
        diff_split: bool,
    ) {
        self.write_layout_flags(
            sidebar_collapsed,
            commands_shown,
            wip_tree,
            details_tree,
            diff_split,
        )
    }

    #[qslot]
    fn save_sections(
        &self,
        branches: bool,
        remotes: bool,
        worktree: bool,
        stashes: bool,
        tags: bool,
    ) {
        self.write_sections(branches, remotes, worktree, stashes, tags)
    }

    /// Writes the state out if anything moved. Driven by a timer in the
    /// window and called once more as it closes.
    #[qslot]
    fn flush_state(&self) {
        Hub::with(|hub| hub.flush_state());
    }

    /// Listens for a stop from outside (`console` / `signals`) and, in the
    /// window that has the files, starts the git version check. Called once
    /// from QML on startup.
    #[qslot]
    fn initialize(&mut self) {
        self.start_up()
    }

    /// Reads the identity git would record on a commit, once the version
    /// gate has passed.
    pub(super) fn start_identity_check(&mut self) {
        self.begin_identity_check()
    }

    /// Reads the identity again where it may have changed outside: the
    /// window coming back (`Main`) — every open tab's and the window's own
    /// (`AppBackend::recheck_identity`).
    #[qslot]
    fn read_identity_again(&mut self) {
        self.recheck_identity();
    }

    /// The window's own identity alone, read again by a refresh asked by
    /// hand (F5, the app menu's Reload): the tab's read goes with the tab's
    /// own refresh (`RepoTab.refreshAll`) — asked here too, it would be
    /// read twice (`AppBackend::recheck_own_identity`).
    #[qslot]
    fn read_own_identity_again(&mut self) {
        self.recheck_own_identity();
    }

    /// Records `user.name` / `user.email` globally — the answer is about
    /// the person. `identity` is the form's pair (`GitFacts.identityGiven`);
    /// core validates the values; git's own message comes back as
    /// `identityError`. A pair that does not read writes nothing.
    #[qslot]
    fn save_identity(&mut self, identity: crate::encode::Optional<crate::encode::Identity>) {
        if let Some(identity) = (*identity).clone() {
            self.write_identity(identity.name, identity.email);
        }
    }
}
qml_register!(AppBackend, "AppBackend", singleton = true);
