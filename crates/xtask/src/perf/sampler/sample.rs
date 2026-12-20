//! One tick of the sampler, and its two spellings: the Windows sampler's
//! line and `memory.csv`'s row.

/// One tick: the process, and the machine it was on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::perf) struct Sample {
    pub(in crate::perf) working_set: u64,
    pub(in crate::perf) os_peak_working_set: Option<u64>,
    pub(in crate::perf) private: u64,
    /// The most the process and its children have had committed at once,
    /// all told, since the run began — the job object's own high-water
    /// mark, `None` where the process is in no job ([`Sample::job`]). The
    /// git a read runs is the application's memory, and none of the
    /// process's own counters shows it.
    pub(in crate::perf) job_peak_commit: Option<u64>,
    /// The desktop at this tick, or `None` where the sampler reads none of
    /// it — Linux, where `/proc` says nothing of a session or a window.
    /// [`super::Conditions`] reads its lock, window and screen gates off this
    /// alone, so a run with none is held to its processor load.
    pub(in crate::perf) desktop: Option<Desktop>,
    /// Whole-machine processor time, in 100ns units, cumulative.
    /// `kernel` includes `idle`, as `GetSystemTimes` reports it.
    pub(in crate::perf) kernel: u64,
    pub(in crate::perf) user: u64,
    pub(in crate::perf) idle: u64,
    /// The measured process's processor time, same units — with its
    /// children's, where a job object took them ([`Sample::job`]): the
    /// app's git counted as somebody else's trips the peak gate
    /// (ci/baseline/git-slots-windows-x64.md §巡回と重なった時).
    pub(in crate::perf) app: u64,
    /// The process's own time alone, so the evidence can say how much of
    /// `app` was its children.
    pub(in crate::perf) own: u64,
    /// Whether `app` counts the children: false where the process could
    /// not be put in the job object, and `app` is `own`.
    pub(in crate::perf) job: bool,
}

/// The session, the window, the screen and the input at one tick
/// ([`Sample::desktop`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::perf) struct Desktop {
    /// The OS device name of the screen the window was on, empty while
    /// there is no window yet — read off the process's `MainWindowHandle`,
    /// not Qt's `ScreenInfo.name`: on real hardware that is the friendly
    /// name, which never matches the OS `DISPLAYn` the Hz is joined on
    /// (`perf::display`).
    pub(in crate::perf) display: String,
    /// Whether the window in front belonged to the measured process.
    /// Evidence only: a window not in front is still composited, and the
    /// app does not always take the focus off the shell that started it.
    pub(in crate::perf) foreground: bool,
    /// Whether somebody could have been looking at the screen. False while
    /// locked or on the secure desktop (UAC, Ctrl+Alt+Del, either side of
    /// a lock): the compositor stops presenting, and the scroll bench's
    /// animation freezes.
    ///
    /// Read off *who owns the foreground window* (`LockApp` / `LogonUI`
    /// while locked): `GetForegroundWindow` returns a handle while locked,
    /// and `LockApp` keeps running after the unlock, so neither alone says
    /// anything. No foreground window at all is the secure desktop.
    pub(in crate::perf) interactive: bool,
    /// Whether the display was off at this tick — `Some(true)` off,
    /// `Some(false)` on or dimmed, `None` before the power broadcast
    /// answered. Read off `GUID_CONSOLE_DISPLAY_STATE`, which the display
    /// timer and the power button both drive.
    pub(in crate::perf) dark: Option<bool>,
    pub(in crate::perf) minimized: bool,
    pub(in crate::perf) windowed: bool,
    /// Milliseconds since the last input event of any kind, including the
    /// zero-pixel move [`Awake`](super::host::Awake) injects every `WAKE_SECS` —
    /// so it says not whether a person was here, only whether the wake
    /// helper still runs (a value past one interval says it does not).
    pub(in crate::perf) away_ms: u64,
}

impl Sample {
    /// Capacity consumed between two ticks, in 100ns units across every
    /// core: what `busy` and the process's own share are read against.
    pub(super) fn capacity_since(&self, previous: &Sample) -> u64 {
        (self.kernel.saturating_sub(previous.kernel)) + (self.user.saturating_sub(previous.user))
    }

    pub(super) fn busy_since(&self, previous: &Sample) -> u64 {
        self.capacity_since(previous)
            .saturating_sub(self.idle.saturating_sub(previous.idle))
    }
}

/// `memory.csv`'s columns, one [`csv_row`] a tick.
pub(super) const CSV_HEADER: &str = "parent_elapsed_us,working_set_bytes,private_bytes,display_name,windowed,\
                          foreground,interactive,minimized,kernel_100ns,user_100ns,idle_100ns,\
                          process_100ns,own_100ns,children_counted,display_off,\
                          os_peak_working_set_bytes,job_peak_commit_bytes";

/// One tick as a `memory.csv` row, `at_us` on the parent's clock. A dash
/// for what was not read, so no column claims a locked session or a dark
/// screen nobody looked at.
pub(super) fn csv_row(at_us: u64, sample: &Sample) -> String {
    let desktop = sample.desktop.as_ref();
    let flag = |read: fn(&Desktop) -> bool| {
        desktop.map_or("-", |desktop| if read(desktop) { "1" } else { "0" })
    };
    format!(
        "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
        at_us,
        sample.working_set,
        sample.private,
        desktop
            .map(|desktop| desktop.display.as_str())
            .filter(|display| !display.is_empty())
            .unwrap_or("-"),
        flag(|desktop| desktop.windowed),
        flag(|desktop| desktop.foreground),
        flag(|desktop| desktop.interactive),
        flag(|desktop| desktop.minimized),
        sample.kernel,
        sample.user,
        sample.idle,
        sample.app,
        sample.own,
        u8::from(sample.job),
        match desktop.and_then(|desktop| desktop.dark) {
            Some(true) => "1",
            Some(false) => "0",
            None => "-",
        },
        sample
            .os_peak_working_set
            .map(|v| v.to_string())
            .unwrap_or_default(),
        sample
            .job_peak_commit
            .map(|v| v.to_string())
            .unwrap_or_default(),
    )
}

/// Reads one line of the Windows sampler's `key=value` output (Linux
/// reads `/proc` into a `Sample` directly).
#[cfg(any(windows, test))]
pub(super) fn parse_sample(line: &str) -> Option<Sample> {
    let field = |key: &str| crate::perf::reading::token(line, key);
    let number = |key: &str| field(key).and_then(|v| v.parse().ok());
    let display = field("display=").unwrap_or("-");
    Some(Sample {
        working_set: number("ws=")?,
        os_peak_working_set: number("peakws="),
        private: number("pv=")?,
        // `-1` where the process is in no job, or the job would not answer:
        // no number, so none.
        job_peak_commit: number("jobpeak="),
        // Every line read the desktop: a missing `int=` is a locked
        // session, never a tick that read none.
        desktop: Some(Desktop {
            display: if display == "-" {
                String::new()
            } else {
                display.to_string()
            },
            away_ms: number("away=").unwrap_or(0),
            foreground: field("fg=") == Some("1"),
            interactive: field("int=") == Some("1"),
            dark: match field("dark=") {
                Some("1") => Some(true),
                Some("0") => Some(false),
                _ => None,
            },
            minimized: field("min=") == Some("1"),
            windowed: field("win=") == Some("1"),
        }),
        kernel: number("k=").unwrap_or(0),
        user: number("u=").unwrap_or(0),
        idle: number("i=").unwrap_or(0),
        app: number("app=").unwrap_or(0),
        own: number("own=").unwrap_or(0),
        job: field("job=") == Some("1"),
    })
}
