//! One verb's row of a table, and the run it answers to.

use crate::verify::options::Options;
use crate::verify::repos::presets_as_built;

/// One verb's line, and the arguments that want a different one.
/// `plain` is required so every argument gets a line: `None` from
/// `must_say` is the one failure that passes. The key is the verb's
/// spelling: a verb renamed in the harness and not here drops to `None`,
/// and its run passes on the picture alone — rename the row with it
/// (`every_verb_is_one_the_drivers_dispatch` catches the row left behind).
///
/// A line is read word for word (`crate::verify::contract::says`): `why=` at its
/// end is a `why` with nothing in it, and one that stops inside a word —
/// the rest the fixture's or the machine's — ends in `*`, which asks for a
/// rest.
pub(super) struct Verb {
    pub(super) name: &'static str,
    /// The arguments with a line of their own, narrowest first.
    pub(super) when: &'static [(Arg, &'static str)],
    /// What every other argument gets.
    pub(super) plain: &'static str,
}

/// Which argument a row answers to.
///
/// A verb's rows are read in order and the first that answers wins, so
/// the narrow forms are written before the wide ones.
pub(super) enum Arg {
    /// The whole argument — `Is("")` is the run that passes none.
    Is(&'static str),
    OneOf(&'static [&'static str]),
    Starts(&'static str),
    Ends(&'static str),
    Has(&'static str),
    /// Not the argument: which preset the run was given. Two runs that
    /// differ only in preset are two states, and one line for both would
    /// go on passing after they stop differing (`corner`).
    WithPreset(&'static str),
    /// The whole argument on one preset: a form whose landing the fixture
    /// decides (`op-exit-lands quit` on the tree the quit leaves staged;
    /// `switch-lands feature/topic-a:2` on the tree whose carry conflicts).
    IsOn(&'static str, &'static str),
    /// Not the argument: a run whose title bar the system draws
    /// (`--system-title-bar`), the window's other shape.
    SystemTitleBar,
    /// The whole argument, in a run on Windows — where the app keeps to
    /// rules the other systems do not (a folder's name: `worktrees::Disk`).
    /// The same argument's row for the others follows it. Judged where the
    /// run is, so the container's run reads the next row.
    IsOnWindows(&'static str),
}

impl Arg {
    pub(super) fn answers(&self, run: &Typed) -> bool {
        match self {
            Self::IsOnWindows(want) => cfg!(windows) && run.arg == *want,
            _ => self.names(run),
        }
    }

    /// Whether the row is for this run on some system: [`Arg::answers`]
    /// without the system's say, for the question of whether any
    /// registered line reaches the row at all.
    pub(super) fn names(&self, run: &Typed) -> bool {
        let arg = run.arg.as_str();
        let on_preset = |want: &str| run.presets.iter().any(|preset| preset == want);
        match self {
            Self::Is(want) | Self::IsOnWindows(want) => arg == *want,
            Self::OneOf(any) => any.contains(&arg),
            Self::Starts(head) => arg.starts_with(head),
            Self::Ends(tail) => arg.ends_with(tail),
            Self::Has(part) => arg.contains(part),
            Self::WithPreset(want) => on_preset(want),
            Self::IsOn(want, on) => arg == *want && on_preset(on),
            Self::SystemTitleBar => run.system_title_bar,
        }
    }

    pub(super) fn describe(&self) -> String {
        match self {
            Self::Is(want) => format!("the argument {want:?}"),
            Self::IsOnWindows(want) => format!("the argument {want:?} on Windows"),
            Self::OneOf(any) => format!("an argument among {any:?}"),
            Self::Starts(head) => format!("an argument starting {head:?}"),
            Self::Ends(tail) => format!("an argument ending {tail:?}"),
            Self::Has(part) => format!("an argument holding {part:?}"),
            Self::WithPreset(want) => format!("a run on --preset {want}"),
            Self::IsOn(want, on) => format!("the argument {want:?} on --preset {on}"),
            Self::SystemTitleBar => "a run with --system-title-bar".to_string(),
        }
    }
}

/// A run as the tables read it: its verb, its argument, and the rest a row
/// may key on.
pub(crate) struct Typed {
    pub verb: String,
    pub arg: String,
    pub presets: Vec<String>,
    pub system_title_bar: bool,
}

impl Typed {
    /// Held against the fixture as built: a run that named no preset stands
    /// on the default, and a row keyed on it judges that run.
    pub(crate) fn of(opts: &Options) -> Self {
        Self {
            verb: opts.verb.clone(),
            arg: opts.arg.clone(),
            presets: presets_as_built(opts),
            system_title_bar: opts.system_title_bar,
        }
    }
}
