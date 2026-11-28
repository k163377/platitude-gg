//! Who has a file open that git said it could not write, asked the moment
//! git says so.
//!
//! On Windows a handle opened without delete sharing makes Git for Windows
//! give up renaming `index.lock` over `index` once its retries run out, and
//! refuse to unlink a worktree file it replaces. git and `std::fs` both
//! open with delete sharing, so the holder is some other process, and only
//! the moment names it: the Restart Manager (`rstrtmgr.dll`, part of
//! Windows) lists every process with the file open. It does not say which
//! one opened it without delete sharing — the holder is among those listed,
//! beside any that share. Elsewhere a rename does not wait on open handles,
//! and nothing is asked.
//!
//! Test-only and temporary (user decision): the call into a Windows DLL is
//! allowed as such, not as a dependency. It goes once the holder behind the
//! index refusals (`internal-docs/ハング調査.md`) is named and fixed.

#[cfg(windows)]
pub use refusal::of_refusal;
#[cfg(windows)]
pub use rm::holders;

/// No refusal of this kind off Windows, and nobody to name.
#[cfg(not(windows))]
pub fn of_refusal(_dir: &std::path::Path, _stderr: &str) -> Option<String> {
    None
}

#[cfg(windows)]
mod refusal {
    use std::path::{Path, PathBuf};

    /// The line that names who has open the file git, run in `dir`, said in
    /// `stderr` it could not write — `None` where it said no such thing.
    /// Read whether git failed or not: it says it could not unlink a
    /// worktree file and goes on (`switch` exits 0 with the old file left).
    pub fn of_refusal(dir: &Path, stderr: &str) -> Option<String> {
        let held = refused_path(dir, stderr)?;
        Some(format!(
            "held open now: {} by {}",
            held.display(),
            super::holders(&held)
        ))
    }

    /// The file `stderr` says git could not write. git words the index's
    /// refusal a dozen ways — capitalised, prefixed with the command, broken
    /// over two lines (`commit`'s) — and every one says `write index` or
    /// `write new index`, so it is read case- and line-blind. A worktree
    /// file is named relative to the top, where git does its work.
    fn refused_path(dir: &Path, stderr: &str) -> Option<PathBuf> {
        let (top, git_dir) = located(dir)?;
        if let Some(rest) = stderr.split("unable to unlink old '").nth(1) {
            return rest.split('\'').next().map(|name| top.join(name));
        }
        let words = stderr
            .to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let index = ["write index", "write new index"];
        index
            .iter()
            .any(|said| words.contains(said))
            .then(|| git_dir.join("index"))
    }

    /// The top of the worktree `dir` is in and its git directory: the
    /// nearest ancestor holding `.git` — the directory itself, or the file a
    /// linked worktree has naming its own. Read off the disk, not asked of
    /// git, which would take the moment the holder is named in.
    fn located(dir: &Path) -> Option<(PathBuf, PathBuf)> {
        let top = dir.ancestors().find(|at| at.join(".git").exists())?;
        let dot_git = top.join(".git");
        let git_dir = std::fs::read_to_string(&dot_git)
            .ok()
            .and_then(|text| {
                text.trim()
                    .strip_prefix("gitdir: ")
                    .map(|named| top.join(named))
            })
            .unwrap_or(dot_git);
        Some((top.to_path_buf(), git_dir))
    }
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the Restart Manager has no safe binding in std; who holds a file is asked of it alone"
)]
mod rm {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    const CCH_RM_SESSION_KEY: usize = 32;
    const CCH_RM_MAX_APP_NAME: usize = 255;
    const CCH_RM_MAX_SVC_NAME: usize = 63;
    const ERROR_MORE_DATA: u32 = 234;
    /// How many times the list is asked for again when it grew between the
    /// count and the read.
    const READS: usize = 3;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct UniqueProcess {
        pid: u32,
        started_low: u32,
        started_high: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ProcessInfo {
        process: UniqueProcess,
        app_name: [u16; CCH_RM_MAX_APP_NAME + 1],
        service: [u16; CCH_RM_MAX_SVC_NAME + 1],
        app_type: i32,
        app_status: u32,
        session: u32,
        restartable: i32,
    }

    const NONE: ProcessInfo = ProcessInfo {
        process: UniqueProcess {
            pid: 0,
            started_low: 0,
            started_high: 0,
        },
        app_name: [0; CCH_RM_MAX_APP_NAME + 1],
        service: [0; CCH_RM_MAX_SVC_NAME + 1],
        app_type: 0,
        app_status: 0,
        session: 0,
        restartable: 0,
    };

    // SAFETY: transcribed from the Win32 header restartmanager.h; each call
    // below passes its buffers at the sizes the header asks for.
    #[link(name = "rstrtmgr")]
    unsafe extern "system" {
        fn RmStartSession(handle: *mut u32, flags: u32, key: *mut u16) -> u32;
        fn RmRegisterResources(
            handle: u32,
            files: u32,
            names: *const *const u16,
            apps: u32,
            processes: *const UniqueProcess,
            services: u32,
            service_names: *const *const u16,
        ) -> u32;
        fn RmGetList(
            handle: u32,
            needed: *mut u32,
            count: *mut u32,
            infos: *mut ProcessInfo,
            reasons: *mut u32,
        ) -> u32;
        fn RmEndSession(handle: u32) -> u32;
    }

    /// The processes with `path` open now, as `<pid> <name>` joined, `none`
    /// where there are none, or why they could not be asked for.
    pub fn holders(path: &Path) -> String {
        let mut handle = 0u32;
        let mut key = [0u16; CCH_RM_SESSION_KEY + 1];
        // SAFETY: `handle` and `key` outlive the call, and `key` has the
        // CCH_RM_SESSION_KEY + 1 characters the call writes.
        let started = unsafe { RmStartSession(&mut handle, 0, key.as_mut_ptr()) };
        if started != 0 {
            return format!("nobody known (RmStartSession {started})");
        }
        let said = listed(handle, path);
        // SAFETY: the session started above, ended once.
        unsafe { RmEndSession(handle) };
        said
    }

    fn listed(handle: u32, path: &Path) -> String {
        let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        let names = [wide.as_ptr()];
        // SAFETY: one NUL-terminated wide string that outlives the call; no
        // applications and no services.
        let registered = unsafe {
            RmRegisterResources(
                handle,
                1,
                names.as_ptr(),
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
            )
        };
        if registered != 0 {
            return format!("nobody known (RmRegisterResources {registered})");
        }
        let mut infos: Vec<ProcessInfo> = Vec::new();
        for _ in 0..READS {
            let mut needed = 0u32;
            let mut count = u32::try_from(infos.len()).unwrap_or(0);
            let mut reasons = 0u32;
            // SAFETY: `infos` has room for `count` entries, all the call
            // writes.
            let got = unsafe {
                RmGetList(
                    handle,
                    &mut needed,
                    &mut count,
                    infos.as_mut_ptr(),
                    &mut reasons,
                )
            };
            match got {
                0 => {
                    infos.truncate(count as usize);
                    return named(&infos);
                }
                ERROR_MORE_DATA => infos = vec![NONE; needed as usize],
                other => return format!("nobody known (RmGetList {other})"),
            }
        }
        "nobody known (the holders kept changing)".to_string()
    }

    fn named(infos: &[ProcessInfo]) -> String {
        if infos.is_empty() {
            return "none".to_string();
        }
        infos
            .iter()
            .map(|info| {
                let text = |chars: &[u16]| {
                    let end = chars.iter().position(|&c| c == 0).unwrap_or(chars.len());
                    String::from_utf16_lossy(&chars[..end])
                };
                let service = text(&info.service);
                let service = if service.is_empty() {
                    String::new()
                } else {
                    format!(" ({service})")
                };
                format!("{} {}{service}", info.process.pid, text(&info.app_name))
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}
