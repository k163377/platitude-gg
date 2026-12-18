//! What the system adds to git's own rules for a ref's name where the
//! repository keeps its refs as files ([`crate::repo::RefStore::Files`]):
//! `refs/heads/<name>`, written as `<name>.lock` first, every part before a
//! `/` a folder. git takes such a name and the write fails on the disk. A
//! reftable store keeps every name git takes, on every system (measured,
//! 2.55.windows.3), and is not asked.
//!
//! The rules are the build's system's, not the disk's: a repository on a FAT
//! stick under Linux gets Linux's. `tests/it/ref_files_integration.rs` holds
//! [`fault`] to the git and the disk it runs on — the macOS runner's too.

/// The systems a build runs on, by what each adds to git's rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// NTFS, and Git for Windows, which turns down a path it opens unless
    /// it passes `is_valid_win32_path` (`compat/mingw.c`, under
    /// `core.protectNTFS`, on by default): no `< > " |`, no part ending in
    /// `.`, no device name.
    Windows,
    /// APFS or HFS+.
    Mac,
    /// ext4 and its like.
    Linux,
}

impl System {
    /// The system this build runs on.
    pub const HERE: Self = if cfg!(windows) {
        Self::Windows
    } else if cfg!(target_os = "macos") {
        Self::Mac
    } else {
        Self::Linux
    };

    /// One part as the disk counts it against [`NAME_MAX`]: bytes on
    /// Linux's; UTF-16 units on NTFS, and on the Mac's — HFS+'s documented
    /// unit and the one APFS is cited with. Were APFS to count bytes, a part
    /// of 84 to 250 Japanese characters would pass here and fail at git's
    /// write: the side to err on, since a box never turns down a name the
    /// disk keeps.
    fn length(self, part: &str) -> usize {
        match self {
            Self::Linux => part.len(),
            Self::Windows | Self::Mac => part.encode_utf16().count(),
        }
    }
}

/// The longest name of one folder entry, on all three systems.
const NAME_MAX: usize = 255;

/// What a ref file is written as first, beside its name.
const LOCK: &str = ".lock";

/// A rule of the system's that a name git takes breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault<'a> {
    /// One of `< > " |`, which Windows keeps out of a name.
    Char(char),
    /// A part Windows keeps for a device — `CON`, `CONIN$`, `CONOUT$`,
    /// `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9` — in any case and
    /// with anything after a `.` (`con.x`).
    Reserved(&'a str),
    /// A part a `/` follows ends with `.` (`last` false), or the name does
    /// (`last` true) — where git takes that, a remote's name.
    DotEnd { last: bool },
    /// A part longer than one folder entry: at most `most`, counted as
    /// `bytes` or as characters.
    Long { most: usize, bytes: bool },
}

/// The first rule of `system`'s that `name` breaks where the refs are
/// files, `None` where the disk keeps it. A name git turns down is not
/// asked here (`tag::ref_format_fault` first). `leaf` where the name's last
/// part is a file — a branch's or a tag's, written with [`LOCK`] after it —
/// and not where every part is a folder: a remote's, whose tracking branches
/// go under it (`refs/remotes/<name>/main`). Measured with 2.55.windows.3 and
/// 2.43 on Linux: `git branch con` and `git branch 'x./y'` fail on Windows
/// alone, a 251-letter part on both, an 84-letter Japanese one on Linux
/// alone; `git remote add con` is written down and every fetch fails.
pub fn fault(name: &str, system: System, leaf: bool) -> Option<Fault<'_>> {
    let parts: Vec<&str> = name.split('/').collect();
    if system == System::Windows {
        if let Some(c) = name.chars().find(|c| matches!(c, '<' | '>' | '"' | '|')) {
            return Some(Fault::Char(c));
        }
        if let Some(part) = parts.iter().find(|part| reserved_on_windows(part)) {
            return Some(Fault::Reserved(part));
        }
        let folders = if leaf { parts.len() - 1 } else { parts.len() };
        if let Some(at) = parts[..folders].iter().position(|part| part.ends_with('.')) {
            return Some(Fault::DotEnd {
                last: at + 1 == parts.len(),
            });
        }
    }
    parts.iter().enumerate().find_map(|(at, part)| {
        let most = if leaf && at + 1 == parts.len() {
            NAME_MAX - LOCK.len()
        } else {
            NAME_MAX
        };
        (system.length(part) > most).then_some(Fault::Long {
            most,
            bytes: system == System::Linux,
        })
    })
}

/// Whether Windows keeps `part` for a device: the name, then nothing, a
/// `.` or a `:` (`is_valid_win32_path`; git turns a `:` down itself). `COM0`
/// and `COM10` are no devices.
fn reserved_on_windows(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part).to_ascii_uppercase();
    let numbered = (stem.starts_with("COM") || stem.starts_with("LPT"))
        && stem.len() == 4
        && matches!(stem.as_bytes()[3], b'1'..=b'9');
    numbered
        || matches!(
            stem.as_str(),
            "CON" | "CONIN$" | "CONOUT$" | "PRN" | "AUX" | "NUL"
        )
}

/// Which refs keep a reflog (`core.logAllRefUpdates`): git makes their
/// folders under `logs/` too. Unset, a repository with a working tree logs
/// the branches (and the remotes' tracking branches).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Logged {
    Nothing,
    Branches,
    Everything,
}

/// Git for Windows' limit on a whole path, where `core.longpaths` is off:
/// it turns down a file whose path passes [`FILE_PATH_MAX`] characters
/// and a folder whose path passes [`FOLDER_PATH_MAX`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathLimit {
    /// The repository's common git folder as git spells it (`--git-path`,
    /// absolute), in UTF-16 units: the refs and their logs are under it.
    pub common: usize,
    pub logged: Logged,
}

/// Where a kind of ref is kept under the common folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Under {
    Heads,
    Tags,
    /// A remote's name: a folder its tracking branches go under.
    Remotes,
    /// A remote's tracking branch, `<remote>/<branch>`: a file in that
    /// folder.
    Tracking,
}

/// MAX_PATH less its NUL (measured, 2.55.windows.3: a ref's `.lock` of
/// 259 is made, of 260 not).
const FILE_PATH_MAX: usize = 259;

/// A folder's: MAX_PATH less the 12 `CreateDirectoryW` keeps and its NUL
/// (measured, 2.55.windows.3: a ref's folder of 247 is made, of 248 not —
/// under `refs/` and under `logs/` alike). git makes folders by a path from
/// the working tree, which Windows counts whole: a working tree reached by
/// its short (8.3) name counts shorter, one git is run in by its long name
/// — as the product's are — as written here.
const FOLDER_PATH_MAX: usize = 247;

/// Whether `name` under `under` makes a path past `limit`: its ref file
/// with [`LOCK`] after it, its log file the same length, and the folders
/// before its last part — every part of a remote's, the tracking branches
/// going under it — under `refs/` and, where logged, under `logs/` too.
/// Measured against git in `ref_files_integration`.
pub fn path_too_long(name: &str, under: Under, limit: PathLimit) -> bool {
    let units = |text: &str| text.encode_utf16().count();
    let (folder, logged) = match under {
        Under::Heads => ("/refs/heads/", limit.logged != Logged::Nothing),
        Under::Tags => ("/refs/tags/", limit.logged == Logged::Everything),
        Under::Remotes | Under::Tracking => ("/refs/remotes/", limit.logged != Logged::Nothing),
    };
    let base = limit.common + units(folder);
    let logs = if logged { "/logs".len() } else { 0 };
    let deepest = if under == Under::Remotes {
        Some(name)
    } else {
        name.rsplit_once('/').map(|(folders, _)| folders)
    };
    if deepest.is_some_and(|folders| base + logs + units(folders) > FOLDER_PATH_MAX) {
        return true;
    }
    under != Under::Remotes && base + units(name) + LOCK.len() > FILE_PATH_MAX
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A ref file's path is the folder, the name and `.lock`; a folder's
    /// under `logs/` is five longer where the ref is logged.
    #[test]
    fn a_path_too_long_is_counted_from_the_common_folder() {
        let limit = |logged| PathLimit { common: 60, logged };
        let branch = |n| "b".repeat(n);
        // 60 + "/refs/heads/" 12 + 182 + 5 = 259.
        assert!(!path_too_long(
            &branch(182),
            Under::Heads,
            limit(Logged::Branches)
        ));
        assert!(path_too_long(
            &branch(183),
            Under::Heads,
            limit(Logged::Branches)
        ));
        // "/refs/tags/" is a character shorter.
        assert!(!path_too_long(
            &branch(183),
            Under::Tags,
            limit(Logged::Branches)
        ));
        // A folder: 60 + "/logs" + "/refs/heads/" + 170 = 247.
        let folder = |n| format!("{}/x", "f".repeat(n));
        assert!(!path_too_long(
            &folder(170),
            Under::Heads,
            limit(Logged::Branches)
        ));
        assert!(path_too_long(
            &folder(171),
            Under::Heads,
            limit(Logged::Branches)
        ));
        assert!(!path_too_long(
            &folder(175),
            Under::Heads,
            limit(Logged::Nothing)
        ));
        assert!(path_too_long(
            &folder(176),
            Under::Heads,
            limit(Logged::Nothing)
        ));
        // A remote's whole name is a folder: 60 + 5 + 14 + 168 = 247.
        assert!(!path_too_long(
            &"r".repeat(168),
            Under::Remotes,
            limit(Logged::Branches)
        ));
        assert!(path_too_long(
            &"r".repeat(169),
            Under::Remotes,
            limit(Logged::Branches)
        ));
        // UTF-16 units: a Japanese character is one.
        assert!(!path_too_long(
            &"\u{3042}".repeat(182),
            Under::Heads,
            limit(Logged::Branches)
        ));
    }

    /// A device name is found in any part, any case, with or without what
    /// follows a `.`; a longer word that opens with one is no device.
    #[test]
    fn a_windows_device_name_is_found_in_any_part_case_and_extension() {
        for (name, part) in [
            ("con", "con"),
            ("NUL.x", "NUL.x"),
            ("p/aux", "aux"),
            ("Com1", "Com1"),
            ("lpt9.y", "lpt9.y"),
            ("conin$", "conin$"),
            ("p/CONOUT$.x", "CONOUT$.x"),
        ] {
            assert_eq!(
                fault(name, System::Windows, true),
                Some(Fault::Reserved(part)),
                "{name:?}"
            );
        }
        for name in ["console", "com0", "com10", "lpt", "nul-x", "con$", "a$b"] {
            assert_eq!(fault(name, System::Windows, true), None, "{name:?}");
        }
    }

    /// The characters and the dot ending are Windows' alone, and a dot
    /// ends a name only where git lets it: a remote's last part.
    #[test]
    fn windows_turns_down_its_characters_and_a_folder_ending_in_a_dot() {
        for c in ['<', '>', '"', '|'] {
            let name = format!("a{c}b");
            assert_eq!(fault(&name, System::Windows, true), Some(Fault::Char(c)));
            assert_eq!(fault(&name, System::Linux, true), None);
            assert_eq!(fault(&name, System::Mac, true), None);
        }
        let dot = Some(Fault::DotEnd { last: false });
        assert_eq!(fault("x./y", System::Windows, true), dot);
        assert_eq!(fault("q./r/s", System::Windows, false), dot);
        assert_eq!(
            fault("x.", System::Windows, false),
            Some(Fault::DotEnd { last: true })
        );
        assert_eq!(fault("x.y/z", System::Windows, true), None);
        assert_eq!(fault("x./y", System::Linux, true), None);
        assert_eq!(fault("con", System::Linux, true), None);
    }

    /// A ref file's part has room for its `.lock`; a folder's the whole
    /// entry. Linux counts bytes, the others UTF-16 units.
    #[test]
    fn a_part_too_long_is_counted_as_the_disk_counts_it() {
        let ascii = |n| "a".repeat(n);
        let japanese = |n| "\u{3042}".repeat(n);
        let file = |system| {
            Some(Fault::Long {
                most: 250,
                bytes: system == System::Linux,
            })
        };
        for system in [System::Windows, System::Mac, System::Linux] {
            assert_eq!(fault(&ascii(250), system, true), None);
            assert_eq!(fault(&ascii(251), system, true), file(system));
            assert_eq!(fault(&format!("{}/x", ascii(255)), system, true), None);
            assert_eq!(
                fault(&format!("{}/x", ascii(256)), system, true),
                Some(Fault::Long {
                    most: 255,
                    bytes: system == System::Linux
                })
            );
            assert_eq!(fault(&ascii(255), system, false), None);
        }
        assert_eq!(fault(&japanese(83), System::Linux, true), None);
        assert_eq!(
            fault(&japanese(84), System::Linux, true),
            file(System::Linux)
        );
        assert_eq!(fault(&japanese(250), System::Windows, true), None);
        assert_eq!(fault(&japanese(250), System::Mac, true), None);
        assert_eq!(
            fault(&japanese(251), System::Windows, true),
            file(System::Windows)
        );
    }
}
