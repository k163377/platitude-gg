//! Qt keeps no compiled QML for any start of this app, nor for the Qt
//! programs it starts.
//!
//! Qt's own place for it is one directory per application name
//! (`QStandardPaths::CacheLocation`), each file named after its source's
//! path alone (`CompilationUnit::localCacheFilePath`), and Qt 6.12 matches a
//! file to its source by the source's content, whatever time a resource
//! carries (`CompilationUnit::saveToDisk`) — so every build and tree started
//! there shares it. A start whose QML or types differ replaces, by a rename
//! (`QSaveFile`), a file a running window still reads, and Qt reads its
//! compiled QML where it lies: mapped and never let go
//! (`CompilationUnitMapper`), its strings pointing into the mapping. On
//! Windows a mapped file replaced by a rename reads back as zeros once its
//! pages leave memory, and the window goes on with names, tables and a
//! collector's counts read as zero; the collector frees what they hold. A
//! place of one build's own (`QML_DISK_CACHE_PATH`) does the same among
//! that build's starts, whenever they compile one file at once.
//!
//! Each start compiles the QML it loads instead. Qt's own QML, compiled into
//! its libraries, stays in use. A start given `QML_FORCE_DISK_CACHE` keeps
//! compiled QML all the same: Qt reads that first.

/// Qt's switch for the files it keeps compiled QML in.
pub(crate) const SWITCH: &str = "QML_DISK_CACHE";
/// The switch's value that reads and writes no `.qmlc` file and leaves Qt's
/// own compiled-in QML in use.
pub(crate) const NONE_KEPT: &str = "aot";

/// Sets [`SWITCH`] to [`NONE_KEPT`] for this process and its children,
/// whatever the start was given.
///
/// Qt reads the switch with `qgetenv` — on Windows the C runtime's own copy
/// of the environment — once, while the first QML loads, and holds it from
/// then on (`ExecutionEngine::diskCacheOptions`); so `main` calls this before
/// any other thread exists. Children inherit it: a Qt Quick program among
/// them (an editor or a merge tool git starts) keeps no compiled QML either.
pub(crate) fn keep_none() {
    set_for_qt(SWITCH, NONE_KEPT);
}

/// Sets `name` where Qt reads it. On Windows that is the C runtime's copy of
/// the environment, which `std::env::set_var` (`SetEnvironmentVariableW`)
/// does not reach; `_putenv_s` writes both.
#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the C runtime's environment has no safe binding, and one signature does not earn \
              a dependency"
)]
fn set_for_qt(name: &str, value: &str) {
    use std::ffi::{CString, c_char, c_int};

    // SAFETY: transcribed from the UCRT's stdlib.h: two NUL-terminated
    // strings in, an `errno_t` out.
    unsafe extern "C" {
        fn _putenv_s(name: *const c_char, value: *const c_char) -> c_int;
    }
    let (Ok(c_name), Ok(c_value)) = (CString::new(name), CString::new(value)) else {
        tracing::error!(name, "an environment name or value with a NUL in it");
        return;
    };
    // SAFETY: both strings are NUL-terminated and outlive the call, and
    // `main` calls this before another thread exists to read the environment.
    let failed = unsafe { _putenv_s(c_name.as_ptr(), c_value.as_ptr()) };
    if failed != 0 {
        tracing::error!(name, failed, "the C runtime refused the environment");
    }
}

/// Sets `name` where Qt reads it: the process's environment, `getenv`'s.
#[cfg(not(windows))]
#[expect(
    unsafe_code,
    reason = "the environment is written before any other thread exists"
)]
fn set_for_qt(name: &str, value: &str) {
    // SAFETY: `main` calls this before it starts a thread, so nothing reads
    // the environment while it is written.
    unsafe { std::env::set_var(name, value) };
}

#[cfg(test)]
mod tests {
    /// What Qt reads the switch from on Windows: the C runtime's copy of the
    /// environment, which `std::env::set_var` leaves as it was.
    #[cfg(windows)]
    #[test]
    #[expect(
        unsafe_code,
        reason = "reads the C runtime's environment, as Qt's `qgetenv` does"
    )]
    fn the_switch_is_set_where_qt_reads_it() {
        use std::ffi::{CStr, CString, c_char};

        // SAFETY: transcribed from the UCRT's stdlib.h.
        unsafe extern "C" {
            fn getenv(name: *const c_char) -> *const c_char;
        }
        let crt = |name: &str| -> Option<String> {
            let name = CString::new(name).unwrap();
            // SAFETY: a NUL-terminated name in, and the answer is either
            // null or a NUL-terminated string the runtime holds, copied
            // here before anything writes the environment again.
            unsafe {
                let value = getenv(name.as_ptr());
                (!value.is_null()).then(|| CStr::from_ptr(value).to_string_lossy().into_owned())
            }
        };
        // Names of this test's own: nothing else reads them.
        super::set_for_qt("QML_CACHE_TEST_SET_FOR_QT", "aot");
        assert_eq!(crt("QML_CACHE_TEST_SET_FOR_QT").as_deref(), Some("aot"));
        assert_eq!(
            std::env::var("QML_CACHE_TEST_SET_FOR_QT").as_deref(),
            Ok("aot"),
            "children see it too"
        );
        // SAFETY: the name is this test's alone.
        unsafe { std::env::set_var("QML_CACHE_TEST_STD_SET_VAR", "aot") };
        assert_eq!(crt("QML_CACHE_TEST_STD_SET_VAR"), None);
    }
}
