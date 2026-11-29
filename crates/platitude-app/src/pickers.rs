//! The file and folder pickers (`FileDialog`, `FolderDialog`) are the desktop's own wherever Qt
//! can reach one.
//!
//! Windows and macOS hand Qt their pickers. On Linux Qt reaches one only through a platform
//! theme, and the theme it picks by itself carries pickers only on GTK desktops (`gtk3`) and in a
//! Flatpak or Snap (the portal's): KDE's come with KDE's own theme plugin, which is not part of
//! Qt. Everywhere else Qt draws a picker of its own, whose path buttons read a folder name's `&`
//! as an access key (Qt 6.12 `FolderBreadcrumbBar`: `Button { text: folderName }`). The
//! xdg-desktop-portal theme sends file dialogs to the desktop's portal and takes the colour
//! scheme, contrast and motion preferences from it, leaving the rest — the hints, palette and
//! fonts the app reads — to the theme Qt would have picked; with no portal running it gives that
//! theme's pickers, or Qt's own where that theme has none. It reads those preferences as it is
//! made, waiting for the portal's answer (Qt 6.12 `QXdgDesktopPortalTheme`: a blocking
//! `Settings.ReadAll`): a portal that hangs holds the start up to D-Bus's default time-out. The
//! app takes that wait with the theme rather than ask the portal itself (user decision — ask
//! before changing).
//!
//! Qt reads the theme's name from the environment once, while the application is made
//! (`QGuiApplication::new` hands Qt no arguments but the process's own). A theme the user names is
//! kept, and a platform named in the environment with no desktop (the harness's `offscreen`) is
//! left alone. Children inherit the name: a Qt program among them (an askpass, a pinentry) takes
//! the portal's theme too where its Qt carries one.

use std::ffi::OsStr;

/// Where Qt reads the platform theme's name.
const THEME: &str = "QT_QPA_PLATFORMTHEME";
/// The theme that sends file dialogs to the desktop's portal.
const PORTAL: &str = "xdgdesktopportal";

/// Names the portal's theme for Qt on Linux (the module's doc). It writes the environment, so
/// `main` calls it before any other thread exists.
#[expect(
    unsafe_code,
    reason = "the environment is written before any other thread exists"
)]
pub(crate) fn prefer_the_desktop() {
    if cfg!(target_os = "linux")
        && wants_the_portal(
            std::env::var_os(THEME).as_deref(),
            std::env::var_os("QT_QPA_PLATFORM").as_deref(),
        )
    {
        // SAFETY: `main` calls this before it starts a thread, so nothing reads the environment
        // while it is written.
        unsafe { std::env::set_var(THEME, PORTAL) };
    }
}

/// Whether to name the portal's theme: the user names no theme, and Qt runs on a desktop — `xcb`
/// or `wayland`, or no platform named, which is one of the two. Qt reads an empty name as none.
fn wants_the_portal(theme: Option<&OsStr>, platform: Option<&OsStr>) -> bool {
    theme.is_none_or(OsStr::is_empty)
        && platform.is_none_or(|platform| {
            let platform = platform.to_string_lossy();
            platform.is_empty() || platform.starts_with("xcb") || platform.starts_with("wayland")
        })
}

#[cfg(test)]
mod tests {
    use super::wants_the_portal;
    use std::ffi::OsStr;

    fn wants(theme: Option<&str>, platform: Option<&str>) -> bool {
        wants_the_portal(theme.map(OsStr::new), platform.map(OsStr::new))
    }

    #[test]
    fn a_desktop_with_no_theme_named_takes_the_portal() {
        assert!(wants(None, None));
        assert!(wants(Some(""), Some("")));
        assert!(wants(None, Some("xcb")));
        assert!(wants(None, Some("wayland;xcb")));
    }

    #[test]
    fn a_theme_the_user_names_or_a_platform_with_no_desktop_is_left_alone() {
        assert!(!wants(Some("gtk3"), None));
        assert!(!wants(Some("qt6ct"), Some("wayland")));
        assert!(!wants(None, Some("offscreen")));
        assert!(!wants(None, Some("minimal")));
    }
}
