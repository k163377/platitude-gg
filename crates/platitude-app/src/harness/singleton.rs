//! What the harness is, as QML sees it: one object carrying everything a
//! run was told to do, and the slots back out to `tracing` and the hub.
//!
//! A QObject of its own, so that without the feature it leaves no
//! property, slot or name in the shipped binary's meta-object
//! (rules-refs/app-ui.md「`#[qslot]` に `#[cfg]` は効かない」). The
//! product keeps only `AppBackend::harness_present` and
//! `system_title_bar` (read as the window is made).

use qtbridge::qobject;

use crate::hub::Hub;
use crate::models::qml_register;

/// The mark [`Harness::let_hook_go`] leaves beside the pictures. What holds
/// one of the run's git calls — a script standing in for a hook or a merge
/// tool (`xtask::verify::held_until_let_go`), the `--slow-git` shim
/// (`xtask::verify::git_shim`) — looks for it by this name, which xtask
/// copies as `xtask::verify::LET_GO_FILE`.
const LET_GO_FILE: &str = "let-go.txt";

/// Everything a run was told to do, read once at startup (`super::knobs`).
pub struct Harness {
    /// The one operation this run is to make, and its argument. A bare
    /// verb, so QML dispatches on equality.
    auto_act: String,
    auto_act_arg: String,
    /// `;`-separated repositories, and the whole of what this run opens
    /// as tabs.
    auto_open: String,
    /// Where a headless run leaves its pictures; empty is a run that takes
    /// none.
    shot_dir: String,
    /// A second git this run may be pointed at, staged beside the pictures
    /// and not on PATH; empty where none was asked for (`--other-git`).
    other_git: String,
    /// The deadline that keeps a broken causal run bounded.
    auto_watchdog_ms: i32,
    /// The three ways a run picks the row a page stands on.
    auto_select: bool,
    auto_perf: bool,
    auto_wip: bool,
    /// Run the scroll benchmark.
    auto_scroll: bool,
    /// `"<name>|<email>"` prefills the identity screen, and the second
    /// submits it straight away.
    auto_identity: String,
    auto_identity_save: bool,
    /// The window drives the memory breakdown off a timer, whatever else
    /// the run is doing.
    mem_report: bool,
    /// Shape one glyph the UI family lacks before `perf_done`
    /// (`Knobs::perf_font_walk`).
    perf_font_walk: bool,
    /// Whether anything at all is driving this run
    /// (`settings::Env::automated`).
    automated: bool,
    /// Swallow the verb's completion: the act runs, the loop turns, and
    /// nothing reports done (`xtask::verify::faults`).
    fault_hold_act: bool,
    /// Have one picture's readings of the page say a read is on its way
    /// (`Knobs::fault_owed_at_shot`; `WindowHarness.owedForPicture`).
    fault_owed_at_shot: String,
    /// Hold the command log's records back until the run lets them
    /// through (`Knobs::fault_hold_records`; `WindowHarness`).
    fault_hold_records: bool,
}

impl Default for Harness {
    fn default() -> Self {
        let knobs = super::knobs();
        Self {
            auto_act: knobs.act.clone(),
            auto_act_arg: knobs.act_arg.clone(),
            auto_open: knobs.open.clone(),
            shot_dir: knobs.shot_dir.clone(),
            other_git: knobs.other_git.clone(),
            auto_watchdog_ms: knobs.watchdog_ms,
            auto_select: knobs.select,
            auto_scroll: knobs.scroll,
            auto_perf: knobs.perf,
            auto_wip: knobs.wip,
            auto_identity: knobs.identity.clone(),
            auto_identity_save: knobs.identity_save,
            mem_report: super::memprobe::enabled(),
            perf_font_walk: knobs.perf_font_walk,
            automated: knobs.automated,
            fault_hold_act: knobs.fault_hold_act,
            fault_owed_at_shot: knobs.fault_owed_at_shot.clone(),
            fault_hold_records: knobs.fault_hold_records,
        }
    }
}

#[qobject(ConvertToCamelCase, NoQmlElement)]
impl Harness {
    // Meanings are on the fields: a doc comment on `qproperty!` is a
    // compile error.
    qproperty!("autoAct", Member = auto_act, Constant);
    qproperty!("autoActArg", Member = auto_act_arg, Constant);
    qproperty!("autoOpen", Member = auto_open, Constant);
    qproperty!("shotDir", Member = shot_dir, Constant);
    qproperty!("otherGit", Member = other_git, Constant);
    qproperty!("autoWatchdogMs", Member = auto_watchdog_ms, Constant);
    qproperty!("autoSelect", Member = auto_select, Constant);
    qproperty!("autoPerf", Member = auto_perf, Constant);
    qproperty!("autoWip", Member = auto_wip, Constant);
    qproperty!("autoScroll", Member = auto_scroll, Constant);
    qproperty!("autoIdentity", Member = auto_identity, Constant);
    qproperty!("autoIdentitySave", Member = auto_identity_save, Constant);
    qproperty!("memReport", Member = mem_report, Constant);
    qproperty!("perfFontWalk", Member = perf_font_walk, Constant);
    qproperty!("automated", Member = automated, Constant);
    qproperty!("faultHoldAct", Member = fault_hold_act, Constant);
    qproperty!("faultOwedAtShot", Member = fault_owed_at_shot, Constant);
    qproperty!("faultHoldRecords", Member = fault_hold_records, Constant);

    /// The reporting channel the harness reads its answers off (QML →
    /// tracing → `xtask`).
    #[qslot]
    fn report(&self, message: String) {
        super::report(&message);
    }

    /// Writes one line of the memory breakdown, tagged with where the run
    /// had got to (`_PGG_MEM_REPORT=1` only; `harness::memprobe::note_now`).
    #[qslot]
    fn note_memory(&self, label: String) {
        super::memprobe::note_now(&label);
    }

    /// How many open tabs are holding a repository: one, however many the
    /// strip has — a tab not in front has let go of what it read
    /// (`Hub::release_tab`). The one thing a picture cannot say.
    #[qslot]
    fn open_session_count(&self) -> i32 {
        Hub::with(|hub| i32::try_from(hub.sessions().len()).unwrap_or(i32::MAX)).unwrap_or(0)
    }

    /// How many git processes the application has alive or waiting for a
    /// slot, every tab's told (`platitude_core::process::Slots::report`):
    /// the page's own reads say when a page has stopped arriving, and this
    /// says whether anything else of the application's is still running
    /// beside it — a poll, a pass no page term waits on — when a
    /// measurement is about to start an operation (`PagePerfDriver.owed`).
    #[qslot]
    fn git_in_flight(&self) -> i32 {
        Hub::with(|hub| {
            let slots = hub.executor().slots().report();
            let told = slots.running + slots.queued_interactive + slots.queued_background;
            i32::try_from(told).unwrap_or(i32::MAX)
        })
        .unwrap_or(0)
    }

    /// How many configuration saves stand at the hold a run asked for
    /// (`_PGG_FAULT_HOLD_SAVE`): the proof a close lands on a save that is
    /// out (`WindowDialogActs`, `quit-save-held`).
    #[qslot]
    fn held_saves(&self) -> i32 {
        i32::try_from(super::faults::held_saves()).unwrap_or(i32::MAX)
    }

    /// A file the run was handed, as the chooser it stands in for answers:
    /// a `file:` URL, made by the product's own conversion
    /// (`urlpath::file_url`) from the whole path. Never a name encoded by
    /// hand onto its folder's URL: on Linux a name holding `\` comes out as
    /// another path. The `avatar-*` runs' image names take this road every
    /// time.
    #[qslot]
    fn file_url(&self, path: String) -> String {
        crate::urlpath::file_url(std::path::Path::new(&path))
    }

    /// Writes `text` over the file at `path` in the run's repository —
    /// another program saving it, which the app hears only by reading
    /// the tree again (`eol-change`). Says why it could not, "" when it
    /// did. The bytes are the text's own: a `\r\n` in it lands as one.
    #[qslot]
    fn write_file(&self, path: String, text: String) -> String {
        match std::fs::write(&path, text.as_bytes()) {
            Ok(()) => String::new(),
            Err(e) => format!("{path}: {e}"),
        }
    }

    /// Lets go of what the run holds of its git, a hook or the shim's call,
    /// a write or a read: leaves [`LET_GO_FILE`] beside the pictures, which
    /// the holder looks for between its looks at the trail. One mark for the
    /// run, so every call held goes, the ones still to come too. For a verb
    /// whose subject is the held call landing with the window still up; with
    /// no mark the hold lasts until the app reaches the station it is held
    /// to. Says why it could not, "" when it did.
    #[qslot]
    fn let_hook_go(&self) -> String {
        if self.shot_dir.is_empty() {
            return "no shot directory to leave the mark in".into();
        }
        let path = std::path::Path::new(&self.shot_dir).join(LET_GO_FILE);
        match std::fs::write(&path, b"") {
            Ok(()) => String::new(),
            Err(e) => format!("{}: {e}", path.display()),
        }
    }

    /// Runs git in the run's repository `repo`, its arguments one per
    /// line — a terminal changing the repository under the window, which
    /// the app hears only by reading the tree again (`menu-follow`). Git
    /// only, and run to its end on the caller's thread: a run asks for one
    /// short command at a moment it chose. Says the exit code, then git's
    /// output: `0 …` is git's yes.
    #[qslot]
    fn run_git(&self, repo: String, args: String) -> String {
        let mut command = std::process::Command::new("git");
        command.arg("-C").arg(&repo).args(args.lines());
        // No console of its own, as the product's git (`process::family`).
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        match command.output() {
            Ok(out) => format!(
                "{} {}{}",
                out.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
            Err(e) => format!("-1 git: {e}"),
        }
    }

    /// Puts `key` in as the keyboard would, into the window holding the
    /// focus, delivered before the call returns (`keys`): its press and
    /// release, `modifiers` held, `text` the character it types. False
    /// where no window holds the focus.
    #[qslot]
    fn click_key(&self, key: i32, modifiers: i32, text: String) -> bool {
        super::keys::click(key, modifiers, &text)
    }

    /// Puts a left double-click in at (x, y), window coordinates, as the
    /// window system would, into the window holding the focus (`mouse`):
    /// its presses inside the platform's double-click window, as a hand's.
    /// False where no window holds the focus.
    #[qslot]
    fn double_click_left(&self, x: i32, y: i32) -> bool {
        super::mouse::double_click(x, y)
    }

    /// The key Qt reads in `text` where a control holds it, `Alt+D` in Qt's
    /// spelling; empty for none, and always where Qt reads no `&` (macOS).
    /// The window's census asks it of every control (`WindowCensus`).
    #[qslot]
    fn mnemonic_of(&self, text: String) -> String {
        super::keys::mnemonic(&text)
    }
}
qml_register!(Harness, "Harness", singleton = true);
