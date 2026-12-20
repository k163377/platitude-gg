//! The ticks of one run, gathered as they arrive.

use super::Conditions;
use super::sample::Sample;
use crate::perf::fonts::Tick;

/// What the sampler has seen so far. Shared, so the parent can read the
/// settled value off the same series that produced the peak.
#[derive(Debug, Default)]
pub(in crate::perf) struct Series {
    pub(in crate::perf) peak_working_set: u64,
    pub(in crate::perf) os_peak_working_set: Option<u64>,
    pub(in crate::perf) peak_private: u64,
    pub(in crate::perf) job_peak_commit: Option<u64>,
    pub(in crate::perf) last: Option<Sample>,
    pub(super) first: Option<Sample>,
    pub(in crate::perf) conditions: Conditions,
    /// Every tick's two memory numbers, on the parent's clock, so a
    /// moment the app names can be read back off the series it was
    /// sampled in (`fonts::FontWalk::weigh`). A few thousand a run.
    pub(in crate::perf) history: Vec<Tick>,
}

impl Series {
    pub(super) fn absorb(&mut self, sample: Sample, at_us: u64) {
        self.history.push(Tick {
            at_us,
            working_set: sample.working_set,
            private: sample.private,
        });
        self.peak_working_set = self.peak_working_set.max(sample.working_set);
        self.os_peak_working_set = self.os_peak_working_set.max(sample.os_peak_working_set);
        self.peak_private = self.peak_private.max(sample.private);
        self.job_peak_commit = self.job_peak_commit.max(sample.job_peak_commit);
        self.conditions.absorb(&sample, self.last.as_ref());
        if self.first.is_none() {
            self.first = Some(sample.clone());
        }
        self.last = Some(sample);
        self.conditions
            .close(self.first.as_ref(), self.last.as_ref());
    }
}
