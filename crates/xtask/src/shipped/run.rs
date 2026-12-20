//! `cargo xtask shipped` itself: the build, the window it stands, and the
//! stops it is sent.

#[cfg(windows)]
use super::console;
#[cfg(unix)]
use super::signal;
use super::stop::{check_delivery, stop};
use super::verdict::{Ending, verdict};
use super::window::{LOAD_CEILING, Started, app_command, wait_out};
use crate::wait::{Budget, LOOK_AGAIN, Wait};

pub fn run(args: &[String]) -> Result<(), String> {
    let mut build = true;
    for arg in args {
        match arg.as_str() {
            "--no-build" => build = false,
            other => return Err(format!("shipped does not take {other:?}")),
        }
    }
    #[cfg(windows)]
    if let Some(ran) = console::run_as_parent() {
        return ran;
    }
    let root = crate::tree::workspace_root();
    // Counted like any compile, whether a gate asked for it or a session.
    let _room = crate::budget::standalone(
        &root,
        if build {
            crate::budget::COMPILE
        } else {
            crate::budget::LIGHT
        },
        crate::budget::Rank::Normal,
        "shipped",
    )?;
    let path = crate::qt::path_with_qt()?;
    let binary = crate::app_build::shipped_binary(
        &root,
        &path,
        crate::app_build::BuildEnv::default(),
        build,
    )?;

    #[cfg(windows)]
    if !console::is_host() {
        drop(_room);
        return console::run_host();
    }
    #[cfg(windows)]
    console::protect()?;

    // Its own directory, never the settings of the person at this machine.
    let config = crate::keepsakes::keepsake_dir("shipped")?;
    println!("running the shipped build offscreen: {}", config.display());

    let compiled_qml = crate::qt::compiled_qml_place(&config);
    crate::qt::empty_compiled_qml_place(&compiled_qml)?;
    let mut wait = Wait::new("the shipped build", Budget::whole(LOAD_CEILING), LOOK_AGAIN);
    let mut window = Started::spawn(app_command(&binary, &path, &config), &binary)?;
    let ending = wait_out(&mut window.child, &window.loaded, &mut wait);
    let stopped = if matches!(ending, Ok(Ending::StillUp { .. })) {
        stop(&mut window.child)
    } else {
        Ok(())
    };
    let lines = window.finish(matches!(ending, Ok(Ending::LeftEarly { .. })));
    let ending = ending?;
    for line in &lines {
        println!("  | {line}");
    }
    println!("{}", verdict(&lines, &ending)?);
    stopped?;
    check_delivery(&lines)?;
    crate::qt::none_kept(&compiled_qml)?;
    #[cfg(windows)]
    {
        console::check_left_cargo(&binary)?;
        console::check_other_parent(&binary)?;
    }
    #[cfg(unix)]
    signal::check_ignored_hangup(&binary, &path)?;
    Ok(())
}
