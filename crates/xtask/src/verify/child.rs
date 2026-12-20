//! The app itself: the environment one run hands it, the wait with a
//! kill guard at the end of it, and what came back.
//!
//! The app has a watchdog of its own ([`crate::verify::run`] passes it
//! in); this side allows [`GRACE_MS`] beyond it and then reaps, so a
//! wedged GUI cannot hold the run open. It reaps sooner only a run ordered
//! to hold with no deadline thread ([`ordered_hold`]) and one the app's own
//! lines decide already ([`decides`]).

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;

use super::git_shim::{OTHER_GIT, SHIM_NO_LFS, SHIM_REAL, SHIM_SLOW, SHIM_VERSION};
use super::options::{Options, Screen};
use super::shim::{identity_answer, identity_seed, real_git};
use crate::app_build::{PLAIN_BUILD_ACCOUNT, built_without_the_harness, qml_refused};
use crate::app_out::{Said, SaidSoFar};
use crate::wait::{Budget, LOOK_AGAIN, Wait};

/// Grace after the app-side watchdog before the parent reaps a wedged GUI.
const GRACE_MS: u64 = 20_000;

/// The offscreen platform's configuration `--screen` writes into the
/// run's folder (`QOffscreenIntegration`'s `configfile`).
const SCREEN_FILE: &str = "screen.json";
/// The gpg home the app's git hands its gpg, in the run's folder: never made.
const NO_GPG_HOME: &str = "no-gnupg";

/// The platform's own screen as it stands with no file — 96 dpi, one
/// device pixel to a pixel — at the run's size.
fn screen_config(screen: Screen) -> String {
    format!(
        r#"{{"screens":[{{"name":"verify","x":0,"y":0,"width":{},"height":{},"logicalDpi":96,"logicalBaseDpi":96,"dpr":1}}]}}"#,
        screen.width, screen.height
    )
}

/// Everything the run worked out before there was a process.
pub(super) struct Start<'a> {
    pub(super) binary: &'a Path,
    pub(super) shot_dir: &'a Path,
    pub(super) config_dir: &'a Path,
    /// The gitconfig this run reads its identity from.
    pub(super) config: &'a Path,
    /// The PATH the *child* gets, which carries the git shim when one
    /// was staged; `path` is the one without it.
    pub(super) child_path: &'a OsString,
    pub(super) path: &'a OsString,
    pub(super) arg: &'a str,
    /// What the staged git copy answers `--version` with (`--old-git` on
    /// PATH, `--other-git` beside the pictures); empty when neither.
    pub(super) shim_version: &'a str,
    /// Whether the copy on PATH answers `git lfs` as missing (`--no-lfs`).
    pub(super) shim_no_lfs: bool,
    /// The subcommand the copy on PATH answers late (`--slow-git`); empty
    /// when none.
    pub(super) shim_slow: &'a str,
    pub(super) other_git: Option<&'a std::path::Path>,
    pub(super) repos: &'a [PathBuf],
    pub(super) opts: &'a Options,
}

/// What the run left behind.
pub(super) struct Ran {
    pub(super) out_lines: Vec<String>,
    pub(super) err_lines: Vec<String>,
    /// When each line above arrived, index for index
    /// (`crate::app_out::Said::at`): the silence before a run's exit
    /// account says where it stood ([`super::wedge`]).
    pub(super) out_at: Vec<Duration>,
    pub(super) err_at: Vec<Duration>,
    pub(super) status: Option<std::process::ExitStatus>,
    /// Whether this side reaped the app at the ceiling or at the station
    /// it was ordered to hold at ([`Self::held_at`]); `false` for a run
    /// that ended itself or that its own lines decided ([`Self::decided`]).
    pub(super) timed_out: bool,
    /// The station a run ordered to hold ([`ordered_hold`]) was reaped at;
    /// `None` for every other run.
    pub(super) held_at: Option<String>,
    pub(super) elapsed: Duration,
    /// How long the app had said nothing when the run ended; `None` when
    /// it never spoke. Read for a run reaped at the ceiling
    /// ([`super::wedge`]).
    pub(super) quiet_for: Option<Duration>,
    /// What went with the app when the parent reaped it: the git it had
    /// running, counted (`reap::Reaped::line`). `None` for a run that
    /// ended itself.
    pub(super) reaped: Option<String>,
    /// Its threads, and a dump where one could be taken, looked at before
    /// this side reaped it at the ceiling or the held station
    /// (`super::look::look_at`); empty otherwise.
    pub(super) looked: Vec<String>,
    /// Why the run can give no picture, off the app's own lines
    /// ([`decides`]), whether this side ended it there or the app had
    /// already ended itself; `None` otherwise.
    pub(super) decided: Option<String>,
    /// The app's streams a process still held open past the app's end,
    /// worded as the wait for their ends ran out ([`said_by`]); `None` for
    /// a run whose streams both closed. [`Self::out_lines`] and
    /// [`Self::err_lines`] are what was read by then, and the run is
    /// judged on them.
    pub(super) left_open: Option<String>,
}

const QML_REFUSED_ACCOUNT: &str = "the app said its QML would not load, so nothing was waiting to be photographed — \
     the lines above are Qt's own account of it";

/// What `line` decides of the run it is said in, if it does: the account of
/// a run that can give no picture. The wait ends on that line, since two of
/// the three leave the app standing for nothing: a build without the harness
/// to the ceiling, having no watchdog, and a verb nobody takes to its
/// watchdog, completing nothing. Behind Qt's load line the app ends itself.
fn decides(line: &str) -> Option<String> {
    if qml_refused(line) {
        Some(QML_REFUSED_ACCOUNT.to_string())
    } else if built_without_the_harness(line) {
        Some(PLAIN_BUILD_ACCOUNT.to_string())
    } else {
        let verb = unknown_verb(line)?;
        Some(format!(
            "the app knows no verb `{verb}`, so nothing would have completed this run — \
             misspelt (.claude/skills/verify-ui/verbs.md lists them), or not in the build \
             that ran"
        ))
    }
}

/// The verb `line` says nobody takes: no family of the page's, and not one
/// on its completion ledger (`AutoActDriver.runAutoAct`), where `cargo xtask
/// verbs` holds every verb the window answers.
fn unknown_verb(line: &str) -> Option<&str> {
    let (_, verb) = line.split_once("bench: auto_act unknown=")?;
    Some(verb.trim_end())
}

/// Starts the app, waits it out, and answers with everything it said.
pub(super) fn run_app(start: &Start<'_>) -> Result<Ran, String> {
    // Held until the app has ended: no other run's Qt writes there meanwhile.
    let compiled_qml = crate::qt::take_compiled_qml_place(start.binary)?;
    let mut cmd = compose(start, compiled_qml.path())?;
    let _held = hold_the_store(start.config_dir, &start.opts.verb)?;
    super::wedge::clear_any_account(start.shot_dir);
    clear_any_let_go(start.shot_dir)?;

    let wait = Wait::new(
        format!("the app running {}", start.opts.verb),
        Budget::whole(Duration::from_millis(start.opts.watchdog_ms + GRACE_MS)),
        LOOK_AGAIN,
    );
    let app = cmd.get_program().to_string_lossy().into_owned();
    let child = cmd
        .spawn()
        .map_err(|e| format!("failed to start the app: {e}"))?;
    // A verb killed mid-run leaves the app standing, and its budget room
    // stays held while it does (`crate::budget::child_started`).
    crate::budget::child_started(child.id(), &app);
    waited_out(child, start.shot_dir, start.opts, wait)
}

/// Waits `child` out — to its own end, or to whatever ends the wait ahead
/// of it — and answers with everything it said.
fn waited_out(
    mut child: Child,
    shot_dir: &Path,
    opts: &Options,
    mut wait: Wait,
) -> Result<Ran, String> {
    let mut streams = Streams::new();
    streams.watch(Stream::Out, child.stdout.take());
    streams.watch(Stream::Err, child.stderr.take());

    let mut timed_out = false;
    let mut held_at = None;
    let mut reaped = None;
    let mut looked = Vec::new();
    let ordered = ordered_hold(opts);
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break Some(status);
        }
        // The ordered hold never returns, so it is reaped once the trail
        // reaches its station (`ordered_hold`).
        let held = ordered
            .filter(|station| super::wedge::last_station(shot_dir).as_deref() == Some(*station));
        // No look is taken: a wedge's diagnostics are for an unknown
        // reason, and this one's is in the lines the app already wrote.
        if streams.decided() {
            let (under, ended) = crate::reap::reap(&mut child);
            reaped = Some(under.line());
            break ended;
        }
        if held.is_none() && wait.look_again("its exit").is_ok() {
            continue;
        }
        // Before the reaping: past `exiting` the trail has run out, and
        // this is the only witness left (`super::look::look_at`).
        looked = super::look::look_at(
            child.id(),
            shot_dir,
            opts.fault_hang.is_empty(),
            opts.fault_stall_look,
        );
        // `reap` walks from the app to the git it was waiting on (a hook
        // that never returns, a fetch to nowhere). The app stays in this
        // runner's process group, so a Ctrl-C or the step's group kill
        // ends it too, store lock and all, before its own watchdog fires.
        let (under, ended) = crate::reap::reap(&mut child);
        reaped = Some(under.line());
        timed_out = true;
        held_at = held.map(str::to_string);
        break ended;
    };

    // Read at the app's end, before the wait for its streams' ends: that
    // wait is not the app's time. Either stream counts as the app still
    // being there.
    let elapsed = wait.elapsed();
    let spoke_at = streams.last_spoke();
    let heard = said_by(streams, Budget::whole(STREAMS_END), &opts.verb);
    let decided = heard.decided();
    let Heard {
        out,
        err,
        left_open,
    } = heard;
    Ok(Ran {
        out_at: out.at,
        err_at: err.at,
        out_lines: out.lines,
        err_lines: err.lines,
        status,
        timed_out,
        held_at,
        elapsed,
        quiet_for: spoke_at.map(|at| elapsed.saturating_sub(at)),
        reaped,
        looked,
        decided,
        left_open,
    })
}

/// The station a run was ordered to hold at with no deadline thread to
/// end it there; the ceiling stays the backstop. A hold with the thread
/// up is left to it: that case reads the account the thread writes, which
/// a reaping from here would forestall (`super::faults`).
fn ordered_hold(opts: &Options) -> Option<&str> {
    (opts.fault_no_deadline && !opts.fault_hang.is_empty()).then_some(opts.fault_hang.as_str())
}

/// The faults a run asks for, as the app's `_PGG_FAULT_*` knobs
/// (`super::faults`). `clear_automation` already dropped what the parent
/// shell carried, so an unset knob means no fault.
fn fault_knobs(cmd: &mut Command, opts: &Options) {
    if !opts.fault_hang.is_empty() {
        cmd.env("_PGG_FAULT_HANG", &opts.fault_hang);
    }
    if opts.fault_no_deadline {
        cmd.env("_PGG_FAULT_NO_DEADLINE", "1");
    }
    if opts.fault_hold_act {
        cmd.env("_PGG_FAULT_HOLD_ACT", "1");
    }
    if !opts.fault_owed_at_shot.is_empty() {
        cmd.env("_PGG_FAULT_OWED_AT_SHOT", &opts.fault_owed_at_shot);
    }
    if opts.fault_hold_records {
        cmd.env("_PGG_FAULT_HOLD_RECORDS", "1");
    }
    // Raised by verb name: a run that needed a hand-typed flag is one no
    // registered line could spell (`super::verbs::window`). `card-latch`'s
    // `:row-late` argument lets the row through itself after its tremor,
    // so the rebuild lands under the rest (`AutoActCardFlowVerbs`).
    if HELD_WIP_ROW_VERBS.contains(&opts.verb.as_str())
        || (opts.verb == "card-latch" && opts.arg.ends_with(":row-late"))
    {
        cmd.env("_PGG_FAULT_HOLD_WIP_ROW", "1");
    }
    // The save hold: where a run asked for it, and unasked for
    // `HELD_SAVE_VERB` (`super::verbs::window`).
    let hold_save = if opts.fault_hold_save.is_empty() && opts.verb == HELD_SAVE_VERB {
        WRITES_JOINING
    } else {
        opts.fault_hold_save.as_str()
    };
    if !hold_save.is_empty() {
        cmd.env("_PGG_FAULT_HOLD_SAVE", hold_save);
    }
}

/// The environment one run hands the app: where it reads its git identity
/// and its settings from, and every `_PGG_*` knob the verb asked for.
fn compose(start: &Start<'_>, compiled_qml: &Path) -> Result<Command, String> {
    let Start {
        binary,
        shot_dir,
        config_dir,
        config,
        child_path,
        path,
        arg,
        shim_version,
        shim_no_lfs,
        shim_slow,
        other_git,
        repos,
        opts,
    } = *start;

    let mut cmd = Command::new(binary);
    crate::app_env::clear_automation(&mut cmd);
    // The run stands in a folder no repository is, which the open-refused
    // verbs hand the app (`repos::folder_for`), and all of it is inside a
    // checkout.
    crate::temp::stop_git_above(&mut cmd, shot_dir);
    cmd.current_dir(shot_dir)
        .env("GIT_CONFIG_GLOBAL", config)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        // The gpg a signature read starts has no home: a commit's verdict is
        // its own (`E` for a key no keyring holds), and the machine's keyring,
        // agent and keyboxd — which hang on a socket a restart left behind —
        // are never reached. A folder nobody makes, so nothing is left.
        .env("GNUPGHOME", shot_dir.join(NO_GPG_HOME))
        .env("PATH", child_path)
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("QT_FORCE_STDERR_LOGGING", "1")
        .env("PGG_CONFIG_DIR", config_dir)
        .env("_PGG_AUTO_WATCHDOG_MS", opts.watchdog_ms.to_string())
        .env("_PGG_SHOT_DIR", shot_dir)
        .env("_PGG_AUTO_ACT", &opts.verb)
        .env("_PGG_AUTO_ACT_ARG", arg)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::qt::offscreen_fonts(&mut cmd);
    if let Some(screen) = opts.screen {
        std::fs::write(shot_dir.join(SCREEN_FILE), screen_config(screen))
            .map_err(|e| format!("writing {SCREEN_FILE} for --screen: {e}"))?;
        // Named from the run's folder, where the app starts: the platform
        // string is split at each `:`, so a Windows path would be cut at
        // its drive.
        cmd.env(
            "QT_QPA_PLATFORM",
            format!("offscreen:configfile={SCREEN_FILE}"),
        );
    }
    crate::qt::keep_compiled_qml_in(&mut cmd, compiled_qml);
    // The app's alone: this runner's own git never sees them (`--app-env`).
    for (key, value) in &opts.app_env {
        cmd.env(key, value);
    }
    fault_knobs(&mut cmd, opts);
    // Set on the app so every git it starts inherits them, wherever the
    // staged copy stands (`--old-git` / `--no-lfs` on PATH, `--other-git`
    // where the settings point).
    if !shim_version.is_empty() {
        cmd.env(SHIM_VERSION, shim_version);
    }
    if shim_no_lfs {
        cmd.env(SHIM_NO_LFS, "1");
    }
    if !shim_slow.is_empty() {
        cmd.env(SHIM_SLOW, shim_slow);
    }
    if !shim_version.is_empty() || shim_no_lfs || !shim_slow.is_empty() {
        cmd.env(SHIM_REAL, real_git(path)?);
    }
    if let Some(other) = other_git {
        cmd.env(OTHER_GIT, other);
    }
    // The automation hooks report through tracing at info; without this
    // their lines never reach the verdict output.
    if std::env::var_os("PGG_LOG").is_none() {
        cmd.env("PGG_LOG", "info");
    }
    if !opts.restore {
        // Naming repositories turns tab restoring off (Main.qml). Joined
        // as `OsString`, so a path that is not UTF-8 still arrives whole.
        let mut open = std::ffi::OsString::new();
        for (position, repo) in repos.iter().enumerate() {
            if position > 0 {
                open.push(";");
            }
            open.push(repo);
        }
        cmd.env("_PGG_AUTO_OPEN", &open);
    }
    if opts.select {
        cmd.env("_PGG_AUTO_SELECT", "1");
    }
    if opts.system_title_bar {
        cmd.env("_PGG_SYSTEM_TITLE_BAR", "1");
    }
    super::perf::configure(&mut cmd, &opts.verb, arg)?;
    // What the identity verbs' dialog is told to do over their seed.
    if identity_seed(&opts.verb).is_some() {
        cmd.env("_PGG_AUTO_IDENTITY", identity_answer(&opts.verb, &opts.arg));
        if opts.verb == "identity-half"
            || opts.verb == "identity-tip"
            || opts.verb == HELD_SAVE_VERB
        {
            cmd.env("_PGG_AUTO_IDENTITY_SAVE", "1");
        }
    }

    Ok(cmd)
}

/// Verbs started with the graph walking as if the first status had not
/// arrived — an arrangement no repository can be built into
/// (`platitude_app::harness::faults`).
const HELD_WIP_ROW_VERBS: &[&str] = &["wip-landing", "wip-landing-stopped"];

/// The verb whose subject is the exit waiting on a held configuration
/// save.
pub(super) const HELD_SAVE_VERB: &str = "quit-save-held";
/// The station a write held for its run is let go at: where
/// `Hub::shutdown` starts joining the writes still out, so the join lets it
/// go — the held save, and the held `git add` (`super::run::slow_git_for`).
pub(crate) const WRITES_JOINING: &str = "writes-joining";
/// The mark a run's driver leaves beside its pictures to let what is held
/// of the run's git go before the app is on its way out — a copy of the
/// app's `harness::singleton::LET_GO_FILE` (xtask is std-only), looked for
/// by the script that holds a write (`super::held_until_let_go`) and by the
/// `--slow-git` shim (`super::git_shim`). A drift holds the call to the way
/// out, and the verbs that watch it land wait out their watchdog.
pub(crate) const LET_GO_FILE: &str = "let-go.txt";

/// How long the readers are given to meet the ends of the app's streams
/// once the app has ended ([`said_by`]). The app's own lines are in the
/// pipes by then, so a reader meets its end as soon as it has read them:
/// what this waits on is a reader's turn on a busy machine, not the app.
/// A stream still open past it is held by another process, whose words are
/// not the run's — short beside the step's own ceiling, long beside a
/// reader's turn.
const STREAMS_END: Duration = Duration::from_secs(10);

/// One of the app's two streams.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stream {
    Out,
    Err,
}

impl Stream {
    fn name(self) -> &'static str {
        match self {
            Stream::Out => "stdout",
            Stream::Err => "stderr",
        }
    }
}

/// The app's two streams, each drained on a thread of its own that hands
/// its lines over as it reads them (`crate::app_out::hand_over`) and says
/// on `ended` when its stream has ended — so the wait for those ends can
/// stop with every line read in hand ([`said_by`]).
struct Streams {
    out: SaidSoFar,
    err: SaidSoFar,
    /// Raised by either reader at a line that decides the run
    /// ([`decides`]).
    marked: Arc<AtomicBool>,
    /// The streams a reader was started on.
    reading: Vec<Stream>,
    ended: (Sender<Stream>, Receiver<Stream>),
}

impl Streams {
    fn new() -> Self {
        Self {
            out: SaidSoFar::default(),
            err: SaidSoFar::default(),
            marked: Arc::default(),
            reading: Vec::new(),
            ended: std::sync::mpsc::channel(),
        }
    }

    /// Starts the reader of `stream`'s pipe; a child spawned without the
    /// pipe has nothing to read there.
    fn watch<R: Read + Send + 'static>(&mut self, stream: Stream, pipe: Option<R>) {
        let Some(pipe) = pipe else {
            return;
        };
        let said = match stream {
            Stream::Out => &self.out,
            Stream::Err => &self.err,
        };
        let ended = self.ended.0.clone();
        crate::app_out::hand_over(
            pipe,
            Arc::clone(&self.marked),
            |line| decides(line).is_some(),
            Arc::clone(said),
            move || {
                let _sent = ended.send(stream);
            },
        );
        self.reading.push(stream);
    }

    /// Whether a line said so far decides the run ([`decides`]).
    fn decided(&self) -> bool {
        self.marked.load(Ordering::SeqCst)
    }

    /// When either stream last carried anything, of what was read so far.
    fn last_spoke(&self) -> Option<Duration> {
        [Said::last_in(&self.out), Said::last_in(&self.err)]
            .into_iter()
            .flatten()
            .max()
    }
}

/// What the app said on its two streams ([`said_by`]).
struct Heard {
    out: Said,
    err: Said,
    /// [`Ran::left_open`].
    left_open: Option<String>,
}

impl Heard {
    /// Why the run was decided, off the first line that decides it
    /// ([`decides`]).
    fn decided(&self) -> Option<String> {
        let lines = self.out.lines.iter().chain(&self.err.lines);
        lines.map(String::as_str).find_map(decides)
    }
}

/// What the app said, once the readers have met the ends of its streams,
/// waited for under the one `bound` for both. The app has ended by now, so
/// the ends come at once — unless a process still holds a stream open past
/// the app's end. That is not waited out: the lines read by then are kept,
/// and the stream is named ([`Ran::left_open`]), its reader left behind.
fn said_by(streams: Streams, bound: Budget, verb: &str) -> Heard {
    let Streams {
        out,
        err,
        mut reading,
        ended: (tx, rx),
        ..
    } = streams;
    // The readers hold the senders from here: one gone without a word is
    // said as an end that never came.
    drop(tx);
    let wait = Wait::new(
        format!("the app's output after {verb} ended"),
        bound,
        Duration::ZERO,
    );
    let mut left_open = None;
    while !reading.is_empty() {
        let open = reading
            .iter()
            .map(|stream| stream.name())
            .collect::<Vec<_>>()
            .join(" and ");
        match wait.receive(&format!("the end of its {open}"), &rx) {
            Ok(ended) => reading.retain(|stream| *stream != ended),
            Err(expired) => {
                left_open = Some(format!(
                    "{expired} — a process still holds the app's {open} open past the app's end; \
                     the run is read off the lines read by then"
                ));
                break;
            }
        }
    }
    Heard {
        out: Said::taken(&out),
        err: Said::taken(&err),
        left_open,
    }
}

/// Clears the mark the last run in `shot_dir` left: a named `--shot-dir`
/// outlives its run, and the mark would let this run's hook go at once —
/// a run that fails some other way, so one that cannot clear it does not
/// start.
fn clear_any_let_go(shot_dir: &Path) -> Result<(), String> {
    let mark = shot_dir.join(LET_GO_FILE);
    match std::fs::remove_file(&mark) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(format!(
            "{} could not be cleared ({error}): a held hook would let go at once",
            mark.display()
        )),
        _ => Ok(()),
    }
}

/// Whether this verb's subject is a second process finding the settings
/// held. Every other run's config directory is its own, so a taken store
/// there is a broken run ([`super::outcome`]).
pub(super) fn stages_a_held_store(verb: &str) -> bool {
    verb == "solo" || verb == "gate-sweep"
}

/// Holds the real settings lock for [`stages_a_held_store`] verbs. The
/// name is `settings::LOCK_FILE` spelled again (xtask is std-only); a
/// drift shows as the run reporting `blocked=false`.
fn hold_the_store(config_dir: &Path, verb: &str) -> Result<Option<crate::locks::Locked>, String> {
    if !stages_a_held_store(verb) {
        return Ok(None);
    }
    let path = config_dir.join("lock");
    let file = crate::locks::open(&path)?;
    file.try_lock()
        .map_err(|e| format!("could not hold {}: {e}", path.display()))?;
    println!("holding: {}", path.display());
    Ok(Some(crate::locks::Locked::new(file)))
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::process::{Child, Command, Stdio};
    use std::time::Duration;

    use super::{
        LET_GO_FILE, PLAIN_BUILD_ACCOUNT, QML_REFUSED_ACCOUNT, Stream, Streams, clear_any_let_go,
        said_by, waited_out,
    };
    use crate::wait::{Budget, LOOK_AGAIN, Wait};
    use crate::yard::Yard;

    /// A stream another process holds open never ends: the wait for its
    /// end runs out on its bound, the lines its reader read are kept, and
    /// the run says which stream stayed open.
    #[test]
    fn a_stream_held_open_keeps_what_was_read_and_is_named() {
        let (reader, mut holder) = std::io::pipe().expect("a pipe");
        let mut streams = Streams::new();
        streams.watch(Stream::Err, Some(reader));
        holder
            .write_all(b"first\nscreenshot saved=true\n")
            .expect("the app's lines");
        crate::wait::until(
            "the reader to hand both lines over",
            || streams.err.lock().map(|said| said.lines.len()).unwrap_or(0),
            |read| *read == 2,
        );

        let heard = said_by(streams, Budget::whole(Duration::ZERO), "wip");

        assert_eq!(heard.err.lines, ["first", "screenshot saved=true"]);
        assert_eq!(heard.err.at.len(), 2);
        let open = heard
            .left_open
            .expect("the stream said to have stayed open");
        assert!(open.contains("stderr"), "{open}");
        drop(holder);
    }

    /// Streams that close hand over every line, and nothing is said of
    /// them.
    #[test]
    fn streams_that_close_hand_over_everything_and_say_nothing() {
        let (out, mut out_end) = std::io::pipe().expect("a pipe");
        let (err, mut err_end) = std::io::pipe().expect("a pipe");
        let mut streams = Streams::new();
        streams.watch(Stream::Out, Some(out));
        streams.watch(Stream::Err, Some(err));
        out_end.write_all(b"one\ntwo").expect("stdout's lines");
        err_end.write_all(b"three\n").expect("stderr's line");
        drop((out_end, err_end));

        let heard = said_by(streams, Budget::SUITE, "wip");

        assert_eq!(heard.out.lines, ["one", "two"]);
        assert_eq!(heard.err.lines, ["three"]);
        assert!(heard.left_open.is_none(), "{:?}", heard.left_open);
    }

    /// What the app saying `lines` decides of its run, which the wait is
    /// told while the app still stands.
    fn decided_by(lines: &[&str]) -> Option<String> {
        let (reader, mut app) = std::io::pipe().expect("a pipe");
        let mut streams = Streams::new();
        streams.watch(Stream::Err, Some(reader));
        for line in lines {
            writeln!(app, "{line}").expect("the app's line");
        }
        crate::wait::until(
            "the reader to hand every line over",
            || streams.err.lock().map(|said| said.lines.len()).unwrap_or(0),
            |read| *read == lines.len(),
        );
        let told = streams.decided();
        drop(app);
        let decided = said_by(streams, Budget::SUITE, "wip").decided();
        assert_eq!(told, decided.is_some(), "{decided:?}");
        decided
    }

    const WINDOW_LOADED: &str = "2026-10-05T00:13:24.888380Z  INFO platitude_gg: window loaded";

    /// The app's first line, as it writes it, from a build with the harness
    /// and from one without. The window comes up either way.
    #[test]
    fn a_build_without_the_harness_decides_its_run_and_one_with_it_does_not() {
        let build_tree = |harness: bool| {
            format!(
                "2026-10-05T00:13:24.294891Z  INFO platitude_gg: build tree tree=\"a\" \
                 tag=\"v0.0.0\" release=false harness={harness} commit=\"df976d24\""
            )
        };

        assert_eq!(
            decided_by(&[&build_tree(false), WINDOW_LOADED]).as_deref(),
            Some(PLAIN_BUILD_ACCOUNT)
        );
        assert_eq!(decided_by(&[&build_tree(true), WINDOW_LOADED]), None);
    }

    /// Qt's word that no window is coming decides the run too, and the line
    /// after it takes nothing back.
    #[test]
    fn qml_that_would_not_load_decides_its_run() {
        assert_eq!(
            decided_by(&[
                "QQmlApplicationEngine failed to load component",
                "qrc:/qt/qml/platitude/ui/Main.qml:3:1: module \"platitude.auto\" is not installed",
            ])
            .as_deref(),
            Some(QML_REFUSED_ACCOUNT)
        );
    }

    /// A verb nobody takes decides the run, and is named; one that ran does
    /// not.
    #[test]
    fn a_verb_the_app_does_not_know_decides_its_run() {
        let dispatched = |said: &str| {
            let line = format!("2026-12-20T00:13:25.1Z  INFO bench: auto_act {said}");
            decided_by(&[WINDOW_LOADED, &line, "INFO bench: stage run=r1"])
        };
        let why = dispatched("unknown=comit-menu").expect("the run decided");
        assert!(why.contains("comit-menu"), "{why}");
        assert_eq!(dispatched("ran=commit-menu"), None);
    }

    /// The app ends itself right behind Qt's line, so the wait may meet its
    /// end first: what the line decided is said all the same.
    #[test]
    fn a_run_that_ended_on_the_line_that_decided_it_says_why() {
        let dir = Yard::new("ended-on-its-line");
        let opts = crate::verify::options::parse(&["wip".to_string()]).expect("a line");
        let mut app = says_on_stderr("QQmlApplicationEngine failed to load component");
        app.wait().expect("the app's end");

        let wait = Wait::new("the app", Budget::SUITE, LOOK_AGAIN);
        let ran = waited_out(app, &dir, &opts, wait).expect("a run");

        assert!(ran.reaped.is_none() && !ran.timed_out);
        assert_eq!(ran.decided.as_deref(), Some(QML_REFUSED_ACCOUNT));
    }

    /// An app that says `line` on its stderr and ends.
    fn says_on_stderr(line: &str) -> Child {
        let echo = format!("echo {line} 1>&2");
        let mut app = if cfg!(windows) {
            let mut shell = Command::new("cmd");
            shell.args(["/c", &echo]);
            shell
        } else {
            let mut shell = Command::new("sh");
            shell.args(["-c", &echo]);
            shell
        };
        app.stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("a shell")
    }

    /// A mark that cannot be cleared would let this run's held hook go at
    /// once: the run does not start.
    #[test]
    fn a_mark_that_cannot_be_cleared_stops_the_run() {
        let dir = Yard::new("let-go-stuck");
        std::fs::create_dir(dir.join(LET_GO_FILE)).expect("a directory where the mark goes");

        assert!(clear_any_let_go(&dir).is_err());
    }

    /// A named `--shot-dir` keeps the last run's mark: this run starts
    /// without it, so its hook holds until this run lets it go.
    #[test]
    fn the_mark_the_last_run_left_is_gone_before_this_one_starts() {
        let dir = Yard::new("let-go-stale");
        std::fs::write(dir.join(LET_GO_FILE), "").expect("a mark from the run before");

        clear_any_let_go(&dir).expect("the mark cleared");

        assert!(!dir.join(LET_GO_FILE).exists());
    }

    /// Clearing what is not there is what every fresh run does.
    #[test]
    fn clearing_a_mark_nobody_left_is_quiet() {
        let dir = Yard::new("let-go-none");
        clear_any_let_go(&dir).expect("the mark cleared");
        assert!(!dir.join(LET_GO_FILE).exists());
    }
}
