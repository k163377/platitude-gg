//! The shipped window as this runner starts it, and how long it is given
//! to load and to stand.

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use super::verdict::Ending;
use crate::app_out::{Said, collect_marking};
use crate::wait::{LOOK_AGAIN, Wait, stood};

/// How long the window's QML may take to load. A load costs the engine
/// compiling every file of the window, which the app keeps no copy of, on
/// a machine that may be running a gate's verbs beside it; this is many
/// times that, so a run that reaches it is a load that never ends.
pub(super) const LOAD_CEILING: Duration = Duration::from_secs(300);

/// How long the window must stay up once it loaded: the event loop's
/// first turns — the first paint, the startup's own asks — are where a
/// window that loaded can still fall over.
pub(super) const STAND: Duration = Duration::from_secs(3);

/// The app's line once `Main.qml` loaded (`main`): the only proof the
/// window's QML is whole — the warnings a load draws, or their absence,
/// say nothing of whether it ended. Kept by hand beside the app's (xtask
/// links no app crate, and no file may read a crate root): a rewording on
/// either side is a run that waits out its ceiling.
pub(super) const LOADED: &str = "window loaded";

/// A window this run started, its output read as it arrives.
pub(super) struct Started {
    pub(super) child: Child,
    /// Raised by the line itself, the moment it arrives.
    pub(super) loaded: Arc<AtomicBool>,
    out: Option<JoinHandle<Said>>,
    err: Option<JoinHandle<Said>>,
}

impl Started {
    pub(super) fn spawn(mut cmd: Command, binary: &Path) -> Result<Self, String> {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("failed to start the app: {e}"))?;
        crate::budget::child_started(child.id(), &binary.display().to_string());
        let loaded = Arc::new(AtomicBool::new(false));
        let out = child
            .stdout
            .take()
            .map(|pipe| collect_marking(pipe, Arc::clone(&loaded), said_loaded));
        let err = child
            .stderr
            .take()
            .map(|pipe| collect_marking(pipe, Arc::clone(&loaded), said_loaded));
        Ok(Self {
            child,
            loaded,
            out,
            err,
        })
    }

    /// What it said, stderr first. Killed on every road but its own exit
    /// (`left`), a failed look included: a shipped build has no watchdog to
    /// end it. A window that answered its stop has already gone, and the
    /// kill finds nothing.
    pub(super) fn finish(mut self, left: bool) -> Vec<String> {
        if !left {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        let join = |h: Option<JoinHandle<Said>>| {
            h.and_then(|h| h.join().ok())
                .map(|said| said.lines)
                .unwrap_or_default()
        };
        join(self.err).into_iter().chain(join(self.out)).collect()
    }
}

/// The shipped build as every run of this command starts it: offscreen,
/// on a settings directory of its own. Its output goes where the caller
/// says.
pub(super) fn app_command(binary: &Path, path: &OsStr, config: &Path) -> Command {
    let mut cmd = Command::new(binary);
    // A stray `_PGG_AUTO_ACT` in the shell would make this a run other
    // than the one being judged.
    crate::app_env::clear_automation(&mut cmd);
    cmd.current_dir(config)
        .env("PATH", path)
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("QT_FORCE_STDERR_LOGGING", "1")
        .env("PGG_CONFIG_DIR", config)
        .env("PGG_LOG", "info");
    crate::qt::offscreen_fonts(&mut cmd);
    // No compiled QML; the place is read once the window has gone (`run`).
    crate::qt::keep_no_compiled_qml(&mut cmd, &crate::qt::compiled_qml_place(config), false);
    cmd
}

/// Waits for the window to load, then stands it.
pub(super) fn wait_out(
    child: &mut Child,
    loaded: &AtomicBool,
    wait: &mut Wait,
) -> Result<Ending, String> {
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return Ok(Ending::LeftEarly {
                code: status.code(),
                after: wait.elapsed(),
            });
        }
        if loaded.load(Ordering::SeqCst) {
            let loaded_at = wait.elapsed();
            // An exit before the stand ends is itself the answer.
            return match stood(STAND, LOOK_AGAIN, || {
                child.try_wait().map_err(|e| e.to_string()).transpose()
            }) {
                Ok(stood_for) => Ok(Ending::StillUp {
                    loaded_at,
                    stood_for,
                }),
                Err(ended) => Ok(Ending::LeftEarly {
                    code: ended?.code(),
                    after: wait.elapsed(),
                }),
            };
        }
        if let Err(expired) = wait.look_again("its window to load") {
            return Ok(Ending::OutOfTime(expired));
        }
    }
}

pub(super) fn said_loaded(line: &str) -> bool {
    line.contains(LOADED)
}
