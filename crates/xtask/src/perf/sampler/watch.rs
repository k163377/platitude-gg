//! The sampler's own run: armed ahead of the app, told its process, and
//! read while it goes on.

use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[cfg(target_os = "linux")]
use super::linux::linux_sampler;
use super::sample::{CSV_HEADER, Sample, csv_row};
use super::series::Series;
#[cfg(windows)]
use super::windows::{Lines, await_line, end, windows_arm, windows_watch};

pub(in crate::perf) struct Sampler {
    pub(in crate::perf) series: Arc<Mutex<Series>>,
    handle: std::thread::JoinHandle<Result<(), String>>,
}

impl Sampler {
    /// The series as it stands, copied out so the sampler is never held
    /// up by a reader.
    pub(in crate::perf) fn read(&self) -> Series {
        Self::snapshot(&self.series)
    }

    fn snapshot(series: &Arc<Mutex<Series>>) -> Series {
        let held = series.lock().unwrap_or_else(|e| e.into_inner());
        Series {
            peak_working_set: held.peak_working_set,
            os_peak_working_set: held.os_peak_working_set,
            peak_private: held.peak_private,
            job_peak_commit: held.job_peak_commit,
            last: held.last.clone(),
            first: held.first.clone(),
            conditions: held.conditions.clone(),
            history: held.history.clone(),
        }
    }

    pub(in crate::perf) fn finish(self) -> Result<Series, String> {
        self.handle
            .join()
            .map_err(|_| "memory sampler panicked".to_string())??;
        Ok(Self::snapshot(&self.series))
    }
}

/// The sampler with its script compiled and its job object made, waiting
/// to be told which process to watch.
///
/// Armed *before* the app starts, so the C# compile stays out of the
/// timed window. The process it is then told about is started suspended
/// (`windows::CREATE_SUSPENDED`) and joins the job object before its first
/// instruction, so no child of it can exist outside the job.
pub(in crate::perf) struct Armed {
    csv: std::fs::File,
    /// How long the sampler keeps watching past being told its process.
    window: std::time::Duration,
    #[cfg(windows)]
    child: std::process::Child,
    #[cfg(windows)]
    lines: Lines,
}

/// Arms the sampler for a run of at most `window`. With `software` the
/// display is neither held on nor the window raised (`windows_script`).
pub(in crate::perf) fn arm(
    window: std::time::Duration,
    csv: std::fs::File,
    software: bool,
) -> Result<Armed, String> {
    #[cfg(windows)]
    {
        let (child, lines) = windows_arm(window.as_secs() + 5, software)?;
        Ok(Armed {
            csv,
            window,
            child,
            lines,
        })
    }
    #[cfg(not(windows))]
    {
        let _ = software;
        Ok(Armed { csv, window })
    }
}

impl Armed {
    /// Names `pid` to the sampler and samples it until it is reaped or
    /// the window passes. Answers the sampler and the instant the process
    /// was running — on Windows the moment the script resumed it, once it
    /// was in the job object.
    pub(in crate::perf) fn watch(self, pid: u32) -> Result<(Sampler, Instant), String> {
        #[cfg(windows)]
        let (child, lines) = {
            let mut child = self.child;
            {
                let mut stdin = child.stdin.take().ok_or("memory sampler stdin missing")?;
                writeln!(stdin, "{pid}")
                    .and_then(|()| stdin.flush())
                    .map_err(|e| format!("could not name the process to the sampler: {e}"))?;
            }
            match await_line(self.lines, "resumed") {
                Ok(lines) => (child, lines),
                Err(said) => {
                    end(&mut child, "the sampler");
                    return Err(format!("the sampler did not resume the process — {said}"));
                }
            }
        };
        // waits(measured): the instant the samples are written against
        // (`parent_elapsed_us`), and the run's own clock handed on to `measure` —
        // read for nothing here
        let started = Instant::now();
        let window = self.window;
        let series = Arc::new(Mutex::new(Series::default()));
        let shared = Arc::clone(&series);
        let handle = std::thread::spawn(move || {
            let mut csv = self.csv;
            writeln!(csv, "{CSV_HEADER}").map_err(|e| e.to_string())?;
            let mut record = |sample: Sample| -> Result<(), String> {
                let at_us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
                writeln!(csv, "{}", csv_row(at_us, &sample)).map_err(|e| e.to_string())?;
                shared
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .absorb(sample, at_us);
                Ok(())
            };
            #[cfg(windows)]
            {
                let _ = (pid, window);
                windows_watch(child, lines, &mut record)
            }
            #[cfg(target_os = "linux")]
            {
                linux_sampler(pid, started, window, &mut record)
            }
            #[cfg(not(any(windows, target_os = "linux")))]
            {
                let _ = (pid, window, &mut record);
                Err("memory sampling is not implemented for this OS".into())
            }
        });
        Ok((Sampler { series, handle }, started))
    }
}
