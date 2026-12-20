//! git subprocess execution — the single place that spawns `git`
//! (rules/core.md §git サブプロセス規約).

mod child;
mod command;
pub(crate) mod config_unread;
mod executor;
mod family;
mod live;
mod meter;
mod program;
mod slots;
mod trace;
mod trace_sink;

pub use command::{
    CommandEnd, CommandObserver, GitCommand, GitOutput, Input, Kept, UnrecordedNo,
    literal_pathspec, path_batches,
};
pub use executor::{DEFAULT_TIMEOUT, GitExecutor};
pub use live::{Live, UntoldEnds};
pub use meter::Meter;
pub(crate) use meter::carried;
pub use program::{path_git, same_program};
pub use slots::{
    DEFAULT_CONCURRENCY_CEILING, DEFAULT_CONCURRENCY_FLOOR, Limits, MAX_CONCURRENCY,
    OVERTAKEN_LIMIT, Pace, Priority, Report, Slot, Slots, concurrency, default_concurrency,
};
pub use trace::Trace;
