//! The stop a window that stood is sent, and the close it must answer
//! with.

use std::process::Child;
use std::time::Duration;

#[cfg(windows)]
use super::console;
#[cfg(unix)]
use super::signal;
use crate::wait::{Budget, LOOK_AGAIN, Wait};

/// The app's line once a stop from outside reached its close
/// (`app_backend/lifecycle.rs`), kept by hand as
/// [`super::window::LOADED`] is.
const DELIVERED: &str = "a stop from outside requested window close";

/// How long a window asked to close may take to end: the settings flush
/// and `Hub::shutdown` over an empty store, many times over.
const CLOSE_CEILING: Duration = Duration::from_secs(30);

/// The stop an IDE sends the window it waits on.
#[cfg(windows)]
pub(super) fn stop(child: &mut Child) -> Result<(), String> {
    close_after(child, "a waiting cargo's Ctrl+C", console::send)
}

/// The stop an IDE sends the window it waits on.
#[cfg(unix)]
pub(super) fn stop(child: &mut Child) -> Result<(), String> {
    let pid = child.id();
    close_after(child, "an IDE's SIGINT", || {
        signal::send(pid, signal::SIGINT)
    })
}

/// Sends a window that stood its `stop`, and waits for a normal exit.
pub(super) fn close_after(
    child: &mut Child,
    stop: &str,
    send: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    send()?;
    let mut wait = Wait::new(
        "the shipped build",
        Budget::whole(CLOSE_CEILING),
        LOOK_AGAIN,
    );
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            if !status.success() {
                return Err(format!("{stop} ended the shipped build abruptly: {status}"));
            }
            println!("PASS: {stop} closed the shipped build normally");
            return Ok(());
        }
        wait.look_again(&format!("a normal exit after {stop}"))
            .map_err(|e| e.to_string())?;
    }
}

/// The close the stop asked for went the window's own way.
pub(super) fn check_delivery(lines: &[String]) -> Result<(), String> {
    if !lines.iter().any(|line| line.contains(DELIVERED)) {
        return Err("the stop did not reach the window's close route".into());
    }
    Ok(())
}
