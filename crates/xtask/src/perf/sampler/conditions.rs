//! Whether a run was a reading of the application: what the machine was
//! doing while it was sampled, and how quiet it has to be.

use super::host::WAKE_SECS;
use super::sample::{Desktop, Sample};

/// Ticks the window is given to be placed before the screen it is on
/// counts against it. One second at
/// [`crate::perf::SAMPLE_MS`].
const SETTLED_TICKS: usize = 10;

/// Ticks in a row with nobody able to look at the screen before the run
/// is refused: a focus change or a consent prompt flashing past must not
/// cost a retake, and a lock lasts far longer.
const BLIND_TICKS: usize = 3;

/// What the machine was doing while the run was measured.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::perf) struct Conditions {
    pub(in crate::perf) samples: usize,
    /// Ticks that read the desktop ([`Sample::desktop`]): every one on
    /// Windows, none on Linux. The counts of the session, the window and
    /// the screen below are out of these.
    pub(in crate::perf) desktops: usize,
    /// Ticks that had a window at all, and of those the ones where it was
    /// in front and the ones where it was minimised.
    pub(in crate::perf) windowed: usize,
    pub(in crate::perf) foreground: usize,
    pub(in crate::perf) minimized: usize,
    /// Ticks taken while somebody could have been looking at the screen.
    pub(in crate::perf) interactive: usize,
    /// The unbroken stretch of ticks with nobody able to look, in
    /// progress, and the longest one — what the gate reads (`BLIND_TICKS`).
    pub(in crate::perf) blind: usize,
    pub(in crate::perf) longest_blind: usize,
    /// Ticks taken with the display off, and ticks taken with it on or
    /// dimmed; short of `desktops` together means the broadcast had not
    /// answered. Only a D3D run is refused on them (`screen_complaint`).
    pub(in crate::perf) dark: usize,
    pub(in crate::perf) lit: usize,
    /// Every screen the window was seen on, in the order first seen.
    pub(in crate::perf) displays: Vec<String>,
    /// Whole-machine load over the sampled span, and the share of it that
    /// was not the measured process.
    pub(in crate::perf) busy_percent: f64,
    pub(in crate::perf) foreign_percent: f64,
    /// The busiest single tick's foreign load — one parallel build shows
    /// up here long before it moves the average.
    pub(in crate::perf) peak_foreign_percent: f64,
    /// The longest this run went with no input event at all
    /// ([`Desktop::away_ms`]).
    pub(in crate::perf) away_ms: u64,
    /// Whether the process's children were counted as its own
    /// ([`Sample::job`]), which decides what "not this process" means
    /// in the report.
    pub(in crate::perf) children_counted: bool,
}

impl Conditions {
    pub(super) fn absorb(&mut self, sample: &Sample, previous: Option<&Sample>) {
        self.samples += 1;
        self.children_counted |= sample.job;
        if let Some(desktop) = &sample.desktop {
            self.see(desktop);
        }
        if let Some(previous) = previous {
            let capacity = sample.capacity_since(previous);
            if capacity > 0 {
                let busy = percent(sample.busy_since(previous), capacity);
                let own = percent(sample.app.saturating_sub(previous.app), capacity);
                self.peak_foreign_percent = self.peak_foreign_percent.max(busy - own);
            }
        }
    }

    fn see(&mut self, desktop: &Desktop) {
        self.desktops += 1;
        self.away_ms = self.away_ms.max(desktop.away_ms);
        if desktop.interactive {
            self.interactive += 1;
            self.blind = 0;
        } else {
            self.blind += 1;
            self.longest_blind = self.longest_blind.max(self.blind);
        }
        match desktop.dark {
            Some(true) => self.dark += 1,
            Some(false) => self.lit += 1,
            None => {}
        }
        if desktop.windowed {
            self.windowed += 1;
            if desktop.foreground {
                self.foreground += 1;
            }
            if desktop.minimized {
                self.minimized += 1;
            }
            // Not the first second: the window is mapped where the
            // platform puts it and only then moved onto the screen the run
            // asked for, and that move is not the window wandering.
            if self.windowed > SETTLED_TICKS
                && !desktop.display.is_empty()
                && !self.displays.contains(&desktop.display)
            {
                self.displays.push(desktop.display.clone());
            }
        }
    }

    /// The averages, taken over the whole span, so each tick weighs what
    /// it lasted and an uneven cadence is read as it fell.
    pub(super) fn close(&mut self, first: Option<&Sample>, last: Option<&Sample>) {
        let (Some(first), Some(last)) = (first, last) else {
            return;
        };
        let capacity = last.capacity_since(first);
        if capacity == 0 {
            return;
        }
        self.busy_percent = percent(last.busy_since(first), capacity);
        self.foreign_percent =
            self.busy_percent - percent(last.app.saturating_sub(first.app), capacity);
    }

    /// The share of the run the window spent in front, or `None` where no
    /// tick saw a window: none was mapped (`--no-open` still has one; a
    /// run that died before mapping it does not), or no tick read the
    /// desktop ([`Self::desktops`]).
    pub(in crate::perf) fn foreground_share(&self) -> Option<f64> {
        (self.windowed > 0).then(|| self.foreground as f64 / self.windowed as f64)
    }

    /// Whether the machine was watched at all: the processor counters are
    /// cumulative, so a rate needs two ticks.
    pub(in crate::perf) fn watched(&self) -> bool {
        self.samples >= 2
    }

    /// Why this run says nothing about the machine it ran on.
    ///
    /// The run's own fault, not the machine's: a retake would produce the
    /// same nothing (`measure::Spoiled`), and `--allow-noisy`, which opens
    /// the gates on evidence, leaves it standing.
    pub(in crate::perf) fn unwatched(&self) -> Option<String> {
        (!self.watched()).then(|| {
            format!(
                "the host was never sampled — {} tick(s), where a rate needs two",
                self.samples
            )
        })
    }

    /// Why this run is not a reading of the application, or nothing.
    /// `software`: the run drew with the software scene graph, so the
    /// screen's state is only evidence and no helper injected input.
    ///
    /// Not a warning: publishing a busy machine's run as a slower
    /// application is the failure this exists to stop.
    pub(in crate::perf) fn complaint(
        &self,
        limits: &Limits,
        pinned: Option<&str>,
        software: bool,
    ) -> Option<String> {
        if !self.watched() {
            // An unwatched run is `Self::unwatched`'s to report.
            return None;
        }
        if limits.quiet_percent.is_infinite() {
            // `--allow-noisy`: every gate below is open, and the report
            // still prints the conditions.
            return None;
        }
        if self.minimized > 0 {
            return Some(format!(
                "the window was minimised for {} of {} sampled ticks",
                self.minimized, self.windowed
            ));
        }
        if self.longest_blind >= BLIND_TICKS {
            return Some(format!(
                "nobody could have been looking at the screen for {} of {} sampled ticks — a \
                 locked session or the secure desktop stops the compositor presenting, and the \
                 frames stop with it",
                self.desktops - self.interactive,
                self.desktops
            ));
        }
        if let Some(screen) = self.screen_complaint(software) {
            return Some(screen);
        }
        // Nothing injects input under --software, so there the interval
        // says how long the person has been away, not that a helper died.
        if !software && self.away_ms > WAKE_SECS * 2_000 {
            return Some(format!(
                "no input of any kind reached the machine for {:.0}s — the wake helper injects one \
                 every {WAKE_SECS}s, so it has stopped and nothing is holding the display timer \
                 off. A run whose screen went dark is not a reading of the application, and only \
                 the scroll bench would notice on its own",
                self.away_ms as f64 / 1_000.0
            ));
        }
        if self.displays.len() > 1 {
            return Some(format!(
                "the window moved between screens ({}) — one run must stay on one screen, whose \
                 refresh rate the frames are read against",
                self.displays.join(", ")
            ));
        }
        // Pinning a window asks; it does not decide: a screen unplugged,
        // asleep or renamed before the launch leaves the window wherever
        // the platform put it, while the report divides the frame rate by
        // the refresh of the screen that was *asked* for.
        let landed_elsewhere = pinned
            .zip(self.displays.first())
            .is_some_and(|(pinned, landed)| landed.as_str() != pinned);
        if landed_elsewhere {
            return Some(format!(
                "the window was pinned to {} but came up on {} — the frame rate is read as a \
                 share of the pinned screen's refresh, and two screens do not run at one rate",
                pinned.unwrap_or("?"),
                self.displays.join(", ")
            ));
        }
        if self.foreign_percent > limits.foreign_percent {
            return Some(format!(
                "{:.1}% of the machine went to something other than the measured process (allows \
                 {:.1}%)",
                self.foreign_percent, limits.foreign_percent
            ));
        }
        if self.peak_foreign_percent > limits.peak_foreign_percent {
            return Some(format!(
                "one 100ms tick gave {:.1}% of the machine to something else (allows {:.1}%)",
                self.peak_foreign_percent, limits.peak_foreign_percent
            ));
        }
        None
    }

    /// Why the screen was not in the state the renderer needs, or
    /// nothing. For D3D one dark tick is enough: every frame after it went
    /// nowhere.
    fn screen_complaint(&self, software: bool) -> Option<String> {
        if software {
            return None;
        }
        (self.dark > 0).then(|| {
            format!(
                "the display was off for {} of {} sampled ticks — nothing is composited to a \
                 display that is off, so no frame reached the window while it was; keep the \
                 screen awake, or measure with --software, whose frames need no display",
                self.dark, self.desktops
            )
        })
    }
}

/// How quiet a machine has to be for its numbers to be the application's.
#[derive(Debug, Clone, Copy)]
pub(in crate::perf) struct Limits {
    /// The share of the screen's own refresh the scroll bench has to
    /// deliver: a floor under whether anything was presented at all — an
    /// occluded window, a dark screen and a lock all stop the frames
    /// (`perf::run`'s `frames_delivered`).
    pub(in crate::perf) frame_share: f64,
    pub(in crate::perf) foreign_percent: f64,
    pub(in crate::perf) peak_foreign_percent: f64,
    /// How busy the whole machine may be *before* a run starts, where
    /// there is no measured process to subtract.
    pub(in crate::perf) quiet_percent: f64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            frame_share: 0.5,
            // A parallel build, not a desktop in use: an editor, a browser
            // and a container runtime sitting open must not trip it, or
            // every run anybody could take is refused (the numbers:
            // internal-docs/性能.md「性能計測は機械の状態も測って、駄目な run は落として撮り直す」).
            foreign_percent: 35.0,
            peak_foreign_percent: 75.0,
            quiet_percent: 30.0,
        }
    }
}

impl Limits {
    /// Every gate open (`--allow-noisy`): the numbers still come out, only
    /// the refusal to publish them goes.
    pub(in crate::perf) const OPEN: Limits = Limits {
        frame_share: 0.0,
        foreign_percent: f64::INFINITY,
        peak_foreign_percent: f64::INFINITY,
        quiet_percent: f64::INFINITY,
    };
}

pub(super) fn percent(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        return 0.0;
    }
    part as f64 * 100.0 / whole as f64
}
